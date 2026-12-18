import { mount } from '@vue/test-utils';
import { expect, it, vi } from 'vitest';
import { h, nextTick } from 'vue';

import { Heights } from './heights';
import WindowList from './WindowList.vue';

it('finds wrapping rows and their edges after grow and shrink', () => {
    const heights = new Heights(2000, 40);
    heights.measure(1, 70.5);
    heights.measure(1998, 20);
    expect(heights.at(110)).toBe(1);
    expect(heights.at(110.5)).toBe(2);
    expect(heights.top(1999)).toBe(79970.5);
    expect(heights.at(80010.5)).toBe(2000);
});

it.each([200, 2000])(
    'bounds a jump, preserves keyboard neighbors and does not rescan %i rows',
    async (count) => {
        const host = document.createElement('main');
        host.style.overflowY = 'auto';
        Object.defineProperty(host, 'clientHeight', { value: 400 });
        document.body.append(host);
        const items = Array.from({ length: count }, (_, i) => ({ key: String(i) }));
        const canFocus = vi.fn(({ key }: { key: string }) => Number(key) % 20 === 0);
        const view = mount(WindowList, {
            attachTo: host,
            props: { items, estimate: 40, canFocus, recycle: true },
            slots: { default: ({ item }: { item: { key: string } }) => h('button', item.key) },
        });
        await nextTick();
        const jump = async (index: number) => {
            host.scrollTop = index * 40;
            host.dispatchEvent(new Event('scroll'));
            await nextTick();
            expect(view.findAll('li').length).toBeLessThan(25);
            expect(view.get(`[data-row="${index}"]`).text()).toBe(String(index));
        };
        await jump(100);
        const focus = view.get('[data-row="100"] button').element as HTMLElement;
        focus.focus();
        await nextTick();
        canFocus.mockClear();
        await jump(count - 10);
        expect(document.activeElement).toBe(focus);
        expect(view.get('[data-row="80"]').text()).toBe('80');
        expect(view.get('[data-row="120"]').text()).toBe('120');
        expect(canFocus).not.toHaveBeenCalled();
        view.unmount();
        host.remove();
    },
);
