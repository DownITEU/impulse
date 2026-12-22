import type { CheatRow, Line, Section } from '@/api';
import type { Ready, Values } from '@/session/state';
import { spot } from '@/shared/spot';

export function interactive(control: CheatRow['control']) {
    if (control.kind === 'none' || control.kind === 'readout') return false;
    return control.kind !== 'selection' || control.options.length > 0;
}

/** The option a selection shows for `value`: its index, or the index of the preset it equals. None for a value the
 *  list does not offer (-1 is no pick). */
export function pickOf(
    control: Extract<CheatRow['control'], { kind: 'selection' }>,
    value: number | undefined,
) {
    if (value === undefined) return undefined;
    const { presets, options } = control;
    const at = presets.length ? presets.indexOf(value) : value;
    return Number.isInteger(at) && at >= 0 && at < options.length ? at : undefined;
}

/** A staged draft that differs from what the control shows. An Add stages an amount, never a pending state. */
export function isStaged(
    control: CheatRow['control'],
    draft: number | string | null | undefined,
    value: number | undefined,
) {
    if (draft == null) return false;
    if (control.kind === 'number') return !control.once && !control.add && draft !== value;
    if (control.kind === 'selection')
        return control.apply && !control.add && draft !== pickOf(control, value);
    return false;
}

export function enabled(row: CheatRow, cheat: number, live: boolean, values: Values | null) {
    return live && (row.parent == null || values?.waits[cheat] === false);
}

/** A line that opens and closes: a group over the lines up to the next of its level or less, or what cannot be set
 *  in it, its rows inside. */
type Fold = Exclude<Line, { line: 'row' }>;

/** A section with only the lines the query leaves, and the cheats of its rows in order. */
export type Shown = { section: Section; lines: Line[]; cheats: number[] };

/** Whether `line` is in the group at `level` before it. */
function inside(line: Line, level: number) {
    return line.line === 'group' ? line.level > level : line.level >= level;
}

/** The lines `matches` leaves: a group or an unsupported line with nothing left goes. */
function keep(lines: Line[], matches: (cheat: number) => boolean): Line[] {
    const kept: Line[] = [];
    // The groups around this line that are not kept yet.
    let heads: Line[] = [];
    for (const line of lines) {
        heads = heads.filter((head) => inside(line, head.level));
        if (line.line === 'group') {
            heads.push(line);
            continue;
        }
        const left = cheatsOf(line).filter(matches);
        if (left.length === 0) continue;
        kept.push(...heads, line.line === 'row' ? line : { ...line, cheats: left });
        heads = [];
    }
    return kept;
}

function cheatsOf(line: Line): number[] {
    if (line.line === 'group') return [];
    return line.line === 'row' ? [line.cheat] : line.cheats;
}

/** A row matches by its own name or any of its actions'. */
function matcher(ready: Ready, query: string): (cheat: number) => boolean {
    const named = (cheat: number) => spot(ready.cheats[cheat]?.name ?? '', query) !== null;
    return (cheat) => named(cheat) || (ready.cheats[cheat]?.actions ?? []).some(named);
}

/** The sections the cheat names match `query` in: their order, their grouping, their wording. */
export function shownSections(ready: Ready, query: string): Shown[] {
    const matches = matcher(ready, query);
    return ready.sections
        .map((section) => {
            const lines = query ? keep(section.lines, matches) : section.lines;
            return { section, lines, cheats: lines.flatMap(cheatsOf) };
        })
        .filter((shown) => shown.lines.length > 0);
}

export type LineItem = { key: string } & (
    | { kind: 'row'; cheat: number; level: number }
    | { kind: 'section'; shown: Shown; open: boolean }
    | { kind: 'fold'; line: Fold; open: boolean }
);

/** A pinned row can also occur in its original section. Only the displayed occurrence owns focus. */
export function displayed(
    sections: Shown[],
    folds: Record<string, boolean>,
    searching: boolean,
): LineItem[] {
    const result: LineItem[] = [];
    const isOpen = (key: string, untouched = true) => searching || (folds[key] ?? untouched);
    for (const shown of sections) {
        const section = shown.section.key;
        const open = isOpen(section);
        result.push({ kind: 'section', key: `s:${section}`, shown, open });
        if (!open) continue;
        // The level of the closed group these lines are in.
        let closed = Number.POSITIVE_INFINITY;
        for (const line of shown.lines) {
            if (inside(line, closed)) continue;
            closed = Number.POSITIVE_INFINITY;
            if (line.line !== 'row') {
                const open = isOpen(line.key, line.line === 'group');
                result.push({ kind: 'fold', key: `g:${line.key}`, line, open });
                if (!open && line.line === 'group') closed = line.level;
                if (!open) continue;
            }
            for (const cheat of cheatsOf(line))
                result.push({
                    kind: 'row',
                    key: `r:${section}:${cheat}`,
                    cheat,
                    level: line.level,
                });
        }
    }
    return result;
}

/** Two columns in reading order, cut where their rows (a head and its rows) come closest. */
export function columns(shown: Shown[]): [Shown[], Shown[]] {
    const rows = (one: Shown) => one.cheats.length + 1;
    const total = shown.reduce((sum, one) => sum + rows(one), 0);
    let cut = 0;
    let best = Number.POSITIVE_INFINITY;
    let left = 0;
    shown.forEach((one, index) => {
        left += rows(one);
        const gap = Math.abs(total - 2 * left);
        if (gap < best) {
            best = gap;
            cut = index + 1;
        }
    });
    return [shown.slice(0, cut), shown.slice(cut)];
}

/** How many rows the sections show: a cheat in two sections counts once. */
export function countShown(shown: Shown[]): number {
    return new Set(shown.flatMap((one) => one.cheats)).size;
}

export function currentValue(
    values: Values | null,
    reported: ReadonlyMap<number, number>,
    cheat: number,
): number | undefined {
    return reported.get(cheat) ?? values?.values[cheat];
}

/** How many of `cheats` and their actions are toggles, and how many of those are on; all the sheet's by default. */
export function countToggles(
    ready: Ready,
    values: Values | null,
    cheats: Iterable<number> = ready.cheats.keys(),
    reported: ReadonlyMap<number, number> = new Map(values?.reported),
): { toggles: number; on: number } {
    const all = new Set<number>();
    for (const cheat of cheats) {
        all.add(cheat);
        for (const action of ready.cheats[cheat]?.actions ?? []) all.add(action);
    }
    let toggles = 0;
    let on = 0;
    for (const cheat of all) {
        if (ready.cheats[cheat]?.control.kind !== 'toggle') continue;
        toggles += 1;
        if (currentValue(values, reported, cheat)) on += 1;
    }
    return { toggles, on };
}
