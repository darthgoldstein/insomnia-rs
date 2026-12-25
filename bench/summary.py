#!/usr/bin/env python3
"""Regenerate the benchmark tables from bench/results/latest.json.

Writes bench/results/SUMMARY.md, and replaces the text between the `<!-- bench:... -->` markers in
docs/benchmarks.md and README.md, so the published numbers always come from a committed results file.

    bench/summary.py [results.json]
"""

import json
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# (case, metric, label, unit, lower_is_better)
ENGINE_ROWS = [
    ("send_1", "total_ms", "Send 1 request (new process)", "ms", True),
    ("send_100", "per_request_ms", "Send 100 requests in a row, per request", "ms", True),
    ("send_1000", "per_request_ms", "Send 1,000 requests in a row, per request", "ms", True),
    ("throughput", "requests_per_s", "Throughput, 8 requests at a time", "requests/s", False),
    ("response_10mb", "receive_ms", "Receive a 10 MB response", "ms", True),
    ("response_100mb", "receive_ms", "Receive a 100 MB response", "ms", True),
    ("response_100mb", "peak_rss_mb", "Peak memory while receiving 100 MB", "MiB", True),
    ("response_1gb", "receive_ms", "Receive a 1 GB response", "ms", True),
    ("response_1gb", "peak_rss_mb", "Peak memory while receiving 1 GB", "MiB", True),
    ("collection_1k", "import_ms", "Import 1,000 requests (Insomnia export)", "ms", True),
    ("collection_10k", "import_ms", "Import 10,000 requests", "ms", True),
    ("collection_50k", "import_ms", "Import 50,000 requests", "ms", True),
    ("collection_10k", "export_ms", "Export 10,000 requests", "ms", True),
    ("collection_10k", "load_ms", "Load a data file with 10,000 requests", "ms", True),
    ("collection_50k", "load_ms", "Load a data file with 50,000 requests", "ms", True),
    ("collection_50k", "peak_rss_mb", "Peak memory, 50,000 requests", "MiB", True),
    ("codegen", "per_snippet_us", "Generate one code snippet", "µs", True),
    ("script", "per_script_ms", "Run one pre-request script (worker process)", "ms", True),
    ("websocket", "round_trips_per_s", "WebSocket echo round trips", "per s", False),
    ("grpc", "calls_per_s", "gRPC unary calls, one connection each", "per s", False),
]

WINDOW_ROWS = [
    ("start_ms", "Start, launch to window shown", "ms"),
    ("idle_memory_mb", "Idle memory (PSS, all processes)", "MiB"),
    ("idle_cpu_pct", "Idle CPU (share of one core)", "%"),
    ("processes", "Processes", ""),
]


def fmt(v):
    if v is None:
        return "not measured"
    if float(v).is_integer() and abs(v) < 100:
        return f"{int(v)}"
    if abs(v) >= 100:
        return f"{v:,.0f}"
    if abs(v) >= 10:
        return f"{v:.1f}"
    return f"{v:.2f}"


def get(result, *path):
    node = result
    for k in path:
        if not isinstance(node, dict) or k not in node:
            return None
        node = node[k]
    return node


def comparison(r):
    rs, ins = get(r, "window", "insomnia-rs"), get(r, "window", "insomnia")
    ins_v = get(r, "apps", "insomnia", "version") or "not measured"
    rs_v = get(r, "apps", "insomnia-rs", "version")
    lines = [
        f"| | insomnia-rs {rs_v} | Insomnia {ins_v} |",
        "| --- | ---: | ---: |",
    ]
    for key, label, unit in WINDOW_ROWS:
        a = get(rs, key, "median")
        b = get(ins, key, "median")
        u = f" {unit}" if unit else ""
        lines.append(f"| {label} | {fmt(a)}{u if a is not None else ''} | {fmt(b)}{u if b is not None else ''} |")
    a, b = get(rs, "install_mb"), get(ins, "install_mb")
    lines.append(f"| Size on disk | {fmt(a)} MiB | {fmt(b)}{' MiB' if b is not None else ''} |")
    return "\n".join(lines)


def window_detail(r):
    lines = ["| Run | Metric | Median | p95 | Spread |", "| --- | --- | ---: | ---: | ---: |"]
    names = {
        "insomnia-rs": "insomnia-rs, empty",
        "insomnia-rs-10k": "insomnia-rs, 10,000 requests",
        "insomnia": "Insomnia, empty",
    }
    for run, title in names.items():
        w = get(r, "window", run)
        if not w:
            continue
        for key, label, unit in WINDOW_ROWS:
            s = w.get(key)
            if not s:
                continue
            u = f" {unit}" if unit else ""
            lines.append(f"| {title} | {label} | {fmt(s['median'])}{u} | {fmt(s['p95'])}{u} | {s['spread_pct']:.0f}% |")
    return "\n".join(lines)


def engine_table(r):
    lines = ["| Measurement | Median | p95 | Spread |", "| --- | ---: | ---: | ---: |"]
    for case, metric, label, unit, _ in ENGINE_ROWS:
        s = get(r, "engine", case, metric)
        if not s:
            lines.append(f"| {label} | not measured | | |")
            continue
        lines.append(f"| {label} | {fmt(s['median'])} {unit} | {fmt(s['p95'])} {unit} | {s['spread_pct']:.0f}% |")
    return "\n".join(lines)


def machine_line(r):
    m = r.get("machine", {})
    return (
        f"Measured {r.get('date')} at commit `{r.get('commit')}` on {m.get('cpu')} ({m.get('cores')} cores, "
        f"{m.get('memory_gb')} GB), {m.get('distro')}, Linux {m.get('kernel')}, {m.get('rustc')}. Each number is the "
        f"median of {get(r, 'window', 'insomnia-rs', 'start_ms', 'runs') or 10} runs after a warm-up."
    )


def replace(path, marker, text):
    with open(path) as f:
        doc = f.read()
    start, end = f"<!-- bench:{marker}:start -->", f"<!-- bench:{marker}:end -->"
    if start not in doc:
        return
    new = re.sub(re.escape(start) + r".*?" + re.escape(end), f"{start}\n{text}\n{end}", doc, flags=re.S)
    with open(path, "w") as f:
        f.write(new)


def main():
    src = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "bench", "results", "latest.json")
    with open(src) as f:
        r = json.load(f)
    parts = {
        "machine": machine_line(r),
        "comparison": comparison(r),
        "window": window_detail(r),
        "engine": engine_table(r),
    }
    summary = (
        "# Benchmark summary\n\nGenerated by `bench/summary.py` from `latest.json`; do not edit by hand.\n\n"
        + parts["machine"]
        + "\n\n## insomnia-rs and Insomnia\n\n"
        + parts["comparison"]
        + "\n\n## Window runs\n\n"
        + parts["window"]
        + "\n\n## Engine\n\n"
        + parts["engine"]
        + "\n"
    )
    with open(os.path.join(ROOT, "bench", "results", "SUMMARY.md"), "w") as f:
        f.write(summary)
    for doc in ("docs/benchmarks.md", "README.md"):
        for marker, text in parts.items():
            replace(os.path.join(ROOT, doc), marker, text)
    # Align the tables as the repository's formatter does, when it is installed (`npm ci`).
    files = ["bench/results/SUMMARY.md", "docs/benchmarks.md", "README.md"]
    try:
        subprocess.run(["npx", "--no-install", "prettier", "--write", *files], cwd=ROOT, check=False, capture_output=True)
    except OSError:
        pass


if __name__ == "__main__":
    sys.exit(main())
