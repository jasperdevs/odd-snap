"""More of the capture screen: what is on the bar and where, its menu and tips, the keys of the tools, windows and their parts,
the size and the magnifier, changing an area, the quick toolbar, and waiting before a capture.

Some checks are those of Windows, with windows of other programs that X has. The bar is drawn, so its buttons are where its
design puts them, and their tips say what they are.
"""
import importlib.util

from base import *

_before = {name: one for name, one in sys.modules.items() if name.startswith("part_")}
_count = len(CHECKS)
_about = importlib.util.spec_from_file_location("own_more_editor", HERE / "part_more_editor.py")
more = importlib.util.module_from_spec(_about)
_about.loader.exec_module(more)
del CHECKS[_count:]
Spot, is_blue = more.Spot, more.is_blue

QUIET = {"WindowDetection": 0, "ShowCaptureMagnifier": False, "DefaultCaptureMode": 0}
ADJUST = QUIET | {"AdjustScreenshotArea": True}
SEEN = {"CutOutToolIntroduced": True, "BlackoutToolIntroduced": True, "SpotlightToolIntroduced": True}

# Every tool in its usual order: its name in the settings, its name, its section, and whether it draws.
TOOLS = {
    "select": ("Select", 0, True), "rect": ("Rectangle select", 1, False), "center": ("Center select", 1, False), "free": ("Freeform select", 1, False),
    "_fullscreen": ("Fullscreen capture", 1, False), "_activeWindow": ("Active window", 1, False), "_scrollCapture": ("Scroll capture", 1, False), "_record": ("Record", 1, False),
    "ocr": ("OCR", 2, False), "picker": ("Color picker", 2, False), "scan": ("QR/Barcode", 2, False), "sticker": ("Sticker", 2, False),
    "arrow": ("Arrow", 11, True), "curvedArrow": ("Curved arrow", 11, True), "line": ("Line", 11, True), "rectShape": ("Rectangle", 11, True), "circleShape": ("Circle", 11, True), "draw": ("Draw", 11, True),
    "text": ("Text", 12, True), "step": ("Step number", 12, True), "emoji": ("Emoji", 12, True), "highlight": ("Highlight", 12, True),
    "blackout": ("Black out", 13, True), "blur": ("Blur", 13, True), "spotlight": ("Spotlight", 13, True), "magnifier": ("Magnifier", 13, True),
    "eraser": ("Eraser", 14, True), "cutout": ("Cut out", 14, True), "ruler": ("Ruler", 14, True),
}


# The bar, its menu and its tips

def buttons_of(ids, has_more=True):
    """How long a bar with these tools is, and the middle of each of its buttons from its start."""
    ends = [i for i in range(len(ids) - 1) if TOOLS[ids[i]][1] != TOOLS[ids[i + 1]][1] and not (TOOLS[ids[i]][2] and TOOLS[ids[i + 1]][2])] + [len(ids) - 1 + has_more]
    names, places, along = [TOOLS[one][0] for one in ids] + ["More tools"] * has_more + ["Color", "Close"], {}, 4
    for i, name in enumerate(names):
        places[name] = along + 18
        along += 40 + 12 * (i in ends)
    # The space behind the last button is as wide as that at the end of the bar.
    long = along
    return long, places


def on_the_top(ids, has_more=True):
    """The bar at the top: its left and right end, and where the middle of each button is."""
    long, places = buttons_of(ids, has_more)
    left = (W - long) // 2
    return (left, left + long), {name: left + at for name, at in places.items()}


def box(before, area, by=12):
    """Around everything that is not as before in this area, or None."""
    changed = (abs(pixels(screen(area)) - pixels(before.crop(area))).max(axis=-1) > by)
    rows, columns = changed.mean(axis=1) > 0.04, changed.mean(axis=0) > 0.04
    if not rows.any() or not columns.any():
        return None
    rows, columns = numpy.flatnonzero(rows), numpy.flatnonzero(columns)
    return area[0] + int(columns[0]), area[1] + int(rows[0]), area[0] + int(columns[-1]) + 1, area[1] + int(rows[-1]) + 1


def close_to(what, found, wanted, by=2):
    true(f"{what}: {found}, not {wanted}", found is not None and all(abs(a - b) <= by for a, b in zip(found, wanted)))


def tip_below(before, at_x, at_y=38, area=None, seconds=0.6):
    """What the tip says while the pointer is there, without its keys, and where it is. "" without a tip."""
    move(at_x - 1, at_y), move(at_x, at_y)
    time.sleep(seconds)
    place = box(before, area or (max(0, at_x - 170), 62, min(W, at_x + 170), 116), 20)
    if place is None:
        return "", None
    return " ".join(word for word, _ in words(place)), place


def is_called(said, name):
    """Whether these words are this name, with nothing but keys behind it."""
    said, name = bare(said.split("(")[0]), bare(name)
    return bool(said) and difflib.SequenceMatcher(None, said, name, autojunk=False).ratio() > 0.8


def tips_are(before, places, names=None):
    for name in names or places:
        said, _ = tip_below(before, places[name])
        true(f"the button at {places[name]} is {name}: its tip is {said!r}", is_called(said, name))
    move(300, 800)
    time.sleep(0.2)


def rows_of_menu(before, area=(600, 62, 1500, 700)):
    """The place of the menu behind More tools, and what its rows say."""
    place = wait("the menu", lambda: box(before, area), 3)
    time.sleep(0.2)
    place = box(before, area)
    count = round((place[3] - place[1] - 8) / 32)
    said = words(place)
    rows = []
    for n in range(count):
        top = place[1] + 4 + 32 * n
        # The keys are at the other end of the row.
        name = [(at[0], word) for word, at in said if top <= (at[1] + at[3]) / 2 < top + 32]
        name.sort()
        rows.append(" ".join(word for _, word in name))
    return place, rows


def says_row(row, name):
    """The row begins with this name. Its shortcut is behind it."""
    row, name = bare(row), bare(name)
    return difflib.SequenceMatcher(None, row[:len(name)], name, autojunk=False).ratio() > 0.79 or name in row


def rows_are(rows, wanted):
    same(f"how many rows there are in {rows}", len(rows), len(wanted))
    for row, name in zip(rows, wanted):
        true(f"the row {row!r} is {name}", says_row(row, name))


class Chrome:
    """The app, with the buttons of the usual bar at the top and the rows of its menu as parts."""

    def __init__(self, app):
        object.__setattr__(self, "app", app)

    def __getattr__(self, name):
        return getattr(self.app, name)

    def __setattr__(self, name, value):
        setattr(self.app, name, value)

    def menu(self):
        """How far left the menu goes, or None when it is closed. Its edge has one color, and the page has another in every row."""
        right = BAR["More tools"] + 18
        edge = pixels(screen((right - 400, 71, right, 72)))[0]
        end = color_at(right - 12, 68 + 8 + 32 * len(MORE) - 4)
        if not is_near(edge[-12], end, 3):
            return None
        others = numpy.flatnonzero(abs(edge - edge[-12]).max(axis=-1) > 6)
        others = others[others < 400 - 12]
        return right - 400 + (int(others[-1]) + 1 if len(others) else 0)

    def find(self, *names, window=None, kind=None):
        for name in names:
            if name in BAR:
                return Spot((BAR[name] - 18, 20, BAR[name] + 18, 56), name=name)
            if name in MORE and (left := self.menu()) is not None:
                top = 72 + 32 * MORE.index(name)
                return Spot((left, top, BAR["More tools"] + 18, top + 32), name=name)
        return None

    def part(self, *names, window=None, kind=None, seconds=3.0):
        return wait(f"a button {' or '.join(names)}", lambda: self.find(*names), seconds)

    def press(self, *names, window=None, kind=None, seconds=3.0):
        part = self.part(*names, seconds=seconds)
        part.click()
        time.sleep(0.3)
        return part


def choose_tool(t, name):
    """As a person does it: on the bar, or else in the menu, which is opened when it is closed."""
    if name not in BAR and t.app.find(name) is None:
        t.app.press("More tools")
    t.app.press(name)


# Windows of other programs

# A window whose parts can be read, as those of most programs. The parts are nested: area on the screen, name, parts.
READABLE = r'''
import json, os, sys, threading
import gi
from gi.repository import Gio, GLib
from Xlib import X, display

asked = json.loads(sys.argv[1])
ROOT, SPACE = "/org/a11y/atspi/accessible/root", "org.a11y.atspi."
places, inside = {}, {}

def add(path, part):
    places[path], inside[path] = part["area"], []
    for n, below in enumerate(part.get("parts", [])):
        inside[path].append(f"{path}_{n}")
        add(inside[path][-1], below)

add("/org/a11y/atspi/accessible/1", asked)
places[ROOT], inside[ROOT] = [0, 0, 0, 0], ["/org/a11y/atspi/accessible/1"]

left, top, right, bottom = asked["area"]
screen = display.Display()
name = screen.intern_atom
window = screen.screen().root.create_window(left, top, right - left, bottom - top, 0, X.CopyFromParent, background_pixel=0xC83C14, event_mask=0)
window.change_property(name("_NET_WM_NAME"), name("UTF8_STRING"), 8, asked["title"].encode())
window.set_wm_name(asked["title"])
window.change_property(name("_NET_WM_PID"), name("CARDINAL"), 32, [os.getpid()])
window.change_property(name("_NET_WM_WINDOW_TYPE"), name("ATOM"), 32, [name("_NET_WM_WINDOW_TYPE_SPLASH")])
window.change_property(name("_NET_WM_STATE"), name("ATOM"), 32, [name("_NET_WM_STATE_ABOVE")])
# It says where it is, as a program does that a person has moved.
window.set_wm_normal_hints(flags=1 | 2)
window.map()
screen.sync()

ABOUT = """<node>
<interface name="org.a11y.atspi.Accessible">
  <method name="GetChildren"><arg type="a(so)" direction="out"/></method>
  <method name="GetChildAtIndex"><arg type="i" direction="in"/><arg type="(so)" direction="out"/></method>
  <method name="GetIndexInParent"><arg type="i" direction="out"/></method>
  <method name="GetRole"><arg type="u" direction="out"/></method>
  <method name="GetRoleName"><arg type="s" direction="out"/></method>
  <method name="GetState"><arg type="au" direction="out"/></method>
  <method name="GetInterfaces"><arg type="as" direction="out"/></method>
  <property name="Name" type="s" access="read"/>
  <property name="Description" type="s" access="read"/>
  <property name="ChildCount" type="i" access="read"/>
</interface>
<interface name="org.a11y.atspi.Component">
  <method name="GetExtents"><arg type="u" direction="in"/><arg type="(iiii)" direction="out"/></method>
  <method name="GetAccessibleAtPoint"><arg type="i" direction="in"/><arg type="i" direction="in"/><arg type="u" direction="in"/><arg type="(so)" direction="out"/></method>
</interface>
<interface name="org.a11y.atspi.Application">
  <property name="Id" type="i" access="readwrite"/>
  <property name="ToolkitName" type="s" access="read"/>
  <property name="Version" type="s" access="read"/>
</interface>
</node>"""
session = Gio.bus_get_sync(Gio.BusType.SESSION)
address = session.call_sync("org.a11y.Bus", "/org/a11y/bus", "org.a11y.Bus", "GetAddress", None, None, 0, 4000, None).unpack()[0]
bus = Gio.DBusConnection.new_for_address_sync(address, Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION, None, None)
own = bus.get_unique_name()

def called(_bus, _sender, path, _interface, method, given, answer):
    given = given.unpack()
    if method == "GetChildren":
        found = GLib.Variant("(a(so))", ([(own, child) for child in inside[path]],))
    elif method == "GetChildAtIndex":
        found = GLib.Variant("((so))", ((own, inside[path][given[0]]),))
    elif method == "GetExtents":
        l, t, r, b = places[path]
        found = GLib.Variant("((iiii))", ((l, t, r - l, b - t),))
    elif method == "GetAccessibleAtPoint":
        x, y, _ = given
        is_there = lambda child: places[child][0] <= x < places[child][2] and places[child][1] <= y < places[child][3]
        found = GLib.Variant("((so))", ((own, next(filter(is_there, inside[path]), path)),))
    else:
        found = {"GetIndexInParent": GLib.Variant("(i)", (0,)), "GetRole": GLib.Variant("(u)", (39,)), "GetRoleName": GLib.Variant("(s)", ("panel",)),
                 "GetState": GLib.Variant("(au)", ([1 << 8 | 1 << 24 | 1 << 25 | 1 << 30, 0],)), "GetInterfaces": GLib.Variant("(as)", ([SPACE + "Accessible", SPACE + "Component"],))}[method]
    answer.return_value(found)

def read(_bus, _sender, path, _interface, what):
    return {"Name": GLib.Variant("s", asked["title"] if path != ROOT else "use"), "Description": GLib.Variant("s", ""), "ChildCount": GLib.Variant("i", len(inside[path])),
            "Id": GLib.Variant("i", 1), "ToolkitName": GLib.Variant("s", "use"), "Version": GLib.Variant("s", "1")}[what]

for path in places:
    for one in Gio.DBusNodeInfo.new_for_xml(ABOUT).interfaces:
        if path == ROOT or not one.name.endswith("Application"):
            bus.register_object(path, one, called, read, lambda *_: True)

def is_known(connection, result):
    connection.call_finish(result)
    print(window.id, flush=True)

bus.call("org.a11y.atspi.Registry", ROOT, SPACE + "Socket", "Embed", GLib.Variant("((so))", ((own, ROOT),)), None, 0, 4000, None, is_known)
GLib.MainLoop().run()
'''


class Windows:
    """Windows of other programs, closed again at the end. Each has a title, an area and a color; `parts` can be read by screen
    readers, with places inside of what they belong to. They are above the page."""

    def __init__(self, *asked):
        self.asked = [{"title": f"Window {n}", "area": (600, 300, 1000, 600), "color": (200, 60, 20)} | one for n, one in enumerate(asked)]
        self.pages, self.readable = [], []

    def __enter__(self):
        for one in self.asked:
            left, top, right, bottom = one["area"]
            if "parts" in one:
                self.readable.append(self.open_readable(one))
                continue
            color = "#{:02x}{:02x}{:02x}".format(*one["color"])
            # `free` has no title bar, but the window manager knows it all the same.
            how = () if one.get("has_title") else ("managed", "free")
            self.pages.append(Page("plain", one["title"], color, f"{right - left}x{bottom - top}+{left}+{top}", *how))
        time.sleep(0.5)
        return self

    def open_readable(self, one):
        def whole(part, x_=0, y=0):
            left, top, right, bottom = part["area"]
            area = left + x_, top + y, right + x_, bottom + y
            return {"title": part.get("title", ""), "area": area, "parts": [whole(child, area[0], area[1]) for child in part.get("parts", [])]}

        process = subprocess.Popen([sys.executable, "-c", READABLE, json.dumps(whole(one))], stdout=subprocess.PIPE, text=True)
        if not select_line(process):
            process.kill()
            raise Fail("the window with parts did not open")
        wait("the window with parts", lambda: any(window.title == one["title"] for window in windows_of()), 5)
        return process

    @property
    def handles(self):
        return [page.window for page in self.pages]

    def __exit__(self, *_):
        for page in self.pages:
            page.close()
        for process in self.readable:
            process.kill()
            process.wait()
        time.sleep(0.2)


def select_line(process, seconds=12):
    """Its first line, or "" when none comes."""
    found = []
    reader = threading.Thread(target=lambda: found.append(process.stdout.readline()), daemon=True)
    reader.start()
    reader.join(seconds)
    return found[0] if found else ""


NAMES = [
    "the outline and the bar", "the wheel goes into the parts of a window", "parts that are too small or the same", "tools that go into parts", "where the size is shown",
    "what the magnifier shows", "when the magnifier is shown", "the magnifier at the end of a straight line", "the More menu",
]
with more.apart():
    there = borrow("overlay", NAMES, Windows=Windows, tool=choose_tool)
more.dress(CHECKS[_count:], Chrome)
AREA, is_lit, is_untouched, point_at, clicked, has_lens = (getattr(there, name) for name in ("AREA", "is_lit", "is_untouched", "point_at", "clicked", "has_lens"))


def begin(t, **settings):
    """The capture screen with other settings, and the page as it was behind it. The pointer is far from the bar."""
    t.app.start(QUIET | settings)
    t.page.to_front()
    move(300, 800)
    time.sleep(0.2)
    before = screen()
    t.app.capture()
    return before


# What is on the bar

@check("the tools on the bar as the user wants them", "The user can change the order", "The user chooses which are on the bar; the rest go into More tools", "Select is always first", "Select is always on the bar",
       "Tools turned off are nowhere on the bar or in More", "Fullscreen, Active window, Scrolling and Record can't be turned off, only moved", "Tools a new version adds go to the end of a changed order",
       "New tools Cut out, Blackout and Spotlight are turned on once in an old tool list", settings=QUIET)
def _(t):
    before = begin(t, ToolbarToolOrderIds=["sticker", "rect", "select", "blur", "ocr"], EnabledTools=["select", "rect", "ocr", "sticker", "blur", "arrow"], ToolbarPinnedToolIds=["sticker", "blur", "_fullscreen", "ocr"])
    ends, places = on_the_top(["select", "sticker", "blur", "ocr", "_fullscreen"])
    bar = box(before, (400, 8, 1520, 61))
    close_to("the bar", bar, (ends[0], 16, ends[1], 60))
    tips_are(before, places)
    click(places["More tools"], 38)
    _, rows = rows_of_menu(before)
    rows_are(rows, ["Rectangle select", "Active window", "Scroll capture", "Record", "Arrow", "Black out", "Spotlight", "Cut out"])
    keys("esc")
    # Once they were seen, they stay as the user has them.
    before = begin(t, **SEEN, EnabledTools=["select", "rect", "arrow"], ToolbarPinnedToolIds=["rect"])
    ends, places = on_the_top(["select", "rect"])
    close_to("the bar", box(before, (400, 8, 1520, 61)), (ends[0], 16, ends[1], 60))
    click(places["More tools"], 38)
    _, rows = rows_of_menu(before)
    rows_are(rows, ["Fullscreen capture", "Active window", "Scroll capture", "Record", "Arrow"])
    keys("esc")


@check("a bar without More tools", "More tools only shows when there is something in it", "A tool list without any capture tool gets the first one added", settings=QUIET)
def _(t):
    ids = ["select", "rect", "_fullscreen", "_activeWindow", "_scrollCapture", "_record", "arrow"]
    # Without a tool that captures nothing could be captured any more.
    before = begin(t, **SEEN, EnabledTools=["select", "arrow"], ToolbarPinnedToolIds=ids)
    ends, places = on_the_top(ids, has_more=False)
    close_to("the bar", box(before, (400, 8, 1520, 61)), (ends[0], 16, ends[1], 60))
    tips_are(before, places, ["Rectangle select", "Record", "Arrow", "Color", "Close"])
    keys("esc")


@check("the usual tools behind More", "All tools are on by default", "More is highlighted when the chosen tool is inside it", settings=QUIET)
def _(t):
    before = begin(t)
    more_at = BAR["More tools"] - 14
    true("Rectangle select is chosen", is_blue(BAR["Rectangle select"] - 14, 38))
    true("More is not", not is_blue(more_at, 38))
    click(BAR["More tools"], 38)
    _, rows = rows_of_menu(before)
    rows_are(rows, MORE)
    click(1080, 88 + 32 * MORE.index("Blur"))
    time.sleep(0.3)
    move(300, 800), time.sleep(0.2)
    true("More is, with Blur", is_blue(more_at, 38))
    true("Rectangle select is not", not is_blue(BAR["Rectangle select"] - 14, 38))
    click(BAR["Arrow"], 38), move(300, 800), time.sleep(0.2)
    true("More is not, with Arrow", not is_blue(more_at, 38))
    keys("esc")


@check("Close on the bar ends the capture", settings=QUIET)
def _(t):
    t.app.capture()
    click(BAR["Close"], 38)
    t.app.no_overlay()
    time.sleep(0.4)
    same("files", t.files(), [])


SIDES = {0: "top", 1: "bottom", 2: "left", 3: "right"}
LENGTH = 692

for _side, _where in SIDES.items():
    @check(f"the bar and what opens from it at the {_where}", ("Top: centered, 16 px from the edge", "Bottom: centered, 18 px from the edge", "Left: middle, 8 px from the edge", "Right: middle, 8 px from the edge")[_side],
           *(["Tooltips are below the bar, or above a bottom bar"] if _side < 2 else []), "The menu opens away from the bar, for each side it can be on", "The menu stays 8 px from the screen edges",
           "Color and other popups open away from the bar, 8 px from the edges", settings=QUIET | {"CaptureDockSide": _side})
    def _(t, side=_where):
        move(300, 800), time.sleep(0.2)
        before = screen()
        t.app.capture()
        across, down = (W - LENGTH) // 2, (H - LENGTH) // 2
        bar = {"top": (across, 16, across + LENGTH, 60), "bottom": (across, H - 62, across + LENGTH, H - 18), "left": (8, down, 52, down + LENGTH), "right": (W - 52, down, W - 8, down + LENGTH)}[side]
        close_to("the bar", box(before, (max(0, bar[0] - 60), max(0, bar[1] - 60), min(W, bar[2] + 60), min(H, bar[3] + 60))), bar)
        at = lambda name: (bar[0] + BAR[name] - across, bar[1] + 22) if side in ("top", "bottom") else (bar[0] + 22, bar[1] + BAR[name] - across)
        beyond = {"top": (500, 61, 1420, 760), "bottom": (500, 300, 1420, H - 63), "left": (53, 60, 760, H), "right": (W - 760, 60, W - 53, H)}[side]
        if side in ("top", "bottom"):
            x_, y = at("OCR")
            said, place = tip_below(before, x_, y, (x_ - 170, y + 23, x_ + 170, y + 74) if side == "top" else (x_ - 170, y - 74, x_ + 170, y - 23))
            true(f"the tip is on the other side of the bar than the edge: {said!r}", is_called(said, "OCR"))
        for name in ("More tools", "Color"):
            click(*at(name))
            time.sleep(0.4)
            move(*((300, 800) if side != "left" else (900, 800)))
            time.sleep(0.3)
            place = box(before, beyond)
            true(f"something opens for {name}", place)
            if name == "More tools":
                same("16 rows", round((place[3] - place[1] - 8) / 32), 16)
            gap = {"top": place[1] - bar[3], "bottom": bar[1] - place[3], "left": place[0] - bar[2], "right": bar[0] - place[2]}[side]
            true(f"{name}: {place} is {gap} px from the bar {bar}", 2 <= gap <= 16)
            true(f"{name}: {place} is 8 px from the edges", place[0] >= 8 and place[1] >= 8 and place[2] <= W - 8 and place[3] <= H - 8)
            click(*at(name))
            time.sleep(0.4)
        keys("esc"), keys("esc")


class Panel:
    """A panel of the desktop at the bottom, for which other windows make room."""

    def __init__(self, high):
        self.high = high

    def __enter__(self):
        self.own = display.Display()
        name = self.own.intern_atom
        window = self.own.screen().root.create_window(0, H - self.high, W, self.high, 0, X.CopyFromParent, background_pixel=0x303030, event_mask=0)
        window.change_property(name("_NET_WM_WINDOW_TYPE"), name("ATOM"), 32, [name("_NET_WM_WINDOW_TYPE_DOCK")])
        # Without this the window manager puts it at the top.
        window.set_wm_normal_hints(flags=1 | 2)
        window.change_property(name("_NET_WM_STRUT_PARTIAL"), name("CARDINAL"), 32, [0, 0, 0, self.high, 0, 0, 0, 0, 0, 0, 0, W - 1])
        window.map()
        self.own.sync()
        wait("the window manager keeps its place free", lambda: numbers(root(), "_NET_WORKAREA")[:4] == [0, 0, W, H - self.high], 5)
        time.sleep(0.4)
        return self

    def __exit__(self, *_):
        self.own.close()
        wait("its place is free again", lambda: numbers(root(), "_NET_WORKAREA")[:4] == [0, 0, W, H], 5)


@check("the bar above a panel", "It keeps clear of the taskbar", settings=QUIET | {"CaptureDockSide": 1})
def _(t):
    with Panel(70):
        move(300, 800), time.sleep(0.2)
        before = screen()
        t.app.capture()
        close_to("the bar", box(before, (500, 850, 1420, H - 71)), ((W - LENGTH) // 2, H - 70 - 62, (W + LENGTH) // 2, H - 70 - 18))
        keys("esc")


@check("how large the bar is", "Size of the capture bar can be set from 80% to 140%, 100% by default", settings=QUIET)
def _(t):
    for size in (0.8, None, 1.4):
        before = begin(t, **({} if size is None else {"UiScale": size}))
        left, top, right, bottom = box(before, (300, 4, 1620, 100))
        close_to(f"the size of the bar at {size}", (right - left, bottom - top), (LENGTH * (size or 1), 44 * (size or 1)), 14 if size else 2)
        close_to("how high", (bottom - top,), (44 * (size or 1),))
        keys("esc")


@check("the bar goes and comes back", "It hides as soon as an area is dragged", "It comes back when nothing was captured", settings=QUIET)
def _(t):
    t.app.capture()
    move(300, 800), time.sleep(0.3)
    bar = ((W - LENGTH) // 2, 16, (W + LENGTH) // 2, 60)
    shown = screen(bar)
    drag(500, 500, 700, 620, release=False)
    time.sleep(0.3)
    true("gone while an area is dragged", differs(screen(bar), shown) > 0.5)
    # Back to nearly nothing, so there is nothing to capture.
    move(502, 500), move(501, 501)
    time.sleep(0.1)
    mouse_up()
    move(300, 800), time.sleep(0.5)
    true("still capturing", t.app.overlay())
    true("the bar is back", differs(screen(bar), shown) < 0.01)
    keys("esc")
    same("files", t.files(), [])


# Keys

ORDER = {
    "1": "select", "2": "arrow", "3": "curvedArrow", "4": "text", "5": "highlight", "6": "blur", "7": "step", "8": "draw", "9": "line", "0": "ruler", "-": "magnifier", "=": "rectShape",
    "[": "circleShape", "backslash": "eraser", "]": "emoji",
}


def chosen_in(places):
    """The buttons that are filled with the accent color."""
    return [name for name, at in places.items() if is_blue(at - 14, 38)]


@check("the keys 1 to \\ of the drawing tools", "Drawing tools have keys 1-9, 0, -, =, [, ] and \\ by default",
       "Order of those keys: select, arrow, curved arrow, text, highlight, blur, step, draw, line, ruler, magnifier, rectangle, circle, emoji, eraser", "Letters work only for drawing tools, not for capture tools", settings=QUIET)
def _(t):
    ids = [one for one in TOOLS if one in ORDER.values() or one == "rect"]
    begin(t, ToolbarPinnedToolIds=ids)
    _, places = on_the_top(ids)
    same("at first", chosen_in(places), ["Rectangle select"])
    for letter in "abcdefghijklmnopqrstuvwxyz":
        if letter.upper() not in more.LETTERS and letter not in "vk":
            keys(letter, pause=0.03)
    time.sleep(0.2)
    same("after all letters that no drawing tool has", chosen_in(places), ["Rectangle select"])
    for key, one in ORDER.items():
        keys(key)
        try:
            wait("the tool", lambda: chosen_in(places) == [TOOLS[one][0]], 2)
        except Fail:
            raise Fail(f"{key} chooses {chosen_in(places)}, not {TOOLS[one][0]}") from None
    keys("esc"), keys("esc")


@check("keys that the user chose for tools", "A key the user set wins over a letter", "Keys can have Ctrl, Alt or Shift", "A tool that is turned off has no key", settings=QUIET)
def _(t):
    # A is the letter of Arrow. The numbers before the keys: 1 Alt, 2 Ctrl, 4 Shift.
    own = {"blur": [0, 0x41], "circleShape": [2, 0x4C], "highlight": [1, 0x4B], "step": [4, 0x4A]}
    ids = ["select", "rect", "arrow", "circleShape", "step", "highlight", "blur"]
    begin(t, ToolHotkeys=own, ToolbarPinnedToolIds=ids)
    _, places = on_the_top(ids)
    for key, name in (("a", "Blur"), ("ctrl+l", "Circle"), ("alt+k", "Highlight"), ("shift+j", "Step number")):
        keys(key)
        time.sleep(0.25)
        same(f"after {key}", chosen_in(places), [name])
    keys("esc")
    begin(t, **SEEN, EnabledTools=["select", "rect", "arrow"], ToolbarPinnedToolIds=["rect", "arrow"])
    _, places = on_the_top(["select", "rect", "arrow"])
    keys("2"), time.sleep(0.25)
    same("2 is Arrow, which is on", chosen_in(places), ["Arrow"])
    # Both are for Line, and 6 for Blur. More would be blue with one of them.
    keys("9", "l", "6"), time.sleep(0.25)
    same("after the keys of tools that are off", chosen_in(places), ["Arrow"])
    keys("esc")


@check("Enter in a drawing tool, and a tool in the middle of a drag", "Enter in a drawing tool goes back to Rectangle", "Changing tool ends the current drag", settings=QUIET)
def _(t):
    t.app.capture()
    keys("a"), time.sleep(0.25)
    true("Arrow is chosen", is_blue(BAR["Arrow"] - 14, 38))
    keys("enter"), time.sleep(0.25)
    true("Rectangle select is chosen again", is_blue(BAR["Rectangle select"] - 14, 38))
    drag(500, 500, 700, 620, release=False)
    keys("a")
    mouse_up()
    time.sleep(0.5)
    true("nothing is captured", t.app.overlay())
    move(300, 800), time.sleep(0.2)
    true("Arrow is chosen", is_blue(BAR["Arrow"] - 14, 38))
    same("files", t.files(), [])
    keys("enter")
    t.take()
    same("and an area still works, without a drawing", place_of(t.picture()), FREE)


@check("Fullscreen with a drawing", "Fullscreen includes what was drawn", settings=QUIET)
def _(t):
    t.app.capture()
    tool("Black out")
    drag(500, 500, 700, 620)
    tool("Fullscreen capture")
    picture = t.picture()
    same("the size", picture.size, (W, H))
    same("where it was drawn", {picture.convert("RGB").getpixel(at) for at in ((520, 520), (600, 560), (680, 600))}, {(0, 0, 0)})
    same("beside it", place_of(picture.crop((800, 400, 1200, 800))), (800, 400, 1200, 800))


# Starting

@check("only one capture at a time", "Only one capture runs at a time", settings=QUIET)
def _(t):
    t.app.capture()
    handle = t.app.overlay().handle
    keys("alt+shift+s")
    t.app.run("fullscreen")
    t.app.run("window")
    time.sleep(1)
    same("the capture screen is the same one", t.app.overlay().handle, handle)
    same("files", t.files(), [])
    t.take()
    same("and it works", place_of(t.picture()), FREE)
    same("files", len(t.files()), 1)


@check("Esc right before and right after the shortcut", "Escape pressed before the shortcut does not cancel the new capture", "Escape pressed while the capture screen is opening cancels it, and nothing shows", settings=QUIET)
def _(t):
    keys("esc", "alt+shift+s", pause=0.01)
    wait("the capture screen", t.app.overlay)
    time.sleep(0.6)
    true("it stays", t.app.overlay())
    keys("esc")
    t.app.no_overlay()
    for _ in range(4):
        keys("alt+shift+s", "esc", pause=0)
        time.sleep(1.2)
        true("no capture screen", not t.app.overlay())
    true("the screen is as before", differs(screen(), page_picture((0, 0, W, H)), 3) < 0.05)
    t.app.capture()
    t.take()
    same("the next one works", place_of(t.picture()), FREE)


@check("the last way to choose is remembered", "The last used mode (Rectangle, Center or Freeform) is remembered", settings=QUIET | {"DefaultCaptureMode": 0})
def _(t):
    for name, number in (("Freeform select", 1), ("Center select", 22), ("Rectangle select", 0)):
        t.app.capture()
        tool(name)
        if name == "Freeform select":
            outline((900, 500), (1000, 500), (950, 600))
            mouse_up()
            t.app.no_overlay()
        else:
            t.take((900, 500, 1000, 560))
        wait(f"the setting for {name}", lambda: t.app.settings().get("LastCaptureMode") == number, 4)
        same("the one to begin with is another setting", t.app.settings().get("DefaultCaptureMode"), 0)
        t.app.calm()


@check("what was on the screen when it was frozen", "The screen is frozen before the capture screen shows, so open menus stay in the picture", "It is not in the taskbar (Capture", "It is not in Alt+Tab",
       "It is above everything and covers the taskbar", settings=QUIET)
def _(t):
    # A menu is a window that no window manager knows, and it goes away as soon as something else has the mouse.
    with Panel(40), Page("plain", "A menu", "#c83c14", "240x160+600+400", "free"):
        t.app.capture()
        overlay = t.app.overlay()
        # The window manager lists all it knows. These say what panels and Alt+Tab leave out.
        state = numbers(object_of(overlay.handle), "_NET_WM_STATE")
        for name in ("_NET_WM_STATE_SKIP_TASKBAR", "_NET_WM_STATE_SKIP_PAGER"):
            true(f"it has {name}", atom(name) in state)
        same("it covers the panel too", overlay.area, (0, 0, W, H))
    # Both are closed now.
    t.take((500, 300, 940, 660))
    picture = t.picture().convert("RGB")
    same("the menu is in it", box_of(picture, (200, 60, 20), 0), (100, 100, 340, 260))


@check("the capture screen comes with its picture", "The capture screen is never black or white first: it appears together with its picture", settings=QUIET)
def _(t):
    place = (700, 500, 716, 516)
    was = page_picture(place)
    for _ in range(3):
        move(300, 800)
        keys("alt+shift+s", pause=0)
        end, looks = time.time() + 3, 0
        while time.time() < end and not (looks > 20 and t.app.overlay()):
            for _ in range(20):
                looks += 1
                same("the page, at every moment", differs(screen(place), was, 3), 0.0)
        true("it opened", t.app.overlay())
        keys("esc")
        t.app.no_overlay()


# Waiting

@check("a wait of a time that is not there", "Delay is off by default; only 3, 5 or 10 seconds are allowed, anything else means none", settings=QUIET)
def _(t):
    for seconds, waits in ((None, False), (7, False), (1, False), (3, True)):
        t.app.start(QUIET | ({} if seconds is None else {"CaptureDelaySeconds": seconds}))
        t.page.to_front()
        began = time.time()
        keys("alt+shift+s")
        wait("the capture screen", t.app.overlay, 6)
        took = time.time() - began
        true(f"with {seconds} it took {took:.1f} s", 2.7 < took < 5 if waits else took < 1.8)
        keys("esc")
        t.app.no_overlay()


@check("waiting for the active window and the last region", "Delay works for the active window shortcut", "Delay works for the last region shortcut", "The countdown message closes just before the picture",
       "Active window chosen on the bar waits the delay again", settings=QUIET | {"CaptureDelaySeconds": 3, "LastCaptureRegionX": 1500, "LastCaptureRegionY": 850, "LastCaptureRegionWidth": 420, "LastCaptureRegionHeight": 230})
def _(t):
    # That region has the corner with the messages in it.
    began = time.time()
    t.app.run("last", wait_for=False)
    t.app.message("Capturing in", 3)
    same("the page, without the message", place_of(t.picture(seconds=10)), (1500, 850, 1920, 1080))
    true("it waited", time.time() - began > 2.7)
    t.app.calm()
    with Windows({}) as windows:
        to_front(windows.handles[0])
        began = time.time()
        t.app.run("window", wait_for=False)
        same("the size of the window", t.picture(count=2, seconds=10).size, (400, 300))
        true("it waited", time.time() - began > 2.7)
        t.app.calm()
    # Openbox gives the keyboard back only to a window with a title bar.
    with Windows({"has_title": True}) as windows:
        to_front(windows.handles[0])
        keys("alt+shift+s")
        wait("the capture screen", t.app.overlay, 7)
        time.sleep(0.4)
        began = time.time()
        tool("Active window")
        wide, high = t.picture(count=3, seconds=10).size
        true(f"the size from the bar: {wide}, {high}", 400 <= wide < 440 and 300 <= high < 360)
        true(f"it waited again: {time.time() - began:.1f} s", time.time() - began > 2.7)


# Choosing an area

@check("squares and edges with Center select", "Shape can be fixed: Free (default), 1:1, 16:9, 4:3, 3:2 or 9:16", "Shift makes it square", "It stays inside the screen and keeps its shape", settings=QUIET | {"DefaultCaptureMode": 22})
def _(t):
    t.app.capture()
    t.take((900, 500, 1000, 540), held=("shift",))
    left, top, right, bottom = place_of(t.picture())
    same("the sides with Shift", right - left, bottom - top)
    same("its middle", ((left + right) / 2, (top + bottom) / 2), (900, 500))
    # At the edge of the screen all of it stops growing, not only one side.
    for number, (across, down) in ((1, (1, 1)), (2, (16, 9)), (3, (4, 3)), (4, (3, 2)), (5, (9, 16))):
        t.app.start(QUIET | {"DefaultCaptureMode": 22, "CenterSelectionAspectRatio": number})
        t.page.to_front()
        shutil.rmtree(CAPTURES, ignore_errors=True)
        t.app.capture()
        t.take((400, 300, 1919, 900))
        # The title bar of the page is not of its picture.
        picture = t.picture()
        left, top, right, bottom = place_of(picture.crop((0, 40, picture.width, picture.height)))
        top -= 40
        true(f"{across}:{down} at the edge is {(left, top, right, bottom)}", left >= 0 and top >= 0 and abs((right - left) / (bottom - top) - across / down) < 0.02)
        close_to("it still grows around the same point", ((left + right) / 2, (top + bottom) / 2), (400, 300), 1)
        true("as large as there is room", left <= 2 or top <= 2)


@check("no window with Center select", "No window is outlined", settings={"ShowCaptureMagnifier": False, "DefaultCaptureMode": 22})
def _(t):
    with Windows({}):
        before = screen()
        t.app.capture()
        point_at(800, 450)
        true("nothing is dark", is_untouched(before))
        tool("Rectangle select")
        point_at(800, 450)
        true("with Rectangle it is outlined", is_lit(before, AREA))
        keys("esc")


def outline(*points):
    """Draws from point to point with the button down, and leaves it down."""
    move(*points[0]), mouse_down()
    for (from_x, from_y), (to_x, to_y) in zip(points, points[1:]):
        for n in range(1, 21):
            move(from_x + (to_x - from_x) * n / 20, from_y + (to_y - from_y) * n / 20)


@check("small ones, clicks and more with Freeform", "It gets dark around it from 4 points and 14×14 px", "Less than 3 px wide or tall does nothing", "A plain click takes the whole capture screen",
       "A freeform capture is not remembered as the last region", "\"Adjust before capture\" does not apply to it", settings=ADJUST | {"DefaultCaptureMode": 0})
def _(t):
    before = screen()
    t.app.capture()
    drag(*FREE)
    time.sleep(0.4)
    keys("enter")
    t.app.no_overlay()
    same("a rectangle first", place_of(t.picture()), FREE)
    wait("it is remembered", lambda: t.app.settings().get("LastCaptureRegionX") == 300)
    t.app.calm()
    t.app.capture()
    tool("Freeform select")
    outline((600, 500), (700, 501))
    mouse_up(), time.sleep(0.4)
    true("still open after a line without a height", t.app.overlay())
    outline((600, 500), (609, 500), (609, 509))
    time.sleep(0.2)
    true("nothing is dark with less than 14 px", is_untouched(before))
    for at in ((800, 500), (800, 650), (600, 650)):
        move(*at)
    time.sleep(0.3)
    true("it is dark with more", not is_untouched(before))
    mouse_up()
    # With the setting for changing areas a rectangle would wait here.
    t.app.no_overlay()
    size = t.picture(count=2).size
    close_to("the size", size, (200, 150), 4)
    time.sleep(0.6)
    same("the last region is still the rectangle", [t.app.settings().get(f"LastCaptureRegion{name}") for name in ("X", "Y", "Width", "Height")], [300, 300, 320, 180])
    t.app.calm()
    t.app.capture()
    tool("Freeform select")
    click(900, 600)
    t.app.no_overlay()
    same("a click", t.picture(count=3).size, (W, H))


@check("a region that is partly gone", "It is cut to the monitors that are there now", "Fully off-screen counts as none", settings=QUIET)
def _(t):
    region = lambda left, top: {"LastCaptureRegionX": left, "LastCaptureRegionY": top, "LastCaptureRegionWidth": 400, "LastCaptureRegionHeight": 300}
    t.app.start(QUIET | region(1720, 880))
    t.page.to_front()
    t.app.run("last")
    same("the part on the screen", place_of(t.picture()), (1720, 880, 1920, 1080))
    t.app.start(QUIET | region(2500, 200))
    t.page.to_front()
    t.app.run("last")
    t.app.message("No previous region")
    same("files", len(t.files()), 1)


# Windows

@check("windows with and without a title bar", "The window stays lit while the button is down", "If the shape can't be read or its size differs, corners stay square", settings={"ShowCaptureMagnifier": False})
def _(t):
    with Windows({"area": (500, 250, 1100, 700), "color": (10, 180, 30)}, {}):
        picture = clicked(t, 800, 450)
        same("the one on top", (picture.size, picture.convert("RGB").getpixel((5, 5))), ((400, 300), (200, 60, 20)))
        # Without a compositor nobody can say what shape it has.
        same("every pixel of it is there", picture.convert("RGBA").getextrema()[3], (255, 255))
        picture = clicked(t, 550, 280)
        same("the one below", (picture.size, picture.convert("RGB").getpixel((5, 5))), ((600, 450), (10, 180, 30)))
    with Windows({"has_title": True}) as windows:
        extents = numbers(object_of(windows.handles[0]), "_NET_FRAME_EXTENTS")
        true(f"it has a title bar: {extents}", len(extents) == 4 and extents[2] > 5)
        left, top, right, bottom = look_now(windows.handles[0]).area
        whole = left - extents[0], top - extents[2], right + extents[1], bottom + extents[3]
        before = screen()
        t.app.capture()
        point_at((left + right) // 2, (top + bottom) // 2)
        true("the outline has the title bar in it", is_lit(before, whole))
        mouse_down(), time.sleep(0.4)
        true("and stays while the button is down", is_lit(before, whole))
        mouse_up()
        t.app.no_overlay()
        same("the size", t.picture(count=3).size, (whole[2] - whole[0], whole[3] - whole[1]))


@check("a window under the pointer from the start, and one beside the bar", "The window under the pointer is lit from the start, before the mouse moves", "An 8 px margin around it counts as the bar, so no window lights up there", settings={"ShowCaptureMagnifier": False})
def _(t):
    # Up to the middle of the bar, which ends at 60.
    with Windows({"area": (700, 40, 1200, 400)}):
        point_at(900, 300)
        before = screen()
        t.app.capture()
        time.sleep(0.3)
        lit = lambda: differs(before.crop((400, 500, 1500, 1000)), screen((400, 500, 1500, 1000))) > 0.5
        true("before the mouse moves", lit())
        keys("esc")
        t.app.no_overlay()
        move(900, 64)
        time.sleep(0.2)
        before = screen()
        t.app.capture()
        time.sleep(0.3)
        true("nothing 4 px below the bar", not lit())
        point_at(900, 100)
        true("the window a little lower", lit())
        keys("esc")


@check("windows that go over the edge of the screen", "Only the part on the screen is taken", settings={"ShowCaptureMagnifier": False})
def _(t):
    for n, area in enumerate(((W - 250, H - 180, W + 150, H + 120), (-150, 300, 250, 600))):
        with Windows({"area": area}) as windows:
            # The window manager may have moved it in a little.
            ask_window(windows.handles[0], "_NET_MOVERESIZE_WINDOW", 0xF << 8 | 2 << 12 | 10, area[0] & 0xFFFFFFFF, area[1] & 0xFFFFFFFF, 400, 300)
            time.sleep(0.4)
            to_front(windows.handles[0])
            left, top, right, bottom = look_now(windows.handles[0]).area
            true(f"it is over the edge: {(left, top, right, bottom)}", left < 0 or right > W)
            t.app.run("window")
            picture = t.picture(count=n + 1)
            same("the size", picture.size, (min(W, right) - max(0, left), min(H, bottom) - max(0, top)))
            same("its color", picture.convert("RGB").getpixel((100, 50)), (200, 60, 20))
            t.app.calm()


# The magnifier and the lines

@check("the middle of the magnifier, and when it goes", "The lens is 112 px wide, times the scaling", "A small cross in the accent color marks the middle", "It closes when the area is chosen", settings=ADJUST | {"ShowCaptureMagnifier": True})
def _(t):
    before = screen()
    t.app.capture()
    point_at(700, 500)
    lens = box(before, (704, 504, 900, 700))
    true(f"a lens beside the pointer: {lens}", lens)
    close_to("its size", (lens[2] - lens[0], lens[3] - lens[1]), (114, 114), 3)
    middle = (lens[0] + lens[2]) // 2, (lens[1] + lens[3]) // 2
    area = middle[0] - 16, middle[1] - 16, middle[0] + 17, middle[1] + 17
    marks = (abs(pixels(screen(area)) - ACCENT).max(axis=-1) < 40)
    rows, columns = numpy.flatnonzero(marks.any(axis=1)), numpy.flatnonzero(marks.any(axis=0))
    true(f"{int(marks.sum())} pixels of the accent color in the middle", marks.sum() >= 6)
    true("around the middle", abs((rows[0] + rows[-1]) / 2 - 16) <= 4 and abs((columns[0] + columns[-1]) / 2 - 16) <= 4)
    drag(*FREE)
    time.sleep(0.4)
    true("the area can be changed now", t.app.overlay())
    # Outside of the area it is dark, so the lens would be brighter there than anything.
    beside = (*[n + 14 for n in FREE[2:]], *[n + 128 for n in FREE[2:]])
    now, was = pixels(screen(beside)), pixels(before.crop(beside))
    true("no lens any more", (now <= was + 3).mean() > 0.97)
    keys("esc")


@check("when the crosshair is shown", "Not in the color picker", "Not over the bar", "Stays while dragging an area", settings=QUIET | {"ShowCrosshairGuides": True})
def _(t):
    def has_lines(at_x, at_y):
        now = pixels(screen())
        # Dragging makes it dark, so each place is compared with the one beside it.
        across = abs(now[at_y, 60:260] - now[at_y - 2, 60:260]).max(axis=-1) > 24
        down = abs(now[900:1040, at_x] - now[900:1040, at_x - 2]).max(axis=-1) > 24
        return across.mean() > 0.9 and down.mean() > 0.9, across.mean() < 0.1 and down.mean() < 0.1

    t.app.capture()
    point_at(900, 600)
    same("on the page", has_lines(900, 600), (True, False))
    drag(500, 400, 900, 600, release=False)
    time.sleep(0.3)
    same("while dragging", has_lines(900, 600), (True, False))
    keys("esc")
    t.app.no_overlay()
    mouse_up()
    time.sleep(0.3)
    before = screen()
    t.app.capture()
    point_at(BAR["Record"], 38)
    column = (BAR["Record"], 200, BAR["Record"] + 1, 1000)
    true("not from the bar", differs(before.crop(column), screen(column)) < 0.05)
    tool("Color picker")
    point_at(900, 600)
    column = (900, 760, 901, 1000)
    true("not in the color picker", differs(before.crop(column), screen(column)) < 0.05)
    keys("esc")


# Changing an area before it is captured

def small_bar(t):
    """The bar beside the area. It is drawn into the capture screen."""
    _, (_, top, _, bottom), button, _ = wait("the bar beside the area", t.app.area_bar, 4)
    seen = pixels(screen((0, top, W, bottom))).astype(int)
    back = seen[2, button[0]]

    def end(at, by):
        # Above the button nothing is written, and in the middle the corners are not round.
        for row in (2, 20):
            while 0 <= at + by < W and abs(seen[row, at + by] - back).max() <= 6:
                at += by
        return at

    area = end(button[0] - 2, -1), top, end(button[2] + 2, 1) + 1, bottom
    return SimpleNamespace(area=area, size=(area[2] - area[0], bottom - top), button=button)


def size_on(t):
    bar = small_bar(t)
    left, top, _, bottom = bar.area
    return re.findall(r"\d+", " ".join(word for word, _ in words((left + 4, top + 2, bar.button[0] - 2, bottom - 2))))[:2]


@check("grabbing and stretching an area", "Handles can be grabbed within 11 px of the edge", "It can't get smaller than 16 px, unless it already was", "It stays inside the capture screen", "Other keys do nothing", "The size on the bar updates while dragging",
       "The bar moves beside the area when the drag ends", settings=ADJUST)
def _(t):
    t.app.capture()
    drag(500, 400, 800, 600)
    time.sleep(0.4)
    first = small_bar(t).area
    same("the size on the bar", size_on(t), ["300", "200"])
    keys("a", "k", "tab", "1", "space", "t"), time.sleep(0.3)
    true("other keys do nothing", t.app.overlay())
    # 9 px outside of the right edge, and 9 px inside of the left one.
    drag(809, 500, 909, 500, release=False)
    time.sleep(0.3)
    same("the size while dragging", size_on(t), ["400", "200"])
    now = small_bar(t).area
    close_to("the bar does not move yet", ((now[0] + now[2]) / 2,), ((first[0] + first[2]) / 2,), 40)
    mouse_up(), time.sleep(0.4)
    now = small_bar(t).area
    close_to("the middle of the bar, and its lower edge", ((now[0] + now[2]) / 2, now[3]), (700, 384))
    drag(509, 500, 519, 500)
    time.sleep(0.3)
    same("the size after the left edge", size_on(t), ["390", "200"])
    # Its right bottom corner, far over the left top one.
    drag(900, 600, 300, 200)
    time.sleep(0.4)
    same("the smallest size", size_on(t), ["16", "16"])
    drag(526, 416, 826, 616)
    # Its middle, far out of the screen.
    drag(650, 510, W - 1, H - 1)
    time.sleep(0.3)
    keys("enter")
    t.app.no_overlay()
    left, top, right, bottom = place_of(t.picture())
    same("in the corner of the screen", (right, bottom), (W, H))
    close_to("as large as it was", (right - left, bottom - top), (316, 216), 2)


@check("what can be changed before the capture", "Works for Rectangle and Center, a clicked window or the whole screen too", "Text, Scan and Sticker skip it", "Escape cancels (Capture/RegionOverlayForm.Input.Keyboard.cs:29", settings=ADJUST | {"WindowDetection": 1})
def _(t):
    def waits(size):
        time.sleep(0.4)
        true("it waits", t.app.overlay())
        same("the size on the bar", size_on(t), [str(n) for n in size])
        keys("esc")
        t.app.no_overlay()

    with Windows({}):
        t.app.capture()
        point_at(800, 450)
        click(800, 450)
        waits((400, 300))
    t.app.start(ADJUST)
    t.page.to_front()
    t.app.capture()
    tool("Center select")
    drag(900, 500, 1000, 560)
    waits((200, 120))
    t.app.capture()
    tool("Rectangle select")
    click(900, 600)
    waits((W, H))
    same("nothing was captured with Esc", t.files(), [])
    t.app.capture("scan")
    drag(*FREE)
    t.app.no_overlay(4)


@check("the pointer over an area that can be changed", "The pointer shows what a drag will do", settings=ADJUST)
def _(t):
    if not x().has_extension("XFIXES"):
        raise Fail("this screen cannot say how the pointer looks")
    from Xlib.ext import xfixes
    xfixes.query_version(x())

    def shape_at(at_x, at_y):
        move(at_x - 1, at_y), move(at_x, at_y)
        time.sleep(0.25)
        found = xfixes.get_cursor_image(x(), root())
        return found.width, found.height, tuple(found.cursor_image)

    t.app.capture()
    drag(500, 400, 800, 600)
    time.sleep(0.4)
    left, right, top, bottom = shape_at(500, 500), shape_at(800, 500), shape_at(650, 400), shape_at(650, 600)
    true("the same left and right", left == right)
    true("the same above and below", top == bottom)
    true("the same for corners across from each other", shape_at(500, 400) == shape_at(800, 600) and shape_at(800, 400) == shape_at(500, 600))
    shapes = [left, top, shape_at(500, 400), shape_at(800, 400), shape_at(650, 500), shape_at(1100, 800)]
    same("different ones for the sides, the corners, the middle and beside it", len(set(shapes)), 6)
    keys("esc")


@check("where the small bar goes", "Goes above the area, else below, right, left, then screen edges and corners", "A full-screen area gets the spot that covers least", "16 px from the area and 12 px from the screen edge", settings=ADJUST)
def _(t):
    for name, area, wanted in (
            ("above", (500, 400, 800, 600), lambda w: ((1300 - w) // 2, 344)),
            ("below", (500, 20, 800, 600), lambda w: ((1300 - w) // 2, 616)),
            ("right", (500, 0, 800, H - 1), lambda w: (816, (H - 40) // 2)),
            ("left", (900, 0, W - 1, H - 1), lambda w: (900 - 16 - w, (H - 40) // 2)),
            ("above, at the left edge", (0, 400, 60, 600), lambda w: (12, 344)),
            ("on it", (0, 0, W - 1, H - 1), lambda w: ((W - w) // 2, 12))):
        t.app.capture()
        drag(*area)
        time.sleep(0.4)
        bar = small_bar(t)
        close_to(f"the bar is {name}", bar.area[:2], wanted(bar.size[0]))
        keys("esc")
        t.app.no_overlay()


@check("using the small bar", "It can be dragged, also to another monitor", "Once dragged it stays there", "A button only acts when the mouse goes up on it", "Tooltips show the key (Capture/CaptureControlBar.cs", "Its width does not jump with every number", settings=ADJUST)
def _(t):
    t.app.capture()
    drag(500, 400, 800, 600)
    time.sleep(0.4)
    left, top, right, bottom = small_bar(t).area
    # Two more digits would be 16 px more.
    keys("shift+right", "shift+right", "shift+down"), time.sleep(0.2)
    same("its width with other numbers", small_bar(t).size[0], right - left)
    left, top, right, bottom = small_bar(t).area
    # Cancel is at its right end, Capture is left of it.
    move(right - 21, top + 20), move(right - 20, top + 20)
    # Its middle is that of the button. More of the page around it makes it hard to read.
    around = (right - 58, top - 32, right + 18, top - 8), (right - 58, bottom + 8, right + 18, bottom + 32), (right - 120, top - 60, right + 100, top - 2)
    wait("the tip Cancel (Esc)", lambda: any(find_words("Cancel (Esc)", words(place)) for place in around), 6)
    for at in (right - 20, right - 70):
        move(at, top + 20), mouse_down()
        move(at, top + 200), mouse_up()
        time.sleep(0.3)
        true("nothing happens when the button goes up beside it", t.app.overlay())
    # By its number, where no button is.
    drag(left + 12, top + 20, left + 312, top + 420)
    time.sleep(0.3)
    close_to("where it was dragged", small_bar(t).area[:2], (left + 300, top + 400))
    drag(650, 500, 700, 450)
    time.sleep(0.4)
    close_to("it stays when the area moves", small_bar(t).area[:2], (left + 300, top + 400))
    now = small_bar(t).area
    click(now[2] - 70, now[1] + 20)
    t.app.no_overlay()
    same("Capture works there", place_of(t.picture()), (550, 350, 852, 551))


# The quick toolbar

QUICK = {"ToolHotkeys": {"_toolbar": [7, 0x39]}}
SHORTCUT = "ctrl+alt+shift+9"
USUAL_ACTIONS = [name for name, _, draws in TOOLS.values() if not draws]


class Quick:
    """The window with the ways to capture. Its cells are all of one size, and `count` says how many there are."""

    def __init__(self, t, count=len(USUAL_ACTIONS), way=lambda: keys(SHORTCUT)):
        move(300, 800)
        way()
        self.window = wait("the quick toolbar", lambda: next((one for one in t.app.small_ones() if one.size[0] > 150 and one.area[1] < 40), None))
        time.sleep(0.4)
        left, top, right, bottom = self.window.area
        self.count, self.rows = count, round((bottom - top - 6) / 40)
        self.columns = -(-count // self.rows)
        self.wide = (right - left - 6) / self.columns

    def cell(self, n):
        left, top = self.window.area[0] + 3 + self.wide * (n % self.columns), self.window.area[1] + 3 + 40 * (n // self.columns)
        return round(left) + 2, top + 2, round(left + self.wide) - 2, top + 38

    def click(self, n):
        left, top, right, bottom = self.cell(n)
        click((left + right) // 2, (top + bottom) // 2)

    def names(self):
        """What each button says."""
        found = [[] for _ in range(self.count)]
        for word, area in words(self.window.area):
            middle = (area[0] + area[2]) / 2, (area[1] + area[3]) / 2
            for n in range(self.count):
                left, top, right, bottom = self.cell(n)
                # Its icon is before that.
                if left + 32 <= middle[0] < right and top <= middle[1] < bottom:
                    found[n].append((area[0], word))
        return [" ".join(word for _, word in sorted(one)) for one in found]

    def with_keyboard(self):
        """The buttons with a ring."""
        found = []
        for n in range(self.count):
            left, top, right, bottom = self.cell(n)
            back = pixels(screen((left + 5, top + 17, left + 6, top + 18)))[0, 0]
            ring = pixels(screen((left - 1, top + 17, left + 1, top + 18)))[0]
            if (abs(ring - back).max(axis=-1) > 100).all():
                found.append(n)
        return found


def names_are(found, wanted):
    same(f"how many buttons: {found}", len([name for name in found if name]), len(wanted))
    for said, name in zip(found, wanted):
        true(f"{said!r} is {name}", says_row(said, name))


@check("what is in the quick toolbar", "A shortcut shows a small window with the capture actions; no shortcut by default", "It opens at the top middle of the monitor with the mouse, 12 px down", "Buttons are in even columns, at most 760 px wide in all",
       "Tooltips show the shortcut", settings=QUIET)
def _(t):
    keys(SHORTCUT)
    time.sleep(0.8)
    same("windows before it has a shortcut", t.app.windows(), [])
    t.app.start(QUIET | QUICK)
    t.page.to_front()
    quick = Quick(t)
    left, top, right, bottom = quick.window.area
    close_to("where it is", ((left + right) / 2, top), (W / 2, 12))
    true(f"at most 766 wide: {right - left}", right - left <= 766)
    names_are(quick.names(), USUAL_ACTIONS)
    at = quick.cell(USUAL_ACTIONS.index("Color picker"))
    known = {one.handle for one in t.app.windows()}
    move((at[0] + at[2]) // 2, (at[1] + at[3]) // 2), move((at[0] + at[2]) // 2 + 1, (at[1] + at[3]) // 2)
    tip = wait("a tip", lambda: next((one for one in t.app.windows() if one.handle not in known), None), 3)
    time.sleep(0.2)
    said = " ".join(word for word, _ in words(tip.area))
    true(f"it has the shortcut: {said!r}", "altshiftc" in bare(said))
    keys("esc")


@check("the keyboard goes round the quick toolbar", "The first button has the keyboard", "Arrows and Tab go round the buttons", settings=QUIET | QUICK)
def _(t):
    quick = Quick(t)
    last, columns = quick.count - 1, quick.columns
    # The ring only shows once a key was pressed, and every key goes on from where the keyboard is.
    for key, wanted in (("right", 1), ("tab", 2), ("left", 1), ("shift+tab", 0), ("left", last), ("right", 0), ("shift+tab", last), ("tab", 0), ("down", columns), ("up", 0)):
        keys(key)
        time.sleep(0.2)
        same(f"after {key}", quick.with_keyboard(), [wanted])
    keys("esc")
    wait("it is closed", lambda: not t.app.windows())
    # The first one is Rectangle select, from the start.
    Quick(t)
    keys("enter")
    wait("the capture screen", t.app.overlay)
    time.sleep(0.3)
    t.take()
    same("a rectangle", place_of(t.picture()), FREE)


@check("order and rows of the quick toolbar", "Actions follow the user's order", "The last row is as full as it can be", settings=QUIET)
def _(t):
    t.app.start(QUIET | QUICK | {"ToolbarToolOrderIds": ["sticker", "_record", "rect", "scan", "center"]})
    t.page.to_front()
    quick = Quick(t)
    names_are(quick.names()[:5], ["Sticker", "Record", "Rectangle select", "QR/Barcode", "Center select"])
    keys("esc")
    actions = [name for one, (name, _, _) in TOOLS.items() if one.startswith("_")]
    for tools in (["rect"], ["rect", "free", "center", "ocr", "picker"], ["rect", "free", "center"]):
        t.app.start(QUIET | QUICK | SEEN | {"EnabledTools": tools})
        t.page.to_front()
        wanted = [name for one, (name, _, draws) in TOOLS.items() if one in tools or name in actions]
        quick = Quick(t, len(wanted))
        names_are(quick.names(), wanted)
        # With one column less there would be another row, so nothing can be more even.
        empty = quick.rows * quick.columns - len(wanted)
        true(f"{len(wanted)} buttons in {quick.rows} rows of {quick.columns}", 0 <= empty < quick.rows)
        keys("esc")


@check("Fullscreen from the quick toolbar", "Its Fullscreen uses the screen as it was before it opened, when there is no delay", settings=QUIET | QUICK)
def _(t):
    quick = Quick(t)
    true("the toolbar covers the page", differs(screen(quick.window.area), page_picture(quick.window.area)) > 0.5)
    quick.click(USUAL_ACTIONS.index("Fullscreen capture"))
    picture = t.picture()
    same("all of the screen", picture.size, (W, H))
    # The title bar has another color while something else has the keyboard.
    same("the page, also where the toolbar was", place_of(picture.crop((0, 24, W, H))), (0, 24, W, H))


# Afterwards

@check("the folder after a capture", "Makes the folder if it is missing", "Opens the folder if \"reveal after capture\" is on; off by default", "See-through parts are filled for JPEG and BMP", settings=QUIET)
def _(t):
    shutil.rmtree(CAPTURES, ignore_errors=True)
    since = time.time()
    t.app.capture()
    t.take()
    same("in a new folder", place_of(t.picture()), FREE)
    time.sleep(0.8)
    same("no folder is opened", (t.desktop.heard("ShowItems", since), t.opened()), ([], []))
    t.app.start(QUIET | {"RevealAfterCapture": True, "CaptureImageFormat": 1})
    t.page.to_front()
    since = time.time()
    t.app.capture()
    tool("Freeform select")
    outline((600, 400), (800, 700), (400, 700))
    mouse_up()
    t.app.no_overlay()
    file = t.file("jpg")
    wait("the file manager shows it", lambda: any(one.files and one.files[0].endswith(file.name) for one in t.desktop.heard("ShowItems", since)), 8)
    with Image.open(file) as picture:
        same("the kind of file", picture.format, "JPEG")
        corner = picture.convert("RGB").getpixel((6, 6))
    true(f"the corner outside of the outline is white: {corner}", min(corner) > 235)


for _one in CHECKS[_count:]:
    vars(_one).pop("group", None)
sys.modules.update(_before)
