import {
    LngLat,
    MercatorCoordinate,
    type RasterSourceSpecification,
    type TransformConstrainFunction,
} from 'maplibre-gl';
import type { MapPin, MapSet } from '@/api';
import { hex, lookId } from './markers';

export function coordinates([x, y]: MapPin['at']) {
    return new MercatorCoordinate(x, y).toLngLat().toArray();
}

// A terminated worker can retain the camera callback. Capture only numeric limits, never the scene.
export function constrain(
    nw: MapPin['at'],
    se: MapPin['at'],
    min: number,
    max: number,
): TransformConstrainFunction {
    const [west, north] = coordinates(nw);
    const [east, south] = coordinates(se);
    return ({ lng, lat }, zoom) => ({
        center: new LngLat(
            Math.max(west, Math.min(east, lng)),
            Math.max(south, Math.min(north, lat)),
        ),
        zoom: Math.max(min, Math.min(max, zoom)),
    });
}

export const maxZoom = 7;

/** `apart`: from here pins stand apart, as on the desktop once the deepest tiles show at their own size. */
export function zoomRange(grid?: MapSet) {
    if (grid?.max === 0) {
        const native = Math.log2(grid.size / 512);
        // Beyond 8x enlargement the image blurs without revealing more terrain.
        return { floor: 0, limit: Math.max(4, Math.ceil(native) + 3), apart: native };
    }
    const offset = grid ? Math.log2(grid.size / 512) : 0;
    const floor = Math.max(0, (grid?.min ?? 0) + offset);
    const deepest = grid ? grid.max + offset : maxZoom - 2;
    // Level 24 with 1024px tiles needs camera zoom 25, MapLibre's last tile level.
    const limit = Math.min(25, Math.max(maxZoom, Math.ceil(deepest) + 2));
    return { floor, limit, apart: deepest };
}

export function ground(set: MapSet, protocol: string): RasterSourceSpecification {
    const source: RasterSourceSpecification = {
        type: 'raster',
        tiles: [`${protocol}://tile/{z}/{x}/{y}`],
        // A full-plane texture must be visible even when the world is smaller than the image.
        tileSize: set.max === 0 ? 256 : set.size,
        minzoom: set.min,
        maxzoom: set.max,
    };
    if (set.bounds) {
        const [west, north] = coordinates(set.bounds[0]);
        const [east, south] = coordinates(set.bounds[1]);
        source.bounds = [west, south, east, north];
    }
    return source;
}

function lookFor(pin: MapPin, color: string, found: boolean, selected = false) {
    const level = pin.above === null ? 0 : pin.above ? 1 : -1;
    return lookId({ icon: pin.icon ?? -1, color, level, found, selected });
}

/** A pin with its marker's look id; `color` and `found` stay apart so clusters can fold them. */
export function feature(pin: MapPin, handle: number, found = false, selected = false) {
    const color = hex(pin.color);
    return {
        type: 'Feature' as const,
        id: handle,
        properties: {
            handle,
            color,
            found,
            look: lookFor(pin, color, found, selected),
        },
        geometry: { type: 'Point' as const, coordinates: coordinates(pin.at) },
    };
}

export function places(pins: MapPin[], handles: number[], found: ReadonlySet<number>) {
    const features = handles.map((id) => feature(pins[id]!, id, found.has(id)));
    return { type: 'FeatureCollection' as const, features };
}

export function* flipped(from: ReadonlySet<number>, to: ReadonlySet<number>) {
    for (const id of to) if (!from.has(id)) yield id;
    for (const id of from) if (!to.has(id)) yield id;
}

/** A sparse diff of the Found and look of features already in a source; ids stay the handles. */
export function remarked(pins: MapPin[], handles: Iterable<number>, found: ReadonlySet<number>) {
    const update = [];
    for (const id of handles) {
        const pin = pins[id]!;
        const on = found.has(id);
        update.push({
            id,
            addOrUpdateProperties: [
                { key: 'found', value: on },
                { key: 'look', value: lookFor(pin, hex(pin.color), on) },
            ],
        });
    }
    return { update };
}
