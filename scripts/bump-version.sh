#!/usr/bin/env bash
# Raise the version before a release: `patch` for fixes (0.1.0 -> 0.1.1), `minor` for new features
# (0.1.1 -> 0.2.0). Changes Cargo.toml, Cargo.lock and CHANGELOG.md; commit them on dev.
#
# Usage: scripts/bump-version.sh patch|minor
set -euo pipefail
cd "$(dirname "$0")/.."

old="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)"
IFS=. read -r major minor patch <<<"$old"
case "${1:-}" in
patch) patch=$((patch + 1)) ;;
minor) minor=$((minor + 1)) patch=0 ;;
*)
    echo "usage: $0 patch|minor" >&2
    exit 2
    ;;
esac
new="$major.$minor.$patch"

# The package's own version lines: the first one in Cargo.toml, and the one under its name in Cargo.lock.
sed -i.bak "0,/^version = \"$old\"/s//version = \"$new\"/" Cargo.toml
sed -i.bak "/^name = \"rustomnia\"$/{n;s/^version = \"$old\"$/version = \"$new\"/;}" Cargo.lock
sed -i.bak "s/^## \[Unreleased\]$/## [Unreleased]\n\n## [$new] - $(date -u +%Y-%m-%d)/" CHANGELOG.md
rm Cargo.toml.bak Cargo.lock.bak CHANGELOG.md.bak
echo "$old -> $new"
