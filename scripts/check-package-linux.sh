#!/usr/bin/env bash
# Install each Linux download in a clean container and check that the app opens its window there. A container
# has none of the build libraries, so a dependency the package forgets to declare makes this fail.
# Needs: docker.
#
# Usage: scripts/check-package-linux.sh <output-dir>
set -euo pipefail

dist=$(cd "${1:?usage: $0 <output-dir>}" && pwd)

# Run inside the container: start the app on a virtual display and look for its window.
cat >"$dist/.launch.sh" <<'LAUNCH'
set -u
export HOME=/tmp/home
mkdir -p "$HOME"
echo "starting $*"
"$@" >/tmp/app.log 2>&1 &
pid=$!
for _ in $(seq 1 30); do
    sleep 1
    if xwininfo -root -tree | grep -q '"rustomnia"'; then
        sleep 5
        if kill -0 "$pid"; then
            echo "the window is open"
            kill "$pid"
            exit 0
        fi
        break
    fi
done
echo "no window; the app said:"
cat /tmp/app.log
exit 1
LAUNCH
trap 'rm -f "$dist/.launch.sh"' EXIT

apt='export DEBIAN_FRONTEND=noninteractive; apt-get update -qq; apt-get install -y -qq xvfb xauth x11-utils'
status=0
check() {
    local title=$1 image=$2 script=$3
    echo "== $title"
    # --init: xvfb-run waits for a signal from the X server that never reaches it when it is the first process.
    if ! timeout 900 docker run --init --rm -v "$dist:/dist:ro" "$image" bash -ec "$script"; then
        echo "::error::$title failed on $(uname -m)"
        status=1
    fi
}

for image in ubuntu:22.04 debian:12; do
    check ".deb on $image" "$image" "$apt /dist/*.deb >/dev/null
        xvfb-run -a bash /dist/.launch.sh rustomnia"
done
check ".rpm on fedora:latest" fedora:latest \
    "dnf install -y -q /dist/*.rpm xorg-x11-server-Xvfb xorg-x11-xauth xwininfo mesa-vulkan-drivers >/dev/null
    xvfb-run -a bash /dist/.launch.sh rustomnia"
# The AppImage brings no libraries, so install what a Linux desktop already has.
check "AppImage on ubuntu:22.04" ubuntu:22.04 \
    "$apt libvulkan1 mesa-vulkan-drivers libwayland-client0 libxkbcommon0 libxkbcommon-x11-0 libxcb1 libfontconfig1 >/dev/null
    xvfb-run -a bash /dist/.launch.sh env APPIMAGE_EXTRACT_AND_RUN=1 /dist/\$(ls /dist | grep AppImage)"
exit "$status"
