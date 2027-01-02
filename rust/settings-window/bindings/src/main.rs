//! Writes `src/bindings.rs`: the parts of Windows.UI.Xaml that this package calls. The `windows` package leaves them out.
//! `types.txt` has the types. Of their methods only those with a name that is in our code are kept.
//! Run it again after using something new: `cargo run --manifest-path settings-window/bindings/Cargo.toml`

use std::fs;
use std::path::Path;

fn main() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let out = folder.join("src/bindings.rs");
    let mut args = vec!["--in", "default", "C:/Windows/System32/WinMetadata", "--out", out.to_str().unwrap(), "--flat", "--filter"];
    let types = fs::read_to_string(folder.join("bindings/types.txt")).unwrap();
    args.extend(types.lines());
    // It lists every method it left out for a type that is not in the list.
    let _ = windows_bindgen::bindgen(args);

    let ours: String = fs::read_dir(folder.join("src"))
        .unwrap()
        .map(|file| file.unwrap().path())
        .filter(|path| *path != out && path.extension().is_some_and(|e| e == "rs"))
        .map(|path| fs::read_to_string(path).unwrap())
        .collect();
    // The bindings call `First` themselves.
    let used = |name: &str| name == "First" || [".", "::"].iter().any(|start| ours.contains(&format!("{start}{name}(")));
    let all = fs::read_to_string(&out).unwrap();
    let (mut kept, mut skipping) = (String::new(), false);
    for line in all.lines() {
        if let Some(method) = line.strip_prefix("    pub fn ").or_else(|| line.strip_prefix("    pub unsafe fn ")) {
            let name = method.split(['(', '<']).next().unwrap();
            skipping = name.starts_with(char::is_uppercase) && !used(name);
        }
        if !skipping {
            kept += line;
            kept.push('\n');
        }
        skipping &= line != "    }";
    }
    println!("{} lines, {} kept", all.lines().count(), kept.lines().count());
    fs::write(out, kept).unwrap();
}
