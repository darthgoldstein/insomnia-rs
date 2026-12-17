#!/usr/bin/env bash
# Capture the app's debug scenes on Linux under a virtual X server.
#
# Usage: scripts/screenshots-xvfb.sh <output-dir> <comma-separated-scenes>
# Requires: xvfb-run and ImageMagick (`import`), and a build with `--features screenshots`.
# The app prints SHOT_EXTERNAL <path> for each scene where gpui cannot render offscreen; this script then
# captures the virtual screen (the app is the only window on it) into that path.
set -euo pipefail

out_dir=${1:?usage: $0 <output-dir> <scenes>}
scenes=${2:?usage: $0 <output-dir> <scenes>}
bin=${BIN:-./target/debug/insomnia-rs}
mkdir -p "$out_dir"

run_app() {
    INSOMNIA_SHOT="$out_dir" INSOMNIA_SCENES="$scenes" "$bin" 2>&1
}

run_app | while IFS= read -r line; do
    case "$line" in
        SHOT_EXTERNAL\ *)
            path=${line#SHOT_EXTERNAL }
            # Capture the whole virtual screen: the window ID can change while a scene opens an overlay.
            import -window root "$path"
            echo "captured $path"
            ;;
        SHOTS_DONE)
            break
            ;;
    esac
done
