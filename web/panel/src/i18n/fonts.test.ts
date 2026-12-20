import { describe, expect, it, vi } from 'vitest';

import { mapFont, scripted } from './fonts';

it('waits only for the first bold face, falls back on failure or timeout and releases a retired map', async () => {
    const load = vi
        .fn()
        .mockRejectedValueOnce(new Error())
        .mockReturnValue(new Promise(() => {}));
    const previous = Object.getOwnPropertyDescriptor(document, 'fonts');
    const check = (font: string) => font.endsWith('sans-serif');
    Object.defineProperty(document, 'fonts', { configurable: true, value: { load, check } });
    vi.useFakeTimers();
    try {
        const life = new AbortController();
        const stack = '"Chakra Petch", "Exo 2", sans-serif';
        const font = ['"sans-serif Bold"', 'sans-serif'];
        expect(await mapFont(stack, life.signal)).toEqual(font);
        expect(load).toHaveBeenCalledWith('bold 13px "Chakra Petch"');
        const pending = mapFont(stack, life.signal);
        vi.advanceTimersByTime(600);
        expect(await pending).toEqual(font);
        const retired = mapFont(stack, life.signal);
        life.abort();
        await expect(retired).rejects.toMatchObject({ name: 'AbortError' });
        expect(vi.getTimerCount()).toBe(0);
    } finally {
        vi.useRealTimers();
        if (previous) Object.defineProperty(document, 'fonts', previous);
        else Reflect.deleteProperty(document, 'fonts');
    }
});

it('keeps numbered families valid in the CSS shorthand MapLibre hands to Canvas', async () => {
    expect(await mapFont('"Exo 2", sans-serif', new AbortController().signal)).toEqual([
        '"Exo 2 Bold"',
        '"Exo 2"',
        'sans-serif',
    ]);
});

describe('the script', () => {
    it('keeps a comma in a quoted family name', () => {
        const vars: [string, string][] = [['--font-ui', '"A, B", serif']];
        expect(scripted(vars, 'ja')[0]?.[1]).toMatch(/^"A, B", "Yu Gothic UI"/);
    });

    it('puts its faces after the first font and keeps the rest once', () => {
        const vars: [string, string][] = [
            ['--font-ui', '"Chakra Petch", "Microsoft YaHei UI", sans-serif'],
            ['--unit', '4px'],
        ];
        expect(scripted(vars, 'cjk_sc')).toEqual([
            [
                '--font-ui',
                '"Chakra Petch", "Microsoft YaHei UI", "PingFang SC", "Noto Sans CJK SC", sans-serif',
            ],
            ['--unit', '4px'],
        ]);
        expect(scripted(vars, 'default')).toBe(vars);
    });
});
