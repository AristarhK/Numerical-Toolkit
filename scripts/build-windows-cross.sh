#!/usr/bin/env bash
# Build both x64 Windows executables on a Unix host with Rust and MinGW-w64.
set -euo pipefail
repo_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$repo_dir"
target=x86_64-pc-windows-gnu
for program in cargo x86_64-w64-mingw32-gcc x86_64-w64-mingw32-ar x86_64-w64-mingw32-dlltool; do
    if ! command -v "$program" >/dev/null; then
        printf 'Missing build tool: %s\n' "$program" >&2
        exit 1
    fi
done
# Install the Rust target once with: rustup target add x86_64-pc-windows-gnu
cargo build --release --locked --target "$target" -p ntk-gui -p ntk-cli
printf 'Windows binaries: %s/%s/release/{ntk,ntk-cli}.exe\n' "${CARGO_TARGET_DIR:-target}" "$target"
