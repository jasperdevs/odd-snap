"""The controls and text fields of the settings with the mouse and the keys, all shortcuts, which window is found under the
pointer, the flash, what macOS sets for every program, and where OddSnap puts its files.

Started by itself it shows windows of one color: part_more_controls.py <windows as JSON>
"""
import json
import sys

if __name__ == "__main__":
    from AppKit import NSApplication, NSBackingStoreBuffered, NSColor, NSMakeRect, NSScreen, NSWindow

    class Free(NSWindow):
        def constrainFrameRect_toScreen_(self, area, _):
            """It stays under the menu bar and the Dock."""
            return area

    main = NSScreen.screens()[0]
    scale, high = main.backingScaleFactor(), main.frame().size.height
    app = NSApplication.sharedApplication()
    app.setActivationPolicy_(0)
    shown = []
    for title, (left, top, right, bottom), color, alpha in json.loads(sys.argv[1]):
        area = NSMakeRect(left / scale, high - bottom / scale, (right - left) / scale, (bottom - top) / scale)
        window = Free.alloc().initWithContentRect_styleMask_backing_defer_(area, 0, NSBackingStoreBuffered, False)
        window.setTitle_(title)
        window.setHasShadow_(False)
        window.setBackgroundColor_(NSColor.colorWithDeviceRed_green_blue_alpha_(*(part / 255 for part in color), 1))
        window.setAlphaValue_(alpha)
        window.setFrame_display_(area, True)
        window.orderFrontRegardless()
        shown.append(window)
    app.activateIgnoringOtherApps_(True)
    app.run()
    sys.exit()

import ctypes
import importlib
import io
import plistlib
import threading

from contextlib import contextmanager

from base import *

_before = len(CHECKS)
from part_more_capture import LikeWindows as like, past, resize  # noqa: E402

# Those checks belong to the other part.
del CHECKS[_before:]

ALL_THREE = "cmd+option+shift+"
FIELD, SEARCH = "File name pattern", "Find a setting"


def of_part(part, name):
    """Only once a check runs. At the start it would take the checks of that part away from it."""
    return getattr(importlib.import_module(f"part_{part}"), name)


def saved(t, key, wanted):
    def is_so():
        try:
            return t.app.settings().get(key) == wanted
        except (OSError, ValueError):
            return False
    wait(f"{key} is {wanted!r} in the file", is_so, 5)


def away(t):
    """The mouse is over nothing that changes."""
    move(8, monitor()[1] // 2)
    time.sleep(0.4)


@contextmanager
def for_every_program(t, name, value):
    """A setting of macOS that programs read when they start. OddSnap has to be started inside, and ends with it."""
    subprocess.run(["defaults", "write", "-g", name, "-int", str(value)], check=True)
    try:
        yield
    finally:
        subprocess.run(["defaults", "delete", "-g", name], capture_output=True)
        t.app.stop()


# Shortcuts

def shortcuts(**own):
    """Command, Option and Shift with a key, by the name in the settings."""
    return {f"{name}Hotkey{what}": value for name, key in own.items() for what, value in (("Modifiers", 7), ("Key", ord(key)))}


def leave(t):
    for _ in range(4):
        if t.app.overlay():
            keys("esc")
            time.sleep(0.25)
    t.app.no_overlay()


@check("the shortcuts that open the capture screen", "All 19 shortcuts are there",
       settings=shortcuts(Center="1", Scan="2", Sticker="0", Ruler="G", AiRedirect="9") | {"ToolHotkeys": {"free": [7, ord("B")]}, "AfterCapture": 0})
def _(t):
    for press, tool in (("option+shift+s", "Rectangle select"), ("option+shift+t", "OCR"), ("option+shift+c", "Color picker"), (f"{ALL_THREE}2", "QR/Barcode"),
                        (f"{ALL_THREE}0", "Sticker"), (f"{ALL_THREE}b", "Freeform select")):
        keys(press)
        wait(f"the capture screen for {tool}", t.app.overlay)
        true(f"{press} chooses {tool}", t.app.part(tool).is_on)
        leave(t)
    keys(f"{ALL_THREE}9")
    wait("the capture screen for an AI", t.app.overlay)
    leave(t)
    keys(f"{ALL_THREE}g")
    wait("the capture screen with the ruler", t.app.overlay)
    time.sleep(0.4)
    drag(500, 400, 700, 420)
    time.sleep(0.5)
    true("a line of the ruler takes no picture", t.app.overlay() and not t.files())
    leave(t)
    keys(f"{ALL_THREE}1")
    wait("the capture screen around a middle", t.app.overlay)
    time.sleep(0.4)
    t.app.take(600, 400, 660, 440)
    same("twice as large as what was dragged", t.picture().size, (120, 80))


@check("the shortcuts that do more", "All 19 shortcuts are there",
       settings=shortcuts(Fullscreen="5", ActiveWindow="6", ScrollCapture="7") | {
           "ToolHotkeys": {"_lastRegion": [7, ord("8")], "_copyOnly": [7, ord("9")], "_recordGif": [7, ord("B")], "_pinLast": [7, ord("J")], "_recent": [7, ord("K")], "_toolbar": [7, ord("L")]},
           "AfterCapture": 0, "RecordingFormat": 1, "RecordingCountdownSeconds": 0, "AdjustRecordingArea": False, "OpenEditorAfterRecording": False})
def _(t):
    keys(f"{ALL_THREE}5")
    same("the whole screen", t.picture().size, monitor())
    t.app.capture()
    t.app.take()
    same("an area", place_of(t.picture(count=2)), FREE)
    keys(f"{ALL_THREE}8")
    same("the last area", place_of(t.picture(count=3)), FREE)
    keys(f"{ALL_THREE}j")
    wait("the last capture is pinned", lambda: t.app.panel_of(320, 180))
    true("the pin closes", t.app.calm())
    t.page.to_front()
    keys(f"{ALL_THREE}6")
    same("the page is the active window", t.picture(count=4).size, t.page.window.size)
    copy()
    keys(f"{ALL_THREE}9")
    wait("the capture screen", t.app.overlay)
    time.sleep(0.3)
    t.app.take(500, 300, 620, 380)
    same("only copied", (wait("a copied picture", copied_picture).size, len(t.files())), ((120, 80), 4))
    true("what it said is gone", t.app.calm())
    t.page.to_front()
    keys(f"{ALL_THREE}7")
    wait("the screen for scrolling", t.app.windows)
    time.sleep(0.4)
    keys("esc")
    wait("it is gone", lambda: not t.app.windows())
    for press, what in ((f"{ALL_THREE}k", "Recent captures"), (f"{ALL_THREE}l", "Rectangle select")):
        keys(press)
        wait(what, lambda: t.app.windows("Recent captures") if what == "Recent captures" else t.app.find(what))
        time.sleep(0.4)
        keys(press)
        wait(f"{what} is gone", lambda: not t.app.windows())
    keys("option+shift+r")
    # The machine for this part has no FFmpeg, and without it a video cannot start. Then it says so.
    says = lambda: "Video recording needs FFmpeg" in t.app.text()
    wait("the screen for a video, or what is missing for it", lambda: t.app.overlay() or says())
    leave(t)
    true("what it said is gone", t.app.calm())
    t.page.to_front()
    keys(f"{ALL_THREE}b")
    wait("the screen for a GIF", t.app.overlay)
    time.sleep(0.4)
    drag(400, 300, 560, 420)
    t.app.part("Stop", seconds=12)
    time.sleep(0.6)
    keys(f"{ALL_THREE}b")
    t.file("gif", seconds=20)


@check("keys that a Mac names otherwise", "Print Screen, Scroll Lock and Pause are F13, F14 and F15",
       settings={"FullscreenHotkeyModifiers": 0, "FullscreenHotkeyKey": 0x2C, "ScanHotkeyModifiers": 0, "ScanHotkeyKey": 0x91, "CenterHotkeyModifiers": 0, "CenterHotkeyKey": 0x13})
def _(t):
    KEYS.update(f13=105, f14=107, f15=113)
    keys("f13")
    same("F13 is Print Screen", t.picture().size, monitor())
    t.app.calm()
    keys("f14")
    wait("the capture screen", t.app.overlay)
    true("F14 is Scroll Lock", t.app.part("QR/Barcode").is_on)
    leave(t)
    keys("f15")
    wait("the capture screen", t.app.overlay)
    time.sleep(0.3)
    t.app.take(600, 400, 660, 440)
    same("F15 is Pause", t.picture(count=2).size, (120, 80))


class Keyboards:
    """Those of macOS, which Python has no names for."""

    def __init__(self):
        import objc
        self.objc, self.carbon = objc, ctypes.CDLL("/System/Library/Frameworks/Carbon.framework/Carbon")
        for name, gives, takes in (("TISCreateInputSourceList", ctypes.c_void_p, [ctypes.c_void_p, ctypes.c_bool]), ("TISEnableInputSource", ctypes.c_int32, [ctypes.c_void_p]),
                                   ("TISDisableInputSource", ctypes.c_int32, [ctypes.c_void_p]), ("TISSelectInputSource", ctypes.c_int32, [ctypes.c_void_p]),
                                   ("TISCopyCurrentKeyboardLayoutInputSource", ctypes.c_void_p, []), ("TISGetInputSourceProperty", ctypes.c_void_p, [ctypes.c_void_p, ctypes.c_void_p])):
            call = getattr(self.carbon, name)
            call.restype, call.argtypes = gives, takes
        self.name = ctypes.c_void_p.in_dll(self.carbon, "kTISPropertyInputSourceID").value

    def now(self):
        """The one in use, and its name."""
        one = self.carbon.TISCopyCurrentKeyboardLayoutInputSource()
        return one, str(self.objc.objc_object(c_void_p=self.carbon.TISGetInputSourceProperty(one, self.name)))

    def find(self, name):
        from Foundation import NSDictionary
        asks = NSDictionary.dictionaryWithObject_forKey_(name, self.objc.objc_object(c_void_p=self.name))
        found = true("a list of keyboards", self.carbon.TISCreateInputSourceList(self.objc.pyobjc_id(asks), True))
        # Never given back, so that what is in it stays.
        self.found = self.objc.objc_object(c_void_p=found)
        true(f"macOS has the keyboard {name}", len(self.found))
        return self.objc.pyobjc_id(self.found[0])


@check("a French keyboard", "Shortcuts follow the letters of the keyboard in use, like French")
def _(t):
    name, all_of_them = "com.apple.keylayout.French", Keyboards()
    old, old_name = all_of_them.now()
    french = all_of_them.find(name)
    try:
        same("macOS takes it", (all_of_them.carbon.TISEnableInputSource(french), all_of_them.carbon.TISSelectInputSource(french)), (0, 0))
        wait("it is in use", lambda: all_of_them.now()[1] == name)
        # Never with Command: with Option and Shift the French Q would log the user out.
        t.app.start({"FullscreenHotkeyModifiers": 5, "FullscreenHotkeyKey": ord("A")})
        t.page.to_front()
        keys("option+shift+a")
        time.sleep(1)
        same("files after the key that is A in America", t.files(), [])
        keys("option+shift+q")
        same("the key that is A in France", t.picture().size, monitor())
    finally:
        all_of_them.carbon.TISSelectInputSource(old)
        all_of_them.carbon.TISDisableInputSource(french)
        t.app.stop()
    wait(f"{old_name} is in use again", lambda: all_of_them.now()[1] == old_name)


# Windows and the flash

class Own:
    """Windows of another program, the last one on top: title, area, color, how solid."""

    def __init__(self, *windows):
        self.windows = windows

    def __enter__(self):
        self.process = subprocess.Popen([sys.executable, __file__, json.dumps(self.windows)], stderr=subprocess.PIPE, text=True)
        wanted = {tuple(area) for _, area, _, alpha in self.windows if alpha}
        try:
            wait("the windows of the other program", lambda: wanted <= {window.area for window in windows_of(self.process.pid)}, 20)
            wait("it has the keyboard", lambda: front() == self.process.pid)
        except Fail as why:
            there = [window.area for window in windows_of(self.process.pid)]
            self.__exit__()
            raise Fail(f"{why}; wanted {wanted}, but {there}; {self.process.stderr.read()[-600:]}") from None
        time.sleep(0.3)
        return self

    def __exit__(self, *_):
        self.process.kill()
        self.process.wait()


@contextmanager
def dock_that_stays():
    """The job hides it, so that nothing is above the page."""
    def hides(is_so):
        subprocess.run(["defaults", "write", "com.apple.dock", "autohide", "-bool", "true" if is_so else "false"], check=True)
        subprocess.run(["killall", "Dock"], capture_output=True)
        time.sleep(2)

    hides(False)
    try:
        yield
    finally:
        hides(True)


@check("windows under the menu bar and the Dock", "Window detection skips the menu bar, the Dock and invisible windows", settings={"WindowDetection": 1})
def _(t):
    w, h = monitor()
    top, bottom, blue = (400, 0, 900, 260), (w // 2 - 260, h - 240, w // 2 + 260, h), (20, 40, 160)
    with dock_that_stays(), Own(("Top", top, (150, 30, 30), 1), ("Bottom", bottom, blue, 1), ("Nothing to see", (450, 80, 850, 240), (0, 0, 0), 0)):
        strip = (w // 2 - 100, h - 40, w // 2 + 100, h - 12)
        wait("the Dock is above the window", lambda: differs(screen(strip), Image.new("RGB", (200, 28), blue), 30) > 0.3, 10)
        for n, (what, at, area) in enumerate((("the menu bar", (650, 8), top), ("the invisible window", (650, 160), top), ("the Dock", (w // 2, h - 26), bottom)), 1):
            t.app.capture()
            move(*at)
            time.sleep(0.4)
            click(*at)
            t.app.no_overlay()
            same(f"the window below {what}", t.picture(count=n).size, (area[2] - area[0], area[3] - area[1]))
            t.app.calm()


class Flashes:
    """Watches for the flash meanwhile: when it was first and last there, and where."""

    def __init__(self, t):
        self.process, self.first, self.last, self.areas, self.levels, self.others = t.app.process.pid, None, None, set(), set(), set()

    def look(self):
        while self.goes_on:
            now, found = time.time(), windows_of()
            flash = [window for window in found if window.process == self.process and window.level >= 1000]
            if flash:
                self.first, self.last = self.first or now, now
                self.areas |= {window.area for window in flash}
                self.levels |= {window.level for window in flash}
                self.others |= {window.level for window in found if window.process != self.process}
            time.sleep(0.003)

    def __enter__(self):
        self.goes_on = True
        self.thread = threading.Thread(target=self.look, daemon=True)
        self.thread.start()
        return self

    def __exit__(self, *_):
        self.goes_on = False
        self.thread.join()


@check("the flash comes and goes", "The flash is gone after 0.8 seconds", settings={"DisableAnimations": False})
def _(t):
    with movement(t), Flashes(t) as seen:
        t.app.capture()
        t.app.take()
        done = time.time()
        time.sleep(1.2)
    true("there was a flash", seen.first)
    same("where it was", seen.areas, {FREE})
    true(f"nothing else is as high: {seen.levels}, {seen.others}", min(seen.levels) > max(level for level in seen.others if level < 2000))
    true(f"it was over {seen.last - done:.2f} seconds after the capture", seen.last - done < 0.8)
    same("the picture is without it", place_of(t.picture()), FREE)


@check("clicks go through the flash", "Clicks go through the flash", settings={"DisableAnimations": False})
def _(t):
    with movement(t):
        click_in_the_flash(t)


def click_in_the_flash(t):
    x, y = (FREE[0] + FREE[2]) // 2, (FREE[1] + FREE[3]) // 2
    for attempt in range(6):
        t.app.capture()
        with Flashes(t) as seen:
            drag(*FREE, release=False)
            mouse_up()
            move(x, y)
            # Without the pauses of `click`: it is there for only a moment.
            for _ in range(20):
                for kind in (Quartz.kCGEventLeftMouseDown, Quartz.kCGEventLeftMouseUp):
                    event = Quartz.CGEventCreateMouseEvent(None, kind, (x / scale(), y / scale()), 0)
                    Quartz.CGEventPost(Quartz.kCGHIDEventTap, event)
                time.sleep(0.01)
            time.sleep(0.4)
        t.app.no_overlay()
        same("where it was", seen.areas, {FREE})
        # The page writes down when it heard it, which is a little later.
        if any(seen.first < event["time"] < seen.last for event in t.page.heard(seen.first, "press")):
            return
        t.app.calm()
    raise Fail("no click reached the page while the flash was there")


@check("no flash without animations", settings={"DisableAnimations": True})
def _(t):
    with Flashes(t) as seen:
        t.app.capture()
        t.app.take()
        t.picture()
        time.sleep(0.4)
    same("flashes", seen.areas, set())


@check("the settings stay out of a picture", settings={"ShowOddSnapUiInScreenshots": False})
def _(t):
    left, top, right, bottom = t.app.open_settings("General").area
    away(t)
    t.app.run("fullscreen")
    area = (left + 2, max(top, 60), right - 2, bottom - 2)
    same("the page is where the settings are", place_of(t.picture().crop(area)), area)
    true("they are still open", t.app.windows("General"))


@check("clicks and keys in a recording", "Clicks and keys can be shown in the recording",
       settings={"RecordingFormat": 0, "GifFps": 15, "RecordingCountdownSeconds": 0, "AdjustRecordingArea": False, "OpenEditorAfterRecording": False, "ShowCursor": False,
                 "ShowClicksInRecordings": True, "ShowKeysInRecordings": True, "TrimRecordings": False})
def _(t):
    from PIL import ImageSequence
    left, top, right, bottom = area = (300, 300, 700, 600)
    x, y = 420, 380
    keys("option+shift+r")
    wait("the screen to choose an area", t.app.overlay)
    time.sleep(0.4)
    drag(*area)
    t.app.part("Stop", seconds=12)
    time.sleep(1)
    move(x, y)
    mouse_down()
    time.sleep(0.5)
    mouse_up()
    time.sleep(1.2)
    keys("cmd+j")
    time.sleep(1)
    keys("option+shift+r")
    with Image.open(t.file("gif", seconds=20)) as film:
        frames = [pixels(frame) for frame in ImageSequence.Iterator(film)]
    same("the size", frames[0].shape[:2], (bottom - top, right - left))
    near = numpy.zeros(frames[0].shape[:2], bool)
    near[y - top - 40:y - top + 40, x - left - 40:x - left + 40] = True
    # The few colors of a GIF change a pixel a little, and never by this much.
    off = [abs(frame - frames[0]).max(axis=-1) for frame in frames]
    # The ring fades from its first moment on. How strong it still is in the first picture that has it is luck, so a weaker
    # one counts too: then it is 240 to 310 pixels, for about four pictures.
    clicks, letters = [int((one[near] > 45).sum()) for one in off], [int((one[~near] > 70).sum()) for one in off]
    true(f"the click can be seen: {clicks}", max(clicks) > 120)
    true(f"the keys can be seen: {letters}", max(letters) > 200)
    true("the click was there before the keys", next(n for n, one in enumerate(clicks) if one > 120) < next(n for n, one in enumerate(letters) if one > 200))


@check("clicks on the bar of a recording", "Clicks on Stop and Pause are not shown",
       settings={"RecordingFormat": 0, "GifFps": 15, "RecordingCountdownSeconds": 0, "AdjustRecordingArea": False, "OpenEditorAfterRecording": False, "ShowCursor": False,
                 "ShowClicksInRecordings": True, "ShowKeysInRecordings": False, "TrimRecordings": False})
def _(t):
    from PIL import ImageSequence
    w, h = monitor()
    # Nearly the whole screen, so that the bar has to be in it too.
    left, top, right, bottom = area = (10, 30, w - 10, h - 10)
    keys("option+shift+r")
    wait("the screen to choose an area", t.app.overlay)
    time.sleep(0.4)
    drag(*area)
    places = [t.app.part("Stop", seconds=12).middle, t.app.part("Pause").middle]
    true(f"the bar is in what is recorded: {places}", all(left + 40 < x < right - 40 and top < y < bottom for x, y in places))
    on_page = 420, 380
    true("and not where the page is clicked", all(max(abs(x - on_page[0]), abs(y - on_page[1])) > 100 for x, y in places))

    def press(x, y):
        move(x, y)
        time.sleep(0.4)
        mouse_down()
        time.sleep(0.4)
        mouse_up()
        time.sleep(0.8)

    time.sleep(1)
    press(*on_page)
    press(*places[1])
    same("where Resume is after Pause", t.app.part("Resume").middle, places[1])
    press(*places[1])
    t.app.part("Pause")
    press(*places[0])
    near = {}
    with Image.open(t.file("gif", seconds=40)) as film:
        same("the size", film.size, (right - left, bottom - top))
        for picture in ImageSequence.Iterator(film):
            for x, y in (on_page, *places):
                # What is outside of the film is black in all of them.
                near.setdefault((x, y), []).append(pixels(picture.convert("RGB").crop((x - left - 40, y - top - 40, x - left + 40, y - top + 40))))
    # 45, because the ring fades from its first moment on.
    other = {at: [abs(one - all_[0]).max(axis=-1) > 45 for one in all_] for at, all_ in near.items()}
    ring = max(other[on_page], key=lambda one: one.sum())
    true(f"the click on the page can be seen: {ring.sum()}", ring.sum() > 120)
    # Where the ring would be. The bar itself may be in the film, and Pause changes its picture.
    for at in places:
        part = max(float((one & ring).sum() / ring.sum()) for one in other[at])
        true(f"no ring around the button at {at}: {part:.2f} of it", part < 0.35)


# Files and the rest of macOS

@check("OddSnap starts with macOS", "Mac: starts with the system through a login item file", "Mac settings are in Library/Application Support/OddSnap")
def _(t):
    file = Path.home() / "Library/LaunchAgents/com.jasperdevs.oddsnap.plist"
    same("the file at first", file.exists(), False)
    try:
        t.app.open_settings("General")
        t.app.switch("Launch on startup")
        same("where the setting is", str(DATA), str(Path.home() / "Library/Application Support/OddSnap"))
        saved(t, "StartWithWindows", True)
        wait("the file is there", file.exists)
        about = plistlib.loads(file.read_bytes())
        same("it starts this copy", [Path(one).resolve() for one in about["ProgramArguments"]], [Path(t.app.program).resolve()])
        same("when the user signs in", about["RunAtLoad"], True)
        t.app.switch("Launch on startup")
        saved(t, "StartWithWindows", False)
        wait("the file is gone", lambda: not file.exists())
    finally:
        file.unlink(missing_ok=True)


def finder():
    """Finder for a screen reader."""
    from AppKit import NSRunningApplication
    found = NSRunningApplication.runningApplicationsWithBundleIdentifier_("com.apple.finder")
    element = AX.AXUIElementCreateApplication(true("Finder runs", found)[0].processIdentifier())
    AX.AXUIElementSetMessagingTimeout(element, 3.0)
    return element


def chosen_in_finder():
    """All that is said about what is selected in its windows."""
    said = []

    def read(element, depth=0):
        said.extend(str(ask(element, name) or "") for name in ("AXFilename", "AXTitle", "AXDescription", "AXValue"))
        for child in (ask(element, "AXChildren") or ()) if depth < 4 else ():
            read(child, depth + 1)

    def walk(element, depth=0):
        for name in ("AXSelectedRows", "AXSelectedChildren"):
            for one in ask(element, name) or ():
                read(one)
        for child in (ask(element, "AXChildren") or ()) if depth < 9 else ():
            if ask(child, "AXRole") not in ("AXRow", "AXToolbar", "AXStaticText"):
                walk(child, depth + 1)

    for window in ask(finder(), "AXWindows") or ():
        walk(window)
    return said


@check("a capture is shown in Finder", "Mac: shows a file selected in Finder", settings={"RevealAfterCapture": True, "FileNameTemplate": "look at me"})
def _(t):
    try:
        t.app.capture()
        t.app.take()
        t.file()
        wait("the file is selected in Finder", lambda: any(text.startswith("look at me") for text in chosen_in_finder()), 12)
    finally:
        for window in ask(finder(), "AXWindows") or ():
            button = ask(window, "AXCloseButton")
            if button is not None:
                AX.AXUIElementPerformAction(button, "AXPress")


def ink(area):
    """More than 0 when what is drawn there is lighter than what is behind it, and less than 0 when it is darker."""
    seen = pixels(screen(area)).mean(axis=-1)
    off = seen - numpy.median(seen)
    drawn = off[abs(off) > 45]
    return float(drawn.mean()) if drawn.size > 12 else 0.0


@check("the icon in a light and a dark menu bar", "Mac: the icon takes the color of the menu bar")
def _(t):
    w, _ = monitor()
    # The clock of macOS is at the end.
    clock = (w - 70, 4, w - 12, 20)
    look_of_macos = of_part("more_pages", "look_of_macos")
    for dark in (True, False):
        with look_of_macos(dark):
            def is_like_the_clock():
                ours, theirs = ink(t.app.icon()), ink(clock)
                return ours * theirs > 0 and (ours > 0 or not dark)
            wait(f"the icon is drawn like the clock, dark: {dark}", is_like_the_clock, 8)


@check("the color of macOS on a switch", "Mac: the accent color follows macOS")
def _(t):
    # Red and green, as macOS numbers them. No other color of OddSnap is one of them.
    for number, channel in ((0, 0), (3, 1)):
        with for_every_program(t, "AppleAccentColor", number):
            t.app.start({})
            t.app.open_settings("General")
            switch = t.app.control("Disable animations", kind="AXCheckBox")
            same("it is on", switch.is_on, True)
            away(t)

            def strongest():
                seen = pixels(screen(switch.area)).reshape(-1, 3)
                colored = seen[seen.max(axis=1) - seen.min(axis=1) > 60]
                return int(colored.mean(axis=0).argmax()) if len(colored) > 60 else None
            wait(f"the switch has the color {number}", lambda: strongest() == channel, 5)


@check("the text of macOS", "Text is 13 pixels on Mac and 11 points on Linux")
def _(t):
    from AppKit import NSAttributedString, NSFont, NSFontAttributeName
    name = "Disable animations"
    wide = lambda size: NSAttributedString.alloc().initWithString_attributes_(name, {NSFontAttributeName: NSFont.systemFontOfSize_(size)}).size().width * scale()
    t.app.open_settings("General")
    t.app.control(name, kind="AXCheckBox")
    away(t)
    seen = pixels(screen(t.app.part(name, kind="AXStaticText").area)).mean(axis=-1)
    columns = numpy.flatnonzero((abs(seen - numpy.median(seen)) > 50).any(axis=0))
    found = int(columns[-1] - columns[0] + 1)
    best = min((11, 12, 13, 14, 15), key=lambda size: abs(wide(size) - found))
    same(f"the size of a text that is {found} wide", best, 13)


# The window of the settings

@check("a narrow window", "The window cannot be narrower than the menu plus 484", "A narrow window shows the page name in the title")
def _(t):
    window = t.app.open_settings("General")
    left, top, _, bottom = window.area
    resize(window.handle, left, top, round(300 * scale()), bottom - top)
    now = t.app.window("General")
    # There can be a line between the two.
    wide = now.size[0] / scale()
    true(f"how wide it still is: {wide:g}", 232 + 484 <= wide <= 232 + 484 + 1)
    t.app.go_to("Previews")
    same("the title", t.app.window("Previews").size[0], now.size[0])


@check("a hidden row leaves nothing", "Hidden rows leave no gap or double line")
def _(t):
    before, hidden, after, further = "Fade out instead of sliding away", "Fade-out duration", "Show startup notification", "Show what's new after an update"
    t.app.open_settings("Previews")

    def look():
        """How far the rows are from each other, and the lines between the first two."""
        switch = t.app.control(after, kind="AXCheckBox")
        away(t)
        first, second, third = (t.app.part(name, kind="AXStaticText").area[1] for name in (before, after, further))
        # Between the texts and the list with its words, where only lines are. The mouse is not there.
        left = t.app.part(after, kind="AXCheckBox").area[0] - round(110 * scale())
        strip = pixels(screen((left, first, left + round(6 * scale()), second))).mean(axis=(1, 2))
        is_line = abs(strip - numpy.median(strip)) > 3
        lines = int((is_line[1:] & ~is_line[:-1]).sum())
        true("the switch can be seen", switch.is_enabled)
        return second - first, third - second, lines

    gap, usual, lines = look()
    same("lines while it is hidden", lines, 1)
    true(f"the row after it is as near as any other: {gap}, {usual}", abs(gap - usual) <= 2)
    t.app.switch(before)
    t.app.part(hidden, kind="AXPopUpButton")
    now, _, lines = look()
    true(f"with it there is more room: {now}", now > gap * 1.5)
    same("lines while it is there", lines, 2)
    t.app.switch(before)
    wait("it is hidden again", lambda: not t.app.find(hidden))
    same("and then all is as before", look(), (gap, usual, 1))


def corner(t):
    """The side of the window with its red button."""
    t.app.run("settings")
    wait("the settings", lambda: any(window.title for window in t.app.windows()), 12)
    time.sleep(0.8)
    for area, root in t.app._roots().items():
        button = ask(root, "AXCloseButton")
        if button is not None:
            return "left" if frame(button)[0] < (area[0] + area[2]) // 2 else "right"
    raise Fail("no window has a red button")


@check("the buttons of a window from right to left", "Mac: window buttons move to the other side after the next start")
def _(t):
    try:
        for language, side in (("ar", "right"), ("en", "left")):
            t.app.start({"InterfaceLanguage": language})
            # Its menu is in that language too, so it is not closed there.
            t.app.stop()
            t.app.launch()
            same(f"the red button with {language}", corner(t), side)
    finally:
        t.app.stop()
        for name in ("AppleTextDirection", "NSForceRightToLeftWritingDirection"):
            subprocess.run(["defaults", "delete", "com.jasperdevs.oddsnap", name], capture_output=True)


@check("the search in other languages", "Search hints are translated")
def _(t):
    for code in ("de", "fr"):
        words = of_part("more_pages", "words_of")(code)
        true("there is another word for it", words["Search settings"] != "Search settings")
        t.app.start({"InterfaceLanguage": code})
        t.app.run("settings")
        field = t.app.part(words[SEARCH], kind="AXTextField", seconds=12)
        same(f"the hint in {code}", str(field.now("AXPlaceholderValue")), words["Search settings"])


@check("the search of History stays", "The search bar stays while History scrolls", fresh=True, settings={"AutoIndexImages": False})
def _(t):
    past.begin(like(t), *(past.shot(f"many {n:02}.png", 60 + n) for n in range(40)))
    t.app.run("history")
    left, top, right, bottom = t.app.window("History", seconds=12).area
    bar = lambda: t.app.part("Screenshot history search", window="History").area
    cards = lambda: {part.name: part.area for part in t.app.parts("History") if part.name.lower().startswith("screenshot history item, ")}
    wait("the captures", cards, 10)
    time.sleep(0.6)
    place, first = bar(), cards()
    move((left + right * 2) // 3, (top + bottom * 2) // 3)
    for _ in range(3):
        wheel(-200)
    time.sleep(0.6)
    now = cards()
    true("the captures moved", all(now.get(name) != area for name, area in first.items()))
    same("where the search is", bar(), place)


# Controls

NAMED = ("AXCheckBox", "AXPopUpButton", "AXSlider", "AXTextField", "AXTextArea", "AXButton", "AXRadioButton", "AXMenuButton")


@check("every control has a name", "Mac: Apple's own controls have names for the screen reader")
def _(t):
    t.app.open_settings("General")
    count, without = 0, []
    for page in PAGES:
        t.app.go_to(page)
        for part in t.app.parts(page):
            # The three buttons of the window and the parts of a scroll bar have no name on any Mac, only a kind.
            if part.kind not in NAMED or not part.is_shown or str(ask(part.element, "AXSubrole") or "") in (
                    "AXCloseButton", "AXMinimizeButton", "AXFullScreenButton", "AXZoomButton", "AXIncrementArrow", "AXDecrementArrow", "AXIncrementPage", "AXDecrementPage"):
                continue
            count += 1
            if not part.names and not part.help and ask(part.element, "AXTitleUIElement") is None:
                without.append((page, part.kind, part.area))
    true(f"controls: {count}", count > 100)
    same("controls without a name", without, [])


@check("a list has a border under the mouse", "Mac: a list in a row has a border only under the mouse")
def _(t):
    t.app.open_settings("General")
    part = t.app.control("UI scale", kind="AXPopUpButton")
    away(t)
    alone = screen(part.area)
    move(*part.middle)
    wait("it looks different under the mouse", lambda: differs(alone, screen(part.area), 4) > 0.15, 3)
    away(t)
    wait("and then as before", lambda: differs(alone, screen(part.area), 4) < 0.01, 3)


@check("a button that deletes is red", "Mac: buttons that delete are red")
def _(t):
    def red(name):
        area = t.app.control(name, kind="AXButton").area
        away(t)
        seen = pixels(screen(area))
        return int((seen[..., 0] - seen[..., 1:].max(axis=-1) > 50).sum())

    t.app.open_settings("General")
    same("red in a button that deletes nothing", red("Export settings"), 0)
    found = red("Reset settings")
    true(f"red in the one that does: {found}", found > 25)


@check("a list with the keyboard", "Mac: a list opens with the keyboard")
def _(t):
    # As with "Keyboard navigation" in the settings of macOS.
    with for_every_program(t, "AppleKeyboardUIMode", 2):
        t.app.start({})
        t.app.open_settings("Previews")
        t.app.part(SEARCH, kind="AXTextField").click()
        write("UI scale")
        time.sleep(0.6)
        keys("enter")
        t.app.window("General")
        t.app.part("UI scale", kind="AXPopUpButton")
        time.sleep(0.6)
        keys("space")
        wait("the choices", t.app.rows)
        keys("down", "enter")
        saved(t, "UiScale", 1.1)
        wait("the menu is gone", lambda: not t.app.menu())


@check("Tab goes round", "Tab goes on and Shift+Tab back, around at the end")
def _(t):
    with for_every_program(t, "AppleKeyboardUIMode", 2):
        t.app.start({})
        t.app.open_settings("General")

        def after(press):
            keys(press, pause=0.12)
            return ask(t.app.element, "AXFocusedUIElement")

        seen = [after("tab")]
        for _ in range(60):
            now = after("tab")
            if now in seen:
                break
            seen.append(now)
        else:
            raise Fail("after 60 times Tab it was never around")
        lap = seen[seen.index(now):]
        true(f"on the way there are many controls: {len(lap)}", len(lap) > 5)
        true("back from the first is the last", after("shift+tab") == lap[-1])
        true("and then the one before it", after("shift+tab") == lap[-2])


@check("Left and Right from right to left", "Left and Right swap in lists and sliders", settings={"AutoIndexImages": False})
def _(t):
    def after_left(code):
        """What the volume is after Left, from 50."""
        t.app.start({"InterfaceLanguage": code, "SoundVolume": 50})
        t.app.run("settings")
        name = "Sound volume" if code == "en" else of_part("more_pages", "words_of")(code)["Sound volume"]
        t.app.part(name, kind="AXSlider", seconds=12)
        for _ in range(60):
            keys("tab", pause=0.12)
            focus = ask(t.app.element, "AXFocusedUIElement")
            if focus is not None and ask(focus, "AXRole") == "AXSlider":
                break
        else:
            raise Fail("Tab never came to the slider")
        same("it begins at", round(float(ask(focus, "AXValue"))), 50)
        keys("left", "left")
        time.sleep(0.6)
        return float(ask(focus, "AXValue"))

    with for_every_program(t, "AppleKeyboardUIMode", 2):
        found = {code: after_left(code) for code in ("en", "ar")}
    true(f"Left is less in English and more in Arabic: {found}", found["en"] < 50 < found["ar"])

    def copied():
        copy()
        keys("cmd+c")
        time.sleep(0.5)
        picture = copied_picture()
        return picture and picture.convert("RGB").getpixel((9, 9))

    red, green = (200, 40, 40), (40, 160, 60)
    for code, there, back in (("en", "right", "left"), ("ar", "left", "right")):
        past.begin(like(t), past.shot("one.png", 60, color=red), past.shot("two.png", 70, color=green), more={"InterfaceLanguage": code})
        t.app.run("history")
        wait("the window", lambda: [window for window in t.app.windows() if window.size[0] > 500], 12)
        time.sleep(1.5)
        for _ in range(20):
            if copied() == red:
                break
            keys("tab")
        else:
            raise Fail(f"in {code}, Tab never came to the first capture")
        keys(there)
        same(f"after {there} in {code}", copied(), green)
        keys(back)
        same(f"after {back} in {code}", copied(), red)


@check("the wheel in the settings", "5 wheel notches scroll 150 to 1500 pixels")
def _(t):
    t.app.open_settings("General")
    left, top, right, bottom = t.app.window("General").area
    part = t.app.part("UI scale", kind="AXPopUpButton")
    before = frame(part.element)[1]
    move((left * 2 + right * 3) // 5, (top + bottom) // 2)
    # On a Mac a notch is many small steps. Together these are as far as five notches.
    for _ in range(50):
        wheel(-10)
    time.sleep(0.8)
    moved = before - frame(part.element)[1]
    true(f"it went {moved} up", 150 * scale() <= moved <= 1500 * scale())


@check("where a drag begins", "A drag starts after 4 pixels")
def _(t):
    t.app.open_settings("Previews")
    # Copy is not on the preview at first.
    part = t.app.control("Save button", kind="AXButton")
    part.into_view()
    # A turn of the wheel tells macOS that there is a mouse, and then it gives the page a scroll bar with room of its own.
    time.sleep(1)
    part.area = frame(part.element)
    x, y = part.middle
    spots = lambda: [one.name for one in t.app.parts() if one.name.endswith(" spot")]

    def pull(points):
        """Presses the button, goes that far, and lets go while still on it."""
        move(x, y)
        mouse_down()
        for n in range(1, points + 1):
            move(x + n * scale(), y)
            time.sleep(0.03)
        mouse_up()
        time.sleep(1)

    same("spots at first", spots(), [])
    pull(3)
    true("after 3 pixels it was a click, and the free spots are shown", spots())
    click(x, y)
    wait("the next click puts it back", lambda: not spots(), 3)
    pull(8)
    same("after 8 pixels it was a drag, and no click", spots(), [])
    now = frame(t.app.part("Save button", kind="AXButton").element)
    # The next spot is a whole button away. A scroll bar that comes or goes moves all of the page by half of its width.
    true(f"where the button is: {now}, and before {part.area}", now[1] == part.area[1] and abs(now[0] - part.area[0]) <= 9 * scale())


@check("the icons of the pages", "General has a gear icon")
def _(t):
    from AppKit import NSBitmapImageRep, NSGraphicsContext, NSImage, NSImageSymbolConfiguration

    def shape(mask):
        """What is drawn, cut out and as large as all others."""
        rows, columns = numpy.flatnonzero(mask.max(axis=1) > 90), numpy.flatnonzero(mask.max(axis=0) > 90)
        true("something is drawn", len(rows) and len(columns))
        cut = mask[rows[0]:rows[-1] + 1, columns[0]:columns[-1] + 1]
        w, h = cut.shape[1], cut.shape[0]
        by = 40 / max(w, h)
        whole = Image.new("L", (40, 40))
        small = Image.fromarray(cut.clip(0, 255).astype("uint8")).resize((max(1, round(w * by)), max(1, round(h * by))))
        whole.paste(small, ((40 - small.width) // 2, (40 - small.height) // 2))
        found = pixels(whole.convert("RGB"))[..., 0].astype(float)
        return found - found.mean()

    def symbol(name):
        image = NSImage.imageWithSystemSymbolName_accessibilityDescription_(name, None)
        image = image.imageWithSymbolConfiguration_(NSImageSymbolConfiguration.configurationWithPointSize_weight_(15, 0))
        w, h = (round(one) + 4 for one in (image.size().width, image.size().height))
        rep = NSBitmapImageRep.alloc().initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel_(
            None, w, h, 8, 4, True, False, "NSDeviceRGBColorSpace", w * 4, 32)
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.setCurrentContext_(NSGraphicsContext.graphicsContextWithBitmapImageRep_(rep))
        image.drawInRect_(((2, 2), (w - 4, h - 4)))
        NSGraphicsContext.restoreGraphicsState()
        with Image.open(io.BytesIO(bytes(rep.TIFFRepresentation()))) as picture:
            return shape(numpy.asarray(picture.convert("RGBA"))[..., 3].astype(int))

    names = ("gearshape", "slider.horizontal.3", "display", "camera", "video", "clock.arrow.circlepath", "arrow.up.to.line", "info.circle", "wrench", "circle")
    drawn = {name: symbol(name) for name in names}
    # Another page is open, so neither row has the color of the chosen one.
    t.app.open_settings("OCR")
    away(t)
    for page, wanted in (("General", "gearshape"), ("Capture", "camera")):
        text = t.app.part(page, kind="AXStaticText")
        left, top, _, bottom = text.area
        middle = (top + bottom) // 2
        seen = pixels(screen((left - round(30 * scale()), middle - round(12 * scale()), left - round(5 * scale()), middle + round(12 * scale()))))
        far = abs(seen - seen[0, 0]).max(axis=-1)
        icon = shape(far * 255 // max(1, int(far.max())))
        alike = {name: round(float((icon * one).sum() / ((icon ** 2).sum() * (one ** 2).sum()) ** 0.5), 2) for name, one in drawn.items()}
        same(f"what the icon of {page} is most like, of {alike}", max(alike, key=alike.get), wanted)


@check("Control and a click", "Mac: Control+click is a right click")
def _(t):
    t.app.open_settings("Tools")
    part = t.app.control("Enable tool: Arrow", kind="AXCheckBox")
    # Beside the switch, on the row itself.
    left, _, right, _ = part.around
    found = []
    for held in (False, True):
        if held:
            key_down("ctrl")
        click(right - (right - left) // 3, part.middle[1], "left" if held else "right")
        if held:
            key_up("ctrl")
        found.append([row.name for row in wait("the menu of the row", t.app.rows)])
        keys("esc")
        wait("the menu is gone", lambda: not t.app.menu())
    same("both menus", found[1], found[0])
    true("it is that of a tool", "Move up" in found[0])


@check("small steps on a pin", "Small touchpad steps are added up")
def _(t):
    t.app.run("pin", str(made("steps.png", (400, 240), (30, 160, 90))))
    size = lambda: max(window.size[0] for window in t.app.panels())
    pin = wait("the pin", lambda: t.app.panel_of(400, 240))
    move(*pin.middle)
    time.sleep(0.4)
    before = size()
    # One step is 50 points.
    for _ in range(2):
        wheel(20)
    time.sleep(0.4)
    same("after 40 points", size(), before)
    wheel(20)
    wait("it is larger after 60 points", lambda: size() > before, 2)


# Text fields

def field(t, text):
    """The one for names of files, with this in it."""
    t.app.open_settings("Capture")
    part = t.app.control(FIELD, kind="AXTextField")
    part.click()
    keys("cmd+a")
    write(text)
    wait(f"{text!r} is in the field", lambda: part.now() == text, 3)
    time.sleep(1)  # as above, for the scroll bar
    part.area = frame(part.element)
    return part


def seen_after(part, seconds=1.0):
    """What is selected from now on, each time it is something else, and after how many seconds."""
    began, found = time.time(), []
    while time.time() < began + seconds:
        now = str(part.now("AXSelectedText") or ""), str(part.now("AXSelectedTextRange") or "")[-40:]
        if not found or found[-1][1:] != now:
            found.append((round(time.time() - began, 2), *now))
        time.sleep(0.03)
    return found


def is_chosen(part, what, wanted):
    """What is selected, by what the field says and by what Command+C copies."""
    said = lambda: str(part.now("AXSelectedText") or "")
    try:
        wait(what, lambda: said().strip() == wanted, 3)
    except Fail as why:
        focus = ask(ask(AX.AXUIElementCreateSystemWide(), "AXFocusedApplication") or part.element, "AXFocusedUIElement")
        has_it = focus is not None and ask(focus, "AXDescription")
        raise Fail(f"{why}: {said()!r} is selected, not {wanted!r}; {part.now()!r} is in it, at {frame(part.element)} and before at {part.area}; "
                   f"the pointer is at {pointer()}, and the keys go to {has_it!r}") from None
    copy()
    keys("cmd+c")
    if wanted:
        wait(f"{what} is copied", lambda: (copied_text() or "").strip() == wanted, 3)
    else:
        time.sleep(0.4)
        same(f"{what}: what is copied", copied_text(), None)


@check("selecting in a field", "Double click selects a word (OddSnap.Toolkit", "Triple click selects the line", "Shift+click selects up to there", "Dragging selects (OddSnap.Toolkit", "Tab into a field of one line selects all")
def _(t):
    text = "first second third"
    part = field(t, text)
    left, _, right, _ = part.area
    y, start, end = part.middle[1], left + round(6 * scale()), right - round(8 * scale())

    def pause():
        # Or macOS counts the next click to those before.
        time.sleep(0.8)

    pause()
    click(left + round(12 * scale()), y, times=2)
    seen = seen_after(part)
    try:
        is_chosen(part, "two clicks", "first")
    except Fail as why:
        # Whether it was never selected, or did not stay so.
        raise Fail(f"{why}; since the clicks: {seen}") from None
    pause()
    click(left + round(12 * scale()), y, times=3)
    is_chosen(part, "three clicks", text)
    pause()
    click(start, y)
    is_chosen(part, "one click", "")
    pause()
    key_down("shift")
    click(end, y)
    key_up("shift")
    is_chosen(part, "a click with Shift", text)
    pause()
    click(end, y)
    pause()
    drag(end, y, left + round(60 * scale()), y)
    found = wait("dragging selects", lambda: part.now("AXSelectedText"), 3)
    true(f"dragging: {found!r}", text.endswith(found) and 3 < len(found) < len(text))
    is_chosen(part, "dragging", found.strip())
    keys("cmd+right")
    is_chosen(part, "at the end", "")
    keys("shift+tab")
    time.sleep(0.3)
    keys("tab")
    is_chosen(part, "Tab goes into it", text)


@check("Command in a field", "Command with Left or Right goes to the end of the line", "Command with Up or Down goes to the start or end of the text", "Command+Backspace deletes to the start of the line")
def _(t):
    part = field(t, "one two")
    for press, letter, wanted in (("cmd+left", "a", "aone two"), ("cmd+right", "b", "aone twob"), ("cmd+up", "c", "caone twob"), ("cmd+down", "d", "caone twobd")):
        keys(press)
        write(letter)
        wait(f"{wanted!r} after {press}", lambda: part.now() == wanted, 3)
    keys("option+left", "cmd+back")
    wait("what is before the last word is gone", lambda: part.now() == "twobd", 3)
    saved(t, "FileNameTemplate", "twobd")


@check("a button beside a field", "Mac: clicking a button does not move the keyboard focus")
def _(t):
    part = field(t, "ab")
    keys("left")
    t.app.control("Width", kind="AXButton").click()
    # Without the keyboard in the field it would come at the end.
    wait("the tag is where the text was being written", lambda: part.now() == "a-{w}b", 3)
    write("x")
    wait("the keys still go into the field", lambda: part.now() == "a-{w}xb", 3)


@check("undo in a field that OddSnap filled", "Text the app put in itself cannot be undone", settings={"FileNameTemplate": "from the file"})
def _(t):
    t.app.open_settings("Capture")
    part = t.app.control(FIELD, kind="AXTextField")
    part.click()
    keys("cmd+z", "cmd+z")
    time.sleep(0.4)
    same("what OddSnap wrote is still there", part.now(), "from the file")
    keys("cmd+a")
    write("mine")
    wait("something else is in it", lambda: part.now() == "mine", 3)
    keys(*["cmd+z"] * 8)
    time.sleep(0.4)
    same("only what was typed is undone", part.now(), "from the file")


@check("the cross in the search", "A field can have a button that empties it")
def _(t):
    t.app.open_settings("General")
    part = t.app.part(SEARCH, kind="AXTextField")
    part.click()
    write("volume")
    wait("it is in the field", lambda: part.now() == "volume", 3)
    crosses = lambda: sorted((frame(child) for child in ask(part.element, "AXChildren") or () if ask(child, "AXRole") == "AXButton"), key=lambda area: area[0])
    left, top, right, bottom = wait("the buttons in the field", crosses)[-1]
    true("it is at the end of the field", left > part.middle[0])
    click((left + right) // 2, (top + bottom) // 2)
    wait("the field is empty", lambda: not part.now(), 3)
    t.app.part("Previews", kind="AXStaticText")


@check("a password", "A password cannot be cut or copied", "A password shows as dots")
def _(t):
    t.app.open_settings("OCR")
    part = t.app.control("Google Translate API key", kind="AXTextField")
    part.click()
    left, top, right, bottom = part.area
    inside = (left + 5, top + 4, right - 5, bottom - 4)

    def look():
        away(t)
        return pixels(screen(inside))

    # The cursor alone, which comes and goes, is less than this.
    other = lambda one, two: int((abs(one - two).max(axis=-1) > 40).sum())
    limit = round(45 * scale() ** 2)
    empty = look()
    write("WWWWWW")
    wide = look()
    true(f"there is something: {other(empty, wide)}", other(empty, wide) > limit)
    keys("cmd+a")
    write("iiiiii")
    narrow = look()
    true(f"wide and narrow letters look the same: {other(wide, narrow)}", other(wide, narrow) <= limit)
    copy("something else")
    keys("cmd+a", "cmd+c")
    time.sleep(0.4)
    same("what is copied", copied_text(), "something else")
    keys("cmd+x")
    time.sleep(0.4)
    same("what is copied after cutting", copied_text(), "something else")
    keys("cmd+right")
    true("it is still in the field", other(look(), narrow) <= limit)
