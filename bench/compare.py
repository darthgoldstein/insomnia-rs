#!/usr/bin/env python3
"""Side-by-side timings of insomnia-rs and Insomnia doing the same jobs in their windows.

Both apps run on a virtual X display. Every timed action is a key press or click sent through XTEST, and every
timing ends when the X server reports that the app has stopped drawing (DAMAGE events; see xdrive.py). Insomnia's
welcome screens and import form are filled in through its DevTools port first (cdp.mjs), and so are its request
picks; nothing that is timed goes through that port.

    bench/compare.py --app insomnia-rs --exe target/release/insomnia-rs --runs 5 > rs.json
    bench/compare.py --app insomnia --exe .../Insomnia.Core-13.5.0/insomnia --runs 5 > insomnia.json

Each run: import 10,000 requests, restart with them, search, receive a 50 MB JSON response, type in the URL bar.
Then one long session of 500 sends with the memory read every 100. Prints one JSON object per run.
"""

import argparse
import http.server
import json
import os
import shutil
import signal
import socketserver
import subprocess
import sys
import tempfile
import threading
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import xdrive  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
DISPLAY = ":95"
PORT = 8795
CDP_PORT = 9395
SERVE_DIR = tempfile.mkdtemp(prefix="bench-serve-")

# insomnia-rs's 1360×860 window is centred on the 1920×1080 display at (280, 110).
RS = {
    "import": (1508, 174),
    "paste": (1056, 763),
    "import_ok": (1237, 763),
    "card": (600, 260),
    "big": (374, 309),
    "small": (381, 336),
    "filter": (421, 272),
    "quick_input": (961, 395),
    "send": (1040, 234),
}


def rs_sending(scr):
    """insomnia-rs shows a red Cancel button in place of Send while a request is on its way."""
    r, g, b = scr.color(*RS["send"])
    return r > 180 and g < 120 and b < 120


def log(*a):
    print(time.strftime("%H:%M:%S"), *a, file=sys.stderr, flush=True)


def ms(seconds):
    return seconds * 1000 if seconds is not None else None


def export(n):
    """The same Insomnia v4 export as the engine benchmark, plus two requests to the local server."""
    res = [{"_id": "wrk_1", "_type": "workspace", "name": "Bench", "parentId": None}]
    for name, path in (("Big", "json50.json"), ("Small", "small.json")):
        res.append(
            {
                "_id": f"req_{name.lower()}",
                "_type": "request",
                "parentId": "wrk_1",
                "name": name,
                "method": "GET",
                "url": f"http://127.0.0.1:{PORT}/{path}",
                "headers": [],
                "body": {},
            }
        )
    for f in range((n + 99) // 100):
        res.append({"_id": f"fld_{f}", "_type": "request_group", "name": f"Folder {f}", "parentId": "wrk_1"})
    for i in range(n):
        res.append(
            {
                "_id": f"req_{i}",
                "_type": "request",
                "parentId": f"fld_{i // 100}",
                "name": f"Request {i}",
                "method": "POST" if i % 3 == 0 else "GET",
                "url": "{{ _.base }}/items/%d?page=%d" % (i, i % 7),
                "headers": [{"name": "Accept", "value": "application/json"}, {"name": "X-Index", "value": str(i)}],
                "body": {"mimeType": "application/json", "text": '{"id": %d}' % i} if i % 3 == 0 else {},
            }
        )
    return {"_type": "export", "__export_format": 4, "resources": res}


def write_files():
    for name, n in (("e0.json", 0), ("e1k.json", 1000), ("e10k.json", 10_000)):
        with open(os.path.join(SERVE_DIR, name), "w") as f:
            json.dump(export(n), f)
    with open(os.path.join(SERVE_DIR, "small.json"), "w") as f:
        f.write('{"ok": true}')
    # About 50 MB of JSON: an array of small objects, the shape of a typical list endpoint.
    with open(os.path.join(SERVE_DIR, "json50.json"), "w") as f:
        f.write("[")
        size, i = 1, 0
        while size < 50 * 1024 * 1024:
            item = json.dumps(
                {"id": i, "name": f"item {i}", "tags": ["alpha", "beta"], "price": i % 97 + 0.5, "active": i % 2 == 0}
            )
            f.write(("," if i else "") + item)
            size += len(item) + 1
            i += 1
        f.write("]")


def serve():
    handler = lambda *a, **k: http.server.SimpleHTTPRequestHandler(*a, directory=SERVE_DIR, **k)  # noqa: E731
    handler.log_message = lambda *a: None
    http.server.SimpleHTTPRequestHandler.log_message = lambda *a: None
    socketserver.ThreadingTCPServer.allow_reuse_address = True
    srv = socketserver.ThreadingTCPServer(("127.0.0.1", PORT), handler)
    srv.daemon_threads = True
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    return srv


class App:
    def __init__(self, kind, exe, home):
        self.kind, self.exe, self.home = kind, exe, home
        self.proc = None

    def env(self):
        return {
            "HOME": self.home,
            "XDG_CONFIG_HOME": os.path.join(self.home, ".config"),
            "DISPLAY": DISPLAY,
            "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
            "NO_AT_BRIDGE": "1",
        }

    def start(self):
        args = [self.exe]
        if self.kind == "insomnia":
            args += ["--no-sandbox", f"--remote-debugging-port={CDP_PORT}"]
        t = time.monotonic()
        self.proc = subprocess.Popen(
            args, env=self.env(), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True
        )
        title = "insomnia-rs" if self.kind == "insomnia-rs" else "Insomnia"
        # A window of the previous run can still be closing; xdotool fails if it goes away mid-search, so retry.
        end = time.monotonic() + 120
        while subprocess.run(
            ["xdotool", "search", "--sync", "--onlyvisible", "--name", title],
            env=self.env(),
            timeout=120,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        ).returncode:
            if time.monotonic() > end:
                raise RuntimeError(f"no {title} window")
            time.sleep(0.05)
        return t

    def stop(self):
        if self.proc:
            try:
                os.killpg(self.proc.pid, signal.SIGTERM)
                self.proc.wait(timeout=10)
            except (ProcessLookupError, subprocess.TimeoutExpired):
                try:
                    os.killpg(self.proc.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
                self.proc.wait()
            self.proc = None

    def memory(self):
        return xdrive.pss_mb(self.proc.pid)


def js(expr, match="insomnia-app.local"):
    try:
        out = subprocess.run(
            ["node", os.path.join(HERE, "cdp.mjs"), str(CDP_PORT), match, expr],
            capture_output=True,
            text=True,
            env={**os.environ, "NO_PROXY": "*", "no_proxy": "*"},
            timeout=20,
        )
    except subprocess.TimeoutExpired:
        return ""
    return out.stdout.strip()


CLICK = """(t) => { const all=[...document.querySelectorAll('*')].filter(x=>x.offsetParent!==null && x.innerText
&& x.innerText.trim()===t); const e=all.find(x=>['BUTTON','A'].includes(x.tagName)||x.getAttribute('role'))
|| all[all.length-1]; if(!e) return 'missing'; e.click(); return 'ok'; }"""


def ins_click(text, tries=40):
    log("click", text)
    for _ in range(tries):
        if json.loads(js(f"({CLICK})({json.dumps(text)})") or '"missing"') == "ok":
            return True
        time.sleep(0.25)
    return False


def ins_wait_text(text, timeout=120, poll=0.25):
    """Wait until `text` is on Insomnia's page; returns the time it was first seen, or None."""
    log("wait for", text)
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        if js(f"document.body.textContent.includes({json.dumps(text)})") == "true":
            return time.monotonic()
        time.sleep(poll)
    return None


def ins_press(text, scr, app):
    """Click Insomnia's visible button labelled `text` with a real mouse click; returns the time of the click."""
    rect = js(
        "(t=>{const b=[...document.querySelectorAll('button')].find(e=>e.offsetParent!==null&&e.innerText.trim()===t);"
        "if(!b)return null;const r=b.getBoundingClientRect();"
        "return [r.x+r.width/2, r.y+r.height/2, window.outerHeight-window.innerHeight]})(" + json.dumps(text) + ")"
    )
    found = json.loads(rect or "null")
    if not isinstance(found, list):
        return None
    x, y, top = found
    out = subprocess.run(
        ["xdotool", "search", "--onlyvisible", "--name", "Insomnia"], env=app.env(), capture_output=True, text=True
    ).stdout.split()
    geo = subprocess.run(["xdotool", "getwindowgeometry", "--shell", out[-1]], env=app.env(), capture_output=True, text=True)
    g = dict(line.split("=") for line in geo.stdout.split() if "=" in line)
    return scr.click(int(g["X"]) + int(x), int(g["Y"]) + int(top) + int(y))


def ins_import_form(app, scr, name):
    """Dismiss Insomnia's welcome screens, open the local Scratch Pad and fill its Import URL form with `name` from
    the local server, leaving the URL field focused: pressing Enter then imports."""
    for label in ("Continue", "Use local Scratch Pad"):
        ins_click(label)
    time.sleep(1)
    for label in ("Got It", "Not right now"):
        ins_click(label, tries=8)
    ins_click("Import")
    ins_click("Import URL")
    js(
        "(()=>{const i=document.querySelector('[role=dialog] input');"
        "const s=Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set;"
        f"s.call(i,'http://127.0.0.1:{PORT}/{name}');i.dispatchEvent(new Event('input',{{bubbles:true}}));"
        "i.focus();return i.value})()"
    )
    point(scr, *window_center(app))
    scr.still(0.5)


def window_center(app):
    out = subprocess.run(
        ["xdotool", "search", "--onlyvisible", "--name", "insomnia-rs" if app.kind == "insomnia-rs" else "Insomnia"],
        env=app.env(),
        capture_output=True,
        text=True,
    ).stdout.split()
    geo = subprocess.run(["xdotool", "getwindowgeometry", "--shell", out[-1]], env=app.env(), capture_output=True, text=True)
    g = dict(l.split("=") for l in geo.stdout.split() if "=" in l)
    return int(g["X"]) + int(g["WIDTH"]) // 2, int(g["Y"]) + int(g["HEIGHT"]) // 2


def point(scr, x, y):
    from Xlib import X
    from Xlib.ext import xtest

    xtest.fake_input(scr.d, X.MotionNotify, x=x, y=y)
    scr.d.sync()


def shot(scr, name):
    """With BENCH_SHOTS set to a folder, save a picture of the screen there (to check what the harness clicked)."""
    folder = os.environ.get("BENCH_SHOTS")
    if folder:
        scr.shot(os.path.join(folder, f"{name}.png"))


def set_clipboard(path):
    with open(path, "rb") as f:
        subprocess.Popen(
            ["xclip", "-selection", "clipboard", "-i"], stdin=f, env={**os.environ, "DISPLAY": DISPLAY}
        ).wait()


def typing(kind, scr, n=20):
    """Keypress-to-screen times for `n` letters typed at the end of the URL, then `n` backspaces."""
    shortcut(kind, scr, "ctrl+l")
    time.sleep(0.5)
    scr.key("End")
    time.sleep(0.5)
    scr.drain()
    out = []
    for i in range(n):
        scr.drain()
        t = scr.key("abcdefghij"[i % 10])
        out.append(scr.first_update_after(t, 3))
        scr.still(0.25)
    for _ in range(n):
        scr.drain()
        t = scr.key("backspace")
        out.append(scr.first_update_after(t, 3))
        scr.still(0.25)
    scr.key("esc")
    return [x * 1000 if x is not None else None for x in out]


def ins_requests_saved(home):
    """How many requests Insomnia has written to its database (it appends one line per new request)."""
    try:
        with open(os.path.join(home, ".config", "Insomnia", "insomnia.Request.db"), "rb") as f:
            return sum(1 for _ in f)
    except FileNotFoundError:
        return 0


def do_import(kind, app, scr, name, count):
    """Import `name` from the local server through the app's own import; seconds until the import is done.

    insomnia-rs imports in one step, so the import is done when the screen goes still. Insomnia adds the requests
    one at a time and redraws in batches with pauses, so there the import is done when its database holds them all."""
    if kind == "insomnia-rs":
        # The time to paste the document into the import dialog and import it. From 2026-12-25 a document over
        # 512 KiB is imported as soon as it is pasted; a smaller one is shown first and imported with the Import
        # button. The wait between the two steps is not counted.
        path = os.path.join(SERVE_DIR, name)
        set_clipboard(path)
        scr.click(*RS["import"])
        scr.still(0.5)
        t = scr.click(*RS["paste"])
        pasted = scr.settle(t, quiet=1.0, timeout=1200)
        if pasted is None or os.path.getsize(path) > 512 * 1024:
            return pasted
        scr.still(1.0)
        t = scr.click(*RS["import_ok"])
        imported = scr.settle(t, quiet=1.0, timeout=1200)
        return None if imported is None else pasted + imported
    ins_import_form(app, scr, name)
    t = scr.key("enter")
    # Insomnia adds the requests one at a time and redraws as it goes. It is done when its database holds them all,
    # but it writes that file in batches about 2.5 seconds apart, so the time taken is that of the last screen
    # update before the screen goes still once the file is complete.
    last = None
    end = t + 3600
    while time.monotonic() < end:
        seen = scr.drain()
        last = seen or last
        if ins_requests_saved(app.home) >= count:
            return scr.settle(t, quiet=1.0, timeout=end - t, drawn=last)
        time.sleep(0.2)
    return None


def shortcut(kind, scr, combo):
    """Press a shortcut. Builds of insomnia-rs before 2026-12-25 took shortcuts only while something in the window
    had focus, and lost focus after a dialog closed, so for insomnia-rs the sidebar's filter box is clicked first to
    give it focus (the shortcuts used here act on the whole window, so this changes nothing in later builds)."""
    if kind == "insomnia-rs":
        scr.click(*RS["filter"])
        scr.still(0.5)
    return scr.key(combo)


def open_search(kind, scr):
    """Open the quick-open search (Ctrl+P). Builds of insomnia-rs before 2026-12-25 did not put the cursor in its
    search field, so for insomnia-rs the field is also clicked (which changes nothing in later builds)."""
    shortcut(kind, scr, "ctrl+p")
    scr.still(0.5)
    if kind == "insomnia-rs":
        scr.click(*RS["quick_input"])
        scr.still(0.5)
    else:
        # With a large collection Insomnia can take a while to open its search; wait until its box has the cursor.
        end = time.monotonic() + 60
        while time.monotonic() < end and js("document.activeElement?.tagName") != '"INPUT"':
            time.sleep(0.2)
        scr.still(0.5)


def type_in_search(kind, scr, text):
    """Type `text` into the open search box. Insomnia, with a large collection, can clear its box just after opening
    it, so there the box is read back and the text typed again until it holds."""
    for _ in range(10):
        scr.type(text)
        scr.still(0.5)
        if kind == "insomnia-rs" or json.loads(js("document.activeElement?.value ?? ''") or '""') == text:
            return
        scr.key("ctrl+a")
        scr.key("BackSpace")
        scr.still(1.0)
    log("search box never held", text)


def pick(kind, scr, text):
    """Open the request named `text`. In insomnia-rs, Big and Small are the first two rows of the sidebar and are
    clicked there; in Insomnia, where the sidebar may show them anywhere, they are opened with its quick-open search.
    Opening a request is not timed."""
    if kind == "insomnia-rs":
        scr.click(*RS[text.lower()])
        scr.still(1.0)
        return
    open_search(kind, scr)
    type_in_search(kind, scr, text)
    # Insomnia's search matches loosely and fills its list a moment after the text changes; pick the entry with
    # exactly this name once it is listed.
    pick_js = (
        "(t=>{const o=[...document.querySelectorAll('[role=option]')].find(e=>e.offsetParent!==null&&"
        "[...e.querySelectorAll('*')].some(c=>c.childElementCount===0&&c.textContent.trim()===t));"
        "if(!o)return false;o.click();return true})(" + json.dumps(text) + ")"
    )
    end = time.monotonic() + 60
    while time.monotonic() < end and js(pick_js) != "true":
        time.sleep(0.3)
    scr.still(1.0)


def import_runs(kind, exe, runs, seed, big=True):
    """Import 1,000 requests `runs` times and (with `big`) 10,000 once; the home folder of the 10,000 import is kept
    as `seed`."""
    out = []
    for n, name in [(1000, "e1k.json")] * runs + [(10_000, "e10k.json")] * big:
        home = tempfile.mkdtemp(prefix=f"imp-{kind}-")
        app = App(kind, exe, home)
        scr = xdrive.Screen(DISPLAY)
        try:
            app.start()
            scr.still(1.0)
            secs = do_import(kind, app, scr, name, n + 2)
            row = {"requests": n, "import_ms": ms(secs), "memory_after_mb": app.memory()}
            log("import", row)
            out.append(row)
            if n == 10_000:
                time.sleep(3)  # let the app finish writing before it is stopped
                app.stop()
                shutil.copytree(home, seed, symlinks=True)
        finally:
            app.stop()
            shutil.rmtree(home, ignore_errors=True)
    return out


def one_run(kind, exe, seed):
    """Start with the 10,000 requests, search, receive a 50 MB JSON response and type in the URL bar."""
    home = tempfile.mkdtemp(prefix=f"cmp-{kind}-")
    shutil.rmtree(home)
    shutil.copytree(seed, home, symlinks=True)
    app = App(kind, exe, home)
    scr = xdrive.Screen(DISPLAY)
    m = {}
    try:
        scr.drain()
        t = app.start()
        m["start_window_ms"] = (time.monotonic() - t) * 1000
        if kind == "insomnia-rs":
            # insomnia-rs starts on its collection list; opening the collection is one click.
            m["start_settled_ms"] = ms(scr.settle(t, quiet=1.0))
            c = scr.click(*RS["card"])
            m["open_collection_ms"] = ms(scr.settle(c, quiet=1.0))
            m["start_to_requests_ms"] = m["start_settled_ms"] + m["open_collection_ms"]
        else:
            # Insomnia reopens the last collection by itself.
            seen = ins_wait_text("Folder 9", timeout=600)
            scr.still(1.0)
            m["start_to_requests_ms"] = ms(seen - t) if seen else None
        point(scr, *window_center(app))
        scr.still(0.5)
        m["memory_open_mb"] = app.memory()

        # Search: the time from the last key of the query to the list of matches being drawn.
        open_search(kind, scr)
        type_in_search(kind, scr, "Request 999")
        scr.still(1.0)
        scr.drain()
        k = scr.key("9")
        first = scr.first_update_after(k, 30)
        m["search_first_ms"] = ms(first)
        m["search_ms"] = ms(scr.settle(k, quiet=0.3, drawn=None if first is None else k + first))
        shot(scr, f"{kind}-search")
        scr.key("Escape")
        scr.still(0.5)

        pick(kind, scr, "Big")
        # Ctrl+L first: Insomnia takes Ctrl+Enter only with the cursor in the request, so both apps send from the URL.
        shortcut(kind, scr, "ctrl+l")
        scr.still(0.5)
        before = app.memory()
        k = scr.key("ctrl+Return")
        if kind == "insomnia-rs":
            m["big_response_ms"] = ms(scr.settle_after(k, lambda: rs_sending(scr), quiet=2.0, timeout=600))
        else:
            # Insomnia animates a spinner while the request is on its way, so the screen settles only once it has
            # shown the result. For a body over 5 MB the result is a notice that the body is hidden, with a "Show
            # Anyway" button, which is timed separately.
            m["big_response_ms"] = ms(scr.settle(k, quiet=2.0, timeout=600))
            if ins_wait_text("200 OK", timeout=60) is None:
                log("no response shown")
                m["big_response_ms"] = None
            m["big_response_hidden"] = js("document.body.innerText.includes('hidden for performance')") == "true"
            if not m["big_response_hidden"]:
                # Its notice can come a moment after the screen first goes still.
                m["big_response_hidden"] = ins_wait_text("hidden for performance", timeout=30) is not None
            if m["big_response_hidden"]:
                k = ins_press("Show Anyway", scr, app)
                m["big_response_show_anyway_ms"] = ms(scr.settle(k, quiet=2.0, timeout=900)) if k else None
        m["big_response_memory_mb"] = app.memory()
        m["big_response_memory_added_mb"] = m["big_response_memory_mb"] - before
        shot(scr, f"{kind}-big")

        pick(kind, scr, "Small")
        keys = [x for x in typing(kind, scr) if x is not None]
        m["keypress_ms"] = sorted(keys)[len(keys) // 2] if keys else None
        m["keypress_worst_ms"] = max(keys) if keys else None
        m["keypress_samples"] = len(keys)
        log("run", m)
        return m
    finally:
        app.stop()
        shutil.rmtree(home, ignore_errors=True)


def long_session(kind, exe, sends=500):
    """Send a small request `sends` times in one session; memory every 100 sends and the median time per send."""
    home = tempfile.mkdtemp(prefix=f"long-{kind}-")
    app = App(kind, exe, home)
    scr = xdrive.Screen(DISPLAY)
    try:
        app.start()
        scr.still(1.0)
        do_import(kind, app, scr, "e0.json", 2)
        point(scr, *window_center(app))
        if kind == "insomnia-rs":
            scr.click(*RS["card"])
            scr.still(1.0)
        pick(kind, scr, "Small")
        shortcut(kind, scr, "ctrl+l")  # leaves focus in the URL bar, where Ctrl+Enter sends in both apps
        scr.still(0.5)
        memory = [app.memory()]
        times = []
        for i in range(1, sends + 1):
            t = scr.key("ctrl+Return")
            times.append(ms(scr.settle(t, quiet=0.15, timeout=30)))
            if i % 100 == 0:
                memory.append(app.memory())
                log("sends", i, memory[-1])
        ok = sorted(x for x in times if x is not None)
        return {
            "memory_every_100_mb": memory,
            "send_settled_median_ms": ok[len(ok) // 2] if ok else None,
            "sends_seen": len(ok),
            "sends": sends,
        }
    finally:
        app.stop()
        shutil.rmtree(home, ignore_errors=True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--app", choices=["insomnia-rs", "insomnia"], required=True)
    ap.add_argument("--exe", required=True)
    ap.add_argument("--runs", type=int, default=5)
    ap.add_argument("--sends", type=int, default=500)
    ap.add_argument("--skip-long", action="store_true")
    ap.add_argument("--imports-only", action="store_true")
    ap.add_argument("--seed", help="a home folder with the 10,000 requests already imported; skips the imports")
    args = ap.parse_args()
    write_files()
    srv = serve()
    xvfb = subprocess.Popen(
        ["Xvfb", DISPLAY, "-screen", "0", "1920x1080x24", "-nolisten", "tcp"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    time.sleep(1.5)
    try:
        seed = args.seed
        if seed is None:
            seed = os.path.join(tempfile.mkdtemp(prefix="seed-"), "home")
            print(json.dumps({"app": args.app, "imports": import_runs(args.app, args.exe, args.runs, seed, not args.imports_only)}), flush=True)
            if args.imports_only:
                return
        for _ in range(args.runs):
            print(json.dumps({"app": args.app, "run": one_run(args.app, args.exe, seed)}), flush=True)
        if not args.skip_long:
            print(json.dumps({"app": args.app, "long": long_session(args.app, args.exe, args.sends)}), flush=True)
    finally:
        srv.shutdown()
        xvfb.terminate()
        xvfb.wait()
        shutil.rmtree(SERVE_DIR, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
