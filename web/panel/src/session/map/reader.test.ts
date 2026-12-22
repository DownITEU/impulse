import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { MAP_LIMITS as limits } from '@/api';
import { Reader } from './reader';
import { bytes, cardData, deferred, fetchMap, json, page, reply, scene } from './replies.fixture';

beforeEach(() => {
    vi.stubGlobal('fetch', fetchMap.mockReset());
});

afterEach(() => {
    vi.unstubAllGlobals();
});

it('hands a cancelled card slot to only the latest selection while both image slots are busy', async () => {
    const reader = new Reader(7, vi.fn());
    const tile = deferred();
    const first = deferred();
    const image = () => tile.promise.then((r) => r.clone());
    fetchMap
        .mockImplementationOnce(image)
        .mockImplementationOnce(image)
        .mockReturnValueOnce(first.promise)
        .mockResolvedValueOnce(json(cardData));
    const tiles = [reader.tile(0, 1, 0, 0), reader.tile(0, 1, 0, 1)];
    const a = new AbortController();
    const b = new AbortController();
    const old = reader.pin(0, a.signal);
    a.abort();
    const skipped = reader.pin(1, b.signal);
    b.abort();
    const latest = reader.pin(2);
    expect(fetchMap).toHaveBeenCalledTimes(3);
    first.finish(json(cardData));
    await expect(old).rejects.toMatchObject({ name: 'AbortError' });
    await expect(skipped).rejects.toMatchObject({ name: 'AbortError' });
    await expect(latest).resolves.toEqual(cardData);
    expect(fetchMap.mock.calls[3]?.[0]).toBe('/api/map/7/pin/2');
    tile.finish(reply(new Uint8Array([1]), 'image/png'));
    await Promise.all(tiles);
});

it('rejects oversized, inconsistent and truncated pages before reading a second page', async () => {
    const reader = new Reader(1, vi.fn());
    for (const bad of [
        page(bytes(scene), limits.scene + 1),
        page(bytes(scene), 10, 3),
        reply(bytes(scene), 'application/octet-stream', { 'Content-Length': '3' }),
        reply(bytes(scene), 'application/octet-stream', {
            'Content-Length': String(limits.page + 1),
        }),
        page(bytes(scene), limits.page + 1, 2),
    ]) {
        fetchMap.mockResolvedValueOnce(bad);
        await expect(reader.scene()).rejects.toThrow();
    }
    expect(fetchMap.mock.calls.every(([url]) => url.endsWith('/scene/0'))).toBe(true);
});

it('asks for gzip scene pages only and checks their decoded length against the headers', async () => {
    const reader = new Reader(1, vi.fn());
    const data = bytes(scene);
    const packed = (decoded: Uint8Array, total: number, extra: Record<string, string> = {}) =>
        reply(decoded, 'application/octet-stream', {
            'Content-Length': '12',
            'Content-Encoding': 'gzip',
            'X-Map-Bytes': String(total),
            'X-Map-Pages': '1',
            ...extra,
        });
    fetchMap.mockResolvedValueOnce(packed(data, data.length));
    await expect(reader.scene()).resolves.toEqual(scene);
    expect(fetchMap.mock.calls[0]?.[1].headers).toEqual({ 'X-Map-Gzip': '1' });
    for (const bad of [
        packed(data, data.length + 1),
        packed(data.slice(1), data.length),
        packed(data, data.length, { 'Content-Encoding': 'br' }),
        packed(data, data.length, { 'Content-Length': String(limits.page + 1) }),
    ]) {
        fetchMap.mockResolvedValueOnce(bad);
        await expect(reader.scene()).rejects.toThrow();
    }
    fetchMap.mockResolvedValueOnce(
        reply(bytes(cardData), 'application/json', { 'Content-Encoding': 'gzip' }),
    );
    await expect(reader.pin(0)).rejects.toThrow();
    expect(fetchMap.mock.calls.at(-1)?.[1].headers).toBeUndefined();
});

it('reads a later gzip page by its exact decoded length', async () => {
    const reader = new Reader(1, vi.fn());
    const data = bytes(scene);
    const first = new Uint8Array(limits.page).fill(32);
    first.set(data.subarray(0, 1), limits.page - 1);
    const last = data.subarray(1);
    function respond(tail: Uint8Array) {
        fetchMap
            .mockResolvedValueOnce(page(first, limits.page + last.length, 2))
            .mockResolvedValueOnce(
                reply(tail, 'application/octet-stream', {
                    'Content-Length': '12',
                    'Content-Encoding': 'gzip',
                }),
            );
    }
    respond(last);
    await expect(reader.scene()).resolves.toEqual(scene);
    expect(fetchMap.mock.calls[1]?.[1].headers).toEqual({ 'X-Map-Gzip': '1' });
    respond(last.subarray(1));
    await expect(reader.scene()).rejects.toThrow(/Map read/);
});
