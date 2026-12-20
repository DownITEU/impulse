import { type Ref, ref, shallowRef, watch } from 'vue';
import { useSession } from '@/session/store';
import type { Camera, render } from './render';
import type { Stage } from './style';
import { icons } from './symbols';

type Ground = Pick<Parameters<typeof render>[1], 'scene' | 'images' | 'show'>;
// A pending worker can retain the reason's stack, so create it outside the scene.
const retired = new DOMException('Map retired', 'AbortError');

/** One GPU lifetime per ground, shorter than the scene. */
export function usePlane(
    host: Readonly<Ref<HTMLElement | null>>,
    set: Ref<number>,
    ground: Ground,
    stage: Readonly<Ref<Stage>>,
) {
    const view = shallowRef<Awaited<ReturnType<typeof render>>>();
    const status = ref<'loading' | 'ready' | 'failed'>('loading');
    const missing = ref(false);
    const following = ref(false);
    const tilted = ref(false);
    const attempt = ref(0);
    const scene = ground.images.signal;
    const cache = icons(ground.images, ground.scene.icons);
    let camera: Camera | undefined;
    let recovered = false;
    const session = useSession();
    // Markers and groups are drawn in the theme's colors once per renderer.
    watch(
        [host, set, attempt, () => session.theme],
        async ([element, index], _, cleanup) => {
            if (!element || scene.aborted) return;
            const life = new AbortController();
            const { signal } = life;
            function retire() {
                scene.removeEventListener('abort', retire);
                camera = view.value?.camera() ?? camera;
                view.value = undefined;
                life.abort(retired);
            }
            scene.addEventListener('abort', retire, { once: true });
            cleanup(retire);
            status.value = 'loading';
            missing.value = false;
            function failed() {
                if (signal.aborted) return;
                status.value = 'failed';
                retire();
            }
            try {
                const { render } = await import('./render');
                if (signal.aborted) return;
                const controls = await render(element, {
                    ...ground,
                    icons: cache,
                    pan() {
                        following.value = false;
                    },
                    tilted(active) {
                        tilted.value = active;
                    },
                    camera,
                    signal,
                    set: index,
                    stage: stage.value,
                    ready() {
                        if (!signal.aborted) status.value = 'ready';
                    },
                    lost() {
                        if (signal.aborted) return;
                        if (recovered) return failed();
                        recovered = true;
                        attempt.value++;
                    },
                    failed,
                    missing() {
                        missing.value = true;
                    },
                });
                if (!signal.aborted) view.value = controls;
            } catch {
                failed();
            }
        },
        { flush: 'post' },
    );
    watch([view, status, stage], ([controls, state, next]) => {
        if (state === 'ready') controls?.update(next);
    });
    function retry() {
        cache.retry();
        attempt.value++;
    }
    return {
        view,
        status,
        missing,
        retry,
        icon: cache.read,
        filesCame: cache.filesCame,
        following,
        tilted,
    };
}
