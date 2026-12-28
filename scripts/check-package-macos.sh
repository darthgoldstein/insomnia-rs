#!/usr/bin/env bash
# Install the app from the disk image on this Mac, check it, start it and wait for its window.
#
# Usage: scripts/check-package-macos.sh <dmg>
set -euo pipefail
cd "$(dirname "$0")/.."

dmg=${1:?usage: $0 <dmg>}
work=$(mktemp -d)
mount="$work/volume"
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$mount" "$dmg"
cp -R "$mount/rustomnia.app" "$work/"
hdiutil detach -quiet "$mount"

app="$work/rustomnia.app"
bin="$app/Contents/MacOS/rustomnia"
plutil -lint "$app/Contents/Info.plist"
codesign --verify --deep --strict "$app"
lipo "$bin" -verify_arch arm64 x86_64
for arch in arm64 x86_64; do
    lipo "$bin" -thin "$arch" -output "$work/slice-$arch"
    scripts/check-macos-min.sh "$work/slice-$arch"
done

echo "starting the app on $(uname -m)"
open -n "$app"
sleep 20
pid=$(pgrep -x rustomnia) || {
    echo "::error::rustomnia is not running 20 s after it was opened on $(uname -m)"
    exit 1
}
status=0
swift - <<'SWIFT' || status=1
import CoreGraphics
import Foundation
let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
exit(windows.contains { ($0[kCGWindowOwnerName as String] as? String) == "rustomnia" } ? 0 : 1)
SWIFT
kill "$pid"
[[ $status -eq 0 ]] || {
    echo "::error::rustomnia is running but shows no window on $(uname -m)"
    exit 1
}
echo "the app opened a window on $(uname -m)"
