# OddSnap in Rust

OddSnap moves from C# to Rust, part by part. Nothing here is released yet: the app that people use is still in `src`.

- `core`: everything that is the same on all systems. It calls no system.
- `windows`: the thin part that only Windows needs, such as the shortcut, the picture of the screen and the window.

Works now, on Windows: Ctrl+Alt+Shift+S freezes the monitor under the pointer and shows the bar. Drag to copy an area,
click to copy the whole monitor, Esc to cancel.

Not there yet: what the other tools on the bar do, saving, the preview, captures over more than one monitor, HDR colors,
contrast themes, settings, and other languages.

    cargo test
    cargo run --release -p oddsnap-windows              the app, with an icon next to the clock
    cargo run --release -p oddsnap-windows -- --test 30 whole captures on a desktop that nobody sees, with times
