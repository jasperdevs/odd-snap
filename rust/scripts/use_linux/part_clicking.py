"""Anything, in any order, for minutes: clicks, drags, keys, commands and the icon. Each on a machine of its own, every time with other dice."""
import random
from collections import Counter

from base import *

# Like the ones of Windows. Nothing here ends OddSnap, uploads or installs.
WORDS = ("capture", "fullscreen", "window", "last", "copy", "text", "color", "scan", "scroll", "gif", "pin", "toolbar", "recent", "history", "paste", "pin-copied", "settings")
def what_stays(process):
    """The large parts of its memory, by size. A picture has one of its own, so the size says which picture it is."""
    parts, name, size = [], "", 0
    for line in Path(f"/proc/{process}/smaps").read_text().splitlines():
        words = line.split()
        if "-" in words[0] and not words[0].endswith(":"):
            name = " ".join(words[5:]) or "own"
        elif words[0] == "Size:":
            size = int(words[1])
        elif words[0] == "Rss:" and int(words[1]) > 1024:
            parts.append((name, size, int(words[1])))
    count = Counter((name, size) for name, size, _ in parts)
    used = {one: sum(rss for name, size, rss in parts if (name, size) == one) for one in count}
    return "; ".join(f"{count[one]} x {one[1]} KB {one[0][-40:]} ({used[one] >> 10} MB used)" for one in sorted(count, key=lambda one: -used[one])[:25])


def why_it_stays(t):
    """Whether OddSnap was not asked to give memory back, or gives none, or the C library keeps what is free."""
    process = t.app.process.pid
    now = lambda: f"{t.app.memory()[0] >> 20} MB"
    print(f"      Fast capture: {t.app.settings().get('FastCapture')}", flush=True)
    t.app.capture()
    keys("esc", "esc")
    time.sleep(40)
    print(f"      after one more capture and 40 s: {now()}", flush=True)
    # What is free in the C library, as it says itself, and what is left when it has to let go of it.
    for what in ("(void)malloc_stats()", "(int)malloc_trim(0)"):
        told = subprocess.run(["sudo", "-n", "gdb", "-p", str(process), "-batch", "-ex", f"call {what}"], capture_output=True, text=True, timeout=120)
        print(f"      {what}: {told.returncode} {told.stdout[-300:]} {told.stderr[-300:]}; {now()}", flush=True)
    print("      " + what_stays(process), flush=True)
    print(t.app.output.read_text(errors="replace")[-1500:], flush=True)


KEYS = ("esc", "enter", "tab", "space", "delete", "left", "down", "a", "r", "t", "x", "n", "ctrl+z", "ctrl+y", "ctrl+c", "ctrl+v", "ctrl+a", "ctrl+s", "ctrl+d", "shift+tab", "home")
KINDS = ("button", "toggle button", "switch", "check box", "list item", "menu item", "combo box", "tab", "page tab", "radio button")
NOT = "install|download|upload|web|site|open in|share|print|uninstall|quit|lens|browse|folder|system|update"


def where_it_is(t):
    """What every thread does, for a program that stands still."""
    done = subprocess.run(["sudo", "gdb", "-p", str(t.app.process.pid), "-batch", "-ex", "thread apply all bt 30"], capture_output=True, text=True, timeout=120)
    (t.out / f"it-stands-still-{int(time.time())}.txt").write_text(done.stdout, encoding="utf-8")


def ended(t):
    return t.app.how_it_ended()


def clicks_anything(t, seed, seconds):
    print("      seed", seed, flush=True)
    dice, done, end = random.Random(seed), [], time.time() + seconds
    pages, before = [], t.app.memory()
    behind = lambda: any(window.title == "Page" for window in windows_of())
    try:
        while time.time() < end:
            if len(done) % 5 == 0 and not behind():
                # Without it a click is one on the desktop, and its menu can end the whole session.
                pages.append(Page("pattern"))
            what = dice.choice(("word", "click", "click", "drag", "drag", "key", "key", "key", "part", "part", "right", "wheel", "icon"))
            how = None
            if what == "word":
                how = dice.choice(WORDS)
                t.app.run(how, wait_for=False)
            elif what == "part":
                try:
                    parts = [part for part in t.app.parts() if part.name and part.kind in KINDS and part.is_shown and not re.search(NOT, part.name, re.I)]
                    if parts:
                        part = dice.choice(parts)
                        how = f"{part.kind} {part.name}"
                        part.click()
                except (Fail, GLib.Error):
                    # It went away meanwhile.
                    pass
            elif what in ("click", "right"):
                how = dice.randrange(W), dice.randrange(30, H)
                click(*how, button="left" if what == "click" else "right", times=dice.choice((1, 1, 2)))
            elif what == "drag":
                how = dice.randrange(W), dice.randrange(30, H), dice.randrange(W), dice.randrange(30, H)
                drag(*how, steps=5)
            elif what == "key":
                how = dice.choice(KEYS)
                keys(how, pause=0.02)
            elif what == "wheel":
                how = dice.randrange(-5, 6)
                wheel(how)
            else:
                how = dice.choice(("left", "middle", "right"))
                try:
                    t.app.tray_click(how)
                except GLib.Error:
                    # Too busy to answer at once. Whether it still does is asked below.
                    pass
            done.append(f"{what} {how}")
            time.sleep(dice.choice((0, 0.05, 0.2, 0.5)))
            if not t.app.is_running():
                raise Fail(f"{ended(t)} after {done[-25:]}")
            if len(done) % 15 == 0 and not t.app.answers():
                began = time.time()
                if not wait_or_not(lambda: not t.app.is_running() or t.app.answers(), 25):
                    where_it_is(t)
                    raise Fail(f"it stands still for {time.time() - began:.0f} s after {done[-25:]}")
                print(f"      no answer for {time.time() - began:.0f} s after {done[-4:]}", flush=True)
        print(f"      {len(done)} things done, memory {before[0] >> 20} to {t.app.memory()[0] >> 20} MB, open files {before[1]} to {t.app.memory()[1]}", flush=True)
        let_go()
        keys("esc", "esc", "esc", "esc")
        if not t.app.is_running():
            raise Fail(f"{ended(t)} after {done[-25:]}")
        true("it answers", wait_or_not(t.app.answers, 30))
        if t.app.find_drawn("Stop"):
            t.app.press("Stop")
        # Every editor with changes asks before it closes, so this can take a while.
        for _ in range(25):
            if t.app.calm():
                break
            if not t.app.is_running():
                raise Fail(f"{ended(t)} while everything is closed, after {done[-25:]}")
        else:
            raise Fail(f"these stay open: {[(window.title, window.area) for window in t.app.windows()]}")
        # A preview of a recording can still come.
        time.sleep(12)
        t.app.calm()
        # Memory is given back ten seconds after the last use, at most every twenty, and later while something is written.
        wait_or_not(lambda: t.app.memory()[0] < before[0] + (100 << 20), 60)
        left = t.app.memory()
        print(f"      after everything is closed: memory {left[0] >> 20} MB, open files {left[1]}", flush=True)
        if left[0] > before[0] + (100 << 20):
            print("      " + what_stays(t.app.process.pid), flush=True)
            why_it_stays(t)
        true(f"nothing stays in memory: {before[0] >> 20} MB before, {left[0] >> 20} after", left[0] < before[0] + (300 << 20))
        true(f"files that stay open: {before[1]} before, {left[1]} after", left[1] <= before[1] + 12)
        t.app.quit()
        # With the settings that all this left behind.
        t.app.launch()
        true("no question at the start", not t.app.setup())
        t.app.start()
        if not behind():
            pages.append(Page("pattern"))
        t.page.to_front() if t.page.about else pages[-1].to_front()
        shutil.rmtree(CAPTURES, ignore_errors=True)
        borrowed.still_works(t)
        broken = [line for line in t.new_log().splitlines() if re.search("panic|unexpected:", line)]
        true(f"nothing broke: {broken[:5]}", not broken)
    finally:
        for page in pages:
            page.close()


borrowed = borrow("breaking", [])


def once(n):
    @check(f"clicking and typing anything, {n}", errors=True)
    def _(t):
        clicks_anything(t, int(time.time()) * 10 + n, 780)


for n in range(1, 5):
    once(n)
