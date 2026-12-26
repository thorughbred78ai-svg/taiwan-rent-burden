# Build

Requires stable Rust. `cargo build --release` (mimalloc on by default; `--no-default-features` reverts to the system allocator). Reproducible-ish: dependencies are pinned in Cargo.lock; build with `--locked`. Run: `./target/release/taiwan-rent-burden` (PORT env, default 8932, binds 127.0.0.1). systemd socket activation: install units from `systemd/`, the process takes fd 3 and exits after 600 s idle.
