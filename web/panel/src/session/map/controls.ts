import { computed, shallowRef } from 'vue';
import type { Command, MapAction, MapPlayer, View } from '@/api';

type Control = Extract<Command, { type: 'map_active' | 'map_action' }>;
type Request = Extract<Control, { type: 'map_action' }>;
export type MapControls = ReturnType<typeof controls>;

/** One action in flight, even when switching between pins. No optimistic changes or replays. */
export function controls(send: (command: Control) => void) {
    const player = shallowRef<MapPlayer>();
    const pending = shallowRef<Request>();
    const result = shallowRef<{ pin: number; ok: boolean }>();
    let scene: number | undefined;
    let request = 0;
    let progress: number | undefined;
    let waitingFor: number | undefined;

    // A desktop edit can arrive before the list that includes our own Found action.
    function presented(revision?: number) {
        progress = revision;
        if (waitingFor !== undefined && (revision === undefined || revision >= waitingFor)) {
            waitingFor = undefined;
            pending.value = undefined;
        }
    }

    function show(next?: number) {
        if (scene === next) return;
        if (scene !== undefined) send({ type: 'map_active', scene, on: false });
        scene = next;
        player.value = undefined;
        waitingFor = undefined;
        pending.value = undefined;
        result.value = undefined;
        if (scene !== undefined) send({ type: 'map_active', scene, on: true });
    }

    function receive(view: Extract<View, { type: 'map_player' | 'map_result' }>) {
        if (view.type === 'map_player') {
            if (view.player.scene === scene) player.value = view.player;
            return;
        }
        const sent = pending.value;
        if (!sent || view.scene !== scene || sent.request !== view.request) return;
        if (
            view.ok &&
            view.progress !== null &&
            progress !== undefined &&
            progress < view.progress
        ) {
            waitingFor = view.progress;
            return;
        }
        pending.value = undefined;
        if ('run' in sent.action && sent.action.run !== player.value?.run) return;
        if (!view.ok || sent.action.type === 'teleport')
            result.value = { pin: sent.pin, ok: view.ok };
    }

    function act(pin: number, action: MapAction) {
        if (pending.value || scene === undefined || !player.value) return;
        if ('run' in action && action.run !== player.value.run) return;
        result.value = undefined;
        pending.value = { type: 'map_action', scene, pin, action, request: ++request };
        send(pending.value);
    }

    /** A card closes or changes: its outcome is no longer news. A request in flight stays. */
    function dismiss() {
        result.value = undefined;
    }
    return {
        show,
        act,
        receive,
        presented,
        dismiss,
        player,
        pending,
        result: computed(() => result.value),
    };
}
