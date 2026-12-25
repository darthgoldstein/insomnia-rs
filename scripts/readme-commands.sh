#!/usr/bin/env bash
# Run the README's shell blocks that are marked with an `<!-- ci -->` line just above them.
#
# Usage: scripts/readme-commands.sh [--list] [README]
# --list prints the commands without running them.
set -euo pipefail

list=0
if [[ ${1:-} == --list ]]; then
    list=1
    shift
fi
readme=${1:-README.md}

commands=$(awk '
    /^<!-- ci -->$/ { marked = 1; next }
    marked && /^```(sh|bash)$/ { inside = 1; marked = 0; next }
    inside && /^```$/ { inside = 0; next }
    inside { print; next }
    NF { marked = 0 }
' "$readme")

if [[ -z $commands ]]; then
    echo "no marked blocks in $readme" >&2
    exit 1
fi

if ((list)); then
    printf '%s\n' "$commands"
else
    bash -euxo pipefail -c "$commands"
fi
