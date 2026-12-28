#!/usr/bin/env bash
# Make the universal macOS disk image (Apple silicon and Intel in one file) from the two release builds.
# Run on macOS after `cargo build --release` for both Apple targets.
#
# Usage: scripts/package-macos.sh <version> <output-dir>
set -euo pipefail
cd "$(dirname "$0")/.."

version=${1:?usage: $0 <version> <output-dir>}
out=${2:?usage: $0 <version> <output-dir>}
mkdir -p "$out"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
app="$stage/rustomnia.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"

lipo -create -output "$app/Contents/MacOS/rustomnia" \
    target/aarch64-apple-darwin/release/rustomnia \
    target/x86_64-apple-darwin/release/rustomnia
sed "s/@VERSION@/$version/g" packaging/macos/Info.plist >"$app/Contents/Info.plist"
cp assets/icon/rustomnia.icns "$app/Contents/Resources/"
cp LICENSE-APACHE LICENSE-MIT NOTICE THIRD_PARTY_LICENSES.md "$app/Contents/Resources/"

# An ad-hoc signature: Apple silicon needs some signature to run the app at all. It is not a Developer ID
# signature, so macOS still warns about a downloaded copy.
codesign --force --sign - "$app"

ln -s /Applications "$stage/Applications"
hdiutil create -quiet -volname rustomnia -srcfolder "$stage" -fs HFS+ -format UDZO -ov "$out/rustomnia-$version-macos-universal.dmg"
ls -l "$out"
