#!/usr/bin/env bash
# Every formatter and linter the project uses, over every tracked file. CI, lefthook and `just lint` all run this.
# Needs: cargo (nightly from rust-toolchain.toml), `npm ci` for the Node tools (prettier, taplo, markdownlint, jscpd), shellcheck, shfmt, actionlint, typos, zizmor.
set -euo pipefail
cd "$(dirname "$0")/.."

status=0
step() {
    echo "== $1"
    shift
    "$@" || status=1
}

# shellcheck disable=SC2317,SC2329 # run through step()
# Text files git knows about. Binary files (fonts, icons) are skipped by `grep -I`.
text_files() {
    git ls-files -z | xargs -0 grep -Il '' || true
}

# shellcheck disable=SC2317,SC2329 # run through step()
check_whitespace() {
    local bad=0
    while IFS= read -r f; do
        if [ -s "$f" ] && [ "$(tail -c1 "$f" | od -An -c | tr -d ' ')" != '\n' ]; then
            echo "$f: no final newline"
            bad=1
        fi
        # Markdown uses two trailing spaces for hard line breaks.
        case "$f" in
        *.md) pattern='[^ ] $' ;;
        *) pattern='[[:space:]]$' ;;
        esac
        if grep -nE "$pattern" "$f" >/dev/null; then
            grep -nE "$pattern" "$f" | sed "s|^|$f:|"
            bad=1
        fi
    done < <(text_files)
    return "$bad"
}

step "rustfmt" cargo fmt --all -- --check
step "clippy" cargo clippy --all-targets --locked -- -D warnings
step "prettier (json, yaml, markdown)" npx --no-install prettier --check .
step "taplo (toml)" npx --no-install taplo fmt --check
step "markdownlint" npx --no-install markdownlint-cli2 "**/*.md" "!target/**" "!node_modules/**"
step "shfmt (shell)" shfmt -i 4 -d scripts/
step "shellcheck (shell)" shellcheck scripts/*.sh
step "actionlint (workflows)" actionlint -no-color
step "zizmor (workflow security)" zizmor --offline .github/workflows
step "layering (logic modules free of the UI)" scripts/check-layers.sh
step "jscpd (duplicate code, threshold in .jscpd.json)" npx --no-install jscpd
step "typos (spelling)" typos
step "just (justfile)" just --fmt --check --unstable
step "whitespace and final newline (all text files)" check_whitespace

exit "$status"
