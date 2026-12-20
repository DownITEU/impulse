import { expect, it, vi } from 'vitest';
import type { MapPlayer } from '@/api';
import { controls } from './controls';

const player: MapPlayer = {
    scene: 4,
    run: 8,
    route: 2,
    target: 7,
    at: [0.6, 0.5],
    bearing: null,
    height: false,
    tracks: true,
    teleports: true,
    distance: 122,
};

it('waits for both the Found result and a new list, in either order', () => {
    const screen = controls(vi.fn());
    screen.show(4);
    screen.receive({ type: 'map_player', player });
    screen.presented(1);
    screen.act(7, { type: 'found', on: true });
    screen.receive({ type: 'map_result', scene: 4, request: 1, ok: true, progress: 3 });
    screen.presented(2);
    screen.act(7, { type: 'found', on: true });
    expect(screen.pending.value?.request).toBe(1);
    screen.presented(3);
    expect(screen.pending.value).toBeUndefined();
    screen.act(7, { type: 'found', on: false });
    screen.presented(5);
    expect(screen.pending.value?.request).toBe(2);
    screen.receive({ type: 'map_result', scene: 4, request: 2, ok: true, progress: 4 });
    expect(screen.pending.value).toBeUndefined();
    screen.act(7, { type: 'found', on: true });
    screen.receive({ type: 'map_result', scene: 4, request: 3, ok: true, progress: 6 });
    screen.presented();
    expect(screen.pending.value).toBeUndefined();
});

it('keeps live demand separate from retention and retirement discards late results', () => {
    const send = vi.fn();
    const screen = controls(send);
    screen.show(4);
    screen.show(4);
    screen.receive({ type: 'map_player', player });
    screen.act(7, { type: 'stop', run: 8, route: 2 });
    screen.act(7, { type: 'teleport', run: 8 });
    expect(send).toHaveBeenCalledTimes(2);
    expect(send.mock.calls[1]?.[0]).toEqual({
        type: 'map_action',
        scene: 4,
        pin: 7,
        request: 1,
        action: { type: 'stop', run: 8, route: 2 },
    });
    screen.show();
    expect(send).toHaveBeenLastCalledWith({ type: 'map_active', scene: 4, on: false });
    screen.receive({ type: 'map_player', player });
    expect(screen.player.value).toBeUndefined();
    screen.show(5);
    screen.receive({ type: 'map_player', player: { ...player, scene: 5, run: 9 } });
    screen.act(7, { type: 'teleport', run: 8 });
    expect(screen.pending.value).toBeUndefined();
    screen.act(7, { type: 'found', on: true });
    screen.receive({ type: 'map_result', scene: 4, request: 1, ok: false, progress: null });
    expect(screen.pending.value?.request).toBe(2);
    screen.receive({ type: 'map_result', scene: 5, request: 2, ok: false, progress: null });
    expect(screen.result.value).toEqual({ pin: 7, ok: false });
});

it('is dismissed only by its controller and keeps what is in flight', () => {
    const screen = controls(vi.fn());
    screen.show(4);
    screen.receive({ type: 'map_player', player });
    screen.act(7, { type: 'teleport', run: 8 });
    screen.receive({ type: 'map_result', scene: 4, request: 1, ok: true, progress: null });
    expect(screen.result.value).toEqual({ pin: 7, ok: true });
    screen.act(7, { type: 'found', on: true });
    screen.dismiss();
    expect(screen.result.value).toBeUndefined();
    expect(screen.pending.value?.request).toBe(2);
});
