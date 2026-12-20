import type { MapBuiltin, MapList, MapPick, MapViewName } from '@/api';
import type { T } from '@/i18n/texts';

type Entry = { key: string; name: string; pick?: MapPick; selected?: boolean };

function builtin(t: T, view: MapBuiltin) {
    switch (view) {
        case 'everything':
            return t('panel-map-everything');
        case 'unfound':
            return t('panel-map-unfound');
        case 'found':
            return t('panel-map-found');
        case 'nothing':
            return t('panel-map-nothing');
    }
}

export function caption(t: T, { view, views, packs }: MapList, count: number) {
    if (view?.kind !== 'saved')
        return t('panel-map-view-count', {
            view: view ? builtin(t, view.view) : t('panel-map-custom'),
            count,
        });
    const active = (item: MapViewName) => item.id === view.id;
    const own = views.find(active);
    if (own) return own.name;
    for (const [, entries] of packs) {
        const saved = entries.find(active);
        if (saved) return saved.name;
    }
    // The PC bounds the catalog independently of the active view.
    return t('panel-map-unlisted');
}

export function choices(t: T, { view, available: [done, total], views, packs }: MapList) {
    const rows: Entry[] = [{ key: 'built', name: t('panel-map-built-in') }];
    const counts = { everything: total, unfound: total - done, found: done, nothing: 0 };
    for (const id of Object.keys(counts) as MapBuiltin[]) {
        const label = builtin(t, id);
        rows.push({
            key: `b:${id}`,
            pick: { kind: 'builtin', view: id },
            selected: view?.kind === 'builtin' && view.view === id,
            name:
                id === 'nothing'
                    ? label
                    : t('panel-map-view-count', { view: label, count: counts[id] }),
        });
    }
    function section(key: string, name: string, entries: MapViewName[]) {
        if (!entries.length) return;
        rows.push({ key, name });
        for (const entry of entries)
            rows.push({
                key: `s:${entry.id}`,
                name: entry.name,
                pick: { kind: 'saved', id: entry.id },
                selected: view?.kind === 'saved' && entry.id === view.id,
            });
    }
    section('own', t('panel-map-my-views'), views);
    for (const [i, [name, entries]] of packs.entries()) section(`pack:${i}`, name, entries);
    return rows;
}
