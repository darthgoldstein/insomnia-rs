#!/usr/bin/env bash
# Keep the logic modules free of the UI: model, io, http, script and codegen must not use gpui or the UI modules,
# so they stay testable without a window. Test files are exempt (tests may drive the app).
set -euo pipefail
cd "$(dirname "$0")/.."

pattern='\bgpui(_[a-z]+)?::|\buse gpui|crate::(app|bootstrap|icons|overlays|ui|views)\b'
status=0
for module in model io http script codegen gitsync tls sandbox; do
    while IFS= read -r file; do
        case "$file" in
        */tests/* | *tests.rs | */golden.rs) continue ;;
        esac
        if grep -nE "$pattern" "$file" | sed "s|^|$file:|"; then
            status=1
        fi
    done < <(find "src/$module" "src/$module.rs" -name '*.rs' 2>/dev/null | sort)
done
if [ "$status" -ne 0 ]; then
    echo "A logic module above uses gpui or a UI module. Move the UI part into views, overlays or app."
fi
exit "$status"
