import type { GeoJSONSource, MapGeoJSONFeature, Map as MapLibre, MapMouseEvent } from 'maplibre-gl';
import type { MapPin } from '@/api';
import { headAbove as head, selectedScale } from './art';
import { coordinates, feature } from './plane';
import { type Drawn, pinSource, worker } from './source';

function hit(map: MapLibre, { x, y }: MapMouseEvent['point']) {
    const candidates = map.queryRenderedFeatures(
        [
            [x - 25, y - 25],
            [x + 25, y + 25 + head * selectedScale],
        ],
        { layers: ['pins', 'clusters', 'selected'] },
    );
    let best: { item: MapGeoJSONFeature; distance: number; center: [number, number] } | undefined;
    for (const item of candidates) {
        const geo = item.geometry;
        if (geo.type !== 'Point') continue;
        const center: [number, number] = [geo.coordinates[0]!, geo.coordinates[1]!];
        const at = map.project(center);
        const selected = item.layer.id === 'selected';
        const cluster = item.layer.id === 'clusters';
        const scale = selected ? selectedScale : 1;
        const shift = cluster ? 0 : head * scale;
        const distance = Math.hypot(at.x - x, at.y - shift - y);
        // A finger's reach: the whole head and the tip under it.
        if (distance > (cluster ? 25 : 22 * scale) || (!cluster && y > at.y + 5)) continue;
        if (selected) return { item, distance, center, spot: [] };
        if (!best || distance < best.distance) best = { item, distance, center };
    }
    if (best?.item.layer.id !== 'pins') return best && { ...best, spot: [] };
    // Past the last group, pins on one spot overlap: all of them answer the tap.
    const [lng, lat] = best.center;
    const spot = new Set<number>();
    for (const { layer, geometry, properties } of candidates)
        if (
            layer.id === 'pins' &&
            geometry.type === 'Point' &&
            geometry.coordinates[0] === lng &&
            geometry.coordinates[1] === lat
        )
            spot.add(properties.handle);
    return { ...best, spot: [...spot].sort((a, b) => a - b) };
}

const pageSize = 100;
/** `id`: the group's, or -1 for pins on one spot. */
export type Stack = { id: number; count: number; offset: number };
export type Show = (handles: number[], stack?: Stack) => void;

export function picking(
    map: MapLibre,
    pins: MapPin[],
    signal: AbortSignal,
    show: Show,
    failed: () => void,
    limit: number,
    initial: Drawn,
) {
    let turn = 0;
    const cancel = () => {
        ++turn;
    };
    const places = pinSource(map, pins, signal, cancel, failed, initial);
    let selected: number | undefined;
    let spot: number[] = [];

    /** Waits for the worker: a newer pick, selection or filter drops the answer. */
    function ask<T>(job: Promise<T>, then: (answer: T) => void) {
        const ticket = ++turn;
        worker(job, signal).then(
            (answer) => ticket === turn && then(answer),
            () => ticket === turn && show([]),
        );
    }

    function replace(ids: number[], marks: ReadonlySet<number>, cluster?: boolean) {
        const flip = selected !== undefined && places.isFound(selected) !== marks.has(selected);
        const sent = places.replace(ids, marks, cluster);
        if (flip) select(selected);
        return sent;
    }

    function select(handle?: number) {
        cancel();
        selected = handle;
        const source = map.getSource<GeoJSONSource>('selection');
        if (!source) return;
        if (handle === undefined && map.getPadding().top) {
            map.easeTo({ padding: { top: 0, right: 0, bottom: 0, left: 0 }, duration: 180 });
        }
        const features =
            handle === undefined
                ? []
                : [feature(pins[handle]!, handle, places.isFound(handle), true)];
        void worker(source.setData({ type: 'FeatureCollection', features }), signal).catch(() => {
            if (!signal.aborted) failed();
        });
    }
    function reveal(handle: number, bottom: number, right: number) {
        const center = coordinates(pins[handle]!.at);
        map.easeTo({ center, padding: { top: 36, left: 0, bottom, right }, duration: 220 });
    }
    function page(stack: Stack) {
        if (!places.isPainted() || signal.aborted) return;
        if (stack.id < 0) return show(spot.slice(stack.offset, stack.offset + pageSize), stack);
        const source = map.getSource<GeoJSONSource>('places')!;
        ask(source.getClusterLeaves(stack.id, pageSize, stack.offset), (leaves) =>
            show(
                leaves.map((p) => p.properties!.handle),
                stack,
            ),
        );
    }
    const move = map.on('movestart', cancel);
    const click = map.on('click', (e) => {
        if (!places.isPainted()) return;
        cancel();
        const picked = hit(map, e.point);
        if (!picked) return show([]);
        const { item, center } = picked;
        if (picked.spot.length > 1) {
            spot = picked.spot;
            return page({ id: -1, count: spot.length, offset: 0 });
        }
        if (item.layer.id !== 'clusters') return show([item.properties.handle]);
        const id = item.properties.cluster_id;
        if (map.getZoom() >= limit - 0.01)
            return page({ id, count: item.properties.point_count, offset: 0 });
        const source = map.getSource<GeoJSONSource>('places')!;
        ask(source.getClusterExpansionZoom(id), (zoom) =>
            map.easeTo({
                center,
                zoom: Math.min(limit, Math.max(map.getZoom() + 1, zoom)),
                duration: 280,
            }),
        );
    });
    signal.addEventListener(
        'abort',
        () => {
            cancel();
            move.unsubscribe();
            click.unsubscribe();
            spot = [];
        },
        { once: true },
    );
    return { select, reveal, cancel, page, pageSize, replace };
}
