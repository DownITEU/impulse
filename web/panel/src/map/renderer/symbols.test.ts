import { Evented, type Map as MapLibre } from 'maplibre-gl';
import { afterEach, expect, it, vi } from 'vitest';
import { MapReadError } from '@/session/map';
import { rasters } from '../../../demo/map';
import { lookId } from './markers';
import { icons, symbols } from './symbols';

const decoded = vi.hoisted(() => ({
    late: undefined as AbortController | undefined,
    close: () => {},
}));
vi.mock('./images', async (actual) => ({
    ...(await actual<typeof import('./images')>()),
    decode: async () => {
        decoded.late?.abort();
        return { width: 1, height: 1, close: decoded.close };
    },
}));
vi.mock('./markers', async (actual) => ({
    ...(await actual<typeof import('./markers')>()),
    draw: vi.fn((look: { icon: number }, emblem?: object) => ({ look, emblem })),
}));

class Events extends Evented {}
const palette = { accent: '#000001', dark: '#000002', light: '#000003' };
const id = (icon: number, found = false) =>
    lookId({ icon, color: '#336699', level: 0, found, selected: false });

afterEach(() => {
    vi.useRealTimers();
    decoded.late = undefined;
});

function fixture() {
    const life = new AbortController();
    const images = rasters(life.signal);
    const read = vi.spyOn(images, 'symbol');
    const drawn = new Map<string, { emblem?: object }>();
    let resolve: ((id: string) => void) | null = null;
    const map = Object.assign(new Events(), {
        addImage: vi.fn((key: string, image: { emblem?: object }) => drawn.set(key, image)),
        updateImage: vi.fn((key: string, image: { emblem?: object }) => drawn.set(key, image)),
        hasImage: (key: string) => drawn.has(key),
        setMissingStyleImageResolver: (resolver: typeof resolve) => {
            resolve = resolver;
        },
    });
    const cache = icons(images, ['local', 'picture', 'picture', 'glyph', 'picture']);
    function attach() {
        const renderer = new AbortController();
        life.signal.addEventListener('abort', () => renderer.abort(), { once: true });
        symbols(map as unknown as MapLibre, cache, palette, 2, renderer.signal);
        return renderer;
    }
    const renderer = attach();
    const need = (key: string) => resolve?.(key);
    return {
        life,
        read,
        map,
        drawn,
        need,
        icon: cache.read,
        retry: cache.retry,
        filesCame: cache.filesCame,
        renderer,
        attach,
    };
}

it('draws a look at once and its icon once it comes, asking the PC once per icon', async () => {
    const { read, map, drawn, need } = fixture();
    read.mockResolvedValue(new Uint8Array([1]));
    need(id(4));
    need(id(4, true));
    need(id(-1));
    expect(drawn.get(id(4))?.emblem).toBeUndefined();
    expect(map.addImage).toHaveBeenCalledWith(id(4), expect.anything(), { pixelRatio: 2 });
    await vi.waitFor(() => expect(drawn.get(id(4, true))?.emblem).toBeDefined());
    expect(drawn.get(id(4))?.emblem).toBeDefined();
    expect(read).toHaveBeenCalledExactlyOnceWith(4, expect.any(AbortSignal));
    need(id(4, false).replace('|0|0', '|1|1'));
    expect(map.updateImage).toHaveBeenCalledTimes(2);
    need('not a pin');
    expect(map.addImage).toHaveBeenCalledTimes(4);
});

it('shares a decoded icon between a sidebar cell and the stage until teardown', async () => {
    const { icon, life, need, read, drawn, renderer, attach } = fixture();
    read.mockResolvedValue(new Uint8Array([1]));
    expect(icon(3)).toBeUndefined();
    need(id(3));
    await vi.waitFor(() => expect(icon(3)).toBeDefined());
    expect(icon(3)?.glyph).toBe(true);
    expect(icon(3)).toBe(drawn.get(id(3))?.emblem);
    renderer.abort();
    attach();
    need(id(3, true));
    expect(icon(3)).toBe(drawn.get(id(3, true))?.emblem);
    life.abort();
    expect(icon(3)).toBeUndefined();
    expect(read).toHaveBeenCalledOnce();
});

it('asks again only while the PC is busy, with a bound and no timer after retirement', async () => {
    vi.useFakeTimers();
    const { life, read, drawn, need } = fixture();
    read.mockImplementation(async (icon) => {
        throw new MapReadError(icon === 1 ? 404 : 503);
    });
    need(id(1));
    need(id(2));
    await vi.runAllTimersAsync();
    expect(read.mock.calls.map(([icon]) => icon)).toEqual([1, 2, 2, 2, 2]);
    expect(drawn.get(id(2))?.emblem).toBeUndefined();
    need(id(3));
    await vi.advanceTimersByTimeAsync(1);
    life.abort();
    expect(vi.getTimerCount()).toBe(0);
    need(id(5));
    expect(read).not.toHaveBeenCalledWith(5, expect.anything());
});

it('retries a transport failure on request but keeps definitive absences', async () => {
    vi.useFakeTimers();
    const { icon, read, retry, life } = fixture();
    read.mockImplementation(async (id) => {
        throw id === 1 ? new TypeError('offline') : new MapReadError(404);
    });
    icon(1);
    icon(2);
    await vi.runAllTimersAsync();
    expect(read).toHaveBeenCalledTimes(5);
    read.mockResolvedValue(new Uint8Array([1]));
    retry();
    await vi.runAllTimersAsync();
    expect(icon(1)).toBeTruthy();
    expect(icon(2)).toBeNull();
    expect(read).toHaveBeenCalledTimes(6);
    life.abort();
});

it('refreshes missing local pictures after sync without retrying built-in icons', async () => {
    const { icon, read, need, drawn, filesCame, life } = fixture();
    read.mockRejectedValue(new MapReadError(404));
    need(id(0));
    need(id(1));
    await vi.waitFor(() => expect(icon(1)).toBeNull());
    need(id(0, true));
    read.mockResolvedValue(new Uint8Array([1]));
    filesCame();
    await vi.waitFor(() => expect(icon(0)?.glyph).toBe(false));
    expect(drawn.get(id(0))?.emblem).toBe(icon(0));
    expect(drawn.get(id(0, true))?.emblem).toBe(icon(0));
    filesCame();
    expect(read.mock.calls.map(([icon]) => icon)).toEqual([0, 1, 0]);
    expect(icon(1)).toBeNull();
    life.abort();
});

it('retries a local miss that finishes after the sync notice', async () => {
    const { icon, read, filesCame, life } = fixture();
    read.mockRejectedValueOnce(new MapReadError(404)).mockResolvedValue(new Uint8Array([1]));
    icon(0);
    filesCame();
    await vi.waitFor(() => expect(icon(0)?.glyph).toBe(false));
    expect(read).toHaveBeenCalledTimes(2);
    life.abort();
});

it('closes an icon decoded as the map retires, never drawing it', async () => {
    const { life, read, map, need } = fixture();
    const close = vi.fn();
    Object.assign(decoded, { late: life, close });
    read.mockResolvedValue(new Uint8Array([1]));
    need(id(4));
    await vi.waitFor(() => expect(close).toHaveBeenCalledOnce());
    expect(map.updateImage).not.toHaveBeenCalled();
});
