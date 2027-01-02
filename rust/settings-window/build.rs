//! The examples and tests need the manifest that `lib.rs` tells about. A program that uses this package brings its own.

fn main() {
    println!("cargo:rerun-if-changed=examples/app.manifest");
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc") {
        let folder = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        for what in ["examples", "tests"] {
            println!("cargo:rustc-link-arg-{what}=/MANIFEST:EMBED");
            println!("cargo:rustc-link-arg-{what}=/MANIFESTINPUT:{folder}/examples/app.manifest");
        }
    }
}
