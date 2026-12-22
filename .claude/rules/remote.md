---
paths:
  - "crates/remote/**"
---

# remote

The remote panel's server: the built panel, `POST /pair`, covers and the WebSocket at `/ws`, on this machine's LAN address (the route's, or one the user chose). Transport only: pairing, tokens, commands and covers are asked of the app through `client::api::ServerSide`; the views it sends are the app's, already serialized. One future owns the listener and every connection, on GPUI's background executor.

## Invariants
- Private-range peers only, and 100.64.0.0/10 (Tailscale's) only while serving on such an address, which only the user's choice does: some providers share that range among customers; `Host` must be the address served, `Origin` too for `/pair` and `/ws`. A cover, `/ws` and the themed page need the device cookie; the app says whose it is.
- Every read, write and ask of the app is bounded in size and time (`DEADLINE`); a socket that stops reading, stays silent for two pings or waits on a stalled app is dropped; connections are capped. A duplicate `Host` or `Origin`, or any `Transfer-Encoding`, drops the request.
- Every answer closes its connection and is `no-store`, but the panel's hashed `assets/` (immutable). The cookie is `HttpOnly; SameSite=Strict`. A token or a code is never logged.
- A map watch belongs to the socket, and so do its list and its screen's commands: a `map` command without a live watch is dropped. A private map GET needs a live watch of that scene by the cookie's device through the last write. It never falls through to panel assets.
- Only an active watch may act. A queued move must still belong to that watch, request, scene and run when it commits.
- Pin media are bounded photo previews only. Card counts and item handles use the same filtered order.
- A paired device can request only a face in the current theme. Serve the registered bytes, never a system font or a file selected by the request.

## Traps
- Cargo embeds the panel in debug and release. A build without `web/panel/dist` answers 503; a new panel build shows at the next cargo build.
- Only static files and scene pages negotiate gzip; a page only when the reader sent `X-Map-Gzip: 1`, it is at least 1 KiB and it shrinks. Never images, fonts, covers or cards. `Content-Length` is what is sent: the map reader checks the decoded length of a gzip page against `X-Map-Bytes` (page 0) or the exact page size.
- The WebSocket handshake is `async-tungstenite`'s, over the bytes the head read already took (`Replay`).
- A socket sends the newest of each view kind, in order, and its device's notes; a revoked device's sockets close at their next look.
- A token is the app's to check: the server passes the cookie on, whatever its shape.

## Decisions
- A paired device's `index.html` carries the newest theme as `<html style>` (`Feed::style`): the page never opens in the kit's default look, and keeps nothing in the browser.
- A chosen address this PC no longer has falls back to the route's, so the panel stays up; a phone pairs again on a new address, as its cookie is the old origin's.
