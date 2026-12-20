import { afterEach, expect, it, vi } from 'vitest';
import { themeFonts } from './fonts';

const fonts = new Set<FontFace>();
const previous = Object.getOwnPropertyDescriptor(document, 'fonts');

afterEach(() => {
    themeFonts([]);
    vi.unstubAllGlobals();
    if (previous) Object.defineProperty(document, 'fonts', previous);
    else Reflect.deleteProperty(document, 'fonts');
});

it('registers lazy faces once per connection and removes obsolete ones on theme changes', () => {
    const create = vi.fn(class {});
    vi.stubGlobal('FontFace', create);
    Object.defineProperty(document, 'fonts', { configurable: true, value: fonts });
    const regular = { id: 7, family: 'Exo 2', weight: '400', italic: false };
    const bold = { ...regular, id: 9, weight: '700' };
    themeFonts([regular]);
    const first = [...fonts][0]!;
    expect(create).toHaveBeenCalledWith('Exo 2', 'url("/api/fonts/7")', {
        display: 'swap',
        weight: '400',
        style: 'normal',
    });
    themeFonts([{ ...regular }, bold]);
    expect(create).toHaveBeenCalledTimes(2);
    expect(fonts.has(first)).toBe(true);
    themeFonts([bold]);
    expect(fonts.has(first)).toBe(false);
    expect(fonts.size).toBe(1);
    themeFonts([]);
    expect(fonts.size).toBe(0);
    themeFonts([regular]);
    expect(fonts.has(first)).toBe(false);
});
