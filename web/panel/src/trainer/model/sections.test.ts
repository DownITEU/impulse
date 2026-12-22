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
const names = (lines: Line[] = []) =>
    lines.map((line) => (line.line === 'row' ? `#${line.cheat}` : line.key));
/** What the section draws under its header with `folds`. */
const drawn = (lines: Line[], folds: Record<string, boolean>) =>
    displayed(shownSections(ready(lines), ''), folds, false).flatMap((item) => {
        if (item.kind === 'section') return [];
        return item.kind === 'row' ? `#${item.cheat}` : item.line.key;
    });

const section = (name: string, rows: number): Shown => ({
    section: { key: name, name, pinned: false, lines: [] },
    lines: [],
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

describe('displayed', () => {
    it('folds the lines of a group until a group of its level or less', () => {
        const lines = [
            row(0),
            group('A'),
            row(1, 1),
            group('B', 2),
            row(2, 2),
            group('C'),
            row(3, 1),
        ];
        expect(drawn(lines, {})).toEqual(['#0', 'A', '#1', 'B', '#2', 'C', '#3']);
        expect(drawn(lines, { A: false })).toEqual(['#0', 'A', 'C', '#3']);
        expect(drawn(lines, { B: false })).toEqual(['#0', 'A', '#1', 'B', 'C', '#3']);
    });

    it('leaves a row or an unsupported line of a lesser level out of the group above', () => {
        const folds = { A: false, '0/unsupported': true };
        const fold = [group('A'), row(0, 1), unsupported(0, [4])];
        expect(drawn(fold, folds)).toEqual(['A', '0/unsupported', '#4']);
        expect(drawn([group('A'), row(0, 1), row(1, 0)], folds)).toEqual(['A', '#1']);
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
        const [shown] = shownSections(ready(lines), 'freeze');
        expect(names(shown?.lines)).toEqual(['Cash', '#1']);
    });

    it('drops groups and unsupported lines with nothing left, and the section too', () => {
        expect(shownSections(ready(lines), 'zzz')).toEqual([]);
        const [shown] = shownSections(ready(lines), 'health');
        expect(names(shown?.lines)).toEqual(['#0']);
    });

    it('keeps the groups around a match, not those that ended before it', () => {
        const nested = [group('A'), group('B', 2), row(1, 2), group('C', 2), row(0, 2), row(2, 0)];
        const kept = (query: string) => names(shownSections(ready(nested), query)[0]?.lines);
        expect(kept('health')).toEqual(['A', 'C', '#0']);
        expect(kept('money')).toEqual(['A', 'B', '#1']);
        expect(kept('freeze')).toEqual(['A', 'B', '#1', '#2']);
    });

    it('keeps an unsupported line with the cheats that match', () => {
        const [shown] = shownSections(ready([...lines, unsupported(0, [4])]), 'notes');
        expect(shown?.lines).toEqual([group('Empty'), unsupported(1, [5])]);
    });
});

it('keeps fold state, original indices and distinct pinned occurrences through search', () => {
    const sheet = ready([row(0), group('G'), row(1, 1), unsupported(1, [4, 5])]);
    sheet.sections.unshift({ key: 'pinned', name: 'Pinned', pinned: true, lines: [row(0)] });
    const shown = shownSections(sheet, '');
    const folds = { G: false };
    const items = displayed(shown, folds, false);
    expect(items.map((item) => item.kind)).toEqual(['section', 'row', 'section', 'row', 'fold']);
    expect(new Set(items.map((item) => item.key)).size).toBe(items.length);
    expect(displayed(shownSections(sheet, 'notes'), folds, true).at(-1)).toMatchObject({
        kind: 'row',
        cheat: 5,
    });
    expect(displayed(shown, folds, false)).toEqual(items);
});

describe('counts', () => {
    const lines: Line[] = [row(0), row(1), group('G'), unsupported(1, [4, 5])];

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
