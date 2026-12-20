import { readFileSync } from 'node:fs';
import { fileURLToPath, URL } from 'node:url';
import tailwindcss from '@tailwindcss/vite';
import { tweakUi } from '@tweak/ui/vite';
import vue from '@vitejs/plugin-vue';
import { defineConfig, type Plugin } from 'vite';

import { panelLocales } from './locales.ts';

/** MapLibre's licence ships beside it; fonts come from the PC. */
function bundle(): Plugin {
    return {
        name: 'panel-bundle',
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
        generateBundle(_, files) {
            for (const name of Object.keys(files)) {
                if (/\.(woff2?|ttf|otf)$/i.test(name)) this.error(`Unexpected panel font: ${name}`);
            }
        },
    };
}

export default defineConfig({
    plugins: [vue(), tailwindcss(), tweakUi({ sources: ['src'] }), panelLocales(), bundle()],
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
