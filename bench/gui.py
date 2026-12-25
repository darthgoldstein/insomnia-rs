#!/usr/bin/env python3
"""Window benchmarks for insomnia-rs and Insomnia, driven only from outside each app.

Each app is started on a virtual X display (Xvfb) with an empty home folder, the way a new user would start it.
Nothing inside either app is changed or hooked:

- start: from launching the executable until its window is shown (`xdotool search --sync --onlyvisible`), with a
  fresh home folder and the app's files already in the disk cache from a warm-up run;
- idle memory: proportional memory (PSS) of the app's whole process tree, 10 s after its window is shown;
- idle CPU: CPU time the process tree uses over the next 10 s, as a share of one core;
- install size: the bytes on disk of what a user runs (the binary, or Insomnia's unpacked folder).

Prints one JSON object per run on stdout. Usage:

    bench/gui.py --app insomnia-rs --exe target/release/insomnia-rs [--data data.json] [--runs 10]
    bench/gui.py --app insomnia --exe /path/to/Insomnia.Core-13.5.0/insomnia --runs 10
"""

import argparse
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time

CLK_TCK = os.sysconf("SC_CLK_TCK")


def tree(pid):
    """The pids of `pid` and all its descendants."""
    children = {}
    for entry in os.listdir("/proc"):
        if not entry.isdigit():
            continue
        try:
            with open(f"/proc/{entry}/stat") as f:
                fields = f.read().rsplit(")", 1)[1].split()
            children.setdefault(int(fields[1]), []).append(int(entry))
        except OSError:
            continue
    out, stack = [], [pid]
    while stack:
        p = stack.pop()
        out.append(p)
        stack.extend(children.get(p, []))
    return out


def memory_mb(pids):
    """Proportional set size (PSS) of `pids` in MiB: each process's private memory plus its share of pages it
    shares with others, so a multi-process app's shared libraries are counted once in total, not once per process."""
    total = 0.0
    for p in pids:
        try:
            with open(f"/proc/{p}/smaps_rollup") as f:
                total += next(int(l.split()[1]) for l in f if l.startswith("Pss:"))
        except (OSError, StopIteration):
            pass
    return total / 1024


def cpu_seconds(pids):
    total = 0
    for p in pids:
        try:
            with open(f"/proc/{p}/stat") as f:
                fields = f.read().rsplit(")", 1)[1].split()
            total += int(fields[11]) + int(fields[12])
        except OSError:
            pass
    return total / CLK_TCK


def install_bytes(app, exe):
    if app == "insomnia":
        folder = os.path.dirname(os.path.abspath(exe))
        return sum(
            os.path.getsize(os.path.join(root, f))
            for root, _, files in os.walk(folder)
            for f in files
            if not os.path.islink(os.path.join(root, f))
        )
    return os.path.getsize(exe)


def one_run(app, exe, data, display, title):
    home = tempfile.mkdtemp(prefix=f"bench-{app}-")
    env = {
        "HOME": home,
        "XDG_CONFIG_HOME": os.path.join(home, ".config"),
        "DISPLAY": display,
        "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
        # No proxy: both apps' outbound calls (update checks, telemetry) fail the same way, off the network.
        "NO_AT_BRIDGE": "1",
    }
    if data:
        target = os.path.join(home, ".config", "insomnia-rs")
        os.makedirs(target)
        shutil.copy(data, os.path.join(target, "data.json"))
    args = [exe] + (["--no-sandbox"] if app == "insomnia" else [])
    start = time.monotonic()
    proc = subprocess.Popen(
        args, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True
    )
    try:
        subprocess.run(
            ["xdotool", "search", "--sync", "--onlyvisible", "--name", title],
            env=env,
            check=True,
            timeout=120,
            stdout=subprocess.DEVNULL,
        )
        startup_ms = (time.monotonic() - start) * 1000
        time.sleep(10)
        pids = tree(proc.pid)
        memory = memory_mb(pids)
        cpu0 = cpu_seconds(pids)
        time.sleep(10)
        cpu1 = cpu_seconds(tree(proc.pid))
        return {
            "app": app,
            "with_data": bool(data),
            "metrics": {
                "start_ms": startup_ms,
                "idle_memory_mb": memory,
                "idle_cpu_pct": (cpu1 - cpu0) / 10 * 100,
                "processes": len(pids),
            },
        }
    finally:
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        proc.wait()
        shutil.rmtree(home, ignore_errors=True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--app", choices=["insomnia-rs", "insomnia"], required=True)
    ap.add_argument("--exe", required=True)
    ap.add_argument("--data", help="a data.json to start insomnia-rs with")
    ap.add_argument("--runs", type=int, default=10)
    ap.add_argument("--display", default=":97")
    args = ap.parse_args()

    title = "insomnia-rs" if args.app == "insomnia-rs" else "Insomnia"
    xvfb = subprocess.Popen(
        ["Xvfb", args.display, "-screen", "0", "1920x1080x24", "-nolisten", "tcp"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    time.sleep(1.5)
    try:
        print(json.dumps({"app": args.app, "install_bytes": install_bytes(args.app, args.exe)}), flush=True)
        # One warm-up run so the files are in the page cache for every measured run alike.
        one_run(args.app, args.exe, args.data, args.display, title)
        for _ in range(args.runs):
            print(json.dumps(one_run(args.app, args.exe, args.data, args.display, title)), flush=True)
    finally:
        xvfb.terminate()
        xvfb.wait()


if __name__ == "__main__":
    sys.exit(main())
