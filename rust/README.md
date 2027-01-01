# OddSnap in Rust

The apps for Windows, Linux and macOS are made of this. Only the package for the Microsoft Store is still made of the C#
code in `src`. `PROGRESS.md` says how far it is and `FEATURES.md` lists what it has to do.

- `core` and the other shared packages call no system.
- `desktop` has what each system does, and `windows` the program itself.
- `scripts/pack.sh` makes the packages.

    cargo test
    cargo run --release -p oddsnap-windows              the app, on every system
    cargo run --release -p oddsnap-windows -- --test 30 whole captures on a desktop that nobody sees, with times
    cargo run --release -p oddsnap-windows -- --test-clipboard
