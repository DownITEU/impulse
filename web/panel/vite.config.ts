import { readFileSync } from 'node:fs';
import { fileURLToPath, URL } from 'node:url';
import tailwindcss from '@tailwindcss/vite';
import { tweakUi } from '@tweak/ui/vite';
import vue from '@vitejs/plugin-vue';
import { defineConfig, type Plugin } from 'vite';

import { panelLocales } from './locales.ts';

/** The page loads over Wi-Fi on every pairing, and the exe carries it. Fonts come from the PC. */
const BUDGET = { code: 500 * 1024, map: 1800 * 1024 };

function budget(): Plugin {
    return {
        name: 'panel-budget',
        apply: 'build',
        buildStart() {
            this.emitFile({
                type: 'asset',
                name: 'maplibre-license.txt',
                source: readFileSync(
                    new URL('./node_modules/maplibre-gl/LICENSE.txt', import.meta.url),
                ),
            });
        },
        generateBundle: {
            order: 'post',
            handler(_, bundle) {
                const entry = new Set<string>();
                function visit(name: string) {
                    if (entry.has(name)) return;
                    entry.add(name);
                    const chunk = bundle[name];
                    if (chunk?.type !== 'chunk') return;
                    chunk.imports.forEach(visit);
                    chunk.viteMetadata?.importedCss.forEach(visit);
                    chunk.viteMetadata?.importedAssets.forEach(visit);
                }
                for (const file of Object.values(bundle)) {
                    if (file.type === 'chunk' && file.isEntry) visit(file.fileName);
                }
                const size = { code: 0, map: 0 };
                for (const file of Object.values(bundle)) {
                    const name = file.fileName;
                    if (/\.(woff2?|ttf|otf)$/i.test(name))
                        this.error(`Unexpected panel font: ${name}`);
                    const part = entry.has(name) || name.endsWith('.html') ? 'code' : 'map';
                    size[part] += Buffer.byteLength(
                        file.type === 'chunk' ? file.code : file.source,
                    );
                }
                for (const part of ['code', 'map'] as const) {
                    if (size[part] > BUDGET[part])
                        this.error(
                            `the panel's ${part} is ${size[part]} bytes, over its ${BUDGET[part]}`,
                        );
                }
            },
        },
    };
}

export default defineConfig({
    plugins: [vue(), tailwindcss(), tweakUi({ sources: ['src'] }), panelLocales(), budget()],
    base: './',
    resolve: {
        alias: [{ find: '@', replacement: fileURLToPath(new URL('./src', import.meta.url)) }],
    },
    server: {
        host: '127.0.0.1',
        port: 4173,
        strictPort: true,
        fs: { allow: ['.', '../../crates/shell/assets/fonts', '../../crates/shell/assets/icons'] },
    },
    worker: { format: 'es' },
    build: {
        outDir: 'dist',
        assetsDir: 'assets',
        target: 'es2022',
        sourcemap: false,
        chunkSizeWarningLimit: 1200,
    },
});
