//! Packs the texts, which are 9 MB of the program otherwise. One language is unpacked when it is used.

use flate2::write::DeflateEncoder;
use flate2::Compression;
use std::io::Write;
use std::path::Path;

fn main() {
    let from = Path::new("../../src/OddSnap/Localization");
    let to = std::env::var("OUT_DIR").unwrap();
    println!("cargo:rerun-if-changed={}", from.display());
    for file in std::fs::read_dir(from).unwrap() {
        let file = file.unwrap().path();
        if file.extension().is_some_and(|ending| ending == "json") {
            println!("cargo:rerun-if-changed={}", file.display());
            let mut packed = DeflateEncoder::new(Vec::new(), Compression::best());
            packed.write_all(&std::fs::read(&file).unwrap()).unwrap();
            let name = file.file_stem().unwrap().to_str().unwrap();
            std::fs::write(Path::new(&to).join(format!("{name}.packed")), packed.finish().unwrap()).unwrap();
        }
    }
}
