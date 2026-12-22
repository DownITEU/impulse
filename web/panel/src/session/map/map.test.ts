import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { effectScope, ref } from 'vue';

import {
    type Command,
    MAP_LIMITS as limits,
    type MapList,
    type MapPlayer,
    VERSION,
    type View,
} from '@/api';

import { answerLocally, receive } from '../store';
import { openMap } from './index';
import {
    bytes,
    cardData,
    deferred,
    fetchMap,
    json,
    page,
    reply,
    scene,
    status,
} from './replies.fixture';

const marked = 'AQ==';
const unmarked = 'AA==';
const markedPins = new Set([0]);
const noPins = new Set<number>();
const stationary: MapPlayer = {
    scene: 7,
    run: 3,
    tracks: true,
    teleports: true,
    at: [0.5, 0.5],
    bearing: null,
    height: true,
    route: 0,
    target: null,
    distance: null,
};
const sent: Command[] = [];
const watchCommand = { type: 'watch_map', game: 0 };
const leave = { type: 'watch_map', game: null };
const offer = (game: number, chosen = 0): View => ({
    type: 'maps',
    game,
    maps: ['Bay', 'Cave'],
    chosen,
});
/** One bit per pin, lowest first, as the app sends it. */
function encodeBits(length: number, on: number[]) {
    const data = new Uint8Array(Math.ceil(length / 8));
    for (const at of on) data[at >> 3]! |= 1 << (at & 7);
    return btoa(String.fromCharCode(...data));
}
const list = (scene: number, progress: number): MapList => ({
    scene,
    progress,
    places: 'AQ==',
    stage: null,
    tally: [0, 1],
    groups: [],
    hidden: '',
    regions: '',
    teleport_only: false,
    teleports: false,
    pins: true,
    query: '',
    scope: null,
    look: { labels: true, regions: true, clusters: true },
    set: 0,
    available: [0, 1],
    views: [],
    packs: [],
    view: { kind: 'builtin', view: 'everything' },
    changed: false,
});
const state = (scene: number, progress: number, found = unmarked, notes = 0): View => ({
    type: 'map_state',
    game: 0,
    map: { status: 'ready', scene, progress, base: 1, found, notes, files: 0 },
});
/** The state, then the socket's list counted over it, as the PC sends them. */
function ready(scene: number, progress: number, found = unmarked) {
    receive(state(scene, progress, found));
    receive({ type: 'map_list', list: list(scene, progress) });
}

let map: ReturnType<typeof openMap>;

beforeEach(() => {
    sent.length = 0;
    vi.stubGlobal('fetch', fetchMap.mockReset());
    answerLocally((command) => sent.push(command));
    receive({ type: 'hello', version: VERSION });
    receive(offer(0));
    map = openMap(0);
});

afterEach(() => {
    map.close();
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
});

async function loaded() {
    await vi.waitFor(() => expect(map.view.value.status).toBe('ready'));
    const value = map.view.value;
    if (value.status !== 'ready') throw new Error('not ready');
    return value;
}

it('asks only for another map by its tab, and watches again for the new scene', async () => {
    fetchMap.mockResolvedValueOnce(page());
    ready(7, 1);
    await loaded();
    sent.length = 0;
    map.choose(0);
    map.choose(1);
    const chose = { type: 'choose_map', game: 0, map: 1, name: 'Cave' };
    expect(sent).toEqual([chose]);
    receive(offer(0, 1));
    // The app keeps the watch of the same game; what is shown stays until its state names the new scene.
    expect([sent, map.view.value.status]).toEqual([[chose, watchCommand], 'ready']);
    fetchMap.mockResolvedValueOnce(page());
    receive(state(8, 2));
    expect(map.view.value.status).toBe('loading');
    receive({ type: 'map_list', list: list(8, 2) });
    expect((await loaded()).id).toBe(8);
});

it('reads one bounded inline picture per item and nothing else of media', async () => {
    fetchMap.mockResolvedValueOnce(page());
    ready(7, 1);
    const { resources } = await loaded();
    const first = new AbortController();
    fetchMap.mockResolvedValueOnce(reply(new Uint8Array([1]), 'image/webp'));
    expect((await resources.picture(0, 3, first.signal)).type).toBe('image/webp');
    expect(fetchMap.mock.calls.at(-1)?.[0]).toBe('/api/map/7/media/0/3');
    fetchMap.mockResolvedValueOnce(reply(new Uint8Array([1]), 'text/html'));
    await expect(resources.picture(0, 3, first.signal)).rejects.toThrow();
    fetchMap.mockResolvedValueOnce(
        reply(new Uint8Array([1]), 'image/png', { 'Content-Length': String(limits.tile + 1) }),
    );
    await expect(resources.picture(0, 4, first.signal)).rejects.toThrow();
    expect('clip' in resources).toBe(false);
    expect(fetchMap.mock.calls.slice(1).map(([url]) => url)).toEqual([
        '/api/map/7/media/0/3',
        '/api/map/7/media/0/3',
        '/api/map/7/media/0/4',
    ]);
    expect(sent.map((command) => command.type)).toEqual(['watch_map', 'map_active']);
});

it('decodes a split UTF-8 sequence once and shows the newest Found once the scene is read', async () => {
    const prefix = limits.page - '{"name":"'.length - 1;
    const data = bytes({ ...scene, name: `${'x'.repeat(prefix)}я` });
    expect(data[limits.page - 1]).toBe(0xd1);
    fetchMap
        .mockResolvedValueOnce(page(data.slice(0, limits.page), data.length, 2))
        .mockResolvedValueOnce(page(data.slice(limits.page)));
    ready(4, 1);
    ready(4, 2, marked);
    const result = await loaded();
    expect(result.scene.name.endsWith('я')).toBe(true);
    expect([result.progress, result.found]).toEqual([2, markedPins]);
    expect(fetchMap.mock.calls.map(([url]) => url)).toEqual([
        '/api/map/4/scene/0',
        '/api/map/4/scene/1',
    ]);
    expect(sent).toEqual([watchCommand, { type: 'map_active', scene: 4, on: true }]);
});

it('shows scene, Found and list only when they match, and keeps the last match while pending', async () => {
    fetchMap.mockResolvedValueOnce(page());
    ready(1, 1);
    const first = await loaded();
    expect([first.list.progress, first.found, first.notes, first.files]).toEqual([1, noPins, 0, 0]);
    receive(state(1, 2, marked, 3));
    expect(map.view.value).toBe(first);
    receive({ type: 'map_list', list: list(2, 2) });
    expect(map.view.value).toBe(first);
    receive({ type: 'map_list', list: list(1, 2) });
    expect(map.view.value).toMatchObject({ found: markedPins, progress: 2, notes: 3, files: 0 });
    receive(state(1, 3, unmarked, 4));
    expect(map.view.value).toMatchObject({ progress: 2, found: markedPins });
    receive({ type: 'map_list', list: list(1, 3) });
    expect(map.view.value).toMatchObject({ found: noPins, notes: 4, list: { progress: 3 } });
    const shown = await loaded();
    expect(shown.resources).toBe(first.resources);
    expect(fetchMap).toHaveBeenCalledTimes(1);
    map.command({ type: 'teleport_only', on: true });
    expect(sent.at(-1)).toEqual({
        type: 'map',
        scene: 1,
        command: { type: 'teleport_only', on: true },
    });
});

it.each([
    ['a bit past the last pin', 'Ag=='],
    ['a missing byte', ''],
    ['an extra byte', 'AAA='],
    ['non-canonical padding bits', 'AB=='],
    ['bad base64', '!!'],
])('refuses a Found with %s for the scene', async (_, found) => {
    fetchMap.mockResolvedValueOnce(page());
    ready(1, 1, found);
    await vi.waitFor(() => expect(map.view.value.status).toBe('failed'));
});

it('has no progress read, retry or error of its own', async () => {
    fetchMap.mockResolvedValueOnce(page());
    ready(1, 1);
    await loaded();
    ready(1, 2, marked);
    expect(map.view.value).toMatchObject({ progress: 2, found: markedPins });
    expect(fetchMap).toHaveBeenCalledTimes(1);
    expect(fetchMap.mock.calls.every(([url]) => url.includes('/scene/'))).toBe(true);
    expect('progressFailed' in map.view.value).toBe(false);
});

it('ignores a late entry for another game and releases the watch on scope disposal', () => {
    const scope = effectScope();
    map = scope.run(() => openMap(0))!;
    const stale = openMap(1);
    expect(stale.view.value.status).toBe('closed');
    stale.close();
    expect(map.view.value.status).toBe('loading');
    scope.stop();
    expect(map.view.value.status).toBe('closed');
    expect(sent).toEqual([watchCommand, leave, watchCommand, leave]);
});

it('keeps the reader, view, player and pending Found on a same-game renewal, and rewatches', async () => {
    fetchMap.mockResolvedValueOnce(page());
    ready(7, 1);
    const shown = await loaded();
    receive({ type: 'map_player', player: stationary });
    sent.length = 0;
    receive(offer(0, 1));
    expect(sent).toEqual([watchCommand]);
    expect(map.view.value).toBe(shown);
    expect(shown.resources.signal.aborted).toBe(false);
    expect(map.control.player.value).toEqual(stationary);
    // The player stands still: nothing replays it, yet Found still goes out.
    map.control.act(0, { type: 'found', on: true });
    expect(sent.at(-1)).toMatchObject({ type: 'map_action', scene: 7, request: 1 });
    // The app replays state and list for the kept watch.
    ready(7, 1);
    expect(map.view.value).toMatchObject({ id: 7, resources: shown.resources });
    expect(map.control.player.value).toEqual(stationary);
    expect(map.control.pending.value?.request).toBe(1);
    receive({ type: 'map_result', scene: 7, request: 1, ok: true, progress: null });
    expect(map.control.pending.value).toBeUndefined();
    receive(offer(0, 1));
    map.control.act(0, { type: 'found', on: false });
    expect(sent.at(-1)).toMatchObject({ type: 'map_action', scene: 7, request: 2 });
    expect(sent.filter((command) => command.type === 'watch_map')).toEqual([
        watchCommand,
        watchCommand,
    ]);
    expect(fetchMap).toHaveBeenCalledTimes(1);
});

it('drops the view, player and pending action on a scene switch, a hide and a leave', async () => {
    fetchMap.mockResolvedValueOnce(page()).mockResolvedValueOnce(page());
    ready(7, 1);
    const shown = await loaded();
    receive({ type: 'map_player', player: stationary });
    map.control.act(0, { type: 'found', on: true });
    expect(map.control.pending.value).toBeDefined();
    receive(offer(0, 1));
    receive(state(8, 2));
    expect(map.view.value.status).toBe('loading');
    expect(shown.resources.signal.aborted).toBe(true);
    expect(map.control.pending.value).toBeUndefined();
    expect(map.control.player.value).toBeUndefined();
    receive({ type: 'map_list', list: list(8, 2) });
    const second = await loaded();
    expect(second.id).toBe(8);
    receive({ type: 'map_player', player: { ...stationary, scene: 8 } });
    expect(map.control.player.value?.scene).toBe(8);
    window.dispatchEvent(new Event('pagehide'));
    expect(map.view.value.status).toBe('idle');
    expect(second.resources.signal.aborted).toBe(true);
    expect(map.control.player.value).toBeUndefined();
    window.dispatchEvent(new Event('pageshow'));
    expect(map.view.value.status).toBe('loading');
    receive(offer(1));
    expect(map.view.value.status).toBe('closed');
});

it('leaves a result to its controller: the view never writes or clears it', async () => {
    fetchMap.mockResolvedValueOnce(page());
    ready(7, 1);
    await loaded();
    receive({ type: 'map_player', player: stationary });
    map.control.act(0, { type: 'teleport', run: 3 });
    receive({ type: 'map_result', scene: 7, request: 1, ok: true, progress: null });
    expect(map.control.result.value).toEqual({ pin: 0, ok: true });
    ready(7, 2, marked);
    expect(map.control.result.value).toEqual({ pin: 0, ok: true });
    map.control.dismiss();
    expect(map.control.result.value).toBeUndefined();
});

it('cancels stale pages and cards on replacement, background, exit and a new game', async () => {
    const slow = deferred();
    fetchMap.mockReturnValueOnce(slow.promise).mockResolvedValueOnce(page());
    ready(1, 1);
    ready(2, 1);
    expect(fetchMap.mock.calls[0]?.[1].signal?.aborted).toBe(true);
    slow.finish(status(401));
    const { resources } = await loaded();
    const card = deferred();
    fetchMap.mockReturnValueOnce(card.promise);
    const result = resources.pin(0);
    window.dispatchEvent(new Event('pagehide'));
    expect(resources.signal.aborted).toBe(true);
    expect(map.view.value.status).toBe('idle');
    expect(sent).toEqual([watchCommand, { type: 'map_active', scene: 2, on: true }, leave]);
    ready(2, 1);
    card.finish(json(cardData));
    await expect(result).rejects.toMatchObject({ name: 'AbortError' });
    await expect(resources.symbol(0)).rejects.toMatchObject({ name: 'AbortError' });
    window.dispatchEvent(new Event('pageshow'));
    expect(sent.filter((command) => command.type === 'watch_map')).toEqual([
        watchCommand,
        leave,
        watchCommand,
    ]);
    expect(map.view.value.status).toBe('loading');
    const old = map;
    map = openMap(0);
    expect(old.view.value.status).toBe('closed');
    old.close();
    expect(sent.filter((command) => command.type === 'watch_map')).toEqual([
        watchCommand,
        leave,
        watchCommand,
        leave,
        watchCommand,
    ]);
    receive(offer(1));
    expect(map.view.value.status).toBe('closed');
    expect(fetchMap).toHaveBeenCalledTimes(3);
});

it('bounds resources, keeps room for a card and ends access on 401', async () => {
    fetchMap.mockResolvedValueOnce(page());
    ready(1, 1);
    const { resources } = await loaded();
    const slow = deferred();
    fetchMap.mockImplementation(() => slow.promise.then((response) => response.clone()));
    const tiles = Array.from({ length: limits.reads - 2 }, (_, i) => resources.tile(0, 2, i, 1));
    // A full slot queues an image; a cancelled one leaves the queue.
    const queued = resources.symbol(1);
    const cancelled = new AbortController();
    const dropped = resources.symbol(2, cancelled.signal);
    cancelled.abort();
    await expect(dropped).rejects.toMatchObject({ name: 'AbortError' });
    expect(fetchMap).toHaveBeenCalledTimes(1 + tiles.length);
    fetchMap.mockResolvedValueOnce(json(cardData));
    ready(1, 2, marked);
    await expect(resources.pin(0)).resolves.toEqual(cardData);
    expect(map.view.value).toMatchObject({ progress: 2, found: markedPins });
    slow.finish(reply(new Uint8Array([1]), 'image/png'));
    await Promise.all(tiles);
    await expect(queued).resolves.toEqual(new Uint8Array([1]));
    expect(fetchMap.mock.calls.filter(([url]) => String(url).includes('/symbol/'))).toHaveLength(1);
    expect(fetchMap.mock.calls[1]).toMatchObject([
        '/api/map/1/tile/0/2/0/1',
        { mode: 'same-origin', redirect: 'error', cache: 'no-store' },
    ]);
    await expect(resources.pin(-1)).rejects.toThrow();
    fetchMap.mockResolvedValueOnce(status(401));
    await expect(resources.pin(0)).rejects.toMatchObject({ status: 401 });
    expect(map.view.value.status).toBe('closed');
    expect(resources.signal.aborted).toBe(true);
});

it('can reacquire the same scene after a queued frame races a renewed watch', async () => {
    window.dispatchEvent(new Event('pagehide'));
    window.dispatchEvent(new Event('pageshow'));
    fetchMap.mockResolvedValueOnce(status(410)).mockResolvedValueOnce(page());
    ready(5, 1);
    await vi.waitFor(() =>
        expect(sent.filter((command) => command.type === 'watch_map')).toEqual([
            watchCommand,
            leave,
            watchCommand,
            watchCommand,
        ]),
    );
    ready(5, 1, marked);
    expect((await loaded()).found).toEqual(markedPins);
});

it('only retries the same retired scene once', async () => {
    fetchMap.mockResolvedValueOnce(status(410)).mockResolvedValueOnce(status(410));
    ready(5, 1);
    await vi.waitFor(() => expect(sent).toEqual([watchCommand, watchCommand]));
    ready(5, 2);
    await vi.waitFor(() => expect(map.view.value.status).toBe('failed'));
    expect(fetchMap).toHaveBeenCalledTimes(2);
    expect(sent).toEqual([watchCommand, watchCommand]);
    fetchMap.mockResolvedValueOnce(page());
    ready(6, 1, marked);
    expect((await loaded()).found).toEqual(markedPins);
});

it('assembles 10000 pins, fails on a busy scene and reads again only on retry', async () => {
    const pins = Array.from({ length: 10_000 }, (_, i) => ({
        ...scene.pins[0],
        at: [i / 10_001, (10_000 - i) / 10_001],
        name: `Camp ${i}`,
    }));
    const data = bytes({ ...scene, pins });
    const pages = Math.ceil(data.length / limits.page);
    expect(pages).toBeGreaterThan(1);
    const found = encodeBits(pins.length, [9999]);
    fetchMap.mockResolvedValueOnce(status(503));
    ready(5, 1, found);
    await vi.waitFor(() => expect(map.view.value.status).toBe('failed'));
    for (let n = 0; n < pages; n++) {
        fetchMap.mockResolvedValueOnce(
            page(data.slice(n * limits.page, (n + 1) * limits.page), data.length, pages),
        );
    }
    map.retry();
    expect(map.view.value.status).toBe('loading');
    ready(5, 1, found);
    const result = await loaded();
    expect(result.scene.pins.at(-1)?.name).toBe('Camp 9999');
    expect(result.found).toEqual(new Set([9999]));
    ready(5, 2, found);
    expect((await loaded()).found).toBe(result.found);
    expect(fetchMap).toHaveBeenCalledTimes(pages + 1);
    sent.length = 0;
    visibility('hidden');
    expect(result.resources.signal.aborted).toBe(false);
    visibility('visible');
    expect((await loaded()).resources).toBe(result.resources);
    expect(fetchMap).toHaveBeenCalledTimes(pages + 1);
    expect(sent).toEqual([
        { type: 'map_active', scene: 5, on: false },
        { type: 'map_active', scene: 5, on: true },
    ]);
});

function visibility(state: DocumentVisibilityState) {
    vi.spyOn(document, 'visibilityState', 'get').mockReturnValue(state);
    document.dispatchEvent(new Event('visibilitychange'));
}

it('keeps the trainer inactive across tab switches and resumes with the latest Found', async () => {
    const active = ref(false);
    map = openMap(0, () => active.value);
    fetchMap.mockResolvedValueOnce(page());
    ready(7, 1);
    const { resources } = await loaded();
    sent.length = 0;
    visibility('hidden');
    ready(7, 2, marked);
    visibility('visible');
    expect(map.view.value).toMatchObject({ resources, found: markedPins, progress: 2 });
    expect(sent).toEqual([]);
    active.value = true;
    expect(sent).toEqual([{ type: 'map_active', scene: 7, on: true }]);
});

it('renews a hidden watch but defers reading a replacement scene until visible', async () => {
    fetchMap.mockResolvedValueOnce(page()).mockResolvedValueOnce(page());
    ready(7, 1);
    const { resources } = await loaded();
    receive({ type: 'map_player', player: stationary });
    visibility('hidden');
    expect(map.control.player.value).toBeUndefined();
    sent.length = 0;
    receive(offer(0));
    ready(7, 2, marked);
    expect(resources.signal.aborted).toBe(false);
    expect(sent).toEqual([watchCommand]);
    ready(8, 1);
    expect(resources.signal.aborted).toBe(true);
    expect(map.view.value.status).toBe('idle');
    expect(sent).toEqual([watchCommand, leave]);
    expect(fetchMap).toHaveBeenCalledTimes(1);
    visibility('visible');
    expect(sent.at(-1)).toEqual(watchCommand);
    ready(8, 1);
    expect((await loaded()).id).toBe(8);
});
