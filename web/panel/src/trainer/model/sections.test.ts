import { describe, expect, it } from 'vitest';

import type { CheatRow, Line } from '@/api';
import { countMods, type Ready, type Values } from '@/session/state';

import { countRefused } from './refused';
import {
    columns,
    countShown,
    countToggles,
    type Node,
    nest,
    type Shown,
    shownSections,
} from './sections';

const cheat = (name: string, more: Partial<CheatRow> = {}): CheatRow => ({
    name,
    description: null,
    instructions: null,
    pinned: false,
    pinnable: true,
    keys: [],
    control: { kind: 'toggle' },
    parent: null,
    depth: 0,
    actions: [],
    label: null,
    unsupported: null,
    ...more,
});
const row = (index: number, level = 0): Line => ({ line: 'row', cheat: index, level });
const group = (name: string, level = 1): Line => ({ line: 'group', name, level });

// 0 Health, 1 Money (actions 2 and 3), 2 Freeze, 3 = 100000, 4 Lua one, 5 Text one.
const ready = (lines: Line[]): Ready => ({
    state: 'ready',
    sections: [{ name: 'Player', pinned: false, lines }],
    cheats: [
        cheat('Health'),
        cheat('Money', { control: { kind: 'none' }, actions: [2, 3] }),
        cheat('Freeze', { label: 'Freeze', pinnable: false }),
        cheat('Set', { label: '= 100000', control: { kind: 'button' }, pinnable: false }),
        cheat('Script', { control: { kind: 'none' }, unsupported: 'Lua' }),
        cheat('Notes', { control: { kind: 'none' }, unsupported: 'text' }),
    ],
    collections: [],
});
const key = (...parts: (string | number)[]) => parts.join('\u0000');
const names = (nodes: Node[]): string[] =>
    nodes.map((node) => (node.kind === 'row' ? `#${node.cheat}` : node.key));

const section = (name: string, rows: number): Shown => ({
    section: { name, pinned: false, lines: [] },
    key: name,
    nodes: [],
    cheats: Array.from({ length: rows }, (_, index) => index),
});

describe('columns', () => {
    it('cuts in reading order where the rows come closest', () => {
        const [left, right] = columns([
            section('a', 1),
            section('b', 4),
            section('c', 3),
            section('d', 1),
        ]);
        expect(left.map((one) => one.section.name)).toEqual(['a', 'b']);
        expect(right.map((one) => one.section.name)).toEqual(['c', 'd']);
    });

    it('keeps a lone section in the first column', () => {
        const [left, right] = columns([section('a', 5)]);
        expect(left).toHaveLength(1);
        expect(right).toHaveLength(0);
    });
});

describe('nest', () => {
    it('holds the lines of a group until a group of its level or less', () => {
        const nodes = nest(
            [row(0), group('A'), row(1, 1), group('B', 2), row(2, 2), group('C'), row(3, 1)],
            'S',
        );
        expect(names(nodes)).toEqual(['#0', key('S', 'A', 1), key('S', 'C', 1)]);
        const [, a] = nodes;
        expect(a?.kind === 'group' && names(a.nodes)).toEqual(['#1', key('S', 'A', 1, 'B', 1)]);
    });

    it('keys same-named siblings by their place among them', () => {
        const nodes = nest(
            [
                group('Player'),
                row(0, 1),
                group('Player'),
                row(1, 1),
                group('Other'),
                group('Player', 2),
            ],
            'S',
        );
        expect(names(nodes)).toEqual([
            key('S', 'Player', 1),
            key('S', 'Player', 2),
            key('S', 'Other', 1),
        ]);
        const other = nodes[2];
        // A name is counted among its own siblings only.
        expect(other?.kind === 'group' && names(other.nodes)).toEqual([
            key('S', 'Other', 1, 'Player', 1),
        ]);
    });

    it('keys names that would join alike apart', () => {
        const nodes = nest([group('Items'), group('Items'), group('Items#2')], 'S');
        expect(new Set(names(nodes)).size).toBe(3);
    });

    it('puts a row or an unsupported line in the frame of its level', () => {
        const unsupported: Line = { line: 'unsupported', level: 0, kinds: 'Lua', cheats: [4] };
        const fold = nest([group('A'), row(0, 1), unsupported], 'S');
        expect(fold.map((node) => node.kind)).toEqual(['group', 'unsupported']);
        const a = fold[0];
        expect(a?.kind === 'group' && names(a.nodes)).toEqual(['#0']);
        const rows = nest([group('A'), row(0, 1), row(1, 0)], 'S');
        expect(rows.map((node) => node.kind)).toEqual(['group', 'row']);
        const inner = rows[0];
        expect(inner?.kind === 'group' && names(inner.nodes)).toEqual(['#0']);
    });

    it('keys two unsupported lines apart', () => {
        const unsupported = (cheats: number[]): Line => ({
            line: 'unsupported',
            level: 0,
            kinds: 'Lua',
            cheats,
        });
        const folds = names(nest([unsupported([4]), unsupported([5])], 'S'));
        expect(folds).toHaveLength(2);
        expect(new Set(folds).size).toBe(2);
    });
});

describe('shownSections', () => {
    const lines: Line[] = [
        row(0),
        group('Cash'),
        row(1, 1),
        group('Empty'),
        { line: 'unsupported', level: 1, kinds: 'Lua, text', cheats: [4, 5] },
    ];

    it('matches a row by the name of one of its actions', () => {
        const [shown] = shownSections(ready(lines), 'freeze');
        expect(shown && names(shown.nodes)).toEqual([key('Player', 1, 'Cash', 1)]);
    });

    it('drops groups and unsupported lines with nothing left, and the section too', () => {
        expect(shownSections(ready(lines), 'zzz')).toEqual([]);
        const [shown] = shownSections(ready(lines), 'health');
        expect(shown && names(shown.nodes)).toEqual(['#0']);
    });

    it('keeps an unsupported line with the cheats that match', () => {
        const [shown] = shownSections(ready(lines), 'notes');
        const cash = shown?.nodes[0];
        const kept = cash?.kind === 'group' ? cash.nodes[0] : null;
        expect(kept?.kind === 'unsupported' && kept.nodes.map((one) => one.cheat)).toEqual([5]);
    });

    it('keys same-named sections apart', () => {
        const two = { ...ready([row(0)]) };
        two.sections = [two.sections[0]!, two.sections[0]!];
        expect(shownSections(two, '').map((one) => one.key)).toEqual([
            key('Player', 1),
            key('Player', 2),
        ]);
    });
});

describe('counts', () => {
    const lines: Line[] = [
        row(0),
        row(1),
        group('G'),
        { line: 'unsupported', level: 1, kinds: 'Lua, text', cheats: [4, 5] },
    ];

    it('counts outline rows: an unsupported cheat is one, an action never', () => {
        const [shown] = shownSections(ready(lines), '');
        expect(shown?.cheats.length).toBe(4);
        expect(countShown(shownSections(ready(lines), ''))).toBe(4);
        expect(countShown(shownSections(ready(lines), 'freeze'))).toBe(1);
    });

    it('counts the sheet mods without actions', () => {
        expect(countMods(ready(lines))).toBe(4);
    });

    it('counts toggles over the rows and their actions', () => {
        const sheet = ready([row(0), row(1)]);
        const values = { values: [1, 0, 1, 0, 0, 0] } as Values;
        expect(countToggles(sheet, values, [0, 1])).toEqual({ toggles: 2, on: 2 });
        expect(countToggles(sheet, values, [0])).toEqual({ toggles: 1, on: 1 });
    });
});

describe('countRefused', () => {
    const sheet = ready([row(0), row(1)]);
    const values = (refused: [number, string][]) => ({ refused }) as Values;

    it('counts a row once, even when it and its action were refused', () => {
        expect(
            countRefused(
                sheet,
                values([
                    [1, 'a'],
                    [2, 'b'],
                    [3, 'c'],
                ]),
            ),
        ).toBe(1);
    });

    it('counts distinct rows', () => {
        expect(
            countRefused(
                sheet,
                values([
                    [0, 'a'],
                    [2, 'b'],
                ]),
            ),
        ).toBe(2);
        expect(countRefused(sheet, null)).toBe(0);
    });
});
