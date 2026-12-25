#!/usr/bin/env python3
"""Run the benchmarks and record the results.

    bench/run.py --insomnia /path/to/Insomnia.Core-13.5.0/insomnia      # everything, 10 runs each
    bench/run.py --quick                                                # the nightly subset, insomnia-rs only

Writes bench/results/<date>-<os>-<arch>.json (and latest.json when --save is given), then regenerates the tables
in docs/benchmarks.md and README.md from that file. See bench/README.md.
"""

import argparse
import datetime
import hashlib
import json
import os
import platform
import re
import statistics
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RESULTS = os.path.join(ROOT, "bench", "results")

ENGINE_CASES = [
    "send_1",
    "send_100",
    "send_1000",
    "throughput",
    "response_10mb",
    "response_100mb",
    "response_1gb",
    "collection_1k",
    "collection_10k",
    "collection_50k",
    "codegen",
    "script",
    "websocket",
    "grpc",
]
QUICK_CASES = ["send_100", "collection_10k", "script"]


def sh(args, **kw):
    return subprocess.run(args, cwd=ROOT, check=True, text=True, capture_output=True, **kw).stdout.strip()


def stats(values):
    v = sorted(values)
    med = statistics.median(v)
    p95 = v[min(len(v) - 1, max(0, -(-95 * len(v) // 100) - 1))]
    return {
        "median": med,
        "p95": p95,
        "min": v[0],
        "max": v[-1],
        "spread_pct": (v[-1] - v[0]) / med * 100 if med else 0.0,
        "runs": len(v),
    }


def machine():
    cpu = ""
    try:
        with open("/proc/cpuinfo") as f:
            cpu = next((l.split(":", 1)[1].strip() for l in f if l.startswith("model name")), "")
    except OSError:
        pass
    mem_gb = 0.0
    try:
        with open("/proc/meminfo") as f:
            mem_gb = int(next(l for l in f if l.startswith("MemTotal")).split()[1]) / 1048576
    except (OSError, StopIteration):
        pass
    distro = ""
    try:
        with open("/etc/os-release") as f:
            distro = next((l.split("=", 1)[1].strip().strip('"') for l in f if l.startswith("PRETTY_NAME")), "")
    except OSError:
        pass
    return {
        "os": platform.system(),
        "arch": platform.machine(),
        "distro": distro,
        "kernel": platform.release(),
        "cpu": cpu,
        "cores": os.cpu_count(),
        "memory_gb": round(mem_gb, 1),
        "rustc": sh(["rustc", "-V"]),
    }


def app_version():
    with open(os.path.join(ROOT, "Cargo.toml")) as f:
        return re.search(r'^version\s*=\s*"([^"]+)"', f.read(), re.M).group(1)


def engine(cases, runs):
    sh(["cargo", "bench", "--locked", "--bench", "engine", "--no-run"])
    out = {}
    for case in cases:
        samples = {}
        for i in range(runs + 1):
            line = sh(["cargo", "bench", "--locked", "-q", "--bench", "engine", "--", case]).splitlines()[-1]
            if i == 0:
                continue  # warm-up
            for name, value in json.loads(line)["metrics"].items():
                samples.setdefault(name, []).append(value)
        out[case] = {name: stats(v) for name, v in samples.items()}
        print(f"  {case}: " + ", ".join(f"{n} {s['median']:.2f}" for n, s in out[case].items()), file=sys.stderr)
    return out


def gui(app, exe, runs, data=None):
    args = [sys.executable, os.path.join(ROOT, "bench", "gui.py"), "--app", app, "--exe", exe, "--runs", str(runs)]
    if data:
        args += ["--data", data]
    lines = [json.loads(l) for l in sh(args).splitlines() if l.strip()]
    samples = {}
    for l in lines[1:]:
        for name, value in l["metrics"].items():
            samples.setdefault(name, []).append(value)
    result = {name: stats(v) for name, v in samples.items()}
    result["install_mb"] = lines[0]["install_bytes"] / 1048576
    return result


def insomnia_version(exe):
    pkg = os.path.join(os.path.dirname(exe), "resources", "app.asar")
    m = re.search(r"Insomnia\.Core-([0-9.]+)", exe)
    return m.group(1) if m else ("unknown" if not os.path.exists(pkg) else "see app.asar")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--insomnia", help="Insomnia's executable, to compare against")
    ap.add_argument("--insomnia-sha256", help="checksum of the Insomnia archive the executable came from")
    ap.add_argument("--runs", type=int, default=10)
    ap.add_argument("--quick", action="store_true", help="the nightly subset: a few engine cases and startup")
    ap.add_argument("--out", help="where to write the results JSON")
    ap.add_argument("--save", action="store_true", help="also write bench/results/latest.json and the doc tables")
    args = ap.parse_args()

    sh(["cargo", "build", "--release", "--locked"])
    exe = os.path.join(ROOT, "target", "release", "insomnia-rs")
    result = {
        "date": datetime.date.today().isoformat(),
        "commit": sh(["git", "rev-parse", "--short", "HEAD"]),
        "machine": machine(),
        "apps": {"insomnia-rs": {"version": app_version()}},
        "engine": {},
        "window": {},
    }
    print("engine", file=sys.stderr)
    result["engine"] = engine(QUICK_CASES if args.quick else ENGINE_CASES, args.runs)
    print("window: insomnia-rs", file=sys.stderr)
    result["window"]["insomnia-rs"] = gui("insomnia-rs", exe, args.runs)
    if not args.quick:
        data = os.path.join("/tmp", "insomnia-rs-bench-10k", "data.json")
        sh(["cargo", "bench", "--locked", "-q", "--bench", "engine", "--", "make-data", "10000", data])
        print("window: insomnia-rs with 10,000 requests", file=sys.stderr)
        result["window"]["insomnia-rs-10k"] = gui("insomnia-rs", exe, args.runs, data)
    if args.insomnia:
        print("window: Insomnia", file=sys.stderr)
        result["apps"]["insomnia"] = {"version": insomnia_version(args.insomnia)}
        if args.insomnia_sha256:
            result["apps"]["insomnia"]["archive_sha256"] = args.insomnia_sha256
        result["window"]["insomnia"] = gui("insomnia", args.insomnia, args.runs)

    os.makedirs(RESULTS, exist_ok=True)
    name = f"{result['date']}-{result['machine']['os'].lower()}-{result['machine']['arch']}.json"
    out = args.out or os.path.join(RESULTS, name)
    with open(out, "w") as f:
        json.dump(result, f, indent=2)
        f.write("\n")
    print(out)
    if args.save:
        with open(os.path.join(RESULTS, "latest.json"), "w") as f:
            json.dump(result, f, indent=2)
            f.write("\n")
        sh([sys.executable, os.path.join(ROOT, "bench", "summary.py")])


if __name__ == "__main__":
    sys.exit(main())
