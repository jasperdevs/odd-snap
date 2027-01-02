"""The editor, first half: tools, colors, widths, every drawing, text, picking and changing drawings, undo.

Every check opens a picture with known colors, draws at known places, saves, and looks at the file and at the kept drawings.
"""
import hashlib
import math
import zipfile

import base
from base import *

GRAY = (200, 200, 200)
RED, BLUE, YELLOW, GREEN = (255, 0, 0), (0, 0, 255), (255, 255, 0), (0, 160, 0)
# Settings that a check here may change. Settings stay from one check to the next, so each check says them all.
DEFAULTS = {
    "ToolHotkeys": None, "EnabledTools": None, "ToolbarToolOrderIds": None, "KeepDrawingsChangeable": True, "SmoothFreehand": True,
    "AnnotationStrokeShadow": False, "AddBackdrop": False, "ShowCaptureMagnifier": False, "OpenEditorAfterCapture": False, "SaveHistory": True,
    "AskForFileNameOnSave": False,
}


def number_of(color):
    """As it is in the settings."""
    r, g, b = color
    return (0xFF << 24 | r << 16 | g << 8 | b) - (1 << 32)


STANDARD = {
    "ToolColorArgb": number_of(RED), "TextColorArgb": number_of(RED), "LineWeight": 1.0, "FillShapes": False, "HandDrawn": False,
    "TextFontFamily": "Segoe UI", "TextFontSize": 24.0, "TextBold": True, "TextItalic": False, "TextStroke": True, "TextShadow": True,
    "TextBackground": False, "TextStrokeWidth": 2.0, "TextBackgroundStyle": 0, "SavedColors": [number_of(RED)], "FavoriteFonts": [],
}
PLAIN_TEXT = {"TextStroke": False, "TextShadow": False}


def check(name, *covers, settings=None, **more):
    return base.check(name, *covers, settings=DEFAULTS | (settings or {}), **more)


# Pictures

def flat(w=600, h=400, color=GRAY):
    return Image.new("RGB", (w, h), color)


def field(w=600, h=400):
    """Every pixel tells where it is."""
    return Image.fromarray(pattern((0, 0, w, h)).astype("uint8"), "RGB")


def changed(picture, before, by=8):
    return abs(pixels(picture) - pixels(before)).max(axis=-1) > by


def box(mask):
    """Left, top, right, bottom of what is true."""
    ys, xs = numpy.nonzero(mask)
    true("something was drawn", len(xs) > 0)
    return int(xs.min()), int(ys.min()), int(xs.max()) + 1, int(ys.max()) + 1


def close(what, found, wanted, by=1.0):
    found, wanted = (list(one) if isinstance(one, (tuple, list, numpy.ndarray)) else [one] for one in (found, wanted))
    if len(found) != len(wanted) or any(abs(float(a) - float(b)) > by for a, b in zip(found, wanted)):
        raise Fail(f"{what}: {found}, not {wanted} (by {by:g})")


def at(picture, x, y):
    return tuple(int(part) for part in pixels(picture)[y, x])


def red_in(picture, left, top, right, bottom):
    """How many pixels of the red color are on the gray picture. Half red counts as a half."""
    return float((200 - pixels(picture)[top:bottom, left:right, 1]).clip(0).sum()) / 200


def dashes(picture, left, top, right, bottom):
    """Whether a level line of one pixel is here that has a gap after every three pixels. And what every row looks like."""
    rows = []
    for row in pixels(picture)[top:bottom, left:right].sum(axis=-1):
        low, high = int(row.min()), int(row.max())
        rows.append((low, high, round(float((row < (low + high) / 2).mean()), 2)))
    # The line is dark on light, or light on dark.
    return any(high - low > 60 and 0.7 < max(dark, 1 - dark) < 0.8 for low, high, dark in rows), rows


def thick(picture, x, top, bottom, wide=20):
    """How thick a level red line is."""
    return red_in(picture, x, top, x + wide, bottom) / wide


def kept(file, seconds=6.0):
    """What was kept so that the drawings can be changed: as the file has it, with places counted from the corner of the picture."""
    place = lambda: DATA / "drawings" / f"{hashlib.sha256(Path(file).read_bytes()).hexdigest().upper()}.drawing"
    try:
        wait("the kept drawings", lambda: place().exists(), seconds)
    except Fail as why:
        raise Fail(f"{why} of {file}: {place().name[:12]}, but there are {[one.name[:12] for one in (DATA / 'drawings').glob('*')]}") from None
    place = place()
    time.sleep(0.1)
    with zipfile.ZipFile(place) as parts:
        all_of_it = json.loads(parts.read("drawing.json").decode("utf-8-sig"))
    left, top = all_of_it["Shown"][:2]
    for one in all_of_it["Drawings"]:
        for name in ("From", "To", "Pos"):
            if name in one:
                one[name] = [one[name][0] - left, one[name][1] - top]
        if "Points" in one:
            one["Points"] = [[x - left, y - top] for x, y in one["Points"]]
        if "Rect" in one:
            one["Rect"] = [one["Rect"][0] - left, one["Rect"][1] - top, *one["Rect"][2:]]
    return all_of_it


# The editor

def ready(t, choices=None, look=None):
    """Starts OddSnap again when it remembers other choices than these."""
    now, own = t.app.settings(), t.app.wanted
    wanted = STANDARD | (choices or {})
    is_same = STANDARD | (now.get("Annotation") or {}) == wanted and all(now.get(key, value) == value for key, value in own.items() if value is not None)
    if not is_same or look is not None and now.get("Backdrop") != look:
        t.app.start(own | {"Annotation": wanted} | ({} if look is None else {"Backdrop": look}))
        t.app.wanted = own


def to_front(handle):
    if front() != handle:
        user32.keybd_event(0x87, 0, 0, 0)
        user32.keybd_event(0x87, 0, 2, 0)
        user32.SetForegroundWindow(handle)
        time.sleep(0.2)


def editors(t):
    return t.app.windows("Edit picture")


class Editor:
    """The editor with this picture. Places are counted in pixels of the picture."""
    saved_at = 0
    # How many pixels of the screen are one in the small menus: 2 on a sharp Mac screen.
    K = 1

    def __init__(self, t, picture, start):
        self.t, self.picture = t, picture
        before = {window.handle for window in editors(t)}
        start()
        self.handle = wait("the editor", lambda: next((window for window in editors(t) if window.handle not in before), None), 12).handle
        to_front(self.handle)
        self.find_picture()

    @property
    def client(self):
        """Left, top, width, height without the edges."""
        x, y = win32gui.ClientToScreen(self.handle, (0, 0))
        return x, y, *win32gui.GetClientRect(self.handle)[2:]

    @property
    def room(self):
        """Where the picture can be, in the middle: left, top, width, height."""
        x, y, w, h = self.client
        return x + 24, y + 84, w - 48, h - 64 - 84 - 24

    def find_picture(self):
        """Where the picture is on the screen, by its edges."""
        w, h = self.picture.size
        x, y, room_w, room_h = self.room
        self.zoom = min(1.0, room_w / w, room_h / h)
        if self.zoom < 1:
            # Only for pictures with one color along the edge.
            wide, high = round(w * self.zoom), round(h * self.zoom)
            left, top, color = x + (room_w - wide) // 2, y + (room_h - high) // 2, pixels(self.picture)[0, 0]

            def edges():
                seen = (abs(pixels(screen((left - 20, top - 20, left + wide + 20, top + high + 60))) - color) <= 3).all(axis=-1)
                level, upright = seen[20 + high // 2, :], seen[:, 20 + wide // 2]
                if not level.any() or not upright.any():
                    return None
                xs, ys = numpy.flatnonzero(level), numpy.flatnonzero(upright)
                return (left - 20 + int(xs[0]), top - 20 + int(ys[0])) if abs(xs[-1] - xs[0] - wide) < 8 and abs(ys[-1] - ys[0] - high) < 8 else None

            self.left, self.top = wait("the picture in the editor", edges, 8)
            return
        left, top, known = x + (room_w - w) // 2, y + (room_h - h) // 2, pixels(self.picture)

        def look():
            seen = pixels(screen((left - 3, top - 5, left + w + 4, top + h + 61)))
            for down in range(0, 65):
                for right in range(0, 7):
                    part = seen[down:down + h, right:right + w]
                    if part.shape == known.shape and all((abs(part[side] - known[side]) <= 3).all() for side in (numpy.s_[0], numpy.s_[-1], numpy.s_[:, 0], numpy.s_[:, -1])):
                        return left - 3 + right, top - 5 + down
            return None

        self.left, self.top = wait("the picture in the editor", look, 8)

    def at(self, x, y):
        return round(self.left + x * self.zoom), round(self.top + y * self.zoom)

    def seen(self):
        """The picture as it is on the screen."""
        return screen((self.left, self.top, self.left + self.picture.width, self.top + self.picture.height)).convert("RGB")

    def draw(self, x, y, right, bottom, held=(), release=True, before=(), steps=6):
        """`before`: keys that are held before the button goes down."""
        for key in before:
            key_down(key)
        drag(*self.at(x, y), *self.at(right, bottom), held, release, steps)
        for key in before:
            key_up(key)
        time.sleep(0.08)

    def path(self, *points, steps=5):
        move(*self.at(*points[0]))
        mouse_down()
        for (x, y), (right, bottom) in zip(points, points[1:]):
            for n in range(1, steps + 1):
                move(*self.at(x + (right - x) * n / steps, y + (bottom - y) * n / steps))
        mouse_up()
        time.sleep(0.08)

    def click(self, x, y, button="left", times=1, held=()):
        for key in held:
            key_down(key)
        click(*self.at(x, y), button, times)
        for key in held:
            key_up(key)
        time.sleep(0.12)

    def button(self, *names):
        return self.t.app.part(*names, window="Edit picture", kind="button")

    def text_button(self, name):
        """The bar for text is above the buttons at the bottom, where one has the same name."""
        self.button(name)
        found = [part for part in self.t.app.parts("Edit picture") if part.kind == "button" and part.is_shown and part.name.split(" (")[0] == name]
        part = min(found, key=lambda part: part.bottom)
        part.click()
        time.sleep(0.2)
        return part

    def press(self, *names):
        part = self.button(*names)
        part.click()
        time.sleep(0.2)
        return part

    def is_on(self, name):
        return self.button(name).has("on")

    def pick(self, x, y):
        """With Select, by hand."""
        keys("v", "esc")
        self.click(x, y)

    def menu(self, x, y):
        """Right click. The names of the rows."""
        self.click(x, y, "right")
        return [row.name.split("\t")[0] for row in wait("the menu", self.t.app.rows)]

    def choose(self, x, y, name):
        self.menu(x, y)
        self.t.app.choose(name)

    # The colors

    def colors(self):
        """Opens the colors. Where they are: left, top."""
        button = self.press("Color")
        x, y, w, h = self.client
        # In a low window it goes over the button, to stay above the bar at the bottom.
        top = min(button.bottom + 12 * self.K, y + h - 388 * self.K)
        self.popup = min(max(button.middle[0] - 128 * self.K, x + 8 * self.K), x + w - 264 * self.K), top
        return self.popup

    def below_text_button(self, name, wide, high):
        """Opens what belongs to this button of the bar for text: under the bar, or above it when there is no room. Where it is."""
        button = self.press(name)
        x, y, w, h = self.client
        wide, high, k = wide * self.K, high * self.K, self.K
        top = button.bottom + 16 * k
        if top + high > y + h - 72 * k:
            top = max(y + 8 * k, button.top - 16 * k - high)
        self.popup = max(x + 8 * k, min(button.left, x + w - wide - 8 * k)), top
        return self.popup

    def in_popup(self, x, y, button="left"):
        click(self.popup[0] + x * self.K, self.popup[1] + y * self.K, button)
        time.sleep(0.12)

    def hue(self, degrees):
        """In the bar below the square. The square stays where it is, so a full color stays full."""
        self.in_popup(12 + round(degrees / 360 * 232), 182)

    def line_button(self, n):
        """0 to 3: widths. 4: fill. 5: hand-drawn. 6: outline and shadow."""
        self.in_popup(12 + 33 * n + 14, 288)

    # The end

    def is_gone(self):
        return not win32gui.IsWindow(self.handle) or not win32gui.IsWindowVisible(self.handle)

    def save(self, count=1):
        keys("ctrl+s")
        wait("the editor closes after saving", self.is_gone, 12)
        Editor.saved_at = time.time()
        self.file = self.t.file(count=count)
        with Image.open(self.file) as picture:
            picture.load()
        return picture

    def drawings(self, count=1):
        """Saves. The kept drawings."""
        self.result = self.save(count).convert("RGB")
        self.all = kept(self.file)
        return self.all["Drawings"]

    def close(self):
        """Without saving."""
        win32gui.PostMessage(self.handle, win32con.WM_CLOSE, 0, 0)
        time.sleep(0.5)
        if not self.is_gone():
            self.t.app.press("Discard", kind="button")
        wait("the editor closes", self.is_gone)

    def choices(self):
        """Closes it. What it remembers for next time."""
        self.close()
        time.sleep(0.4)
        return STANDARD | (self.t.app.settings().get("Annotation") or {})


def opened(t, picture=None, choices=None, look=None):
    """A copied picture in the editor."""
    ready(t, choices, look)
    picture = picture or flat()
    if time.time() < Editor.saved_at + 2:
        # What was saved is copied too, a moment after the editor is gone.
        time.sleep(0.7)
    copy(picture)
    return Editor(t, picture, lambda: t.app.run("paste"))


def opened_file(t, file):
    with Image.open(file) as picture:
        picture.load()
    return Editor(t, picture.convert("RGB"), lambda: t.app.run("open", str(file)))


def kinds(drawings):
    return [one["$type"] for one in drawings]


# Picking a tool

@check("the letters of the tools", "K picks Cut out (Models", "Tool letters only work without Ctrl, Alt or Shift")
def _(t):
    e = opened(t)
    keys("k")
    true("K picks Cut out", e.is_on("Cut out"))
    keys("v")
    true("V picks Select", e.is_on("Select"))
    for press in ("shift+a", "ctrl+e", "shift+l", "alt+u"):
        keys(press)
        true(f"Select stays after {press}", e.is_on("Select"))
    keys("a")
    true("A alone picks Arrow", e.is_on("Arrow"))


@check("own shortcuts for tools", "Shortcuts the user set for a tool work before the letters", settings={"ToolHotkeys": {"line": [0, 0x41], "rectShape": [2, 0x51]}})
def _(t):
    e = opened(t)
    keys("v", "a")
    true("A is Line now", e.is_on("Line"))
    keys("ctrl+q")
    true("Ctrl+Q is Rectangle", e.is_on("Rectangle"))
    e.draw(100, 100, 200, 160)
    keys("a")
    e.draw(100, 220, 260, 250)
    same("drawn", kinds(e.drawings()), ["rectshape", "line"])


@check("tools that are turned off", "Tools the user turned off have no letter and no button", settings={"EnabledTools": ["rect", "select", "line", "text", "blur"]})
def _(t):
    e = opened(t)
    names = [part.name for part in t.app.parts("Edit picture") if part.kind == "button"]
    true(f"Line has a button: {names}", any(name.startswith("Line") for name in names))
    for name in ("Arrow", "Rectangle", "Circle", "Emoji"):
        same(f"buttons for {name}", [one for one in names if one.startswith(name)], [])
    keys("l", "a")
    true("A does nothing", e.is_on("Line"))


@check("the order of the tools", "Tool order set by the user is not used in the editor", "Select always comes first on the bar, wherever the user put it",
       settings={"ToolbarToolOrderIds": ["text", "arrow", "rect", "ocr", "select"]})
def _(t):
    t.app.capture()
    bar = {part.name.split(" (")[0]: part.left for part in t.app.parts("OddSnap") if part.kind == "button"}
    true(f"Text is before Rectangle select: {bar}", bar["Text"] < bar["Rectangle select"])
    same("the first of the capture screen", min(bar, key=bar.get), "Select")
    keys("esc")
    t.app.no_overlay()
    e = opened(t)
    places = {name: e.button(name).left for name in ("Select", "Crop", "Arrow", "Line", "Text", "Ruler")}
    same("in the editor", sorted(places, key=places.get), ["Select", "Crop", "Arrow", "Line", "Text", "Ruler"])


@check("the More menu", "Tool letters also work while the More tools menu is open, and close it", "A click on another tool closes the More tools menu and picks that tool at once",
       "A click outside the More tools menu only closes it")
def _(t):
    t.app.capture()
    t.app.press("More tools")
    keys("u")
    time.sleep(0.3)
    same("the menu after U", t.app.find("Center select"), None)
    t.app.press("More tools")
    t.app.press("Text")
    same("the menu after a click on Text", t.app.find("Center select"), None)
    true("Text is picked", t.app.part("Text").has("on"))
    keys("a")
    t.app.press("More tools")
    drag(500, 700, 640, 700)
    time.sleep(0.4)
    same("the menu after a click beside it", t.app.find("Center select"), None)
    keys("enter")
    drag(400, 600, 800, 800)
    picture = t.picture()
    same("nothing was drawn by that click", place_of(picture), (400, 600, 800, 800))


@check("Esc in the More menu", "Esc in the More tools menu cancels like Esc elsewhere")
def _(t):
    t.app.capture()
    t.app.press("More tools")
    keys("esc")
    if t.app.overlay():
        same("the menu", t.app.find("Center select"), None)
        keys("esc")
    t.app.no_overlay()
    same("files", t.files(), [])


@check("another tool ends typing", "Choosing another tool finishes the text being typed")
def _(t):
    e = opened(t)
    keys("t")
    e.click(80, 100)
    write("abc")
    e.press("Line")
    e.draw(100, 250, 220, 280)
    done = e.drawings()
    same("drawn", [(one["$type"], one.get("Text")) for one in done], [("text", "abc"), ("line", None)])


@check("what stays picked with another tool", "Switching to Select keeps the picked drawing; other tools let it go")
def _(t):
    e = opened(t)
    keys("r")
    e.draw(60, 60, 140, 120)
    keys("v", "delete", "r")
    e.draw(200, 60, 280, 120)
    keys("l", "delete")
    done = e.drawings()
    same("the first is deleted, the second is not", [one["Rect"] for one in done], [[200, 60, 80, 60]])


@check("Enter while drawing", "Enter leaves drawing and goes back to rectangle select, only while capturing")
def _(t):
    e = opened(t)
    keys("l", "enter")
    true("in the editor Line stays", e.is_on("Line"))
    e.close()
    t.app.capture()
    keys("l", "enter")
    drag(300, 400, 700, 600)
    same("captured without a line", place_of(t.picture()), (300, 400, 700, 600))


@check("right click while capturing", "Right click while capturing cancels, when the button goes up")
def _(t):
    t.app.capture()
    keys("a")
    move(600, 600)
    mouse_down("right")
    time.sleep(0.4)
    true("still there while it is down", t.app.overlay())
    mouse_up("right")
    t.app.no_overlay()
    same("files", t.files(), [])


@check("right click beside the picture", "Right click in the editor away from the picture menu backs out like Esc")
def _(t):
    e = opened(t)
    keys("r")
    e.draw(60, 60, 140, 120)
    # The menu of the picture opens everywhere, also beside it.
    rows = e.menu(-60, 200)
    true(f"the menu of the picture: {rows}", "Copy" in rows and "Delete" not in rows)
    keys("esc")
    wait("that menu is gone", lambda: not t.app.menu())
    # It was let go, so this does not delete it.
    keys("delete")

    def backs_out(what):
        e.click(450, 200, "right")
        time.sleep(0.4)
        same(f"no menu {what}", t.app.menu(), [])
        true(f"the editor is still there {what}", not e.is_gone())

    typing(e, "abc", 60, 300)
    backs_out("while typing")
    keys("l")
    true("it ended the text, so L is a tool again", e.is_on("Line"))
    emojis(e)
    e.in_popup(24, 64)
    backs_out("with an emoji at the pointer")
    e.press("Line")
    e.colors()
    backs_out("with the colors open")
    rows = e.menu(450, 200)
    true(f"the colors were closed, so now it opens: {rows}", "Copy" in rows)
    keys("esc")
    wait("that menu is gone too", lambda: not t.app.menu())
    same("nothing was deleted or added", [(one["$type"], one.get("Text")) for one in e.drawings()], [("rectshape", None), ("text", "abc")])


LENS_KEYS = {"ruler": "u", "line": "l", "arrow": "a", "rectangle": "r", "circle": "o", "highlight": "h", "blur": "b", "black out": "x", "spotlight": "s", "eraser": "e", "cut out": "k"}


def near_pointer(tool, x=700, y=600):
    keys("v", tool)
    move(x + 30, y), move(x, y)
    time.sleep(0.25)
    return screen((x - 250, y - 250, x + 250, y + 250))


@check("the lens for drawing", "A lens near the pointer shows larger pixels for ruler, line, arrow", settings={"ShowCaptureMagnifier": True})
def _(t):
    t.app.capture()
    without = near_pointer("d")
    for name, key in LENS_KEYS.items():
        true(f"a lens for {name}", differs(near_pointer(key), without) > 0.02)


@check("no lens for drawing", "The lens for drawing tools only shows when the lens setting is on")
def _(t):
    t.app.capture()
    without = near_pointer("d")
    for key in "ulr":
        true(f"no lens for {key}", differs(near_pointer(key), without) < 0.02)


# Colors

@check("dragging through the colors", "Dragging in the square or slider changes the colour live", "Clicking beside the colour popup closes it and still draws")
def _(t):
    e = opened(t)
    dot = e.button("Color").middle
    x, y = e.colors()
    close("the dot starts red", at(screen((*dot, dot[0] + 1, dot[1] + 1)), 0, 0), RED, 3)
    drag(x + 20 * e.K, y + 182 * e.K, x + 167 * e.K, y + 182 * e.K, release=False)
    time.sleep(0.2)
    close("the dot is blue while dragging", at(screen((*dot, dot[0] + 1, dot[1] + 1)), 0, 0), BLUE, 8)
    mouse_up()
    drag(x + 200 * e.K, y + 40 * e.K, x + 243 * e.K, y + 88 * e.K, release=False)
    time.sleep(0.2)
    close("and darker in the square", at(screen((*dot, dot[0] + 1, dot[1] + 1)), 0, 0), (0, 0, 128), 8)
    mouse_up()
    e.draw(60, 100, 260, 100)
    done = e.drawings()
    same("one arrow, drawn by the click that closed the colors", kinds(done), ["arrow"])
    close("its color", at(e.result, 140, 100), (0, 0, 128), 8)
    same("the color that is kept", done[0]["Color"], number_of(at(e.result, 140, 100)))


@check("saved colors", '"+" saves the current colour first in the row, without doubles, and drops the oldest', "Six colours at most can be saved")
def _(t):
    six = [number_of(color) for color in (RED, (1, 90, 1), (2, 90, 2), (3, 90, 3), (4, 90, 4), (5, 90, 5))]
    e = opened(t, choices={"SavedColors": six})
    e.colors()
    e.hue(240)
    e.in_popup(12 + 32 * 6 + 12, 248)
    e.in_popup(12 + 32 * 6 + 12, 248)
    found = e.choices()
    same("the row", found["SavedColors"], [found["ToolColorArgb"], *six[:5]])
    true("another color than before", found["ToolColorArgb"] != number_of(RED))


@check("using and removing a saved color", "Clicking a saved colour uses it", "Right click on a saved colour removes it")
def _(t):
    e = opened(t, choices={"SavedColors": [number_of(RED), number_of(GREEN), number_of(BLUE)]})
    e.colors()
    e.in_popup(12 + 32 + 12, 248)
    e.in_popup(12 + 12, 248, "right")
    e.draw(60, 100, 260, 100)
    close("the line", at(e.seen(), 140, 100), GREEN, 2)
    found = e.choices()
    same("the color", found["ToolColorArgb"], number_of(GREEN))
    same("the row", found["SavedColors"], [number_of(GREEN), number_of(BLUE)])


@check("another color for a drawing", "Changing the colour also changes the picked drawing", "Dragging through colours on a picked drawing is one undo step")
def _(t):
    e = opened(t)
    keys("l")
    e.draw(60, 100, 260, 100)
    e.draw(60, 160, 260, 160)
    e.pick(150, 100)
    x, y = e.colors()
    drag(x + 20 * e.K, y + 182 * e.K, x + 167 * e.K, y + 182 * e.K)
    keys("esc")
    time.sleep(0.2)
    close("it is blue", at(e.seen(), 150, 100), BLUE, 8)
    close("the other is still red", at(e.seen(), 150, 160), RED, 2)
    keys("ctrl+z")
    time.sleep(0.2)
    close("red again after one undo", at(e.seen(), 150, 100), RED, 2)
    same("both lines are still there", kinds(e.drawings()), ["line", "line"])


@check("the color of what is picked", "Picking a drawing shows its colour, which is then used for new ones", "Picking a highlight does not take over its colour")
def _(t):
    e = opened(t)
    keys("l")
    e.draw(60, 60, 200, 60)
    e.colors()
    e.hue(240)
    e.draw(60, 100, 200, 100)
    e.pick(130, 60)
    close("the button shows it", at(screen((*e.button("Color").middle, e.button("Color").middle[0] + 1, e.button("Color").middle[1] + 1)), 0, 0), RED, 3)
    keys("esc", "l")
    e.draw(60, 140, 200, 140)
    keys("h")
    e.draw(60, 250, 200, 320)
    e.pick(130, 285)
    keys("esc", "l")
    e.draw(300, 60, 420, 60)
    done = e.drawings()
    same("drawn", kinds(done), ["line", "line", "line", "highlight", "line"])
    true("the second is not red", done[1]["Color"] != number_of(RED))
    same("the one after picking red", done[2]["Color"], number_of(RED))
    same("the one after picking a highlight", done[4]["Color"], number_of(RED))


@check("the color of text", "Text has its own colour, separate from other drawings", "Clicking the text colour button while its popup is open only closes it",
       "These buttons are hidden while choosing a text colour")
def _(t):
    e = opened(t)
    keys("t")
    e.click(60, 120)
    write("abc")
    e.below_text_button("Text color", 256, 272)
    e.hue(240)
    e.press("Text color")
    keys("home")
    write("x")
    keys("enter", "l")
    e.draw(60, 330, 260, 330)
    done = e.drawings()
    same("drawn", [(one["$type"], one.get("Text")) for one in done], [("text", "xabc"), ("line", None)])
    close("the text is blue", [done[0]["Color"] >> 16 & 255, done[0]["Color"] >> 8 & 255, done[0]["Color"] & 255], BLUE, 8)
    same("the line is red", done[1]["Color"], number_of(RED))
    seen = {}
    for name in ("line", "text"):
        # Large, so the colors have room below the button and are in front of the gray picture.
        e = opened(t, flat(1100, 600))
        x, _, w, _ = e.client
        if name == "text":
            keys("t")
            e.click(60, 120)
            write("abc")
            button = e.button("Text color")
            left, top = max(x + 8, min(button.left, x + w - 8 - 256)), button.bottom + 16
        else:
            button = e.button("Color")
            left, top = min(max(button.middle[0] - 128, x + 8), x + w - 8 - 256), button.bottom + 12
        # The row with the buttons for lines, and the colors above it. Without these buttons it all ends above that row.
        near = left + 40, top + 284, left + 160, top + 300
        above = left + 40, top + 40, left + 160, top + 120
        move(*e.at(20, 20))
        time.sleep(0.2)
        before, colors_before = screen(near), screen(above)
        button.click()
        move(*e.at(20, 20))
        time.sleep(0.4)
        seen[name] = differs(screen(near), before)
        true(f"the colors for {name} are where they should be", differs(screen(above), colors_before) > 0.9)
        t.snap(f"colors-of-{name}")
        keys("esc")
        e.close()
    true(f"the widths are there for a line: {seen}", seen["line"] > 0.5)
    true(f"and not for text: {seen}", seen["text"] < 0.05)


# Line width, fill, hand-drawn, shadow

@check("four widths", "Four line widths: 0.25, 0.5, 1 and 2 times", "Line is 3.2 pixels thick at normal width")
def _(t):
    e = opened(t)
    keys("l")
    for n in range(4):
        e.colors()
        e.line_button(n)
        keys("esc")
        e.draw(60, 60 + 80 * n, 260, 60 + 80 * n)
    done = e.drawings()
    same("kept widths", [one["Weight"] for one in done], [0.25, 0.5, 1, 2])
    close("thick", [thick(e.result, 150, 40 + 80 * n, 80 + 80 * n) for n in range(4)], [0.8, 1.6, 3.2, 6.4], 0.35)


@check("fill and hand-drawn", "Fill button makes rectangles and circles solid", "Hand-drawn button for arrow, curved arrow, line, rectangle and circle", "Fill makes the shape solid in its colour")
def _(t):
    e = opened(t)
    e.colors()
    e.line_button(4)
    keys("esc", "r")
    e.draw(60, 60, 160, 120)
    keys("o")
    e.draw(220, 60, 320, 120)
    e.colors()
    e.line_button(4)
    e.line_button(5)
    keys("esc")
    for key, y in (("a", 180), ("l", 220), ("j", 260), ("r", 290), ("o", 340)):
        keys(key)
        e.draw(60, y, 260, y + 20)
    keys("d")
    e.draw(330, 200, 430, 260)
    done = e.drawings()
    same("filled", [one.get("Filled") for one in done[:2]], [True, True])
    same("the middle of the rectangle", at(e.result, 110, 90), RED)
    same("the middle of the circle", at(e.result, 270, 90), RED)
    same("beside the circle, in its corner", at(e.result, 223, 63), GRAY)
    same("hand-drawn", [(one["$type"], one["HandDrawn"]) for one in done[2:7]], [(kind, True) for kind in ("arrow", "line", "curvedarrow", "rectshape", "circleshape")])


@check("the shadow button", 'Button "Outline and shadow on drawings" turns both on or off', "The shadow button changes all drawings at once", "The shadow choice is remembered; on by default")
def _(t):
    e = opened(t)
    keys("l")
    e.draw(60, 100, 260, 100)
    keys("r")
    e.draw(60, 160, 200, 240)
    keys("esc")
    plain = e.seen()
    same("no shadow above the line", at(plain, 150, 96), GRAY)
    e.colors()
    e.line_button(6)
    keys("esc")
    move(*e.at(500, 380))
    time.sleep(0.3)
    with_shadow = e.seen()
    mask = changed(with_shadow, plain, 4)
    true("around the line", mask[90:112, 100:220].any(axis=0).all())
    true("around the rectangle", mask[150:250, 100:160].any(axis=0).all())
    r, g, b = at(with_shadow, 150, 104)
    true(f"darker below the line: {r, g, b}", r == g == b and r < 195)
    result = e.save()
    true("the file has it too", is_like(result, with_shadow, 2))
    time.sleep(0.4)
    same("remembered", t.app.settings()["AnnotationStrokeShadow"], True)


@check("changing width, fill and hand-drawn later", "Width, fill and hand-drawn also change the picked drawing", "Width also changes the size of a picked step number",
       "Picking a drawing shows its width, fill and hand-drawn state")
def _(t):
    e = opened(t)
    keys("r")
    e.draw(60, 60, 160, 120)
    keys("n")
    e.click(260, 90)
    e.pick(60, 90)
    e.colors()
    e.line_button(3), e.line_button(4), e.line_button(5)
    keys("esc")
    e.pick(260, 90)
    e.colors()
    e.line_button(0)
    keys("esc")
    e.pick(110, 90)
    keys("esc", "o")
    e.draw(60, 200, 160, 280)
    done = e.drawings()
    state = lambda one: (one["Weight"], one["Filled"], one["HandDrawn"])
    same("the rectangle", state(done[0]), (2, True, True))
    same("the step", (done[1]["Weight"], done[1]["HandDrawn"]), (0.25, False))
    same("a circle after picking the rectangle", state(done[2]), (2, True, True))
    left, _, right, _ = box(changed(e.result, flat())[60:120, 220:300])
    e = opened(t)
    keys("n")
    e.click(260, 90)
    wide = box(changed(e.save(), flat())[60:120, 220:300])
    true(f"the step got smaller: {right - left} and {wide[2] - wide[0]}", right - left < 0.85 * (wide[2] - wide[0]))


@check("choices are remembered", "Colour, width, fill, hand-drawn and all text choices are remembered for the next capture", "Choices made in an editor window are saved when it closes")
def _(t):
    e = opened(t)
    e.colors()
    e.hue(240)
    e.line_button(3), e.line_button(4), e.line_button(5)
    keys("esc", "t")
    e.click(60, 200)
    write("abc")
    for name in ("Bold", "Italic", "Outline", "Shadow", "Background", "Increase font size"):
        e.text_button(name)
    keys("enter")
    found = e.choices()
    same("lines", (found["LineWeight"], found["FillShapes"], found["HandDrawn"]), (2, True, True))
    same("text", [found[f"Text{name}"] for name in ("Bold", "Italic", "Stroke", "Shadow", "Background", "FontSize")], [False, True, False, False, True, 28])
    t.app.capture()
    keys("r")
    drag(500, 600, 600, 680)
    keys("enter")
    drag(400, 500, 800, 800)
    one = kept(t.file())["Drawings"][0]
    same("the next capture", (one["Weight"], one["Filled"], one["HandDrawn"], one["Color"]), (2, True, True, found["ToolColorArgb"]))


@check("broken choices", "Broken saved choices are put back in range or ignored")
def _(t):
    broken = {"LineWeight": 0.7, "TextFontFamily": "No Such Font", "TextFontSize": 900, "TextStrokeWidth": 99, "TextBackgroundStyle": 9, "FavoriteFonts": ["Arial", " "]}
    e = opened(t, choices=broken)
    keys("l")
    e.draw(60, 60, 260, 60)
    close("thick", thick(e.seen(), 150, 40, 80), 3.2, 0.35)
    found = e.choices()
    same("back in range", [found[key] for key in ("LineWeight", "TextFontFamily", "TextFontSize", "TextStrokeWidth", "TextBackgroundStyle")], [1, "Segoe UI", 120, 8, 0])


@check("while drawing and after", "What is being drawn looks the same as when it is done", settings={"AnnotationStrokeShadow": True})
def _(t):
    e = opened(t)
    for key, y in (("a", 40), ("l", 110), ("r", 180), ("o", 290)):
        keys(key)
        e.draw(60, y, 230, y + 40, release=False)
        time.sleep(0.25)
        during = e.seen()
        mouse_up()
        keys("esc")
        move(*e.at(560, 380))
        time.sleep(0.25)
        true(f"the same for {key}", differs(e.seen(), during, 6) == 0)


@base.check("what a new user starts with", "Normal width (1 times) is the default", "Text starts at size 24", "Text starts with a shadow", "Text starts without a background",
            fresh=True)
def _(t):
    picture = flat()
    copy(picture)
    e = Editor(t, picture, lambda: t.app.run("paste"))
    keys("l")
    e.draw(60, 100, 260, 100)
    keys("t")
    e.click(60, 200)
    write("abc")
    keys("enter")
    line, text = e.drawings()
    same("width", line["Weight"], 1)
    r, g, b = at(e.result, 150, 104)
    true(f"lines have a shadow: {r, g, b}", r == g == b and r < 195)
    same("text", (text["FontSize"], text["Shadow"], text["Background"]), (24, True, False))


# Arrow, line, curved arrow

@check("too short to keep", "Arrows of 5 pixels or shorter are not kept", "Lines of 5 pixels or shorter are not kept", "Curved arrows with a path of 5 pixels or shorter are not kept",
       "Shapes of 2 pixels or less wide or high are not kept", "Highlights of 2 pixels or less are not kept", "Blur, black out and spotlight need more than 3 pixels each way",
       "Eraser boxes of 1 pixel or less are not kept")
def _(t):
    e = opened(t, field())
    short = {"a": (5, 0), "l": (0, 5), "j": (4, 0), "r": (40, 2), "o": (2, 40), "h": (40, 2), "b": (40, 3), "s": (3, 40), "e": (40, 1)}
    for n, (key, (w, h)) in enumerate(short.items()):
        keys(key)
        e.draw(30 + 60 * n, 60, 30 + 60 * n + w, 60 + h)
        keys("esc")
    keys("x")
    e.draw(30, 150, 70, 153)
    keys("esc")
    long = {"a": (8, 0), "l": (0, 8), "j": (9, 0), "r": (40, 5), "o": (5, 40), "h": (40, 5), "b": (40, 6), "s": (6, 40), "e": (40, 3)}
    for n, (key, (w, h)) in enumerate(long.items()):
        keys(key)
        e.draw(30 + 60 * n, 260, 30 + 60 * n + w, 260 + h)
        keys("esc")
    done = e.drawings()
    same("only the longer ones", kinds(done), ["arrow", "line", "curvedarrow", "rectshape", "circleshape", "highlight", "blurrect", "spotlight", "eraserfill"])
    true("nothing black", (pixels(e.result)[150:153, 30:70].sum(axis=-1) > 0).any())
    true("all of them below", all((one.get("From") or one.get("Rect") or one["Points"][0])[1] >= 255 for one in done))


@check("steps of 45 degrees", "Shift makes arrows go in steps of 45 degrees", "Shift makes lines go in steps of 45 degrees", "Shift makes the ruler level or upright")
def _(t):
    e = opened(t)
    for key, left in (("a", 40), ("l", 220)):
        keys(key)
        e.draw(left, 60, left + 120, 72, held=("shift",))
        e.draw(left, 120, left + 100, 208, held=("shift",))
        e.draw(left + 140, 240, left + 146, 350, held=("shift",))
    keys("u")
    e.draw(420, 60, 560, 90, held=("shift",))
    e.draw(480, 220, 500, 340, held=("shift",))
    done = e.drawings()
    turn = [math.degrees(math.atan2(one["To"][1] - one["From"][1], one["To"][0] - one["From"][0])) for one in done]
    same("how many", len(turn), 8)
    close("angles", turn, [0, 45, 90, 0, 45, 90, 0, 90], 0.6)


@check("the arrow", "Arrow line is 6 pixels thick at normal width", "Arrow head is 12 to 28 pixels and grows with the length, at most 40% of it")
def _(t):
    e = opened(t)
    keys("a")
    for length, y in ((500, 60), (100, 140), (50, 220), (20, 300)):
        e.draw(40, y, 40 + length, y)
        keys("esc")
    e.drawings()
    close("thick", thick(e.result, 200, 40, 80), 6, 0.5)
    found = []
    for y in (60, 140, 220, 300):
        _, top, _, bottom = box(changed(e.result, flat())[y - 35:y + 35, 30:580])
        found.append(bottom - top)
    wide = lambda size: 2 * size * math.sin(math.radians(25)) + 6
    close("how wide the heads are", found, [wide(28), wide(12 + 100 / 15), wide(12 + 50 / 15), wide(8)], 2.6)


@check("the curved arrow", "The curved arrow's head points along the last 20 pixels of the path")
def _(t):
    e = opened(t)
    keys("j")
    e.path((60, 80), (300, 80), (300, 200), steps=12)
    done = e.drawings()
    same("drawn", kinds(done), ["curvedarrow"])
    mask = changed(e.result, flat(), 100)
    x, y = done[0]["Points"][-1]
    left, _, right, _ = box(mask[y - 30:y + 5, x - 40:x + 41])
    true(f"the head is on both sides of the end: {left - 40}, {right - 41}", left - 40 <= -7 and right - 41 >= 7)
    close("as far to the left as to the right", left - 40, -(right - 41), 3)


# Rectangle, circle, draw

@check("shapes", "Shift makes a square or a round circle", "Outline of shapes is 3 pixels at normal width", "Rectangle corners are slightly round (3 pixels)")
def _(t):
    e = opened(t)
    keys("r")
    e.draw(60, 60, 180, 130)
    e.draw(240, 60, 320, 90, held=("shift",))
    keys("o")
    e.draw(60, 220, 200, 260, held=("shift",))
    keys("esc")
    done = e.drawings()
    same("the rectangle", done[0]["Rect"], [60, 60, 120, 70])
    same("a square", done[1]["Rect"][2], done[1]["Rect"][3])
    same("a round circle", done[2]["Rect"][2], done[2]["Rect"][3])
    close("thick above", thick(e.result, 100, 50, 75), 3, 0.35)
    close("empty inside", at(e.result, 120, 95), GRAY, 0)
    true("the edge is red", at(e.result, 60, 95)[1] < 30)
    true(f"the corner is cut off: {at(e.result, 58, 58)}, {at(e.result, 59, 59)}", at(e.result, 58, 58)[1] > 170 and at(e.result, 59, 59)[1] > 80)


@check("hand-drawn", "Hand-drawn lines are drawn twice and wobble", "A filled hand-drawn shape gets slanted lines instead of solid colour")
def _(t):
    e = opened(t, choices={"HandDrawn": True, "FillShapes": True})
    keys("r")
    e.draw(60, 60, 320, 200)
    keys("l")
    e.draw(60, 300, 360, 300)
    keys("esc")
    e.drawings()
    mask = changed(e.result, flat(), 90)
    middles = [numpy.flatnonzero(mask[280:320, x]).mean() for x in range(90, 330, 10) if mask[280:320, x].any()]
    true(f"the line is not straight: {numpy.ptp(middles)}", numpy.ptp(middles) > 0.8)
    pieces = lambda column: int(numpy.diff(column.astype(int), prepend=0).clip(0).sum())
    edges = [pieces(mask[280:320, x]) for x in range(66, 354)]
    thick_there = [int(mask[280:320, x].sum()) for x in range(66, 354)]
    true("two lines that are apart somewhere, or thicker than one", max(edges) > 1 or max(thick_there) > 4)
    inside = mask[80:180, 80:300]
    true(f"part of the inside is red: {inside.mean()}", 0.08 < inside.mean() < 0.9)
    starts = [numpy.flatnonzero(inside[y])[0] if inside[y].any() else -1 for y in range(100)]
    true("the lines are slanted", len(set(starts)) > 5)


@check("the same wobble", "A hand-drawn shape keeps the same wobble when moved, saved or reopened", "A hand-drawn copy gets its own wobble")
def _(t):
    e = opened(t, choices={"HandDrawn": True})
    keys("r")
    e.draw(60, 60, 180, 130)
    done = e.drawings()
    first, seed = e.result, done[0]["Seed"]
    e = opened_file(t, e.file)
    true("the same after opening again", is_like(e.seen(), first, 2))
    keys("v")
    e.draw(60, 95, 90, 215)
    keys("ctrl+d")
    again = e.drawings()
    same("moved", again[0]["Rect"], [90, 180, 120, 70])
    same("its wobble", again[0]["Seed"], seed)
    true("another one for the copy", again[1]["Seed"] != seed)
    e = opened_file(t, e.file)
    e.pick(106, 230)
    keys("delete")
    moved = e.drawings()
    same("one is left", len(moved), 1)
    x, y = moved[0]["Rect"][0] - 60, moved[0]["Rect"][1] - 60
    same("not the copy", (moved[0]["Seed"], x, y), (seed, 30, 120))
    true("every pixel of it", (abs(pixels(e.result)[50 + y:140 + y, 50 + x:190 + x] - pixels(first)[50:140, 50:190]) <= 2).all())


@check("free lines", "Draw: free line of 6 pixels at normal width", "Shift makes a free line straight, sideways or up and down")
def _(t):
    e = opened(t)
    keys("d")
    e.draw(60, 60, 260, 60, steps=20)
    e.draw(60, 120, 260, 134, held=("shift",))
    e.draw(400, 120, 412, 260, held=("shift",))
    done = e.drawings()
    close("thick", thick(e.result, 150, 40, 80), 6, 0.5)
    same("level", len({y for _, y in done[1]["Points"]}), 1)
    same("upright", len({x for x, _ in done[2]["Points"]}), 1)


@check("smooth lines", "Free lines are smoothed; on by default, can be turned off in settings", "A single tap makes a dot with a pen or without smoothing")
def _(t):
    corners = (60, 100), (90, 180), (120, 100), (150, 180), (180, 100)
    tips = {}
    for smooth in (True, False):
        own = t.app.wanted
        t.app.start(own | {"SmoothFreehand": smooth, "Annotation": STANDARD})
        t.app.wanted = own
        copy(flat())
        e = Editor(t, flat(), lambda: t.app.run("paste"))
        keys("d")
        e.path(*corners, steps=3)
        if not smooth:
            e.click(400, 100)
        picture = e.save()
        mask = changed(picture, flat(), 60)
        tips[smooth] = box(mask[:, :300])[3]
        if not smooth:
            left, top, right, bottom = box(mask[60:140, 360:440])
            close("the dot", [right - left, bottom - top], [6, 6], 2)
            close("where it is", [(left + right) / 2 + 360, (top + bottom) / 2 + 60], [400, 100], 1.5)
        time.sleep(0.2)
        t.app.calm()
        shutil.rmtree(CAPTURES, ignore_errors=True)
    true(f"the corner is only sharp without smoothing: {tips}", tips[False] - tips[True] >= 2)


# Highlight, blur, black out

@check("highlights", "Highlight is about one third solid (92 of 255) with round corners of 5 pixels", "Highlights of the same colour do not get darker where they overlap",
       "A picked highlight can get another colour")
def _(t):
    e = opened(t)
    keys("h")
    e.draw(60, 60, 180, 120)
    keys("esc")
    e.draw(240, 160, 120, 90)
    keys("esc")
    e.draw(320, 60, 420, 120)
    e.pick(370, 90)
    e.colors()
    e.hue(240)
    e.drawings()
    once = [200 + (part - 200) * 92 / 255 for part in (255, 220, 0)]
    close("once", at(e.result, 90, 80), once, 2)
    close("where two lie", at(e.result, 150, 105), once, 2)
    same("the corner is round", at(e.result, 60, 60), GRAY)
    close("the edge is not", at(e.result, 60, 90), once, 25)
    r, g, b = at(e.result, 370, 90)
    true(f"the other one is blue: {r, g, b}", b > 210 and r < 140 and g < 140)


@check("blur", "Blur blocks are 6 to 18 pixels, a twelfth of the shorter side")
def _(t):
    before = field(620, 560)
    e = opened(t, before)
    keys("b")
    for area in ((20, 20, 80, 80), (120, 20, 360, 140), (20, 180, 320, 480)):
        e.draw(*area)
        keys("esc")
    e.drawings()
    found = pixels(e.result)
    for (left, top, right, bottom), block in (((20, 20, 80, 80), 6), ((120, 20, 360, 140), 10), ((20, 180, 320, 480), 18)):
        part = found[top:bottom, left:right]
        across = 1 + int((numpy.diff(part[5, :, 0]) != 0).sum())
        down = 1 + int((numpy.diff(part[:, 5, 1]) != 0).sum())
        same(f"blocks of {block}", (across, down), ((right - left) // block, (bottom - top) // block))
    same("beside it nothing changed", int(changed(e.result, before, 0)[:, 400:].sum()), 0)


@check("two blurs", "Overlapping blurs are not blurred twice")
def _(t):
    e = opened(t, field())
    keys("b")
    e.draw(60, 60, 180, 180)
    keys("esc")
    move(*e.at(560, 380))
    time.sleep(0.2)
    alone = pixels(e.seen())
    e.draw(260, 260, 120, 120)
    e.drawings()
    found = pixels(e.result)
    true("the first is the same where they meet", (abs(found[60:180, 60:180] - alone[60:180, 60:180]) <= 1).all())
    true("the second is blurred too", len(numpy.unique(found[200, 185:260, 0])) <= 14)


@check("black out", "Black out covers every pixel it touches, even partly", "Saving puts black out into the picture for good: it can't be moved or removed later",
       "Drawings fully behind a black out are left out of the saved drawing")
def _(t):
    before = flat(2600, 1300, (220, 210, 190))
    e = opened(t, before)
    true(f"shown smaller: {e.zoom}", e.zoom < 0.9)
    keys("l")
    e.draw(400, 400, 600, 450)
    e.draw(1200, 400, 1500, 400)
    keys("esc", "x")
    e.draw(303, 305, 807, 611)
    done = e.drawings()
    same("only the line beside it is kept", kinds(done), ["line"])
    found = pixels(e.result)[:, :1000]
    mask = (found != (220, 210, 190)).any(axis=-1)
    left, top, right, bottom = box(mask)
    same("every pixel in the box is black", int(found[top:bottom, left:right].sum()), 0)
    close("where", (left, top, right, bottom), (303, 305, 807, 611), 4)
    place = DATA / "drawings" / f"{hashlib.sha256(e.file.read_bytes()).hexdigest().upper()}.drawing"
    with zipfile.ZipFile(place) as parts:
        with Image.open(io.BytesIO(parts.read("picture.png"))) as below:
            same("the kept picture is black there", int(pixels(below)[top:bottom, left:right].sum()), 0)


@check("nothing shows what is blacked out", "Blur and magnifier never show what is blacked out")
def _(t):
    before = flat()
    before.paste((250, 20, 20), (100, 100, 180, 140))
    e = opened(t, before)
    keys("x")
    e.draw(95, 95, 185, 145)
    keys("esc", "b")
    e.draw(60, 60, 220, 180)
    keys("esc", "g")
    e.click(140, 125)
    e.drawings()
    found = pixels(e.result)
    same("reddish pixels", int((found[..., 0] > found[..., 1] + 60).sum()), 0)
    true("the glass shows black", (found[150:260, 165:280].max(axis=-1) < 10).mean() > 0.3)


# Spotlight, eraser, cut out, ruler

DARK = 200 * (255 - 150) / 255


@check("spotlights", "Several spotlights share one dark layer", "Spotlight corners are round (6 pixels)", "Spotlight darkness lies under the other drawings",
       "A further spotlight shows as a dashed box while dragging")
def _(t):
    e = opened(t)
    keys("l")
    e.draw(60, 350, 260, 350)
    keys("esc", "s")
    e.draw(60, 60, 180, 140)
    keys("esc")
    e.draw(260, 60, 380, 140, release=False)
    time.sleep(0.25)
    true("still dark inside while dragging", at(e.seen(), 320, 100)[0] < 110)
    is_dashed, rows = dashes(e.seen(), 275, 56, 363, 65)
    true(f"the edge is dashed: {rows}", is_dashed)
    mouse_up()
    e.drawings()
    close("dark once", at(e.result, 220, 200), (DARK,) * 3, 2)
    same("light in the first", at(e.result, 120, 100), GRAY)
    same("light in the second", at(e.result, 320, 100), GRAY)
    close("the corner is dark", at(e.result, 60, 60), (DARK,) * 3, 12)
    true("the edge is light", at(e.result, 61, 100)[0] > 190)
    same("the line is not darker", at(e.result, 160, 350), RED)


@check("the eraser", "Eraser: fills a box with the picture's colour where the drag began", "Eraser shows see-through with a dashed edge while dragging")
def _(t):
    before = flat()
    before.paste((10, 120, 30), (55, 55, 70, 70))
    e = opened(t, before)
    keys("e")
    e.draw(60, 60, 200, 160, release=False)
    time.sleep(0.25)
    part = 180 / 255
    close("see-through while dragging", at(e.seen(), 140, 110), [new * part + 200 * (1 - part) for new in (10, 120, 30)], 4)
    is_dashed, rows = dashes(e.seen(), 80, 57, 180, 63)
    true(f"with a dashed edge: {rows}", is_dashed)
    mouse_up()
    same("drawn", kinds(e.drawings()), ["eraserfill"])
    same("inside", at(e.result, 140, 110), (10, 120, 30))
    same("all of it is one color", len(numpy.unique(pixels(e.result)[60:160, 60:200].reshape(-1, 3), axis=0)), 1)
    same("beside it", at(e.result, 210, 110), GRAY)


@check("cut out a level band", "Cut out: drag up or down to remove a band across the picture", "Both sides close up after a cut", "In the editor a cut makes the picture smaller",
       "Cut out shows the band red with dashed edges while dragging")
def _(t):
    before = field()
    e = opened(t, before)
    keys("k")
    e.draw(300, 100, 310, 160, release=False)
    time.sleep(0.25)
    x, y = 420, 130
    close("the band is red", at(e.seen(), x, y), [part * 90 / 255 + was * 165 / 255 for part, was in zip((232, 17, 35), at(before, x, y))], 5)
    # The page changes from pixel to pixel, so this looks for the red of the dashes themselves.
    dashes = (abs(pixels(e.seen())[96:105, 340:580] - (232, 17, 35)).max(axis=-1) <= 32).mean(axis=1).max()
    true(f"with dashed edges: {dashes}", 0.2 < dashes < 0.95)
    mouse_up()
    time.sleep(0.3)
    found, was = pixels(e.save()), pixels(before)
    gone = 400 - found.shape[0]
    same("as wide as before", found.shape[1], 600)
    close("rows that are gone", gone, 60, 1)
    true("above it is the same", (found[:100] == was[:100]).all())
    true("below it moved up", (found[101:] == was[101 + gone:]).all())


@check("cut out an upright band", "Cut out: drag sideways to remove a band from top to bottom", "Cut out needs at least 2 pixels and never removes everything")
def _(t):
    before = field()
    e = opened(t, before)
    keys("k")
    e.draw(300, 100, 301, 100)
    e.draw(0, 200, 640, 200)
    time.sleep(0.3)
    true("nothing to undo", e.button("Undo").has("disabled"))
    e.draw(200, 100, 280, 110)
    time.sleep(0.3)
    found, was = pixels(e.save()), pixels(before)
    gone = 600 - found.shape[1]
    same("as high as before", found.shape[0], 400)
    close("columns that are gone", gone, 80, 1)
    true("left of it is the same", (found[:, :200] == was[:, :200]).all())
    true("right of it moved", (found[:, 201:] == was[:, 201 + gone:]).all())


@check("drawings and a cut", "Drawings move along with a cut", "Drawings wholly inside the cut band disappear", "A magnifier that looked at a cut part keeps showing what it showed")
def _(t):
    before = field()
    e = opened(t, before)
    keys("l")
    e.draw(330, 40, 330, 120)
    e.draw(90, 60, 90, 90)
    e.draw(300, 330, 500, 330)
    keys("esc", "g")
    e.click(100, 200)
    keys("v")
    move(*e.at(560, 380))
    time.sleep(0.3)
    glass = pixels(e.seen())[225:338, 125:238]
    keys("k")
    # Part of what the glass looks at, which is from 80 to 121. The glass itself with its edge starts at 116.
    e.draw(70, 40, 110, 44)
    done = e.drawings()
    same("the short line is gone", sorted(one["$type"] for one in done), sorted(["line", "line", "magnifier"] if any(one["$type"] == "magnifier" for one in done) else ["line", "line", "image"]))
    gone = 600 - e.result.width
    close("cut", gone, 40, 1)
    lines = [one for one in done if one["$type"] == "line"]
    same("the first line moved", lines[0]["From"], [330 - gone, 40])
    same("the last line moved", lines[1]["From"], [300 - gone, 330])
    is_same = (abs(pixels(e.result)[225:338, 125 - gone:238 - gone] - glass).max(axis=-1) <= 3)
    kept_as = [(one["$type"], one.get("Rect") or one.get("Pos")) for one in done if one["$type"] != "line"]
    true(f"the glass shows the same: {is_same.mean():.3f}, {gone} gone, kept as {kept_as}", is_same.mean() > 0.97)


@check("a cut while capturing", "While capturing, the part freed by a cut turns black")
def _(t):
    t.app.capture()
    keys("k")
    drag(700, 500, 706, 600)
    time.sleep(0.3)
    keys("enter")
    drag(300, 400, 900, monitor()[1] - 1)
    picture = t.picture()
    found = pixels(picture)
    gone = int((found.max(axis=(1, 2)) == 0).sum())
    freed = monitor()[1] - (400 + picture.height)
    close("black rows", gone + freed, 100, 2)
    true("they are at the bottom", (found[-1] == 0).all())
    true("above the cut", (found[:100] == pattern((300, 400, 300 + picture.width, 500))).all())
    true("below the cut", (found[102:300] == pattern((300, 602, 300 + picture.width, 800))).all())


@check("the ruler", "Ruler label sits beside the middle of the line, on the other side when there is no room")
def _(t):
    e = opened(t)
    keys("u")
    e.draw(60, 200, 260, 200)
    keys("esc")
    e.draw(320, 14, 560, 14)
    same("drawn", kinds(e.drawings()), ["ruler", "ruler"])
    mask = changed(e.result, flat())
    above, below = mask[150:187, 100:220].sum(), mask[214:250, 100:220].sum()
    true(f"above the first: {above}, {below}", above > 300 and below < 50)
    true("below the second, near the edge", mask[27:60, 380:500].sum() > 300)


# Magnifier and step number

@check("the magnifier", "The glass follows the mouse and is placed on release", "The glass sits 20 pixels beside the pointer and changes side at edges")
def _(t):
    e = opened(t)
    keys("g")
    move(*e.at(200, 100)), move(*e.at(100, 100))
    time.sleep(0.25)
    left, top, right, bottom = box(changed(e.seen(), flat(), 12)[:, :300])
    true(f"it follows the mouse: {left, top, right, bottom}", 230 < right < 256 and 230 < bottom < 256)
    drag(*e.at(100, 100), *e.at(120, 60))
    e.click(560, 360)
    done = e.drawings()
    # Kept is the corner of the glass: 20 pixels after the pointer, or that and its 123 pixels before it.
    same("placed", [one["Pos"] for one in done], [[140, 80], [417, 217]])
    mask = changed(e.result, flat(), 25)
    close("the glass of the first", box(mask[:, :320]), (140, 80, 263, 203), 9)
    left, top, right, bottom = box(mask[190:, 380:])
    close("the glass of the second is on the other side", (left + 380, top + 190, right + 380, bottom + 190), (417, 217, 540, 340), 9)


@check("the color of a step number", "Number is dark on light colours and white on dark ones", "Step size follows the line width: 0.75 thin, 1 normal, 1.6 thick")
def _(t):
    wide = []
    for color, weight in ((YELLOW, 0.5), ((0, 0, 160), 1.0), (YELLOW, 2.0)):
        e = opened(t, choices={"ToolColorArgb": number_of(color), "LineWeight": weight})
        keys("n")
        e.click(120, 120)
        found = pixels(e.save())[60:180, 60:180]
        digit = found[54:67, 54:67]
        dark, white = int((digit.max(axis=-1) < 90).sum()), int((digit.min(axis=-1) > 225).sum())
        true(f"on {color}: {dark} dark, {white} white", dark > 3 and white == 0 if color == YELLOW else white > 3)
        body = (abs(found - color).max(axis=-1) < 12)
        left, _, right, _ = box(body)
        wide.append(right - left)
        t.app.calm()
        shutil.rmtree(CAPTURES, ignore_errors=True)
    close("how wide next to the normal one", [wide[0] / wide[1], wide[2] / wide[1]], [0.75, 1.6], 0.1)


@check("step numbers", "Undo also puts back the next number", "Deleting a step number lowers the later ones, so there is no gap", "The next number is saved with the drawing")
def _(t):
    e = opened(t)
    keys("n")
    e.click(60, 60), e.click(160, 60)
    keys("ctrl+z")
    e.click(160, 60), e.click(260, 60)
    e.pick(160, 60)
    keys("delete", "n")
    done = e.drawings()
    same("numbers", [(one["Number"], one["Pos"][0]) for one in done], [(1, 60), (2, 260)])
    same("the next number", e.all["NextStepNumber"], 3)
    e = opened_file(t, e.file)
    keys("n")
    e.click(360, 60)
    same("after opening again", [one["Number"] for one in e.drawings()], [1, 2, 3])


@check("higher and lower numbers", "Right click a step number: Higher number and Lower number, not below 1", "After changing a number, the next one is the highest plus 1",
       "Copies of the same number stop that renumbering")
def _(t):
    e = opened(t)
    keys("n")
    e.click(60, 60), e.click(160, 60)
    keys("v", "esc")
    rows = e.menu(60, 60)
    true(f"1 can only go up: {rows}", "Higher number" in rows and "Lower number" not in rows)
    keys("esc")
    for _ in range(3):
        e.choose(160, 60, "Higher number")
    e.choose(160, 60, "Lower number")
    keys("n")
    e.click(260, 60)
    e.pick(160, 60)
    keys("ctrl+d", "delete")
    keys("n")
    e.click(360, 60)
    same("numbers", [one["Number"] for one in e.drawings()], [1, 4, 5, 6])


# Emoji

HEART_EYES = "\U0001F60D"


def emojis(e):
    """Opens the list. Left and top of it."""
    button = e.press("Emoji")
    x, _, w, _ = e.client
    e.popup = x + w // 2 - 166 * e.K, button.bottom + 12 * e.K
    return e.popup


@check("the list of emojis", "Choosing Emoji again closes the list", "Search finds other words too, like", "Tab opens the list again")
def _(t):
    e = opened(t)
    e.press("Line")
    move(*e.at(10, 390))
    time.sleep(0.2)
    inside = lambda: screen((e.popup[0] + 60 * e.K, e.popup[1] + 60 * e.K, e.popup[0] + 260 * e.K, e.popup[1] + 190 * e.K))
    e.popup = e.client[0] + e.client[2] // 2 - 166 * e.K, e.button("Emoji").bottom + 12 * e.K
    before = inside()
    emojis(e)
    move(*e.at(10, 390))
    time.sleep(0.2)
    true("it is open", differs(inside(), before) > 0.3)
    e.press("Emoji")
    move(*e.at(10, 390))
    time.sleep(0.3)
    true("closed by its button", differs(inside(), before) < 0.02)
    emojis(e)
    write("love")
    time.sleep(0.3)
    e.in_popup(24, 64)
    e.click(80, 300)
    keys("tab")
    time.sleep(0.2)
    e.in_popup(24 + 40, 64)
    e.click(200, 300)
    same("stamped", [one["Emoji"] for one in e.drawings()], [HEART_EYES, "\U0001F603"])


@check("the size of emojis", "Emoji starts at 32 pixels", "Wheel changes emoji size by 4, from 16 to 128", "Click stamps the emoji in the middle of the pointer, again and again",
       "Wheel scrolls the list by one row", "The emoji follows the pointer at 60% before the click")
def _(t):
    e = opened(t)
    emojis(e)
    move(e.popup[0] + 24 * e.K, e.popup[1] + 64 * e.K)
    wheel(-1)
    time.sleep(0.2)
    e.in_popup(24, 64)
    move(*e.at(60, 100)), move(*e.at(80, 100))
    time.sleep(0.3)
    before = abs(pixels(e.seen())[60:140, 40:120] - 200).sum()
    e.click(80, 100)
    e.click(180, 100)
    wheel(2)
    e.click(80, 250)
    wheel(-20)
    e.click(180, 250)
    wheel(40)
    e.click(400, 200)
    keys("v")
    done = e.drawings()
    same("sizes", [one["Size"] for one in done], [32, 32, 40, 16, 128])
    same("which", len({one["Emoji"] for one in done}), 1)
    true("the first of the second row", done[0]["Emoji"] not in "\U0001F600\U0001F603\U0001F604\U0001F601\U0001F605\U0001F602\U0001F923\U0001F609")
    close("the middle", [one["Pos"][0] + one["Size"] / 2 for one in done], [80, 180, 80, 180, 400], 1)
    after = abs(pixels(e.result)[60:140, 40:120] - 200).sum()
    close("how strong it is before the click", before / after, 0.6, 0.08)
    left, top, right, bottom = box(changed(e.result, flat())[:, 300:])
    close("the large one", [right - left, bottom - top], [128, 128], 22)


# Text

def typing(e, text, x=60, y=100):
    keys("t")
    e.click(x, y)
    write(text)
    time.sleep(0.15)


def ink(e, x=60, y=100, wide=400, high=60):
    """Where the letters are, once the text is done. Its frame is 4 pixels around it."""
    left, top, right, bottom = box(changed(e.seen(), e.picture, 60)[y - 10:y + high, x - 20:x + wide])
    return left + x - 20, top + y - 10, right + x - 20, bottom + y - 10


@check("empty text", 'Empty text shows "Type here..."', "Empty text is not kept")
def _(t):
    e = opened(t)
    keys("l")
    e.draw(60, 330, 200, 330)
    keys("esc", "t")
    e.click(60, 140)
    time.sleep(0.3)
    shown = changed(e.seen(), flat(), 30)[140:185, 60:300]
    true("some words are shown", box(shown)[2] - box(shown)[0] > 80)
    keys("enter")
    same("kept", kinds(e.drawings()), ["line"])


@check("ending a text", "Enter finishes the text; there is one line only", "Clicking outside finishes the text", "Ctrl+A selects all the text")
def _(t):
    e = opened(t)
    typing(e, "first")
    keys("enter", "l")
    # The first text of all takes a moment.
    wait("L is a letter for tools again", lambda: e.is_on("Line"), 3)
    typing(e, "wrong", 60, 200)
    keys("ctrl+a")
    write("second")
    e.click(500, 330)
    keys("esc")
    same("texts", [one.get("Text") for one in e.drawings()], ["first", "second"])


@check("the caret and the mouse", "Click puts the caret there; Shift and click extends the selection", "Dragging inside the text selects letters", "Double click selects a word (Capture/RegionOverlayForm.Input.Tools")
def _(t):
    e = opened(t, choices=PLAIN_TEXT)
    places = {}
    for y, text in ((60, "abcdefgh"), (150, "abcdefgh"), (240, "abcdefgh"), (320, "one two")):
        typing(e, text, 60, y)
        keys("enter", "esc")
        move(*e.at(560, 20))
        time.sleep(0.2)
        places[y] = ink(e, 60, y)
    keys("t")
    left, top, right, bottom = places[60]
    e.click(left + 1, (top + bottom) // 2)
    time.sleep(0.6)
    e.click(left + 1, (top + bottom) // 2)
    write("Z")
    keys("enter")
    left, top, right, bottom = places[150]
    e.click(left + 1, (top + bottom) // 2)
    time.sleep(0.6)
    e.click(left + 1, (top + bottom) // 2)
    time.sleep(0.6)
    e.click(right - 2, (top + bottom) // 2, held=("shift",))
    write("Q")
    keys("enter")
    left, top, right, bottom = places[240]
    e.click((left + right) // 2, (top + bottom) // 2)
    time.sleep(0.6)
    e.draw(right - 2, (top + bottom) // 2, left + 1, (top + bottom) // 2)
    write("W")
    keys("enter")
    left, top, right, bottom = places[320]
    e.click(left + 8, (top + bottom) // 2)
    time.sleep(0.6)
    e.click(left + 8, (top + bottom) // 2, times=2)
    write("X")
    keys("enter")
    same("texts", [one["Text"] for one in e.drawings()], ["Zabcdefgh", "Q", "W", "X two"])


@check("changing a text", "Click existing text with the Text tool to edit or drag it", "Double click text with any drawing tool to edit it", "Editing a text is one undo step and keeps its order and turn")
def _(t):
    e = opened(t, choices=PLAIN_TEXT)
    typing(e, "one")
    keys("enter", "esc", "r")
    e.draw(300, 300, 400, 340)
    keys("esc")
    left, top, right, bottom = ink(e)
    middle = (left + right) // 2, (top + bottom) // 2
    keys("t")
    e.click(*middle)
    keys("end")
    write("!?")
    keys("enter", "ctrl+z", "t")
    time.sleep(0.6)
    e.draw(*middle, middle[0] + 60, middle[1] + 100)
    keys("enter", "esc")
    move(*e.at(560, 20))
    time.sleep(0.2)
    moved = ink(e, 120, 200, 170)
    close("dragged, and one undo took both letters back", moved, (left + 60, top + 100, right + 60, bottom + 100), 1)
    middle = (moved[0] + moved[2]) // 2, (moved[1] + moved[3]) // 2
    e.pick(*middle)
    turned(e, (moved[0] - 4, moved[1] - 4, moved[2] - moved[0] + 8, moved[3] - moved[1] + 8), 90, ("shift",))
    keys("esc", "l")
    time.sleep(0.6)
    e.click(*middle, times=2)
    keys("end")
    write(" more")
    keys("enter")
    done = e.drawings()
    same("in the same order", [(one["$type"], one.get("Text")) for one in done], [("text", "one more"), ("rectshape", None)])
    close("its turn", done[0]["Rotation"], 90, 0.1)


@check("the frame around a text", "Drag the frame around the text (10 pixels) to move it", "Drag a corner to change text size, 10 to 120")
def _(t):
    e = opened(t, flat(900, 600), choices=PLAIN_TEXT)
    typing(e, "one more", 60, 100)
    keys("enter", "esc")
    left, top, right, bottom = ink(e)
    keys("t")
    e.click((left + right) // 2, (top + bottom) // 2)
    e.draw((left + right) // 2, bottom + 10, (left + right) // 2 + 40, bottom + 110)
    keys("enter", "esc")
    typing(e, "size", 60, 400)
    keys("enter", "esc")
    left, top, right, bottom = ink(e, 60, 400)
    keys("t")
    e.click((left + right) // 2, (top + bottom) // 2)
    e.draw(right + 4, bottom + 4, right + 44, bottom + 44)
    keys("enter", "esc")
    typing(e, "a", 500, 100)
    keys("enter", "esc")
    left, top, right, bottom = ink(e, 500, 100, 100, 80)
    keys("t")
    e.click((left + right) // 2, (top + bottom) // 2)
    e.draw(right + 4, bottom + 4, right - 296, bottom - 96)
    keys("enter")
    done = e.drawings()
    close("moved", done[0]["Pos"], (100, 200), 2)
    same("its size stays", done[0]["FontSize"], 24)
    close("larger", done[1]["FontSize"], 36, 1.5)
    same("not smaller than 10", done[2]["FontSize"], 10)


@check("the sizes of text", "\u2212 and + step through sizes 10 12 14 16 18 20 24")
def _(t):
    sizes = [10, 12, 14, 16, 18, 20, 24, 28, 32, 36, 40, 48, 56, 64, 72, 80, 96, 120]
    e = opened(t, flat(1500, 700), choices=PLAIN_TEXT | {"TextFontSize": 10})
    for n in range(17):
        typing(e, "i", 30 + 82 * n, 120 if n % 2 else 430)
        e.press("Increase font size")
        keys("enter", "esc")
    typing(e, "i", 1430, 430)
    e.press("Decrease font size"), e.press("Decrease font size")
    keys("enter")
    same("sizes", [one["FontSize"] for one in e.drawings()], sizes[1:] + [80])


@check("the bar for text", "The text bar goes below the text when there is no room above", "Text bar buttons have tool tips")
def _(t):
    e = opened(t)
    typing(e, "abc", 60, 200)
    bold = e.button("Bold")
    true("above the text", bold.bottom < e.at(0, 200)[1])
    area = bold.left - 80, bold.top - 70, bold.right + 80, bold.bottom + 70
    move(*e.at(560, 20))
    time.sleep(0.2)
    before = screen(area)
    move(*bold.middle), move(bold.middle[0] + 1, bold.middle[1])
    time.sleep(0.8)
    mask = changed(screen(area), before)
    mask[60:-60, 70:-70] = False
    true(f"a tip near the button: {mask.sum()}", mask.sum() > 300)
    keys("enter", "esc")
    e.close()
    t.app.capture()
    keys("t")
    click(200, 20)
    write("abc")
    true("below the text at the top of the screen", t.app.part("Bold").top > 45)
    keys("esc", "esc")


@check("the outline of text", "Outline is black, or white around dark text", "Outline can be 1 to 8 pixels, 2 to start", "Changing the outline width turns the outline on")
def _(t):
    e = opened(t, choices={"TextStroke": False, "TextShadow": False})
    typing(e, "HHH")
    x, y = e.below_text_button("Outline and background options", 248, 138)
    # The slider: from one end to the other.
    drag(x + 60, y + 44, x + 12 + 223, y + 44)
    e.click(500, 330)
    keys("esc")
    wide = e.drawings()[0]
    same("turned on, at its most", (wide["Stroke"], wide["StrokeWidth"]), (True, 8))
    true("black around it", (pixels(e.result)[80:180, 40:260].max(axis=-1) < 50).sum() > 300)
    t.app.calm()
    shutil.rmtree(CAPTURES, ignore_errors=True)
    e = opened(t, choices={"TextShadow": False, "TextColorArgb": number_of((10, 10, 10))})
    typing(e, "HHH")
    keys("enter")
    start = e.drawings()[0]
    same("to start", start["StrokeWidth"], 2)
    true("white around dark text", (pixels(e.result)[80:180, 40:260].min(axis=-1) > 225).sum() > 60)


@check("a box and the outline", "A background box takes the place of the outline", "With Outline on, a coloured background box gets an edge")
def _(t):
    found = {}
    for outline in (True, False):
        e = opened(t, choices={"TextShadow": False, "TextStroke": outline, "TextBackground": True})
        typing(e, "HHH")
        keys("enter")
        same("kept", kinds(e.drawings()), ["text"])
        found[outline] = pixels(e.result)
        t.app.calm()
        shutil.rmtree(CAPTURES, ignore_errors=True)
    same("black pixels in the box", int((found[True].max(axis=-1) < 60).sum()), 0)
    mask = (abs(found[True] - found[False]).max(axis=-1) > 8)
    left, top, right, bottom = box((abs(found[False] - 200).max(axis=-1) > 40))
    true("the edge is different", mask[top:bottom, left:left + 3].any() and mask[top:top + 3, left:right].any())
    same("the letters are not", int(mask[top + 5:bottom - 5, left + 5:right - 5].sum()), 0)


@check("boxes behind text", "Background can be Colour, Dark or Light", "Choosing a background style turns the background on", "Colour background: a box in the text colour with white letters",
       "Background Dark is black, slightly see-through", "Background Light is white, slightly see-through", "Background boxes have round corners of 8 pixels")
def _(t):
    wanted = [RED, (200 * 55 / 255 + 20 * 200 / 255,) * 3, (200 * 20 / 255 + 235,) * 3]
    e = opened(t, choices=PLAIN_TEXT)
    for n in range(3):
        typing(e, "HHH", 60, 60 + 110 * n)
        e.below_text_button("Outline and background options", 248, 138)
        e.in_popup(12 + 74 * n + 37, 110)
        keys("enter")
        if t.app.find("Bold"):
            e.click(500, 330)
        keys("esc")
    done = e.drawings()
    same("kept", [(one["Background"], one["BackgroundStyle"]) for one in done], [(True, 0), (True, 1), (True, 2)])
    found = pixels(e.result)
    for n, color in enumerate(wanted):
        top = 45 + 110 * n
        left, up, right, down = box(changed(e.result, flat(), 25)[top:top + 80, 30:300])
        left, up, right, down = left + 30, up + top, right + 30, down + top
        close(f"box {n}", found[(up + down) // 2, left + 3], color, 3)
        close(f"the corner of box {n} is round", found[up + 1, left + 1], GRAY, 30)
        true("straight between the corners", abs(found[up + 1, (left + right) // 2] - 200).max() > 25)
    true("white letters on the color", (found[60:110, 60:200].min(axis=-1) > 250).sum() > 100)


@check("the shadow of text", "Text shadow is soft")
def _(t):
    e = opened(t, choices={"TextStroke": False})
    typing(e, "HHH")
    keys("enter")
    e.drawings()
    found = pixels(e.result)
    grays = found[(numpy.ptp(found, axis=-1) <= 2) & (found[..., 0] < 197)][:, 0]
    true(f"grays of the shadow: {len(grays)}", len(grays) > 100)
    true(f"never dark: {grays.min()}", grays.min() > 100)
    true("not one gray only", len(numpy.unique(grays)) > 3)


def fonts(e):
    return e.below_text_button("Font", 260, 312)


@check("the list of fonts", "Font search finds fonts that hold every typed word", "Clicking the star adds or removes a favourite")
def _(t):
    e = opened(t)
    typing(e, "abc")
    fonts(e)
    write("new cour")
    time.sleep(0.3)
    e.in_popup(228, 64)
    e.in_popup(80, 64)
    keys("enter")
    if t.app.find("Bold"):
        keys("enter")
    found = e.choices()
    same("the font", found["TextFontFamily"], "Courier New")
    same("favorites", found["FavoriteFonts"], ["Courier New"])
    e = opened(t, choices={"FavoriteFonts": ["Verdana"]})
    typing(e, "abc")
    fonts(e)
    move(e.popup[0] + 80 * e.K, e.popup[1] + 64 * e.K)
    wheel(40)
    e.in_popup(80, 64)
    keys("enter")
    if t.app.find("Bold"):
        keys("enter")
    text = e.drawings()[0]
    same("the first of all is the favorite", text["FontFamily"], "Verdana")
    e = opened(t, choices={"FavoriteFonts": ["Verdana"]})
    typing(e, "abc")
    fonts(e)
    write("verdana")
    time.sleep(0.3)
    e.in_popup(228, 64)
    keys("esc")
    same("removed by a second click", e.choices()["FavoriteFonts"], [])


@check("scrolling the fonts", "Font list scrolls by one row per wheel step", "Font list scrollbar can be clicked")
def _(t):
    def chosen(act):
        e = opened(t)
        typing(e, "abc")
        fonts(e)
        act(e)
        keys("enter")
        if t.app.find("Bold"):
            keys("enter")
        return e.choices()["TextFontFamily"]

    def row(n, down=None):
        def act(e):
            move(e.popup[0] + 80 * e.K, e.popup[1] + 64 * e.K)
            wheel(120)
            time.sleep(0.15)
            if down:
                wheel(-down)
                time.sleep(0.15)
            e.in_popup(80, 64 + 32 * n)
        return act

    def by_bar(e):
        e.in_popup(254, 48 + 250)
        e.in_popup(80, 64)

    last_row = chosen(row(7))
    same("scrolled by one", chosen(row(6, 1)), last_row)
    same("scrolled by seven", chosen(row(0, 7)), last_row)
    true("the bar goes to the end", chosen(by_bar).lower() > last_row.lower())


@check("a font that is gone", "A saved font that is missing is replaced by the standard one")
def _(t):
    found = []
    for family in ("Segoe UI", "No Such Font At All"):
        e = opened(t, choices={"TextFontFamily": family})
        typing(e, "abc")
        keys("enter")
        found.append(e.save())
        t.app.calm()
        shutil.rmtree(CAPTURES, ignore_errors=True)
    true("they look the same", is_like(*found, 0))
    true("there is text", changed(found[1], flat()).sum() > 200)


# Picking and changing drawings

@check("how near is near enough", "Select picks the top drawing within 8 pixels", "Other tools pick a drawing only when right on its line or edge (5 pixels)", "Ctrl makes any tool pick like Select",
       "Alt always draws, never picks", "Clicking empty space lets go of the picked drawing")
def _(t):
    e = opened(t)
    keys("l")
    for n in range(5):
        e.draw(60, 40 + 70 * n, 200, 40 + 70 * n)
        keys("esc")
    e.pick(130, 40 + 7)
    keys("delete", "v")
    e.click(130, 110 + 16)
    keys("delete")
    # With another tool: 7 pixels away it draws, unless Ctrl is held. On the line it moves the line, unless Alt is held.
    keys("esc", "l")
    e.draw(130, 180 + 8, 190, 180 + 28)
    keys("esc")
    e.click(80, 180 + 7, held=("ctrl",))
    keys("delete")
    e.draw(100, 250, 100, 230)
    keys("esc")
    e.draw(130, 230, 130, 285, before=("alt",))
    keys("esc")
    e.pick(80, 320)
    e.click(450, 60)
    keys("delete")
    done = e.drawings()
    lines = [(*one["From"], *one["To"]) for one in done]
    same("lines", lines, [(60, 110, 200, 110), (60, 230, 200, 230), (60, 320, 200, 320), (130, 188, 190, 208), (130, 230, 130, 285)])


@check("which tools pick what", "Draw and Cut out never pick by themselves", "Step, emoji, magnifier and text tools pick only those kinds", "Inside empty shapes the smallest one is picked")
def _(t):
    e = opened(t)
    keys("r")
    e.draw(60, 60, 260, 260)
    keys("esc")
    e.draw(100, 100, 180, 180, before=("alt",))
    keys("esc", "d")
    e.draw(60, 100, 40, 160)
    keys("n")
    e.click(60, 200)
    keys("esc")
    e.click(60, 200)
    keys("delete")
    e.click(260, 200)
    keys("esc")
    typing(e, "a", 120, 259)
    keys("enter", "esc", "g")
    e.click(260, 60)
    emojis(e)
    e.in_popup(24, 64)
    e.click(150, 60)
    # With an emoji at the pointer letters do nothing, and Esc keeps it. A button ends that.
    e.press("Select")
    keys("k", "esc")
    e.draw(262, 330, 262, 350)
    e.pick(150, 150)
    keys("delete")
    done = e.drawings()
    same("left", kinds(done), ["rectshape", "drawstroke", "stepnumber", "text", "magnifier", "emoji"])
    same("the large rectangle did not move", done[0]["Rect"], [60, 60, 200, 200])
    same("the step", done[2]["Pos"], [260, 200])
    close("rows cut out below it", 400 - e.result.height, 20, 1)


@check("what does not stay picked", "A new free line, step, emoji, magnifier or eraser box does not stay picked")
def _(t):
    e = opened(t)
    keys("d")
    e.draw(60, 60, 160, 80)
    keys("delete", "n")
    e.click(60, 160)
    keys("delete", "g")
    e.click(260, 60)
    keys("delete", "e")
    e.draw(60, 250, 160, 300)
    keys("delete")
    emojis(e)
    e.in_popup(24, 64)
    e.click(300, 300)
    keys("delete")
    same("all are still there", kinds(e.drawings()), ["drawstroke", "stepnumber", "magnifier", "eraserfill", "emoji"])


@check("a new drawing stays picked", "A new arrow, line, shape, text or box stays picked, ready to change")
def _(t):
    e = opened(t)
    for key in "alrohxbs":
        keys(key)
        e.draw(60, 60, 180, 130)
        keys("delete")
        time.sleep(0.1)
    typing(e, "abc")
    keys("enter", "delete", "l")
    e.draw(60, 300, 200, 300)
    done = e.drawings()
    same("only the last is left", [(one["$type"], one["From"]) for one in done], [("line", [60, 300])])


@check("moving", "Drag a picked drawing to move it; less than 3 pixels is only a click", "Moved drawings snap to the middle")
def _(t):
    e = opened(t)
    keys("r")
    e.draw(60, 60, 140, 120)
    keys("esc")
    e.draw(200, 60, 280, 120)
    keys("esc")
    e.draw(400, 250, 480, 310)
    keys("esc", "v")
    e.draw(60, 90, 62, 91)
    keys("esc")
    e.draw(200, 90, 180, 230)
    keys("esc")
    # Its middle gets to 305, 85. The middle of the picture is 300.
    e.draw(400, 280, 265, 100)
    keys("esc")
    done = e.drawings()
    same("only a click", done[0]["Rect"], [60, 60, 80, 60])
    same("moved", done[1]["Rect"], [180, 200, 80, 60])
    close("snapped", done[2]["Rect"], [260, 70, 80, 60], 1)


@check("the ends of a line", "Lines, arrows and rulers have a handle at each end", "Shift while dragging an end goes in steps of 45 degrees",
       "Dragging the end of a curved arrow turns and stretches the whole curve")
def _(t):
    e = opened(t)
    for key, y in (("l", 60), ("a", 120), ("u", 180)):
        keys(key)
        e.draw(60, y, 200, y)
        keys("esc")
        e.pick(100, y)
        e.draw(200, y, 240, y + 20)
        e.draw(60, y, 40, y + 10)
        keys("esc")
    keys("l")
    e.draw(330, 60, 430, 60)
    keys("esc")
    e.pick(380, 60)
    e.draw(430, 60, 440, 160, held=("shift",))
    keys("esc", "j")
    e.path((330, 250), (380, 220), (430, 250), steps=4)
    keys("esc")
    done = e.drawings()
    first = done[-1]["Points"]
    same("both ends moved", [(one["From"], one["To"]) for one in done[:3]], [([40, y + 10], [240, y + 20]) for y in (60, 120, 180)])
    turn = math.degrees(math.atan2(done[3]["To"][1] - done[3]["From"][1], done[3]["To"][0] - done[3]["From"][0]))
    close("by 45 degrees", turn, 45, 0.6)
    e = opened_file(t, e.file)
    x, y = first[len(first) // 2]
    e.pick(x, y)
    e.draw(*first[-1], first[-1][0] + 100, first[-1][1])
    last = e.drawings()[-1]["Points"]
    close("the start stays", last[0], first[0], 1)
    close("the end moved", last[-1], (first[-1][0] + 100, first[-1][1]), 2)
    part = (last[-1][0] - last[0][0]) / (first[-1][0] - first[0][0])
    high = lambda points: max(y for _, y in points) - min(y for _, y in points)
    close("everything got larger with it", high(last) / high(first), part, 0.15)


def corner(area, right=True, below=True):
    """Where the handle of a corner is."""
    x, y, w, h = area
    return (x + w + 3 if right else x - 4), (y + h + 3 if below else y - 4)


@check("corners", "Other drawings have four corner handles and a frame", "The opposite corner stays still while resizing", "Shift keeps the proportions while resizing", "Nothing gets smaller than 6 pixels by a corner")
def _(t):
    e = opened(t, flat(800, 560))
    areas = [[60, 60, 100, 60], [260, 60, 100, 60], [460, 60, 100, 60], [60, 220, 100, 60], [260, 220, 100, 60], [460, 220, 100, 60]]
    keys("h")
    for x, y, w, h in areas:
        e.draw(x, y, x + w, y + h)
        keys("esc")

    def pull(n, right, below, dx, dy, held=()):
        x, y, w, h = areas[n]
        e.pick(x + 40, y + 30)
        a, b = corner(areas[n], right, below)
        e.draw(a, b, a + dx, b + dy, held=held)
        keys("esc")

    pull(0, True, True, 30, 20)
    pull(1, False, False, -30, -20)
    pull(2, True, False, 30, -20)
    pull(3, False, True, -30, 20)
    pull(4, True, True, 50, 0, held=("shift",))
    pull(5, True, True, -98, -58)
    done = [one["Rect"] for one in e.drawings()]
    wanted = [[60, 60, 130, 80], [230, 40, 130, 80], [460, 40, 130, 80], [30, 220, 130, 80]]
    for n in range(4):
        close(f"corner {n}", done[n], wanted[n], 1)
    close("in proportion", done[4][2] / done[4][3], 100 / 60, 0.05)
    true(f"larger: {done[4]}", done[4][2] > 110)
    close("the smallest", done[5], [460, 220, 6, 6], 1)


@check("corners of steps, emojis and glasses", "Emoji can shrink to 8", "Step numbers can be 0.4 to 12 times their size",
       "Magnifiers can be 0.35 to 8 times their size", "Text resized by a corner can be 6 to 400")
def _(t):
    e = opened(t, flat(800, 560), choices=PLAIN_TEXT)
    emojis(e)
    e.in_popup(24, 64)
    e.click(100, 80)
    # Letters do nothing with an emoji at the pointer.
    e.press("Select")
    keys("n")
    e.click(300, 80)
    keys("g")
    e.click(500, 60)
    typing(e, "abc", 80, 300)
    keys("enter", "esc", "v")
    move(*e.at(780, 540))
    time.sleep(0.3)
    all_of_it = changed(e.seen(), flat(800, 560), 40)
    step = box(all_of_it[50:115, 260:340])
    text = box(all_of_it[290:360, 60:200])
    glass = [520, 80, 123, 123]

    def shrink(area, to_right=-400, to_bottom=-400):
        x, y, w, h = area
        e.pick(x + w // 2, y + h // 2)
        a, b = corner(area)
        e.draw(a, b, max(a + to_right, x - 30), max(b + to_bottom, y - 30))
        keys("esc")

    shrink([84, 64, 32, 32])
    shrink([step[0] + 260, step[1] + 50, step[2] - step[0], step[3] - step[1]])
    shrink(glass)
    shrink([text[0] + 60, text[1] + 290, text[2] - text[0], text[3] - text[1]])
    done = {one["$type"]: one for one in e.drawings()}
    close("emoji", done["emoji"]["Size"], 8, 0.5)
    close("step", done["stepnumber"]["Scale"], 0.4, 0.05)
    close("glass", done["magnifier"]["Scale"], 0.35, 0.05)
    close("text", done["text"]["FontSize"], 6, 0.6)


def turned(e, area, degrees, held=()):
    """Drags the handle above a drawing around its middle."""
    x, y, w, h = area
    middle = x + w / 2, y + h / 2
    far = h / 2 + 4 + 24
    place = lambda angle: (middle[0] + far * math.sin(math.radians(angle)), middle[1] - far * math.cos(math.radians(angle)))
    move(*e.at(*place(0)))
    mouse_down()
    for key in held:
        key_down(key)
    for n in range(1, 9):
        move(*e.at(*place(degrees * n / 8)))
    mouse_up()
    for key in held:
        key_up(key)
    time.sleep(0.08)


@check("turning", "A handle 24 pixels above turns text, emoji, pictures, shapes, highlights and free lines", "Turning snaps within 3 degrees of straight", "Shift turns in steps of 15 degrees")
def _(t):
    e = opened(t, flat(800, 560))
    areas = [[80, 100, 100, 60], [300, 100, 100, 60], [520, 100, 100, 60], [80, 340, 100, 60]]
    for key, (x, y, w, h) in zip("rohr", areas):
        keys(key)
        e.draw(x, y, x + w, y + h)
        keys("esc")
    for area, degrees, held in zip(areas, (40, 92, 50, 2), ((), (), ("shift",), ())):
        x, y, w, h = area
        e.pick(x + 40, y + 30)
        turned(e, area, degrees, held)
        keys("esc")
    typing(e, "abc", 80, 470)
    keys("enter", "esc")
    left, top, right, bottom = ink(e, 80, 470)
    emojis(e)
    e.in_popup(24, 64)
    e.click(600, 370)
    copy(flat(100, 60, BLUE))
    keys("v", "ctrl+v")
    time.sleep(0.4)
    keys("esc")
    others = [left - 4, top - 4, right - left + 8, bottom - top + 8], [584, 354, 32, 32], [350, 250, 100, 60]
    for area in others:
        e.pick(area[0] + area[2] // 2, area[1] + area[3] // 2)
        turned(e, area, 90, ("shift",))
        keys("esc")
    done = e.drawings()
    close("turned", [one["Rotation"] % 360 for one in done[:4]], [40, 90, 45, 0], 1.2)
    same("snapped", [done[1]["Rotation"] % 360, done[3]["Rotation"] % 360], [90, 0])
    same("the others", [(one["$type"], one["Rotation"]) for one in done[4:]], [("text", 90), ("emoji", 90), ("image", 90)])
    mask = changed(e.result, flat(800, 560))
    left, top, right, bottom = box(mask[40:215, 270:430])
    true(f"the circle is higher than wide now: {left, top, right, bottom}", bottom - top > right - left + 25)


@check("what can't be turned", "Blur, black out, spotlight, eraser, magnifier and steps can't be turned", "A turned free line starts upright again the next time it is picked")
def _(t):
    e = opened(t, flat(800, 560))
    keys("d")
    e.path((520, 340), (570, 360), (620, 400), steps=5)
    keys("v")
    e.pick(570, 360)
    points = [520 - 4, 340 - 4, 100 + 8, 60 + 8]
    turned(e, points, 90)
    keys("esc")
    areas = [[80, 100, 100, 60], [300, 100, 100, 60], [80, 340, 100, 60]]
    for key, (x, y, w, h) in zip("bse", areas):
        keys(key)
        e.draw(x, y, x + w, y + h)
        keys("esc")
        e.pick(x + 40, y + 30)
        turned(e, [x, y, w, h], 40)
        keys("esc")
    keys("x")
    e.draw(400, 340, 480, 400)
    keys("esc")
    e.pick(440, 370)
    turned(e, [400, 340, 80, 60], 40)
    keys("esc")
    keys("n")
    e.click(330, 400)
    e.pick(330, 400)
    turned(e, [318, 388, 24, 24], 40)
    keys("esc", "g")
    e.click(550, 60)
    e.pick(630, 140)
    turned(e, [570, 80, 123, 123], 40)
    keys("esc")
    done = e.drawings()
    same("black, and still upright", box((pixels(e.result) == 0).all(axis=-1)), (400, 340, 480, 400))
    same("the step and the glass", [(one["$type"], one["Rotation"], one["Pos"]) for one in done if "Pos" in one], [("stepnumber", 0, [330, 400]), ("magnifier", 0, [570, 80])])
    same("boxes", [(one["Rotation"], one["Rect"]) for one in done if "Rect" in one], [(0, area) for area in areas])
    stroke = next(one for one in done if one["$type"] == "drawstroke")
    xs, ys = [x for x, _ in stroke["Points"]], [y for _, y in stroke["Points"]]
    same("upright again", stroke["Rotation"], 0)
    true(f"its points were turned: {max(xs) - min(xs)} by {max(ys) - min(ys)}", max(ys) - min(ys) > max(xs) - min(xs) + 15)


CURSORS = {"hand": 32649, "falling": 32642, "rising": 32643, "up and down": 32645, "arrow": 32512, "cross": 32515}


def cursor():
    class Info(ctypes.Structure):
        _fields_ = [("size", wintypes.DWORD), ("flags", wintypes.DWORD), ("cursor", ctypes.c_void_p), ("x", wintypes.LONG), ("y", wintypes.LONG)]

    info = Info()
    info.size = ctypes.sizeof(Info)
    user32.GetCursorInfo(ctypes.byref(info))
    load = ctypes.windll.user32.LoadCursorW
    load.restype = ctypes.c_void_p
    names_of = {load(None, ctypes.c_void_p(number)): name for name, number in CURSORS.items()}
    return names_of.get(info.cursor, "another")


@check("the pointer", "The pointer is a hand over something that can be picked", "Corner arrows point the right way on turned drawings", "The pointer shows a turn sign over the turn handle")
def _(t):
    e = opened(t)
    keys("h")
    area = [100, 120, 100, 100]
    e.draw(100, 120, 200, 220)
    keys("esc", "v")

    def over(x, y):
        move(*e.at(x + 3, y)), move(*e.at(x, y))
        time.sleep(0.2)
        return cursor()

    true("no hand beside it", over(400, 300) != "hand")
    same("over it", over(150, 170), "hand")
    e.click(150, 170)
    same("the corner below on the right", over(*corner(area)), "falling")
    same("the corner above on the right", over(*corner(area, below=False)), "rising")
    true("an own pointer over the turn handle", over(150, 120 - 28) == "another")
    turned(e, area, 45, ("shift",))
    # The corner that was below on the right is straight below the middle now.
    same("after turning", over(150, 170 + 76), "up and down")


@check("copies, order and delete", "Delete or Backspace removes the picked drawing", "Menu: Bring to front, when there is more than one drawing", "Menu: Send to back, when there is more than one drawing")
def _(t):
    e = opened(t, choices={"FillShapes": True})
    keys("r")
    e.draw(60, 60, 160, 120)
    keys("esc", "v")
    rows = e.menu(110, 90)
    true(f"one drawing has no order: {rows}", "Duplicate" in rows and "Bring to front" not in rows and "Send to back" not in rows)
    keys("esc")
    keys("esc", "h")
    e.draw(300, 60, 400, 120)
    keys("esc", "o")
    e.draw(60, 220, 160, 280)
    keys("esc", "v")
    e.choose(110, 90, "Bring to front")
    keys("esc")
    e.choose(110, 250, "Send to back")
    keys("esc")
    keys("r")
    e.draw(300, 220, 400, 280)
    keys("back")
    e.draw(450, 220, 550, 280)
    keys("delete")
    same("the order", kinds(e.drawings()), ["circleshape", "highlight", "rectshape"])


@check("the menu of a text", "Menu: Edit text, for text")
def _(t):
    e = opened(t, choices=PLAIN_TEXT)
    typing(e, "one")
    keys("enter", "esc")
    left, top, right, bottom = ink(e)
    keys("l")
    e.draw(60, 300, 200, 300)
    keys("esc", "v")
    true("not for a line", "Edit text" not in e.menu(130, 300))
    keys("esc")
    e.choose((left + right) // 2, (top + bottom) // 2, "Edit text")
    keys("end")
    write("!")
    keys("enter")
    same("changed", e.drawings()[0]["Text"], "one!")


# Undo and redo

@check("undo and redo", "A new change clears redo", "Undo lets go of the picked drawing", "Colour changes or arrow key moves within 1 second of each other are one undo step")
def _(t):
    e = opened(t)
    keys("r")
    e.draw(60, 60, 140, 120)
    keys("esc")
    e.draw(200, 60, 280, 120)
    e.pick(60, 90)
    keys("right", "right", "right", "down", pause=0.03)
    time.sleep(1.4)
    keys("right", pause=0.03)
    keys("ctrl+z")
    # It is not picked any more, so this does nothing.
    keys("delete")
    time.sleep(0.2)
    left, top, _, _ = box(changed(e.seen(), flat(), 90)[:, :180])
    close("the later step is taken back alone", (left, top), (62, 60), 1)
    keys("ctrl+z")
    time.sleep(0.2)
    left, top, _, _ = box(changed(e.seen(), flat(), 90)[:, :180])
    close("the others are one step", (left, top), (59, 59), 1)
    keys("ctrl+z")
    true("there is something to redo", not e.button("Redo").has("disabled"))
    keys("r")
    e.draw(200, 200, 280, 260)
    true("nothing to redo after a new change", e.button("Redo").has("disabled"))
    keys("ctrl+y")
    same("drawn", [one["Rect"] for one in e.drawings()], [[60, 60, 80, 60], [200, 200, 80, 60]])


@check("two hundred steps", "200 steps are kept")
def _(t):
    e = opened(t)
    keys("e")
    # Boxes that do not touch each other.
    for n in range(203):
        x, y = 20 + n % 28 * 20, 20 + n // 28 * 24
        move(*e.at(x, y))
        mouse_down()
        move(*e.at(x + 6, y + 6))
        mouse_up()
    for _ in range(210):
        keys("ctrl+z", pause=0.01)
    time.sleep(0.4)
    true("nothing more to undo", e.button("Undo").has("disabled"))
    same("the first three stay", len(e.drawings()), 3)
