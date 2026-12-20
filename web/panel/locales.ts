import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath, URL } from 'node:url';
import type { Plugin } from 'vite';

const ID = 'virtual:panel-locales';

/** `i18n::panel_projection`'s cut: the `panel-*` messages and `-panel-*` terms; an entry starts with its id in the first column, a comment ends it. */
export function project(source: string): string {
    let keep = false;
    const kept = source
        .replace(/\r\n/g, '\n')
        .split('\n')
        .filter((line) => {
            if (/^(#|-?[a-zA-Z])/.test(line)) keep = /^-?panel-/.test(line);
            return keep;
        });
    return `${kept.join('\n')}\n`;
}

/** `virtual:panel-locales`: each `locales/<tag>.ftl` by tag, only its `panel-*` messages, so no desktop text ships. */
export function panelLocales(): Plugin {
    return {
        name: 'panel-locales',
        resolveId: (source) => (source === ID ? `\0${ID}` : undefined),
        load(source) {
            if (source !== `\0${ID}`) return;
            const dir = fileURLToPath(new URL('../../locales', import.meta.url));
            const files = readdirSync(dir).filter((file) => file.endsWith('.ftl'));
            // All languages share the same long message ids. Send their spelling only once.
            const ids = new Map<string, number>();
            const tags = files.map((file) => {
                this.addWatchFile(join(dir, file));
                return [
                    file.slice(0, -'.ftl'.length),
                    project(readFileSync(join(dir, file), 'utf8')).replace(
                        /^-?panel-[\w-]+/gm,
                        (id) => {
                            if (!ids.has(id)) ids.set(id, ids.size);
                            return String(ids.get(id));
                        },
                    ),
                ];
            });
            return `const ids = ${JSON.stringify([...ids.keys()])};
                const texts = ${JSON.stringify(Object.fromEntries(tags))};
                for (const tag in texts) texts[tag] = texts[tag].replace(/^\\d+/gm, i => ids[i]);
                export default texts;`;
        },
    };
}
