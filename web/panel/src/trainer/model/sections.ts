import type { CheatRow, Line, Section } from '@/api';
import type { Ready, Values } from '@/session/state';
import { spot } from '@/shared/spot';

export function interactive(control: CheatRow['control']) {
    return control.kind !== 'none' && (control.kind !== 'selection' || control.options.length > 0);
}

export function enabled(row: CheatRow, cheat: number, live: boolean, values: Values | null) {
    return live && (row.parent == null || values?.waits?.[cheat] === false);
}

/** A row drawn on its own, `level` groups deep. */
export type RowNode = { kind: 'row'; cheat: number; level: number };
/** A deeper group: its header and the lines that are its own. `key` names its fold. */
export type GroupNode = { kind: 'group'; key: string; name: string; level: number; nodes: Node[] };
/** What cannot be set in the group above: one fold line, its rows inside. */
export type UnsupportedNode = {
    kind: 'unsupported';
    key: string;
    level: number;
    kinds: string;
    nodes: RowNode[];
};
export type Node = RowNode | GroupNode | UnsupportedNode;

/** A section's lines as a tree. */
export type Outline = { section: Section; nodes: Node[] };
/** A section with only the lines the query leaves, and the cheats of its rows in order. */
export type Shown = Outline & { cheats: number[] };

type Frame = { level: number; nodes: Node[] };

/** The flat lines as a tree: a group holds the lines up to the next group of its level or less, and a row or an
 *  unsupported line goes to the frame of its own level. */
export function nest(lines: Line[]): Node[] {
    const top: Frame = { level: 0, nodes: [] };
    const stack = [top];
    const current = () => stack.at(-1) ?? top;
    for (const line of lines) {
        if (line.line === 'group') {
            while (stack.length > 1 && current().level >= line.level) stack.pop();
            const group: GroupNode = {
                kind: 'group',
                key: line.key,
                name: line.name,
                level: line.level,
                nodes: [],
            };
            current().nodes.push(group);
            stack.push({ level: line.level, nodes: group.nodes });
        } else if (line.line === 'row') {
            while (stack.length > 1 && current().level > line.level) stack.pop();
            current().nodes.push({ kind: 'row', cheat: line.cheat, level: line.level });
        } else {
            while (stack.length > 1 && current().level > line.level) stack.pop();
            const nodes = line.cheats.map(
                (cheat): RowNode => ({ kind: 'row', cheat, level: line.level }),
            );
            current().nodes.push({
                kind: 'unsupported',
                key: line.key,
                level: line.level,
                kinds: line.kinds,
                nodes,
            });
        }
    }
    return top.nodes;
}

/** Each section's tree: made once per sheet, filtered per query. */
export function outline(ready: Ready): Outline[] {
    return ready.sections.map((section) => ({ section, nodes: nest(section.lines) }));
}

/** The nodes `matches` leaves: an empty group or unsupported line goes. */
export function keep(nodes: Node[], matches: (cheat: number) => boolean): Node[] {
    return nodes.flatMap((node): Node[] => {
        if (node.kind === 'row') return matches(node.cheat) ? [node] : [];
        if (node.kind === 'group') {
            const inner = keep(node.nodes, matches);
            return inner.length > 0 ? [{ ...node, nodes: inner }] : [];
        }
        const rows = node.nodes.filter((row) => matches(row.cheat));
        return rows.length > 0 ? [{ ...node, nodes: rows }] : [];
    });
}

/** The cheats of the rows in `nodes`, in order. */
export function cheatsIn(nodes: Node[]): number[] {
    return nodes.flatMap((node) => (node.kind === 'row' ? [node.cheat] : cheatsIn(node.nodes)));
}

/** A row matches by its own name or any of its actions'. */
function matcher(ready: Ready, query: string): (cheat: number) => boolean {
    const named = (cheat: number) => spot(ready.cheats[cheat]?.name ?? '', query) !== null;
    return (cheat) => named(cheat) || (ready.cheats[cheat]?.actions ?? []).some(named);
}

/** The sections the cheat names match `query` in: their order, their grouping, their wording. */
export function shownSections(outlined: Outline[], ready: Ready, query: string): Shown[] {
    const matches = matcher(ready, query);
    return outlined
        .map(({ section, nodes }) => {
            const kept = query ? keep(nodes, matches) : nodes;
            return { section, nodes: kept, cheats: cheatsIn(kept) };
        })
        .filter((shown) => shown.nodes.length > 0);
}

export type LineItem = { key: string } & (
    | RowNode
    | { kind: 'section'; shown: Shown; open: boolean }
    | { kind: 'fold'; node: GroupNode | UnsupportedNode; open: boolean }
);

/** A pinned row can also occur in its original section. Only the displayed occurrence owns focus. */
export function displayed(
    sections: Shown[],
    folds: Record<string, boolean>,
    searching: boolean,
): LineItem[] {
    const result: LineItem[] = [];
    function append(nodes: Node[], section: string) {
        for (const node of nodes) {
            if (node.kind === 'row') {
                result.push({ ...node, key: `r:${section}:${node.cheat}` });
            } else {
                const open = searching || (folds[node.key] ?? node.kind === 'group');
                result.push({ kind: 'fold', key: `g:${node.key}`, node, open });
                if (open) append(node.nodes, section);
            }
        }
    }
    for (const shown of sections) {
        const key = shown.section.key;
        const open = searching || (folds[key] ?? true);
        result.push({ kind: 'section', key: `s:${key}`, shown, open });
        if (open) append(shown.nodes, key);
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

/** How many of `cheats` and their actions are toggles, and how many of those are on; all the sheet's by default. */
export function countToggles(
    ready: Ready,
    values: Values | null,
    cheats: Iterable<number> = ready.cheats.keys(),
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
        if (values?.values[cheat]) on += 1;
    }
    return { toggles, on };
}
