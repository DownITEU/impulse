import type { AddProtocolAction } from 'maplibre-gl';
import type { MapSet } from '@/api';
import { type MapImages, MapReadError } from '@/session/map';

const retries = [500, 1500];

export function pause(ms: number, signal: AbortSignal) {
    return new Promise<void>((resolve, reject) => {
        const cancel = () => {
            window.clearTimeout(timer);
            reject(signal.reason);
        };
        const timer = window.setTimeout(() => {
            signal.removeEventListener('abort', cancel);
            resolve();
        }, ms);
        signal.addEventListener('abort', cancel, { once: true });
    });
}

/** A busy PC answers 503 and a dropped connection fails as a TypeError: both pass. */
export async function patiently<T>(read: () => Promise<T>, signal: AbortSignal) {
    for (let attempt = 0; ; attempt++) {
        try {
            return await read();
        } catch (error) {
            const passing =
                error instanceof TypeError ||
                (error instanceof MapReadError && error.status === 503);
            const delay = retries[attempt];
            if (signal.aborted || !passing || delay === undefined) throw error;
            await pause(delay, signal);
        }
    }
}

export async function decode(
    bytes: Uint8Array<ArrayBuffer>,
    lifetime: AbortSignal,
    request?: AbortSignal,
) {
    lifetime.throwIfAborted();
    request?.throwIfAborted();
    const image = await createImageBitmap(new Blob([bytes]));
    if (lifetime.aborted || request?.aborted) {
        image.close();
        throw new DOMException('Cancelled', 'AbortError');
    }
    return image;
}

export function tiles(
    images: MapImages,
    set: number,
    { size, min, max }: MapSet,
    limit: number,
    lifetime = images.signal,
): AddProtocolAction {
    if (!Number.isInteger(size) || size < 1 || size > Math.min(limit, 4096))
        throw new Error('Unsupported texture size');
    return async ({ url }, { signal }) => {
        const key = /^\/(\d+)\/(\d+)\/(\d+)$/.exec(new URL(url).pathname);
        if (!key) throw new Error('Invalid tile');
        const z = Number(key[1]);
        const x = Number(key[2]);
        const y = Number(key[3]);
        if (z < min || z > max || x >= 2 ** z || y >= 2 ** z) throw new Error('Outside tile grid');
        const bytes = await patiently(() => images.tile(set, z, x, y, signal), signal);
        const image = await decode(bytes, lifetime, signal);
        if (image.width !== size || image.height !== size) {
            image.close();
            throw new Error('Unexpected image dimensions');
        }
        return { data: image };
    };
}
