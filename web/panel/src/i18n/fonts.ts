import type { PanelScript } from '@/api';

/** Han forms differ by language: each script's own faces, by platform. */
const FACES: Record<PanelScript, string[]> = {
    default: [],
    ja: ['"Yu Gothic UI"', '"Hiragino Sans"', 'Meiryo', '"Noto Sans CJK JP"', '"Noto Sans JP"'],
    cjk_sc: ['"Microsoft YaHei UI"', '"PingFang SC"', '"Noto Sans CJK SC"'],
    cjk_tc: ['"Microsoft JhengHei UI"', '"PingFang TC"', '"Noto Sans CJK TC"', '"Noto Sans TC"'],
};
const FONTS = new Set(['--font-ui', '--font-mono']);

// The kit quotes family names and strips quotes and backslashes from their contents.
function families(stack: string) {
    return (
        stack
            .match(/"[^"]*"|[^",]+/g)
            ?.map((name) => name.trim())
            .filter(Boolean) ?? []
    );
}

/** MapLibre awaits the entire stack itself before caching its glyphs. Exclude pending faces. */
export async function mapFont(stack: string, signal: AbortSignal) {
    const names = families(stack);
    signal.throwIfAborted();
    if (document.fonts && names.length) {
        await new Promise<void>((resolve) => {
            const done = () => {
                window.clearTimeout(timer);
                signal.removeEventListener('abort', done);
                resolve();
            };
            const timer = window.setTimeout(done, 600);
            signal.addEventListener('abort', done);
            document.fonts.load(`bold 13px ${names[0]}`).then(done, done);
        });
    }
    signal.throwIfAborted();
    const ready = names.filter(
        (name) =>
            !name.includes(',') && (!document.fonts || document.fonts.check(`bold 13px ${name}`)),
    );
    // MapLibre reads the weight from the first name. Canvas rejects bare numbers in names like Exo 2.
    const first = ready[0]?.replace(/^"|"$/g, '') || 'sans-serif';
    return [`"${first} Bold"`, ...ready];
}

/** The theme with the script's faces right after each font's first: Latin stays the theme's, Han the language's. */
export function scripted(vars: [string, string][], script: PanelScript): [string, string][] {
    const faces = FACES[script];
    if (faces.length === 0) return vars;
    return vars.map(([name, value]) => {
        if (!FONTS.has(name)) return [name, value];
        const [first = '', ...rest] = families(value);
        return [
            name,
            [first, ...faces, ...rest.filter((family) => !faces.includes(family))].join(', '),
        ];
    });
}
