//! A game's small square picture, cut from the middle of a local cover. A file of its own: `img` keeps every picture
//! decoded until quit, and a 600x900 cover is 2 MB a row.

use std::{
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use image::{ImageFormat, ImageReader, Limits, codecs::jpeg::JpegEncoder, imageops::FilterType};
use sha2::{Digest, Sha256};

use super::touch;
use crate::storage::hex;

const SIDE: u32 = 96;
const NAME: &str = "square~";
// Part of each square's name: a change to the cut makes new files, the sweep drops the old.
const CUT: &str = "square-v1";
const LARGEST_FILE: u64 = 16 << 20;
const LARGEST_SIDE: u32 = 8192;

/// Whether a square not there yet is made now (the scan) or left to the scan (the kept list, a browsed game).
#[derive(Clone, Copy, PartialEq)]
pub enum Squares {
    Make,
    Reuse,
}

/// The square of the cover `source` in `cache`, made now when `squares` says so (blocking: a decode). `None` when the
/// cover is gone, not a JPEG, too large, or not made yet.
pub fn square(cache: &Path, source: &Path, squares: Squares) -> Option<PathBuf> {
    let meta = fs::metadata(source).ok().filter(|meta| meta.is_file() && meta.len() <= LARGEST_FILE)?;
    let stamp = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos();
    let identity = format!("{CUT}|{}|{}|{stamp}", source.display(), meta.len());
    let file = cache.join(format!("{NAME}{}.jpg", hex(&Sha256::digest(identity.as_bytes())[..8])));
    if fs::metadata(&file).is_ok_and(|kept| kept.len() > 0) {
        touch(&file);
        return Some(file);
    }
    if squares == Squares::Reuse {
        return None;
    }
    let bytes = cut(&fs::read(source).ok()?).inspect_err(|e| log::debug!("square of {}: {e:#}", source.display())).ok()?;
    match disk::replace(&file, &bytes) {
        Ok(()) => Some(file),
        Err(e) => {
            log::warn!("square not kept: {e:#}");
            None
        }
    }
}

/// Whether `file` is one of `cache`'s squares; a URL's file there never ends in `.jpg` (`media::name`).
pub fn is_square(cache: &Path, file: &Path) -> bool {
    let name = file.file_name().and_then(|name| name.to_str());
    file.parent() == Some(cache) && name.is_some_and(|name| name.starts_with(NAME) && name.ends_with(".jpg"))
}

/// The middle square of a JPEG, `SIDE` across, as a JPEG.
fn cut(bytes: &[u8]) -> anyhow::Result<Vec<u8>> {
    let mut reader = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Jpeg);
    let mut limits = Limits::default();
    (limits.max_image_width, limits.max_image_height) = (Some(LARGEST_SIDE), Some(LARGEST_SIDE));
    reader.limits(limits);
    let picture = reader.decode()?;
    let side = picture.width().min(picture.height());
    let middle = picture.crop_imm((picture.width() - side) / 2, (picture.height() - side) / 2, side, side);
    let small = middle.resize_exact(SIDE, SIDE, FilterType::Triangle).into_rgb8();
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, 85).encode_image(&small)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::{env, process};

    use image::{GenericImageView, Rgb, RgbImage};

    use super::*;

    fn cover(dir: &Path, width: u32, height: u32) -> PathBuf {
        let path = dir.join("library_600x900.jpg");
        // A red band in the middle third, blue above and below: the square keeps the red.
        let picture =
            RgbImage::from_fn(
                width,
                height,
                |_, y| if y >= height / 3 && y < height * 2 / 3 { Rgb([255, 0, 0]) } else { Rgb([0, 0, 255]) },
            );
        picture.save_with_format(&path, ImageFormat::Jpeg).unwrap();
        path
    }

    #[test]
    fn a_portrait_cover_gives_its_middle_as_a_small_square_made_once() {
        let dir = env::temp_dir().join(format!("impulse-square-{}", process::id()));
        fs::create_dir_all(&dir).unwrap();
        let source = cover(&dir, 60, 180);
        assert_eq!(square(&dir, &source, Squares::Reuse), None, "the kept list never decodes");
        let made = square(&dir, &source, Squares::Make).unwrap();
        let picture = image::open(&made).unwrap();
        assert_eq!(picture.dimensions(), (SIDE, SIDE));
        let middle = picture.get_pixel(SIDE / 2, SIDE / 2);
        assert!(middle[0] > 200 && middle[2] < 60, "the middle of the cover: {middle:?}");
        assert_eq!(square(&dir, &source, Squares::Reuse), Some(made.clone()), "once made, found without a decode");
        assert!(is_square(&dir, &made) && !is_square(&dir, &source), "only a square is one");
        let elsewhere = dir.join("other");
        fs::create_dir_all(&elsewhere).unwrap();
        assert_ne!(square(&dir, &cover(&elsewhere, 60, 180), Squares::Make), Some(made), "another cover, another square");
        assert_eq!(square(&dir, &dir.join("gone.jpg"), Squares::Make), None);
        fs::write(dir.join("not.jpg"), b"text").unwrap();
        assert_eq!(square(&dir, &dir.join("not.jpg"), Squares::Make), None, "not a picture");
        let _ = fs::remove_dir_all(dir);
    }
}
