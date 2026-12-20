import { flushPromises, mount } from '@vue/test-utils';
import { afterEach, expect, it, vi } from 'vitest';
import { nextTick } from 'vue';
import FullscreenButton from './FullscreenButton.vue';

afterEach(() => {
    Reflect.deleteProperty(document.documentElement, 'requestFullscreen');
    for (const key of ['fullscreenEnabled', 'fullscreenElement', 'exitFullscreen'])
        Reflect.deleteProperty(document, key);
});

it('hides the control without fullscreen support', () => {
    const button = mount(FullscreenButton);
    expect(button.find('button').exists()).toBe(false);
    button.unmount();
});

it('follows the browser across a denied request, another view and a system exit', async () => {
    const enter = vi.fn().mockRejectedValueOnce(new TypeError()).mockResolvedValue(undefined);
    const exit = vi.fn().mockResolvedValue(undefined);
    Object.assign(document.documentElement, { requestFullscreen: enter });
    Object.assign(document, {
        fullscreenEnabled: true,
        fullscreenElement: null,
        exitFullscreen: exit,
    });
    const map = mount(FullscreenButton);
    await map.get('button').trigger('click');
    await flushPromises();
    expect(map.get('button').attributes('aria-label')).toBe('Enter fullscreen');
    await map.get('button').trigger('click');
    expect(enter).toHaveBeenCalledTimes(2);
    Object.assign(document, { fullscreenElement: document.documentElement });
    document.dispatchEvent(new Event('fullscreenchange'));
    await nextTick();
    expect(map.get('button').attributes('aria-label')).toBe('Exit fullscreen');
    map.unmount();
    const trainer = mount(FullscreenButton);
    await trainer.get('button').trigger('click');
    expect(exit).toHaveBeenCalledOnce();
    Object.assign(document, { fullscreenElement: null });
    document.dispatchEvent(new Event('fullscreenchange'));
    await nextTick();
    expect(trainer.get('button').attributes('aria-label')).toBe('Enter fullscreen');
    trainer.unmount();
});
