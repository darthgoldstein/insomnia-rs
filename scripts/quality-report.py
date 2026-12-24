#!/usr/bin/env python3
"""Write quality.md: the result of every CI check plus line coverage and duplication, in one table.

Usage: quality-report.py RESULTS_JSON LCOV_FILE JSCPD_JSON > quality.md
RESULTS_JSON is the `needs` context of the quality job (job name -> {"result": ...}). A missing file reads as
"not measured" rather than failing the report.
"""

import json
import sys
from pathlib import Path

ICON = {"success": "pass", "failure": "FAIL", "cancelled": "cancelled", "skipped": "skipped"}


def line_coverage(path: Path) -> str:
    try:
        text = path.read_text()
    except OSError:
        return "not measured"
    found = hit = 0
    for line in text.splitlines():
        if line.startswith("LF:"):
            found += int(line[3:])
        elif line.startswith("LH:"):
            hit += int(line[3:])
    return f"{100 * hit / found:.2f}% of {found} lines" if found else "not measured"


def duplication(path: Path) -> str:
    try:
        total = json.loads(path.read_text())["statistics"]["total"]
    except (OSError, KeyError, ValueError):
        return "not measured"
    return f"{total['percentage']}% ({total['duplicatedLines']} lines in {total['clones']} clones)"


def main() -> None:
    results, lcov, jscpd = (Path(a) for a in sys.argv[1:4])
    try:
        needs = json.loads(results.read_text())
    except (OSError, ValueError):
        needs = {}
    rows = [(name, ICON.get(job.get("result", ""), job.get("result", "unknown"))) for name, job in sorted(needs.items())]
    print("# Quality report\n")
    print("| Check | Result |")
    print("| --- | --- |")
    for name, result in rows:
        print(f"| {name} | {result} |")
    print(f"| line coverage (floor 99%) | {line_coverage(lcov)} |")
    print(f"| duplicate code (limit 0.5%) | {duplication(jscpd)} |")
    print("| unsafe code in this crate | forbidden by `unsafe_code = \"forbid\"` |")
    print("| clippy warnings | 0 allowed (`-D warnings`) |")
    print("\nMutation testing and the sanitizers run in the nightly workflow; see its job summary.")
    failed = [name for name, result in rows if result == "FAIL"]
    if failed:
        print(f"\nFailed: {', '.join(failed)}.")


if __name__ == "__main__":
    main()
