# Panel demo

Run `pnpm dev` in `web/panel` and open `/?demo`. Try `/?demo=fr&theme=web&mode=light&run=live`. The demo answers commands locally. No PC session, account or game is needed.

- `index.ts` supplies sample views. `map.ts` supplies the map and the fixtures shared with tests.
- `pnpm demo-terrain` generates the optional island, tiles and pin icons in `demo/terrain/` with uv and Pillow. Run it before starting Vite. Without it the map shows the pins on a plain background.
- `pnpm demo-theme` refreshes `themes.json` from the kit's presets.
- `IMPULSE_BLESS=1 cargo test -p shell ui::fonts` refreshes `fonts.css` from the desktop font catalog.

Vite loads the demo only in development. The paired panel gets its theme and font files from the PC.
