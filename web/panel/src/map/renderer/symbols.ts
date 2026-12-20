import type { Map as MapLibre } from 'maplibre-gl';
import { type ShallowRef, shallowRef } from 'vue';
import type { MapIcon } from '@/api';
import { type MapImages, MapReadError } from '@/session/map';
import heading from '../../../../../crates/shell/assets/icons/heading.svg?inline';
import player from '../../../../../crates/shell/assets/icons/player.svg?inline';
import { decode, pause } from './images';
import { draw, type Emblem, look, type Palette, tinted } from './markers';

// The PC may still be fetching a group's icon font.
const delays = [400, 1600, 5000];
type Face = { emblem: ShallowRef<Emblem | null | undefined>; attempts: number };
type Listener = (icon: number, emblem: Emblem | null) => void;
export type IconCache = ReturnType<typeof icons>;
export type IconReader = IconCache['read'];

/** The scene owns decoded faces across basemap and theme changes. One read at a time leaves room for terrain. */
export function icons(images: MapImages, kinds: MapIcon[]) {
    const { signal } = images;
    let files = 0;
    const faces = new Map<number, Face>();
    const queue: number[] = [];
    const listeners = new Set<Listener>();
    const failed = new Set<number>();
    let busy = false;
    function read(icon: number) {
        if (signal.aborted) return;
        let face = faces.get(icon);
        if (!face) {
            face = { emblem: shallowRef(), attempts: 0 };
            faces.set(icon, face);
            queue.push(icon);
            void pump();
        }
        return face.emblem.value;
    }
    async function pump() {
        if (busy || signal.aborted) return;
        const icon = queue.shift();
        if (icon === undefined) return;
        busy = true;
        const known = faces.get(icon)!;
        known.attempts++;
        const started = files;
        try {
            const image = await decode(await images.symbol(icon, signal), signal);
            if (signal.aborted) return image.close();
            known.emblem.value = { image, glyph: kinds[icon] === 'glyph' };
        } catch (error) {
            if (signal.aborted) return;
            if (started !== files && kinds[icon] === 'local') {
                known.attempts = 0;
                queue.push(icon);
                return;
            }
            const delay = delays[known.attempts - 1];
            const transient =
                error instanceof TypeError ||
                (error instanceof MapReadError && error.status === 503) ||
                (error instanceof DOMException && error.name === 'AbortError');
            if (delay && transient) {
                pause(delay, signal).then(
                    () => {
                        queue.push(icon);
                        void pump();
                    },
                    () => {},
                );
                return;
            }
            if (transient) failed.add(icon);
            known.emblem.value = null;
        } finally {
            busy = false;
            void pump();
        }
        for (const notify of listeners) notify(icon, known.emblem.value);
    }
    signal.addEventListener(
        'abort',
        () => {
            listeners.clear();
            for (const known of faces.values()) {
                const image = known.emblem.value?.image;
                if (image && 'close' in image) image.close();
            }
            faces.clear();
        },
        { once: true },
    );
    function retry(local = false) {
        if (signal.aborted) return;
        for (const [icon, face] of faces) {
            if (face.emblem.value !== null) continue;
            if (local ? kinds[icon] !== 'local' : !failed.has(icon)) continue;
            failed.delete(icon);
            face.attempts = 0;
            face.emblem.value = undefined;
            queue.push(icon);
        }
        void pump();
    }
    function filesCame() {
        files++;
        retry(true);
    }
    return { read, listeners, retry, filesCame };
}

/** Only the current renderer keeps the theme-specific looks waiting for a face. */
export function symbols(
    map: MapLibre,
    cache: IconCache,
    palette: Palette,
    ratio: number,
    signal: AbortSignal,
) {
    const waiting = new Map<number, Set<string>>();
    const settle: Listener = (icon, emblem) => {
        const ids = waiting.get(icon);
        if (!emblem || !ids) return;
        waiting.delete(icon);
        for (const id of ids) {
            const wanted = look(id);
            if (wanted && map.hasImage(id))
                map.updateImage(id, draw(wanted, emblem, palette, ratio));
        }
    };
    cache.listeners.add(settle);
    // A resolver, unlike the missing image event, still serves the layout that asked.
    map.setMissingStyleImageResolver(async (id) => {
        if (id === 'player' || id === 'heading') {
            const side = Math.round((id === 'player' ? 34 : 96) * ratio);
            const image = new Image(side, side);
            image.src = id === 'player' ? player : heading;
            await image.decode();
            if (signal.aborted || map.hasImage(id)) return;
            const pixels = tinted(image, side, palette.accent)
                .getContext('2d')!
                .getImageData(0, 0, side, side);
            map.addImage(id, pixels, { pixelRatio: ratio });
            return;
        }
        const wanted = look(id);
        if (!wanted || signal.aborted) return;
        const emblem = wanted.icon < 0 ? null : cache.read(wanted.icon);
        if (!emblem && wanted.icon >= 0) {
            const ids = waiting.get(wanted.icon) ?? new Set<string>();
            ids.add(id);
            waiting.set(wanted.icon, ids);
        }
        map.addImage(id, draw(wanted, emblem ?? undefined, palette, ratio), { pixelRatio: ratio });
    });
    signal.addEventListener(
        'abort',
        () => {
            cache.listeners.delete(settle);
            map.setMissingStyleImageResolver(null);
        },
        { once: true },
    );
}
