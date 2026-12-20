import { flushPromises, mount } from '@vue/test-utils';
import { expect, it, vi } from 'vitest';
import { nextTick, shallowRef } from 'vue';
import type { MapCard, MapCommand, MapList } from '@/api';
import type { ReadyMap } from '@/session/map';
import { bits } from '@/session/map/bits';
import { controls } from '@/session/map/controls';
import { demoList, demoReady, demoWatch, found, island } from '../../../demo/map';
import PinCard from '../pin/PinCard.vue';
import Layers from './Layers.vue';
import { listing } from './listing';
import Sidebar from './Sidebar.vue';

function fixture(scene = island()) {
    demoWatch();
    const sent: MapCommand[] = [];
    const { base, progress, found: marks, notes, files } = demoReady();
    const data = shallowRef<ReadyMap>({
        status: 'ready',
        base,
        id: 1,
        scene,
        progress,
        found: new Set(bits(marks)),
        notes,
        files,
        list: demoList(),
        resources: {} as ReadyMap['resources'],
    });
    const list = listing(
        () => data.value,
        (command) => sent.push(command),
    );
    function publish(update: Partial<MapList>) {
        data.value = { ...data.value, list: { ...data.value.list, ...update } };
        return nextTick();
    }
    function answer() {
        return publish(demoList(sent.at(-1)));
    }
    return { data, list, sent, answer, publish };
}

it('rounds only the visible axes and renders the PC table without decoding escaped markup', async () => {
    const { data, list } = fixture();
    const card: MapCard = {
        description_html: `<div><table><thead><tr><th>Route</th><th>Details</th></tr></thead>
            <tbody><tr><td>008</td><td><span>Previous</span></td></tr>
            <tr><td></td><td>&lt;b&gt;Bridge&lt;/b&gt;</td></tr></tbody></table></div><p>End</p>`,
        position: [-582.2511158272987, null, 134.970458984375],
        pictures: 0,
        teleport: null,
    };
    data.value.resources.pin = vi.fn().mockResolvedValue(card);
    const wrapper = mount(PinCard, {
        props: {
            data: data.value,
            list,
            control: controls(vi.fn()),
            id: 0,
            read: vi.fn(),
            confirming: false,
        },
    });
    await flushPromises();
    expect(wrapper.findAll('article .whitespace-nowrap').map((axis) => axis.text())).toEqual([
        'X -582',
        'Z 135',
    ]);
    expect(card.position?.[0]).toBe(-582.2511158272987);
    expect(wrapper.findAll('th').map((cell) => cell.text())).toEqual(['Route', 'Details']);
    expect(wrapper.findAll('td').map((cell) => cell.text())).toEqual([
        '008',
        'Previous',
        '',
        '<b>Bridge</b>',
    ]);
    expect(wrapper.get('td span').text()).toBe('Previous');
    expect(wrapper.find('table a, table b').exists()).toBe(false);
    expect(wrapper.get('article').text().endsWith('End')).toBe(true);
    wrapper.unmount();
});

it('reads the PC bits lowest first and, over a count, only the exact bytes', () => {
    expect(bits('Dw==')).toEqual([0, 1, 2, 3]);
    expect(bits('AIA=')).toEqual([15]);
    expect(bits('')).toEqual([]);
    expect(bits('Dw==', 4)).toEqual([0, 1, 2, 3]);
    expect(bits('AIA=', 16)).toEqual([15]);
    expect(() => bits('Dw==', 3)).toThrow();
    expect(() => bits('Dw==', 9)).toThrow();
    expect(() => bits('AAA=', 8)).toThrow();
    expect(() => bits('AB==', 8)).toThrow();
});

it('keeps the Found set as one stable read-only set while the bits are equal', async () => {
    const { data, list } = fixture();
    const set = list.found.value;
    expect([...set]).toEqual(found);
    data.value = { ...data.value, progress: 9 };
    await nextTick();
    expect(list.found.value).toBe(set);
});

it("reloads the card only when a personal pin's notes change", async () => {
    const scene = island();
    scene.pins[1]!.mine = true;
    const { data, list } = fixture(scene);
    const pin = vi.fn().mockResolvedValue({
        description_html: 'North',
        position: null,
        pictures: 0,
        teleport: null,
    });
    data.value.resources.pin = pin;
    const mount_ = (id: number) =>
        mount(PinCard, {
            props: {
                data: data.value,
                list,
                control: controls(vi.fn()),
                id,
                read: vi.fn(),
                confirming: false,
            },
        });
    const pack = mount_(0);
    const mine = mount_(1);
    await flushPromises();
    expect(pin).toHaveBeenCalledTimes(2);
    for (const wrapper of [pack, mine])
        await wrapper.setProps({ data: { ...data.value, notes: 1 } });
    await flushPromises();
    expect(pin.mock.calls.map(([handle]) => handle)).toEqual([0, 1, 1]);
    pin.mockRejectedValueOnce(new Error('busy'));
    await mine.setProps({ data: { ...data.value, notes: 2 } });
    await flushPromises();
    expect(mine.get('article').text()).toContain('North');
    pin.mockResolvedValueOnce({
        description_html: 'South',
        pictures: 0,
        position: null,
        teleport: null,
    });
    await mine.get('article button').trigger('click');
    await flushPromises();
    expect(mine.get('article').text()).toBe('South');
    pack.unmount();
    mine.unmount();
});

it('windows 4096 groups and keeps both cells tied to their slots after narrowing', async () => {
    const scene = island();
    const groups = Array.from({ length: 4096 }, (_, i) => ({
        name: `Group ${i}`,
        color: i,
        icon: null,
    }));
    scene.categories[0]!.groups = groups;
    const { list, publish, sent } = fixture(scene);
    await publish({ groups: groups.map(() => [0, 1]) });
    const side = mount(Sidebar, { props: { list, dock: false } });
    expect(list.rows.value).toHaveLength(2049);
    expect(side.findAll('li').length).toBeLessThan(20);
    await publish({ groups: groups.map((_, i) => [0, Number(i === 5 || i === 4095)]) });
    const pair = side.findAll('[data-key="g5:4095"] button');
    expect(pair).toHaveLength(2);
    await pair[1]!.trigger('click');
    expect(sent.at(-1)).toEqual({ type: 'scope', group: [0, 4095] });
    await side.get('[aria-expanded="true"]').trigger('click');
    expect(side.findAll('li')).toHaveLength(1);
    side.unmount();
});

it('shows ungrouped pack matches separately from the personal pin switch', async () => {
    const scene = island();
    scene.pins[0]!.group = scene.pins[1]!.group = null;
    scene.pins[1]!.mine = true;
    const { list, publish } = fixture(scene);
    await publish({
        places: 'AQ==',
        groups: [
            [0, 0],
            [0, 0],
            [0, 0],
        ],
        tally: [1, 1],
    });
    const side = mount(Sidebar, { props: { list, dock: false } });
    expect(side.get('[data-key="packs"]').text()).toContain('Pack pins');
    expect(side.find('[data-key="packs"] [role="checkbox"]').exists()).toBe(false);
    expect(side.find('[data-key="p0"]').exists()).toBe(true);
    expect(side.find('[data-key="mine"]').exists()).toBe(false);
    const rows = list.rows.value;
    await publish({
        look: { labels: false, regions: false, clusters: false },
        groups: [
            [0, 0],
            [0, 0],
            [0, 0],
        ],
    });
    expect(list.rows.value).toBe(rows);
    await publish({ places: 'Aw==' });
    expect(side.get('[data-key="mine"]').text()).toContain('My pins');
    expect(side.find('[data-key="p1"]').exists()).toBe(true);
    side.unmount();
});

it('keeps the PC membership and progress stable across folds, scrolls and equal updates', async () => {
    const { list, sent, publish } = fixture();
    const ids = list.handles.value;
    const stage = list.stage.value;
    const hidden = list.hidden.value;
    expect(ids).toHaveLength(10_000);
    list.folded.add(0);
    list.scroll.value.y = 64_000;
    expect(list.rows.value).toHaveLength(1);
    list.folded.clear();
    expect(list.rows.value).toHaveLength(3);
    await publish({ query: 'gate' });
    expect(list.hidden.value).toBe(hidden);
    expect(list.handles.value).toBe(ids);
    expect(list.stage.value.handles).toBe(stage.handles);
    expect(list.stage.value.found).toBe(stage.found);
    expect([list.query.value, sent.length]).toEqual(['gate', 0]);
    list.manage.value = true;
    list.query.value = ' МАЯК ';
    expect(list.manage.value).toBe(false);
    expect(list.results.value).toBe(false);
    expect(sent.at(-1)).toEqual({ type: 'query', query: ' МАЯК ' });
    await publish({ query: 'late' });
    expect(list.query.value).toBe(' МАЯК ');
});

it('pairs matching groups, opens a scoped list and inspects off-stage places without drawing them', async () => {
    const { list, sent, answer } = fixture();
    const side = mount(Sidebar, { props: { list, dock: false } });
    const button = (label: string) => side.findAll('button').find((b) => b.text().includes(label))!;
    const pair = '[data-key="g0:1"] button';
    expect(side.findAll(pair)).toHaveLength(2);
    expect(side.get('[data-key="c0"]').text()).toContain('3/10000');
    await side.get('[aria-label="Caches"]').trigger('click');
    expect(sent.at(-1)).toEqual({ type: 'scope', group: [0, 0] });
    await answer();
    expect(side.text()).toContain('Found · Caches');
    expect(side.findAll('li').length).toBeLessThan(20);
    await side.get('[role="switch"]').trigger('click');
    expect(sent.at(-1)).toEqual({ type: 'group', category: 0, group: 0, shown: false });
    await answer();
    expect(list.visible.value).toEqual([]);
    expect(list.handles.value).toHaveLength(3334);
    await button('Show only this').trigger('click');
    await answer();
    expect(list.visible.value).toHaveLength(3334);
    await button('Island /').trigger('click');
    await answer();
    expect(side.get('[aria-label="Island"]').attributes('aria-checked')).toBe('mixed');
    expect(side.find('[aria-label="Supplies"]').exists()).toBe(false);
    await side.get('[aria-label="Show hidden and empty groups"]').trigger('click');
    expect(side.find('[aria-label="Supplies"]').exists()).toBe(true);
    await side.get('[aria-label="Island"]').trigger('click');
    expect(sent.at(-1)).toEqual({ type: 'category', category: 0, shown: true });
    await answer();
    await side.get('input').setValue('маяк');
    await answer();
    expect(side.get('[data-key="c0"]').text()).toContain('1/2');
    expect(list.current.value.available).toEqual([1, 2]);
    expect(side.get('[data-key="g0:1"]').text()).toContain('Landmarks');
    expect(side.find('[aria-label="Supplies"]').exists()).toBe(false);
    await button('Teleportable only').trigger('click');
    await answer();
    expect(list.handles.value).toEqual([0]);
    await button('Places').trigger('click');
    expect(side.get('[data-key="0"]').text()).toContain('маяк');
    side.unmount();
});

it('reads the live view catalog, re-applies changed entries and never sends a write', async () => {
    const { list, sent, answer, publish } = fixture();
    const side = mount(Sidebar, { props: { list, dock: true } });
    const click = (label: string) =>
        side
            .findAll('button')
            .find((b) => b.text().includes(label))!
            .trigger('click');
    await click('Everything');
    expect(side.text()).toContain('Found (3)');
    await publish({ views: [{ id: 'new', name: 'New route' }] });
    expect(side.text()).toContain('New route');
    await click('Sightseeing');
    await answer();
    await publish({ changed: true });
    expect(side.text()).toContain('Changed');
    await click('Sightseeing');
    await click('Sightseeing');
    const pick = { type: 'view', view: { kind: 'saved', id: 'pack/sights' } };
    expect(sent).toEqual([pick, pick]);
    await publish({ packs: [] });
    expect(side.text()).toContain('Saved view');
    await click('Saved view');
    await click('Found (3)');
    await answer();
    expect(list.handles.value).toEqual(found);
    expect(side.text()).toContain('3 / 3');
    expect(side.find('[aria-label="Supplies"]').exists()).toBe(false);
    side.unmount();
});

it('carries layer switches between games but keeps style and search local', () => {
    demoWatch();
    demoWatch('game:bay');
    demoList({ type: 'query', query: 'cave' });
    demoList({ type: 'style', set: 1 });
    demoList({ type: 'labels', on: false });
    demoList({ type: 'regions', on: false });
    demoWatch('game:cave');
    expect(demoList()).toMatchObject({
        look: { labels: false, regions: false, clusters: true },
        set: 0,
        query: '',
    });
    demoList({ type: 'clusters', on: false });
    demoWatch('other:bay');
    expect(demoList()).toMatchObject({
        look: { labels: false, regions: false, clusters: false },
        set: 0,
    });
    demoWatch('game:bay');
    expect(demoList()).toMatchObject({ look: { clusters: false }, set: 1, query: '' });
});

it('toggles the same layer twice across a drawer reopen before the PC answers', async () => {
    const { list, sent, publish } = fixture();
    const first = mount(Layers, { props: { list } });
    await first.get('[role="switch"]').trigger('click');
    first.unmount();
    const layers = mount(Layers, { props: { list } });
    const labels = layers.get('[role="switch"]');
    await labels.trigger('click');
    expect(sent).toEqual([
        { type: 'labels', on: false },
        { type: 'labels', on: true },
    ]);
    await publish(demoList(sent[0]));
    expect(labels.attributes('aria-checked')).toBe('true');
    await publish(demoList(sent[1]));
    await publish(demoList({ type: 'labels', on: false }));
    expect(labels.attributes('aria-checked')).toBe('false');
    await labels.trigger('click');
    expect(labels.attributes('aria-checked')).toBe('true');
    list.send({ type: 'view', view: { kind: 'saved', id: 'treasure' } });
    await publish(demoList(sent.at(-1)));
    expect(labels.attributes('aria-checked')).toBe('false');
    layers.unmount();
});

it('combines quick layer changes even before the first echo', async () => {
    const { list, sent, publish } = fixture();
    const first = mount(Layers, { props: { list } });
    await first.get('[role="switch"]').trigger('click');
    first.unmount();
    const layers = mount(Layers, { props: { list } });
    await layers.findAll('[role="switch"]')[2]!.trigger('click');
    const style = layers.findAll('[aria-pressed]')[1]!;
    await style.trigger('click');
    expect(style.attributes('aria-pressed')).toBe('false');
    expect(sent).toEqual([
        { type: 'labels', on: false },
        { type: 'clusters', on: false },
        { type: 'style', set: 1 },
    ]);
    for (const change of sent) await publish(demoList(change));
    expect(style.attributes('aria-pressed')).toBe('true');
    expect(list.stage.value.look).toEqual({ labels: false, regions: true, clusters: false });
    layers.unmount();
});
