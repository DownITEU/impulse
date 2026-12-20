import type { MapCommand, MapList, MapPick, MapPin, MapScene, MapSet, MapStatus } from '@/api';
import type { MapImages, SceneReader } from '@/session/map';

const count = 10_000;
export const origin: MapPin['at'] = [0.52, 0.49];
const groups = [
    { name: 'Caches', color: 0xffaa45 },
    { name: 'Landmarks', color: 0x67c9ed },
    { name: 'Supplies', color: 0xbc98ff },
];
export const found = [0, 3, 7];
let progress = 1;
export function demoFound(pin: number, on: boolean) {
    const index = found.indexOf(pin);
    if (on && index < 0) found.push(pin);
    else if (!on && index >= 0) found.splice(index, 1);
    progress++;
    return demoList();
}
const names = ['Старый маяк', 'Старый маяк', 'Lighthouse infirmary'];

export const sets: MapSet[] = [4096, 2048].flatMap((side) =>
    [side, 256].map((size) => {
        const n = side / size;
        return { name: `${side} · ${n} × ${n}`, size, min: 0, max: Math.log2(n), bounds: null };
    }),
);

function pin(i: number): MapPin {
    const icon = i % groups.length;
    const group = groups[icon]!;
    const theta = i * Math.PI * (3 - Math.sqrt(5));
    const radius = Math.sqrt(i / count) * 0.365;
    return {
        at:
            i < names.length
                ? origin
                : [0.49 + radius * Math.cos(theta), 0.53 + radius * Math.sin(theta)],
        name: names[i] ?? `${group.name} ${i}`,
        group: [0, icon],
        color: group.color,
        icon,
        above: null,
        mine: false,
    };
}

export function island(): MapScene {
    return {
        name: 'North Bay',
        background: 0x102432,
        sets,
        categories: [{ name: 'Island', groups: groups.map((group, icon) => ({ ...group, icon })) }],
        pins: Array.from({ length: count }, (_, i) => pin(i)),
        labels: [
            { text: 'МАЯЧНЫЙ МЫС', at: [0.517, 0.482], color: 0xf6efe0, size: 13, zoom: [3, 8] },
            { text: 'NORTH BAY', at: [0.524, 0.585], color: 0xc8e8ff, size: 15, zoom: [1, 8] },
        ],
        icons: groups.map(() => 'picture'),
        regions: [
            {
                color: 0x67c9ed,
                thickness: 2,
                zoom: [0, 8],
                outlines: [
                    [
                        [0.42, 0.47],
                        [0.55, 0.43],
                        [0.6, 0.53],
                        [0.47, 0.56],
                    ],
                ],
            },
        ],
    };
}

const fresh = () => ({
    hidden: new Set<number>(),
    view: { kind: 'builtin', view: 'everything' } as MapPick,
    query: '',
    scope: null as MapList['scope'],
    teleport: false,
    pins: true,
});
let screen = fresh();
let islandPins: MapPin[] | undefined;
const styles = new Map<string, number>();
const defaults = { labels: true, regions: true, clusters: true };
let look = defaults;
let currentMap = '';

export function demoWatch(map = '') {
    if (!map) {
        styles.clear();
        look = defaults;
    }
    currentMap = map;
    screen = fresh();
}

/** As base64 bits, lowest first. */
function encode(on: Iterable<number>, length: number): string {
    const bytes = new Uint8Array(Math.ceil(length / 8));
    for (const at of on) bytes[at >> 3]! |= 1 << (at & 7);
    return btoa(String.fromCharCode(...bytes));
}

const except = (group: number) => new Set(groups.map((_, i) => i).filter((i) => i !== group));
const savedGroup = (id: string) => (id === 'treasure' ? 0 : 1);

function apply(change: MapCommand) {
    switch (change.type) {
        case 'group':
            if (change.shown) screen.hidden.delete(change.group);
            else screen.hidden.add(change.group);
            break;
        case 'category':
            screen.hidden = change.shown ? new Set() : except(-1);
            break;
        case 'show_only':
            screen.hidden = except(change.group);
            break;
        case 'view': {
            screen.view = change.view;
            screen.teleport = false;
            const { view } = change;
            screen.hidden =
                view.kind === 'saved'
                    ? except(savedGroup(view.id))
                    : view.view === 'nothing'
                      ? except(-1)
                      : new Set();
            break;
        }
        case 'query':
            screen.query = change.query.trim().toLowerCase();
            break;
        case 'scope':
            screen.scope = change.group;
            break;
        case 'style':
            styles.set(currentMap, change.set);
            break;
        case 'labels':
        case 'regions':
        case 'clusters':
            look = { ...look, [change.type]: change.on };
            break;
        case 'teleport_only':
            screen.teleport = change.on;
            break;
        case 'pins':
            screen.pins = change.shown;
            break;
    }
}

/** The ready state over the current Found, as the app sends it before the list that counts it. */
export function demoReady(): Extract<MapStatus, { status: 'ready' }> {
    return {
        status: 'ready',
        base: 1,
        scene: 1,
        progress,
        found: encode(found, count),
        notes: 0,
        files: 0,
    };
}

/** The demo has one category; every other pin has a teleport position. */
export function demoList(change?: MapCommand): MapList {
    if (change) apply(change);
    const { hidden, view, scope, query, teleport } = screen;
    const builtin = view.kind === 'builtin' ? view.view : undefined;
    islandPins ??= island().pins;
    const marked = new Set(found);
    const tallies = groups.map((): [number, number] => [0, 0]);
    const on: number[] = [];
    let completed = 0;
    const available: MapList['available'] = [0, 0];
    islandPins.forEach((pin, i) => {
        const group = pin.group![1];
        if (scope && group !== scope[1]) return;
        if (query && !`${pin.name} ${groups[group]!.name}`.toLowerCase().includes(query)) return;
        const done = marked.has(i);
        available[0] += Number(done);
        available[1]++;
        if (
            (!scope && hidden.has(group)) ||
            (teleport && i % 2) ||
            (builtin === 'unfound' && done) ||
            (builtin === 'found' && !done)
        )
            return;
        on.push(i);
        completed += Number(done);
        tallies[group]![0] += Number(done);
        tallies[group]![1]++;
    });
    const byFound = builtin === 'found' || builtin === 'unfound';
    const active =
        view.kind === 'saved'
            ? view
            : teleport
              ? null
              : !hidden.size
                ? { kind: 'builtin' as const, view: byFound ? builtin : ('everything' as const) }
                : !byFound && hidden.size === groups.length
                  ? { kind: 'builtin' as const, view: 'nothing' as const }
                  : null;
    return {
        scene: 1,
        progress,
        places: encode(on, count),
        stage: scope && hidden.has(scope[1]) ? encode([], count) : null,
        tally: [completed, on.length],
        groups: tallies,
        hidden: encode(hidden, groups.length),
        regions: '',
        teleport_only: teleport,
        teleports: true,
        pins: screen.pins,
        query,
        scope,
        look,
        set: styles.get(currentMap) ?? 0,
        available,
        views: [{ id: 'treasure', name: 'Treasure hunt' }],
        packs: [['North Bay', [{ id: 'pack/sights', name: 'Sightseeing' }]]],
        view: active,
        changed:
            view.kind === 'saved' &&
            (teleport || hidden.size !== groups.length - 1 || hidden.has(savedGroup(view.id))),
    };
}

const directions = `<div><table>
<thead><tr><th>Route</th><th>Directions</th></tr></thead>
<tbody>
<tr><td>Trail No. 008</td><td><span>Previous trail</span></td></tr>
<tr><td>Trail No. 008</td><td>Follow the trail to the <strong>old lighthouse</strong>.</td></tr>
<tr><td>Trail No. 009</td><td>Cross the bridge and take the <em>north</em> path.</td></tr>
</tbody></table></div>`;

const terrain = Object.keys(import.meta.glob('./terrain/4096.jpg')).length > 0;

export function demoReader(): SceneReader {
    const life = new AbortController();
    const images = rasters(life.signal);
    return {
        ...images,
        close: () => life.abort(),
        async scene() {
            const scene = island();
            if (!terrain) {
                scene.sets = [];
                scene.icons = [];
                for (const group of scene.categories[0]!.groups) group.icon = null;
                for (const pin of scene.pins) pin.icon = null;
            }
            return scene;
        },
        async pin(handle) {
            return {
                description_html: directions,
                teleport: null,
                position: [-582.2511158272987, -464.385534082916, 134.970458984375 + handle],
                pictures: terrain ? 2 : 0,
            };
        },
        async picture(_pin, item, signal) {
            const bytes = await images.tile(1, 1, item, 0, signal);
            return new Blob([bytes], { type: 'image/jpeg' });
        },
    };
}

export function rasters(signal: AbortSignal): MapImages {
    async function read(file: string, request?: AbortSignal) {
        const response = await fetch(`./demo/terrain/${file}`, {
            mode: 'same-origin',
            credentials: 'omit',
            redirect: 'error',
            cache: 'no-store',
            signal: request ? AbortSignal.any([signal, request]) : signal,
        });
        if (!response.ok) throw new Error('Missing fixture');
        return new Uint8Array(await response.arrayBuffer());
    }
    return {
        signal,
        symbol: (id, request) => read(`${id}.png`, request),
        tile: (set, z, x, y, request) => {
            const ground = sets[set]!;
            const key = ground.max === 0 ? ground.size : `${z}-${x}-${y}`;
            return read(`${key}.jpg`, request);
        },
    };
}
