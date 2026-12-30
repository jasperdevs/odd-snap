"""Uses OddSnap like a person: with the mouse and the keys, on the real screen. Only for GitHub's machines.

A check does something and looks at what came of it: a picture, a file, the clipboard, a setting. It names the lines of
FEATURES.md that it saw working.
"""
import contextlib
import ctypes
import io
import json
import os
import re
import shutil
import sqlite3
import subprocess
import sys
import time
import traceback
from ctypes import wintypes
from pathlib import Path
from types import SimpleNamespace

import numpy
import win32api
import win32clipboard
import win32con
import win32gui
import win32process
from PIL import Image, ImageGrab

import crash

HERE = Path(__file__).parent
user32, shell32, kernel32 = ctypes.windll.user32, ctypes.windll.shell32, ctypes.windll.kernel32
WORK = Path("C:/use")
CAPTURES = WORK / "captures"
# A copy that is not installed keeps everything beside itself.
DATA = WORK / "program" / "OddSnap"
HISTORY = DATA / "History"
# What every check starts with, unless it asks for something else.
USUAL = {
    "HasCompletedSetup": True, "MuteSounds": True, "WriteDiagnosticLogs": True, "InterfaceLanguage": "en", "ShowNewsAfterUpdate": False,
    "AutoCheckForUpdates": False, "SaveDirectory": str(CAPTURES), "SaveInMonthlyFolders": False, "DisableAnimations": True,
    "FileNameTemplate": "shot", "AutoUploadScreenshots": False, "StartWithWindows": False, "CreateStartMenuShortcut": False, "ToastDurationSeconds": 20,
}
CHECKS = []


class Fail(AssertionError):
    # How the screen was when the last one failed. Checks close their windows on the way out.
    seen = None

    def __init__(self, *all):
        super().__init__(*all)
        try:
            Fail.seen = screen().convert("RGB")
        except Exception:
            Fail.seen = None


def check(name, *covers, settings=None, errors=False, fresh=False):
    """`covers`: how lines of FEATURES.md begin. `errors`: OddSnap may write errors down. `fresh`: starts it again, without
    history and settings of the check before."""
    def add(act):
        CHECKS.append(SimpleNamespace(name=name, covers=covers, settings=settings or {}, errors=errors, fresh=fresh, act=act))
        return act
    return add


def same(what, is_so, wanted):
    if is_so != wanted:
        raise Fail(f"{what}: {is_so!r}, not {wanted!r}")


def true(what, is_so):
    if not is_so:
        raise Fail(f"{what}: {is_so!r}")
    return is_so


def wait(what, find, seconds=6.0, every=0.1):
    """What `find` gives once it is something."""
    end = time.time() + seconds
    while True:
        found = find()
        if found:
            return found
        if time.time() > end:
            raise Fail(f"after {seconds:g} seconds still not: {what}")
        time.sleep(every)


def wait_or_not(find, seconds=6):
    try:
        return wait("it", find, seconds)
    except Fail:
        return None


# The mouse and the keys

KEYS = {
    "ctrl": 0x11, "alt": 0x12, "shift": 0x10, "win": 0x5B, "esc": 0x1B, "enter": 0x0D, "tab": 0x09, "space": 0x20, "delete": 0x2E, "back": 0x08,
    "left": 0x25, "up": 0x26, "right": 0x27, "down": 0x28, "home": 0x24, "end": 0x23, "pageup": 0x21, "pagedown": 0x22, "insert": 0x2D,
    "print": 0x2C, "pause": 0x13, "+": 0xBB, "-": 0xBD, ",": 0xBC, ".": 0xBE, "[": 0xDB, "]": 0xDD, "apps": 0x5D, **{f"f{n}": 0x6F + n for n in range(1, 25)},
}
EXTENDED = {0x2E, 0x25, 0x26, 0x27, 0x28, 0x24, 0x23, 0x21, 0x22, 0x2D, 0x5B, 0x2C, 0x5D}


def code_of(key):
    return KEYS.get(key) or ord(key.upper())


def key_down(key):
    code = code_of(key)
    user32.keybd_event(code, user32.MapVirtualKeyW(code, 0), 1 if code in EXTENDED else 0, 0)


def key_up(key):
    code = code_of(key)
    user32.keybd_event(code, user32.MapVirtualKeyW(code, 0), 2 | (1 if code in EXTENDED else 0), 0)


def keys(*presses, pause=0.08):
    """keys("ctrl+z", "enter")"""
    for press in presses:
        parts = press.split("+") if press != "+" and not press.endswith("++") else [*press[:-2].split("+"), "+"] if press != "+" else ["+"]
        for part in parts:
            key_down(part)
            time.sleep(0.01)
        for part in reversed(parts):
            key_up(part)
            time.sleep(0.01)
        time.sleep(pause)


class KeyInput(ctypes.Structure):
    _fields_ = [("vk", wintypes.WORD), ("scan", wintypes.WORD), ("flags", wintypes.DWORD), ("time", wintypes.DWORD), ("extra", ctypes.c_size_t)]


class Input(ctypes.Structure):
    _fields_ = [("type", wintypes.DWORD), ("key", KeyInput), ("rest", ctypes.c_ubyte * 8)]


def write(text, pause=0.015):
    """Letters of any language."""
    for unit in memoryview(text.encode("utf-16-le")).cast("H"):
        for flags in (4, 6):
            one = Input(type=1, key=KeyInput(0, unit, flags, 0, 0))
            user32.SendInput(1, ctypes.byref(one), ctypes.sizeof(Input))
        time.sleep(pause)


def move(x, y):
    """As a mouse that says itself where it is. The controls of Windows do not hear of a place set with SetCursorPos."""
    # The whole desktop is 65536 wide and high.
    left, top, width, height = (user32.GetSystemMetrics(n) for n in (76, 77, 78, 79))
    to = lambda at, start, size: -(-(int(at) - start) * 65536 // size)
    # With a button held every place counts, so there it goes straight.
    for by in (0,) if win32api.GetAsyncKeyState(1) < 0 or win32api.GetAsyncKeyState(2) < 0 else (3, 0):
        user32.mouse_event(0x1 | 0x4000 | 0x8000, to(max(x - by, left), left, width), to(y, top, height), 0, 0)
        time.sleep(0.015)
    at = wintypes.POINT()
    user32.GetCursorPos(ctypes.byref(at))
    if (at.x, at.y) != (int(x), int(y)):
        user32.SetCursorPos(int(x), int(y))
        time.sleep(0.01)


BUTTONS = {"left": (2, 4), "right": (8, 16), "middle": (32, 64)}


def mouse_down(button="left"):
    user32.mouse_event(BUTTONS[button][0], 0, 0, 0, 0)
    time.sleep(0.04)


def mouse_up(button="left"):
    user32.mouse_event(BUTTONS[button][1], 0, 0, 0, 0)
    time.sleep(0.04)


def click(x, y, button="left", times=1):
    move(x, y)
    for _ in range(times):
        mouse_down(button)
        mouse_up(button)


def drag(x, y, right, bottom, held=(), release=True, steps=12, button="left"):
    move(x, y)
    mouse_down(button)
    for key in held:
        key_down(key)
    for n in range(1, steps + 1):
        move(x + (right - x) * n / steps, y + (bottom - y) * n / steps)
    if release:
        mouse_up(button)
        for key in held:
            key_up(key)


def wheel(clicks):
    """Up is more than 0."""
    for _ in range(abs(clicks)):
        user32.mouse_event(0x800, 0, 0, (120 if clicks > 0 else -120) & 0xFFFFFFFF, 0)
        time.sleep(0.05)


def let_go():
    """So that a check that failed leaves nothing held down."""
    for key in ("ctrl", "alt", "shift", "win"):
        if user32.GetAsyncKeyState(code_of(key)) & 0x8000:
            key_up(key)
    for button, code in (("left", 1), ("right", 2), ("middle", 4)):
        if user32.GetAsyncKeyState(code) & 0x8000:
            mouse_up(button)


# The screen

def screen(area=None):
    """`area`: left, top, right, bottom."""
    return ImageGrab.grab(area, all_screens=True)


def pixels(picture):
    return numpy.asarray(picture.convert("RGB")).astype(int)


def is_like(one, other, by=2):
    one, other = pixels(one), pixels(other)
    return one.shape == other.shape and bool((abs(one - other) <= by).all())


def differs(one, other, by=8):
    """The part of the pixels that is not the same, from 0 to 1."""
    one, other = pixels(one), pixels(other)
    if one.shape != other.shape:
        return 1.0
    return float((abs(one - other).max(axis=-1) > by).mean())


def pattern(area):
    """What the page has at a place of the screen."""
    left, top, right, bottom = area
    y, x = numpy.mgrid[top:bottom, left:right]
    return numpy.stack([x & 255, y & 255, (x >> 8) | (y >> 8) << 3], axis=-1)


def place_of(picture, by=0):
    """Where on the page a capture was taken: left, top, right, bottom. Every pixel has to be right."""
    found = pixels(picture)
    r, g, b = (int(part) for part in found[0, 0])
    left, top = r | (b & 7) << 8, g | (b >> 3) << 8
    area = (left, top, left + picture.width, top + picture.height)
    wrong = (abs(found - pattern(area)) > by).any(axis=-1)
    if wrong.any():
        y, x = numpy.argwhere(wrong)[0]
        raise Fail(f"{int(wrong.sum())} of {wrong.size} pixels are not from the page at {area}; the first at {x}, {y}: {found[y, x]}")
    return area


# The clipboard

def _open_clipboard():
    for _ in range(50):
        try:
            return win32clipboard.OpenClipboard()
        except Exception:
            time.sleep(0.05)
    raise Fail("another program keeps the clipboard")


def clipboard_kinds():
    _open_clipboard()
    try:
        kinds, one = [], 0
        while one := win32clipboard.EnumClipboardFormats(one):
            try:
                kinds.append(win32clipboard.GetClipboardFormatName(one))
            except Exception:
                kinds.append(one)
        return kinds
    finally:
        win32clipboard.CloseClipboard()


def copied_text():
    _open_clipboard()
    try:
        return win32clipboard.GetClipboardData(win32con.CF_UNICODETEXT) if win32clipboard.IsClipboardFormatAvailable(win32con.CF_UNICODETEXT) else None
    finally:
        win32clipboard.CloseClipboard()


def copied_picture():
    for _ in range(20):
        try:
            found = ImageGrab.grabclipboard()
            return found if isinstance(found, Image.Image) else None
        except OSError:
            time.sleep(0.05)
    return None


def copied_files():
    _open_clipboard()
    try:
        return list(win32clipboard.GetClipboardData(win32con.CF_HDROP)) if win32clipboard.IsClipboardFormatAvailable(win32con.CF_HDROP) else []
    finally:
        win32clipboard.CloseClipboard()


def copy(what=None):
    """Text, a picture, or nothing."""
    _open_clipboard()
    try:
        win32clipboard.EmptyClipboard()
        if isinstance(what, str):
            win32clipboard.SetClipboardData(win32con.CF_UNICODETEXT, what)
        elif what is not None:
            file = io.BytesIO()
            what.convert("RGB").save(file, "BMP")
            win32clipboard.SetClipboardData(win32con.CF_DIB, file.getvalue()[14:])
    finally:
        win32clipboard.CloseClipboard()


# Windows

class Part:
    """One part of a window, as a screen reader finds it."""

    def __init__(self, line, window):
        place, self.kind, name, state = (line.split("\t") + ["", "", ""])[:4]
        self.left, self.top, self.right, self.bottom = (int(n) for n in place.split())
        plain = lambda text: re.sub(r"\\(.)", lambda found: {"n": "\n", "t": "\t"}.get(found[1], found[1]), text)
        self.name, self.state, self.window = plain(name), plain(state), window

    @property
    def middle(self):
        return (self.left + self.right) // 2, (self.top + self.bottom) // 2

    @property
    def area(self):
        return self.left, self.top, self.right, self.bottom

    @property
    def is_shown(self):
        return self.right > self.left and self.bottom > self.top

    def has(self, word):
        """on, off, chosen, disabled, keyboard, open or closed"""
        return word in self.state.split("value=")[0].split(";")

    @property
    def letters(self):
        """What is written on a button. None when it does not tell."""
        found = re.search(r"(?:^|;)text=([^;]*)", self.state.split("value=")[0])
        return found[1] if found else None

    @property
    def value(self):
        return self.state.split("value=", 1)[1] if "value=" in self.state else None

    @property
    def number(self):
        found = re.search(r"number=([-\d.]+)", self.state)
        return float(found[1]) if found else None

    def click(self, button="left", times=1):
        click(*self.middle, button, times)

    def __repr__(self):
        return f"{self.kind} {self.name!r} {self.area} {self.state}"


class Window(SimpleNamespace):
    @property
    def size(self):
        return self.area[2] - self.area[0], self.area[3] - self.area[1]

    @property
    def middle(self):
        return (self.area[0] + self.area[2]) // 2, (self.area[1] + self.area[3]) // 2


def windows_of(process=None):
    found = []

    def one(handle, _):
        if win32gui.IsWindowVisible(handle) and (process is None or win32process.GetWindowThreadProcessId(handle)[1] == process):
            area = win32gui.GetWindowRect(handle)
            if area[2] > area[0] and area[3] > area[1]:
                found.append(Window(handle=handle, title=win32gui.GetWindowText(handle), kind=win32gui.GetClassName(handle), area=area))
        return True

    win32gui.EnumWindows(one, None)
    return found


def front():
    return win32gui.GetForegroundWindow()


def monitor():
    return user32.GetSystemMetrics(0), user32.GetSystemMetrics(1)


def work_area():
    """Without the taskbar: left, top, right, bottom."""
    return win32api.GetMonitorInfo(win32api.MonitorFromPoint((0, 0)))["Work"]


# The page behind

class Page:
    def __init__(self, kind):
        WORK.mkdir(exist_ok=True)
        self.log = WORK / f"{kind}-{time.time_ns()}.jsonl"
        self.process = subprocess.Popen([sys.executable, str(HERE / "page.py"), kind, str(self.log)])
        wait(f"the {kind} page", lambda: any(event["what"] == "ready" for event in self.heard()), 30)
        self.title = {"pattern": "Page", "long": "Long page", "notes": "Notes"}[kind]
        time.sleep(0.5)

    @property
    def window(self):
        return win32gui.FindWindow(None, self.title)

    def heard(self, since=0.0, what=None):
        if not self.log.exists():
            return []
        events = [json.loads(line) for line in self.log.read_text(encoding="utf-8").splitlines() if line.endswith("}")]
        return [event for event in events if event["time"] >= since and what in (None, event["what"])]

    def text(self):
        return Path(f"{self.log}.txt").read_text(encoding="utf-8")

    def to_front(self):
        if front() != self.window:
            # Windows only lets the program in front give that away, or one that was just used.
            user32.keybd_event(0x87, 0, 0, 0)
            user32.keybd_event(0x87, 0, 2, 0)
            user32.SetForegroundWindow(self.window)
            time.sleep(0.2)

    def close(self):
        self.process.kill()
        self.process.wait()


# The app

class App:
    def __init__(self, program, names):
        self.program, self.names, self.process, self.wanted = str(program), str(names), None, None
        crash.listen()

    # Starting and ending

    def start(self, settings=None, arguments=(), is_new=False):
        self.stop()
        if is_new:
            for folder in (DATA, HISTORY):
                shutil.rmtree(folder, ignore_errors=True)
        DATA.mkdir(parents=True, exist_ok=True)
        file = DATA / "settings.json"
        # Nothing stays of the check before this one.
        self.wanted = settings or {}
        file.write_text(json.dumps(USUAL | self.wanted), encoding="utf-8")
        self.launch(*arguments)

    def launch(self, *arguments):
        starts = self.log().count("perf.startup")
        self.process = subprocess.Popen([self.program, *arguments], env=os.environ | {"ODDSNAP_IN_PICTURES": "1"})
        wait("the icon by the clock", self.tray_window, 20)
        wait("it answers", self.answers, 20)
        time.sleep(0.7)
        # On a slow computer it has no shortcuts yet. Not everywhere it writes this down.
        wait_or_not(lambda: self.log().count("perf.startup") > starts, 2)

    def restart(self):
        """As it is after signing in again. Its own way out, so that everything is written."""
        self.quit()
        self.launch()

    def quit(self):
        if self.is_running():
            self.tray("Quit")
            self.wait_end()

    def wait_end(self, seconds=15):
        try:
            return self.process.wait(seconds)
        except subprocess.TimeoutExpired:
            raise Fail(f"it still runs after {seconds} seconds, its icon is {'there' if self.tray_window() else 'gone'}, windows: {self.windows()}") from None

    def stop(self):
        if self.is_running():
            self.process.kill()
            self.process.wait()
            time.sleep(0.3)

    def is_running(self):
        return self.process is not None and self.process.poll() is None

    def how_it_ended(self):
        """0 is its own way out. What Windows wrote down says where it broke."""
        code = self.process.poll() if self.process else None
        if not code:
            return f"it ended with {code}"
        for _ in range(20):
            time.sleep(1)
            if crash.newest():
                break
        asked = "*[System[Provider[@Name='Application Error' or @Name='Windows Error Reporting' or @Name='Application Hang'] and TimeCreated[timediff(@SystemTime) <= 60000]]]"
        said = subprocess.run(["wevtutil", "qe", "Application", f"/q:{asked}", "/f:text", "/rd:true", "/c:3"], capture_output=True, text=True, errors="replace").stdout
        said = f"it broke with {code & 0xFFFFFFFF:08X}: {' '.join(said.split())[:1500]}"
        file = crash.newest()
        if file:
            time.sleep(2)  # it can still be written
            try:
                said += "\n" + crash.read(file) + "\n"
            except Exception as why:
                said += f" and {file} could not be read: {why!r}"
            file.unlink(missing_ok=True)
        return said

    def run(self, *arguments, wait_for=True):
        """A command, as from a terminal."""
        started = subprocess.Popen([self.program, *arguments])
        if wait_for:
            started.wait(15)
        time.sleep(0.3)

    def answers(self):
        answer = ctypes.c_size_t()
        return all(user32.SendMessageTimeoutW(window.handle, 0, 0, 0, 2, 3000, ctypes.byref(answer)) for window in self.windows()) if self.is_running() else False

    # What it wrote

    def settings(self):
        for _ in range(20):
            try:
                return json.loads((DATA / "settings.json").read_text(encoding="utf-8-sig"))
            except PermissionError:
                # It is written just now.
                time.sleep(0.05)
        return json.loads((DATA / "settings.json").read_text(encoding="utf-8-sig"))

    def what_it_does(self):
        """For when something is wrong that a picture does not show."""
        process = kernel32.OpenProcess(0x400, False, self.process.pid)
        counts = [user32.GetGuiResources(process, kind) for kind in (0, 1, 2, 4)]
        kernel32.CloseHandle(process)
        others = [(window.title, window.kind) for window in windows_of() if window.kind in ("OperationStatusWindow", "#32770")]
        return f"things of GDI and USER now and at most: {counts}; dialogs: {others}; its windows: {self.windows()}; {crash.now(self.process.pid)}"

    def log(self):
        return "".join(file.read_text(encoding="utf-8", errors="replace") for file in sorted((DATA / "logs").glob("*.log")))

    def history(self, table="history_entries"):
        file = HISTORY / "history.db"
        if not file.exists():
            return []
        # Leaving "with" does not close it, and then nobody can delete the file.
        base = sqlite3.connect(f"file:{file}?mode=ro", uri=True, timeout=5)
        try:
            base.row_factory = sqlite3.Row
            return [dict(row) for row in base.execute(f"select * from {table}")]
        finally:
            base.close()

    def memory(self):
        """Private bytes, handles, objects for drawing and windows."""
        handle = kernel32.OpenProcess(0x1410, False, self.process.pid)
        counters = win32process.GetProcessMemoryInfo(handle)
        count = wintypes.DWORD()
        kernel32.GetProcessHandleCount(handle, ctypes.byref(count))
        found = counters["PagefileUsage"], count.value, user32.GetGuiResources(handle, 0), user32.GetGuiResources(handle, 1)
        kernel32.CloseHandle(handle)
        return found

    # Its windows

    def windows(self, title=None):
        found = windows_of(self.process.pid) if self.process else []
        # What is drawn by hand has no title, only a name for screen readers.
        name = lambda window: window.title or ("OddSnap" if window.kind == "OddSnapSurface" else "")
        return [window for window in found if title is None or name(window) == title]

    def window(self, title, seconds=6.0):
        return wait(f"a window {title!r}", lambda: self.windows(title), seconds)[0]

    def no_window(self, title, seconds=6.0):
        wait(f"no window {title!r}", lambda: not self.windows(title), seconds)

    def parts(self, window=None):
        """`window`: only of windows with this title."""
        output = subprocess.run([self.names, str(self.process.pid), "--state"], capture_output=True, timeout=40).stdout.decode("utf-8", "replace")
        found, title = [], ""
        for line in output.splitlines():
            if line.startswith("window\t"):
                title = line.split("\t", 1)[1]
            elif re.match(r"-?\d+ -?\d+ -?\d+ -?\d+\t", line):
                found.append(Part(line, title))
        # A list that is open is part of its window and a window of its own.
        once = {(part.name, part.kind, part.left, part.top, part.right, part.bottom, part.window): part for part in reversed(found)}
        return [part for part in reversed(once.values()) if window in (None, part.window)]

    def find(self, *names, window=None, kind=None):
        """The first part that has one of these names, with a shortcut behind it or not. None when it is not there."""
        is_it = lambda part: any(part.name == name or part.name.startswith((f"{name} (", f"{name}  (", f"{name},")) for name in names)
        return next((part for part in self.parts(window) if part.is_shown and is_it(part) and kind in (None, part.kind)), None)

    def part(self, *names, window=None, kind=None, seconds=6.0):
        return wait(f"a part {' or '.join(names)}", lambda: self.find(*names, window=window, kind=kind), seconds)

    def press(self, *names, window=None, kind=None, seconds=6.0):
        """Clicks it with the mouse."""
        part = self.part(*names, window=window, kind=kind, seconds=seconds)
        part.click()
        time.sleep(0.25)
        return part

    def text(self, window=None):
        """Everything that it says."""
        return "\n".join(part.name + (f" = {part.value}" if part.value else "") for part in self.parts(window))

    # The capture screen

    def overlay(self):
        w, h = monitor()
        return next((window for window in self.windows("OddSnap") if window.size[0] >= w and window.size[1] >= h), None)

    def capture(self, *how):
        """Opens the capture screen. Without `how` with the shortcut."""
        if how:
            self.run(*how)
        else:
            keys("alt+shift+s")
        try:
            wait("the capture screen", self.overlay)
        except Fail as fail:
            state = f"it {'runs' if self.is_running() else 'has ended'} and {'answers' if self.answers() else 'does not answer'}, windows: {self.windows()}"
            keys("alt+shift+s")
            raise Fail(f"{fail}; {state}; with the shortcut again it {'opens' if wait_or_not(self.overlay, 6) else 'does not open'}") from None
        time.sleep(0.25)

    def no_overlay(self, seconds=5.0):
        wait("the capture screen is gone", lambda: not self.overlay(), seconds)

    # Messages and previews

    def messages(self):
        """Title and text of each, also of a preview that has them, like that of a recording."""
        cards = []
        for part in self.parts("OddSnap"):
            if part.kind == "tool bar":
                cards.append([])
            elif cards:
                cards[-1].append(part)
        said = [[part.name for part in card if part.kind == "text"] for card in cards if any(part.name in ("Close notification", "Close preview") for part in card)]
        return [(texts[0], texts[1] if len(texts) > 1 else "") for texts in said if texts]

    def message(self, title, seconds=8.0):
        """The text below this title."""
        return wait(f"the message {title!r}", lambda: next(((text or " ") for one, text in self.messages() if one == title), None), seconds)

    def preview(self, seconds=8.0):
        """The newest preview of a capture."""
        return self.part("Toast preview image", seconds=seconds)

    # The icon by the clock

    def tray_window(self):
        found = []

        def one(handle, _):
            if win32gui.GetClassName(handle) == "OddSnapRustTray" and self.process and win32process.GetWindowThreadProcessId(handle)[1] == self.process.pid:
                found.append(handle)
            return True

        win32gui.EnumWindows(one, None)
        return found[0] if found else None

    def tray_place(self):
        if not self.is_running():
            raise Fail(f"there is no icon, {self.how_it_ended()}")
        class Which(ctypes.Structure):
            _fields_ = [("size", wintypes.DWORD), ("window", wintypes.HWND), ("id", wintypes.UINT), ("guid", ctypes.c_ubyte * 16)]

        which, place = Which(window=self.tray_window(), id=1), wintypes.RECT()
        which.size = ctypes.sizeof(Which)
        if shell32.Shell_NotifyIconGetRect(ctypes.byref(which), ctypes.byref(place)):
            raise Fail("Windows does not show the icon")
        return place.left, place.top, place.right, place.bottom

    def tray_click(self, button="left", times=1):
        left, top, right, bottom = self.tray_place()
        click((left + right) // 2, (top + bottom) // 2, button, times)
        time.sleep(0.4)

    def menu(self):
        """The windows of an open menu, from the first."""
        return [window for window in self.windows() if window.kind == "#32768"]

    def rows(self):
        """The rows of the open menu: name, place, whether it can be chosen."""
        found = []
        user32.SendMessageTimeoutW.restype = ctypes.c_size_t
        for window in self.menu():
            menu = ctypes.c_size_t()
            user32.SendMessageTimeoutW(window.handle, 0x1E1, 0, 0, 2, 2000, ctypes.byref(menu))
            for part in self.parts():
                if part.kind == "menu item" and part.is_shown and window.area[0] <= part.middle[0] < window.area[2] and window.area[1] <= part.middle[1] < window.area[3]:
                    found.append(part)
            break
        return found

    def open_tray(self):
        self.tray_click("right")
        wait("the menu of the icon", self.menu)
        time.sleep(0.2)
        return self.rows()

    def tray(self, name):
        """Chooses a row of the menu of the icon."""
        rows = self.open_tray()
        self.choose(name, rows)

    def choose(self, name, rows=None):
        rows = rows or wait("a menu", self.rows)
        row = next((row for row in rows if row.name.split("\t")[0] == name or row.name.startswith((f"{name} (", f"{name},"))), None)
        if row is None:
            raise Fail(f"the menu has no {name!r}: {[row.name for row in rows]}")
        row.click()
        time.sleep(0.4)

    # Back to nothing

    def calm(self):
        """Closes everything that is open. False when it does not go away."""
        for _ in range(4):
            if self.menu() or self.overlay():
                keys("esc")
                time.sleep(0.2)
        for _ in range(3):
            open_now = [window for window in self.windows() if window.kind != "#32768"]
            if not open_now:
                return True
            for window in open_now:
                win32gui.PostMessage(window.handle, win32con.WM_CLOSE, 0, 0)
            time.sleep(0.5)
            question = self.find("Discard", "Don't save", kind="button") if self.windows() else None
            if question:
                question.click()
                time.sleep(0.4)
        return not self.windows()


class Tools(SimpleNamespace):
    """What a check gets: `app`, `page`, and what happened since it began."""

    def snap(self, name):
        """One more picture of the screen, to look at later."""
        screen().convert("RGB").save(self.out / f"{self.number:03}-{name}.jpg", quality=80)

    def files(self, ending="*"):
        """New files in the folder for captures, from the oldest."""
        found = []
        for file in CAPTURES.rglob(f"*.{ending}") if CAPTURES.exists() else []:
            # Not what is still being written: it gets its name when it is ready.
            if file.suffix == ".tmp" or file.stem.endswith("_finished"):
                continue
            try:
                if file.is_file():
                    found.append((file.stat().st_mtime_ns, file))
            except OSError:
                continue
        return [file for _, file in sorted(found)]

    def file(self, ending="*", count=1, seconds=8.0):
        """The newest of this many new files, once it is complete."""
        def complete():
            files = self.files(ending)
            if len(files) < count:
                return None
            try:
                size = files[-1].stat().st_size
                time.sleep(0.15)
                return files[-1] if size and files[-1].stat().st_size == size else None
            except OSError:
                return None

        return wait(f"{count} files *.{ending} in the folder for captures", complete, seconds)

    def picture(self, ending="png", count=1, seconds=8.0):
        with Image.open(self.file(ending, count, seconds)) as picture:
            picture.load()
            return picture

    def new_log(self):
        return self.app.log()[self.log_start:]


@contextlib.contextmanager
def explorer_asks(t, name, begins, own=()):
    """The desktop has a file with this name already, and `begins` drags the new one to it. `own`: windows that stay as they are."""
    from win32com.shell import shell, shellcon
    there = Path(shell.SHGetKnownFolderPath(shellcon.FOLDERID_Desktop)) / name
    there.write_bytes(b"the older one")
    asks = lambda: next((one for one in windows_of() if one.kind == "OperationStatusWindow"), None)
    try:
        # Also the one of the machine itself, which lies on the desktop.
        for one in windows_of():
            if one.handle not in own and one.title and one.kind not in ("Progman", "WorkerW", "Shell_TrayWnd"):
                win32gui.ShowWindow(one.handle, win32con.SW_MINIMIZE)
        time.sleep(1.5)
        begins()
        try:
            wait("Explorer asks", asks, 15)
        except Fail:
            t.snap("nothing-asks")
            raise Fail(f"nothing asks; the file is {there.read_bytes()[:20]}, windows: {[(one.title, one.kind) for one in windows_of()]}") from None
        time.sleep(0.6)

        def answer(new):
            true("it still asks", asks())
            user32.SetForegroundWindow(asks().handle)
            time.sleep(0.5)
            keys("enter")
            wait("the new one took its place", lambda: there.read_bytes() == new, 10)

        yield answer
    finally:
        for _ in range(3):
            if asks():
                win32gui.PostMessage(asks().handle, win32con.WM_CLOSE, 0, 0)
                time.sleep(0.5)
        there.unlink(missing_ok=True)
        win32gui.ShowWindow(t.page.window, win32con.SW_SHOWMAXIMIZED)
        t.page.to_front()


def settings_open(t, rounds, at_once=1):
    """Opens and closes them. They have to come every time."""
    for n in range(rounds):
        for _ in range(at_once):
            subprocess.Popen([t.app.program, "settings"])
        try:
            window = t.app.window("Settings", 12)
        except Fail as why:
            raise Fail(f"{why}, time {n + 1}; {t.new_log()[-600:]}; {t.app.what_it_does()}") from None
        time.sleep(0.5)
        # Those that came late open it once more.
        for _ in range(5):
            for window in t.app.windows("Settings"):
                win32gui.PostMessage(window.handle, win32con.WM_CLOSE, 0, 0)
            time.sleep(0.3)
        t.app.no_window("Settings")


def promote_icon():
    """Windows keeps new icons behind an arrow."""
    import winreg
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Control Panel\NotifyIconSettings") as all_icons:
            for n in range(winreg.QueryInfoKey(all_icons)[0]):
                with winreg.OpenKey(all_icons, winreg.EnumKey(all_icons, n), 0, winreg.KEY_ALL_ACCESS) as icon:
                    if winreg.QueryValueEx(icon, "ExecutablePath")[0].lower().endswith("oddsnap.exe"):
                        winreg.SetValueEx(icon, "IsPromoted", 0, winreg.REG_DWORD, 1)
    except OSError as why:
        print("the icon may stay behind the arrow:", why)


def covered(covers, lines):
    """The lines of FEATURES.md that begin like this. An error when that is not exactly one."""
    found = []
    for begins in covers:
        hits = [line for line in lines if line.startswith(begins)]
        if len(hits) != 1:
            raise SystemExit(f"{len(hits)} lines of FEATURES.md begin with {begins!r}")
        found += hits
    return found


def features():
    text = (HERE.parents[1] / "FEATURES.md").read_text(encoding="utf-8")
    return [line[6:] for line in text.splitlines() if re.match(r"- \[.\] ", line)]


def run_all(program, names, out, only=None):
    user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    out.mkdir(parents=True, exist_ok=True)
    lines = features()
    for one in CHECKS:
        one.lines = covered(one.covers, lines)
    app = App(program, names)
    app.start(is_new=True)
    promote_icon()
    page = Page("pattern")
    app.start()
    results = []
    for n, one in enumerate(CHECKS):
        if only and only.lower() not in one.name.lower():
            continue
        began, why, Fail.seen = time.time(), None, None
        tools = Tools(app=app, page=page, log_start=0, began=began, out=out, number=n)
        try:
            if one.fresh or one.settings != app.wanted or not app.is_running():
                app.start(one.settings, is_new=one.fresh)
            shutil.rmtree(CAPTURES, ignore_errors=True)
            copy()
            page.to_front()
            tools.log_start = len(app.log())
            tools.began = time.time()
            one.act(tools)
            time.sleep(0.2)
            if app.is_running() and not app.answers():
                raise Fail("OddSnap hangs")
            bad = [line for line in tools.new_log().splitlines() if "unexpected:" in line or "[ERROR]" in line and not one.errors]
            if bad:
                raise Fail("OddSnap wrote down: " + " | ".join(bad))
        except Exception as error:
            why = f"{error}" if isinstance(error, Fail) else traceback.format_exc()
        name = f"{n:03}-{re.sub(r'[^a-z0-9]+', '-', one.name.lower())[:60]}"
        try:
            screen().convert("RGB").save(out / f"{name}.jpg", quality=80)
            if why:
                if Fail.seen:
                    Fail.seen.save(out / f"{name}-then.jpg", quality=80)
                (out / f"{name}.txt").write_text(f"{why}\n\n" + "\n".join(map(repr, app.parts())) + "\n\n" + tools.new_log()[-6000:], encoding="utf-8")
        except Exception as error:
            print("no picture:", error)
        let_go()
        ended = not app.is_running()
        try:
            is_calm = ended or app.calm()
        except Exception:
            is_calm = False
        if not is_calm:
            print(f"  after {one.name}, something stayed open: {[(window.title, window.kind, window.area) for window in app.windows()]}")
            app.stop()
        results.append({"name": one.name, "why": why, "lines": one.lines, "seconds": round(time.time() - began, 1)})
        print(f"{'ok  ' if not why else 'FAIL'} {one.name} ({time.time() - began:.1f} s)" + (f"\n     {why}" if why else ""), flush=True)
        if why:
            print(f"::error::{one.name}: {why.strip().splitlines()[-1]}", flush=True)
    app.stop()
    page.close()
    (out / "results.json").write_text(json.dumps(results, indent=1), encoding="utf-8")
    failed = [one for one in results if one["why"]]
    print(f"{len(results) - len(failed)} of {len(results)} checks are right, with {len({line for one in results if not one['why'] for line in one['lines']})} lines of FEATURES.md.")
    return not failed
