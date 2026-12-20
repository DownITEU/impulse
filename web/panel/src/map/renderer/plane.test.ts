import { MercatorCoordinate } from 'maplibre-gl';
import { expect, it } from 'vitest';
import { island, origin, sets } from '../../../demo/map';
import { constrain, coordinates, feature, ground, places, zoomRange } from './plane';
import { style } from './style';

const palette = { accent: '#7c86f8', dark: '#090a1b', light: '#e8e9ec' };
const font = ['system-ui'];
const look = { font, palette, count: 11 };
const all = {
    handles: island().pins.map((_, i) => i),
    found: new Set<number>(),
    look: { labels: true, regions: true, clusters: true },
    regions: [],
};

it.each([64, 256, 512, 1024])('reaches level 24 with %i pixel tiles', (size) => {
    const { floor, limit } = zoomRange({ ...sets[1]!, min: 24, max: 24, size });
    expect(floor + Math.log2(512 / size)).toBe(24);
    expect(limit).toBeGreaterThanOrEqual(floor);
    expect(limit).toBeLessThanOrEqual(25);
    expect(zoomRange(sets[0]).floor).toBe(0);
});

it('stands pins apart once the deepest tiles show at their own size, as on the desktop', () => {
    // Embervale: 256 px tiles to level 7.
    expect(zoomRange({ ...sets[1]!, min: 0, max: 7, size: 256 }).apart).toBe(6);
    const scene = { ...island(), sets: [{ ...sets[1]!, min: 0, max: 7, size: 256 }] };
    const { sources } = style(scene, 0, 'test', all, look, new AbortController().signal);
    expect(sources.places.clusterMaxZoom).toBe(5);
    // A 1024 px image stands apart from zoom 1, and MapLibre would read a cutoff of 0 as unset.
    const small = { ...scene, sets: [{ ...sets[0]!, size: 1024 }] };
    expect(
        style(small, 0, 'test', all, look, new AbortController().signal).sources.places.cluster,
    ).toBe(false);
});

it('starts with the PC stage, layer switches and excluded region IDs', () => {
    const scene = island();
    const stage = {
        handles: [2],
        found: new Set([2]),
        look: { labels: false, regions: false, clusters: false },
        regions: [0],
    };
    const { sources, layers } = style(scene, 0, 'test', stage, look, new AbortController().signal);
    expect(sources.places.cluster).toBe(false);
    expect(sources.places.data.features).toEqual([feature(scene.pins[2]!, 2, true)]);
    expect(sources.regions.data.features[0]!.id).toBe(0);
    for (const id of ['names', 'regions'])
        expect(layers.find((l) => l.id === id)).toMatchObject({ layout: { visibility: 'none' } });
    expect(layers.find((l) => l.id === 'regions')).toMatchObject({
        filter: ['all', expect.any(Array), ['!', ['in', ['id'], ['literal', [0]]]]],
    });
});

it('draws pins and groups as the desktop does', () => {
    const { sources, layers } = style(island(), 0, 'test', all, look, new AbortController().signal);
    const layer = (id: string) => layers.find((l) => l.id === id) as Record<string, any>;
    expect(layer('pins').layout).toMatchObject({
        'icon-anchor': 'bottom',
        'icon-allow-overlap': true,
    });
    expect(layer('selected').layout['icon-image']).toEqual(['get', 'look']);
    expect(layer('clusters').paint).toMatchObject({
        'circle-radius': 13,
        'circle-color': ['get', 'color'],
    });
    expect(layer('counts').layout['text-field']).toEqual(['to-string', ['get', 'point_count']]);
    expect(sources.places).toMatchObject({
        clusterRadius: 44,
        clusterProperties: { found: ['all', ['get', 'found']] },
    });
    // Pins never hide a label; only a larger label does.
    const order = layers.map((l) => l.id);
    expect(order.indexOf('names')).toBeGreaterThan(order.indexOf('pins'));
    expect(layer('names').layout['symbol-sort-key']).toEqual(['*', -1, ['get', 'size']]);
    for (const id of ['counts', 'pins', 'selected']) {
        const { layout } = layer(id);
        expect(layout['text-ignore-placement'] ?? layout['icon-ignore-placement']).toBe(true);
    }
});

it('retires the worker payload without clearing the scene used by the next set', () => {
    const scene = island();
    const life = new AbortController();
    const deep = { ...scene, sets: [{ ...sets[1]!, min: 24, max: 24, size: 1024 }] };
    const { sources: limits } = style(deep, 0, 'test', all, look, life.signal);
    expect(limits.places.maxzoom).toBeLessThanOrEqual(24);
    expect(limits.places.clusterMaxZoom).toBeLessThan(limits.places.maxzoom);
    const { sources, layers } = style(scene, 0, 'test', all, look, life.signal);
    expect(layers.find((l) => l.id === 'names')).toMatchObject({
        layout: { 'text-font': font },
    });
    expect(layers.find((l) => l.id === 'counts')).toMatchObject({
        layout: { 'text-font': font },
    });
    expect(sources.places.data.features).toHaveLength(scene.pins.length);
    life.abort();
    expect(sources.places.data.features).toHaveLength(0);
    expect(sources.labels.data.features).toHaveLength(0);
    expect(scene.pins).toHaveLength(10_000);
    expect(scene.labels).toHaveLength(2);
});

it('keeps the unit square, including the two world edges, with y growing down', () => {
    const nw = coordinates([0, 0]);
    const se = coordinates([1, 1]);
    expect(nw[0]).toBe(-180);
    expect(se[0]).toBe(180);
    expect(nw[1]).toBeCloseTo(85.05113);
    expect(se[1]).toBeCloseTo(-85.05113);
    for (const point of [nw, se, coordinates(origin)]) {
        const plane = MercatorCoordinate.fromLngLat(point);
        const [lng, lat] = coordinates([plane.x, plane.y]);
        expect(lng).toBeCloseTo(point[0], 9);
        expect(lat).toBeCloseTo(point[1], 9);
    }
});

it('keeps the center in partial coverage and respects zoom limits', () => {
    const clamp = constrain([0.25, 0.25], [0.5, 0.75], 2, 8);
    const point = new MercatorCoordinate(0.1, 0.9).toLngLat();
    expect(clamp(point, 1).center.toArray()).toEqual(coordinates([0.25, 0.75]));
    expect(clamp(point, 1).zoom).toBe(2);
    expect(clamp(point, 12).zoom).toBe(8);
});

it('uses one overzoomable tile or the original XYZ grid, even for partial coverage', () => {
    expect(ground(sets[0]!, 'test')).toMatchObject({ minzoom: 0, maxzoom: 0, tileSize: 256 });
    const source = ground(
        {
            ...sets[1]!,
            min: 1,
            bounds: [
                [0.25, 0.25],
                [0.5, 0.75],
            ],
        },
        'test',
    );
    expect(source).toMatchObject({ minzoom: 1, maxzoom: 4, tiles: ['test://tile/{z}/{x}/{y}'] });
    expect(source.scheme).toBeUndefined();
    expect(source.bounds).toEqual([-90, expect.closeTo(-66.51326), 0, expect.closeTo(66.51326)]);
});

it('keeps all coincident handles distinct without copying place metadata to the worker', () => {
    const { pins } = island();
    const { features } = places(pins, all.handles, all.found);
    expect(features).toHaveLength(10_000);
    expect(new Set(features.map((f) => f.id)).size).toBe(10_000);
    const center = coordinates(origin);
    const stack = features.filter((f) => f.geometry.coordinates.every((n, i) => n === center[i]));
    expect(stack.map((f) => f.properties.handle)).toEqual([0, 1, 2]);
    expect(feature(pins[1]!, 1)).toEqual(stack[1]);
    expect(stack[1]!.properties).toEqual({
        handle: 1,
        color: '#67c9ed',
        found: false,
        look: 'pin|1|#67c9ed|0|0|0',
    });
    expect(
        feature({ ...pins[1]!, above: false, icon: null }, 1, true, true).properties,
    ).toMatchObject({
        found: true,
        look: 'pin|-1|#67c9ed|-1|1|1',
    });
});
