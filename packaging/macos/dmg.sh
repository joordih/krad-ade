#!/bin/sh
set -eu
app=$1
image=$2
headroom_mb=64
attempts=5
wait_seconds=10
name=$(basename "$app" .app)
staging=$(mktemp -d)
trap 'rm -rf "$staging"' EXIT
ditto "$app" "$staging/$name.app"
ln -s /Applications "$staging/Applications"
size=$(($(du -sm "$staging" | cut -f1) + headroom_mb))
attempt=1
until hdiutil create -volname "$name" -srcfolder "$staging" -fs HFS+ -size "${size}m" \
    -format UDZO -ov "$image"; do
    if [ "$attempt" -eq "$attempts" ]; then
        echo "hdiutil could not create $image after $attempts attempts" >&2
        exit 1
    fi
    attempt=$((attempt + 1))
    sleep "$wait_seconds"
done
