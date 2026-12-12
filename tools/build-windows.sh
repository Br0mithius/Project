#!/usr/bin/env bash
# Cross-compiles the Windows .exe from Linux and packages it as dist/MSH-Deckbuilder-windows.zip.
# Needs: rustup target add x86_64-pc-windows-gnu, and the mingw-w64 linker (apt install gcc-mingw-w64-x86-64).
# The release workflow (.github/workflows/release.yml) builds the same zip on GitHub for every
# push to main; this script is only for a local build.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --locked --bins --target x86_64-pc-windows-gnu
python3 tools/package_release.py windows target/x86_64-pc-windows-gnu/release dist/MSH-Deckbuilder-windows.zip
