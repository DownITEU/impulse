import { flushPromises } from '@vue/test-utils';
import { Evented, type Map as MapLibre } from 'maplibre-gl';
import { expect, it, vi } from 'vitest';
import type { MapPin } from '@/api';
import { island } from '../../../demo/map';
import { picking } from './pick';
import { feature, maxZoom } from './plane';

class Events extends Evented {}
const pins = island().pins.slice(0, 3);

function fixture(zoom: number, layer = 'clusters', above = 0, scene: MapPin[] = pins) {
    const life = new AbortController();
    const show = vi.fn();
    const failed = vi.fn();
    const selection = { setData: vi.fn(async () => {}) };
    const cluster = {
        setData: vi.fn(async (_data: unknown) => {}),
        updateData: vi.fn(async (_diff: { update: { id: number }[] }) => {}),
        setClusterOptions: vi.fn(async (_options: { cluster: boolean }) => {}),
        getClusterLeaves: async () => [2, 0, 1].map((handle) => ({ properties: { handle } })),
        getClusterExpansionZoom: async () => maxZoom + 1,
    };
    const point = { x: 150, y: 200 };
    const hit = {
        layer: { id: layer },
        geometry: { type: 'Point', coordinates: [0, 0] },
        properties: { cluster_id: 10, point_count: 3, handle: 1 },
    };
    const map = Object.assign(new Events(), {
        getZoom: () => zoom,
        getPadding: () => ({ top: 0 }),
        getSource: (id: string) => (id === 'selection' ? selection : cluster),
        isSourceLoaded: vi.fn(() => true),
        getContainer: () => ({ clientWidth: 390, clientHeight: 844 }),
        queryRenderedFeatures: () => [hit, hit],
        project: () => point,
        easeTo: vi.fn(),
    });
    const pick = picking(map as unknown as MapLibre, scene, life.signal, show, failed, maxZoom, {
        handles: scene.map((_, i) => i),
        found: new Set(),
    });
    const click = () => map.fire('click', { point: { x: point.x, y: point.y - above } });
    click();
    return { ...pick, click, map, show, failed, life, selection, cluster };
}

it.each(['pins', 'selected'])(
    'includes the painted tip of %s but not empty space below',
    (layer) => {
        expect(fixture(maxZoom, layer, 2).show).toHaveBeenCalledExactlyOnceWith([1]);
        expect(fixture(maxZoom, layer, -8).show).toHaveBeenCalledExactlyOnceWith([]);
    },
);

it('expands once at a tile seam and caps the camera zoom', async () => {
    const { map, show } = fixture(4);
    await flushPromises();
    expect(map.easeTo).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ zoom: maxZoom }));
    expect(show).not.toHaveBeenCalled();
});

it('offers coincident handles, then highlights only the chosen handle', async () => {
    const { show, select, selection } = fixture(maxZoom);
    await flushPromises();
    expect(show).toHaveBeenLastCalledWith([2, 0, 1], { id: 10, count: 3, offset: 0 });
    select(1);
    expect(show).toHaveBeenCalledOnce();
    expect(selection.setData).toHaveBeenLastCalledWith({
        type: 'FeatureCollection',
        features: [expect.objectContaining({ id: 1 })],
    });
});

it('offers every pin on one spot once groups break apart, page by page', () => {
    const { map, click, show, page } = fixture(maxZoom, 'pins', 2);
    const at = (handle: number, x = 0) => ({
        layer: { id: 'pins' },
        geometry: { type: 'Point', coordinates: [x, 0] },
        properties: { handle },
    });
    vi.spyOn(map, 'queryRenderedFeatures').mockReturnValue([
        at(2),
        at(0),
        at(0),
        at(1),
        at(3, 1),
    ] as never);
    show.mockClear();
    click();
    expect(show).toHaveBeenCalledExactlyOnceWith([0, 1, 2], { id: -1, count: 3, offset: 0 });
    page({ id: -1, count: 3, offset: 2 });
    expect(show).toHaveBeenLastCalledWith([2], { id: -1, count: 3, offset: 2 });
});

it('redraws the selected marker when its Found changes', async () => {
    const { select, replace, selection } = fixture(maxZoom);
    select(1);
    void replace([0, 1, 2], new Set([1]));
    expect(selection.setData).toHaveBeenLastCalledWith({
        type: 'FeatureCollection',
        features: [
            expect.objectContaining({
                id: 1,
                properties: expect.objectContaining({ found: true }),
            }),
        ],
    });
});

it('reads a bounded page even when thousands of pins coincide', async () => {
    const { cluster, page, show } = fixture(4);
    const read = vi.spyOn(cluster, 'getClusterLeaves');
    const stack = { id: 11, count: 10000, offset: 9700 };
    page(stack);
    await flushPromises();
    expect(read).toHaveBeenCalledExactlyOnceWith(11, 100, 9700);
    expect(show).toHaveBeenCalledExactlyOnceWith([2, 0, 1], stack);
});

it('coalesces filter changes and ignores old hits until the new tiles have drawn', async () => {
    const { map, cluster, click, replace, show, failed } = fixture(maxZoom);
    let release!: () => void;
    cluster.setData.mockReturnValueOnce(
        new Promise<void>((resolve) => {
            release = resolve;
        }),
    );
    const none = new Set<number>();
    const applied = replace([1], none);
    void replace([2], none);
    void replace([0], new Set([0]));
    map.fire('render');
    click();
    release();
    await applied;
    expect(cluster.setData).toHaveBeenCalledTimes(2);
    expect(cluster.setData.mock.calls[1]?.[0]).toMatchObject({
        features: [{ id: 0, properties: { found: true } }],
    });
    map.isSourceLoaded.mockReturnValueOnce(false);
    map.fire('render');
    click();
    await flushPromises();
    expect(show).not.toHaveBeenCalled();
    map.fire('render');
    click();
    await flushPromises();
    expect(show).toHaveBeenCalledOnce();
    vi.spyOn(cluster, 'getClusterLeaves').mockRejectedValueOnce(new Error('retired cluster'));
    click();
    await vi.waitFor(() => expect(show).toHaveBeenLastCalledWith([]));
    expect(failed).not.toHaveBeenCalled();
});

it('fences cluster changes with pending picks and filter updates without resending the pins', async () => {
    const { map, cluster, replace, click, show } = fixture(maxZoom);
    const ids = [0, 1, 2];
    const marks = new Set<number>();
    await replace(ids, marks);
    expect(cluster.setData).not.toHaveBeenCalled();
    map.fire('render');
    click();
    let resolve!: () => void;
    cluster.setClusterOptions.mockReturnValueOnce(
        new Promise<void>((done) => {
            resolve = done;
        }),
    );
    const pending = replace(ids, marks, false);
    click();
    await flushPromises();
    expect(show).not.toHaveBeenCalled();
    expect(cluster.setData).not.toHaveBeenCalled();
    expect(cluster.setClusterOptions).toHaveBeenCalledExactlyOnceWith({ cluster: false });
    void replace([1], marks);
    void replace([2], marks, true);
    expect(cluster.setData).not.toHaveBeenCalled();
    resolve();
    await pending;
    expect(cluster.setClusterOptions).toHaveBeenLastCalledWith({ cluster: true });
    expect(cluster.setData).toHaveBeenCalledOnce();
    expect(cluster.setData.mock.calls[0]?.[0]).toMatchObject({ features: [{ id: 2 }] });
    map.fire('render');
    click();
    await flushPromises();
    expect(show).toHaveBeenCalledOnce();
});

it('sends only the flipped Found of shown pins, never the pins again', async () => {
    const scene = island().pins;
    const { cluster, replace, selection, failed } = fixture(maxZoom, 'clusters', 0, scene);
    expect(scene).toHaveLength(10000);
    const none = new Set<number>();
    await replace(
        scene.map((_, i) => i),
        none,
    );
    await replace(
        scene.map((_, i) => i),
        new Set<number>(),
    );
    expect(cluster.updateData).not.toHaveBeenCalled();
    expect(cluster.setData).not.toHaveBeenCalled();
    await replace(
        scene.map((_, i) => i),
        new Set([7]),
    );
    expect(cluster.setData).not.toHaveBeenCalled();
    expect(cluster.updateData).toHaveBeenCalledOnce();
    const [diff] = cluster.updateData.mock.calls[0]!;
    expect(diff.update).toEqual([
        {
            id: 7,
            addOrUpdateProperties: [
                { key: 'found', value: true },
                { key: 'look', value: feature(scene[7]!, 7, true).properties.look },
            ],
        },
    ]);
    expect(selection.setData).not.toHaveBeenCalled();
    expect(failed).not.toHaveBeenCalled();
});

it('skips Found changes of hidden pins and resends only a changed shown set', async () => {
    const scene = island().pins;
    const { cluster, replace } = fixture(maxZoom, 'clusters', 0, scene);
    const shown = [1, 2, 3];
    await replace(shown, new Set());
    expect(cluster.setData).toHaveBeenCalledOnce();
    await replace(shown.slice(), new Set([9, 5000]));
    expect(cluster.updateData).not.toHaveBeenCalled();
    expect(cluster.setData).toHaveBeenCalledOnce();
    await replace(shown, new Set([2, 9]));
    expect(cluster.updateData.mock.calls[0]![0].update.map((u) => u.id)).toEqual([2]);
    await replace([1, 2], new Set([2, 9]));
    expect(cluster.setData).toHaveBeenCalledTimes(2);
    expect(cluster.setData.mock.calls[1]?.[0]).toMatchObject({
        features: [{ id: 1 }, { id: 2, properties: { found: true } }],
    });
});

it('serializes rapid Found toggles into one request at a time', async () => {
    const scene = island().pins;
    const { cluster, replace, failed } = fixture(maxZoom, 'clusters', 0, scene);
    const ids = scene.map((_, i) => i);
    let release!: () => void;
    cluster.updateData.mockReturnValueOnce(
        new Promise<void>((resolve) => {
            release = resolve;
        }),
    );
    const first = replace(ids, new Set([0]));
    let marks = new Set([0]);
    for (let i = 1; i <= 50; i++) {
        marks = new Set(i % 2 ? [0, 1, 2] : [0, 2]);
        void replace(ids, marks);
    }
    expect(cluster.updateData).toHaveBeenCalledOnce();
    release();
    await first;
    expect(cluster.setData).not.toHaveBeenCalled();
    expect(cluster.updateData).toHaveBeenCalledTimes(2);
    expect(cluster.updateData.mock.calls[1]![0].update).toMatchObject([
        { id: 2, addOrUpdateProperties: [{ key: 'found', value: true }, expect.anything()] },
    ]);
    expect(failed).not.toHaveBeenCalled();
});

it('resends everything after a failed sparse update', async () => {
    const scene = island().pins;
    const { cluster, replace, failed } = fixture(maxZoom, 'clusters', 0, scene);
    const ids = scene.map((_, i) => i);
    cluster.updateData.mockRejectedValueOnce(new Error('worker'));
    await replace(ids, new Set([4]));
    expect(failed).toHaveBeenCalledOnce();
    await replace(ids, new Set([4]));
    expect(cluster.setData).toHaveBeenCalledOnce();
    expect(cluster.setData.mock.calls[0]?.[0]).toMatchObject({ features: { length: 10000 } });
});

it('releases the projection even if the terminated worker never answers', async () => {
    const { life, cluster, replace, failed } = fixture(maxZoom);
    cluster.setData.mockReturnValueOnce(new Promise(() => {}));
    const applied = replace([1], new Set());
    life.abort();
    await applied;
    expect(cluster.setData.mock.calls[0]?.[0]).toMatchObject({ features: [] });
    expect(failed).not.toHaveBeenCalled();
});

it('ignores pending cluster work after pan, selection and teardown', async () => {
    const pan = fixture(4);
    pan.map.fire('movestart');
    const pick = fixture(maxZoom);
    pick.select(0);
    const closed = fixture(maxZoom);
    closed.life.abort();
    await flushPromises();
    expect(pan.map.easeTo).not.toHaveBeenCalled();
    expect(pick.show).not.toHaveBeenCalled();
    expect(closed.show).not.toHaveBeenCalled();
    expect(closed.map.listens('click')).toBe(false);
    expect(closed.failed).not.toHaveBeenCalled();
});
