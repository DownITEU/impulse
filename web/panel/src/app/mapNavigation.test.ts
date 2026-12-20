import { afterEach, expect, it, vi } from 'vitest';
import { effectScope, nextTick } from 'vue';
import { mapNavigation } from './mapNavigation';

const scopes: ReturnType<typeof effectScope>[] = [];
function navigation() {
    const scope = effectScope();
    scopes.push(scope);
    return scope.run(mapNavigation)!;
}

afterEach(() => {
    for (const scope of scopes.splice(0)) scope.stop();
    vi.restoreAllMocks();
});

it('treats entries left by a previous page load as the trainer', async () => {
    vi.spyOn(history, 'pushState').mockImplementation(() => {});
    const nav = navigation();
    nav.active.value = 0;
    await nextTick();
    window.dispatchEvent(new PopStateEvent('popstate', { state: { page: -1, mapDepth: 1 } }));
    expect(nav.active.value).toBeNull();
});

it('keeps one entry for all drawers and never restores them on Forward', async () => {
    const push = vi.spyOn(history, 'pushState').mockImplementation(() => {});
    const go = vi.spyOn(history, 'go').mockImplementation(() => {});
    const nav = navigation();
    nav.active.value = 0;
    await nextTick();
    nav.detail.value = true;
    await nextTick();
    nav.detail.value = false;
    nav.detail.value = true;
    await nextTick();
    expect(push.mock.calls).toEqual([
        [{ page: performance.timeOrigin, mapDepth: 1 }, ''],
        [{ page: performance.timeOrigin, mapDepth: 2 }, ''],
    ]);
    window.dispatchEvent(
        new PopStateEvent('popstate', { state: { page: performance.timeOrigin, mapDepth: 1 } }),
    );
    expect(nav.detail.value).toBe(false);
    expect(nav.active.value).toBe(0);
    window.dispatchEvent(new PopStateEvent('popstate'));
    expect(nav.active.value).toBeNull();
    window.dispatchEvent(
        new PopStateEvent('popstate', { state: { page: performance.timeOrigin, mapDepth: 1 } }),
    );
    expect(nav.active.value).toBeNull();
    expect(go).toHaveBeenCalledExactlyOnceWith(-1);
});

it('returns from teleport confirmation to its pin before closing the pin', async () => {
    vi.spyOn(history, 'pushState').mockImplementation(() => {});
    const nav = navigation();
    nav.active.value = 0;
    nav.detail.value = true;
    nav.confirming.value = true;
    await nextTick();
    window.dispatchEvent(
        new PopStateEvent('popstate', { state: { page: performance.timeOrigin, mapDepth: 2 } }),
    );
    expect([nav.confirming.value, nav.detail.value, nav.active.value]).toEqual([false, true, 0]);
});

it('keeps the closed map behind the trainer until it is dropped', async () => {
    vi.spyOn(history, 'pushState').mockImplementation(() => {});
    vi.spyOn(history, 'go').mockImplementation(() => {});
    const nav = navigation();
    nav.active.value = 4;
    await nextTick();
    nav.close();
    await nextTick();
    expect([nav.active.value, nav.kept.value]).toEqual([null, 4]);
    nav.active.value = 4;
    nav.drop();
    await nextTick();
    expect([nav.active.value, nav.kept.value]).toEqual([null, null]);
});

it('lets the browser exit fullscreen without closing the map or its drawer', () => {
    const nav = navigation();
    nav.active.value = 1;
    nav.detail.value = true;
    Object.defineProperty(document, 'fullscreenElement', {
        configurable: true,
        value: document.documentElement,
    });
    const drawer = vi.fn();
    window.addEventListener('keydown', drawer);
    try {
        const event = new KeyboardEvent('keydown', {
            key: 'Escape',
            cancelable: true,
            bubbles: true,
        });
        document.body.dispatchEvent(event);
        expect(event.defaultPrevented).toBe(false);
        expect(drawer).not.toHaveBeenCalled();
        expect(nav.detail.value).toBe(true);
    } finally {
        window.removeEventListener('keydown', drawer);
        Reflect.deleteProperty(document, 'fullscreenElement');
    }
});

it('retires both levels on a game change and respects a handled Escape', async () => {
    vi.spyOn(history, 'pushState').mockImplementation(() => {});
    const go = vi.spyOn(history, 'go').mockImplementation(() => {});
    const nav = navigation();
    nav.active.value = 9;
    nav.detail.value = true;
    await nextTick();
    const event = new KeyboardEvent('keydown', { key: 'Escape', cancelable: true });
    event.preventDefault();
    window.dispatchEvent(event);
    expect(nav.detail.value).toBe(true);
    nav.close();
    await nextTick();
    expect(go).toHaveBeenCalledExactlyOnceWith(-2);
});
