#!/usr/bin/env python3
"""Count `unsafe` in every dependency and compare the counts with a committed baseline.

Usage:
    unsafe-report.py            # print the report; exit 1 if a crate is new or uses more `unsafe` than the baseline
    unsafe-report.py --update   # rewrite supply-chain/unsafe-baseline.json from the current Cargo.lock

It replaces `cargo geiger`, which no longer parses current Rust. The count is a plain token count of `unsafe` in each
crate's `.rs` files, outside comments and string literals as far as a line scanner can tell. It is meant to show
growth for a reviewer, not to prove anything about soundness. This crate itself forbids `unsafe_code`.
Run `cargo fetch` first so every crate's source is on disk.
"""

import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BASELINE = ROOT / "supply-chain" / "unsafe-baseline.json"
TOKEN = re.compile(r"\bunsafe\b")
STRING = re.compile(r'"(?:\\.|[^"\\])*"')


def count_unsafe(src_dir: Path) -> int:
    total = 0
    for f in src_dir.rglob("*.rs"):
        try:
            text = f.read_text(errors="replace")
        except OSError:
            continue
        in_block = False
        for line in text.splitlines():
            if in_block:
                end = line.find("*/")
                if end < 0:
                    continue
                line, in_block = line[end + 2 :], False
            line = STRING.sub('""', line)
            line = line.split("//", 1)[0]
            start = line.find("/*")
            if start >= 0:
                in_block = "*/" not in line[start:]
                line = line[:start]
            total += len(TOKEN.findall(line))
    return total


def current() -> dict:
    meta = json.loads(
        subprocess.run(
            ["cargo", "metadata", "--format-version", "1", "--locked"],
            cwd=ROOT,
            check=True,
            capture_output=True,
            text=True,
        ).stdout
    )
    used = {node["id"] for node in meta["resolve"]["nodes"]}
    counts = {}
    for pkg in meta["packages"]:
        if pkg["id"] not in used or pkg["source"] is None:
            continue
        counts[f"{pkg['name']}@{pkg['version']}"] = count_unsafe(Path(pkg["manifest_path"]).parent)
    return dict(sorted(counts.items()))


def main() -> int:
    counts = current()
    if "--update" in sys.argv:
        BASELINE.write_text(json.dumps(counts, indent=2) + "\n")
        print(f"Wrote {BASELINE.relative_to(ROOT)}: {len(counts)} crates, {sum(counts.values())} uses of unsafe.")
        return 0
    baseline = json.loads(BASELINE.read_text())
    grown = {k: (baseline.get(k), v) for k, v in counts.items() if v > baseline.get(k, -1) and v > 0}
    print(f"{len(counts)} dependencies, {sum(counts.values())} uses of `unsafe` (baseline {sum(baseline.values())}).")
    top = sorted(counts.items(), key=lambda kv: -kv[1])[:10]
    print("Most `unsafe`: " + ", ".join(f"{k} ({v})" for k, v in top))
    if grown:
        print("\nNew crates or more `unsafe` than the baseline; review them, then run with --update:")
        for k, (old, new) in grown.items():
            print(f"  {k}: {'new' if old is None else old} -> {new}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
