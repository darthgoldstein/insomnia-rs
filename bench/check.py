#!/usr/bin/env python3
"""Fail when a benchmark result is more than 10% worse than a baseline.

    bench/check.py <baseline.json> <current.json>

Compares the medians of the metrics the nightly run watches: insomnia-rs's start time and idle memory, and the
per-request time of 100 sends in a row. Lower is better for all three. Exits 1 and names each regression.
"""

import json
import sys

LIMIT = 1.10
WATCHED = [
    ("window", "insomnia-rs", "start_ms"),
    ("window", "insomnia-rs", "idle_memory_mb"),
    ("engine", "send_100", "per_request_ms"),
]


def median(result, path):
    node = result
    for key in path:
        node = node.get(key, {}) if isinstance(node, dict) else {}
    return node.get("median") if isinstance(node, dict) else None


def main():
    if len(sys.argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2
    with open(sys.argv[1]) as f:
        base = json.load(f)
    with open(sys.argv[2]) as f:
        cur = json.load(f)
    failed = False
    for path in WATCHED:
        b, c = median(base, path), median(cur, path)
        name = ".".join(path)
        if b is None or c is None:
            print(f"{name}: missing from one of the files, not compared")
            continue
        change = (c - b) / b * 100 if b else 0.0
        verdict = "REGRESSION" if c > b * LIMIT else "ok"
        failed |= verdict != "ok"
        print(f"{name}: {b:.2f} -> {c:.2f} ({change:+.1f}%) {verdict}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
