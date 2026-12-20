import { afterEach, expect, it, vi } from 'vitest';
import { MapReadError } from '@/session/map';
import { rasters, sets } from '../../../demo/map';
import { decode, patiently, tiles } from './images';

afterEach(() => {
    vi.unstubAllGlobals();
    vi.useRealTimers();
});

it('asks a busy PC again a bounded number of times, but never a missing tile or a retired one', async () => {
    vi.useFakeTimers();
    const busy = vi.fn(async () => {
        throw new MapReadError(503);
    });
    const tile = new AbortController();
    const given = patiently(busy, tile.signal);
    const settled = expect(given).rejects.toMatchObject({ status: 503 });
    await vi.runAllTimersAsync();
    await settled;
    expect(busy).toHaveBeenCalledTimes(3);
    const missing = vi.fn(async () => {
        throw new MapReadError(404);
    });
    await expect(patiently(missing, tile.signal)).rejects.toMatchObject({ status: 404 });
    expect(missing).toHaveBeenCalledOnce();
    const waiting = patiently(busy, tile.signal);
    const retired = expect(waiting).rejects.toMatchObject({ name: 'AbortError' });
    await vi.advanceTimersByTimeAsync(1);
    tile.abort();
    await retired;
    expect(vi.getTimerCount()).toBe(0);
});

it('rejects 8192 and GPU-oversize metadata before reading or decoding', () => {
    const images = rasters(new AbortController().signal);
    vi.spyOn(images, 'tile');
    expect(() => tiles(images, 0, { ...sets[0]!, size: 8192 }, 16384)).toThrow();
    expect(() => tiles(images, 0, sets[0]!, 2048)).toThrow();
    expect(images.tile).not.toHaveBeenCalled();
});

it('reads the selected raster with XYZ rows unchanged, checks the decoded size and drops mismatches', async () => {
    const fetch = vi.fn(
        async () => new Response(new Uint8Array([1]), { headers: { 'content-length': '1' } }),
    );
    vi.stubGlobal('fetch', fetch);
    const image = { width: 256, height: 256, close: vi.fn() };
    vi.stubGlobal('createImageBitmap', async () => image);
    const images = rasters(new AbortController().signal);
    const load = (index: number, path: string) =>
        tiles(
            images,
            index,
            sets[index]!,
            4096,
        )({ url: `test://tile/${path}` }, new AbortController());
    await expect(load(1, '4/8/2')).resolves.toEqual({ data: image });
    expect(fetch).toHaveBeenCalledWith(
        './demo/terrain/4-8-2.jpg',
        expect.objectContaining({ credentials: 'omit' }),
    );
    expect(image.close).not.toHaveBeenCalled();
    await expect(load(2, '0/0/0')).rejects.toThrow('dimensions');
    expect(fetch).toHaveBeenCalledWith('./demo/terrain/2048.jpg', expect.anything());
    expect(image.close).toHaveBeenCalledOnce();
    await expect(load(2, '1/0/0')).rejects.toThrow('grid');
    expect(fetch).toHaveBeenCalledTimes(2);
});

it.each(['map', 'tile'])('closes a bitmap if its %s is retired during decode', async (kind) => {
    const image = { close: vi.fn() };
    const map = new AbortController();
    const tile = new AbortController();
    vi.stubGlobal('createImageBitmap', async () => image);
    const decoded = decode(new Uint8Array(1), map.signal, tile.signal);
    (kind === 'map' ? map : tile).abort();
    await expect(decoded).rejects.toMatchObject({ name: 'AbortError' });
    expect(image.close).toHaveBeenCalledOnce();
});
