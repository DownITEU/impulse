import { mount } from '@vue/test-utils';
import { expect, it, vi } from 'vitest';
import { h, nextTick } from 'vue';

import { Heights } from './heights';
import WindowList from './WindowList.vue';

type Item = { key: string } | number;
const key = (item: Item) => (typeof item === 'number' ? String(item) : item.key);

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
        const canFocus = vi.fn((item: Item) => Number(key(item)) % 20 === 0);
        const view = mount(WindowList, {
            attachTo: host,
            props: { items, estimate: 40, canFocus, recycle: true },
            slots: { default: ({ item }: { item: Item }) => h('button', key(item)) },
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

it('takes numeric handles, keeps the zero handle focused and measured, and asks only rendered slots', async () => {
    let observed!: ResizeObserverCallback;
    vi.stubGlobal(
        'ResizeObserver',
        class {
            constructor(callback: ResizeObserverCallback) {
                observed = callback;
            }
            observe() {}
            unobserve() {}
            disconnect() {}
        },
    );
    const host = document.createElement('main');
    host.style.overflowY = 'auto';
    Object.defineProperty(host, 'clientHeight', { value: 400 });
    document.body.append(host);
    const items = Array.from({ length: 2000 }, (_, i) => i);
    const asked = vi.fn((_: Item) => true);
    const view = mount(WindowList, {
        attachTo: host,
        props: { items, estimate: 40, canFocus: asked, recycle: true },
        slots: { default: ({ item }: { item: Item }) => h('button', `#${item}`) },
    });
    await nextTick();
    expect(view.get('[data-row="0"]').attributes('data-key')).toBe('0');
    expect(view.get('[data-row="0"]').text()).toBe('#0');
    const zero = view.get('[data-row="0"] button').element as HTMLElement;
    zero.focus();
    await nextTick();
    host.scrollTop = 1990 * 40;
    host.dispatchEvent(new Event('scroll'));
    await nextTick();
    expect(document.activeElement).toBe(zero);
    expect(view.findAll('li').length).toBeLessThan(25);
    expect(view.get('[data-row="1999"]').text()).toBe('#1999');
    // Row 0 now takes 100px, so a 400px page ends sooner.
    observed(
        [{ target: zero.closest('li'), borderBoxSize: [{ blockSize: 100 }] }] as never,
        {} as ResizeObserver,
    );
    await nextTick();
    host.scrollTop = 0;
    host.dispatchEvent(new Event('scroll'));
    await nextTick();
    expect(view.find('[data-row="11"]').exists()).toBe(true);
    expect(view.find('[data-row="12"]').exists()).toBe(false);
    expect(document.activeElement).toBe(zero);
    view.unmount();
    host.remove();
    vi.unstubAllGlobals();
});
