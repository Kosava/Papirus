#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
bsdtar -xf papirus-0.5.0-1-x86_64.pkg.tar.zst -C "$dir" usr
"$dir/usr/bin/papirus" "${1:-$PWD/tests/fixtures/reading.pdf}"
