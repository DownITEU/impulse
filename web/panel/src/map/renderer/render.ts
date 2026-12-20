import { addProtocol, config, Map as MapLibre, removeProtocol, setWorkerUrl } from 'maplibre-gl';
import workerUrl from 'maplibre-gl/dist/maplibre-gl-worker.mjs?worker&url';
import 'maplibre-gl/dist/maplibre-gl.css';
import type { GeoJSONSource } from 'maplibre-gl';
import type { MapPlayer, MapScene } from '@/api';
import { mapFont } from '@/i18n/fonts';
import { imageReads, type MapImages, MapReadError } from '@/session/map';
import { tiles } from './images';
import { palette } from './markers';
import { picking, type Show } from './pick';
import { constrain, coordinates, zoomRange } from './plane';
import { positionData } from './player';
import { regionFilter, type Stage, style } from './style';
import { type IconCache, symbols } from './symbols';

setWorkerUrl(workerUrl);
config.MAX_PARALLEL_IMAGE_REQUESTS = imageReads;
// During a gesture the frame limit replaces the ordinary limit.
config.MAX_PARALLEL_IMAGE_REQUESTS_PER_FRAME = imageReads;
let next = 0;

export type Camera = { center: [number, number]; zoom: number; pitch: number; bearing: number };

type Options = {
    scene: MapScene;
    set: number;
    images: MapImages;
    icons: IconCache;
    signal: AbortSignal;
    stage: Stage;
    camera?: Camera;
    ready: () => void;
    tilted: (active: boolean) => void;
    show: Show;
    lost: () => void;
    failed: () => void;
    missing?: () => void;
    pan?: () => void;
};

export async function render(host: HTMLElement, options: Options) {
    const { scene, set, images, signal, ready, show, lost, failed, missing } = options;
    signal.throwIfAborted();
    // MapLibre's last worker error can retain its map container. Detach it from Vue's tree.
    const container = host.appendChild(document.createElement('div'));
    container.className = 'size-full';
    signal.addEventListener('abort', () => container.remove(), { once: true });
    const grid = scene.sets[set];
    const [[x, y], [east, south]] = grid?.bounds ?? [
        [0, 0],
        [1, 1],
    ];
    const { floor, limit } = zoomRange(grid);
    const fit = Math.log2(
        Math.min(host.clientWidth / (east - x), host.clientHeight / (south - y)) / 512,
    );
    const home = {
        center: coordinates([(east + x) / 2, (south + y) / 2]),
        zoom: Math.min(limit, Math.max(floor, fit + 1)),
        bearing: 0,
        pitch: 0,
    };
    const map = new MapLibre({
        container,
        transformConstrain: constrain([x, y], [east, south], floor, limit),
        ...(options.camera ?? home),
        minZoom: floor,
        maxZoom: limit,
        renderWorldCopies: false,
        attributionControl: false,
        fadeDuration: 0,
    });
    const tilted = () => map.getPitch() > 0;
    const pitch = map.on('pitch', () => options.tilted(tilted()));
    options.tilted(tilted());
    const protocol = `plane${++next}`;
    const theme = getComputedStyle(container);
    const colors = palette(theme);
    symbols(map, options.icons, colors, devicePixelRatio, signal);
    const error = map.on('error', (e) => {
        if (signal.aborted) return;
        if ('sourceId' in e && e.sourceId === 'ground' && missing) missing();
        else
            queueMicrotask(() => {
                if (!signal.aborted) failed();
            });
    });
    signal.addEventListener(
        'abort',
        () => {
            pitch.unsubscribe();
            error.unsubscribe();
            map.off('webglcontextlost', lost).off('idle', ready);
            removeProtocol(protocol);
            map.remove();
        },
        { once: true },
    );
    map.on('webglcontextlost', lost);
    const gl = map.getCanvas().getContext('webgl2')!;
    const tile = grid && tiles(images, set, grid, gl.getParameter(gl.MAX_TEXTURE_SIZE), signal);
    addProtocol(protocol, async (request, controller) => {
        signal.throwIfAborted();
        if (!tile) throw new Error('No tiles');
        const cancel = () => controller.abort();
        signal.addEventListener('abort', cancel, { once: true });
        try {
            return await tile(request, controller);
        } catch (error) {
            // MapLibre keeps a 404 as empty coverage, as the desktop does.
            const empty = error instanceof MapReadError && error.status === 404;
            if (!empty && !signal.aborted && !controller.signal.aborted) missing?.();
            throw error;
        } finally {
            signal.removeEventListener('abort', cancel);
        }
    });
    const font = await mapFont(theme.getPropertyValue('--font-ui'), signal);
    signal.throwIfAborted();
    const count = Number.parseFloat(theme.getPropertyValue('--type-meta-size')) || 11;
    const look = { font, palette: colors, count };
    let stage = options.stage;
    const initial = style(scene, set, protocol, stage, look, signal);
    const canCluster = initial.sources.places.clusterMaxZoom > 0;
    map.setStyle(initial);
    map.once('idle', ready);
    const { replace, ...pick } = picking(map, scene.pins, signal, show, failed, limit, stage);
    if (options.pan) map.on('dragstart', options.pan);
    return {
        ...pick,
        position(value: MapPlayer | undefined, follow: boolean) {
            const target = value?.target == null ? undefined : scene.pins[value.target]?.at;
            const source = map.getSource<GeoJSONSource>('player');
            if (source)
                void source.setData(positionData(value?.at, value?.bearing, target)).catch(() => {
                    if (!signal.aborted) failed();
                });
            if (follow && value?.at) map.easeTo({ center: coordinates(value.at), duration: 200 });
        },
        update(next: Stage) {
            const { labels, regions, clusters } = next.look;
            if (labels !== stage.look.labels)
                map.setLayoutProperty('names', 'visibility', labels ? 'visible' : 'none');
            if (regions !== stage.look.regions)
                map.setLayoutProperty('regions', 'visibility', regions ? 'visible' : 'none');
            if (next.regions !== stage.regions)
                map.setFilter('regions', regionFilter(next.regions));
            const cluster = canCluster && clusters !== stage.look.clusters ? clusters : undefined;
            stage = next;
            void replace(next.handles, next.found, cluster);
        },
        camera: (): Camera => ({
            center: map.getCenter().toArray(),
            zoom: map.getZoom(),
            pitch: map.getPitch(),
            bearing: map.getBearing(),
        }),
        zoomIn: () => map.zoomIn(),
        zoomOut: () => map.zoomOut(),
        reset: () => {
            options.pan?.();
            return map.easeTo(home);
        },
        // Follow and tilt would otherwise interrupt each other's camera animations.
        tilt: (follow?: MapPlayer['at']) => {
            const angle = tilted() ? { pitch: 0, bearing: 0 } : { pitch: 50, bearing: 30 };
            return follow
                ? map.jumpTo({ ...angle, center: coordinates(follow) })
                : map.easeTo(angle);
        },
    };
}
