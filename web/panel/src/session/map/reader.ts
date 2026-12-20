import { MAP_LIMITS as limits, type MapCard, type MapScene } from '@/api';

const valid = (value: number) => Number.isInteger(value) && value >= 0 && value <= 0xffff_ffff;

export class MapReadError extends Error {
    readonly status: number;

    constructor(status: number) {
        super(`Map read: ${status}`);
        this.status = status;
    }
}

function check(ok: boolean): void {
    if (!ok) throw new MapReadError(0);
}

function size(headers: Headers, name: string, max: number): number {
    const text = headers.get(name);
    const n = Number(text);
    check(String(n) === text && Number.isInteger(n) && n > 0 && n <= max);
    return n;
}

function json<T>(bytes: Uint8Array): T {
    return JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(bytes));
}

// Fetch decodes gzip, but Content-Length still describes the compressed page.
async function readBody(response: Response, max: number, signal: AbortSignal, exact?: number) {
    const encoding = response.headers.get('content-encoding');
    check(encoding === null || (encoding === 'gzip' && exact !== undefined));
    const sent = size(response.headers, 'content-length', max);
    const length = exact ?? sent;
    check(length > 0 && length <= max && (encoding !== null || sent === length));
    const reader = response.body?.getReader();
    if (!reader) throw new MapReadError(0);
    const bytes = new Uint8Array(length);
    let offset = 0;
    for (;;) {
        const { value, done } = await reader.read();
        signal.throwIfAborted();
        if (done) break;
        check(value.length <= length - offset);
        bytes.set(value, offset);
        offset += value.length;
    }
    check(offset === length);
    return bytes;
}

async function withRequest<T>(
    scene: AbortSignal,
    request: AbortSignal | undefined,
    run: (signal: AbortSignal) => Promise<T>,
) {
    scene.throwIfAborted();
    request?.throwIfAborted();
    const controller = new AbortController();
    const abort = () => controller.abort();
    scene.addEventListener('abort', abort);
    request?.addEventListener('abort', abort);
    const timer = window.setTimeout(abort, 12_000);
    try {
        return await run(controller.signal);
    } finally {
        window.clearTimeout(timer);
        scene.removeEventListener('abort', abort);
        request?.removeEventListener('abort', abort);
        controller.abort();
    }
}

type Resource = 'scene' | 'pin' | 'tile' | 'symbol' | 'media';

export type MapImages = Pick<Reader, 'tile' | 'symbol' | 'signal'>;
export type MapResources = MapImages & Pick<Reader, 'pin' | 'picture'>;
export const imageReads = Math.min(limits.bulk, limits.reads - 2);

/** One scene lifetime, including its in-flight requests. A new socket never reuses it. */
export class Reader {
    readonly #scene: number;
    readonly #lifetime = new AbortController();
    #invalid?: (status: number) => void;
    #metadata = false;
    #card?: Promise<unknown>;
    #bulk = 0;
    #waiting: (() => void)[] = [];

    constructor(scene: number, invalid: (status: number) => void) {
        this.#scene = scene;
        this.#invalid = invalid;
    }

    get signal(): AbortSignal {
        return this.#lifetime.signal;
    }

    close(): void {
        this.#invalid = undefined;
        this.#lifetime.abort();
    }

    /**
     * Takes a bulk slot. MapLibre frees one on abort, before the cancelled fetch settles here: wait instead of
     * refusing, and take it in the same step that sees it free.
     */
    async #turn(signal?: AbortSignal) {
        while (this.#bulk >= imageReads) {
            await new Promise<void>((resolve, reject) => {
                const stop = () => {
                    this.#waiting = this.#waiting.filter((other) => other !== wake);
                    this.signal.removeEventListener('abort', cancel);
                    signal?.removeEventListener('abort', cancel);
                };
                const wake = () => {
                    stop();
                    resolve();
                };
                const cancel = () => {
                    stop();
                    reject(signal?.aborted ? signal.reason : this.signal.reason);
                };
                this.#waiting.push(wake);
                this.signal.addEventListener('abort', cancel);
                signal?.addEventListener('abort', cancel);
            });
        }
        this.#bulk++;
    }

    async #read(kind: Resource, ids: number[], max: number, signal?: AbortSignal) {
        this.signal.throwIfAborted();
        signal?.throwIfAborted();
        check(valid(this.#scene) && ids.every(valid));
        const bulk = kind === 'tile' || kind === 'symbol' || kind === 'media';
        const metadata = kind === 'scene';
        if (metadata && this.#metadata) throw new MapReadError(503);
        // Keep room for a card while the viewport fills.
        if (bulk) {
            if (this.#bulk < imageReads) this.#bulk++;
            else await this.#turn(signal);
        }
        if (metadata) this.#metadata = true;
        try {
            return await withRequest(this.signal, signal, async (active) => {
                const response = await fetch(`/api/map/${this.#scene}/${kind}/${ids.join('/')}`, {
                    mode: 'same-origin',
                    credentials: 'same-origin',
                    cache: 'no-store',
                    redirect: 'error',
                    headers: metadata ? { 'X-Map-Gzip': '1' } : undefined,
                    signal: active,
                });
                active.throwIfAborted();
                if (response.status !== 200) {
                    if (response.status === 401 || response.status === 410)
                        this.#invalid?.(response.status);
                    throw new MapReadError(response.status);
                }
                const type = response.headers.get('content-type');
                if (kind === 'tile' || kind === 'media')
                    check(type === 'image/png' || type === 'image/jpeg' || type === 'image/webp');
                else if (kind === 'symbol') check(type === 'image/png');
                else
                    check(
                        type ===
                            (kind === 'scene' ? 'application/octet-stream' : 'application/json'),
                    );
                let exact: number | undefined;
                if (metadata) {
                    exact =
                        ids[0] === 0
                            ? Math.min(size(response.headers, 'x-map-bytes', limits.scene), max)
                            : max;
                }
                const bytes = await readBody(response, max, active, exact);
                active.throwIfAborted();
                return { bytes, headers: response.headers };
            });
        } finally {
            if (metadata) this.#metadata = false;
            if (bulk) {
                this.#bulk--;
                this.#waiting[0]?.();
            }
        }
    }

    async scene(): Promise<MapScene> {
        const first = await this.#read('scene', [0], limits.page);
        const total = size(first.headers, 'x-map-bytes', limits.scene);
        const pages = size(first.headers, 'x-map-pages', Math.ceil(limits.scene / limits.page));
        check(pages === Math.ceil(total / limits.page));
        const bytes = pages === 1 ? first.bytes : new Uint8Array(total);
        if (pages > 1) bytes.set(first.bytes);
        for (let page = 1; page < pages; page++) {
            const offset = page * limits.page;
            const length = Math.min(limits.page, total - offset);
            const part = await this.#read('scene', [page], length);
            bytes.set(part.bytes, offset);
        }
        this.signal.throwIfAborted();
        const scene = json<MapScene>(bytes);
        check(
            [
                scene.pins,
                scene.categories,
                scene.sets,
                scene.labels,
                scene.regions,
                scene.icons,
            ].every(Array.isArray),
        );
        return scene;
    }

    async pin(handle: number, signal?: AbortSignal): Promise<MapCard> {
        // Aborting the old selection doesn't synchronously free its HTTP slot.
        while (this.#card) {
            await this.#card.catch(() => {});
            signal?.throwIfAborted();
        }
        const card = this.#read('pin', [handle], limits.card, signal);
        this.#card = card;
        try {
            return json<MapCard>((await card).bytes);
        } finally {
            this.#card = undefined;
        }
    }

    async picture(pin: number, item: number, signal: AbortSignal) {
        const { bytes, headers } = await this.#read('media', [pin, item], limits.tile, signal);
        return new Blob([bytes], { type: headers.get('content-type')! });
    }

    async tile(set: number, z: number, x: number, y: number, signal?: AbortSignal) {
        return (await this.#read('tile', [set, z, x, y], limits.tile, signal)).bytes;
    }

    async symbol(handle: number, signal?: AbortSignal) {
        return (await this.#read('symbol', [handle], limits.card, signal)).bytes;
    }
}
