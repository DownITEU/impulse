//! Only the packed panel goes into the executable. The Vite output stays usable on its own.

use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use flate2::{Compression, write::GzEncoder};

fn main() -> io::Result<()> {
    let dist = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/panel/dist");
    // Watching a missing directory would relink the app on every build.
    let _ = fs::create_dir_all(&dist);
    println!("cargo:rerun-if-changed={}", dist.display());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut files = Vec::new();
    // Vite emits root files and flat hashed assets. Other directories may hold old standalone builds.
    for dir in [&dist, &dist.join("assets")] {
        if dir.try_exists()? && dir.symlink_metadata()?.is_dir() {
            for entry in fs::read_dir(dir)? {
                let entry = entry?;
                if entry.file_type()?.is_file() {
                    files.push(entry.path());
                }
            }
        }
    }
    files.sort_unstable();
    let mut index = fs::File::create(out.join("panel.rs"))?;
    writeln!(index, "&[")?;
    for (id, file) in files.into_iter().enumerate() {
        let name = file.strip_prefix(&dist).unwrap().to_str().unwrap().replace('\\', "/");
        let bytes = fs::read(&file)?;
        let size = bytes.len();
        let mut path = file;
        // The root page gets the paired device's current theme on every request.
        if name != "index.html" {
            let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
            encoder.write_all(&bytes)?;
            let packed = encoder.finish()?;
            if packed.len() < size {
                path = out.join(format!("panel-{id}.gz"));
                fs::write(&path, packed)?;
            }
        }
        writeln!(index, "Asset {{ name: {name:?}, data: include_bytes!({path:?}), size: {size} }},")?;
    }
    writeln!(index, "]")
}
