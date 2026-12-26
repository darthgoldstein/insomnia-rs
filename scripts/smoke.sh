#!/usr/bin/env bash
# Launch the built app (a `--features screenshots` build) on this machine, walk it through a few screens and
# save a picture of each, then check that every picture was written and is not blank.
#
# Usage: scripts/smoke.sh <output-dir>
# Linux runs the app under xvfb through scripts/screenshots-xvfb.sh; macOS and Windows render the window
# offscreen and save the pictures themselves.
set -euo pipefail

out=${1:?usage: $0 <output-dir>}
scenes=${SCENES:-get,get,params,headers,r-headers,prefs,close,env,close,import,close,about,close,dashboard}
mkdir -p "$out"
bin=./target/debug/rustomnia
[[ -x $bin.exe ]] && bin=$bin.exe

case "$(uname -s)" in
Linux)
    BIN=$bin xvfb-run --auto-servernum --server-args='-screen 0 1400x860x24' \
        scripts/screenshots-xvfb.sh "$out" "$scenes"
    ;;
*)
    RUSTOMNIA_SHOT="$out" RUSTOMNIA_SCENES="$scenes" "$bin" 2>&1 &
    pid=$!
    for _ in $(seq 1 240); do
        kill -0 "$pid" 2>/dev/null || break
        sleep 1
    done
    if kill -0 "$pid" 2>/dev/null; then
        kill "$pid"
        echo "the app did not quit after its screens" >&2
        exit 1
    fi
    wait "$pid"
    ;;
esac

# One picture per captured scene (scenes such as `close` are not captured).
expected=0
IFS=',' read -r -a list <<<"$scenes"
for s in "${list[@]}"; do
    case "$s" in close | light | dark | theme:*) ;; *) expected=$((expected + 1)) ;; esac
done
found=$(find "$out" -name '*.png' | wc -l | tr -d ' ')
echo "pictures: $found of $expected"
[[ $found -eq $expected ]] || exit 1
# A blank window compresses to almost nothing.
small=$(find "$out" -name '*.png' -size -8k | wc -l | tr -d ' ')
[[ $small -eq 0 ]] || {
    echo "$small picture(s) look blank" >&2
    exit 1
}
