//! Group icons: one-glyph subsets of WeMod's icon fonts, kept on disk and turned into outlines. A game's own font
//! (`<game>:<name>`) spells each icon as a ligature, often a color picture, served as `wand:icon/<game>/<name>`.

use std::{
    collections::HashMap,
    fs,
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

use anyhow::{Context, Result, bail};
use model::{Failure, FailureKind, Glyph, Icon};
use ttf_parser::{Face, GlyphId, OutlineBuilder, RasterImageFormat, Rect, gsub::SubstitutionSubtable};

use super::DIR;

const FONTS: &str = "https://fonts.wemod.com/";
const PARALLEL: usize = 8;
const PICTURE: &str = "icon/";

struct Source {
    url: String,
    file: String,
    /// A game's font: the icon is the ligature this spells, and its picture's URL.
    ligature: Option<(String, String)>,
}

// Names come from a remote file and reach a URL and a file name.
fn source(name: &str) -> Option<Source> {
    let (font, bare, glyph, game) = match name.split_once(':') {
        None => ("uicons-solid-rounded", name, format!("fi-sr-{name}"), false),
        Some(("roundies", bare)) => ("roundies", bare, bare.to_owned(), false),
        Some(("material", bare)) => ("material-symbols-rounded", bare, bare.to_owned(), false),
        Some((game, bare)) => (game, bare, bare.to_owned(), true),
    };
    let sound = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    (sound(font) && sound(bare)).then(|| Source {
        url: format!("{FONTS}?font={font}&glyphs={glyph}"),
        file: format!("{font}-{bare}.ttf"),
        ligature: game.then(|| (bare.to_owned(), format!("{}:{PICTURE}{font}/{bare}", crate::SOURCE))),
    })
}

/// The picture behind a `wand:icon/<game>/<name>` URL, from the font already on disk (blocking); `None` for another URL.
pub fn picture(data_dir: &Path, url: &str) -> Option<Result<Vec<u8>, Failure>> {
    let (game, bare) = url.strip_prefix(crate::SOURCE)?.strip_prefix(':')?.strip_prefix(PICTURE)?.split_once('/')?;
    let Some(source) = source(&format!("{game}:{bare}")).filter(|source| source.ligature.is_some()) else {
        return Some(Err(Failure { detail: format!("{url}: not an icon of ours"), ..Failure::new(FailureKind::Refused) }));
    };
    let font = fs::read(data_dir.join(DIR).join("icons").join(&source.file)).unwrap_or_default();
    let png = Face::parse(&font, 0).ok().and_then(|face| png(&face, ligature(&face, bare)?).map(<[u8]>::to_vec));
    Some(png.ok_or_else(|| Failure::new(FailureKind::NotFound)))
}

/// Sets each group's icon from `names` (as `parse::map` returns them), downloading the missing ones when `online`;
/// blocking. Returns whether some icon is still not on disk.
pub fn attach(map: &mut model::Map, names: &[Vec<String>], data_dir: &Path, online: bool) -> bool {
    let dir = data_dir.join(DIR).join("icons");
    let sources: Vec<Vec<Option<Source>>> = names
        .iter()
        .map(|row| {
            row.iter()
                .map(|name| {
                    let source = source(name);
                    if source.is_none() && !name.is_empty() {
                        log::debug!("icon {name:?} is not supported");
                    }
                    source
                })
                .collect()
        })
        .collect();

    let mut outlines: HashMap<&str, Option<Icon>> = HashMap::new();
    let mut missing: Vec<&Source> = Vec::new();
    for source in sources.iter().flatten().flatten() {
        if outlines.contains_key(source.file.as_str()) {
            continue;
        }
        match read_cached(&dir, source) {
            CachedIcon::Icon(icon) => {
                outlines.insert(&source.file, Some(icon));
            }
            CachedIcon::Absent404 => {
                outlines.insert(&source.file, None);
            }
            CachedIcon::Retry => {
                outlines.insert(&source.file, None);
                missing.push(source);
            }
        }
    }

    let next = AtomicUsize::new(0);
    thread::scope(|scope| {
        for _ in 0..if online { missing.len().min(PARALLEL) } else { 0 } {
            scope.spawn(|| {
                while let Some(source) = missing.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Err(e) = download(&dir, source) {
                        log::debug!("icon {} not downloaded: {e:#}", source.file);
                    }
                }
            });
        }
    });

    let mut retry = false;
    for source in &missing {
        match read_cached(&dir, source) {
            CachedIcon::Icon(icon) => drop(outlines.insert(&source.file, Some(icon))),
            CachedIcon::Absent404 => {}
            CachedIcon::Retry => retry = true,
        }
    }

    for (category, row) in map.categories.iter_mut().zip(&sources) {
        for (group, source) in category.groups.iter_mut().zip(row) {
            let Some(source) = source else { continue };
            group.icon = outlines.get(source.file.as_str()).cloned().flatten();
        }
    }
    retry
}

enum CachedIcon {
    Icon(Icon),
    Absent404,
    Retry,
}

fn read_cached(dir: &Path, source: &Source) -> CachedIcon {
    let Ok(bytes) = fs::read(dir.join(&source.file)) else {
        return CachedIcon::Retry;
    };
    if bytes.is_empty() {
        return CachedIcon::Absent404;
    }
    icon(&bytes, source).map_or(CachedIcon::Retry, CachedIcon::Icon)
}

fn icon(font: &[u8], source: &Source) -> Option<Icon> {
    let Some((name, url)) = &source.ligature else { return outline(font).map(Icon::Glyph) };
    let face = Face::parse(font, 0).ok()?;
    let glyph = ligature(&face, name)?;
    match png(&face, glyph) {
        Some(_) => Some(Icon::Image { url: url.clone(), cell: None }),
        None => shape(&face, glyph).map(Icon::Glyph),
    }
}

/// The glyph a font's ligatures turn `name` into.
fn ligature(face: &Face, name: &str) -> Option<GlyphId> {
    let spelled: Vec<GlyphId> = name.chars().map(|c| face.glyph_index(c)).collect::<Option<_>>()?;
    let (first, rest) = spelled.split_first()?;
    for lookup in face.tables().gsub?.lookups {
        for table in lookup.subtables.into_iter::<SubstitutionSubtable>() {
            let SubstitutionSubtable::Ligature(table) = table else { continue };
            let Some(set) = table.coverage.get(*first).and_then(|at| table.ligature_sets.get(at)) else { continue };
            if let Some(found) = set.into_iter().find(|ligature| ligature.components.into_iter().eq(rest.iter().copied())) {
                return Some(found.glyph);
            }
        }
    }
    None
}

/// The largest PNG the font draws `glyph` as.
fn png<'a>(face: &'a Face, glyph: GlyphId) -> Option<&'a [u8]> {
    face.glyph_raster_image(glyph, u16::MAX).filter(|image| image.format == RasterImageFormat::PNG).map(|image| image.data)
}

// Disk first and never revalidated: a subset under one URL does not change.
fn download(dir: &Path, source: &Source) -> Result<()> {
    let response = fetch::get(&source.url, None).context(Failure::new(FailureKind::Offline))?;
    // An empty file marks a glyph the server does not have.
    let keep: &[u8] = match response.status {
        200 => {
            icon(&response.body, source).context("invalid glyph font")?;
            &response.body
        }
        404 => &[],
        status => bail!("HTTP {status}"),
    };
    disk::replace(&dir.join(&source.file), keep)
}

fn outline(font: &[u8]) -> Option<Glyph> {
    let face = Face::parse(font, 0).ok()?;
    let mut glyph = None;
    for table in face.tables().cmap?.subtables {
        table.codepoints(|code| glyph = glyph.or_else(|| table.glyph_index(code)));
    }
    shape(&face, glyph?)
}

fn shape(face: &Face, glyph: GlyphId) -> Option<Glyph> {
    let mut path = Normalized::new(face.glyph_bounding_box(glyph)?)?;
    face.outline_glyph(glyph, &mut path)?;
    Some(Glyph { path: path.path })
}

/// Builds SVG path data fitted to the unit square, centered, y down.
struct Normalized {
    scale: f64,
    center: (f64, f64),
    path: String,
}

impl Normalized {
    fn new(bbox: Rect) -> Option<Self> {
        let (width, height) = (f64::from(bbox.x_max) - f64::from(bbox.x_min), f64::from(bbox.y_max) - f64::from(bbox.y_min));
        let size = width.max(height);
        (size > 0.).then(|| Self {
            scale: 1. / size,
            center: ((f64::from(bbox.x_min) + f64::from(bbox.x_max)) / 2., (f64::from(bbox.y_min) + f64::from(bbox.y_max)) / 2.),
            path: String::new(),
        })
    }

    fn put(&mut self, op: char, points: &[(f32, f32)]) {
        if !self.path.is_empty() {
            self.path.push(' ');
        }
        self.path.push(op);
        for &(x, y) in points {
            let x = (f64::from(x) - self.center.0) * self.scale + 0.5;
            let y = 0.5 - (f64::from(y) - self.center.1) * self.scale;
            // Adding zero turns -0 into 0.
            self.path.push_str(&format!(" {} {}", round(x), round(y)));
        }
    }
}

fn round(v: f64) -> f64 {
    (v * 1e4).round() / 1e4 + 0.
}

impl OutlineBuilder for Normalized {
    fn move_to(&mut self, x: f32, y: f32) {
        self.put('M', &[(x, y)]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.put('L', &[(x, y)]);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.put('Q', &[(x1, y1), (x, y)]);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.put('C', &[(x1, y1), (x2, y2), (x, y)]);
    }

    fn close(&mut self) {
        self.put('Z', &[]);
    }
}

#[cfg(test)]
mod tests {
    use std::env;

    use super::*;

    fn parts(name: &str) -> Option<(String, String)> {
        source(name).map(|s| (s.url, s.file))
    }

    #[test]
    fn names_map_to_one_glyph_fonts() {
        let url = |font: &str, glyph: &str| format!("https://fonts.wemod.com/?font={font}&glyphs={glyph}");
        assert_eq!(parts("gem"), Some((url("uicons-solid-rounded", "fi-sr-gem"), "uicons-solid-rounded-gem.ttf".into())));
        assert_eq!(parts("roundies:food-cauliflower"), Some((url("roundies", "food-cauliflower"), "roundies-food-cauliflower.ttf".into())));
        assert_eq!(
            parts("material:mark_email_unread"),
            Some((url("material-symbols-rounded", "mark_email_unread"), "material-symbols-rounded-mark_email_unread.ttf".into()))
        );
        assert!(source("gem").unwrap().ligature.is_none());
        let game = source("enshrouded:village").unwrap();
        assert_eq!((game.url, game.file), (url("enshrouded", "village"), "enshrouded-village.ttf".into()));
        assert_eq!(game.ligature, Some(("village".into(), "wand:icon/enshrouded/village".into())));
    }

    #[test]
    fn foreign_names_are_rejected() {
        for name in ["", ":gem", "a.b:gem", "roundies:", "material:a:b", "a/b", "../gem", "gem&x=1", "a b", "ge.m", "gém", "roundies:a?b"]
        {
            assert!(source(name).is_none(), "{name:?}");
        }
    }

    #[test]
    fn a_picture_url_names_a_game_font_or_is_refused() {
        let dir = env::temp_dir().join(format!("impulse-icons-picture-{}", std::process::id()));
        assert!(picture(&dir, "https://x/y.png").is_none());
        assert!(picture(&dir, "wand:pmtiles/a/0/0/0").is_none());
        let refused = |url| picture(&dir, url).unwrap().unwrap_err().kind;
        assert_eq!(refused("wand:icon/roundies/gem"), FailureKind::Refused);
        assert_eq!(refused("wand:icon/../x/gem"), FailureKind::Refused);
        assert_eq!(refused("wand:icon/enshrouded/village"), FailureKind::NotFound);
    }

    /// Hand-run: `IMPULSE_ICON_FONT=<a game's icon font, as the CDN gives it> IMPULSE_ICON_NAME=<its glyph>`.
    #[test]
    #[ignore]
    fn a_game_font_gives_its_ligature_s_picture() {
        let font = fs::read(env::var("IMPULSE_ICON_FONT").unwrap()).unwrap();
        let name = env::var("IMPULSE_ICON_NAME").unwrap();
        let face = Face::parse(&font, 0).unwrap();
        let png = png(&face, ligature(&face, &name).unwrap()).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        let source = source(&format!("game:{name}")).unwrap();
        assert!(matches!(icon(&font, &source), Some(Icon::Image { cell: None, .. })));
    }

    #[test]
    fn corrupt_nonempty_cached_icon_is_retried_while_empty_404_marker_is_not() {
        let dir = env::temp_dir().join(format!("impulse-icons-cache-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let src = source("gem").unwrap();
        fs::write(dir.join(&src.file), b"corrupt html error").unwrap();
        assert!(matches!(read_cached(&dir, &src), CachedIcon::Retry));
        fs::write(dir.join(&src.file), b"").unwrap();
        assert!(matches!(read_cached(&dir, &src), CachedIcon::Absent404));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_outline_is_fitted_centered_and_flipped() {
        let mut path = Normalized::new(Rect { x_min: 0, y_min: 0, x_max: 200, y_max: 100 }).unwrap();
        path.move_to(0., 0.);
        path.line_to(200., 0.);
        path.quad_to(200., 100., 100., 100.);
        path.curve_to(50., 100., 0., 50., 0., 0.);
        path.close();
        assert_eq!(path.path, "M 0 0.75 L 1 0.75 Q 1 0.25 0.5 0.25 C 0.25 0.25 0 0.5 0 0.75 Z");
        assert!(Normalized::new(Rect { x_min: 1, y_min: 1, x_max: 1, y_max: 1 }).is_none());
    }

    #[test]
    fn rounding_keeps_four_decimals_and_no_negative_zero() {
        assert_eq!(round(1. / 3.).to_string(), "0.3333");
        assert_eq!(round(-0.00001).to_string(), "0");
    }

    #[test]
    fn garbage_is_no_font() {
        assert!(outline(b"not a font").is_none());
    }
}
