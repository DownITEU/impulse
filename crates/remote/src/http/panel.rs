//! Static files negotiate gzip here. Private map pages do too, only when their reader asked; fonts and images never.

use std::io::Read;

use async_net::TcpStream;
use client::api::ServerSide;
use flate2::read::GzDecoder;
use http::StatusCode;

use super::{
    CACHE_NONE, Request, answer, answer_cached, device,
    encoding::{GZIP, VARY},
    refuse, within,
};

const CACHE_ASSET: &str = "public, max-age=31536000, immutable";

/// A paired device's page opens in the app's theme: else the kit's shows until the socket brings it.
async fn themed(request: &Request, side: &ServerSide, page: &[u8]) -> Option<Vec<u8>> {
    device(request, side).await.ok()?;
    styled(page, &side.feed().style()?)
}

fn styled(page: &[u8], style: &str) -> Option<Vec<u8>> {
    let at = page.windows(5).position(|tag| tag == b"<html")? + 5;
    Some([&page[..at], format!(r#" style="{style}""#).as_bytes(), &page[at..]].concat())
}

fn cache_of(name: &str) -> &'static str {
    if name.starts_with("assets/") { CACHE_ASSET } else { CACHE_NONE }
}

fn kind(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or_default() {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript",
        "css" => "text/css",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "png" => "image/png",
        "json" | "webmanifest" => "application/json",
        _ => "application/octet-stream",
    }
}

struct Asset {
    name: &'static str,
    data: &'static [u8],
    size: usize,
}

static PANEL: &[Asset] = include!(concat!(env!("OUT_DIR"), "/panel.rs"));

impl Asset {
    fn unpack(&self) -> Option<Vec<u8>> {
        let mut body = Vec::with_capacity(self.size);
        GzDecoder::new(self.data).take(self.size as u64 + 1).read_to_end(&mut body).ok()?;
        (body.len() == self.size).then_some(body)
    }
}

pub(super) async fn serve(stream: &mut TcpStream, request: &Request, side: &ServerSide) {
    let name = match request.path.split('?').next().unwrap_or_default().trim_start_matches('/') {
        "" => "index.html",
        name => name,
    };
    let Some(asset) = PANEL.iter().find(|file| file.name == name) else {
        if name == "index.html" {
            return answer(stream, StatusCode::SERVICE_UNAVAILABLE, "text/plain", b"The panel is not built: scripts\\panel.ps1", "").await;
        }
        return refuse(stream, StatusCode::NOT_FOUND).await;
    };
    let packed = asset.data.len() < asset.size;
    let (body, headers) = if packed && request.encoding.gzip() {
        (None, GZIP)
    } else if !request.encoding.identity() {
        return refuse(stream, StatusCode::NOT_ACCEPTABLE).await;
    } else if packed {
        let Some(bytes) = within(blocking::unblock(move || asset.unpack())).await.flatten() else {
            return refuse(stream, StatusCode::SERVICE_UNAVAILABLE).await;
        };
        (Some(bytes), VARY)
    } else if name == "index.html" {
        (themed(request, side, asset.data).await, "")
    } else {
        (None, "")
    };
    answer_cached(stream, StatusCode::OK, kind(name), body.as_deref().unwrap_or(asset.data), cache_of(name), headers).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_style_goes_on_the_root() {
        let page = styled(b"<!doctype html><html lang=\"en\"><head>", "--unit:4px;").unwrap();
        assert_eq!(page, b"<!doctype html><html style=\"--unit:4px;\" lang=\"en\"><head>");
    }

    #[test]
    fn only_hashed_assets_are_cached() {
        assert_eq!(cache_of("assets/index-abc123.js"), CACHE_ASSET);
        assert_eq!(cache_of("index.html"), CACHE_NONE);
        assert_eq!(cache_of("favicon.svg"), CACHE_NONE);
    }

    #[test]
    fn packed_files_match_the_panel_build() {
        let dist = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/panel/dist");
        for asset in PANEL {
            let raw = std::fs::read(dist.join(asset.name)).unwrap();
            assert_eq!(raw.len(), asset.size);
            if asset.data.len() < asset.size {
                assert_ne!(asset.name, "index.html");
                assert!(asset.unpack().unwrap() == raw, "{}", asset.name);
            } else {
                assert!(asset.data == raw, "{}", asset.name);
            }
        }
    }
}
