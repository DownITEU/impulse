import type {
    ExpressionSpecification,
    FilterSpecification,
    LayerSpecification,
    StyleSpecification,
} from 'maplibre-gl';
import type { MapLook, MapScene } from '@/api';
import { contrast, foundOpacity, groupCell, groupRadius, selectedScale, tipInset } from './art';
import { hex, type Palette } from './markers';
import { coordinates, ground, places, zoomRange } from './plane';
import { positionData } from './player';

/** What the theme gives the map: the UI font, the marker palette and the group count's size. */
export type Look = { font: string[]; palette: Palette; count: number };

const found: ExpressionSpecification = [
    'case',
    ['boolean', ['get', 'found'], false],
    foundOpacity,
    1,
];

/** A group's ink: dark on a bright fill, else light, as `markers.ink`. */
function inkOf({ dark, light }: Palette): ExpressionSpecification {
    const rgba: ExpressionSpecification = ['to-rgba', ['to-color', ['get', 'color']]];
    const channel = (i: number, weight: number): ExpressionSpecification => [
        '*',
        ['at', i, rgba],
        weight,
    ];
    const { red, green, blue, cutoff } = contrast;
    return [
        'case',
        [
            '>=',
            ['+', channel(0, red), channel(1, green), channel(2, blue)],
            (cutoff + 1) * (red + green + blue),
        ],
        dark,
        light,
    ];
}

function marker(selected: boolean): LayerSpecification {
    return {
        id: selected ? 'selected' : 'pins',
        source: selected ? 'selection' : 'places',
        filter: ['!', ['has', 'point_count']],
        type: 'symbol',
        layout: {
            'icon-image': ['get', 'look'],
            'icon-anchor': 'bottom',
            'icon-offset': [0, tipInset * (selected ? selectedScale : 1)],
            'icon-allow-overlap': true,
            'icon-ignore-placement': true,
        },
    };
}

function groups({ font, palette, count }: Look): LayerSpecification[] {
    const ink = inkOf(palette);
    return [
        {
            id: 'clusters',
            source: 'places',
            type: 'circle',
            filter: ['has', 'point_count'],
            paint: {
                'circle-radius': groupRadius,
                'circle-color': ['get', 'color'],
                'circle-opacity': found,
                'circle-stroke-width': 1.5,
                'circle-stroke-color': ink,
                'circle-stroke-opacity': ['*', 0.7, found],
            },
        },
        {
            id: 'counts',
            source: 'places',
            type: 'symbol',
            filter: ['has', 'point_count'],
            layout: {
                'text-field': ['to-string', ['get', 'point_count']],
                'text-font': font,
                'text-size': count,
                'text-allow-overlap': true,
                'text-ignore-placement': true,
            },
            paint: { 'text-color': ink, 'text-opacity': found },
        },
    ];
}

export type Stage = {
    handles: number[];
    found: ReadonlySet<number>;
    look: MapLook;
    regions: number[];
};

const visible: ExpressionSpecification = [
    'all',
    ['>=', ['zoom'], ['get', 'min']],
    ['<=', ['zoom'], ['get', 'max']],
];

export function regionFilter(hidden?: number[]): FilterSpecification {
    return hidden?.length ? ['all', visible, ['!', ['in', ['id'], ['literal', hidden]]]] : visible;
}

export function style(
    scene: MapScene,
    set: number,
    protocol: string,
    stage: Stage,
    look: Look,
    signal: AbortSignal,
) {
    const { font, palette } = look;
    const tiles = scene.sets[set];
    const { limit, apart } = zoomRange(tiles);
    // MapLibre reads a cutoff of 0 as unset: a map whose pins stand apart from zoom 1 is not grouped.
    const grouped = Math.min(Math.ceil(apart) - 1, 23);
    const offset = Math.log2(512 / (tiles?.size ?? 256));
    const points = places(scene.pins, stage.handles, stage.found);
    const labels = scene.labels.map((label) => ({
        type: 'Feature' as const,
        properties: {
            text: label.text,
            color: hex(label.color),
            size: Math.max(11, Math.min(18, label.size)),
            min: label.zoom[0] - offset,
            max: label.zoom[1] - offset,
        },
        geometry: { type: 'Point' as const, coordinates: coordinates(label.at) },
    }));
    const regions = scene.regions.map((region, id) => ({
        type: 'Feature' as const,
        id,
        properties: {
            color: hex(region.color),
            width: region.thickness,
            min: region.zoom[0] - offset,
            max: region.zoom[1] - offset,
        },
        geometry: {
            type: 'MultiLineString' as const,
            coordinates: region.outlines.map((ring) => {
                const line = ring.map(coordinates);
                line.push(line[0]!);
                return line;
            }),
        },
    }));
    // The worker termination error can keep the last style alive after map.remove().
    signal.addEventListener(
        'abort',
        () => {
            points.features.length = labels.length = regions.length = 0;
        },
        { once: true },
    );
    const layers: LayerSpecification[] = [
        { id: 'base', type: 'background', paint: { 'background-color': hex(scene.background) } },
    ];
    if (tiles)
        layers.push({
            id: 'art',
            source: 'ground',
            type: 'raster',
            paint: { 'raster-fade-duration': 0 },
        });
    layers.push(
        {
            id: 'regions',
            type: 'line',
            source: 'regions',
            layout: { visibility: stage.look.regions ? 'visible' : 'none' },
            filter: regionFilter(stage.regions),
            paint: {
                'line-width': ['get', 'width'],
                'line-color': ['get', 'color'],
                'line-opacity': 0.7,
            },
        },
        {
            id: 'route',
            source: 'player',
            type: 'line',
            filter: ['==', ['geometry-type'], 'LineString'],
            paint: { 'line-color': palette.accent, 'line-width': 3, 'line-dasharray': [3, 2] },
        },
        ...groups(look),
        marker(false),
        // Over the pins, which never hide them; only another label does, the larger placed first.
        {
            id: 'names',
            source: 'labels',
            type: 'symbol',
            filter: visible,
            layout: {
                visibility: stage.look.labels ? 'visible' : 'none',
                'text-field': ['get', 'text'],
                'text-font': font,
                'text-size': ['get', 'size'],
                'text-letter-spacing': 0.12,
                'symbol-sort-key': ['*', -1, ['get', 'size']],
            },
            paint: {
                'text-color': ['get', 'color'],
                'text-halo-color': palette.dark,
                'text-halo-width': 1,
            },
        },
        marker(true),
        {
            id: 'heading',
            source: 'player',
            type: 'symbol',
            filter: ['has', 'heading'],
            layout: {
                'icon-image': 'heading',
                'icon-rotate': ['get', 'heading'],
                'icon-rotation-alignment': 'map',
                'icon-pitch-alignment': 'viewport',
                'icon-allow-overlap': true,
                'icon-ignore-placement': true,
            },
        },
        {
            id: 'location',
            source: 'player',
            type: 'symbol',
            filter: ['==', ['geometry-type'], 'Point'],
            layout: {
                'icon-image': 'player',
                'icon-allow-overlap': true,
                'icon-ignore-placement': true,
            },
        },
    );
    return {
        version: 8,
        sources: {
            ...(tiles && { ground: ground(tiles, protocol) }),
            labels: { type: 'geojson', data: { type: 'FeatureCollection', features: labels } },
            regions: { type: 'geojson', data: { type: 'FeatureCollection', features: regions } },
            places: {
                type: 'geojson',
                data: points,
                cluster: grouped > 0 && stage.look.clusters,
                // The desktop's cell: a group takes its first pin's color and is found once all its pins are.
                clusterRadius: groupCell,
                clusterMaxZoom: grouped,
                clusterProperties: {
                    color: [['accumulated'], ['get', 'color']],
                    found: ['all', ['get', 'found']],
                },
                // GeoJSON tiles stop at 24, one below the camera's limit.
                maxzoom: Math.min(limit + 1, 24),
            },
            selection: { type: 'geojson', data: { type: 'FeatureCollection', features: [] } },
            player: { type: 'geojson', data: positionData() },
        },
        layers,
    } satisfies StyleSpecification;
}
