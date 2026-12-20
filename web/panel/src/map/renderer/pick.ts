import type { GeoJSONSource, MapGeoJSONFeature, Map as MapLibre, MapMouseEvent } from 'maplibre-gl';
import type { MapPin } from '@/api';
import { headAbove as head, selectedScale } from './art';
import { coordinates, feature, flipped, places, remarked } from './plane';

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

// MapLibre can retain unsettled worker requests after removal. Release their scene callbacks on abort.
function worker<T>(job: Promise<T>, signal: AbortSignal) {
    return new Promise<T>((resolve, reject) => {
        const cancel = () => reject(signal.reason);
        signal.addEventListener('abort', cancel, { once: true });
        job.then(resolve, reject).finally(() => signal.removeEventListener('abort', cancel));
    });
}

const same = (a: number[], b: number[]) => a.length === b.length && a.every((id, i) => id === b[i]);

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
    initial: { handles: number[]; found: ReadonlySet<number> },
) {
    let turn = 0;
    const cancel = () => {
        ++turn;
    };
    let clustering: boolean | undefined;
    let { handles, found } = initial;
    let selected: number | undefined;
    let spot: number[] = [];
    let loading = false;
    let painted = true;
    let changed: ReturnType<typeof places> | undefined;
    // What the source lacks: all points, or only the visible ones whose Found flipped.
    let full = false;
    const dirty = new Set<number>();
    let shown: Set<number> | undefined;
    // The worker installs a new cluster index before the renderer replaces its old tiles.
    async function replace(ids: number[], marks: ReadonlySet<number>, cluster?: boolean) {
        let change = cluster !== undefined || full;
        if (ids !== handles && !same(ids, handles)) {
            shown = undefined;
            full = change = true;
            dirty.clear();
        } else if (marks !== found && !full) {
            for (const id of flipped(found, marks)) {
                if (handles.length < pins.length) {
                    shown ??= new Set(handles);
                    if (!shown.has(id)) continue;
                }
                // A second flip before the send restores what the source holds.
                if (!dirty.delete(id)) dirty.add(id);
                change = true;
            }
        }
        handles = ids;
        if (marks !== found) {
            const flip = selected !== undefined && found.has(selected) !== marks.has(selected);
            found = marks;
            if (flip) select(selected);
        }
        if (cluster !== undefined) clustering = cluster;
        if (!change) return;
        cancel();
        painted = false;
        if (loading) return;
        loading = true;
        try {
            const source = map.getSource<GeoJSONSource>('places')!;
            while (!signal.aborted && (clustering !== undefined || full || dirty.size)) {
                if (clustering !== undefined) {
                    const cluster = clustering;
                    clustering = undefined;
                    await worker(source.setClusterOptions({ cluster }), signal);
                } else if (full) {
                    full = false;
                    dirty.clear();
                    changed = places(pins, handles, found);
                    await worker(source.setData(changed), signal);
                } else {
                    const diff = remarked(pins, dirty, found);
                    dirty.clear();
                    await worker(source.updateData(diff), signal);
                }
            }
        } catch {
            if (!signal.aborted) {
                full = true;
                failed();
            }
        } finally {
            loading = false;
        }
    }
    const draw = map.on('render', () => {
        if (!painted && !loading && map.isSourceLoaded('places')) painted = true;
    });
    function select(handle?: number) {
        cancel();
        selected = handle;
        const source = map.getSource<GeoJSONSource>('selection');
        if (!source) return;
        if (handle === undefined && map.getPadding().top) {
            map.easeTo({ padding: { top: 0, right: 0, bottom: 0, left: 0 }, duration: 180 });
        }
        const features =
            handle === undefined ? [] : [feature(pins[handle]!, handle, found.has(handle), true)];
        void worker(source.setData({ type: 'FeatureCollection', features }), signal).catch(() => {
            if (!signal.aborted) failed();
        });
    }
    function reveal(handle: number, bottom: number, right: number) {
        const center = coordinates(pins[handle]!.at);
        map.easeTo({ center, padding: { top: 36, left: 0, bottom, right }, duration: 220 });
    }
    function page(stack: Stack) {
        if (!painted || signal.aborted) return;
        if (stack.id < 0) return show(spot.slice(stack.offset, stack.offset + pageSize), stack);
        const ticket = ++turn;
        const source = map.getSource<GeoJSONSource>('places')!;
        void worker(source.getClusterLeaves(stack.id, pageSize, stack.offset), signal)
            .then((leaves) => {
                if (!signal.aborted && ticket === turn)
                    show(
                        leaves.map((p) => p.properties!.handle),
                        stack,
                    );
            })
            .catch(() => {
                if (!signal.aborted && ticket === turn) show([]);
            });
    }
    const move = map.on('movestart', cancel);
    const click = map.on('click', (e) => {
        if (!painted) return;
        const ticket = ++turn;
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
        void worker(source.getClusterExpansionZoom(id), signal)
            .then((zoom) => {
                if (signal.aborted || ticket !== turn) return;
                map.easeTo({
                    center,
                    zoom: Math.min(limit, Math.max(map.getZoom() + 1, zoom)),
                    duration: 280,
                });
            })
            .catch(() => {
                if (!signal.aborted && ticket === turn) show([]);
            });
    });
    signal.addEventListener(
        'abort',
        () => {
            move.unsubscribe();
            click.unsubscribe();
            draw.unsubscribe();
            if (changed) changed.features.length = 0;
            dirty.clear();
            shown = undefined;
            spot = [];
        },
        { once: true },
    );
    return { select, reveal, cancel, page, pageSize, replace };
}
