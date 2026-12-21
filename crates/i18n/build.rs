//! Packs each `locales/<tag>.ftl` into the executable.

use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use flate2::{Compression, write::GzEncoder};

fn main() -> io::Result<()> {
    let locales = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../locales");
    println!("cargo:rerun-if-changed={}", locales.display());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut files = fs::read_dir(&locales)?.map(|entry| Ok(entry?.path())).collect::<io::Result<Vec<_>>>()?;
    files.retain(|file| file.extension().is_some_and(|extension| extension == "ftl"));
    files.sort_unstable();
    let mut index = fs::File::create(out.join("locales.rs"))?;
    writeln!(index, "&[")?;
    for file in files {
        let tag = file.file_stem().unwrap().to_str().unwrap();
        let packed = out.join(format!("{tag}.gz"));
        let mut encoder = GzEncoder::new(fs::File::create(&packed)?, Compression::best());
        encoder.write_all(fs::read_to_string(&file)?.replace("\r\n", "\n").as_bytes())?;
        encoder.finish()?;
        writeln!(index, "({tag:?}, include_bytes!({packed:?})),")?;
    }
    writeln!(index, "]")
}
