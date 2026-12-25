#!/usr/bin/env bash
# Check that a macOS binary declares the minimum macOS version the project supports.
# Usage: scripts/check-macos-min.sh <binary> [expected, default 11.0]
set -euo pipefail

bin="${1:?usage: check-macos-min.sh <binary> [expected]}"
want="${2:-11.0}"

# LC_BUILD_VERSION carries the minimum as "minos X.Y"; older linkers wrote LC_VERSION_MIN_MACOSX with "version X.Y".
got="$(otool -l "$bin" | awk '
  /LC_BUILD_VERSION/ { in_build = 1 }
  in_build && $1 == "minos" { print $2; exit }
  /LC_VERSION_MIN_MACOSX/ { in_min = 1 }
  in_min && $1 == "version" { print $2; exit }
')"

if [ -z "$got" ]; then
    echo "no minimum macOS version found in $bin" >&2
    exit 1
fi
if [ "$got" != "$want" ]; then
    echo "$bin requires macOS $got; the project supports macOS $want and later" >&2
    exit 1
fi
echo "$bin runs on macOS $got and later"
