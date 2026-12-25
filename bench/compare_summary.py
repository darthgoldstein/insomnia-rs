#!/usr/bin/env python3
"""Medians of the runs that compare.py printed, as a Markdown table with one column per results file.

    bench/compare_summary.py results/compare-2026-12-25.json

The results file holds one object per app or build: {"label": ..., "lines": [the JSON lines compare.py printed]}.
"""

import json
import statistics
import sys

ROWS = [
    ("import", 1000, "Import 1,000 requests"),
    ("import", 10_000, "Import 10,000 requests (one run)"),
    ("memory_after", 10_000, "Memory just after importing 10,000"),
    ("run", "start_to_requests_ms", "Start with 10,000 requests, launch to requests shown"),
    ("run", "memory_open_mb", "Memory with the 10,000 requests shown"),
    ("run", "search_first_ms", "Search the 10,000 by name, last key to first screen update"),
    ("run", "search_ms", "Search, last key to screen still"),
    ("run", "big_response_ms", "Receive a 50 MB JSON response, Ctrl+Enter to screen still"),
    ("run", "big_response_memory_mb", "Memory after that response"),
    ("run", "keypress_ms", "Typing in the URL bar, key to screen (median)"),
    ("run", "keypress_worst_ms", "Typing in the URL bar, slowest key"),
    ("long", "send_settled_median_ms", "Send a small request, key to response shown"),
    ("long", "first", "Memory before 500 sends"),
    ("long", "last", "Memory after 500 sends"),
]


def fmt(value, unit):
    if value is None:
        return "not measured"
    if unit == "ms" and value >= 120_000:
        return f"{value / 60_000:.1f} min"
    if unit == "ms" and value >= 1000:
        return f"{value / 1000:,.2f} s" if value < 10_000 else f"{value / 1000:,.1f} s"
    if unit == "ms":
        return f"{value:,.0f} ms" if value >= 100 else f"{value:.1f} ms"
    return f"{value:,.0f} MiB"


def cell(lines, kind, key):
    if kind in ("import", "memory_after"):
        rows = [r for line in lines if "imports" in line for r in line["imports"] if r["requests"] == key]
        field = "import_ms" if kind == "import" else "memory_after_mb"
        vals = [r[field] for r in rows if r[field] is not None]
        return (statistics.median(vals) if vals else None), ("ms" if kind == "import" else "MiB"), len(vals)
    if kind == "run":
        vals = [line["run"][key] for line in lines if "run" in line and line["run"].get(key) is not None]
        return (statistics.median(vals) if vals else None), ("MiB" if key.endswith("_mb") else "ms"), len(vals)
    long = next((line["long"] for line in lines if "long" in line), None)
    if long is None:
        return None, "ms", 0
    if key == "first":
        return long["memory_every_100_mb"][0], "MiB", 1
    if key == "last":
        return long["memory_every_100_mb"][-1], "MiB", 1
    return long[key], "ms", 1


def main():
    with open(sys.argv[1]) as f:
        sets = json.load(f)
    head = "| Job | " + " | ".join(s["label"] for s in sets) + " |"
    rule = "| --- | " + " | ".join("---:" for _ in sets) + " |"
    print(head)
    print(rule)
    for kind, key, label in ROWS:
        cells = []
        for s in sets:
            value, unit, _ = cell(s["lines"], kind, key)
            cells.append(fmt(value, unit))
        print(f"| {label} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    sys.exit(main())
