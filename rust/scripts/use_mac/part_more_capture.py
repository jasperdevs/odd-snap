"""More of what people do while capturing: codes, text, colors, private info, the size and the magnifier, the quick toolbar,
and then the previews, pins, recent captures and History.

Most checks are those of Windows (../use), so that they are written once. `borrow` takes them, and `LikeWindows` lets them
find on a Mac what they look for: the names of parts, the keys, the windows. The other parts named "more" use it too.

Started by itself it shows a picture above the page: part_more_capture.py <file> <left> <top>
"""
import sys

if __name__ == "__main__":
    from AppKit import (NSApplication, NSBackingStoreBuffered, NSBitmapImageRep, NSColor, NSFloatingWindowLevel, NSMakeRect, NSScreen, NSView, NSWindow)
    from Foundation import NSData
    import Quartz
    from PIL import Image

    picture = Image.open(sys.argv[1]).convert("RGBA")
    left, top = map(int, sys.argv[2:4])
    main = NSScreen.screens()[0]
    scale, (w, h) = main.backingScaleFactor(), picture.size
    data = picture.tobytes()
    # In the colors of the monitor, so that macOS changes none of them.
    image = Quartz.CGImageCreate(w, h, 8, 32, w * 4, Quartz.CGDisplayCopyColorSpace(Quartz.CGMainDisplayID()), Quartz.kCGImageAlphaNoneSkipLast,
                                 Quartz.CGDataProviderCreateWithCFData(NSData.dataWithBytes_length_(data, len(data))), None, False, Quartz.kCGRenderingIntentDefault)

    class Shown(NSView):
        def drawRect_(self, _):
            from AppKit import NSGraphicsContext
            context = NSGraphicsContext.currentContext().CGContext()
            Quartz.CGContextSetInterpolationQuality(context, Quartz.kCGInterpolationNone)
            Quartz.CGContextDrawImage(context, self.bounds(), image)

    app = NSApplication.sharedApplication()
    # Without an icon in the Dock, and it does not take the keyboard.
    app.setActivationPolicy_(1)
    area = NSMakeRect(left / scale, main.frame().size.height - (top + h) / scale, w / scale, h / scale)
    window = NSWindow.alloc().initWithContentRect_styleMask_backing_defer_(area, 0, NSBackingStoreBuffered, False)
    window.setColorSpace_(main.colorSpace())
    window.setHasShadow_(False)
    window.setLevel_(NSFloatingWindowLevel)
    window.setContentView_(Shown.alloc().initWithFrame_(NSMakeRect(0, 0, w / scale, h / scale)))
    window.orderFrontRegardless()
    app.run()
    sys.exit()

import ctypes
import datetime
import types

import base
from base import *
from base import front as front_program

# Checks of Windows on a Mac

KINDS = {
    "button": ("AXButton",), "menu item": ("AXMenuItem", "AXPopUpButton"), "text": ("AXStaticText",), "edit": ("AXTextField", "AXTextArea"), "check box": ("AXCheckBox",),
    "slider": ("AXSlider",), "combo box": ("AXPopUpButton",),
}
NAME_OF_KIND = {"AXButton": "button", "AXMenuItem": "menu item", "AXStaticText": "text", "AXTextField": "edit", "AXTextArea": "edit", "AXCheckBox": "check box", "AXSlider": "slider",
                "AXPopUpButton": "combo box", "AXImage": "image"}
TITLED = 1 | 2 | 4 | 8
SAME_KEYS = {"ctrl": "cmd", "alt": "option", "win": "ctrl"}
# On Windows these are switches in a small window, and here they are rows of a menu.
ROWS = {"Search file names": "File name", "Search OCR text": "OCR text", "Exact match search": "Exact match"}
# What another key does here.
OTHER_KEYS = {"ctrl+y": "cmd+shift+z", "ctrl+home": "cmd+up", "ctrl+end": "cmd+down"}


class PartLike:
    """A part with the words that the checks of Windows have for it."""

    def __init__(self, part):
        self.part, self.name, self.window, self.area, self.is_shown = part, part.name, part.window or "OddSnap", part.area, part.is_shown
        self.kind = NAME_OF_KIND.get(part.kind, part.kind)
        self.left, self.top, self.right, self.bottom = part.area
        self.middle = part.middle

    @property
    def value(self):
        value = self.part.now()
        return None if value is None else str(value)

    @property
    def number(self):
        return float(self.part.now())

    def has(self, word):
        # A row of a menu has a sign instead of a value.
        return {"on": lambda: bool(self.part.now("AXMenuItemMarkChar")) if self.part.kind == "AXMenuItem" else self.part.is_on, "chosen": lambda: self.part.is_on, "disabled": lambda: not self.part.is_enabled,
                "keyboard": lambda: bool(self.part.now("AXFocused"))}[word]()

    def click(self, button="left", times=1):
        self.part.click(button, times)

    def __repr__(self):
        return repr(self.part)


class AppLike:
    """OddSnap, asked in the way of Windows. What is not here is the same."""

    def __init__(self, app):
        object.__setattr__(self, "app", app)

    def __getattr__(self, name):
        return getattr(self.app, name)

    def __setattr__(self, name, value):
        setattr(self.app, name, value)

    def windows(self, title=None):
        # What is drawn by hand often has no title, and the settings have that of their page.
        return [window for window in self.app.windows() if title is None or (window.title or "OddSnap") == title or title == "Settings" and window.title in PAGES]

    def window(self, title, seconds=8.0):
        return wait(f"a window {title!r}", lambda: self.windows(title), seconds)[0]

    def no_window(self, title, seconds=6.0):
        wait(f"no window {title!r}", lambda: not self.windows(title), seconds)

    def _parts(self, window=None):
        if window == "Settings":
            return [part for part in self.app.parts() if part.window in PAGES]
        return self.app.parts("" if window == "OddSnap" else window)

    def parts(self, window=None):
        return [PartLike(part) for part in self._parts(window)]

    def text(self, window=None):
        # A card of History is a button that says more than its name.
        return "\n".join(name for part in self._parts(window) for name in [*part.names, *([str(part.value)] if part.kind == "AXButton" and part.value else [])])

    def find(self, *names, window=None, kind=None):
        if names[0] in ROWS:
            names, kind = (ROWS[names[0]],), "menu item"
        # The rows of a menu are not in any window.
        rows = self.app.rows() if kind == "menu item" else []
        return next((PartLike(part) for part in [*rows, *self._parts(window)] if part.is_shown and part.is_named(*names) and (kind is None or part.kind in KINDS[kind])), None)

    def part(self, *names, window=None, kind=None, seconds=6.0):
        return wait(f"a part {' or '.join(names)}", lambda: self.find(*names, window=window, kind=kind), seconds)

    def press(self, *names, window=None, kind=None, seconds=6.0):
        part = self.part(*names, window=window, kind=kind, seconds=seconds)
        part.click()
        time.sleep(0.3)
        return part

    def rows(self):
        return [PartLike(part) for part in self.app.rows()]

    def menu(self):
        """All menus that are open. macOS has one window for them."""
        found = self.app.menu()
        return [found] if found else []

    def messages(self):
        """Title and text of each small window that can be closed."""
        cards = {}
        for part in self.app.parts():
            if part.window == "" and part.name:
                cards.setdefault(part.around, []).append(part)
        said = [[part.name for part in card if part.kind == "AXStaticText"] for card in cards.values()
                if any(part.is_named("Close notification", "Close preview") for part in card)]
        return [(texts[0], texts[1] if len(texts) > 1 else "") for texts in said if texts]

    def message(self, title, seconds=8.0):
        return wait(f"the message {title!r}", lambda: next(((text or " ") for one, text in self.messages() if one == title), None), seconds)

    def preview(self, seconds=8.0):
        return self.part("Toast preview image", seconds=seconds)


class LikeWindows:
    """What a check gets, for one of Windows."""

    def __init__(self, t):
        object.__setattr__(self, "t", t)
        object.__setattr__(self, "app", AppLike(t.app))

    def __getattr__(self, name):
        return getattr(self.t, name)

    def __setattr__(self, name, value):
        setattr(self.t, name, value)

    def snap(self, name):
        """There is a picture of the end of each check already."""


def look_now(handle):
    """The window as it is now. None when it is not on the screen."""
    return next((window for window in windows_of() if window.handle == handle), None)


def there(handle):
    window = look_now(handle)
    if window is None:
        raise Fail(f"the window {handle} is gone")
    return window


def title_height():
    from AppKit import NSMakeRect, NSWindow
    whole = NSWindow.frameRectForContentRect_styleMask_(NSMakeRect(0, 0, 100, 100), TITLED)
    return round((whole.size.height - 100) * scale())


def inside_of(handle):
    """Left, top, width, height without the title."""
    window = there(handle)
    left, top, right, bottom = window.area
    title = title_height() if window.title and ask(element_of(handle), "AXCloseButton") is not None else 0
    return left, top + title, right - left, bottom - top - title


def element_of(handle):
    """The same window for a screen reader."""
    # It is on the screen a moment before macOS has it in this list, and may still move to its place.
    end = time.time() + 3
    while True:
        window = there(handle)
        found = [one for one in ask(AX.AXUIElementCreateApplication(window.process), "AXWindows") or () if frame(one) == window.area]
        if found or time.time() > end:
            break
        time.sleep(0.05)
    if len(found) > 1:
        # Some lie right on top of each other. macOS knows their numbers, but has no name for the question in Python.
        import objc
        tell = ctypes.CDLL("/System/Library/Frameworks/ApplicationServices.framework/Frameworks/HIServices.framework/HIServices")._AXUIElementGetWindow
        tell.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_uint32)]
        for one in found:
            number = ctypes.c_uint32()
            if tell(objc.pyobjc_id(one), ctypes.byref(number)) == 0 and number.value == handle:
                return one
    return true(f"the window {window.title!r} for a screen reader", found)[0]


def front():
    """The window that has the keyboard, by its number."""
    process = front_program()
    return next((window.handle for window in windows_of(process) if window.level == 0), None) if process else None


def to_front(handle):
    if front() != handle:
        there(handle)
        element = element_of(handle)
        AX.AXUIElementPerformAction(element, "AXRaise")
        left, top, right, _ = there(handle).area
        # Its title, where nothing else is.
        click(left + (right - left) * 3 // 4, top + title_height() // 2)
        wait("the window has the keyboard", lambda: front() == handle, 4)
        time.sleep(0.2)


def press_corner(handle, name):
    """The red or the yellow button."""
    left, top, right, bottom = frame(true(name, ask(element_of(handle), name)))
    click((left + right) // 2, (top + bottom) // 2)
    time.sleep(0.2)


def resize(handle, left, top, w, h, _=True):
    element, by = element_of(handle), scale()
    for name, kind, value in (("AXSize", AX.kAXValueCGSizeType, Quartz.CGSizeMake(w / by, h / by)), ("AXPosition", AX.kAXValueCGPointType, Quartz.CGPointMake(left / by, top / by))):
        AX.AXUIElementSetAttributeValue(element, name, AX.AXValueCreate(kind, value))
    time.sleep(0.3)


WIN32GUI = SimpleNamespace(
    IsWindow=lambda handle: look_now(handle) is not None, IsWindowVisible=lambda handle: look_now(handle) is not None, IsIconic=lambda handle: look_now(handle) is None,
    GetWindowRect=lambda handle: there(handle).area, ClientToScreen=lambda handle, at: (inside_of(handle)[0] + at[0], inside_of(handle)[1] + at[1]),
    GetClientRect=lambda handle: (0, 0, *inside_of(handle)[2:]), PostMessage=lambda handle, *_: press_corner(handle, "AXCloseButton"), MoveWindow=resize,
    ShowWindow=lambda handle, _: press_corner(handle, "AXMinimizeButton"),
)
WIN32CON = SimpleNamespace(WM_CLOSE=16, SW_MINIMIZE=6)


def key_like(press):
    if press in OTHER_KEYS:
        return OTHER_KEYS[press]
    *held, last = press.split("+") if not press.endswith("+") else [*press[:-1].strip("+").split("+"), "+"]
    return "+".join([*(SAME_KEYS.get(one, one) for one in held if one), SAME_KEYS.get(last, last)])


def keys_like(*presses, pause=0.1):
    keys(*map(key_like, presses), pause=pause)


def key_down_like(key):
    key_down(SAME_KEYS.get(key, key))


def key_up_like(key):
    key_up(SAME_KEYS.get(key, key))


def wheel_like(clicks):
    """Steps of a mouse with a wheel."""
    for _ in range(abs(round(clicks))):
        event = Quartz.CGEventCreateScrollWheelEvent(None, Quartz.kCGScrollEventUnitLine, 1, 1 if clicks > 0 else -1)
        base._post(event)
        time.sleep(0.02)
    time.sleep(0.05)


def drag_like(x, y, right, bottom, held=(), release=True, steps=12, button="left"):
    move(x, y)
    mouse_down(button)
    for key in held:
        key_down_like(key)
    for n in range(1, steps + 1):
        move(x + (right - x) * n / steps, y + (bottom - y) * n / steps)
    time.sleep(0.04)
    if release:
        mouse_up(button)
        for key in held:
            key_up_like(key)


def is_like(one, other, by=2):
    """The monitor may change a color by up to 4, as for the page."""
    one, other = pixels(one), pixels(other)
    return one.shape == other.shape and bool((abs(one - other) <= max(by, 4)).all())


def work_area():
    """Without the menu bar and the Dock: left, top, right, bottom."""
    main = NSScreen.screens()[0]
    whole, free = main.frame().size, main.visibleFrame()
    top = whole.height - free.origin.y - free.size.height
    return tuple(round(value * scale()) for value in (free.origin.x, top, free.origin.x + free.size.width, top + free.size.height))


def panel_now():
    """Whether a window of macOS for files is open."""
    if any("panel" in window.program.lower() and window.size[0] > 300 * scale() for window in windows_of()):
        return True
    process = front_program()
    windows = ask(AX.AXUIElementCreateApplication(process), "AXWindows") or () if process else ()
    inside = [one for window in windows for one in (window, *(child for child in ask(window, "AXChildren") or () if ask(child, "AXRole") == "AXSheet"))]
    return any(str(ask(one, "AXIdentifier") or "").startswith(("open-panel", "save-panel")) for one in inside)


def the_panel(seconds=10):
    wait("the window of macOS for a file", panel_now, seconds)
    time.sleep(1.2)


def no_panel(seconds=10):
    wait("that window is gone", lambda: not panel_now(), seconds)
    time.sleep(0.4)


def go_to_path(path):
    keys("cmd+shift+g")
    time.sleep(0.9)
    write(str(path))
    time.sleep(0.5)
    keys("enter")
    time.sleep(0.9)


def file_window(t, path, seconds=10):
    """Answers the window of macOS for a file with this one. Without `path` it is right as it is."""
    the_panel(seconds)
    if path is not None:
        go_to_path(path)
    keys("enter")
    no_panel(seconds)


def save_as(path):
    """Answers the window for saving: the name, and then the folder."""
    the_panel()
    keys("cmd+a")
    write(Path(path).name)
    time.sleep(0.3)
    go_to_path(Path(path).parent)
    keys("enter")
    no_panel()


def letters(_, size):
    """A font of macOS for the one of Windows."""
    from PIL import ImageFont
    return ImageFont.truetype("/System/Library/Fonts/Supplemental/Arial.ttf", size)


SAME_HERE = dict(
    win32gui=WIN32GUI, win32con=WIN32CON, win32clipboard=None, user32=SimpleNamespace(keybd_event=lambda *_: None, SetForegroundWindow=to_front), kernel32=None, ctypes=ctypes, wintypes=None,
    keys=keys_like, key_down=key_down_like, key_up=key_up_like, wheel=wheel_like, drag=drag_like, front=front, to_front=to_front, is_like=is_like, work_area=work_area,
    ImageFont=SimpleNamespace(truetype=letters), file_window=file_window,
)
_taken = {}


def in_colors_of_the_screen(module, *names):
    """These checks look for the exact colors of the page, so they take them from the screen and not from its pattern."""
    for one in CHECKS:
        if one.name in names:
            def act(t, act=one.act):
                page = pixels(screen())
                module.pattern = lambda area: page[area[1]:area[3], area[0]:area[2]]
                act(t)
            one.act = act


def borrow(part, names, without=(), **other):
    """Takes these checks from ../use/part_<part>.py. `other` stands for what is another thing here: functions and values of
    that file, by name. Lines that are not for a Mac are left out, and those in `without`. Gives the module."""
    name = f"part_{part}"
    if name in _taken:
        module, new = _taken[name]
    else:
        file = HERE.parent / "use" / f"{name}.py"
        before, own, module = len(CHECKS), dict(sys.modules), types.ModuleType(name)
        module.__file__ = str(file)
        for stub in ("winreg", "win32file", "win32print", "win32com", "win32com.client", "win32com.server", "win32com.server.util", "pythoncom", "win32api", "win32process",
                     "win32clipboard", "win32gui", "win32con"):
            sys.modules[stub] = types.ModuleType(stub)
            sys.modules[stub].__getattr__ = lambda _: None
        base._open_clipboard = getattr(base, "_open_clipboard", None)
        os.environ.setdefault("APPDATA", str(WORK / "appdata"))
        module.__dict__.update(SAME_HERE)
        # What it takes from others of its folder is what was taken from them here.
        sys.modules.update({other_name: taken for other_name, (taken, _) in _taken.items()}, **{name: module})
        path = sys.path[:]
        try:
            exec(compile(file.read_text(encoding="utf-8"), str(file), "exec"), module.__dict__)
        finally:
            sys.path[:] = path
            for one in [*sys.modules]:
                if one.startswith(("part_", "win32", "winreg", "pythoncom")):
                    del sys.modules[one]
            sys.modules.update({one: thing for one, thing in own.items() if one not in sys.modules})
        new, CHECKS[before:] = {one.name: one for one in CHECKS[before:]}, []
        module.__dict__.update(SAME_HERE)
        _taken[name] = module, new
        if hasattr(module, "Editor"):
            module.Editor.K = round(scale()) if sys.platform == "darwin" else 1
    module.__dict__.update(other)
    lines = features()
    for one_name in names:
        if one_name not in new:
            raise SystemExit(f"{name} has no check {one_name!r}")
        one = new[one_name]
        one.covers = [begins for begins in one.covers if begins not in without and all(is_for_mac(line) for line in lines if line.startswith(begins))]
        if str(one.settings.get("SaveDirectory", "")).startswith("Q:"):
            one.settings = one.settings | {"SaveDirectory": "/System/nowhere"}
        one.act = lambda t, act=one.act: act(LikeWindows(t))
        CHECKS.append(one)
    return module


# Codes, text, colors and private info

class Shown:
    """A picture above the page. The page keeps the keyboard. `place` is where it is: at the wanted place, or as far to the
    left as it has to be to fit."""

    def __init__(self, t, picture, at=(300, 200)):
        picture, step = picture.convert("RGB"), round(scale())
        # On a sharp screen a window has a whole number of points, or it is moved by a pixel.
        whole = Image.new("RGB", tuple(-(-side // step) * step for side in picture.size), picture.getpixel((picture.width - 1, picture.height - 1)))
        whole.paste(picture)
        self.app, self.page, self.picture = t.app, t.page, whole
        picture, at = whole, (at[0], max(at[1], round(34 * scale())))
        w, h = monitor()
        true(f"a picture of {picture.size} fits", picture.width <= w - 40 and picture.height <= h - 140)
        x, y = min(at[0], w - 20 - picture.width), min(at[1], h - 80 - picture.height)
        self.place = (x, y, x + picture.width, y + picture.height)

    def __enter__(self):
        file = WORK / f"shown-{time.time_ns()}.png"
        self.picture.save(file)
        # The pointer is in pictures of the screen too, and often still where the last picture ended.
        move(max(4, self.place[0] - 30), self.place[1] + 20)
        self.process = subprocess.Popen([sys.executable, __file__, str(file), *map(str, self.place[:2])])

        def is_there():
            self.nothing_above()
            return is_like(screen(self.place), self.picture)

        try:
            wait("the picture is on the screen", is_there, 20)
        except Fail as why:
            wrong = numpy.argwhere(abs(pixels(screen(self.place)) - pixels(self.picture)).max(axis=-1) > 4)
            where = f"{len(wrong)} pixels are others, from {wrong.min(axis=0)[::-1]} to {wrong.max(axis=0)[::-1]} in it" if len(wrong) else "now it is"
            self.__exit__()
            raise Fail(f"{why} at {self.place}: {where}; the pointer is at {pointer()}") from None
        except Exception:
            self.__exit__()
            raise
        return self

    def nothing_above(self):
        """On this small screen the message about the picture before can lie over it."""
        left, top, right, bottom = self.place
        if any(one.area[0] < right and one.area[2] > left and one.area[1] < bottom and one.area[3] > top for one in self.app.panels()):
            cross = self.app.find("Close notification", "Close preview")
            if cross:
                cross.click()
                move(max(4, left - 30), top + 20)
                time.sleep(0.3)

    def __exit__(self, *_):
        self.process.kill()
        self.process.wait()


def read_here(t, picture, at=(300, 200)):
    """The text that is copied, with the ends of lines as Windows has them."""
    copy()
    with Shown(t, picture, at) as shown:
        reading.take(t, "text", shown.place)
        return "\r\n".join(wait("the text is copied", copied_text, 20).splitlines())


def private_page(rows, size=20):
    """As on Windows, but it fits on this screen. The three texts of a row are 40 pixels apart."""
    from PIL import ImageDraw
    font = letters("", size)
    picture = Image.new("RGB", (900, len(rows) * 58 + 40), reading.PAPER)
    draw, places = ImageDraw.Draw(picture), []
    for n, row in enumerate(rows):
        left, found = 40.0, []
        for text in row:
            draw.text((left, 24 + n * 58), text, font=font, fill=reading.INK)
            found.append(draw.textbbox((left, 24 + n * 58), text.strip(), font=font))
            left += font.getlength(text) + (0 if text.endswith(" ") else 40)
        places.append([tuple(round(side) for side in place) for place in found])
    return picture, places


CODES = ["QR", "Aztec", "Data Matrix", "PDF417", "Code 128", "Code 39", "Code 93", "Codabar", "ITF", "EAN-13", "EAN-8", "UPC-A", "UPC-E"]
reading = borrow("reading", [
    *(f"a code: {kind}" for kind in CODES), "codes that are turned", "light codes on dark", "a long text in a code", "the message has a clean code",
    "text of several sizes and colors", "paragraphs and indents", "nothing to read", "texts in history, or not", "the lens",
    "private info stays by default", "private info is painted over", "keys and what follows a password", "passwords in four languages", "numbers that are not private",
    "the cover", "names have to be typed in", "own words", "own words with mistakes",
# macOS says a little more roughly where a word is, and now and then gives one the place of its whole line.
], MOST_AROUND=0.8, MOST_BESIDE=1, Shown=Shown, read=read_here, private_page=private_page, font=lambda size: letters("", size))
in_colors_of_the_screen(reading, "the lens")
READ = reading.READ


@check("no code in a picture", "Message \"Reading code...\" while it works", "Nothing: \"No QR/barcode found\"", settings=READ)
def _(t):
    app = AppLike(t.app)
    before = len(t.app.history("code_entries"))
    noise = numpy.random.default_rng(3).integers(0, 256, (45, 75, 3), numpy.uint8).repeat(12, axis=0).repeat(12, axis=1)
    with Shown(t, Image.fromarray(noise), (40, 80)) as shown:
        reading.take(t, "scan", shown.place)
        said = set()

        def ends():
            said.update(app.messages())
            return ("Scan", "No QR/barcode found") in said
        wait("the message that there is no code", ends, 90)
        true(f"while it works: {said}", ("Scan", "Reading code...") in said)
    same("the clipboard", clipboard_kinds(), [])
    same("history", len(t.app.history("code_entries")), before)


@check("English beside another language", "Mac: reads English as second language", settings=READ | {"OcrLanguageTag": "ru-RU", "OcrAutoCopyToClipboard": True})
def _(t):
    russian = "\u0411\u043e\u043b\u044c\u0448\u043e\u0439 \u0433\u043e\u0440\u043e\u0434 \u0443 \u0440\u0435\u043a\u0438"
    found = read_here(LikeWindows(t), reading.text_picture([russian, reading.FOX]))
    # Read as English alone, the Russian line has no such letters.
    same("both lines", found.splitlines(), [russian, reading.FOX])


@check("the text in its window", "Text opens in a window by default", "Text can be edited", "Shows the number of characters", "\"Copy text\" copies it, with a sound and a message", settings=READ)
def _(t):
    app, text = AppLike(t.app), reading.FOX
    with Shown(t, reading.text_picture([text])) as shown:
        reading.take(t, "text", shown.place)
        app.window(reading.WINDOW, 20)
    field = lambda: app.part("Recognized text", window=reading.WINDOW)
    wait("the text", lambda: (field().value or "").strip() == text)
    same("the clipboard", clipboard_kinds(), [])
    wait("how many", lambda: f"{len(text)} characters" in app.text(reading.WINDOW))
    field().click()
    keys("cmd+down")
    write(" and more")
    wait("how many more", lambda: f"{len(text) + 9} characters" in app.text(reading.WINDOW))
    app.press("Copy text", window=reading.WINDOW)
    same("copied", wait("a text", copied_text), text + " and more")
    same("the message", app.message("Copied"), text + " and more")
    true("the window stays", app.windows(reading.WINDOW))


@check("an empty text in its window", "Empty text: \"Nothing to copy\"", "Esc closes it (UI/OcrResultWindow", settings=READ)
def _(t):
    app = AppLike(t.app)
    with Shown(t, reading.text_picture([reading.FOX])) as shown:
        reading.take(t, "text", shown.place)
        app.window(reading.WINDOW, 20)
    time.sleep(0.5)
    app.part("Recognized text", window=reading.WINDOW).click()
    keys("cmd+a", "delete")
    app.press("Copy text", window=reading.WINDOW)
    wait("it says so", lambda: "Nothing to copy" in app.text())
    same("the clipboard", copied_text(), None)
    app.part("Recognized text", window=reading.WINDOW).click()
    keys("esc")
    app.no_window(reading.WINDOW)


@check("the color of single pixels", "Click takes the colour exactly under the mouse", "Colour is copied as RRGGBB, without #", settings=READ)
def _(t):
    colors = lambda: [row["hex"].lstrip("#").upper() for row in t.app.history("color_entries")]
    for x, y in ((777, 555), (778, 555), (3, 600), (1010, 420)):
        # The mouse is in the picture of the screen too.
        move(300, 300)
        time.sleep(0.3)
        wanted = hex_at(x, y)
        copy()
        t.app.capture("color")
        click(x, y)
        t.app.no_overlay()
        found = wait("a color is copied", copied_text).upper()
        true(f"at {x}, {y}: {found} is about {wanted}", is_color(found, wanted))
        wait("history has it", lambda: found in colors())


# The capture screen

@check("a drag from every end of the screen")
def _(t):
    w, h = monitor()
    for n, (begins, ends) in enumerate((((0, 200), (300, 500)), ((w - 1, 200), (w - 400, 500)), ((400, h - 1), (700, h - 400)), ((400, 0), (700, 400)), ((w - 1, h - 1), (w - 500, h - 500)))):
        t.app.capture()
        drag(*begins, *ends)
        picture = t.picture(count=n + 1)
        wanted = tuple(abs(one - other) for one, other in zip(begins, ends))
        true(f"from {begins} to {ends}: {picture.size} is about {wanted}", all(abs(one - other) <= 2 * scale() for one, other in zip(picture.size, wanted)))
        t.app.calm()


def darkness(before):
    """How much is left of a pixel outside of the area."""
    area = (100, 600, 250, 740)
    now, old = pixels(screen(area)), pixels(before.crop(area))
    bright = old > 120
    return float(numpy.median(now[bright] / old[bright]))


overlay = borrow("overlay", [
    "where the size is shown", "what the magnifier shows", "the magnifier at the end of a straight line", *(f"the menu and a tooltip with the bar at the {side}" for side in ("bottom", "left")),
    "the quick toolbar opens and closes", "the quick toolbar has no shortcut at first", "the keyboard in the quick toolbar", "the order of the quick toolbar", "Fullscreen in the quick toolbar",
], darkness=darkness)
in_colors_of_the_screen(overlay, "what the magnifier shows", "the magnifier at the end of a straight line")


@check("which tools have a magnifier", "Shown only in tools that need exact places", "Hidden over the bar and its menus", settings=overlay.MAGNIFIER)
def _(t):
    before = screen()
    t.app.capture()
    overlay.point_at(600, 500)
    true("with Rectangle", overlay.has_lens(before, 600, 500))
    x, y = t.app.part("Text").middle
    overlay.point_at(x, y, 0.8)
    # Below the bar, and beside the tooltip.
    low = max(part.area[3] for part in t.app.parts() if part.is_named("Text"))
    area = (x + 70, low + 60, x + 120, low + 100)
    true("not over the bar", differs(before.crop(area), screen(area)) < 0.01)
    for name, shows in (("Line", True), ("Circle", True), ("Blur", True), ("Ruler", True), ("Draw", False), ("Step number", False), ("Text", False)):
        t.app.tool(name)
        overlay.point_at(500, 500)
        same(f"the magnifier with {name}", overlay.has_lens(before, 500, 500), shows)


@check("the guides of the crosshair", "A 5 px gap stays free around the pointer", "Not in the color picker", "Stays while dragging an area", settings=overlay.GUIDES)
def _(t):
    before, (w, h) = pixels(screen()), monitor()
    x, y = 420, 500
    t.app.capture()
    overlay.point_at(x, y)
    now = pixels(screen())
    for at in (200, 300, 400, 620, 700):
        true(f"the upright line at {at}", overlay.is_line(now, x, at, True))
    for at in (4, 200, 390, 450, 800, w - 4):
        true(f"the level line at {at}", overlay.is_line(now, at, y, False))
    near = numpy.concatenate([now[y - 4:y + 5, x] - before[y - 4:y + 5, x], now[y, x - 4:x + 5] - before[y, x - 4:x + 5]])
    true(f"nothing at the pointer: {abs(near).max()}", abs(near).max() <= 4)
    drag(300, 300, 700, 600, release=False)
    time.sleep(0.3)
    now = pixels(screen())
    true("the lines during a drag", overlay.is_line(now, 700, 680, True) and overlay.is_line(now, 900, 600, False))
    keys("esc")
    mouse_up()
    t.app.no_overlay()
    t.app.capture("color")
    overlay.point_at(x, y)
    now = pixels(screen())
    true("no lines in the color picker", not overlay.is_line(now, x, 200, True) and not overlay.is_line(now, 900, y, False))


@check("the More menu of the capture screen", "Escape in the menu cancels the whole capture", "No tooltips while the More menu is open", settings=overlay.PLAIN | {"WindowDetection": 0})
def _(t):
    app, before = AppLike(t.app), screen()
    t.app.capture()
    part = app.part("Rectangle select")
    low = part.bottom + 12
    tip = (part.middle[0] - 30, low + 6, part.middle[0] + 30, low + 22)
    overlay.point_at(*part.middle, 0.9)
    true("a tooltip without the menu", differs(before.crop(tip), screen(tip)) > 0.3)
    app.press("More tools")
    overlay.point_at(*part.middle, 0.9)
    true("no tooltip with the menu", differs(before.crop(tip), screen(tip)) < 0.01)
    keys("esc")
    t.app.no_overlay(1.5)
    same("files", t.files(), [])


# Previews, pins and recent captures

ASIDE = (500, 640)


def aside(place):
    """On this small screen the previews are where the checks of Windows leave the mouse."""
    return ASIDE if place == (700, 700) else place


def move_here(x, y):
    move(*aside((x, y)))


def click_here(x, y, button="left", times=1):
    click(*aside((x, y)), button, times)


def shoot_here(t, area=FREE):
    left, top, right, bottom = area
    if right > monitor()[0] - 10:
        area = (600, top, 600 + right - left, bottom)
    known = {window.handle for window in cards_here(t)}
    t.app.capture()
    drag(*area)
    t.app.no_overlay()
    new = wait("a new preview", lambda: next((window for window in cards_here(t) if window.handle not in known), None))
    move(*ASIDE)
    return new


def cards_here(t):
    """Previews and messages, the newest first."""
    w, h = monitor()
    return [window for window in t.app.windows("OddSnap") if 150 <= window.size[0] < w - 40 and 60 <= window.size[1] < h - 40]


class Nothing:
    def __enter__(self):
        return self

    def __exit__(self, *_):
        pass


preview = borrow("preview", [
    "a preview bottom left", "a preview top left", "a preview top right", "pointing at it stops the clock", "it slides away", "one after another", "more than fit",
    "many buttons on a small preview", "where the other buttons are", "ten buttons with tips", "the button of one that is kept open", "a file that goes away under its preview",
    "messages have a cross of their own", "it closes after copying", "a click on one without a file", "only copied", "neither copied nor shown", "nothing would be left of it",
    "saving failed", "only in the history", "every type", "a quality outside 1 to 100", "a longest side that is too small", "odd names",
    "a pin is dragged and resized", "the wheel on a pin", "the keys of a pin", "the close button of a pin", "editing a pin", "the shortcut that pins the last capture", "nothing to pin",
    "a file that is no picture", "the shortcut for recent captures", "the newest 24", "a row whose file is gone",
], shot=screen, cards=cards_here, shoot=shoot_here, move=move_here, click=click_here, away=lambda: (move(*ASIDE), time.sleep(0.3)), Motion=Nothing, put_away=lambda *_: let_go(),
    shell_folders=lambda: [], answer_name=save_as)


def with_movement(*names):
    for one in CHECKS:
        if one.name in names:
            def act(t, act=one.act):
                with movement(t):
                    act(t)
            one.act = act


with_movement("it slides away")


@check("the name of a file with parts of the time", *(f"{{{part}}}: " for part in ("datetime", "date", "time", "month", "day", "hour", "min", "sec", "ms", "w", "h", "aspect")),
       settings={"FileNameTemplate": "+".join(f"{{{part}}}" for part in ("datetime", "date", "time", "year", "month", "day", "hour", "min", "sec", "ms", "w", "h", "aspect"))})
def _(t):
    before = datetime.datetime.now()
    t.app.capture()
    t.app.take()
    both, date, clock, year, month, day, hour, minute, second, ms, w, h, aspect = t.file().stem.split("+")
    after = datetime.datetime.now()
    same("date and time", both, f"{date}_{clock}")
    same("the date", date, year + month + day)
    same("the time", clock, hour + minute + second)
    true(f"thousandths: {ms}", re.fullmatch(r"\d{3}", ms))
    when = datetime.datetime.strptime(both, "%Y%m%d_%H%M%S")
    true(f"{when} is when it was taken", before.replace(microsecond=0) <= when <= after)
    same("the size", (w, h, aspect), ("320", "180", "16x9"))


@check("three captures with one name in the folder of the month", "The month folder name is year-month", "A name that is taken gets \" (2)\", \" (3)\" and so on up to 9999", settings={"SaveInMonthlyFolders": True})
def _(t):
    for n in range(3):
        t.app.capture()
        t.app.take()
        t.file(count=n + 1)
    month = datetime.date.today().strftime("%Y-%m")
    same("the files", sorted(str(file.relative_to(CAPTURES)) for file in t.files()), sorted(f"{month}/shot{more}.png" for more in ("", " (2)", " (3)")))


@check("the menu of recent captures from right to left", "The capture menu begins at the right")
def _(t):
    title, found = preview.RECENT, {}
    try:
        for code in ("en", "he"):
            words = {} if code == "en" else json.loads((HERE.parents[2] / f"src/OddSnap/Localization/{code}.json").read_text(encoding="utf-8-sig"))
            preview.RECENT = words.get(title, title)
            shown = preview.recent(LikeWindows(t), [(file, 0) for file in preview.many(3)], InterfaceLanguage=code)
            x, y = shown.row(0)
            click(x, y, "right")
            copy_ = words.get("Copy", "Copy")
            row = next((row for row in wait("the menu", t.app.rows) if row.is_named(copy_)), None)
            true(f"the menu has {copy_!r}", row)
            time.sleep(0.3)
            left, _, right, _ = t.app.menu().area
            _, top, _, bottom = row.area
            seen = pixels(screen((left + 4, top + 2, right - 4, bottom - 2)))
            columns = numpy.flatnonzero((abs(seen - seen[0, 0]).max(axis=-1) > 60).any(axis=0))
            true("something is written there", len(columns))
            # How much is empty at the left and at the right of the word.
            found[code] = int(columns[0]), seen.shape[1] - 1 - int(columns[-1])
            if code == "he":
                true(f"the menu from {left} to {right} goes to the left of {x}", right <= x + 8)
            else:
                true(f"the menu from {left} to {right} goes to the right of {x}", left >= x - 8)
            keys("esc")
            wait("the menu is gone", lambda: not t.app.menu())
    finally:
        preview.RECENT = title
    (en_left, en_right), (he_left, he_right) = found["en"], found["he"]
    true(f"English begins at the left: {found}", en_left < en_right - 20)
    true(f"Hebrew begins as far from the right: {found}", he_right < he_left - 20 and abs(he_right - en_left) <= 8)


# History. The page is that of a Mac.

TABS = {"Image history": "Images", "Text history": "Text", "Video and GIF history": "Videos/GIFs", "Color history": "Colors", "Sticker history": "Stickers", "Code history": "Codes",
        "Uploaded history items": "Uploaded", "Not uploaded history items": "Not uploaded", "Failed upload history items": "Failed"}


def choose(t, box, item):
    t.app.pick(box, TABS.get(item, item))
    time.sleep(0.3)


def cards(t, kind="screenshot"):
    begins = {"text": "text history item", "color": "color history item"}.get(kind, f"{kind} history item, ".lower())
    found = [part for part in t.app.parts("Settings") if part.kind == "button" and part.is_shown and part.name.lower().startswith(begins)]
    return sorted(found, key=lambda part: (part.top, part.left))


def rows_of_menu(t, one):
    one.click("right")
    return [part.name for part in wait("the menu of the card", t.app.rows)]


def do(t, one, action):
    rows_of_menu(t, one)
    t.app.choose(action)


past = borrow("history", [
    "own copies when nothing is saved as a file", "an own copy as a JPEG", "a saved capture is only listed", "deleted texts are wiped from the file", "90 days are cleared at the start",
    "a history file with a broken page", "a click, Enter and Space open a capture", "copying from the menu",
    "colors are copied and found by what they are", "the search field for images can be hidden", "the filters of the search",
    "what the search of pictures finds", "the exact words", "what is read again, and what never", "selecting",
], choose=choose, cards=cards, rows_of_menu=rows_of_menu, do=do, READER="vision-v1")
write_shot = past.shot


def shot_here(*about, path=None, **more):
    """What is on a drive that is not there on Windows is on a disk that is not there here."""
    if path and path[1:3] == ":\\":
        path = "/Volumes/not there/" + path[3:].replace("\\", "/")
    return write_shot(*about, path=path, **more)


past.shot = shot_here
next(one for one in CHECKS if one.name == "copying from the menu" and "Menu: copy image, video or GIF" in one.covers).name = "every kind is copied from its menu"


# These three are like those of Windows, but not all of their cards fit on this screen at once. AppKit only has those that
# can be seen.

# Where they are, in the window as `open_page` puts it.
CARDS = 313, 217, 962, 670


def list_top(u):
    """How far the cards are turned: where the whole list begins on the screen."""
    return next(part for part in u.app.parts("Settings") if part.kind == "AXList" and part.name == "Captures").top


def turn(points):
    """Over the cards, with the wheel."""
    left, _, right, _ = CARDS
    move((left + right) // 2, 450)
    wheel(points)
    time.sleep(0.3)


def all_the_way(u, look):
    """Calls `look` with the parts and the top of the list, from its first card to its last."""
    turn(5000)
    before = None
    for _ in range(20):
        top = list_top(u)
        if top == before:
            return
        look([part for part in u.app.parts("Settings") if part.is_shown], top)
        before = top
        turn(-200)
    raise Fail("the list of cards has no end")


@check("days, ages and the count", "Cards are grouped by day: Today, Yesterday, or the date", "Times read \"Just now\", \"5m ago\"", settings={"AutoIndexImages": False})
def _(t):
    u, shot = LikeWindows(t), past.shot
    (yesterday, _), (third, third_day), (old, old_day) = past.noon(1), past.noon(3), past.noon(40)
    now = datetime.datetime.now()
    since_midnight = (now - now.replace(hour=0, minute=0, second=0)).total_seconds()
    past.begin(u, shot("a.png", 2), shot("b.png", 5.5 * 60), shot("c.png", 3.5 * 3600), shot("yesterday.png", yesterday), shot("third.png", third), shot("old.png", old))
    past.open_page(u, size=(1300, 990))
    past.says(u, f"6 captures \u00b7 {6 * len(past.png()) / 1024:.1f} KB")
    places, ages = {}, {}

    def look(parts, top):
        for part in parts:
            if part.kind == "AXHeading":
                places[part.name] = part.top - top
            elif part.kind == "button" and part.name.startswith("screenshot history item, "):
                places[part.name.split(", ")[1]], ages[part.name.split(", ")[1]] = part.top - top, part.value

    all_the_way(u, look)
    date = lambda day: f"{day:%B} {day.day}, {day.year}"
    days = ["Today", "Yesterday", date(third_day), date(old_day)]
    tops = [places.get(day) for day in days]
    true(f"a heading for every day: {places}", None not in tops)
    same("from the newest", sorted(tops), tops)
    for name, below in (("a.png", "Today"), ("yesterday.png", "Yesterday"), ("third.png", date(third_day)), ("old.png", date(old_day))):
        true(f"{name} is below {below}: {places}", places[below] < places[name] and not any(places[below] < other < places[name] for other in tops))
    if since_midnight > 3.6 * 3600:
        true("three from today", places["c.png"] < places["Yesterday"])
    wanted = {"a.png": "Just now", "b.png": "5m ago", "c.png": "3h ago", "third.png": f"{int(third // past.DAY)}d ago", "old.png": f"{old_day:%b} {old_day.day}"}
    same("how old they are", {name: ages[name] for name in wanted}, wanted)


@check("texts are copied, opened and searched", "A click on a text copies all of it", "Long texts (over 220 characters or 3 line breaks) are cut", "Copy all copies the whole text", "Search finds the exact words as typed, in any case")
def _(t):
    u = LikeWindows(t)
    long = "Hello World " + "word " * 700 + "the end"
    texts = {"a": "a" * 220, "b": "b" * 221, "four": "1\n2\n3\n4", "five": "\n".join("123456789"), "long": long}
    past.begin(u, texts=[(text, 60 + 10 * n) for n, text in enumerate(texts.values())])
    past.open_page(u, past.TEXTS)
    past.says(u, "5 text captures")
    _, high_end, _, low_end = CARDS

    def card(name):
        """This card, once all of it can be seen."""
        # A card says the first 80 letters.
        is_it = lambda text: text == texts[name][:80]
        for by in (5000, *[-120] * 12):
            turn(by)
            found = next((one for one in past.cards(u, "text") if is_it(one.name.split(", ", 1)[1])), None)
            if found and found.top >= high_end - 4 and found.bottom <= low_end:
                return found
        raise Fail(f"the card {name} never comes: {[one.name[:40] for one in past.cards(u, 'text')]}")

    def button(name, *of):
        one = card(name)
        return next((part for part in u.app.parts("Settings") if part.name in of and part.is_shown and one.top <= part.middle[1] < one.bottom), None)

    same("which can be opened", [name for name in texts if button(name, "Show more text")], ["b", "five", "long"])
    card("long").click()
    wait("all of it is copied", lambda: (copied_text() or "").replace("\r\n", "\n") == long)
    same("what it says", u.app.message("Copied"), "Text copied")
    copy()
    true("its button to copy", button("b", "Copy text history item")).click()
    wait("the second text", lambda: copied_text() == texts["b"])
    high = lambda: next(one.bottom - one.top for one in past.cards(u, "text") if one.name.endswith(texts["five"]))
    more = true("its button to open", button("five", "Show more text"))
    before = high()
    more.click()
    wait("it is higher", lambda: high() > before)
    wait("a button to close it", lambda: button("five", "Show less text")).click()
    wait("it is as before", lambda: high() == before)
    turn(5000)
    past.search(u, "hello wOR")
    past.says(u, "1 of 5 text captures")
    past.search(u, "world hello")
    past.says(u, "0 of 5 text captures")
    past.says(u, "No text captures match your search")
    keys("esc")
    past.says(u, "5 text captures")


@check("codes are copied and found", "Codes over 2048 characters have no picture", "A click copies the text", "Text that starts with www. counts as a link", "Search finds text, kind of code, web address, and words like")
def _(t):
    u = LikeWindows(t)
    codes = [("www.example.test/page", "QR_CODE"), ("4006381333931", "EAN_13"), ("x" * 2048, "QR_CODE"), ("y" * 2049, "QR_CODE"), ("just words", "AZTEC")]
    past.begin(u, codes=[(*code, 60 + 10 * n) for n, code in enumerate(codes)])
    past.open_page(u, past.CODES)
    past.says(u, "5 codes")
    same("links", len([part for part in u.app.parts("Settings") if part.name == "Open code URL"]), 1)
    # On a Mac a card says its text too.
    rows = sorted((part for part in u.app.parts("Settings") if part.kind == "button" and part.is_shown and re.match("(QR Code|EAN-13|Aztec) history item, ", part.name)), key=lambda part: part.top)
    same("cards", [part.name.split(" history item, ")[0] for part in rows], ["QR Code", "EAN-13", "QR Code", "QR Code", "Aztec"])
    same("what they say", [part.name.split(" history item, ")[1][:200] for part in rows], [text[:200] for text, _ in codes])

    def has_picture(part):
        # That of an Aztec code is small. Where there is none, nothing is dark.
        small = pixels(screen((part.left + 12, part.top + 10, part.left + 66, part.bottom - 10))).max(axis=-1)
        return bool((small < 120).mean() > 0.003 and (small > 200).mean() > 0.1)

    same("which have a picture", [has_picture(part) for part in rows], [True, True, True, False, True])
    rows[1].click()
    wait("it is copied", lambda: copied_text() == "4006381333931")
    for word, count in {"example.test": 1, "link": 1, "qr": 3, "1d": 1, "ean": 1, "words": 1, "qr words": 0}.items():
        past.search(u, word)
        past.says(u, f"{count} of 5 codes")


@check("clearing by age with the files elsewhere", "Also delete the saved files: on or off", settings={"AutoIndexImages": False, "HistoryRetention": 1, "HistoryRetentionRecyclesFiles": True})
def _(t):
    u, name = LikeWindows(t), f"outside {time.time_ns()}.png"
    old, young = past.shot(name, 3 * past.DAY, folder=past.OUTSIDE), past.shot("young.png", 60, folder=past.OUTSIDE)
    past.begin(u, old, young)
    wait("the old one left history", lambda: past.names_in_db(u) == ["young.png"], 15)
    wait("the file is gone", lambda: not Path(old.path).exists())
    trash = Path.home() / ".Trash" / name
    try:
        os.stat(trash)
        same("it is whole in the Trash", trash.read_bytes() == old.data, True)
        trash.unlink()
    except PermissionError as why:
        raise Fail(f"macOS does not let this script look into the Trash: {why}") from None
    except FileNotFoundError:
        raise Fail("it is not in the Trash") from None
    true("the young one stays", Path(young.path).exists())
