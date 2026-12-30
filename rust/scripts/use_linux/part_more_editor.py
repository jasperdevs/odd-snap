"""More of the editor: the bar for text and what it opens, emojis, the menus, the window for backgrounds, sizes, zoom, the window itself.

Most checks are those of Windows. What they click is drawn here and cannot be read, so `Desk` knows where it is: it finds the
bar for text by its color, reads the rows of a menu, and has the places of the windows for backgrounds and sizes.
"""
import contextlib
import importlib.util

from base import *


@contextlib.contextmanager
def apart():
    """Parts of Windows and of here have the same names. What comes in is forgotten again, so each part finds its own."""
    before = {name: one for name, one in sys.modules.items() if name.startswith("part_")}
    for one in CHECKS:
        # The previews of Windows are sorted by it, and would move those that were there before.
        vars(one).pop("group", None)
    try:
        yield
    finally:
        for name in [name for name in sys.modules if name.startswith("part_") and name not in before]:
            del sys.modules[name]
        sys.modules.update(before)


def private(name):
    """Another part of here, for what it knows and without its checks."""
    count = len(CHECKS)
    with apart():
        about = importlib.util.spec_from_file_location(f"own_{name}", HERE / f"part_{name}.py")
        module = importlib.util.module_from_spec(about)
        about.loader.exec_module(module)
    del CHECKS[count:]
    return module


# What is drawn

def is_blue(at_x, at_y):
    """The color of what is on, or can be pressed to say yes."""
    r, g, b = (int(part) for part in color_at(at_x, at_y))
    return b - r > 70


class Spot:
    """What a part of a window has, for one that is drawn."""

    def __init__(self, area, is_on=False, is_off=False, name=""):
        self.area, self.is_on, self.is_off, self.name = tuple(area), is_on, is_off, name
        self.left, self.top, self.right, self.bottom = self.area

    @property
    def middle(self):
        return (self.left + self.right) // 2, (self.top + self.bottom) // 2

    def click(self, button="left", times=1):
        click(*self.middle, button, times)

    def has(self, word):
        return {"on": self.is_on, "disabled": self.is_off}[word]

    @property
    def value(self):
        """What is typed in it, as copying gives it."""
        self.click()
        copy()
        keys("ctrl+a", "ctrl+c")
        return wait("the text of the field", copied_text, 3)


class Read(str):
    """The name of a row, read from the screen, where a letter can be wrong."""

    def __eq__(self, other):
        return difflib.SequenceMatcher(None, bare(str.__str__(self)), bare(str.__str__(other)), autojunk=False).ratio() >= 0.82

    def __ne__(self, other):
        return not self == other

    __hash__ = str.__hash__

    def split(self, *_):
        return [self]


SURFACES = ((44, 44, 44), (48, 48, 52), (54, 54, 58), (243, 243, 243), (250, 250, 251), (255, 255, 255))
# From the left end of the bar for text: from where to where.
TEXT_BAR = {
    "Bold": (8, 40), "Italic": (44, 76), "Outline": (88, 120), "Shadow": (124, 156), "Background": (160, 192), "Outline and background options": (192, 212),
    "Text color": (224, 256), "Decrease font size": (268, 300), "Increase font size": (336, 368), "Font": (380, None),
}


def text_bar(area):
    """The bar beside a text that is typed: 48 high, without anything in the first and the last rows. None when there is none."""
    left, top, right, bottom = area
    seen = pixels(screen(area))
    for color in SURFACES:
        mask = abs(seen - color).max(axis=-1) <= 1
        runs = {}
        for y in numpy.flatnonzero(mask.sum(axis=1) >= 380):
            ends = numpy.flatnonzero(numpy.diff(numpy.concatenate([[0], mask[y].astype(int), [0]])))
            long = max(range(0, len(ends), 2), key=lambda n: ends[n + 1] - ends[n])
            if 380 <= ends[long + 1] - ends[long] <= 620:
                runs[int(y)] = int(ends[long]), int(ends[long + 1])
        for y in runs:
            # The rows above the buttons, and those below them.
            near = [runs.get(y + down) for down in (2, 4, 5, 41, 43)]
            if all(near) and all(abs(one[0] - near[2][0]) <= 6 and abs(one[1] - near[2][1]) <= 6 for one in near):
                start, end = min(one[0] for one in near), max(one[1] for one in near)
                return left + start - 1, top + y - 1, left + end + 1, top + y + 47
    return None


TILES = [
    "Match the screenshot", "Blurred screenshot", "OddSnap blue", "OddSnap sunset", "OddSnap night", *(f"Waves {n}" for n in range(1, 7)),
    "Sunset", "Peach", "Candy", "Lavender", "Aurora", "Ocean", "Mint", "Meadow", "Ember", "Rose", "Forest", "Midnight", "Ice", "Graphite",
    "White", "Cream", "Gray", "Blue", "Black",
]
LAST_TILES = ["No background", "Your own colors", "Choose a picture..."]
FRAMES = ["None", "Glass edge", "White edge", "Stack", "Windows window", "Window with dots", "Browser", "Instant photo"]
SHAPES = ["Same as the screenshot", "Square", "Wide, 16:9", "Wide, 4:3", "Tall, 4:5", "Tall, 9:16"]
PLACEMENTS = ["Center", "Top", "Bottom", "Left", "Right"]


class Backgrounds:
    """The window for backgrounds: a preview, what can be chosen at the right, and the answers below."""

    def __init__(self, window):
        self.left, self.top, self.right, self.bottom = window.area
        self.side, self.high = self.right - 312 + 24, self.bottom - self.top - 72

    def roll(self, to_end):
        move(self.right - 6, self.top + self.high // 2)
        wheel(-9 if to_end else 9)
        time.sleep(0.2)

    def is_empty(self, area):
        back = color_at(self.side - 12, self.top + 30)
        return bool((abs(pixels(screen(area)) - back) <= 6).all())

    def places(self):
        """In the part that rolls, which has to be at its start."""
        tile = lambda n: (n % 6 * 44, 47 + n // 6 * 44, n % 6 * 44 + 40, 87 + n // 6 * 44)
        # The picture of the desktop is only there when there is one.
        left, top, right, bottom = tile(len(TILES) + 3)
        has_desktop = not self.is_empty((self.side + left + 2, self.top + top + 2, self.side + right - 2, self.top + bottom - 2))
        tiles = TILES + ["Desktop wallpaper"] * has_desktop + LAST_TILES
        found = {("button", name): tile(n) for n, name in enumerate(tiles)}
        y = 47 + (len(tiles) + 5) // 6 * 44
        if not self.is_empty((self.side + 120, self.top + y + 2, self.side + 250, self.top + y + 20)):
            found["edit", "Your own colors"] = (0, y + 4, 264, y + 36)
            y += 36
        y += 47
        found |= {("button", name): (n % 4 * 64, y + n // 4 * 52, n % 4 * 64 + 60, y + n // 4 * 52 + 48) for n, name in enumerate(FRAMES)}
        y += 104
        for name in ("Shape", "Placement"):
            found["menu item", name] = (0, y + 47, 264, y + 79)
            y += 79
        found["check box", "Even margins"] = (0, y + 12, 100, y + 44)
        y += 44
        for name in ("Space around it", "Round corners", "Shadow"):
            found["slider", name] = (0, y + 47, 264, y + 79)
            y += 79
        return found, y + 20

    def find(self, name, kind=None):
        top = self.bottom - 52
        if name in ("Apply", "Cancel"):
            right = self.right - 24 - (104 if name == "Cancel" else 0)
            return Spot((right - 96, top, right, top + 32), is_off=name == "Apply" and not is_blue(right - 90, top + 16))
        if name in ("Remove background", "Use for every screenshot"):
            place = find_words(name, words((self.left + 4, top - 6, self.right - 240, top + 38)))
            if not place:
                return None
            if name == "Remove background":
                return Spot((place[0], top, place[2], top + 32))
            return Spot((place[0] - 28, top, place[2], top + 32), is_on=is_blue(place[0] - 26, top + 16))
        self.roll(False)
        found, whole = self.places()
        place = next((area for (what, one), area in found.items() if one == name and kind in (None, what)), None)
        if place is None:
            return None
        rolled = 0
        if place[3] > self.high - 4:
            self.roll(True)
            rolled = max(0, whole - self.high)
        x_, y = self.side, self.top - rolled
        area = x_ + place[0], y + place[1], x_ + place[2], y + place[3]
        return Spot(area, is_on=name == "Even margins" and is_blue(area[0] + 2, (area[1] + area[3]) // 2))


class Sizes:
    """The window for another size."""
    # The middle of each button from the left.
    PERCENT = {"25%": 52, "50%": 116, "75%": 180, "100%": 246, "200%": 316}

    def __init__(self, window):
        self.left, self.top, self.right, self.bottom = window.area

    def find(self, name, kind=None):
        x_, y = self.left, self.top
        if name in ("Width", "Height"):
            start = 24 if name == "Width" else 238
            return Spot((x_ + start, y + 47, x_ + start + 186, y + 79))
        if name in self.PERCENT:
            middle = x_ + self.PERCENT[name]
            return Spot((middle - 26, y + 91, middle + 26, y + 123))
        if name in ("Resize", "Cancel"):
            right = self.right - 24 - (104 if name == "Cancel" else 0)
            return Spot((right - 96, self.bottom - 52, right, self.bottom - 20), is_off=name == "Resize" and not is_blue(right - 90, self.bottom - 36))
        return None


class Desk:
    """`App`, which also knows what is in the windows that OddSnap draws."""
    DRAWN = {"Background": Backgrounds, "Resize": Sizes}

    def __init__(self, app):
        object.__setattr__(self, "app", app)

    def __getattr__(self, name):
        return getattr(self.app, name)

    def __setattr__(self, name, value):
        setattr(self.app, name, value)

    # Menus

    def menu(self):
        """The windows of a menu that is open, the last one is the newest."""
        cards = {one.handle for one in self.app.corner()}
        return [one for one in self.app.windows("OddSnap") if one.kind == "free" and one.handle not in cards and 160 <= one.size[0] < 700 and 40 <= one.size[1] < 900]

    def rows(self):
        """The rows of the menu that is open, as they are read."""
        open_now = self.menu()
        if not open_now:
            return []
        found = []
        for word, area in sorted(words(open_now[-1].area), key=lambda one: one[1][1] + one[1][3]):
            middle = (area[1] + area[3]) / 2
            if not bare(word):
                continue
            if not found or middle - found[-1][0] > 12:
                found.append((middle, []))
            found[-1][1].append((area, word))
        rows = []
        for _, some in found:
            some.sort()
            # What is far to the right is the shortcut.
            name, end = [some[0][1]], some[0][0][2]
            for area, word in some[1:]:
                if area[0] - end > 20 or word.startswith(("Ctrl", "Del")):
                    break
                name.append(word)
                end = area[2]
            left, top = min(area[0] for area, _ in some), min(area[1] for area, _ in some)
            rows.append(Spot((left, top, end, max(area[3] for area, _ in some)), name=Read(" ".join(name))))
        return rows

    def choose(self, name):
        for all_of_it in (SHAPES, PLACEMENTS):
            if name in all_of_it:
                # These have only a few letters that tell them apart. The result shows whether it was the right one.
                area = wait("the menu", self.menu, 5)[-1].area
                same(f"how high the menu with {name} is", area[3] - area[1], len(all_of_it) * 32 + 8)
                click((area[0] + area[2]) // 2, area[1] + 4 + 32 * all_of_it.index(name) + 16)
                return time.sleep(0.3)
        wait(f"the row {name}", lambda: next((row for row in self.rows() if row.name == name), None), 5).click()
        time.sleep(0.3)

    # Parts

    def find(self, *names, window=None, kind=None):
        for title, places in self.DRAWN.items():
            there = self.app.windows(title) if window in (None, title) else []
            if there:
                return next(filter(None, (places(there[-1]).find(name, kind) for name in names)), None)
        if names[0] in TEXT_BAR:
            # In the editor it is between the bars, on the capture screen it can be everywhere.
            editor = self.app.windows(EDITOR)
            where_ = editor[-1].area if editor else (0, 0, W, H)
            bar = text_bar((where_[0], where_[1] + 62, where_[2], where_[3] - 64) if editor else where_)
            if bar is None:
                return None
            start, end = TEXT_BAR[names[0]]
            return Spot((bar[0] + start, bar[1] + 8, bar[0] + end if end else bar[2] - 8, bar[1] + 40))
        return self.app.find(*names, window=window, kind=kind) or self.app.find_drawn(*names, window=window)

    def part(self, *names, window=None, kind=None, seconds=8.0):
        return wait(f"a part {' or '.join(names)}", lambda: self.find(*names, window=window, kind=kind), seconds, 0.15)

    def press(self, *names, window=None, kind=None, seconds=8.0):
        part = self.part(*names, window=window, kind=kind, seconds=seconds)
        part.click()
        time.sleep(0.3)
        return part


def dress(checks, desk=Desk):
    """These checks get a `Desk` in place of the app."""
    for one in checks:
        def act(t, own=one.act):
            return own(Tools(**vars(t) | {"app": desk(t.app)}))
        one.act = act


# The editor

drawing = private("drawing")


def button(self, *names):
    name = names[0]
    x_, y, w, h = self.client
    if name in TEXT_BAR and name != "Background":
        return self.t.app.part(name)
    if name in ("Background", "Zoom out", "Zoom in", "Fit to window"):
        top = y + h - 48
        word = wait("the button Background", lambda: find_words("Background", words((x_ + 250, top, x_ + 420, top + 32))), 4)
        end = word[2] + 12
        left, right = {"Background": (x_ + 252, end), "Zoom out": (end + 16, end + 48), "Fit to window": (end + 48, end + 96), "Zoom in": (end + 96, end + 128)}[name]
        return Spot((left, top, right, top + 32))
    return drawing.drawn_button(self, *names)


def press(self, *names):
    part = self.button(*names)
    part.click()
    time.sleep(0.25)
    return part


def text_button(self, name):
    part = self.t.app.part(name)
    part.click()
    time.sleep(0.2)
    return part


NUMBER_PAD = {0x6B: "KP_Add", 0x6D: "KP_Subtract", 0x60: "KP_0"}


def number_pad(code, _, how, __):
    """The keys of the number pad, where 0 is only one while Num Lock is on."""
    if code not in NUMBER_PAD:
        return
    if how == 0 and code == 0x60 and not root().query_pointer().mask & X.Mod2Mask:
        key_up("ctrl")
        keys("num")
        key_down("ctrl")
    (key_up if how else key_down)(NUMBER_PAD[code])


FIRST = [
    "right click beside the picture", "the color of text", "choices are remembered", "broken choices", "higher and lower numbers", "the list of emojis",
    "the sizes of text", "the outline of text", "boxes behind text", "scrolling the fonts", "a font that is gone", "copies, order and delete", "the menu of a text",
]
SECOND = [
    "back to the first file", "no way back after black out", "the automatic background", "steps of zoom", "turning and flipping", "a picture on top",
    "a background and drawings", "colors of the background", "no background", "own colors", "frames", "shape and placement", "even margins", "for every screenshot",
]
_count = len(CHECKS)
with apart():
    first = borrow("editor", FIRST)
    second = borrow("editor2", SECOND, to_front=to_front, file_window=drawing.file_window,
                    user32=SimpleNamespace(keybd_event=number_pad, MapVirtualKeyW=lambda *_: 0, SetForegroundWindow=to_front))
first.Editor.button, first.Editor.press, first.Editor.text_button = button, press, text_button
first.to_front = to_front
first.STANDARD["TextFontFamily"] = "DejaVu Sans"

check_as_there = first.check


def check(name, *covers, settings=None, **more):
    """With the settings that every check of the editor starts with."""
    return check_as_there(name, *covers, settings=settings, **more)


same, true, close = first.same, first.true, first.close


# The window

@check("what the editor starts with", "Starts with Arrow", "Window is called \"Edit picture\" and has its own taskbar button", "The first tool after Select is Crop",
       "Red is the first colour for drawings and for text", "Buttons are grey when they can't do anything", "Editing does not stop new captures", fresh=True)
def _(t):
    picture = first.flat()
    copy(picture)
    e = first.Editor(t, picture, lambda: t.app.run("paste"))
    true("Arrow is chosen", e.is_on("Arrow"))
    true("it is in the list for a taskbar", e.handle in numbers(root(), "_NET_CLIENT_LIST"))
    true("and not left out of it", atom("_NET_WM_STATE_SKIP_TASKBAR") not in numbers(object_of(e.handle), "_NET_WM_STATE"))
    same("Undo and Redo are grey", [e.button(name).has("disabled") for name in ("Undo", "Redo")], [True, True])
    e.draw(60, 60, 200, 60)
    keys("esc")
    time.sleep(0.2)
    same("after a drawing", [e.button(name).has("disabled") for name in ("Undo", "Redo")], [False, True])
    e.press("Crop")
    true("the second button is Crop", e.is_on("Crop"))
    keys("t")
    e.click(60, 200)
    write("abc")
    keys("enter")
    t.app.capture()
    keys("esc")
    t.app.no_overlay()
    to_front(e.handle)
    drawings = e.drawings()
    same("the colors", [one["Color"] for one in drawings], [first.number_of(first.RED)] * 2)


@check("the size of the window of the editor", "Window can be resized, minimised and maximised", "Window can't be made so small that buttons are lost; the picture keeps 240 pixels",
       "Picture fits again when the window changes size, unless zoomed in")
def _(t):
    e = first.opened(t, first.flat(3000, 1800))
    before, usual = e.zoom, e.client
    states = lambda: numbers(object_of(e.handle), "_NET_WM_STATE")
    ask_window(e.handle, "_NET_WM_STATE", 1, atom("_NET_WM_STATE_MAXIMIZED_VERT"), atom("_NET_WM_STATE_MAXIMIZED_HORZ"), 2)
    wait("it is as large as the screen", lambda: atom("_NET_WM_STATE_MAXIMIZED_VERT") in states() and e.client[2] >= W - 4)
    time.sleep(0.4)
    e.find_picture()
    true(f"the picture grew with it: {before} to {e.zoom}", e.zoom > before)
    ask_window(e.handle, "_NET_WM_STATE", 0, atom("_NET_WM_STATE_MAXIMIZED_VERT"), atom("_NET_WM_STATE_MAXIMIZED_HORZ"), 2)
    wait("it has its size again", lambda: abs(e.client[2] - usual[2]) <= 2 and abs(e.client[3] - usual[3]) <= 2)
    # Far too small. The window manager keeps to what the window says is its smallest size.
    ask_window(e.handle, "_NET_MOVERESIZE_WINDOW", 1 << 10 | 1 << 11 | 2 << 12, 0, 0, 100, 100)
    time.sleep(0.6)
    x_, y, w, h = e.client
    true(f"smaller than before: {w}, {h}", w < usual[2] - 100 and h < usual[3] - 100)
    true(f"room for the picture: {h - 84 - 24 - 64}", h - 84 - 24 - 64 >= 238)
    below = words((x_, y + h - 56, x_ + w, y + h - 8))
    true(f"the buttons with words: {below}", find_words("Background", below) and find_words("Save", below))
    true("Background ends before Copy begins", e.button("Zoom in").right < e.button("Copy").left)
    e.find_picture()
    # What has no room is behind the button before the color, at the end of the tools.
    bar = pixels(screen((x_, y + 20, x_ + w, y + 56)))
    drawn_ = numpy.flatnonzero(numpy.diff(bar.astype(int), axis=0).__abs__().max(axis=(0, 2)) > 40)
    ends = [int(one) for one, after in zip(drawn_, [*drawn_[1:], 10 ** 6]) if after - one > 9]
    starts = [int(drawn_[0]), *(int(after) for one, after in zip(drawn_, drawn_[1:]) if after - one > 9)]
    middles = [(a + b) // 2 for a, b in zip(starts, ends)]
    true(f"all tools are inside: {middles}", middles[0] > 8 and middles[-1] < w - 8)
    click(x_ + middles[-2], y + 38)
    rows = [row.name for row in wait("the menu of More tools", t.app.rows)]
    true(f"the last tool is in the menu: {rows}", "Ruler" in rows)
    t.app.choose("Ruler")
    e.draw(100, 100, 1500, 100)
    keys("esc")
    ask_window(e.handle, "WM_CHANGE_STATE", 3)
    wait("minimised", lambda: not is_open(e.handle))
    to_front(e.handle)
    same("drawn with the tool from the menu", first.kinds(e.drawings()), ["ruler"])


@check("tools that are turned off, in the editor", "Tools the user turned off have no letter and no button", settings={"EnabledTools": ["rect", "select", "line", "text", "blur"], "CutOutToolIntroduced": True, "BlackoutToolIntroduced": True, "SpotlightToolIntroduced": True})
def _(t):
    e = first.opened(t)
    x_, y, w, h = e.client
    move(*e.at(300, 200))
    keys("l")
    time.sleep(0.2)
    seen = pixels(screen((x_, y + 24, x_ + w, y + 52)))
    columns = numpy.flatnonzero((abs(seen - seen[0, 2]).max(axis=-1) > 60).any(axis=0))
    groups = 1 + int((numpy.diff(columns) > 9).sum())
    same("buttons above the picture, with the color", groups, 6)
    # A, R and O would be other tools.
    keys("a")
    e.draw(60, 60, 260, 60)
    keys("esc", "r")
    e.draw(60, 120, 260, 120)
    keys("esc", "o")
    e.draw(60, 180, 260, 180)
    same("only lines", first.kinds(e.drawings()), ["line"] * 3)


@check("the order of the tools in the editor", "Tool order set by the user is not used in the editor", settings={"ToolbarToolOrderIds": ["text", "arrow", "rect", "ocr", "select"]})
def _(t):
    e = first.opened(t)
    for n, name in enumerate(("Arrow", "Line", "Rectangle", "Circle", "Highlight", "Blur")):
        e.press(name)
        true(f"{name} is where it usually is", e.is_on(name))
        e.draw(60, 40 + 60 * n, 160, 80 + 60 * n)
        keys("esc")
    same("drawn", first.kinds(e.drawings()), ["arrow", "line", "rectshape", "circleshape", "highlight", "blurrect"])


LETTERS = {
    "A": "Arrow", "J": "Curved arrow", "L": "Line", "R": "Rectangle", "O": "Circle", "D": "Draw", "T": "Text", "N": "Step number", "M": "Emoji", "H": "Highlight",
    "X": "Black out", "B": "Blur", "S": "Spotlight", "G": "Magnifier", "E": "Eraser", "U": "Ruler",
}


@check("every letter picks its tool", *(f"{letter} picks {name} (" for letter, name in LETTERS.items()), "C crops, only in the editor", "Tool letters do nothing while typing text")
def _(t):
    e = first.opened(t)
    move(*e.at(300, 200))
    for letter, name in [*LETTERS.items(), ("C", "Crop"), ("V", "Select")]:
        keys(letter.lower())
        # The list of emojis takes the letters after this one.
        if letter == "M":
            time.sleep(0.2)
            true("M picks Emoji", e.is_on(name))
            keys("esc")
            continue
        wait(f"{letter} picks {name}", lambda: e.is_on(name), 2)
    first.typing(e, "larch")
    true("still Text", e.is_on("Text"))
    keys("enter")
    same("all letters are in the text", [one.get("Text") for one in e.drawings()], ["larch"])


@check("what each tool draws", "Arrow: drag from tail to tip", "Line: drag from end to end", "Rectangle and circle: drag a box", "Highlight: drag a yellow see-through box",
       "Blur: drag a box that turns into large blocks", "Black out: drag a solid black box with hard edges", "Step number: click places 1, 2, 3 and so on")
def _(t):
    picture = first.field()
    e = first.opened(t, picture, choices={"FillShapes": False})
    for key, *area in (("a", 40, 40, 160, 80), ("l", 200, 40, 320, 80), ("r", 360, 40, 440, 90), ("o", 480, 40, 560, 90), ("h", 40, 140, 160, 200), ("b", 200, 140, 320, 200),
                       ("x", 360, 140, 440, 200)):
        keys(key)
        e.draw(*area)
        keys("esc")
    keys("n")
    for x_ in (60, 160, 260):
        e.click(x_, 300)
    done = e.drawings()
    same("numbers", [one["Number"] for one in done if "Number" in one], [1, 2, 3])
    ends = {one["$type"]: [*one["From"], *one["To"]] for one in done if "From" in one}
    close("the arrow", ends["arrow"], (40, 40, 160, 80))
    close("the line", ends["line"], (200, 40, 320, 80))
    boxes = {one["$type"]: one["Rect"] for one in done if "Rect" in one}
    close("the rectangle", boxes["rectshape"], (360, 40, 80, 50))
    close("the circle", boxes["circleshape"], (480, 40, 80, 50))
    was, now = pixels(picture), pixels(e.result)
    true("black with hard edges", not now[140:200, 360:440].any() and (now[138, 360:440] == was[138, 360:440]).all() and (now[140:200, 358] == was[140:200, 358]).all())
    yellow = (now[150:190, 50:150].astype(int) - was[150:190, 50:150]).mean(axis=(0, 1))
    true(f"more red and green, not more blue: {yellow}", min(yellow[:2]) > 15 and yellow[2] < 3)
    true("the picture is seen through it", now[150:190, 50:150].std(axis=(0, 1)).max() > 5)
    blocks = now[150:190, 210:310]
    true("large blocks: many neighbors are the same", (abs(numpy.diff(blocks.astype(int), axis=1)).max(axis=-1) == 0).mean() > 0.6)


@check("moving by the keys and making copies", "Arrow keys move the picked drawing 1 pixel, with Shift 10", "Ctrl+D makes a copy 16 pixels right and down, and picks it", "Menu: Duplicate (Ctrl+D)",
       "Menu: Delete (Del)", "Right click a drawing (editor only) opens its menu and picks it")
def _(t):
    e = first.opened(t, choices={"FillShapes": True})
    keys("r")
    e.draw(100, 100, 160, 140)
    keys("esc")
    e.pick(130, 120)
    keys("right", "right", "down", "shift+down", "shift+left")
    keys("ctrl+d", "right")
    keys("esc")
    e.choose(100, 118, "Duplicate")
    keys("shift+right", "shift+right", "shift+right", "shift+right")
    keys("esc")
    e.choose(100, 118, "Delete")
    # The first is at 92, 111; its copy 16 further and one to the right; that of the menu 16 and 40.
    found = sorted(one["Rect"][:2] for one in e.drawings())
    same("what is left", found, [[109, 127], [148, 127]])


# Buttons at the bottom

@check("a pin from the editor", "Pin on top (Capture/EditorBar")
def _(t):
    e = first.opened(t, first.flat(420, 310, first.GREEN))
    e.press("Pin on top")
    pin = t.app.window("Pinned capture")
    same("its size", pin.size, (420, 310))
    true("the editor stays", not e.is_gone())
    left, top, right, bottom = pin.area
    # A new pin asks for the keyboard a second time, in case the window manager gave it to another one.
    time.sleep(0.5)
    to_front(e.handle)
    t.page.to_front()
    time.sleep(0.3)
    true("on top of all", is_near(color_at((left + right) // 2, (top + bottom) // 2), first.GREEN, 3))


@check("the keyboard on the buttons of the editor", "Buttons show a ring for keyboard focus")
def _(t):
    e = first.opened(t)
    keys("l")
    e.draw(60, 60, 200, 60)
    keys("esc")
    x_, y, w, h = e.client
    bar = x_, y + h - 60, x_ + w, y + h - 4
    move(*e.at(300, 300))
    time.sleep(0.3)
    before = screen(bar)
    keys("tab")
    time.sleep(0.3)
    left, top, right, bottom = first.box(first.changed(screen(bar), before, 20))
    close("the ring is around Undo", (left + bar[0], top + bar[1], right + bar[0], bottom + bar[1]), e.button("Undo").area, 5)
    keys("enter")
    time.sleep(0.3)
    true("Enter presses it", e.button("Undo").has("disabled"))
    true("the line is gone", is_like(e.seen(), e.picture, 3))


@check("tips of the buttons at the bottom", "Buttons have tool tips with their shortcut")
def _(t):
    e = first.opened(t)
    x_, y, w, h = e.client
    # Redo only has a tip while it does something.
    e.press("Rectangle")
    e.draw(100, 100, 200, 200)
    keys("ctrl+z")
    for name, wanted in (("Redo", "Redo Ctrl+Shift+Z"), ("Rotate or flip", "Rotate or flip Ctrl+R"), ("Copy", "Copy Ctrl+C")):
        move(*e.at(300, 200))
        time.sleep(0.3)
        middle = e.button(name).middle
        move(middle[0] - 1, middle[1]), move(*middle)
        near = max(x_, middle[0] - 130), y + h - 94, min(x_ + w, middle[0] + 130), y + h - 50
        wait(f"the tip {wanted}", lambda: find_words(wanted, words(near)), 4, 0.3)


@check("a tip has no shadow", "Tips have no shadow", "Linux: no popup shadow without window effects")
def _(t):
    e = first.opened(t)
    x_, y, w, h = e.client
    middle = e.button("Copy").middle
    near = max(x_, middle[0] - 160), y + h - 130, min(x_ + w, middle[0] + 160), y + h - 44
    move(*e.at(300, 200))
    time.sleep(0.8)
    before = pixels(screen(near))
    move(middle[0] - 1, middle[1]), move(*middle)
    wait("the tip", lambda: find_words("Copy Ctrl+C", words(near)), 4, 0.3)
    time.sleep(0.5)
    off = abs(pixels(screen(near)) - before).max(axis=-1)

    def box(there):
        rows, columns = numpy.flatnonzero(there.any(axis=1)), numpy.flatnonzero(there.any(axis=0))
        return [int(one) for one in (columns[0], rows[0], columns[-1], rows[-1])]
    # A shadow would be a little darker for some pixels around it.
    faint, clear = box(off[:-16] > 1), box(off[:-16] > 9)
    true(f"nothing around it is darker: {faint} and {clear}", max(abs(one - other) for one, other in zip(faint, clear)) <= 1)


@check("printing from the editor", "Print (Ctrl+P)")
def _(t):
    e = first.opened(t, first.flat(300, 200, first.GREEN))
    keys("ctrl+p")
    wait("a program is asked to open it", t.opened, 15)
    file = Path(t.opened()[-1].removeprefix("file://").replace("%20", " "))
    true(f"a PDF: {file}", file.suffix == ".pdf" and file.read_bytes().startswith(b"%PDF"))
    true("the editor stays", not e.is_gone())


# Text

@check("what a text starts with", "Text starts bold", "Text starts with an outline", "Click to start typing", "A small bar above the text has Bold", fresh=True)
def _(t):
    picture = first.flat()
    copy(picture)
    e = first.Editor(t, picture, lambda: t.app.run("paste"))
    first.typing(e, "abc", 60, 200)
    bar = t.app.part("Bold")
    true("the bar is above the text", bar.bottom < e.at(0, 200)[1])
    said = words((bar.left - 8, bar.top - 8, t.app.part("Font").right + 8, bar.bottom + 8))
    true(f"the size is on it: {said}", find_words("24", said))
    keys("enter")
    text = e.drawings()[0]
    same("text, bold, outline, italic", (text["Text"], text["Bold"], text["Stroke"], text["Italic"]), ("abc", True, True, False))


@check("where the bar for text is", "The text bar goes below the text when there is no room above", "Text bar buttons have tool tips")
def _(t):
    e = first.opened(t)
    first.typing(e, "abc", 60, 200)
    bold = t.app.part("Bold")
    true("above the text", bold.bottom < e.at(0, 200)[1])
    for name in ("Bold", "Italic", "Decrease font size"):
        move(*e.at(560, 20))
        time.sleep(0.3)
        part = t.app.part(name)
        around = max(e.client[0], part.middle[0] - 110), part.top - 50, part.middle[0] + 110, part.bottom + 50
        without = words(around)
        true(f"no tip {name} yet: {without}", not find_words(name, without))
        move(part.middle[0] - 1, part.middle[1]), move(*part.middle)
        wait(f"the tip {name}", lambda: find_words(name, words(around)), 4, 0.3)
    keys("enter", "esc")
    e.close()
    t.app.capture()
    keys("t")
    click(200, 20)
    write("abc")
    true("below the text at the top of the screen", t.app.part("Bold").top > 45)
    keys("esc", "esc")


@check("letters of keyboards of other countries")
def _(t):
    # Most keyboards give these numbers, which are older than Unicode.
    older = {"\u044f": 0x6D1, "\u0416": 0x6F6, "\u03b1": 0x7E1, "\u05d0": 0xCE0, "\u0e01": 0xDA1, "\u0105": 0x1B1, "\u011f": 0x2BB, "\u0159": 0x1F8, "\u0627": 0x5C7, "\u20ac": 0x20AC}
    e = first.opened(t)
    keys("t")
    e.click(60, 100)
    for letter, symbol in older.items():
        write_large(letter, symbol)
    keys("enter")
    same("what was typed", e.drawings()[0]["Text"], "".join(older))
    e = first.opened(t)
    keys("t")
    e.click(60, 100)
    for letter in older:
        write_large(letter)
    keys("enter")
    same("the same letters as Unicode", e.drawings()[0]["Text"], "".join(older))


@check("another keyboard while OddSnap runs, and the third of three")
def _(t):
    def keyboard(*about):
        subprocess.run(["setxkbmap", *about], check=True, timeout=20)
        time.sleep(0.4)

    def press(*codes):
        for code in codes:
            for kind in (X.KeyPress, X.KeyRelease):
                xtest.fake_input(x(), kind, code)
                x().sync()
                time.sleep(0.03)

    f, caps_lock = 41, 66
    e = first.opened(t)
    keys("t")
    e.click(60, 100)
    try:
        press(f)
        keyboard("ru")
        press(f)
        # Caps Lock goes to the next one.
        keyboard("-layout", "us,ru,gr", "-option", "", "-option", "grp:caps_toggle")
        press(f, caps_lock, f, caps_lock, f, caps_lock, f)
    finally:
        keyboard("-layout", "us", "-option", "")
    press(f)
    keys("enter")
    same("what was typed", e.drawings()[0]["Text"], "f\u0430f\u0430\u03c6ff")


@check("letters of other fonts, and the order of mixed text", "Letters the font lacks come from another installed font", "Mixed text is put in the right order")
def _(t):
    def ink(text):
        """The letters alone, as they are in the finished picture."""
        e = first.opened(t, choices={"TextFontFamily": "DejaVu Sans Mono", "TextStroke": False, "TextShadow": False, "TextBackground": False, "TextBold": False})
        first.typing(e, text)
        keys("enter")
        time.sleep(0.2)
        found = abs(second.whole(e).astype(int) - pixels(first.flat()).astype(int)).max(axis=-1) > 60
        e.close()
        true(f"{text!r} is drawn", found.any())
        rows, columns = numpy.flatnonzero(found.any(axis=1)), numpy.flatnonzero(found.any(axis=0))
        return found[rows[0]:rows[-1] + 1, columns[0]:columns[-1] + 1]

    def alike(one, other):
        """How much of two pictures of letters is the same, at the best place."""
        high, wide = max(one.shape[0], other.shape[0]) + 4, max(one.shape[1], other.shape[1]) + 4
        best = 0
        for down in range(4):
            for right in range(4):
                a, b = numpy.zeros((2, high, wide), bool)
                a[2:2 + one.shape[0], 2:2 + one.shape[1]] = one
                b[down:down + other.shape[0], right:right + other.shape[1]] = other
                best = max(best, (a & b).sum() / (a | b).sum())
        return best

    # DejaVu Sans Mono has none of these. A letter that no font has is a box, the same one for all.
    thai = [ink(letter) for letter in "\u0e01\u0e2d\u0e21"]
    pairs = [alike(thai[0], thai[1]), alike(thai[0], thai[2]), alike(thai[1], thai[2])]
    true(f"three letters of Thai are not the same box: {pairs}", max(pairs) < 0.8)
    # Hebrew goes from right to left, also behind a Latin letter.
    latin, begin_, end_ = ink("W"), ink("\u05d0"), ink("\u05dc")
    row = ink("W\u05d0\u05d1\u05dc")
    true("three letters more are wider", row.shape[1] > latin.shape[1] * 2)

    def cut(picture, wanted, at_right):
        part = picture[:, -wanted.shape[1]:] if at_right else picture[:, :wanted.shape[1]]
        rows = numpy.flatnonzero(part.any(axis=1))
        return part[rows[0]:rows[-1] + 1]
    ends = {"W at the left": alike(cut(row, latin, False), latin), "the first Hebrew letter at the right": alike(cut(row, begin_, True), begin_)}
    others = {"the last Hebrew letter at the right": alike(cut(row, end_, True), end_)}
    print(f"      {ends} {others}", flush=True)
    true(f"the order: {ends}, and not {others}", min(ends.values()) > 0.75 and max(others.values()) < min(ends.values()))


@check("fonts are found and get a star", "Font search finds fonts that hold every typed word", "Clicking the star adds or removes a favourite", "A star marks favourite fonts, which come first")
def _(t):
    def done():
        keys("enter")
        if t.app.find("Bold"):
            keys("enter")

    e = first.opened(t)
    first.typing(e, "abc")
    first.fonts(e)
    write("mono deja")
    time.sleep(0.4)
    e.in_popup(228, 64)
    e.in_popup(80, 64)
    done()
    found = e.choices()
    same("the font", found["TextFontFamily"], "DejaVu Sans Mono")
    same("favorites", found["FavoriteFonts"], ["DejaVu Sans Mono"])
    e = first.opened(t, choices={"FavoriteFonts": ["DejaVu Serif"]})
    first.typing(e, "abc")
    first.fonts(e)
    move(e.popup[0] + 80, e.popup[1] + 64)
    wheel(60)
    e.in_popup(80, 64)
    done()
    same("the first of all is the favorite", e.drawings()[0]["FontFamily"], "DejaVu Serif")
    e = first.opened(t, choices={"FavoriteFonts": ["DejaVu Serif"]})
    first.typing(e, "abc")
    first.fonts(e)
    write("dejavu serif")
    time.sleep(0.4)
    e.in_popup(228, 64)
    keys("esc")
    same("removed by a second click", e.choices()["FavoriteFonts"], [])


@check("the fields for a search", "Font search box shows \"Search fonts...\" when empty", "Emoji search box shows \"Search emoji...\" when empty")
def _(t):
    e = first.opened(t)
    first.emojis(e)
    x_, y = e.popup
    wait("the words in the field for emojis", lambda: find_words("Search emoji...", words((x_, y, x_ + 332, y + 46))), 4)
    write("love")
    time.sleep(0.3)
    true("gone once something is typed", not find_words("Search emoji...", words((x_, y, x_ + 332, y + 46))))
    keys("esc", "esc")
    first.typing(e, "abc")
    x_, y = first.fonts(e)
    wait("the words in the field for fonts", lambda: find_words("Search fonts...", words((x_, y, x_ + 260, y + 46))), 4)


@check("how large emojis are", "Emoji starts at 32 pixels", "Wheel changes emoji size by 4, from 16 to 128", "Click stamps the emoji in the middle of the pointer, again and again", "Wheel scrolls the list by one row")
def _(t):
    e = first.opened(t)
    first.emojis(e)
    move(e.popup[0] + 24, e.popup[1] + 64)
    wheel(-1)
    time.sleep(0.2)
    e.in_popup(24, 64)
    e.click(80, 100), e.click(180, 100)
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
    true("one of the second row", done[0]["Emoji"] not in "\U0001F600\U0001F603\U0001F604\U0001F601\U0001F605\U0001F602\U0001F923\U0001F609")
    close("the middle across", [one["Pos"][0] + one["Size"] / 2 for one in done], [80, 180, 80, 180, 400], 1)
    close("the middle down", [one["Pos"][1] + one["Size"] / 2 for one in done], [100, 100, 250, 250, 200], 1)


# Sizes

@check("another size with its window", "Resize asks for width or height; the other follows in proportion", "Resize allows 1 to 16000 pixels a side", "Resize button is grey for sizes that are not allowed",
       "Drawings grow or shrink along with the picture", "The editor waits while Resize, Background or another question is open", "Resize starts with the width selected; Enter resizes")
def _(t):
    e = first.opened(t, first.flat(600, 300))
    keys("l")
    e.draw(100, 100, 300, 100)
    keys("esc")
    e.press("Resize")
    window = t.app.window("Resize")
    time.sleep(0.4)
    # The editor behind it gets no clicks: this would be another line.
    drag(*e.at(10, 150), *e.at(65, 150))
    time.sleep(0.2)
    to_front(window.handle)
    sizes = lambda: (t.app.find("Width").value, t.app.find("Height").value)
    is_off = lambda: t.app.find("Resize").has("disabled")
    for width, height, is_allowed in (("0", None, False), ("16001", None, False), ("16000", "8000", True), ("300", "150", True)):
        t.app.find("Width").click()
        keys("ctrl+a")
        write(width)
        time.sleep(0.25)
        same(f"{width} is allowed", not is_off(), is_allowed)
        if height:
            same(f"both for {width}", sizes(), (width, height))
    t.app.find("Height").click()
    keys("ctrl+a")
    write("600")
    time.sleep(0.2)
    same("the width follows", sizes()[0], "1200")
    t.app.press("Resize")
    t.app.no_window("Resize")
    to_front(e.handle)
    e.press("Resize")
    t.app.window("Resize")
    time.sleep(0.4)
    # The width is selected, so this takes its place.
    write("900")
    keys("enter")
    t.app.no_window("Resize")
    to_front(e.handle)
    found = e.drawings()
    same("size", e.result.size, (900, 450))
    same("only the first line", first.kinds(found), ["line"])
    scale = 900 / e.all["Shown"][2]
    close("the line", [part * scale for part in (*found[0]["From"], *found[0]["To"])], (150, 150, 450, 150), 2)


@check("sizes by one click", "Resize has buttons for 25, 50, 75, 100 and 200%")
def _(t):
    e = first.opened(t, first.flat(400, 200))
    for name, size in (("25%", (100, 50)), ("50%", (200, 100)), ("75%", (300, 150)), ("200%", (800, 400))):
        e.press("Resize")
        window = t.app.window("Resize")
        true(f"{name} can be read", find_words(name, words((window.area[0] + 8, window.area[1] + 86, window.area[2] - 8, window.area[1] + 128))))
        t.app.press("100%")
        t.app.press(name)
        t.app.press("Resize")
        t.app.no_window("Resize")
        time.sleep(0.3)
        found = second.whole(e)
        same(f"the size with {name}", (found.shape[1], found.shape[0]), size)
        keys("ctrl+z")
        time.sleep(0.3)


# Backgrounds

@check("what the window for backgrounds starts with", "Background: OddSnap blue, the default", "Frame: None, the default", "Background window shows a live preview, on a checkerboard",
       "Space around it: 0 to 20%, default 7", "Round corners: 0 to 40, default 10", "Shadow: 0 to 100, default 50", fresh=True)
def _(t):
    picture = first.flat(color=second.PURPLE)
    copy(picture)
    e = first.Editor(t, picture, lambda: t.app.run("paste"))
    e.press("Background")
    window = t.app.window("Background")
    time.sleep(0.6)
    left, top, right, bottom = window.area
    stage = (left, top, right - 312, bottom - 72)
    true("the picture is in the preview", box_of(screen(stage), (90, 30, 120), 6))
    edge = pixels(screen((left + 2, top + 2, left + 34, top + 34)))
    same("two colors of a checkerboard", len({tuple(int(part) for part in one) for one in edge.reshape(-1, 3)}), 2)
    # Another one changes it at once, without Apply.
    before = screen(stage)
    t.app.press("White")
    wait("the preview follows", lambda: differs(before, screen(stage)) > 0.02, 3)
    t.app.press("OddSnap blue")
    wait("and back", lambda: differs(before, screen(stage), 12) < 0.02, 3)
    t.app.press("Apply")
    t.app.no_window("Background")
    time.sleep(0.4)
    found = second.whole(e)
    same("7% of space", found.shape[:2], (484, 684))
    true(f"blue: {found[60, 20]}", found[60, 20, 2] > found[60, 20, 0] + 40)
    look = t.app.settings()["Backdrop"]
    same("what is remembered", [look.get(name) for name in ("Background", "Frame", "Padding", "Corners", "Shadow")], ["hills", 0, 7, 10, 50])


@check("the ends of space, corners and shadow", settings={})
def _(t):
    e = first.opened(t, first.flat(color=(90, 30, 120)), look={"Background": "gray"})
    t.app.wanted = None
    for key, wanted in (("end", [20, 40, 100]), ("home", [0, 0, 0])):
        to_front(e.handle)
        e.press("Background")
        t.app.window("Background")
        for name in ("Space around it", "Round corners", "Shadow"):
            t.app.press(name, kind="slider")
            keys(key)
            time.sleep(0.15)
        t.app.press("Apply")
        t.app.no_window("Background")
        time.sleep(0.4)
        found = second.whole(e)
        same("the size", found.shape[:2], (640, 840) if key == "end" else (400, 600))
        look = t.app.settings()["Backdrop"]
        same(f"at the {key}", [look[name] for name in ("Padding", "Corners", "Shadow")], wanted)
        if key == "end":
            true("round corners", tuple(found[122, 122]) != (90, 30, 120))
            true("a shadow", (abs(found[525:560, 300:500] - second.BACK_GRAY).max(axis=-1) > 8).mean() > 0.5)
        keys("ctrl+z")
        time.sleep(0.2)


@check("waves and plain colors", "Background: six wave pictures", "Background: five plain colours, white, cream, gray, blue, black")
def _(t):
    e = first.opened(t, look=second.LOOK)
    margin = lambda found: numpy.concatenate([found[4:38].reshape(-1, 3), found[-38:-4].reshape(-1, 3)])
    plain = {name: margin(second.look_of(e, name)) for name in ("White", "Cream", "Gray", "Blue", "Black")}
    for name, part in plain.items():
        same(f"{name} has one color", len({tuple(one) for one in part[::7]}), 1)
    colors = {name: tuple(int(one) for one in part[0]) for name, part in plain.items()}
    same("white and black", (colors["White"], colors["Black"][0] < 40), ((255, 255, 255), True))
    same("all are different", len(set(colors.values())), 5)
    waves = [margin(second.look_of(e, f"Waves {n}")) for n in range(1, 7)]
    true("no wave picture is flat", all(part.std(axis=0).max() > 4 for part in waves))
    true("each is another one", all(abs(one.astype(int) - other).mean() > 3 for n, one in enumerate(waves) for other in waves[n + 1:]))


@check("a picture of the user as background", "Background: Choose a picture (png, jpg, jpeg, bmp, webp), fills the space", "Cancelling that file window keeps the old background", "A picture that is gone is replaced by the first blend")
def _(t):
    e = first.opened(t, look=second.LOOK)
    file = second.stored(first.flat(300, 300, first.GREEN), "back.png")
    sunset = second.look_of(e, "Sunset")
    second.choose_look(e, "White")
    e.press("Background")
    t.app.press("Choose a picture...")
    dialog = file_dialog(t)
    keys("esc")
    wait("the window for a file is gone", lambda: dialog.handle not in [one.handle for one in t.app.windows()])
    t.app.press("Apply")
    t.app.no_window("Background")
    time.sleep(0.4)
    same("still white", tuple(second.whole(e)[5, 5]), (255, 255, 255))
    e.press("Background")
    t.app.press("Choose a picture...")
    drawing.file_window(t, file)
    t.app.press("Apply")
    t.app.no_window("Background")
    time.sleep(0.4)
    found = second.whole(e)
    true("the picture is all around", (abs(found[:40] - first.GREEN) <= 2).all() and (abs(found[:, :40] - first.GREEN) <= 2).all())
    e.close()
    file.unlink()
    e = first.opened(t, look=second.LOOK | {"Background": "image", "ImagePath": str(file)})
    second.choose_look(e)
    found = second.whole(e)
    same("size", found.shape, sunset.shape)
    true("the first blend instead", (abs(found[:40] - sunset[:40]) <= 6).mean() > 0.99)


# Kept drawings

@check("drawings of a file with another name", "Renaming or moving a picture does not lose its drawings", "Drawings are kept apart on this computer, never inside the picture")
def _(t):
    def draw(e):
        keys("l")
        e.draw(60, 100, 260, 100)

    kept = lambda: set((DATA / "drawings").glob("*.drawing"))
    before = kept()
    file = second.first_file(t, draw=draw)
    true("nothing of them is in the file", b"drawing" not in file.read_bytes().lower())
    # They are written after the file, and which file they belong to is read from it then.
    wait("they are in the folder of OddSnap", lambda: kept() - before)
    second.FILES.mkdir(parents=True, exist_ok=True)
    other = second.FILES / "another name.png"
    # Only a file of the history opens with its drawings. It is there with its new name, as if it had been given it there.
    t.app.quit()
    shutil.move(file, other)
    history = sqlite3.connect(HISTORY / "history.db", timeout=10)
    with history:
        changed = history.execute("UPDATE history_entries SET file_path = ?, file_name = ? WHERE file_path = ?", (str(other), other.name, str(file))).rowcount
    history.close()
    same("entries of the history with another name", changed, 1)
    t.app.launch()
    e = first.opened_file(t, other)
    e.pick(160, 100)
    keys("delete")
    time.sleep(0.2)
    true("the line could be taken away", is_like(second.whole(e), first.flat(), 2))


dress(CHECKS[_count:])
