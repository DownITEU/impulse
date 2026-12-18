import { describe, expect, it } from 'vitest';

import type { CheatRow, Line } from '@/api';
import { countMods, type Ready, type Values } from '@/session/state';

import { countRefused } from './refused';
import {
    columns,
    countShown,
    countToggles,
    displayed,
    interactive,
    isStaged,
    type Node,
    nest,
    outline,
    pickOf,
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
    ...more,
});
const row = (index: number, level = 0): Line => ({ line: 'row', cheat: index, level });
const group = (name: string, level = 1): Line => ({ line: 'group', key: name, name, level });
const unsupported = (level: number, cheats: number[]): Line => ({
    line: 'unsupported',
    key: `${level}/unsupported`,
    level,
    kinds: 'Lua, text',
    cheats,
});

// 0 Health, 1 Money (actions 2 and 3), 2 Freeze, 3 = 100000, 4 Lua one, 5 Text one.
const ready = (lines: Line[]): Ready => ({
    state: 'ready',
    sections: [{ key: 'player', name: 'Player', pinned: false, lines }],
    cheats: [
        cheat('Health'),
        cheat('Money', { control: { kind: 'none' }, actions: [2, 3] }),
        cheat('Freeze', { label: 'Freeze', pinnable: false }),
        cheat('Set', { label: '= 100000', control: { kind: 'button' }, pinnable: false }),
        cheat('Script', { control: { kind: 'none' } }),
        cheat('Notes', { control: { kind: 'none' } }),
    ],
    collections: [],
});
const shownOf = (sheet: Ready, query: string) => shownSections(outline(sheet), sheet, query);
const names = (nodes: Node[]): string[] =>
    nodes.map((node) => (node.kind === 'row' ? `#${node.cheat}` : node.key));

const section = (name: string, rows: number): Shown => ({
    section: { key: name, name, pinned: false, lines: [] },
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
        const nodes = nest([
            row(0),
            group('A'),
            row(1, 1),
            group('B', 2),
            row(2, 2),
            group('C'),
            row(3, 1),
        ]);
        expect(names(nodes)).toEqual(['#0', 'A', 'C']);
        const [, a] = nodes;
        expect(a?.kind === 'group' && names(a.nodes)).toEqual(['#1', 'B']);
    });

    it('puts a row or an unsupported line in the frame of its level', () => {
        const fold = nest([group('A'), row(0, 1), unsupported(0, [4])]);
        expect(fold.map((node) => node.kind)).toEqual(['group', 'unsupported']);
        const a = fold[0];
        expect(a?.kind === 'group' && names(a.nodes)).toEqual(['#0']);
        const rows = nest([group('A'), row(0, 1), row(1, 0)]);
        expect(rows.map((node) => node.kind)).toEqual(['group', 'row']);
        const inner = rows[0];
        expect(inner?.kind === 'group' && names(inner.nodes)).toEqual(['#0']);
    });
});

describe('shownSections', () => {
    const lines: Line[] = [
        row(0),
        group('Cash'),
        row(1, 1),
        group('Empty'),
        unsupported(1, [4, 5]),
    ];

    it('matches a row by the name of one of its actions', () => {
        const [shown] = shownOf(ready(lines), 'freeze');
        expect(shown && names(shown.nodes)).toEqual(['Cash']);
    });

    it('drops groups and unsupported lines with nothing left, and the section too', () => {
        expect(shownOf(ready(lines), 'zzz')).toEqual([]);
        const [shown] = shownOf(ready(lines), 'health');
        expect(shown && names(shown.nodes)).toEqual(['#0']);
    });

    it('keeps an unsupported line with the cheats that match', () => {
        const [shown] = shownOf(ready(lines), 'notes');
        const cash = shown?.nodes[0];
        const kept = cash?.kind === 'group' ? cash.nodes[0] : null;
        expect(kept?.kind === 'unsupported' && kept.nodes.map((one) => one.cheat)).toEqual([5]);
    });
});

it('keeps fold state, original indices and distinct pinned occurrences through search', () => {
    const sheet = ready([row(0), group('G'), row(1, 1), unsupported(1, [4, 5])]);
    sheet.sections.unshift({ key: 'pinned', name: 'Pinned', pinned: true, lines: [row(0)] });
    const shown = shownOf(sheet, '');
    const folds = { G: false };
    const items = displayed(shown, folds, false);
    expect(items.map((item) => item.kind)).toEqual(['section', 'row', 'section', 'row', 'fold']);
    expect(new Set(items.map((item) => item.key)).size).toBe(items.length);
    expect(displayed(shownOf(sheet, 'notes'), folds, true).at(-1)).toMatchObject({
        kind: 'row',
        cheat: 5,
    });
    expect(displayed(shown, folds, false)).toEqual(items);
});

describe('counts', () => {
    const lines: Line[] = [row(0), row(1), group('G'), unsupported(1, [4, 5])];

    it('counts outline rows: an unsupported cheat is one, an action never', () => {
        const [shown] = shownOf(ready(lines), '');
        expect(shown?.cheats.length).toBe(4);
        expect(countShown(shownOf(ready(lines), ''))).toBe(4);
        expect(countShown(shownOf(ready(lines), 'freeze'))).toBe(1);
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

describe('selection and readout controls', () => {
    const list = (more: Record<string, unknown> = {}) =>
        ({
            kind: 'selection',
            options: ['A', 'B', 'C'],
            presets: [],
            apply: false,
            add: false,
            ...more,
        }) as Extract<CheatRow['control'], { kind: 'selection' }>;

    it('picks an index, or the preset a value equals, and nothing for -1', () => {
        expect(pickOf(list(), 2)).toBe(2);
        expect(pickOf(list(), -1)).toBeUndefined();
        expect(pickOf(list(), 3)).toBeUndefined();
        expect(pickOf(list({ presets: [0.1, 0.5, 2] }), 0.1)).toBe(0);
        expect(pickOf(list({ presets: [0.1, 0.5, 2] }), 0.3)).toBeUndefined();
    });

    it('is staged only while a Set draft differs from what is shown', () => {
        expect(isStaged(list({ apply: true }), 1, 0)).toBe(true);
        expect(isStaged(list({ apply: true }), 1, 1)).toBe(false);
        expect(isStaged(list({ apply: true, add: true }), 1, 0)).toBe(false);
        const number = {
            kind: 'number',
            min: null,
            max: null,
            step: 1,
            apply: true,
            add: false,
            once: false,
        } as const;
        expect(isStaged(number, 5, 4)).toBe(true);
        expect(isStaged({ ...number, add: true }, 5, 4)).toBe(false);
        expect(isStaged(number, null, 4)).toBe(false);
    });

    it('leaves a readout and an empty list without a control', () => {
        expect(interactive({ kind: 'readout', options: ['A'] })).toBe(false);
        expect(interactive(list({ options: [] }))).toBe(false);
        expect(interactive(list())).toBe(true);
    });
});
