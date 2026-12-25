"""Drive an app on an X display from outside and watch what it draws.

Keys are sent with the XTEST extension, as a keyboard would send them. Screen updates are watched with the DAMAGE
extension on the root window: the X server reports every area an app draws, with no help from the app. Used by
bench/compare.py for both insomnia-rs and Insomnia.
"""

import os
import subprocess
import time

from Xlib import X, XK, display
from Xlib.ext import damage, xtest

MODIFIERS = {"ctrl": "Control_L", "shift": "Shift_L", "alt": "Alt_L", "super": "Super_L"}
NAMED = {"enter": "Return", "esc": "Escape", "tab": "Tab", "space": "space", "backspace": "BackSpace"}


class Screen:
    def __init__(self, name):
        self.name = name
        self.d = display.Display(name)
        self.root = self.d.screen().root
        self.d.damage_query_version()
        self.damage = self.root.damage_create(damage.DamageReportRawRectangles)
        self.d.sync()
        self.drain()

    def drain(self):
        """Forget the updates seen so far; returns the time of the last one, or None."""
        last = None
        self.d.sync()
        while self.d.pending_events():
            self.d.next_event()
            last = time.monotonic()
        return last

    def _code(self, key):
        name = NAMED.get(key, key)
        sym = XK.string_to_keysym(name)
        if sym == 0 and len(name) == 1:
            sym = ord(name)
        return self.d.keysym_to_keycode(sym)

    def key(self, combo):
        """Press and release a key such as "ctrl+p", "enter" or "a". Returns the time the release was sent."""
        parts = combo.split("+")
        mods = [self._code(MODIFIERS[m]) for m in parts[:-1]]
        key = parts[-1]
        shift = len(key) == 1 and key.isupper()
        code = self._code(key.lower() if shift else key)
        if shift:
            mods.append(self._code("Shift_L"))
        for m in mods:
            xtest.fake_input(self.d, X.KeyPress, m)
        xtest.fake_input(self.d, X.KeyPress, code)
        xtest.fake_input(self.d, X.KeyRelease, code)
        for m in reversed(mods):
            xtest.fake_input(self.d, X.KeyRelease, m)
        self.d.sync()
        return time.monotonic()

    def click(self, x, y):
        """Move the pointer to (x, y) on the screen and click the left button. Returns the time of the release."""
        xtest.fake_input(self.d, X.MotionNotify, x=x, y=y)
        self.d.sync()
        # Let any hover highlight finish drawing, so it is not taken for the click's result.
        self.still(0.3, timeout=10)
        xtest.fake_input(self.d, X.ButtonPress, 1)
        xtest.fake_input(self.d, X.ButtonRelease, 1)
        self.d.sync()
        return time.monotonic()

    def type(self, text, gap=0.02):
        for ch in text:
            self.key({" ": "space"}.get(ch, ch))
            time.sleep(gap)
        return time.monotonic()

    def first_update_after(self, start, timeout=5.0):
        """Seconds from `start` to the first screen update, or None if nothing was drawn in `timeout`.

        An update reported within a millisecond of `start` was already on its way (no app reads a key, lays out
        and draws that fast), usually a blinking cursor, so it is skipped."""
        end = start + timeout
        while time.monotonic() < end:
            if self.d.pending_events():
                self.d.next_event()
                if time.monotonic() - start < 0.001:
                    continue
                return time.monotonic() - start
            time.sleep(0.0005)
        return None

    def settle(self, start, quiet=0.5, timeout=120.0, drawn=None):
        """Seconds from `start` to the last screen update before the screen stays still for `quiet` seconds.

        The quiet period only starts counting once the app has drawn something, because an app that is busy
        working out the result draws nothing until it is done. A blinking text cursor redraws the window at a steady
        pace for as long as a text field has focus (about twice a second, slower when each frame is slow), so three
        gaps in a row of at least 0.25 seconds that differ by less than 0.1 seconds are taken as the cursor, and the
        result is the last update before them.
        Returns None when nothing is drawn, or the screen never settles, within `timeout`. `drawn` is the time of
        an update already seen."""
        seen = [drawn] if drawn is not None else []
        end = start + timeout
        while time.monotonic() < end:
            if self.d.pending_events():
                self.d.next_event()
                seen.append(time.monotonic())
                gaps = [b - a for a, b in zip(seen[-4:], seen[-3:])]
                if len(gaps) == 3 and min(gaps) >= 0.25 and max(gaps) - min(gaps) < 0.1:
                    return seen[-4] - start
                continue
            if seen and time.monotonic() - seen[-1] >= quiet:
                return seen[-1] - start
            time.sleep(0.001)
        return None

    def still(self, quiet=0.5, timeout=60.0):
        """Wait until the screen has not changed for `quiet` seconds, or changes only at a blinking cursor's pace
        (see settle), or `timeout` passes."""
        seen = [time.monotonic()]
        end = seen[0] + timeout
        while time.monotonic() < end:
            if self.d.pending_events():
                self.d.next_event()
                seen.append(time.monotonic())
                gaps = [b - a for a, b in zip(seen[-4:], seen[-3:])]
                if len(gaps) == 3 and min(gaps) >= 0.25 and max(gaps) - min(gaps) < 0.1:
                    return
            elif time.monotonic() - seen[-1] >= quiet:
                return
            else:
                time.sleep(0.001)

    def pixels(self, region):
        """The raw pixels of (x, y, width, height) on the screen."""
        x, y, w, h = region
        return self.root.get_image(x, y, w, h, X.ZPixmap, 0xFFFFFFFF).data

    def color(self, x, y):
        """The (red, green, blue) of one pixel on the screen."""
        b = self.root.get_image(x, y, 1, 1, X.ZPixmap, 0xFFFFFFFF).data
        return b[2], b[1], b[0]

    def settle_after(self, start, busy, quiet=2.0, timeout=600.0):
        """Seconds from `start` to the end of work that shows a busy sign while it runs (such as a Cancel button in
        place of Send): wait for `busy()` to become true, then for it to become false, then for the screen to
        settle as in settle(). For work that may draw nothing while it runs, so a quiet screen alone does not mean
        it is done. Returns None if the busy sign never shows or the work never ends within `timeout`."""
        end = start + timeout
        shown = False
        while time.monotonic() < end:
            if self.d.pending_events():
                self.drain()
            now = time.monotonic()
            b = busy()
            if b:
                shown = True
            elif shown:
                return self.settle(start, quiet=quiet, timeout=end - start, drawn=now)
            time.sleep(0.005)
        return None

    def shot(self, path):
        subprocess.run(["import", "-display", self.name, "-window", "root", path], check=True)


def pss_mb(pid):
    """Proportional memory of a process and all its descendants, in MiB."""
    children = {}
    for e in os.listdir("/proc"):
        if e.isdigit():
            try:
                with open(f"/proc/{e}/stat") as f:
                    children.setdefault(int(f.read().rsplit(")", 1)[1].split()[1]), []).append(int(e))
            except OSError:
                pass
    total, stack = 0, [pid]
    while stack:
        p = stack.pop()
        stack.extend(children.get(p, []))
        try:
            with open(f"/proc/{p}/smaps_rollup") as f:
                total += next(int(l.split()[1]) for l in f if l.startswith("Pss:"))
        except (OSError, StopIteration):
            pass
    return total / 1024
