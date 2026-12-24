#!/usr/bin/env python3
"""Compare an Insomnia checkout with this app and print a drift report in Markdown.

Usage: sync-upstream.py INSOMNIA_CHECKOUT [--tag TAG]

The checkout needs only LICENSE, the theme files, the scripting objects and the importer fixtures (the weekly
workflow makes a sparse checkout). The report lists upstream themes, script API members and Insomnia v4 resource
types that have no counterpart here. Only names are compared; nothing from upstream is copied.

Exit status: 0 when the report was written, 3 when upstream's LICENSE no longer matches upstream.lock (a licence
change has to be reviewed by a person before anything else is synced).
"""

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
THEMES = "packages/insomnia/src/plugins/themes"
SCRIPT_OBJECT = "packages/insomnia-scripting-environment/src/objects/insomnia.ts"
FIXTURES = "packages/insomnia/src/main/importers/importers/fixtures"


def read_lock() -> dict:
    lock = {}
    for line in (ROOT / "upstream.lock").read_text().splitlines():
        m = re.match(r'^(\w+) = "(.*)"$', line)
        if m:
            lock[m.group(1)] = m.group(2)
    return lock


def upstream_themes(checkout: Path) -> set:
    names = set()
    for f in sorted((checkout / THEMES).glob("*.ts")):
        m = re.search(r"\bname:\s*'([^']+)'", f.read_text())
        if m:
            names.add(m.group(1))
    return names


def our_themes() -> set:
    return {t.get("name", "") for t in json.loads((ROOT / "assets/themes.json").read_text())}


def upstream_script_api(checkout: Path) -> set:
    """Public members of InsomniaObject: public fields, getters and methods."""
    text = (checkout / SCRIPT_OBJECT).read_text()
    body = text[text.find("export class InsomniaObject") :]
    names = set(re.findall(r"^  public (\w+)", body, re.M))
    names |= set(re.findall(r"^  get (\w+)\(", body, re.M))
    names |= {n for n in re.findall(r"^  (\w+)\(", body, re.M) if n not in ("constructor", "if", "for")}
    return names


def our_script_text() -> str:
    return "".join(p.read_text() for p in sorted((ROOT / "src").glob("script*/**/*.rs"))) + (ROOT / "src/script.rs").read_text()


def upstream_v4_types(checkout: Path) -> set:
    types = set()
    for f in (checkout / FIXTURES).glob("insomnia-4/*-input.*"):
        types |= set(re.findall(r"_type[\"']?\s*[:=]\s*[\"']?([a-z_]+)", f.read_text()))
    return types


def our_v4_types() -> set:
    text = (ROOT / "src/io/insomnia/import.rs").read_text()
    return set(re.findall(r'"([a-z_]+)"', text))


def bullet(items) -> str:
    return "\n".join(f"- `{i}`" for i in sorted(items)) or "- none"


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("checkout", type=Path)
    ap.add_argument("--tag", default="")
    args = ap.parse_args()
    lock = read_lock()
    print(f"# Upstream drift report\n\nCompared with `{args.tag or 'the given checkout'}`; aligned release in upstream.lock: `{lock.get('tag')}`.\n")

    licence = hashlib.sha256((args.checkout / "LICENSE").read_bytes()).hexdigest()
    if licence != lock.get("license_sha256"):
        print("## Licence changed\n\nUpstream's LICENSE no longer matches upstream.lock. Stop and review it before syncing anything.")
        return 3
    print(f"Licence unchanged ({lock.get('license')}).\n")

    missing_themes = upstream_themes(args.checkout) - our_themes()
    print(f"## Themes upstream has and this app does not\n\n{bullet(missing_themes)}\n")

    script = our_script_text()
    missing_api = {n for n in upstream_script_api(args.checkout) if not re.search(rf"\b{re.escape(n)}\b", script)}
    print(f"## `insomnia.*` script members with no mention in src/script\n\n{bullet(missing_api)}\n")

    # `export` marks the file itself, not a resource.
    missing_types = upstream_v4_types(args.checkout) - our_v4_types() - {"export"}
    print(f"## Insomnia v4 resource types in upstream fixtures that the importer ignores\n\n{bullet(missing_types)}\n")
    print("Importer fixtures are checked by `cargo test --lib upstream_fixtures -- --ignored`; see its output in the same run.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
