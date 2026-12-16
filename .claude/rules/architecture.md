# Architecture

## Layers

- `app` composes; `shell` is the UI and `client` its logic without GPUI; `wand` is a source behind `model`'s capability traits, reached through `client::Registry`; `client::run` runs a trainer, naming no source; `agent` is the only way into a game's process, but for the user's own Cheat Engine, driven by `tables`: once CE opened a pid, nothing goes to it unless it is still the process found; the leaves know no crate of ours but `model`.
- Dependencies point one way. The allowed edges are `GRAPH` in `crates/checks/src/graph.rs`; a change of an edge edits it in the same change.
- GPUI only in `shell` and `app`.
- Everything that talks to WeMod/Wand, names it or touches its files is in `wand`, and only `app` names `wand`. The UI and a run speak `model` types.

## Where new code goes

- A feature is a folder or a crate with one public surface; other code uses that surface, never its fields.
- One owner per piece of state; others hold projections of it.
- A reaction in another feature subscribes to an event; it is never a call someone must remember to make.
- UI is the kit's (`tweak_ui`, in `../tweak-ui`): reuse its widgets, tokens and hosts. Where it falls short, propose the kit change (a prop, a look, a widget) and make it there, never a raw `div` dressed as a control or a workaround around a kit widget in `shell`.
- A view renders and sends commands: it does not await a source, write a file or call Win32. Media it draws loads through `client::media` off the UI thread, or `img(url)` (GPUI's http client is `ui::art`'s, over the same cache).
- Operations on a game's process go in `agent`, with data in and data out; Win32 calls go in a leaf crate behind a data-only interface.
- Every file the app keeps is written through `disk::replace` (or `disk::stage`); a missing or damaged file means the defaults, one of another version is left as it is. A `Stored<T>` at a path named in `client::storage::Paths`.

## Large collections

- Before building a list, search or map, name its size limit, what runs per data change and what runs per frame. Assume thousands of items for user or remote data, including map markers and online `.CT` results.
- Build only the viewport plus bounded neighbors. Cull markers before icon work. Clipping and a growing Show More prefix do not bound layout. Keep focus, selection and actions tied to stable IDs across recycling and reordering.
- Filter, rank, join and count when their inputs change, never on scroll or hover. Index repeated lookups instead of scanning once per item. Totals and bulk actions cover all matches, not just mounted rows.
- Page remote results where supported. Drop stale replies on a new query. Keep media, editors and caches scoped to their use; closing a view releases its large projections.
- Check with thousands of synthetic items. At a fixed viewport, count builds and full passes, not milliseconds in CI. One representative release comparison is enough for a clear win. Aim for 120 FPS (8.33 ms for the whole frame); CPU time alone is not FPS.

## Standing goals

- Local first: the disk copy shows first, the network only refreshes it; nothing is downloaded ahead for a game the user did not open.
- Speed and memory first: no allocation or formatting per frame, no polling where an event exists, no thread without need. Measure in a release build, memory as the private working set (`scripts\ui.ps1` `mem:`).
