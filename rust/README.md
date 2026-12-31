# OddSnap in Rust

The app for Windows is made of this. The ones for Linux and macOS are still made of the C# code in `src` until they are
ready here too. `PROGRESS.md` says how far it is and `FEATURES.md` lists what it has to do.

- `core` and the other shared packages call no system.
- `desktop` has what each system does, and `windows` the program itself.
- `scripts/pack.sh` makes the packages.

    cargo test
    cargo run --release -p oddsnap-windows              the app, with an icon next to the clock
    cargo run --release -p oddsnap-windows -- --test 30 whole captures on a desktop that nobody sees, with times
    cargo run --release -p oddsnap-windows -- --test-clipboard
