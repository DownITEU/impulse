import { onScopeDispose, ref, watch } from 'vue';
import { setBackHandler } from '@/shared/shell';

/**
 * Forward and entries from before a reload never restore private content. `kept`: the game whose map stays
 * mounted behind the trainer, so going back to it is instant.
 */
export function mapNavigation() {
    const page = performance.timeOrigin;
    const active = ref<number | null>(null);
    const kept = ref<number | null>(null);
    const detail = ref(false);
    const confirming = ref(false);
    let depth = 0;
    let returning = false;
    function reconcile() {
        if (returning || location.hash) return;
        const target = active.value === null ? 0 : !detail.value ? 1 : confirming.value ? 3 : 2;
        if (depth > target) {
            returning = true;
            history.go(target - depth);
        } else while (depth < target) history.pushState({ page, mapDepth: ++depth }, '');
    }
    function close() {
        confirming.value = false;
        detail.value = false;
        active.value = null;
    }
    function drop() {
        close();
        kept.value = null;
    }
    function back() {
        if (returning) return true;
        if (active.value === null) return false;
        if (confirming.value) confirming.value = false;
        else if (detail.value) detail.value = false;
        else close();
        return true;
    }
    function onKey(e: KeyboardEvent) {
        if (e.key !== 'Escape') return;
        // Drawers also listen on window. Leave Escape to the browser alone in fullscreen.
        if (document.fullscreenElement) e.stopImmediatePropagation();
        else if (!e.defaultPrevented && !e.repeat && back()) e.preventDefault();
    }
    function pop(e: PopStateEvent) {
        if (location.hash) {
            depth = 0;
            returning = false;
            close();
            return;
        }
        depth = e.state?.page === page ? e.state.mapDepth : 0;
        if (!returning) {
            if (depth < 3) confirming.value = false;
            if (depth === 0) close();
            else if (depth === 1) detail.value = false;
        }
        returning = false;
        reconcile();
    }
    watch([active, detail, confirming], reconcile);
    watch(active, (game) => {
        if (game !== null) kept.value = game;
    });
    window.addEventListener('popstate', pop);
    window.addEventListener('keydown', onKey);
    setBackHandler(back);
    onScopeDispose(() => {
        window.removeEventListener('popstate', pop);
        window.removeEventListener('keydown', onKey);
        setBackHandler(null);
    });
    return { active, kept, detail, confirming, close, drop };
}
