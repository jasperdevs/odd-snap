"""Uses OddSnap on a Mac like a person: with the mouse and the keys, on the real screen. Only for GitHub's machines.

The same idea as ../use/base.py. A check does something and looks at what came of it: a picture, a file, the clipboard,
a setting. It names the lines of FEATURES.md that it saw working. All places are pixels, counted from the left top corner.

macOS asks people before a program may see the screen or press keys. GitHub's machines allow it for what their runner
starts, so OddSnap is started from here and not with "open". `may_look` tries all of it first: when something is not
allowed, every check fails.
"""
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
from contextlib import contextmanager
from pathlib import Path
from types import SimpleNamespace

HERE = Path(__file__).parent
# To count the checks nothing of the desktop is needed.
IS_MAC = sys.platform == "darwin" and "--look" not in sys.argv
if IS_MAC:
    import ApplicationServices as AX
    import numpy
    import Quartz
    from AppKit import NSURL, NSData, NSPasteboard, NSScreen
    from PIL import Image

WORK = Path.home() / "use"
CAPTURES = WORK / "captures"
DATA = Path.home() / "Library/Application Support/OddSnap"
HISTORY = Path.home() / "Pictures/OddSnap History"
# What every check starts with, unless it asks for something else.
USUAL = {
    "HasCompletedSetup": True, "MuteSounds": True, "WriteDiagnosticLogs": True, "InterfaceLanguage": "en", "ShowNewsAfterUpdate": False,
    "AutoCheckForUpdates": False, "SaveDirectory": str(CAPTURES), "SaveInMonthlyFolders": False, "DisableAnimations": True,
    "FileNameTemplate": "shot", "AutoUploadScreenshots": False, "StartWithWindows": False, "ToastDurationSeconds": 10,
}
PAGES = ("General", "Previews", "Tools", "Capture", "Recording", "OCR", "Stickers", "History", "Uploads", "About")
EDITOR = "Edit picture"
FREE = (300, 300, 620, 480)
CHECKS = []
NOT_OURS = "not a problem of OddSnap: "


class Fail(AssertionError):
    pass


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


def stays(what, find, seconds=0.8):
    """Fails as soon as `find` gives nothing."""
    end = time.time() + seconds
    while time.time() < end:
        true(what, find())
        time.sleep(0.1)


# The mouse and the keys

KEYS = {
    "enter": 36, "tab": 48, "space": 49, "back": 51, "esc": 53, "delete": 117, "home": 115, "end": 119, "pageup": 116, "pagedown": 121,
    "left": 123, "right": 124, "down": 125, "up": 126, "f1": 122, "f2": 120, "f3": 99, "f4": 118, "f5": 96, "f6": 97, "f7": 98, "f8": 100,
    "f9": 101, "f10": 109, "f11": 103, "f12": 111, "+": 24,
}
# The number of each letter is where it is in this text.
KEYS |= {letter: n for n, letter in enumerate("asdfhgzxcv|bqweryt123465=97-80]ou[ip|lj'k;\\,/nm.") if letter != "|"}
# Their keys, and the bit that says that they are held.
HELD = {"cmd": (55, 1 << 20), "option": (58, 1 << 19), "ctrl": (59, 1 << 18), "shift": (56, 1 << 17)}
# A keyboard sends these with the bit of the fn key, and the arrows as if they were on the number pad.
ARROWS, FURTHER = {123, 124, 125, 126}, {115, 116, 117, 119, 121, 105, 107, 113, *(KEYS[f"f{n}"] for n in range(1, 13))}
_held = set()
_button = None
_scale = None


def scale():
    """Pixels in a point."""
    global _scale
    if not IS_MAC:
        return 1.0
    _scale = _scale or float(max(screen.backingScaleFactor() for screen in NSScreen.screens()))
    return _scale


def _flags(code=None):
    flags = sum(HELD[key][1] for key in _held)
    return flags | (0xA00000 if code in ARROWS else 0x800000 if code in FURTHER else 0)


def _post(event, code=None):
    Quartz.CGEventSetFlags(event, _flags(code))
    Quartz.CGEventPost(Quartz.kCGHIDEventTap, event)


def _press(key, is_down):
    if key in HELD:
        (_held.add if is_down else _held.discard)(key)
    code = HELD[key][0] if key in HELD else KEYS[key]
    _post(Quartz.CGEventCreateKeyboardEvent(None, code, is_down), code)


def key_down(key):
    _press(key, True)


def key_up(key):
    _press(key, False)


def keys(*presses, pause=0.1):
    """keys("cmd+z", "enter")"""
    for press in presses:
        parts = press.split("+") if press != "+" else ["+"]
        if press.endswith("++"):
            parts = [*press[:-2].split("+"), "+"]
        closes_a_menu = press == "esc" and any(window.level == MENUS for window in windows_of())
        for part in parts:
            key_down(part)
            time.sleep(0.012)
        for part in reversed(parts):
            key_up(part)
            time.sleep(0.012)
        # macOS takes every click of the first 0.2 seconds after a menu for itself, in all programs.
        time.sleep(max(pause, 0.4) if closes_a_menu else pause)


def write(text, pause=0.02):
    """Letters of any language."""
    for letter in text:
        for is_down in (True, False):
            event = Quartz.CGEventCreateKeyboardEvent(None, 0, is_down)
            Quartz.CGEventKeyboardSetUnicodeString(event, len(letter.encode("utf-16-le")) // 2, letter)
            _post(event)
        time.sleep(pause)


# Down, up and dragged, and the number of the button.
BUTTONS = {"left": (1, 2, 6, 0), "right": (3, 4, 7, 1), "middle": (25, 26, 27, 2)}


def _mouse(kind, button, clicks=1):
    event = Quartz.CGEventCreateMouseEvent(None, kind, _mouse.at, button)
    Quartz.CGEventSetIntegerValueField(event, Quartz.kCGMouseEventClickState, clicks)
    _post(event)


_mouse.at = (0.0, 0.0)


def move(x, y):
    _mouse.at = (x / scale(), y / scale())
    if _button:
        _mouse(BUTTONS[_button][2], BUTTONS[_button][3])
    else:
        _mouse(Quartz.kCGEventMouseMoved, 0, 0)
    time.sleep(0.02)


def pointer():
    place = Quartz.CGEventGetLocation(Quartz.CGEventCreate(None))
    return round(place.x * scale()), round(place.y * scale())


def mouse_down(button="left", clicks=1):
    global _button
    _mouse(BUTTONS[button][0], BUTTONS[button][3], clicks)
    _button = button
    time.sleep(0.04)


def mouse_up(button="left", clicks=1):
    global _button
    _button = None
    _mouse(BUTTONS[button][1], BUTTONS[button][3], clicks)
    time.sleep(0.04)


def click(x, y, button="left", times=1):
    move(x, y)
    time.sleep(0.04)
    for n in range(times):
        mouse_down(button, n + 1)
        mouse_up(button, n + 1)


def drag(x, y, right, bottom, held=(), release=True, steps=12):
    move(x, y)
    mouse_down()
    for key in held:
        key_down(key)
    for n in range(1, steps + 1):
        move(x + (right - x) * n / steps, y + (bottom - y) * n / steps)
    time.sleep(0.04)
    if release:
        mouse_up()
        for key in held:
            key_up(key)


def wheel(pixels):
    """Up is more than 0."""
    event = Quartz.CGEventCreateScrollWheelEvent(None, Quartz.kCGScrollEventUnitPixel, 1, int(pixels))
    _post(event)
    time.sleep(0.04)


def let_go():
    """So that a check that failed leaves nothing held down."""
    for key in tuple(_held):
        key_up(key)
    if _button:
        mouse_up(_button)


# The screen

def monitor():
    size = Quartz.CGDisplayBounds(Quartz.CGMainDisplayID()).size
    return round(size.width * scale()), round(size.height * scale())


def from_mac(image):
    """The bytes as they are on the screen, with no color changed."""
    w, h, row = Quartz.CGImageGetWidth(image), Quartz.CGImageGetHeight(image), Quartz.CGImageGetBytesPerRow(image)
    data = bytes(Quartz.CGDataProviderCopyData(Quartz.CGImageGetDataProvider(image)))
    return Image.frombuffer("RGB", (w, h), data, "raw", "BGRX", row, 1).copy()


def screen(area=None):
    """`area`: left, top, right, bottom."""
    take, image = getattr(Quartz, "CGWindowListCreateImage", None), None
    if take:
        image = take(Quartz.CGRectInfinite, Quartz.kCGWindowListOptionOnScreenOnly, 0, Quartz.kCGWindowImageBestResolution)
    if image is not None and Quartz.CGImageGetBitsPerPixel(image) == 32:
        picture = from_mac(image)
    else:
        file = WORK / "screen.png"
        file.unlink(missing_ok=True)
        subprocess.run(["/usr/sbin/screencapture", "-x", "-m", str(file)], capture_output=True, timeout=30)
        if not file.exists():
            raise Fail("macOS does not give this script a picture of the screen")
        with Image.open(file) as found:
            picture = found.convert("RGB")
    if picture.size != monitor():
        raise Fail(f"the picture of the screen is {picture.size}, and the monitor {monitor()}")
    return picture.crop(area) if area else picture


def pixels(picture):
    return numpy.asarray(picture.convert("RGB")).astype(int)


def differs(one, other, by=10):
    """The part of the pixels that is not the same, from 0 to 1."""
    one, other = pixels(one), pixels(other)
    return float((abs(one - other).max(axis=-1) > by).mean()) if one.shape == other.shape else 1.0


def pattern(area):
    """What the page has at a place of the screen. Up to 2048 pixels each way. The third color goes in steps of 4, so that
    it can still be read when a monitor changes it a little."""
    left, top, right, bottom = area
    y, x = numpy.mgrid[top:bottom, left:right]
    return numpy.stack([x & 255, y & 255, ((x >> 8 & 7) | (y >> 8 & 7) << 3) * 4], axis=-1)


def page_at(area):
    return Image.fromarray(pattern(area).astype("uint8"))


def place_of(picture, by=4):
    """Where on the page a capture was taken: left, top, right, bottom. Every pixel has to be right."""
    found = pixels(picture)
    r, g, b = (int(part) for part in found[0, 0])
    b = round(b / 4)
    x, y = r | (b & 7) << 8, g | (b >> 3) << 8
    best = None
    for left in range(max(0, x - by), x + by + 1):
        for top in range(max(0, y - by), y + by + 1):
            off = float(abs(found[:40, :40] - pattern((left, top, left + min(40, picture.width), top + min(40, picture.height)))).mean())
            if best is None or off < best[0]:
                best = off, left, top
    _, left, top = best
    area = (left, top, left + picture.width, top + picture.height)
    wrong = (abs(found - pattern(area)) > by).any(axis=-1)
    if wrong.any():
        y, x = numpy.argwhere(wrong)[0]
        raise Fail(f"{int(wrong.sum())} of {wrong.size} pixels are not from the page at {area}; the first at {x}, {y}: {found[y, x]}")
    return area


def changed(picture, area, by=12):
    """Which pixels of a capture are not the page any more."""
    return abs(pixels(picture) - pattern(area)).max(axis=-1) > by


def hex_at(x, y):
    """The color of the page there, as the screen shows it."""
    r, g, b = screen((x, y, x + 1, y + 1)).getpixel((0, 0))
    return f"{r:02X}{g:02X}{b:02X}"


def is_color(text, wanted):
    """A monitor with colors of its own changes every picture by a step here and there, each time another one."""
    text = (text or "").strip().lstrip("#")
    return bool(re.fullmatch("[0-9A-Fa-f]{6}", text)) and all(abs(one - other) <= 2 for one, other in zip(bytes.fromhex(text), bytes.fromhex(wanted)))


# The clipboard

def board():
    return NSPasteboard.generalPasteboard()


def clipboard_kinds():
    return [str(kind) for kind in board().types() or ()]


def copied_text():
    text = board().stringForType_("public.utf8-plain-text")
    return None if text is None else str(text)


def copied_picture():
    for kind in ("public.png", "public.tiff"):
        data = board().dataForType_(kind)
        if data:
            picture = Image.open(io.BytesIO(bytes(data)))
            picture.load()
            return picture
    return None


def copied_files():
    found = board().readObjectsForClasses_options_([NSURL], {"NSPasteboardURLReadingFileURLsOnlyKey": True}) or ()
    return [str(one.path()) for one in found]


def copy(what=None):
    """Text, a picture, or nothing."""
    board().clearContents()
    if isinstance(what, str):
        board().setString_forType_(what, "public.utf8-plain-text")
    elif what is not None:
        file = io.BytesIO()
        what.save(file, "PNG")
        content = file.getvalue()
        board().setData_forType_(NSData.dataWithBytes_length_(content, len(content)), "public.png")


# Windows, and what a screen reader finds in them

class Window(SimpleNamespace):
    @property
    def size(self):
        return self.area[2] - self.area[0], self.area[3] - self.area[1]

    @property
    def middle(self):
        return (self.area[0] + self.area[2]) // 2, (self.area[1] + self.area[3]) // 2


def _area(x, y, w, h):
    return tuple(round(value * scale()) for value in (x, y, x + w, y + h))


def windows_of(process=None):
    """From the top one down."""
    found = []
    options = Quartz.kCGWindowListOptionOnScreenOnly | Quartz.kCGWindowListExcludeDesktopElements
    for one in Quartz.CGWindowListCopyWindowInfo(options, 0) or ():
        place = one["kCGWindowBounds"]
        if (process is None or one["kCGWindowOwnerPID"] == process) and one.get("kCGWindowAlpha", 1) > 0 and place["Width"] > 1 and place["Height"] > 1:
            found.append(Window(handle=int(one["kCGWindowNumber"]), process=int(one["kCGWindowOwnerPID"]), program=str(one.get("kCGWindowOwnerName", "")),
                                title=str(one.get("kCGWindowName") or ""), level=int(one["kCGWindowLayer"]),
                                area=_area(place["X"], place["Y"], place["Width"], place["Height"])))
    return found


ICONS, MENUS, ABOVE = 25, 101, 102


def ask(element, name):
    error, value = AX.AXUIElementCopyAttributeValue(element, name, None)
    return None if error else value


def frame(element):
    at, size = ask(element, "AXPosition"), ask(element, "AXSize")
    if at is None or size is None:
        return None
    _, at = AX.AXValueGetValue(at, AX.kAXValueCGPointType, None)
    _, size = AX.AXValueGetValue(size, AX.kAXValueCGSizeType, None)
    return _area(at.x, at.y, size.width, size.height)


def front():
    """The program that has the keyboard."""
    found = ask(AX.AXUIElementCreateSystemWide(), "AXFocusedApplication")
    if found is None:
        # Not every program tells who it is. The Dock always knows.
        name = subprocess.run(["lsappinfo", "front"], capture_output=True, text=True).stdout.strip()
        told = subprocess.run(["lsappinfo", "info", "-only", "pid", name], capture_output=True, text=True).stdout if name else ""
        # While a menu is open nobody has it, and then macOS 27 writes something else there.
        number = re.search(r"=\s*(\d+)", told)
        return int(number[1]) if number else None
    error, process = AX.AXUIElementGetPid(found, None)
    return None if error else process


class Part:
    """One part of a window, as a screen reader finds it."""

    def __init__(self, element, window, around):
        self.element, self.window, self.around = element, window, around
        self.kind = str(ask(element, "AXRole") or "")
        # Since macOS 15 a switch is a button of its own kind, with the same value.
        if self.kind == "AXButton" and ask(element, "AXSubrole") == "AXSwitch":
            self.kind = "AXCheckBox"
        self.value = ask(element, "AXValue")
        names = [ask(element, name) for name in ("AXDescription", "AXTitle")]
        if self.kind == "AXStaticText":
            names.append(self.value)
        self.names = [str(name) for name in names if name]
        self.name = self.names[0] if self.names else ""
        self.area = frame(element) or (0, 0, 0, 0)

    @property
    def middle(self):
        left, top, right, bottom = self.area
        return (left + right) // 2, (top + bottom) // 2

    @property
    def is_shown(self):
        return self.area[2] > self.area[0] and self.area[3] > self.area[1]

    @property
    def help(self):
        return str(ask(self.element, "AXHelp") or "")

    @property
    def is_enabled(self):
        return bool(ask(self.element, "AXEnabled"))

    @property
    def is_on(self):
        value = ask(self.element, "AXValue")
        return bool(ask(self.element, "AXSelected")) or value in (1, True)

    def now(self, name="AXValue"):
        return ask(self.element, name)

    def is_named(self, *wanted):
        """With a shortcut behind it or not."""
        return any(name == one or name.startswith((f"{one} (", f"{one}  (", f"{one},")) for name in self.names for one in wanted)

    def into_view(self):
        """Turns the wheel until it can be seen in its window."""
        left, top, right, bottom = self.around
        for _ in range(12):
            y = self.middle[1]
            if top + 70 <= y <= bottom - 30:
                break
            move((left * 2 + right * 3) // 5, (top + bottom) // 2)
            wheel(max(-600, min(600, ((top + bottom) // 2 - y) / scale())))
            time.sleep(0.15)
            self.area = frame(self.element) or self.area
        return self

    def cross_above(self):
        """The cross of a message or a preview of OddSnap that lies above it. On this small screen that can be."""
        x, y = self.middle
        if not self.window or not any(one.program == "OddSnap" and one.level == ABOVE and not one.title and one.size != monitor()
                                      and one.area[0] <= x < one.area[2] and one.area[1] <= y < one.area[3] for one in windows_of()):
            return None
        app = AX.AXUIElementCreateApplication(AX.AXUIElementGetPid(self.element, None)[1])
        error, one = AX.AXUIElementCopyElementAtPosition(app, x / scale(), y / scale(), None)
        while not error and one is not None and ask(one, "AXRole") != "AXWindow":
            one = ask(one, "AXParent")
        if error or one is None:
            return None
        inside = [one]
        for _ in range(4):
            inside = [child for element in inside for child in ask(element, "AXChildren") or ()]
            for part in (Part(child, "", self.around) for child in inside):
                if part.is_named("Close notification", "Close preview") and part.is_shown:
                    return part
        return None

    def click(self, button="left", times=1):
        cross = self.cross_above()
        if cross:
            click(*cross.middle)
            wait("the message above it is gone", lambda: not self.cross_above(), 4)
        click(*self.middle, button, times)

    def __repr__(self):
        return f"{self.kind} {self.names} {self.area} {self.value!r}"


# The page behind

class Page:
    def __init__(self, kind):
        WORK.mkdir(exist_ok=True)
        self.log = WORK / f"{kind}-{time.time_ns()}.jsonl"
        self.process = subprocess.Popen([sys.executable, str(HERE / "page.py"), kind, str(self.log)])
        try:
            wait(f"the {kind} page", lambda: any(event["what"] == "ready" for event in self.heard()), 40)
            wait(f"the window of the {kind} page", lambda: windows_of(self.process.pid), 10)
        except Fail:
            self.close()
            raise
        time.sleep(0.5)

    @property
    def window(self):
        return max(windows_of(self.process.pid), key=lambda window: window.size[0] * window.size[1])

    def heard(self, since=0.0, what=None):
        if not self.log.exists():
            return []
        events = [json.loads(line) for line in self.log.read_text(encoding="utf-8").splitlines() if line.endswith("}")]
        return [event for event in events if event["time"] >= since and what in (None, event["what"])]

    def text(self):
        return Path(f"{self.log}.txt").read_text(encoding="utf-8")

    def to_front(self):
        if front() != self.process.pid:
            left, top, _, bottom = self.window.area
            click(left + 40, (top + bottom) // 2)
            wait("the page has the keyboard", lambda: front() == self.process.pid, 4)

    def close(self):
        self.process.kill()
        self.process.wait()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()


# The app

class App:
    def __init__(self, bundle):
        self.bundle, self.program = bundle, str(bundle / "Contents/MacOS/OddSnap")
        self.process, self.wanted, self.begun = None, None, None

    # Starting and ending

    def start(self, settings=None, is_new=False):
        self.stop()
        if is_new:
            for folder in (DATA, HISTORY):
                shutil.rmtree(folder, ignore_errors=True)
        DATA.mkdir(parents=True, exist_ok=True)
        # Nothing stays of the check before this one.
        self.wanted = settings or {}
        # None: as if it was never set.
        wanted = {name: value for name, value in (USUAL | self.wanted).items() if value is not None}
        (DATA / "settings.json").write_text(json.dumps(wanted), encoding="utf-8")
        # macOS reads these before OddSnap reads its language, so after Arabic they would still count once.
        for name in ("AppleTextDirection", "NSForceRightToLeftWritingDirection"):
            subprocess.run(["defaults", "delete", "com.jasperdevs.oddsnap", name], capture_output=True)
        self.launch()
        self.begun = self.chosen()

    def chosen(self):
        """The settings without what each capture writes there. None when they cannot be read."""
        try:
            return {name: value for name, value in self.settings().items() if not name.startswith("LastCapture")}
        except (OSError, ValueError):
            return None

    def is_as_begun(self):
        """A check that changed a setting must not leave that to the next one."""
        return self.begun is not None and self.chosen() == self.begun

    def launch(self, *arguments, is_set_up=True):
        """`is_set_up`: without that the first window is there, and the icon only comes after it."""
        self.process = subprocess.Popen([self.program, *arguments])
        if is_set_up:
            wait("the icon in the menu bar", self.icon, 20)
        else:
            self.window("OddSnap", seconds=20)
        wait("it answers", self.answers, 20)
        time.sleep(0.8)

    def restart(self):
        """Its own way out, so that everything is written."""
        self.quit()
        self.launch()

    def quit(self):
        if self.is_running():
            # The last row, because its name is another one in each language.
            self.open_tray()[-1].click()
            self.wait_end()

    def wait_end(self, seconds=15):
        try:
            return self.process.wait(seconds)
        except subprocess.TimeoutExpired:
            raise Fail(f"it still runs after {seconds} seconds") from None

    def stop(self):
        if self.is_running():
            self.process.kill()
            self.process.wait()
            time.sleep(0.4)

    def is_running(self):
        return self.process is not None and self.process.poll() is None

    def run(self, *arguments, wait_for=True, folder=None):
        """A command, as from a terminal."""
        started = subprocess.Popen([self.program, *arguments], cwd=folder)
        if wait_for:
            same(f"how the command {arguments} ended", started.wait(15), 0)
        time.sleep(0.3)

    @property
    def element(self):
        element = AX.AXUIElementCreateApplication(self.process.pid)
        AX.AXUIElementSetMessagingTimeout(element, 3.0)
        return element

    def answers(self):
        return self.is_running() and ask(self.element, "AXRole") is not None

    # What it wrote

    def settings(self):
        return json.loads((DATA / "settings.json").read_text(encoding="utf-8-sig"))

    def log(self):
        return "".join(file.read_text(encoding="utf-8", errors="replace") for file in sorted((DATA / "logs").glob("*.log")))

    def history(self, table="history_entries"):
        file = HISTORY / "history.db"
        if not file.exists():
            return []
        base = sqlite3.connect(file.as_uri() + "?mode=ro", uri=True, timeout=5)
        try:
            base.row_factory = sqlite3.Row
            return [dict(row) for row in base.execute(f"select * from {table}")]
        finally:
            base.close()

    def memory(self):
        """Megabytes, and files that are open."""
        tell = lambda *how: subprocess.run(how, capture_output=True, text=True).stdout
        return int(tell("ps", "-o", "rss=", "-p", str(self.process.pid))) // 1024, len(tell("lsof", "-p", str(self.process.pid)).splitlines())

    # Its windows

    def windows(self, title=None):
        """Without the icon, open menus and the flash."""
        found = windows_of(self.process.pid) if self.process else []
        return [window for window in found if window.level not in (ICONS, MENUS) and window.level < 1000 and title in (None, window.title)]

    def window(self, *titles, seconds=8.0):
        return wait(f"a window {' or '.join(titles)}", lambda: next((window for window in self.windows() if window.title in titles), None), seconds)

    def no_window(self, title, seconds=6.0):
        wait(f"no window {title!r}", lambda: not self.windows(title), seconds)

    def _roots(self):
        """Every window for the screen reader. Some kinds are not in the list of the program, but can be found by a place."""
        app = self.element
        found = {frame(one): one for one in [*(ask(app, "AXWindows") or ()), *(ask(app, "AXChildren") or ())] if ask(one, "AXRole") in ("AXWindow", "AXSheet")}
        for window in self.windows():
            if window.area in found:
                continue
            x, y = window.middle
            error, one = AX.AXUIElementCopyElementAtPosition(app, x / scale(), y / scale(), None)
            while not error and one is not None and ask(one, "AXRole") != "AXWindow":
                one = ask(one, "AXParent")
            if not error and one is not None and frame(one) == window.area:
                found[window.area] = one
        return found

    def parts(self, window=None):
        """`window`: only of windows with this title."""
        found = []

        def walk(element, title, around, depth):
            for child in ask(element, "AXChildren") or ():
                found.append(Part(child, title, around))
                if depth < 25:
                    walk(child, title, around, depth + 1)

        for area, root in self._roots().items():
            title = str(ask(root, "AXTitle") or "")
            if window in (None, title) and area:
                walk(root, title, area, 0)
        return found

    def find(self, *names, window=None, kind=None):
        """The first part that has one of these names. None when it is not there."""
        return next((part for part in self.parts(window) if part.is_shown and part.is_named(*names) and kind in (None, part.kind)), None)

    def part(self, *names, window=None, kind=None, seconds=6.0):
        return wait(f"a part {' or '.join(names)}", lambda: self.find(*names, window=window, kind=kind), seconds)

    def press(self, *names, window=None, kind=None, seconds=6.0):
        """Clicks it with the mouse."""
        part = self.part(*names, window=window, kind=kind, seconds=seconds)
        part.click()
        time.sleep(0.3)
        return part

    def text(self, window=None):
        """Everything that it says."""
        return "\n".join(name for part in self.parts(window) for name in part.names)

    # The capture screen

    def overlay(self):
        size = monitor()
        return next((window for window in self.windows() if window.level == ABOVE and window.size == size), None)

    def capture(self, *how):
        """Opens the capture screen. Without `how` with the shortcut."""
        before = self.log().count("overlay-shown")
        if how:
            self.run(*how)
        else:
            keys("option+shift+s")
        try:
            wait("the capture screen", self.overlay)
        except Fail as why:
            opened = self.log().count("overlay-shown") - before
            raise Fail(f"{why}; OddSnap wrote down {opened} times that it opened, and has {[(one.title, one.level, one.area) for one in self.windows()]}") from None
        time.sleep(0.3)

    def no_overlay(self, seconds=5.0):
        wait("the capture screen is gone", lambda: not self.overlay(), seconds)

    def take(self, *area, **how):
        """Chooses this on the capture screen that is open."""
        drag(*(area or FREE), **how)
        self.no_overlay()

    def tool(self, name):
        """Of the bar, or else of the menu behind More tools."""
        part = self.find(name)
        if part is None:
            self.press("More tools")
            part = self.part(name)
        part.click()
        time.sleep(0.35)

    # Messages, previews and other small windows above everything

    def panels(self):
        size = monitor()
        return [window for window in self.windows() if window.level == ABOVE and window.size != size]

    def messages(self):
        """What each small window says, one text a line."""
        found = {}
        for part in self.parts():
            if part.window == "" and part.names and part.around[:2] != (0, 0):
                found.setdefault(part.around, []).append(part.name)
        return ["\n".join(names) for names in found.values()]

    def message(self, title, seconds=8.0):
        """All that the message with this title says."""
        return wait(f"the message {title!r}", lambda: next((text for text in self.messages() if title in text.split("\n")), None), seconds)

    def preview(self, seconds=8.0):
        """The newest preview of a capture."""
        return self.part("Toast preview image", seconds=seconds)

    def panel_of(self, w, h, by=24):
        """A pin is about as large as its picture."""
        return next((window for window in self.panels() if 0 <= window.size[0] - w <= by and 0 <= window.size[1] - h <= by), None)

    # The icon in the menu bar

    def _icon_part(self):
        bar = ask(self.element, "AXExtrasMenuBar") if self.process else None
        return next(iter(ask(bar, "AXChildren") or ()), None) if bar is not None else None

    def icon(self):
        """Where it is, or None."""
        found = next((window.area for window in windows_of(self.process.pid) if window.level == ICONS), None) if self.process else None
        part = self._icon_part()
        return found or (frame(part) if part is not None else None)

    def icon_says(self):
        part = self._icon_part()
        return " ".join(str(ask(part, name) or "") for name in ("AXDescription", "AXTitle", "AXHelp")) if part is not None else ""

    def icon_click(self, button="left", times=1):
        left, top, right, bottom = true("the icon in the menu bar", self.icon())
        click((left + right) // 2, (top + bottom) // 2, button, times)
        time.sleep(0.4)

    def menu(self):
        return next((window for window in windows_of(self.process.pid) if window.level == MENUS), None)

    def menu_area(self):
        """What can be seen of the open menu. In macOS 27 its window is larger, for a wide shadow."""
        rows = self.rows()
        return rows and frame(ask(rows[0].element, "AXParent")) or self.menu().area

    def rows(self):
        """The rows of the open menu."""
        window = self.menu()
        if window is None:
            return []
        left, top, right, bottom = window.area
        for y in (top + 16 * scale(), (top + bottom) // 2):
            error, one = AX.AXUIElementCopyElementAtPosition(self.element, (left + right) / 2 / scale(), y / scale(), None)
            while not error and one is not None and ask(one, "AXRole") != "AXMenu":
                one = ask(one, "AXParent")
            if not error and one is not None:
                return [part for part in (Part(child, "", window.area) for child in ask(one, "AXChildren") or ()) if part.names]
        return []

    def open_tray(self):
        self.icon_click("right")
        rows = wait("the menu of the icon with its rows", self.rows)
        time.sleep(0.2)
        return rows

    def tray(self, name):
        """Chooses a row of the menu of the icon."""
        self.choose(name, self.open_tray())

    def choose(self, name, rows=None, is_apples=False):
        rows = rows or wait("a menu", self.rows)
        row = next((row for row in rows if row.is_named(name)), None)
        if row is None:
            keys("esc")
            raise Fail(f"the menu has no {name!r}: {[row.name for row in rows]}")
        # What is below the screen has an arrow over it, and a click there takes another row. Lists of settings are Apple's own.
        top, bottom = min(one.area[1] for one in rows), max(one.area[3] for one in rows)
        if not is_apples and bottom - top < monitor()[1]:
            true(f"all of the menu is on the screen: {top} to {bottom} of {monitor()[1]}", bottom <= monitor()[1])
        row.click()
        wait("the menu is gone", lambda: not self.menu(), 4)
        time.sleep(0.3)

    # The settings

    def open_settings(self, page="General"):
        self.run("settings")
        self.window(*PAGES, seconds=12)
        return self.go_to(page)

    def go_to(self, page):
        """Clicks a page at the side."""
        # By where the name begins: with a larger "UI scale" the side is wider.
        side = wait(f"{page} at the side", lambda: next((part for part in self.parts() if part.kind == "AXStaticText" and part.is_named(page)
                                                       and part.is_shown and part.area[0] - part.around[0] < 150 * scale() and part.around[2] > part.area[2]), None))
        side.click()
        window = self.window(page)
        time.sleep(0.5)
        return window

    def control(self, *names, kind=None, seconds=6.0):
        """A control of the page that is shown, where the mouse can reach it."""
        return self.part(*names, kind=kind, seconds=seconds).into_view()

    def switch(self, name):
        part = self.control(name, kind="AXCheckBox")
        part.click()
        time.sleep(0.5)
        return part

    def pick(self, name, choice):
        """Of a list that opens."""
        part = self.control(name, kind="AXPopUpButton")
        part.click()
        self.choose(choice, wait("the choices", self.rows), is_apples=True)
        time.sleep(0.4)
        return part

    # Back to nothing

    def close(self, window):
        """Its red button."""
        for area, root in self._roots().items():
            button = ask(root, "AXCloseButton") if area == window.area else None
            if button is not None:
                left, top, right, bottom = frame(button)
                return click((left + right) // 2, (top + bottom) // 2)
        raise Fail(f"no close button on {window.title!r}")

    def calm(self):
        """Closes everything that is open. False when it does not go away."""
        for _ in range(4):
            if self.menu() or self.overlay():
                keys("esc")
                time.sleep(0.25)
        for _ in range(4):
            open_now = self.windows()
            if not open_now:
                return True
            question = self.find("Discard", kind="AXButton")
            if question and not self.find("Stop"):
                question.click()
            for window in open_now:
                if window.title:
                    try:
                        self.close(window)
                    except Fail:
                        pass
            for part in self.parts():
                if part.is_named("Close preview", "Close notification") and part.is_shown:
                    part.click()
            for pin in self.windows("Pinned capture"):
                # It has no red button. A click gives it the keyboard.
                click(*pin.middle)
                keys("esc")
            time.sleep(0.5)
        return not self.windows()


class Tools(SimpleNamespace):
    """What a check gets: `app`, `page`, and what happened since it began."""

    def files(self, ending="*"):
        """New files in the folder for captures, from the oldest."""
        found = []
        for file in CAPTURES.rglob(f"*.{ending}") if CAPTURES.is_dir() else ():
            # One that is still being written has another name, and is gone a moment later.
            try:
                if file.suffix != ".tmp" and file.is_file():
                    found.append((file.stat().st_mtime_ns, file))
            except FileNotFoundError:
                pass
        return [file for _, file in sorted(found)]

    def file(self, ending="*", count=1, seconds=8.0):
        """The newest of this many new files, once it is complete."""
        def complete():
            files = self.files(ending)
            if len(files) < count:
                return None
            # A video is put together with its sound in a file with another name, which is gone a moment later.
            try:
                size = files[-1].stat().st_size
                time.sleep(0.15)
                return files[-1] if size and files[-1].stat().st_size == size else None
            except FileNotFoundError:
                return None

        return wait(f"{count} files *.{ending} in the folder for captures", complete, seconds)

    def picture(self, ending="png", count=1, seconds=8.0):
        return opened(self.file(ending, count, seconds))

    def new_log(self):
        return self.app.log()[self.log_start:]


def opened(file):
    with Image.open(file) as picture:
        picture.load()
        return picture


def made(name, size=(500, 320), color=(200, 80, 40), kind=None):
    """A picture file to open."""
    file = WORK / name
    Image.new("RGB", size, color).save(file, kind)
    return file


def panel_for_files(t, before):
    """The window of macOS that asks for a file."""
    known = {window.handle for window in before}
    panel = wait("the window of macOS that asks for a file", lambda: next((window for window in windows_of() if window.handle not in known and window.size[0] > 300 * scale()
                 and window.size[1] > 80 * scale() and (window.process == t.app.process.pid or "panel" in window.program.lower())), None), 10)
    time.sleep(1.2)
    return panel


@contextmanager
def movement(t):
    """The machines of GitHub have "Reduce motion" turned on, and then OddSnap does not move anything and has no flash. A
    program asks for it when it starts, so this asks with a new one and starts OddSnap again."""
    names = (("com.apple.universalaccess", "reduceMotion"), ("com.apple.Accessibility", "ReduceMotionEnabled"))
    ask_macos = "from AppKit import NSWorkspace; print(int(NSWorkspace.sharedWorkspace().accessibilityDisplayShouldReduceMotion()))"
    is_less = lambda: subprocess.run([sys.executable, "-c", ask_macos], capture_output=True, text=True).stdout.strip() != "0"

    def to(value):
        for domain, name in names:
            subprocess.run(["defaults", "write", domain, name, "-bool", value], capture_output=True)
        time.sleep(0.5)

    if not is_less():
        yield
        return
    to("false")
    try:
        if is_less():
            raise Fail(f"{NOT_OURS}macOS allows no movement on this machine")
        t.app.start(t.app.wanted)
        t.page.to_front()
        yield
    finally:
        to("true")
        t.app.stop()


def about_now():
    """What a picture of the screen does not tell: the pointer, who has the keyboard, and whether the pointer is a window of
    its own there. Then a picture could leave it out."""
    system = AX.AXUIElementCreateSystemWide()
    has_it = ask(ask(system, "AXFocusedApplication") or system, "AXFocusedUIElement")
    found = [f"the pointer is at {pointer()}", f"the program with the keyboard is {front()}",
             f"the part with it is {Part(has_it, '', (0, 0, 0, 0)) if has_it is not None else None}"]
    high = [(one.program, one.title, one.level, one.area) for one in windows_of() if one.level > 1000 or one.title == "Cursor"]
    return "\n".join([*found, f"windows above everything: {high}"])


# Before the first check

def may_look(app, page):
    """Tries everything that macOS can forbid. What is wrong, or nothing."""
    bad = []
    for name, tell in (("see the screen", Quartz.CGPreflightScreenCaptureAccess), ("press keys", Quartz.CGPreflightPostEventAccess), ("read windows", AX.AXIsProcessTrusted)):
        if not tell():
            bad.append(f"macOS does not let this script {name}")
    if bad:
        return bad
    w, h = monitor()
    if w < 1000 or h < 740 or w > 4096 or h > 4096:
        return [f"the screen is {w} × {h}, and the checks need 1000 × 740 to 4096 × 4096"]
    try:
        area = (40, 100, 900, 640)
        # The pointer is in the picture too.
        move(8, monitor()[1] - 200)
        time.sleep(0.3)
        seen, off = pixels(screen(area)), None
        off = abs(seen - pattern(area)).max()
        true(f"the page is on the screen in its own colors (off by up to {off})", off <= 4)
        began = time.time()
        click(500, 400)
        keys("j")
        wait("the page hears a real click and a real key", lambda: page.heard(began, "press") and page.heard(began, "key"), 5)
        event = page.heard(began, "press")[0]
        same("where the click came", (event["x"], event["y"]), (500, 400))
        true("the keyboard can be found", front() == page.process.pid)
        true("the icon of OddSnap can be read", "OddSnap" in app.icon_says())
        # The last one: whether OddSnap itself gets a picture, and not only this script.
        shutil.rmtree(CAPTURES, ignore_errors=True)
        app.run("fullscreen")
        picture = Tools(app=app, page=page, log_start=0).picture(seconds=15)
        same("the picture that OddSnap takes", place_of(picture.crop(area)), area)
        app.calm()
    except Exception as error:
        others = [(window.program, window.area) for window in windows_of() if window.level not in (24, 25)][:12]
        return [f"{error if isinstance(error, Fail) else traceback.format_exc()}; on the screen: {others}"]
    return []


def covered(covers, lines):
    """The lines of FEATURES.md that begin like this, for a Mac. An error when that is not exactly one."""
    found = []
    for begins in covers:
        hits = [line for line in lines if line.startswith(begins)]
        if len(hits) != 1:
            raise SystemExit(f"{len(hits)} lines of FEATURES.md begin with {begins!r}")
        if not is_for_mac(hits[0]):
            raise SystemExit(f"this line is not for a Mac: {hits[0]!r}")
        found += hits
    return found


def without_seen(line):
    return re.sub(r" seen: [WML/]+\s*$", "", line)


def is_for_mac(line):
    end = re.search(r"; ([WML/]+)\)\s*$", without_seen(line))
    return bool(end) and "M" in end[1]


def features():
    text = (HERE.parents[1] / "FEATURES.md").read_text(encoding="utf-8")
    return [line[6:] for line in text.splitlines() if re.match(r"- \[.\] ", line)]


def run_all(bundle, out, only=None):
    out.mkdir(parents=True, exist_ok=True)
    WORK.mkdir(exist_ok=True)
    lines = features()
    for one in CHECKS:
        one.lines = [without_seen(line) for line in covered(one.covers, lines)]
    results = []

    def keep(one, why, began):
        results.append({"name": one.name, "why": why, "lines": one.lines, "seconds": round(time.time() - began, 1)})
        (out / "results.json").write_text(json.dumps(results, indent=1), encoding="utf-8")

    chosen = [(n, one) for n, one in enumerate(CHECKS) if not only or only.lower() in one.name.lower()]
    if not chosen:
        print(f"::error::no check has {only!r} in its name")
        return False
    app, page = App(bundle), None
    print(f"screen {monitor()}, {scale():g} pixels in a point", flush=True)
    try:
        page = Page("pattern")
        app.start(is_new=True)
        page.to_front()
        bad = may_look(app, page)
    except Exception as error:
        bad = [f"{error}" if isinstance(error, Fail) else traceback.format_exc()]
    if bad:
        for why in bad:
            print(f"::error::This machine cannot be used: {why}", flush=True)
        for _, one in chosen:
            keep(one, f"not tried: {bad[0]}", time.time())
        subprocess.run(["/usr/sbin/screencapture", "-x", str(out / "before.png")], capture_output=True)
        (out / "before.txt").write_text("\n".join(bad) + "\n\n" + app.log(), encoding="utf-8")
        app.stop()
        if page:
            page.close()
        return False

    for n, one in chosen:
        began, why = time.time(), None
        tools = Tools(app=app, page=page, log_start=0, began=began)
        try:
            if one.fresh or one.settings != app.wanted or not app.is_running() or not app.is_as_begun():
                app.start(one.settings, is_new=one.fresh)
            if CAPTURES.is_file():
                CAPTURES.unlink()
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
        try:
            now = about_now() if why else ""
        except Exception as error:
            now = f"{error!r}"
        name = f"{n:03}-{re.sub(r'[^a-z0-9]+', '-', one.name.lower())[:60]}"
        try:
            screen().save(out / f"{name}.jpg", quality=80)
            if why:
                (out / f"{name}.txt").write_text(f"{why}\n\n{now}\n\n" + "\n".join(map(repr, app.windows() + app.parts())) + "\n\n" + tools.new_log()[-6000:], encoding="utf-8")
        except Exception as error:
            print("     no picture:", error)
        let_go()
        try:
            is_calm = not app.is_running() or app.calm()
        except Exception:
            is_calm = False
        if not is_calm:
            print(f"     after {one.name}, something stayed open: {[(window.title, window.level, window.area) for window in app.windows()]}")
            app.stop()
        keep(one, why, began)
        print(f"{'ok  ' if not why else 'FAIL'} {one.name} ({time.time() - began:.1f} s)" + (f"\n     {why}" if why else ""), flush=True)
        if why:
            print(f"::error::{one.name}: {why.strip().splitlines()[-1]}", flush=True)
    app.stop()
    page.close()
    failed = [one for one in results if one["why"]]
    seen = {line for one in results if not one["why"] for line in one["lines"]} - {line for one in failed for line in one["lines"]}
    print(f"{len(results) - len(failed)} of {len(results)} checks are right, with {len(seen)} lines of FEATURES.md.")
    return not failed
