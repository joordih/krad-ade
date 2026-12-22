#!/bin/sh
set -eu
builds=$1
commit=$2
repo=joordih/krad-ade
cd "$(dirname "$0")/../../.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
last=$(gh release list -R "$repo" --limit 1000 --json tagName -q '.[].tagName' \
    | sed -n "s/^v$version-beta\.//p" | sort -n | tail -1)
release="$version-beta.$((${last:-0} + 1))"
staging=$(mktemp -d)
trap 'rm -rf "$staging"' EXIT
for arch in aarch64 x86_64; do
    cp "$builds/krad-beta-macos-$arch/krad-beta-$arch-macos.app.tar.gz" \
        "$staging/krad-beta-$release-$arch-macos.app.tar.gz"
    cp "$builds/krad-beta-linux-$arch/krad-beta-$arch-linux.tar.gz" \
        "$staging/krad-beta-$release-$arch-linux.tar.gz"
done
(cd "$builds/krad-beta-windows-x86_64" && zip -qr "$staging/krad-beta-$release-x86_64-windows.zip" .)
cat > "$staging/notes.md" <<'NOTES'
Test build of Krad with its new interface, built on Rune. Expect rough edges.

| Platform | File |
|---|---|
| Mac, Apple Silicon | `aarch64-macos.app.tar.gz` |
| Mac, Intel | `x86_64-macos.app.tar.gz` |
| Windows | `x86_64-windows.zip`, run `krad-beta.exe` |
| Linux, x86-64 | `x86_64-linux.tar.gz`, run `krad-beta` |
| Linux, ARM64 | `aarch64-linux.tar.gz`, run `krad-beta` |

- Krad Beta uses the same settings and sessions as Krad ADE. Close one before you open the other.
- It does not update itself. Download the next build from this page.
- The Mac app is not notarized. Once it is in Applications, run
  `xattr -dr com.apple.quarantine "/Applications/Krad Beta.app"`.
- The Windows and Linux builds compile but have not been tried on those systems yet.
NOTES
gh release create "v$release" "$staging"/krad-beta-* -R "$repo" --target "$commit" --prerelease \
    --latest=false --title "Krad Beta $release" --notes-file "$staging/notes.md"
