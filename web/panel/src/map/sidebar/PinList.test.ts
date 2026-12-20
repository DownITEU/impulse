import { mount } from '@vue/test-utils';
import { expect, it, vi } from 'vitest';
import { ref } from 'vue';
import type { MapPin, MapScene } from '@/api';
import { island } from '../../../demo/map';
import type { Listing } from './listing';
import PinList from './PinList.vue';

it('reads a pin only for a rendered row, even among 10000 pins', async () => {
    const read = new Set<number>();
    const all = island().pins;
    const pins = new Proxy(all, {
        get(target, key, receiver) {
            if (typeof key === 'string' && /^\d+$/.test(key)) read.add(Number(key));
            return Reflect.get(target, key, receiver);
        },
    });
    const scene = { pins } as unknown as MapScene;
    const list = {
        groupOf: (pin: MapPin) => (pin.group ? { name: `G${pin.group[1]}` } : undefined),
        found: ref(new Set([0])),
    } as unknown as Listing;
    const ids = all.map((_, i) => i);
    const choose = vi.fn();
    const view = mount(PinList, {
        props: { scene, list, ids, selected: 3 },
        attrs: { onChoose: choose },
    });
    expect(ids).toHaveLength(10000);
    const rows = view.findAll('li');
    expect(rows.length).toBeLessThan(20);
    expect(read.size).toBeLessThanOrEqual(rows.length);
    expect([...read].every((id) => id < 20 || id === 9999)).toBe(true);
    expect(rows[0]!.attributes('data-key')).toBe('0');
    expect(rows[0]!.text()).toContain(all[0]!.name);
    await rows[2]!.get('button').trigger('click');
    expect(choose).toHaveBeenCalledExactlyOnceWith(Number(rows[2]!.attributes('data-key')));
    view.unmount();
});
