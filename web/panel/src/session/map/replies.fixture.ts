import { vi } from 'vitest';
import type { MapScene } from '@/api';

export const scene: MapScene = {
    name: 'Bay',
    background: 0,
    categories: [],
    sets: [],
    labels: [],
    regions: [],
    icons: [],
    pins: [
        { at: [0, 0], name: 'Camp', group: null, icon: null, color: 0, above: null, mine: false },
    ],
};
export const cardData = { description_html: '', position: null, teleport: null, pictures: 0 };
export const fetchMap = vi.fn<(url: string, init: RequestInit) => Promise<Response>>();
export const bytes = (value: unknown) => new TextEncoder().encode(JSON.stringify(value));
export function reply(data: Uint8Array, type: string, extra: Record<string, string> = {}) {
    return new Response(new Uint8Array(data), {
        headers: { 'Content-Length': String(data.length), 'Content-Type': type, ...extra },
    });
}
export const json = (value: unknown) => reply(bytes(value), 'application/json');
export const page = (data = bytes(scene), total = data.length, pages = 1) =>
    reply(data, 'application/octet-stream', {
        'X-Map-Bytes': String(total),
        'X-Map-Pages': String(pages),
    });
export const status = (status: number) => new Response(null, { status });
export function deferred() {
    let finish!: (value: Response) => void;
    const promise = new Promise<Response>((resolve) => {
        finish = resolve;
    });
    return { promise, finish };
}
