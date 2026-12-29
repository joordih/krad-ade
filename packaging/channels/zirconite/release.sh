#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
repo=joordih/krad-zirconite
output=dist/zirconite
git fetch -q origin
if [ -n "$(git status --porcelain)" ] || [ "$(git rev-parse HEAD)" != "$(git rev-parse origin/main)" ]; then
    echo "Commit and push to main before releasing" >&2
    exit 1
fi
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
last=$(gh release list -R "$repo" --limit 1000 --json tagName -q '.[].tagName' \
    | sed -n "s/^v$version-zirconite\.//p" | sort -n | tail -1)
tag="v$version-zirconite.$((${last:-0} + 1))"
packaging/channels/zirconite/build.sh
image="$output/krad-zirconite-${tag#v}-$(uname -m)-macos.dmg"
staging=$(mktemp -d)
trap 'rm -rf "$staging"' EXIT
ditto "$output/Krad Zirconite.app" "$staging/Krad Zirconite.app"
ln -s /Applications "$staging/Applications"
hdiutil create -quiet -volname "Krad Zirconite" -srcfolder "$staging" -format UDZO "$image"
gh release create "$tag" "$image" -R "$repo" --target "$(git rev-parse HEAD)" --prerelease \
    --title "Krad Zirconite ${tag#v}" --notes "${1:-Private test build for Apple Silicon.}"
