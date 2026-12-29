#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
out=$PWD
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
cargo build --locked
cp packaging/{PKGBUILD,launch,pdfium.py} ui/papirus.svg papirus.desktop LICENSE tests/fixtures/reading.pdf "$stage/"
strip -o "$stage/papirus" "${CARGO_TARGET_DIR:-target}/debug/papirus"
cd "$stage"
PKGDEST="$out" PKGEXT=.pkg.tar.zst makepkg -f
