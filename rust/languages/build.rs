//! Packs the texts, which are 9 MB of the program otherwise. One language is unpacked when it is used.
//!
//! Every file has the same English texts, so those are in the program once, and of each language only what they become, in
//! the same order. Nothing there means that it is the same as in English.

use flate2::write::DeflateEncoder;
use flate2::Compression;
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;

/// Ends a text. No text has it.
const END: char = '\0';

fn main() {
    let from = Path::new("../../src/OddSnap/Localization");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", from.display());
    let read = |name: &str| -> HashMap<String, String> {
        serde_json::from_str(&std::fs::read_to_string(from.join(name)).unwrap()).unwrap_or_else(|why| panic!("{name}: {why}"))
    };
    let english = read("en.json");
    let mut texts: Vec<&String> = english.keys().collect();
    texts.sort();
    pack("texts", texts.iter().map(|text| text.as_str()));
    for file in std::fs::read_dir(from).unwrap() {
        let file = file.unwrap().path();
        if file.extension().is_some_and(|ending| ending == "json") {
            println!("cargo:rerun-if-changed={}", file.display());
            let name = file.file_stem().unwrap().to_str().unwrap();
            let language = read(&format!("{name}.json"));
            assert!(language.len() == texts.len() && language.values().all(|text| !text.is_empty()), "{name} has not every text");
            pack(name, texts.iter().map(|&text| Some(&language[text]).filter(|own| *own != text).map_or("", String::as_str)));
        }
    }
}

fn pack<'a>(name: &str, texts: impl Iterator<Item = &'a str>) {
    let mut packed = DeflateEncoder::new(Vec::new(), Compression::best());
    for text in texts {
        assert!(!text.contains(END));
        write!(packed, "{text}{END}").unwrap();
    }
    let to = std::env::var("OUT_DIR").unwrap();
    std::fs::write(Path::new(&to).join(format!("{name}.packed")), packed.finish().unwrap()).unwrap();
}
