#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
brand=packaging/channels/zirconite
output=dist/zirconite
app="$output/Krad Zirconite.app"
[ -d target/ghostty-vt ] || just ghostty-libs
just agents-linux
rm -rf "$app"
KRAD_BRAND="$brand" python3 -B design/rune/macos/bundle.py --release --name "Krad Zirconite" \
    --identifier zirconite --brand "$brand" --output "$output"
