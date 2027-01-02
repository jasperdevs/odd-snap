fn main() {
    // Without a manifest Windows mistakes the 32-bit oddsnap_setup test program for an installer.
    if std::env::var("TARGET").as_deref() == Ok("i686-pc-windows-msvc") {
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
    }
}
