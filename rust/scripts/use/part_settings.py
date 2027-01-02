"""The window with the settings: its shape, its search, every switch and list on every page, buttons of previews, tools and shortcuts."""
import wave

import base
from base import *

SETTINGS = "OddSnapSettings"
# Enough to start without questions. The rest is not in the file, so the pages show what OddSnap has by itself.
FEW = {
    "HasCompletedSetup": True, "MuteSounds": True, "InterfaceLanguage": "en", "ShowNewsAfterUpdate": False, "AutoCheckForUpdates": False,
    "DisableAnimations": True, "SaveDirectory": str(CAPTURES), "AutoUploadScreenshots": False,
    # Or it asks GitHub what is new.
    "LastNewsSeen": "0.11.5",
}
base.KEYS |= {"scroll": 0x91, "\\": 0xDC, "=": 0xBB}


def beside(app):
    """Where a copy that is not installed keeps its files."""
    return Path(app.program).parent / "OddSnap"


def data():
    return base.DATA


def mine(name, *covers, settings=None, errors=False):
    """Every check here starts with an empty folder."""
    return check(name, *covers, settings=settings, errors=errors, fresh=True)


def begin(t, values=None, text=None, few=True):
    """Starts it with only these settings in the file, or with a file that has this text."""
    t.app.stop()
    file = data() / "settings.json"
    data().mkdir(parents=True, exist_ok=True)
    for old in data().glob("settings.json*"):
        old.unlink()
    file.write_text(text if text is not None else json.dumps((FEW if few else {}) | (values or {})), encoding="utf-8")
    t.app.wanted = None
    t.app.launch()
    t.log_start = 0 if t.log_start > len(t.app.log()) else t.log_start


def saved(t, key, file=None):
    for _ in range(20):
        try:
            value = json.loads((file or data() / "settings.json").read_text(encoding="utf-8-sig"))
            break
        except (OSError, ValueError):
            time.sleep(0.05)
    else:
        raise Fail("settings.json cannot be read")
    for part in key.split("."):
        value = value.get(part) if isinstance(value, dict) else None
    return value


def equal(one, other):
    return one == other and isinstance(one, bool) == isinstance(other, bool)


def is_saved(t, key, wanted, seconds=4):
    end = time.time() + seconds
    while not equal(found := saved(t, key), wanted):
        if time.time() > end:
            raise Fail(f"{key} in settings.json: {found!r}, not {wanted!r}")
        time.sleep(0.1)


def stays(t, key, wanted, seconds=1.0):
    time.sleep(seconds)
    found = saved(t, key)
    if not equal(found, wanted):
        raise Fail(f"{key} in settings.json: {found!r}, not still {wanted!r}")


def is_in(part, area):
    x, y = part.middle
    return area[0] <= x < area[2] and area[1] <= y < area[3]


SWITCH = lambda part: part.has("on") or part.has("off")
LIST = lambda part: part.kind == "combo box"
BUTTON = lambda part: "button" in part.kind and not SWITCH(part)
EDIT = lambda part: part.kind not in ("text", "group", "list item", "image") and not BUTTON(part) and not SWITCH(part)
ANY = lambda part: part.kind not in ("text", "group", "list item", "image")
TEXT = lambda part: part.kind == "text"


def the_window(t, seconds=12):
    return wait("the window of the settings", lambda: next((window for window in t.app.windows() if window.kind == SETTINGS), None), seconds)


def is_open(t):
    return any(window.kind == SETTINGS for window in t.app.windows())


def client(handle):
    left, top, right, bottom = win32gui.GetClientRect(handle)
    return (*win32gui.ClientToScreen(handle, (left, top)), *win32gui.ClientToScreen(handle, (right, bottom)))


def frame(handle):
    """Without the part of the edge that nobody sees."""
    place = wintypes.RECT()
    ctypes.windll.dwmapi.DwmGetWindowAttribute(wintypes.HWND(handle), 9, ctypes.byref(place), ctypes.sizeof(place))
    return place.left, place.top, place.right, place.bottom


def size_of(area):
    return area[2] - area[0], area[3] - area[1]


free_area = work_area


def to_front(handle):
    """The settings are asked for by a second program that was never in front, so Windows can leave them behind the page."""
    for _ in range(5):
        if front() == handle:
            return
        # As Page.to_front does it.
        user32.keybd_event(0x87, 0, 0, 0)
        user32.keybd_event(0x87, 0, 2, 0)
        user32.SetForegroundWindow(handle)
        time.sleep(0.3)
    raise Fail(f"{win32gui.GetWindowText(handle)!r} does not come to the front, {win32gui.GetWindowText(front())!r} is there")


def hover(x, y):
    """Comes from beside it and stays there."""
    for by in (12, 6, 2, 0):
        move(x + by, y)
        time.sleep(0.05)
    time.sleep(0.5)


def pull(x, y, right, bottom, meanwhile=None):
    """As a person drags: Windows starts it a moment after the first move, and asks the place below once the pointer is there."""
    move(x, y)
    time.sleep(0.3)
    mouse_down()
    time.sleep(0.15)
    for n in range(1, 31):
        move(x + (right - x) * n / 30, y + (bottom - y) * n / 30)
    for by in (1, 0, 1, 0):
        move(right + by, bottom)
        time.sleep(0.15)
    if meanwhile:
        meanwhile()
    mouse_up()
    time.sleep(0.3)


class Reader:
    """Asks Windows what a screen reader says after the name of a control. `parts()` does not have it."""
    HELP = 30013

    def __init__(self):
        import pythoncom
        pythoncom.CoInitialize()
        self.windows = ctypes.c_void_p()
        made = ctypes.windll.ole32.CoCreateInstance(self.id("e22ad333-b25f-460c-83d0-0581107395c9"), None, 1, self.id("30cbe57d-d9d0-452a-ab13-7ac5ac4825ee"), ctypes.byref(self.windows))
        same("asking Windows as a screen reader", made, 0)

    @staticmethod
    def id(text):
        import uuid
        return ctypes.create_string_buffer(uuid.UUID(text).bytes_le, 16)

    @staticmethod
    def call(thing, place, kinds, *values):
        """The function at this place of the table of a COM object."""
        table = ctypes.cast(thing, ctypes.POINTER(ctypes.POINTER(ctypes.c_void_p)))[0]
        return ctypes.WINFUNCTYPE(ctypes.c_long, ctypes.c_void_p, *kinds)(table[place])(thing, *values)

    def help_at(self, x, y):
        part = ctypes.c_void_p()
        if self.call(self.windows, 7, (wintypes.POINT, ctypes.c_void_p), wintypes.POINT(int(x), int(y)), ctypes.byref(part)) or not part:
            return ""
        # A VARIANT: its kind, and the text from the eighth byte on.
        value = ctypes.create_string_buffer(24)
        try:
            failed = self.call(part, 10, (ctypes.c_int, ctypes.c_void_p), self.HELP, value)
            text = ctypes.c_void_p.from_buffer(value, 8).value
            return ctypes.wstring_at(text) if not failed and value.raw[0] == 8 and text else ""
        finally:
            ctypes.windll.oleaut32.VariantClear(value)
            self.call(part, 2, ())


_reader = None


def help_of(part):
    global _reader
    _reader = _reader or Reader()
    # At its edge, where nothing else lies over it.
    return _reader.help_at(part.left + 4, part.middle[1])


class Pane:
    """The window with the settings, and what is in it."""

    def __init__(self, t, page=None, large=True, tab=None):
        self.t, self.all = t, []
        t.app.run("settings")
        self.window = the_window(t)
        if large:
            user32.ShowWindow(self.window.handle, 3)
        to_front(self.window.handle)
        wait("the pages are there", lambda: len(self.menu(True)) >= 10, 15)
        if page:
            self.go(page)
        if tab:
            self.tab(tab)

    @property
    def handle(self):
        return self.window.handle

    @property
    def area(self):
        return client(self.handle)

    @property
    def scale(self):
        """How big everything is, as the settings say."""
        size = saved(self.t, "UiScale")
        return min(max(size, 0.8), 1.4) if isinstance(size, (int, float)) else 1

    def read(self):
        self.all = self.t.app.parts()
        return self.all

    def menu(self, again=False):
        """The pages in the menu, from the top."""
        if again:
            self.read()
        left, by = self.area[0], self.scale
        return [part for part in self.all if part.kind == "list item" and part.is_shown and part.right - part.left > 150 * by and part.left < left + 30 * by and part.right < left + 240 * by]

    def go(self, page):
        # Read again, because the window can be somewhere else by now.
        item = next((part for part in self.menu(True) if part.name == page), None)
        if not item and self.menu():
            # Those far below the edge of a low window are not told.
            move(self.menu()[0].middle[0], self.area[3] - 60)
            for way in (-10, 10):
                wheel(way)
                time.sleep(0.6)
                item = next((part for part in self.menu(True) if part.name == page), None)
                if item:
                    break
        true(f"the page {page} in {[part.name for part in self.menu()]}", item)
        if item.bottom > self.area[3] - 4:
            # In a low window it is below the edge.
            move(item.middle[0], self.area[3] - 60)
            wheel(-10)
            time.sleep(0.6)
            item = next(part for part in self.menu(True) if part.name == page)
            true(f"{page} can be reached: {item.area} in {self.area}", item.bottom <= self.area[3])
        item.click()
        time.sleep(0.5)
        wait(f"the page {page}", lambda: self.heading(True) == page)

    def heading(self, again=False):
        """The title of the page."""
        if again:
            self.read()
        left, top, right, bottom = self.area
        names = [part.name for part in self.menu()] or ["General", "Previews", "Tools", "Capture", "Recording", "OCR", "Stickers", "History", "Uploads", "About"]
        by = self.scale
        side = 230 * by if self.menu() else 0
        found = [part for part in self.all if TEXT(part) and part.name in names and part.left >= left + side and part.top < top + 110 * by and part.bottom - part.top > 26 * by]
        return found[0].name if found else None

    def tab(self, name):
        part = next(part for part in self.read() if part.name == name and part.is_shown and part.left > self.area[0] + 230 * self.scale and part.top < self.area[1] + 220 * self.scale)
        part.click()
        time.sleep(0.5)

    # Finding and scrolling

    def rest(self):
        """The pointer goes where it touches nothing."""
        left, top, right, bottom = self.area
        move(left + 230 * self.scale, (top + bottom) // 2)

    def visible(self, name, test=ANY):
        left, top, right, bottom = self.area
        return next((part for part in self.all if part.name == name and test(part) and part.is_shown and part.top > top + 40 and part.bottom < bottom - 4 and part.left > left), None)

    def is_there(self, name, test=ANY):
        """Also when it is scrolled away."""
        return any(part.name == name and test(part) for part in self.all)

    def scroll(self, clicks):
        self.rest()
        wheel(clicks)
        time.sleep(0.25)

    def step(self):
        return max(2, (self.area[3] - self.area[1]) // 250)

    def look(self, find):
        """Reads the page from here down, then from the top, until `find` gives something."""
        for start in (0, 40):
            if start:
                self.scroll(start)
            before = None
            for _ in range(20):
                self.read()
                found = find()
                if found:
                    return found
                now = [(part.name, part.area) for part in self.all if part.is_shown]
                if now == before:
                    break
                before = now
                self.scroll(-self.step())
        return None

    def see(self, name, test=ANY):
        part = self.look(lambda: self.visible(name, test))
        true(f"{name} is on the page", part)
        for _ in range(3):
            high, low = part.top < self.area[1] + 130, part.bottom > self.area[3] - 40
            if not high and not low:
                break
            before = part.area
            self.scroll(1 if high else -1)
            self.read()
            part = self.visible(name, test) or part
            if part.area == before:
                break
        return part

    def inner(self, part):
        """What is written in a control."""
        names = [other.name for other in self.all if other is not part and other.is_shown and is_in(other, part.area) and other.name != part.name]
        names = [name for name in [part.value, *names] if name and not 0xE000 <= ord(name[0]) <= 0xF8FF]
        # The keys of a shortcut are not told as a text of their own.
        return names or [name for name in [help_of(part)] if name]

    # Changing

    def flip(self, name, key, on):
        part = self.see(name, SWITCH)
        same(f"{name} is on before", part.has("on"), not on)
        part.click()
        is_saved(self.t, key, on)

    def shows(self, box, label):
        inner = self.inner(box)
        true(f"{box.name} shows {label!r}, not {inner}", label in inner)

    def choose(self, name, key, choices, shown=None, is_long=False):
        """Takes every one of these, with its value. `choices`: label, value, place in the list."""
        box = self.see(name, LIST)
        if shown:
            self.shows(box, shown)
        before = {(part.name, part.area) for part in self.all}
        for n, (label, value, place) in enumerate(choices):
            box.click()
            time.sleep(0.4)
            if n == 0 and not is_long:
                labels = list(dict.fromkeys(one[0] for one in sorted(choices, key=lambda one: one[2])))
                found = [part.name for part in self.t.app.parts() if part.kind == "list item" and part.is_shown and part.name in labels and (part.name, part.area) not in before]
                rest = lambda names: [one for one in names if one != shown]
                same(f"the list of {name}", rest(found), rest(labels))
            keys("home", *["down"] * place, pause=0.03)
            # On a busy computer Windows leaves out an Enter that comes before the list has moved.
            time.sleep(0.15)
            keys("enter", pause=0.03)
            is_saved(self.t, key, value)
            time.sleep(0.15)

    def search(self, text):
        """Types this in the box, and gives the results."""
        self.read()
        box = next((part for part in self.all if part.name == "Search settings" and EDIT(part) and part.is_shown), None) or next(
            part for part in self.all if part.kind == "edit" and part.is_shown and part.left < self.area[0] + 220)
        box.click()
        keys("ctrl+a", "delete")
        write(text)
        time.sleep(0.6)
        self.read()
        self.box = box
        same("what is in the search box", next((part.value for part in self.all if part.kind == "edit" and part.is_shown and part.area == box.area), None) or "", text)
        return self.results()

    def results(self):
        """Also those further down in the list, which have no place on the screen. When the list is closed there are none."""
        found = [part for part in self.all if part.kind == "list item" and part.is_shown and ", " in part.name and part.left < self.box.left + 40 and part.top > self.box.top]
        return found and [part for part in self.all if part in found or part.kind == "list item" and not part.is_shown and ", " in part.name and " \u203a " in part.name]

    def titles(self, text):
        return [part.name.rsplit(", ", 1)[0] for part in self.search(text)]

    def close(self):
        win32gui.PostMessage(self.handle, win32con.WM_CLOSE, 0, 0)
        wait("the window is closed", lambda: not is_open(self.t))


def with_keyboard(t):
    # What holds the controls says it too, and has no name.
    return next((part for part in t.app.parts() if part.has("keyboard") and part.name), None)


def choose_file(t, path):
    """Answers a window of Windows that asks for a file."""
    ask = lambda: next((window for window in t.app.windows() if window.kind == "#32770"), None)
    wait("a window to choose a file", ask, 10)
    time.sleep(1)
    write(str(path))
    for _ in range(3):
        keys("enter")
        end = time.time() + 2
        while time.time() < end:
            if not ask():
                return
            time.sleep(0.1)
    raise Fail("the window to choose a file does not go away")


# The window

@mine("the window has its size and is in the middle", "Opening height is 75% of the free screen height", "Smallest window size is 500 x 440", "Sidebar is 220 wide", "Page content is never wider than 1000")
def _(t):
    pane = Pane(t, large=False)
    left, top, right, bottom = free_area()
    height = min(max((bottom - top) * 0.75, 480), 634)
    # With the edges that nobody sees, as C# counts it too.
    w, h = size_of(win32gui.GetWindowRect(pane.handle))
    true(f"{w} x {h} is 800 x {height}", abs(w - 800) <= 2 and abs(h - height) <= 2)
    area = frame(pane.handle)
    middle = (area[0] + area[2]) / 2, (area[1] + area[3]) / 2
    true(f"{middle} is the middle of the screen", abs(middle[0] - (left + right) / 2) < 6 and abs(middle[1] - (top + bottom) / 2) < 6)
    pane.read()
    title = next(part for part in pane.all if TEXT(part) and part.name == "General" and part.left > pane.area[0] + 200)
    # The page has 24 beside the sidebar.
    true(f"the page begins at {title.left - pane.area[0]}", abs(title.left - pane.area[0] - 244) <= 3)
    # Where Windows says that the corner is, not only the edge beside it.
    hits = {}
    for by in range(6, -8, -1):
        x, y = area[2] + by, area[3] + by
        below = win32gui.WindowFromPoint((x, y))
        if win32gui.GetAncestor(below, 2) == pane.handle:
            hits[by] = win32gui.SendMessage(below, 0x84, 0, (y & 0xFFFF) << 16 | x & 0xFFFF)
    corner = [by for by, hit in hits.items() if hit == 17]
    true(f"there is a corner to pull at: {hits}", corner)
    by = corner[len(corner) // 2]
    drag(area[2] + by, area[3] + by, area[0] + 60, area[1] + 60)
    time.sleep(0.5)
    w, h = size_of(win32gui.GetWindowRect(pane.handle))
    true(f"{w} x {h} is 500 x 440", abs(w - 500) <= 2 and abs(h - 440) <= 2)
    user32.ShowWindow(pane.handle, 3)
    time.sleep(0.5)
    pane.go("About")
    row = pane.see("How it works", BUTTON)
    true(f"the page is {row.right - row.left} wide in a window of {size_of(pane.area)[0]}", 990 <= row.right - row.left <= 1001)


@mine("the menu of a narrow window", "Clicking outside closes the menu", "Esc closes the menu", "Choosing a page closes the menu", "Opening the menu puts the keyboard on the current page",
      "The search button opens the menu and puts the cursor in the search box")
def _(t):
    pane = Pane(t, large=False)
    user32.SetWindowPos(pane.handle, 0, 0, 0, 800, 634, 0x16)
    time.sleep(0.4)
    same("pages in a wide window", len(pane.menu(True)), 10)
    user32.SetWindowPos(pane.handle, 0, 0, 0, 640, 600, 0x16)
    time.sleep(0.5)
    same("pages in a narrow window", [part.name for part in pane.menu(True)], [])
    open_menu = lambda: next(part for part in pane.read() if part.name == "Open menu" and part.is_shown).click()
    is_there = lambda: len(pane.menu(True)) == 10
    open_menu()
    wait("the menu", is_there)
    same("what has the keyboard", [part.name for part in pane.all if part.has("keyboard") and part.name], ["General"])
    keys("esc")
    wait("Esc closes it", lambda: not pane.menu(True))
    open_menu()
    wait("the menu", is_there)
    click(pane.area[2] - 60, pane.area[3] - 120)
    wait("a click beside it closes it", lambda: not pane.menu(True))
    open_menu()
    wait("the menu", is_there)
    next(part for part in pane.menu() if part.name == "Recording").click()
    wait("a page closes it", lambda: not pane.menu(True))
    same("the page", pane.heading(), "Recording")
    open_menu()
    wait("the menu", is_there)
    same("what has the keyboard on another page", [part.name for part in pane.all if part.has("keyboard") and part.name], ["Recording"])
    keys("esc")
    wait("the menu is closed", lambda: not pane.menu(True))
    next(part for part in pane.read() if part.name == "Search settings" and BUTTON(part) and part.is_shown).click()
    time.sleep(0.5)
    write("zoom")
    wait("what was typed is looked for", lambda: any(part.name.startswith("UI scale, ") for part in pane.read()))


@mine("History from the icon also when the window is small", "Opening History from the tray jumps to that page and restores a minimized window")
def _(t):
    pane = Pane(t, "Capture", large=False)
    user32.ShowWindow(pane.handle, 6)
    time.sleep(0.5)
    t.app.tray("History")
    wait("the window is back", lambda: not user32.IsIconic(pane.handle) and front() == pane.handle)
    wait("the page", lambda: pane.heading(True) == "History")


@mine("shortcuts from a message", "Opening tool shortcuts from elsewhere jumps to Tools and scrolls to the top")
def _(t):
    t.app.quit()
    try:
        true("this takes Alt+Shift+S", user32.RegisterHotKey(None, 1, 5, 0x53))
        # The message goes away after 10 seconds, and reading the long page takes much of that. So it is read once before.
        t.app.launch()
        pane = Pane(t, "Tools", large=False)
        pane.scroll(-15)
        pane.read()
        same("Select is scrolled away", pane.visible("Keyboard shortcuts: Select"), None)
        t.app.quit()
        t.app.launch()
        t.app.message("Hotkey conflict")
        pane = Pane(t, "Tools", large=False)
        pane.scroll(-15)
        t.app.press("Open Keyboard Shortcuts")
        if not wait_or_not(lambda: pane.read() and pane.visible("Keyboard shortcuts: Select")):
            raise Fail(f"the first tool is not there. The page is {pane.heading()!r}, with {[part.name for part in pane.all if part.is_shown][:40]}")
        same("the page", pane.heading(), "Tools")
    finally:
        user32.UnregisterHotKey(None, 1)
        t.app.stop()


# Search

@mine("one letter finds nothing and says nothing", "Search starts at 2 letters")
def _(t):
    pane = Pane(t, large=False)
    same("results", pane.search("s"), [])
    true("nothing is said about it", not any(part.name == "No matching settings" and part.is_shown for part in pane.all))
    true("two letters find something", pane.search("so"))


@mine("what the search finds, and in which order", "At most 8 results", "Nothing found shows \"No matching settings\"", "Every typed word must match, in any order",
      "Whole name first, then name start, then word start", "Other words only work from 3 letters", "Tools on the Tools page can be found too", "Settings that are hidden right now are left out")
def _(t):
    pane = Pane(t, large=False)
    same("results for many", len(pane.search("re")), 8)
    same("results for nonsense", pane.search("qqqzzz"), [])
    true("it says so", any(part.name == "No matching settings" and part.is_shown for part in pane.all))
    same("the first for turned words", pane.titles("guides crosshair")[:1], ["Show crosshair guides"])
    true("both words have to fit", "Show crosshair guides" not in pane.titles("crosshair banana"))
    same("a whole name is first", pane.titles("recent captures")[0], "Recent captures")
    for text, names in (("sound", ("Sound pack", "Mute capture sounds")), ("folder", ("Save folder", "Create monthly subfolders", "Save screenshots to file"))):
        found = pane.titles(text)
        true(f"{names} are in {found}", all(name in found for name in names))
        same(f"the order of {names}", sorted(names, key=found.index), list(names))
    true("three letters of another word", "UI scale" in pane.titles("zoo"))
    true("two letters are not enough", "UI scale" not in pane.titles("zo"))
    true("a tool", any(part.name.startswith("Spotlight, Tools") for part in pane.search("spotlight")))
    true("JPG quality is hidden", "JPG quality" not in pane.titles("jpg quality"))
    begin(t, {"CaptureImageFormat": 1})
    true("JPG quality is not hidden now", "JPG quality" in Pane(t, large=False).titles("jpg quality"))


@mine("search in German", "Finds settings by English words and by the words of the current language", settings={"InterfaceLanguage": "de"})
def _(t):
    t.app.run("settings")
    window = the_window(t)
    time.sleep(1)
    for text in ("ui scale", "ui-skalierung"):
        left = client(window.handle)[0]
        box = wait("the box to search in", lambda: next((part for part in t.app.parts() if part.kind == "edit" and part.is_shown and part.left < left + 220), None))
        box.click()
        keys("ctrl+a", "delete")
        write(text)
        wait(f"what {text} finds", lambda: any(part.kind == "list item" and part.name.startswith("UI-Skalierung, ") for part in t.app.parts()))


@mine("opening what was found", "Enter opens the first result", "Click or Enter opens the chosen result", "Arrow down goes into the results", "The box is emptied after opening a result",
      "Opening a result opens a closed section or the History settings tab", "Esc empties the search box", "Clicking outside closes the results")
def _(t):
    pane = Pane(t, large=False)
    is_empty = lambda: not any(part.kind == "edit" and part.is_shown and part.area == pane.box.area and part.value for part in pane.read())
    has = lambda name: lambda: any(part.name == name and part.has("keyboard") for part in pane.read())
    pane.search("crosshair")
    keys("enter")
    wait("the first has the keyboard", has("Show crosshair guides"))
    same("the page", pane.heading(), "Capture")
    true("the box is empty", is_empty())
    second = pane.titles("sound")[1]
    keys("down", "down", "enter")
    wait(f"the second, {second}, is there", lambda: pane.read() and pane.visible(second))
    same("the page of it", pane.heading(), "General")
    found = pane.search("countdown")
    one = next(part for part in found if part.name.startswith("Countdown, "))
    one.click()
    wait("what was clicked has the keyboard", has("Countdown"))
    same("the page of what was clicked", pane.heading(), "Recording")
    pane.search("auto-clear")
    keys("enter")
    wait("the tab with the settings of History", lambda: pane.read() and pane.visible("Auto-clear history", LIST))
    pane.search("ai tool")
    keys("enter")
    wait("what is in the closed section", lambda: pane.read() and pane.visible("AI tool", LIST))
    true("there are results", pane.search("sound"))
    keys("esc")
    time.sleep(0.4)
    true("Esc empties the box", is_empty())
    same("and closes the results", pane.results(), [])
    true("there are results again", pane.search("sound"))
    click(pane.area[2] - 40, pane.area[3] - 40)
    time.sleep(0.5)
    pane.read()
    same("results after a click beside them", pane.results(), [])


@mine("Esc in the results", "Esc in the results goes back to the box")
def _(t):
    pane = Pane(t, large=False)
    pane.search("sound")
    keys("down", "esc")
    time.sleep(0.4)
    pane.read()
    same("results", pane.results(), [])
    box = next(part for part in pane.all if part.kind == "edit" and part.is_shown and part.area == pane.box.area)
    true("the box has the keyboard", box.has("keyboard"))
    true("what was typed is still there", box.value)


@mine("the border of what was found", "The found setting gets an accent border for 1.2 seconds")
def _(t):
    pane = Pane(t, "Capture")
    pane.search("crosshair")
    keys("enter", pause=0)
    began = time.time()
    shots = []
    for at in (0.6, 1.0, 2.2, 2.8):
        time.sleep(max(0, began + at - time.time()))
        shots.append((time.time() - began, screen(pane.area)))
    print("     ", [round(at, 2) for at, _ in shots])
    part = pane.see("Show crosshair guides", SWITCH)
    left, top, right, bottom = pane.area
    # The card of the row, with a little around it. Not its end: the tip of the switch comes and goes there.
    card = (230, part.top - top - 30, part.left - left - 300, part.bottom - top + 30)
    pictures = [shot.crop(card) for _, shot in shots]
    dots = lambda one, other: int((abs(pixels(one) - pixels(other)).max(axis=-1) > 24).sum())
    true(f"the border stays for a second ({dots(pictures[0], pictures[1])})", dots(pictures[0], pictures[1]) < 100)
    true(f"it goes away ({dots(pictures[1], pictures[2])})", dots(pictures[1], pictures[2]) > 700)
    true("nothing changes after that", dots(pictures[2], pictures[3]) < 100)


# Every switch and list. The rows are in the order of the page.
# Switch: name, key, whether it is on at first. List: name, key, labels and values, the first one, the one that is left chosen.
# Gone: a name that must not be there now.

SECONDS = [("Nothing", 0), ("0.5 seconds", 0.5), ("1 second", 1), ("2 seconds", 2), ("3 seconds", 3), ("5 seconds", 5), ("10 seconds", 10)]
MEGABYTES = [("Any size", 0), *((f"{n} MB", n) for n in (1, 5, 10, 25, 50, 100, 500))]
UP_TO = [("None", 0), ("3 seconds", 3), ("5 seconds", 5), ("10 seconds", 10)]
ENGINES = [("BRIA RMBG", 0), ("BiRefNet Lite (High quality)", 3), ("ISNet General Use (Balanced)", 4), ("U2Netp (Fastest)", 1)]


def numbered(*labels):
    return [(label, n) for n, label in enumerate(labels)]


PAGES = {
    "General": ([
        ("Launch on startup", "StartWithWindows", False),
        ("Create Start Menu shortcut", "CreateStartMenuShortcut", False),
        ("Tray icon left click action", "TrayLeftClickAction", numbered("Area capture", "History", "Full screen capture", "Record", "Scroll capture", "Settings", "Open menu", "Do nothing"), "Area capture", "Do nothing"),
        ("Disable animations", "DisableAnimations", False),
        ("Mute capture sounds", "MuteSounds", False),
    ], ("Launch on startup default is off in a portable copy", "Start Menu shortcut default is off in a portable copy", "Tray icon left click: Area capture, History")),
    "Previews": ([
        ("Preview position", "ToastPosition", numbered("Right", "Left", "Top Left", "Top Right"), "Right", "Top Left"),
        ("Preview duration", "ToastDurationSeconds", [(f"{n:g} seconds", n) for n in (1.5, 2, 2.5, 3, 4, 5)], "4 seconds", "3 seconds"),
        ("Auto-pin screenshot previews", "AutoPinPreviews", False),
        ("Fade-out duration",),
        ("Fade out instead of sliding away", "ToastFadeOutEnabled", False),
        ("Fade-out duration", "ToastFadeOutSeconds", [("1 second", 1), ("2 seconds", 2), ("3 seconds", 3), ("5 seconds", 5)], "1 second", "5 seconds"),
        ("Show startup notification", "ShowReadyNotification", False),
        ("Show what's new after an update", "ShowNewsAfterUpdate", True),
        ("Close preview after copying", "ClosePreviewAfterCopy", False),
    ], ("Preview position: Right, Left, Top Left, Top Right", "Preview duration: 1.5, 2, 2.5, 3, 4, 5 seconds", "Fade-out duration: 1, 2, 3, 5 seconds")),
    "Capture": ([
        ("Default capture tool", "DefaultCaptureMode", [("Rectangle", 0), ("Center", 22), ("Freeform", 1)], "Rectangle", "Center"),
        ("Window detection", "WindowDetection", numbered("Off", "Windows only"), "Windows only", "Off"),
        ("Center aspect ratio", "CenterSelectionAspectRatio", numbered("Free", "Square", "16:9", "4:3", "3:2", "9:16"), "Free", "3:2"),
        ("Scrolling capture mode", "ScrollingCaptureMode", numbered("Automatic", "Manual"), "Automatic", "Manual"),
        ("Capture delay", "CaptureDelaySeconds", UP_TO, "None", "5 seconds"),
        ("Resize the area before capturing", "AdjustScreenshotArea", False),
        ("Fast capture", "FastCapture", False),
        ("Choose look",),
        ("Add a background to screenshots", "AddBackdrop", False),
        ("Toolbar position", "CaptureDockSide", numbered("Top", "Bottom", "Left", "Right"), "Top", "Left"),
        ("Show pixel magnifier while selecting", "ShowCaptureMagnifier", True),
        ("Show crosshair guides", "ShowCrosshairGuides", False),
        ("Select across all monitors", "OverlayCaptureAllMonitors", True),
        ("Outline and shadow on drawings", "AnnotationStrokeShadow", True),
        ("Smooth freehand strokes", "SmoothFreehand", True),
        ("Show cursor in captures and recordings", "ShowCursor", False),
        ("Show OddSnap in screenshots", "ShowOddSnapUiInScreenshots", True),
        ("Older HDR capture method", "HdrCaptureCompatibleMode", False),
        ("Show saved file in Explorer", "RevealAfterCapture", False),
        ("Open editor after capture", "OpenEditorAfterCapture", False),
        ("Keep drawings changeable", "KeepDrawingsChangeable", True),
        ("Show recent captures after capture", "ShowRecentCapturesAfterCapture", False),
    ], ("Default capture tool: Rectangle, Center, Freeform", "Window detection: Off, Windows only", "Center aspect ratio: Free, Square", "Scrolling capture mode: Automatic, Manual", "Capture delay: None, 3, 5, 10",
        "Toolbar position: Top, Bottom, Left, Right", "Select across all monitors: on or off", "Outline and shadow on drawings: on or off", "Smooth freehand strokes: on or off",
        "Show cursor in captures and recordings: on or off", "Show OddSnap in screenshots: on or off", "Older HDR capture method: on or off", "Show saved file in Explorer: on or off",
        "Open editor after capture: on or off", "Keep drawings changeable: on or off", "Show recent captures after capture: on or off")),
    "Capture, saving": ([
        ("Save screenshots to file", "SaveToFile", True),
        ("Create monthly subfolders", "SaveInMonthlyFolders", True),
        ("Ask for file name every time", "AskForFileNameOnSave", False),
        ("JPG quality",),
        ("Default format", "CaptureImageFormat", numbered("PNG", "JPG", "BMP", "WebP"), "PNG", "JPG"),
        ("JPG quality", "JpegQuality", [("100 - Best", 100), ("90 - High", 90), ("85 - Balanced", 85), ("75 - Smaller", 75), ("60 - Tiny", 60)], "85 - Balanced", "75 - Smaller"),
        ("Max image size", "CaptureMaxLongEdge", None, "Original", "720p"),
        ("Max file size", "MaxScreenshotMegabytes", MEGABYTES, "Any size", "25 MB"),
    ], ("Create monthly subfolders: on or off", "Ask for file name every time: on or off", "Default format: PNG, JPG, BMP, WebP", "JPG quality: 100, 90, 85, 75, 60", "JPG quality is hidden unless the format is JPG",
        "Max image size: Original", "Max file size: any, 1, 5, 10")),
    "Recording": ([
        ("Recording resolution", "RecordingQuality", numbered("Original (sharpest)", "1080p max", "720p max", "480p max"), "Original (sharpest)", "720p max"),
        ("Recording FPS", "RecordingFps", [(f"{n}", n) for n in (15, 24, 30, 60)], "60", "24"),
        ("Record microphone", "RecordMicrophone", False),
        ("Record desktop audio", "RecordDesktopAudio", True),
        ("Resize the area first", "AdjustRecordingArea", True),
        ("Countdown", "RecordingCountdownSeconds", UP_TO, "3 seconds", "10 seconds"),
        ("Show clicks", "ShowClicksInRecordings", False),
        ("Which keys to show",),
        ("Show keys", "ShowKeysInRecordings", False),
        ("Which keys to show", "RecordingKeys", numbered("Shortcuts only", "All keys"), "Shortcuts only", "All keys"),
        ("Cut from the start",),
        ("Cut from the end",),
        ("Trim automatically", "TrimRecordings", False),
        ("Cut from the start", "TrimRecordingStartSeconds", SECONDS, "1 second", "0.5 seconds"),
        ("Cut from the end", "TrimRecordingEndSeconds", SECONDS, "1 second", "10 seconds"),
        ("Edit after recording", "OpenEditorAfterRecording", True),
        ("Speech model", "CaptionModel", numbered("Fast, 60 MB", "Accurate, 190 MB"), "Fast, 60 MB", "Accurate, 190 MB"),
        ("Max recording size", "MaxRecordingMegabytes", MEGABYTES, "Any size", "10 MB"),
        ("Camera position",),
        ("Camera size",),
        ("Show camera in recordings", "RecordWebcam", False),
        ("Camera position", "WebcamPosition", numbered("Bottom right", "Bottom left", "Top right", "Top left"), "Bottom right", "Top right"),
        ("Camera size", "WebcamSize", numbered("Small", "Medium", "Large"), "Medium", "Large"),
    ], ("Resolution: Original, 1080p, 720p, 480p max", "Countdown: None, 3, 5, 10 seconds; default 3 (UI", "Show clicks: on or off", "Show keys: on or off", "Which keys: Shortcuts only, All keys", "Which keys is hidden while Show keys is off",
        "Trim automatically: on or off", "Amount to cut at the start", "Amount to cut at the end", "Amount to cut is hidden while trimming is off", "Edit after recording: on or off", "Speech model: Fast 60 MB",
        "Max recording size: any, 1, 5, 10", "Camera corner: Bottom right", "Camera size: Small, Medium, Large", "Camera placement is hidden while the camera is off")),
    "OCR": ([
        ("Auto-copy OCR text", "OcrAutoCopyToClipboard", False),
        ("Translation engine", "TranslationModel", [("Local model", 2), ("Argos Translate", 0), ("Google Translate", 1)], "Local model", "Argos Translate"),
    ], ("Translation engine: Local model, Argos Translate, Google Translate",)),
    "Stickers": ([
        ("remove.bg API key",),
        ("Photoroom API key",),
        ("Sticker GPU model",),
        ("Sticker CPU model", "StickerUploadSettings.LocalCpuEngine", ENGINES, "U2Netp (Fastest)", "BRIA RMBG"),
        ("Sticker execution mode", "StickerUploadSettings.LocalExecutionProvider", numbered("CPU", "GPU (CUDA)"), "CPU", "GPU (CUDA)"),
        ("Sticker CPU model",),
        ("Sticker GPU model", "StickerUploadSettings.LocalGpuEngine", ENGINES, "BiRefNet Lite (High quality)", "ISNet General Use (Balanced)"),
        ("Add drop shadow", "StickerUploadSettings.AddShadow", False),
        ("Add white outline", "StickerUploadSettings.AddStroke", False),
        ("Sticker provider", "StickerUploadSettings.Provider", numbered("None", "Remove.bg", "Photoroom", "Local model"), "Local model", "Local model"),
    ], ("Run on: CPU or GPU (CUDA)", "CPU model: BRIA RMBG", "GPU model: same list", "Only the model list for the chosen processor is shown", "Sticker provider: None, Remove.bg, Photoroom, Local model")),
    "History": ([
        ("Save capture history", "SaveHistory", True),
        ("Auto-clear history", "HistoryRetention", numbered("Never", "1 day", "7 days", "30 days", "3 months"), "Never", "30 days"),
        ("Also delete the saved files", "HistoryRetentionRecyclesFiles", False),
        ("Show image search bar", "ShowImageSearchBar", True),
        ("Find screenshots by their text", "AutoIndexImages", True),
        ("Show search diagnostics", "ShowImageSearchDiagnostics", False),
    ], ("Auto-clear history: Never, 1 day, 7 days", "Show search diagnostics: on or off")),
    "About": ([
        ("Automatically check for updates", "AutoCheckForUpdates", True),
        ("Diagnostic logs", "WriteDiagnosticLogs", True),
    ], ()),
}
# The names of these are in the setting, for people who see only a part.
IMAGE_SIZES = [("Original", 0), ("2160p", 2160), ("1440p", 1440), ("1080p", 1080), ("720p", 720), ("480p", 480)]


def look_at_page(t, name, rows):
    page = name.split(",")[0]
    tab = "Settings" if page == "History" else None
    keys_here = {row[1] for row in rows if len(row) > 1}
    needed = {key for key in ("StartWithWindows", "CreateStartMenuShortcut", "MuteSounds", "DisableAnimations", "AutoCheckForUpdates", "ShowNewsAfterUpdate") if key in keys_here}
    begin(t, text=json.dumps({key: value for key, value in FEW.items() if key not in needed}))
    pane = Pane(t, page, tab=tab)
    left = {}
    for row in rows:
        if len(row) == 1:
            pane.read()
            true(f"{row[0]} is hidden", not pane.is_there(row[0]))
        elif len(row) == 3:
            title, key, is_on = row
            pane.flip(title, key, not is_on)
            left[title] = (key, not is_on, not is_on)
        else:
            title, key, choices, first, last = row
            choices = choices or IMAGE_SIZES
            placed = [(label, value, n) for n, (label, value) in enumerate(choices)]
            order = [one for one in placed if one[0] != last] + [one for one in placed if one[0] == last]
            if order[0][0] == first:
                # Choosing what is chosen already saves nothing.
                order.insert(0, order[-1])
            pane.choose(title, key, order, first)
            left[title] = (key, next(value for label, value in choices if label == last), last)
    # What another choice hid after it was set is only in the file.
    hidden = [title for title in left if [len(row) for row in rows if row[0] == title][-1] == 1]
    t.app.restart()
    for title, (key, value, _) in left.items():
        found = saved(t, key)
        true(f"{key} after a restart: {found!r}, not {value!r}", equal(found, value))
    pane = Pane(t, page, tab=tab)
    for title in hidden:
        true(f"{title} is hidden after a restart", not pane.is_there(title))
        del left[title]

    def compare():
        for title in list(left):
            shown = left[title][2]
            part = pane.visible(title, SWITCH if isinstance(shown, bool) else LIST)
            if part:
                if isinstance(shown, bool):
                    same(f"{title} is on after a restart", part.has("on"), shown)
                else:
                    pane.shows(part, shown)
                del left[title]
        return not left
    is_all = pane.look(compare)
    true(f"{list(left)} are on the page after a restart", is_all)


for _name, (_rows, _covers) in PAGES.items():
    @mine(f"every switch and list: {_name}", *_covers)
    def _(t, name=_name, rows=_rows):
        look_at_page(t, name, rows)


@mine("the frame rate of GIF is another one", "Format: GIF, MP4, WebM, MKV", "FPS: 15, 24, 30, 60", "GIF remembers its own FPS", "Audio section is hidden for GIF", "Choosing 60 FPS for GIF becomes 30 the next time")
def _(t):
    begin(t)
    pane = Pane(t, "Recording")
    formats = numbered("GIF", "MP4", "WebM", "MKV")
    placed = [(label, value, value) for label, value in formats]
    pane.shows(pane.see("Recording FPS", LIST), "60")
    true("there is a section for sound", pane.is_there("Record desktop audio", SWITCH))
    pane.choose("Recording format", "RecordingFormat", placed[1:] + placed[:1], "MP4")
    pane.shows(pane.see("Recording FPS", LIST), "15")
    true("no section for sound", not pane.is_there("Record desktop audio", SWITCH) and not pane.is_there("Record microphone", SWITCH))
    pane.see("Recording FPS", LIST).click()
    time.sleep(0.4)
    keys("end", "enter")
    wait("the one for GIF", lambda: saved(t, "GifFps") in (30, 60))
    same("the one for videos", saved(t, "RecordingFps"), 60)
    t.app.restart()
    pane = Pane(t, "Recording")
    pane.shows(pane.see("Recording format", LIST), "GIF")
    pane.shows(pane.see("Recording FPS", LIST), "30")
    pane.choose("Recording format", "RecordingFormat", placed[3:], "GIF", is_long=True)
    pane.shows(pane.see("Recording FPS", LIST), "60")


@mine("copy and preview are one of four choices", "Copy to clipboard: on or off", "Show image preview: on or off", "These two switches are saved as one of four choices")
def _(t):
    begin(t)
    pane = Pane(t, "Capture")
    for name, on, number in (("Copy to clipboard", False, 2), ("Show image preview", False, 3), ("Copy to clipboard", True, 0), ("Show image preview", True, 1), ("Copy to clipboard", False, 2)):
        part = pane.see(name, SWITCH)
        same(f"{name} is on before", part.has("on"), not on)
        part.click()
        is_saved(t, "AfterCapture", number)
    pane.close()
    t.page.to_front()
    copy("before")
    t.app.capture()
    drag(300, 300, 420, 380)
    t.app.preview()
    t.file()
    same("nothing was copied", copied_text(), "before")
    t.app.restart()
    pane = Pane(t, "Capture")
    same("copy after a restart", pane.see("Copy to clipboard", SWITCH).has("on"), False)
    same("preview after a restart", pane.see("Show image preview", SWITCH).has("on"), True)


@mine("a choice counts for the next capture")
def _(t):
    pane = Pane(t, "Capture")
    pane.choose("Default format", "CaptureImageFormat", [("JPG", 1, 1)], "PNG", is_long=True)
    pane.choose("Max image size", "CaptureMaxLongEdge", [("480p", 480, 5)], "Original", is_long=True)
    user32.ShowWindow(pane.handle, 6)
    t.page.to_front()
    t.app.capture()
    drag(300, 300, 1260, 700)
    picture = t.picture("jpg")
    same("the longest side", max(picture.size), 480)


@mine("two fast clicks on a switch leave it as it was")
def _(t):
    pane = Pane(t, "Capture")
    part = pane.see("Fast capture", SWITCH)
    found = {}
    # Slow ones first: each counts. Then two that Windows takes for a double click.
    for gap in (0.9, 0.25, 0.0):
        before = saved(t, "FastCapture") or False
        part.click()
        time.sleep(gap)
        part.click()
        time.sleep(1)
        found[gap] = before, saved(t, "FastCapture") or False, pane.see("Fast capture", SWITCH).has("on")
    true(f"two clicks leave it as it was. Seconds between them: before, in the file, on the page: {found}", all(before == file == page for before, file, page in found.values()))
    part.click(times=3)
    is_saved(t, "FastCapture", True)


@mine("drawings are deleted when they need not stay", "Turning off Keep drawings changeable deletes the drawings kept so far")
def _(t):
    folder = data() / "drawings"
    folder.mkdir(exist_ok=True)
    (folder / "one.json").write_text("{}")
    Pane(t, "Capture").flip("Keep drawings changeable", "KeepDrawingsChangeable", False)
    wait("the drawings are gone", lambda: not list(folder.glob("*")))


@mine("recent captures need history", "Show recent captures can't be changed while capture history is off", settings={"SaveHistory": False})
def _(t):
    pane = Pane(t, "Capture")
    part = pane.see("Show recent captures after capture", SWITCH)
    true("it is gray", part.has("disabled"))
    part.click()
    stays(t, "ShowRecentCapturesAfterCapture", saved(t, "ShowRecentCapturesAfterCapture"))
    pane.go("History")
    pane.tab("Settings")
    pane.flip("Save capture history", "SaveHistory", True)
    pane.go("Capture")
    pane.flip("Show recent captures after capture", "ShowRecentCapturesAfterCapture", True)


def plain(kept):
    """What a scrambled value says."""
    import base64
    import win32crypt
    true(f"{kept!r} is scrambled", isinstance(kept, str) and kept.startswith("dpapi:v1:"))
    return win32crypt.CryptUnprotectData(base64.b64decode(kept[9:]), b"OddSnap.Settings.Secrets.v1", None, None, 0)[1].decode("utf-8")


@mine("private info", "Hide private info: on or off", "Find private info by itself: on or off", "Words to hide is hidden while Hide private info is off", "Turning it on with no words puts the cursor in the words box",
      "Scrambled: Words to hide")
def _(t):
    pane = Pane(t, "Capture")
    pane.read()
    true("the words are hidden", not pane.is_there("Words to hide", EDIT))
    true("finding is hidden", not pane.is_there("Find private info by itself", SWITCH))
    pane.flip("Hide private info", "HidePrivateInfo", True)
    wait_or_not(lambda: pane.see("Words to hide", EDIT).has("keyboard"), 3)
    write("secret*, Ünal")
    wait("the words are saved", lambda: saved(t, "PrivateInfoKeywords"))
    time.sleep(0.6)
    same("the words", plain(saved(t, "PrivateInfoKeywords")), "secret*, Ünal")
    true("they are not readable in the file", "secret" not in (data() / "settings.json").read_text(encoding="utf-8"))
    pane.flip("Find private info by itself", "FindPrivateInfo", True)
    t.app.restart()
    pane = Pane(t, "Capture")
    same("the words after a restart", pane.see("Words to hide", EDIT).value, "secret*, Ünal")
    # Now there are words, so the keyboard stays where it is.
    pane.flip("Hide private info", "HidePrivateInfo", False)
    # Two fast clicks have a check of their own.
    time.sleep(1)
    pane.flip("Hide private info", "HidePrivateInfo", True)
    time.sleep(0.3)
    true("the box does not take the keyboard", not any(part.name == "Words to hide" and part.has("keyboard") for part in pane.read()))
    time.sleep(1)
    pane.flip("Hide private info", "HidePrivateInfo", False)
    pane.read()
    true("the words are hidden again", not pane.is_there("Words to hide", EDIT))


# Text and files

TAGS = {
    "Year": "year", "Month": "month", "Day": "day", "Hour": "hour", "Minute": "min", "Second": "sec", "Milliseconds": "ms", "Foreground app": "process", "Date": "date", "Time": "time", "Date time": "datetime",
    "Width": "w", "Height": "h", "Aspect": "aspect", "Random": "rand",
}


@mine("the pattern for file names", "15 tag buttons: year, month, day", "A live example of the file name is shown below", "A clicked tag gets a \"-\" before it when needed", "Backspace or Delete removes a whole tag",
      "An empty pattern goes back to the default", "File name pattern: text, default {year}-{month}-{day}-{hour}-{min}-{sec}-{rand} (UI")
def _(t):
    usual = "{year}-{month}-{day}-{hour}-{min}-{sec}-{rand}"
    begin(t)
    pane = Pane(t, "Capture")
    box = pane.see("File name pattern", EDIT)
    same("what is there at first", box.value, usual)
    box.click()
    says = lambda text: any(part.name == text and part.is_shown for part in pane.all)
    keys("ctrl+a")
    write("shot")
    pane.see("Random", BUTTON)
    tag = lambda name: pane.visible(name, BUTTON).click()
    tag("Year")
    write("_")
    tag("Month")
    is_saved(t, "FileNameTemplate", "shot-{year}_{month}")
    keys("back")
    is_saved(t, "FileNameTemplate", "shot-{year}_")
    keys("ctrl+a")
    write("{w}x{h}")
    wait("the example", lambda: pane.read() and says("Preview: 1920x1080.png"))
    keys("home", "delete")
    is_saved(t, "FileNameTemplate", "x{h}")
    keys("ctrl+a", "delete")
    for name in TAGS:
        tag(name)
        time.sleep(0.05)
    is_saved(t, "FileNameTemplate", "-".join(f"{{{tag}}}" for tag in TAGS.values()))
    keys("ctrl+a", "delete")
    time.sleep(1)
    t.app.restart()
    pane = Pane(t, "Capture")
    same("an empty one after a restart", pane.see("File name pattern", EDIT).value, usual)
    pane.visible("File name pattern", EDIT).click()
    keys("ctrl+a")
    write("x1-{w}x{h}")
    # The window closes before the moment after which text is saved.
    keys("alt+f4")
    wait("the window is closed", lambda: not is_open(t))
    is_saved(t, "FileNameTemplate", "x1-{w}x{h}")
    t.page.to_front()
    t.app.capture()
    drag(300, 300, 500, 400)
    with Image.open(t.file()) as picture:
        same("the name", t.file().stem, f"x1-{picture.width}x{picture.height}")


@mine("another folder for captures", "Save folder is shown also when saving is off", settings={"SaveToFile": False})
def _(t):
    pane = Pane(t, "Capture")
    pane.see("Choose save folder", BUTTON)
    true("the folder is shown while saving is off", any(str(CAPTURES).lower() in part.name.lower() for part in pane.all if part.is_shown))
    folder = WORK / "captures" / "another é"
    folder.mkdir(parents=True, exist_ok=True)
    pane.visible("Choose save folder", BUTTON).click()
    wait("a window to choose a folder", lambda: any(window.kind == "#32770" for window in t.app.windows()))
    time.sleep(1)
    keys("esc")
    stays(t, "SaveDirectory", str(CAPTURES))
    pane.see("Choose save folder", BUTTON).click()
    choose_file(t, folder)
    is_saved(t, "SaveDirectory", str(folder))
    pane.see("Choose save folder", BUTTON)
    true("the new folder is shown", any(part.name == str(folder) for part in pane.all if part.is_shown))
    pane.flip("Save screenshots to file", "SaveToFile", True)
    pane.close()
    t.page.to_front()
    t.app.capture()
    drag(300, 300, 500, 400)
    same("where the capture is", t.file().parent, folder)


# Sound

def tone(path, seconds=0.3):
    with wave.open(str(path), "wb") as file:
        file.setparams((1, 2, 44100, 0, "NONE", ""))
        at = numpy.arange(int(44100 * seconds)) / 44100
        file.writeframes((numpy.sin(at * 2765) * 8000).astype("<i2").tobytes())
    return path


SOUND = "Choose custom capture sound file"
PACKS = [("Default", 0), ("Custom", 8), ("Soft", 1), ("Retro", 2), ("Shutter", 3), ("Chime", 4), ("Pop", 5), ("Click", 6), ("Arcade", 7)]


@mine("an own sound", "Sound pack: Default, Custom, Soft", "Choosing Custom without a file asks for one", "Cancelling that question keeps the old pack", "With Custom the file name is shown instead of the description", "\"Change file\" button shows only with Custom",
      "A file that can't play is refused with \"Sound not supported\"")
def _(t):
    pane = Pane(t, "General")
    pane.see("Sound pack", LIST)
    true("no button for a file", not pane.is_there(SOUND, BUTTON))
    true("the description", any(part.name == "Choose the sounds OddSnap plays." for part in pane.all))

    def custom():
        pane.see("Sound pack", LIST).click()
        time.sleep(0.4)
        keys("home", "down", "enter")

    custom()
    wait("a window to choose a file", lambda: any(window.kind == "#32770" for window in t.app.windows()), 10)
    time.sleep(1)
    keys("esc")
    time.sleep(0.6)
    same("the pack after cancelling", saved(t, "SoundPack") or 0, 0)
    pane.shows(pane.see("Sound pack", LIST), "Default")
    bad = WORK / "not a sound.wav"
    bad.write_text("nothing to hear")
    custom()
    choose_file(t, bad)
    t.app.message("Sound not supported")
    same("the pack after a bad file", saved(t, "SoundPack") or 0, 0)
    good = tone(WORK / "my sound é.wav")
    custom()
    choose_file(t, good)
    is_saved(t, "SoundPack", 8)
    same("the file", saved(t, "CustomCaptureSoundPath"), str(good))
    pane.see(SOUND, BUTTON)
    true("its name is shown", any(part.name == good.name for part in pane.all))
    true("the description is gone", not any(part.name == "Choose the sounds OddSnap plays." for part in pane.all))
    t.app.restart()
    pane = Pane(t, "General")
    pane.shows(pane.see("Sound pack", LIST), "Custom")
    pane.choose("Sound pack", "SoundPack", [("Soft", 1, 2)], "Custom", is_long=True)
    pane.see("Sound pack", LIST)
    true("the button is gone", not pane.is_there(SOUND, BUTTON))
    # The file is known now, so nobody asks.
    pane.choose("Sound pack", "SoundPack", [(label, value, n) for n, (label, value) in enumerate(PACKS)], "Soft")


@mine("every kind of file for a sound", "Own sound can be wav, mp3, m4a, wma, flac or aac")
def _(t):
    first = tone(WORK / "tone.wav")
    begin(t, {"SoundPack": 8, "CustomCaptureSoundPath": str(first)})
    pane = Pane(t, "General")
    for ending in ("mp3", "m4a", "wma", "flac", "aac", "wav"):
        file = WORK / f"tone in {ending}.{ending}"
        subprocess.run(["ffmpeg", "-y", "-v", "error", "-i", str(first), str(file)], check=True)
        pane.see(SOUND, BUTTON).click()
        choose_file(t, file)
        is_saved(t, "CustomCaptureSoundPath", str(file))


@mine("how loud", "Sound volume: slider 0 to 100, steps of 5, default 100", "A volume change is also saved when the window closes at once")
def _(t):
    begin(t)
    pane = Pane(t, "General")
    slider = lambda: pane.see("Sound volume", lambda part: part.number is not None)
    same("at first", slider().number, 100)
    left, top, right, bottom = slider().area
    click(right - 4, (top + bottom) // 2)
    keys("end", "left")
    is_saved(t, "SoundVolume", 95)
    keys("left", "left")
    is_saved(t, "SoundVolume", 85)
    keys("home", "left")
    is_saved(t, "SoundVolume", 0)
    seen = []

    def meanwhile():
        seen.append((saved(t, "SoundVolume"), slider().number))
        t.snap("the slider is held")

    pull(left + 9, (top + bottom) // 2, (left + right) // 2, (top + bottom) // 2, meanwhile)
    time.sleep(0.8)
    now = saved(t, "SoundVolume")
    true(f"half: {now} in the file, and while it was held (file, page) {seen}", 40 <= now <= 60)
    same("a step of 5", saved(t, "SoundVolume") % 5, 0)
    same("what it shows", slider().number, saved(t, "SoundVolume"))
    keys("end")
    is_saved(t, "SoundVolume", 100)
    keys("left", pause=0)
    keys("alt+f4", pause=0)
    wait("the window is closed", lambda: not is_open(t))
    is_saved(t, "SoundVolume", 95)


@mine("the volume while the slider moves", "Volume is saved and heard after the slider rests for 0.25 seconds")
def _(t):
    begin(t)
    pane = Pane(t, "General")
    slider = pane.see("Sound volume", lambda part: part.number is not None)
    left, top, right, bottom = slider.area
    click(right - 4, (top + bottom) // 2)
    keys("end")
    time.sleep(0.6)
    before, seen = saved(t, "SoundVolume"), []
    for _ in range(10):
        keys("left", pause=0)
        time.sleep(0.06)
        seen.append(saved(t, "SoundVolume"))
    same("in the file while it moves", set(seen), {before})
    same("what it shows then", pane.see("Sound volume", lambda part: part.number is not None).number, 50)
    is_saved(t, "SoundVolume", 50)


# The buttons of a preview

SPOTS = ["top-left", "top inner-left", "top inner-right", "top-right", "bottom-left", "bottom inner-left", "bottom inner-right", "bottom-right", "top center", "bottom center"]
# Label, name in the file, shown at first, its place.
BUTTONS_OF = [
    ("Close", "Close", True, 3), ("Keep open", "Pin", True, 0), ("Save", "Save", True, 7), ("Copy", "Copy", False, 5), ("Office export", "Office", False, 1), ("AI redirect", "AiRedirect", True, 4),
    ("Delete", "Delete", False, 2), ("Share", "Share", True, 6), ("Edit", "Edit", False, 9), ("Pin on top", "Float", True, 8),
]
EXTRA = ["Upload", "Show in folder", "Copy text", "Print", "Make smaller", "Save as PDF", "Copy file path"]
USUAL_LAYOUT = {key: value for _, name, shown, slot in BUTTONS_OF for key, value in ((f"Show{name}", shown), (f"{name}Slot", slot))} | {"Extra": {}}


def spot_at(corner, slot):
    """The middle of a place in the small preview of 320 x 180."""
    xs = {"left": 24, "inner-left": 64, "center": 160, "inner-right": 256, "right": 296}
    side, _, where = SPOTS[slot].replace("top-", "top ").replace("bottom-", "bottom ").partition(" ")
    return corner[0] + xs[where], corner[1] + (24 if side == "top" else 156)


class Layout:
    def __init__(self, t, large=True):
        self.pane = Pane(t, "Previews", large)
        self.t = t
        self.read()

    def read(self):
        """Brings the small preview and the list below it into view."""
        for _ in range(8):
            self.pane.read()
            buttons = [part for part in self.pane.all if part.name.endswith(" button") and part.is_shown and part.right - part.left == 32]
            if self.pane.visible("Reset layout", BUTTON) and buttons and max(part.bottom for part in buttons) < self.pane.area[3] - 120:
                return
            self.pane.scroll(-3)
        raise Fail("the buttons of the preview are not on the page")

    def button(self, label):
        self.read()
        return next((part for part in self.pane.all if part.name == f"{label} button" and part.is_shown), None)

    def spots(self):
        self.pane.read()
        return {part.name[:-5]: part for part in self.pane.all if part.name.endswith(" spot") and part.is_shown}

    def unused(self):
        return [part.name.split(",")[0] for part in self.pane.all if part.name.endswith(", not on the preview")]

    def press_unused(self, label):
        self.pane.see(f"{label}, not on the preview", BUTTON).click()
        time.sleep(0.3)

    def is_saved(self, **wanted):
        for key, value in wanted.items():
            is_saved(self.t, f"ToastButtons.{key}", value)

    def corner(self):
        keep = self.button("Keep open")
        return keep.left - 8, keep.top - 8


@mine("the buttons of a preview at first", "Close: on, top right by default", "Keep open: on, top left by default", "Save: on, bottom right by default", "Copy: off by default, place bottom inner left",
      "Office export: off by default, place top inner left", "AI redirect: on, bottom left by default", "Delete: off by default, place top inner right", "Share: on, bottom inner right by default",
      "Edit: off by default, place bottom center", "Pin on top: on, top center by default", "Seven more buttons, all off by default", "Unused buttons wait in a \"More buttons\" shelf", "The shelf lists every button that is off",
      "A picture of a preview shows where each button sits", "A picture of the preview shows every button in its spot", "There are 10 places: 5 at the top and 5 at the bottom", "Free spots only show while a button is being moved")
def _(t):
    begin(t)
    layout = Layout(t)
    corner = layout.corner()
    for label, _, shown, slot in BUTTONS_OF:
        part = next((part for part in layout.pane.all if part.name == f"{label} button" and part.is_shown), None)
        same(f"{label} is there", bool(part), shown)
        if shown:
            wanted = spot_at(corner, slot)
            true(f"{label} is at {part.middle}, not {wanted}", abs(part.middle[0] - wanted[0]) <= 2 and abs(part.middle[1] - wanted[1]) <= 2)
    same("the buttons that are off", sorted(layout.unused()), sorted([label for label, _, shown, _ in BUTTONS_OF if not shown] + EXTRA))
    same("free places before", layout.spots(), {})
    layout.button("Close").click()
    time.sleep(0.4)
    spots = layout.spots()
    taken = {SPOTS[slot] for _, _, shown, slot in BUTTONS_OF if shown}
    same("free places while one is moved", sorted(spots), sorted(set(SPOTS) - taken))
    for name, part in spots.items():
        wanted = spot_at(corner, SPOTS.index(name))
        true(f"{name} is at {part.middle}, not {wanted}", abs(part.middle[0] - wanted[0]) <= 3 and abs(part.middle[1] - wanted[1]) <= 3)
    # The same button again lets it go. Then another setting, so that everything is in the file.
    layout.button("Close").click()
    wait("no free places after that", lambda: not layout.spots(), 4)
    layout.pane.flip("Auto-pin screenshot previews", "AutoPinPreviews", True)
    same("the layout in the file", saved(t, "ToastButtons"), USUAL_LAYOUT)


@mine("a button of a preview is picked up and let go many times", "Free spots only show while a button is being moved")
def _(t):
    begin(t)
    layout, wrong = Layout(t), []
    for n in range(12):
        for wanted in (True, False):
            # Also when the words over the button are just about to come, or are there.
            time.sleep(n * 0.12)
            layout.button("Close").click()
            if not wait_or_not(lambda: bool(layout.spots()) == wanted, 4):
                wrong.append((n, wanted))
                # So that the next turn begins as it should.
                keys("esc")
                time.sleep(0.5)
    true(f"turns that did nothing: {wrong}", not wrong)


@mine("moving the buttons of a preview", "Clicking a button and then a place also moves it", "A click picks a button up, and a click on a spot puts it there", "Dropping a button on another one makes them trade places",
      "Dropping on the shelf takes the button off", "Dropping a button on the shelf takes it off the preview", "A button from the shelf that lands on a taken spot moves the other to a free spot",
      "Drag a button to another place", "Dropping on another button swaps the two", "Reset layout puts all buttons back without asking", "A reset button brings back the standard layout")
def _(t):
    begin(t)
    layout = Layout(t)
    corner = layout.corner()
    layout.button("Close").click()
    time.sleep(0.4)
    layout.spots()["top inner-left"].click()
    layout.is_saved(CloseSlot=1, ShowClose=True)
    now = layout.button("Close")
    true("it is there on the page", abs(now.middle[0] - spot_at(corner, 1)[0]) <= 2)
    layout.button("Save").click()
    time.sleep(0.4)
    layout.button("Share").click()
    layout.is_saved(SaveSlot=6, ShareSlot=7)
    layout.button("AI redirect").click()
    time.sleep(0.4)
    layout.pane.see("Drop to take it off", BUTTON).click()
    layout.is_saved(ShowAiRedirect=False)
    layout.read()
    true("it waits below", "AI redirect" in layout.unused())
    # From the list below onto a place that is taken.
    layout.press_unused("Print")
    layout.button("Close").click()
    wait("Print is where Close was", lambda: (saved(t, "ToastButtons.Extra") or {}).get("Print") == 1)
    close = saved(t, "ToastButtons.CloseSlot")
    others = {saved(t, f"ToastButtons.{name}Slot") for name in ("Pin", "Save", "Share", "Float")} | {1}
    true(f"Close went to a free place, {close}", saved(t, "ToastButtons.ShowClose") and close not in others)
    # With the mouse held down.
    share = layout.button("Share").middle
    corner = layout.corner()
    pull(*share, *spot_at(corner, 9), lambda: t.snap("Share is held over a free place"))
    layout.is_saved(ShareSlot=9, ShowShare=True)
    pull(*layout.button("Share").middle, *layout.button("Save").middle)
    layout.is_saved(ShareSlot=6, SaveSlot=9)
    share = layout.button("Share").middle
    shelf = next(part for part in layout.pane.all if part.name.endswith(", not on the preview") and part.is_shown)
    pull(*share, *shelf.middle)
    layout.is_saved(ShowShare=False)
    t.app.restart()
    layout = Layout(t)
    same("Share after a restart", layout.button("Share"), None)
    layout.pane.visible("Reset layout", BUTTON).click()
    wait("the layout is as at first", lambda: saved(t, "ToastButtons") == USUAL_LAYOUT)
    true("Share is back", layout.button("Share"))


@mine("moving a button of a preview with the keys", "Enter or Space picks up and places a button by keyboard", "Enter or Space does the same with the keyboard")
def _(t):
    begin(t)
    layout = Layout(t)
    for slot, key in ((9, "enter"), (1, "space")):
        # Two clicks pick it up and let it go, and the keyboard stays on it.
        layout.button("Close").click()
        time.sleep(0.4)
        layout.button("Close").click()
        time.sleep(0.4)
        same("free places", layout.spots(), {})
        keys(key)
        time.sleep(0.4)
        name = SPOTS[slot]
        true("the key picks it up", name in layout.spots())
        for _ in range(24):
            if any(part.name == f"{name} spot" and part.has("keyboard") for part in layout.pane.read()):
                break
            keys("tab" if slot == 9 else "shift+tab")
        else:
            raise Fail(f"Tab never comes to {name}")
        keys(key)
        layout.is_saved(CloseSlot=slot)


@mine("a preview without room for another button", "If there is no free spot, the other button is hidden")
def _(t):
    begin(t, {"ToastButtons": USUAL_LAYOUT | {f"Show{name}": True for _, name, _, _ in BUTTONS_OF}})
    layout = Layout(t)
    same("what waits below", sorted(layout.unused()), sorted(EXTRA))
    layout.press_unused("Upload")
    layout.button("Close").click()
    layout.is_saved(ShowClose=False, Extra={"Upload": 3})
    layout.read()
    true("Close waits below now", "Close" in layout.unused())


@mine("an open preview changes with its buttons", "Open previews change while you edit", settings={"AutoPinPreviews": True})
def _(t):
    t.app.capture()
    drag(300, 300, 700, 560)
    t.app.preview()
    find = lambda name: next((part for part in t.app.parts("OddSnap") if part.name == name and part.is_shown), None)
    true("Share is on it", find("Share"))
    move(300, 200)
    layout = Layout(t, large=False)
    layout.button("Share").click()
    time.sleep(0.3)
    layout.pane.see("Drop to take it off", BUTTON).click()
    layout.is_saved(ShowShare=False)
    true("the preview is still there", find("Toast preview image"))
    wait("Share is gone from the open one", lambda: not find("Share"))
    true("the preview is there after it", find("Toast preview image"))


# The tools

TOOLS = {
    "select": "Select", "rect": "Rectangle select", "center": "Center select", "free": "Freeform select", "_fullscreen": "Fullscreen capture", "_activeWindow": "Active window", "_scrollCapture": "Scroll capture",
    "_record": "Record", "ocr": "OCR", "picker": "Color picker", "scan": "QR/Barcode", "sticker": "Sticker", "arrow": "Arrow", "curvedArrow": "Curved arrow", "line": "Line", "rectShape": "Rectangle", "circleShape": "Circle",
    "draw": "Draw", "text": "Text", "step": "Step number", "emoji": "Emoji", "highlight": "Highlight", "blackout": "Black out", "blur": "Blur", "spotlight": "Spotlight", "magnifier": "Magnifier", "eraser": "Eraser",
    "cutout": "Cut out", "ruler": "Ruler",
}
PINNED = ["select", "rect", "free", "_scrollCapture", "_record", "ocr", "picker", "scan", "sticker", "arrow", "rectShape", "text", "blackout"]
MORE = [tool for tool in TOOLS if tool not in PINNED]
OTHER = {"_copyOnly": "Copy without saving", "_recordGif": "Record GIF", "_lastRegion": "Last captured region", "_pinLast": "Pin last capture on top", "_recent": "Recent captures", "_toolbar": "Show/hide toolbar"}
SHORTCUT = "Keyboard shortcuts: "


class Rows:
    """The three lists of the page with the tools."""

    def __init__(self, t):
        self.t, self.pane = t, Pane(t, "Tools")

    def lists(self):
        """The names in each list, also of those that are scrolled away."""
        self.pane.read()
        found, now = {"Toolbar": [], "More menu": [], "Other shortcuts": []}, None
        for part in self.pane.all:
            if TEXT(part) and part.name in found:
                now = part.name
            elif part.name.startswith(SHORTCUT) and now:
                found[now].append(part.name[len(SHORTCUT):])
        return [found[name] for name in ("Toolbar", "More menu", "Other shortcuts")]

    def are(self, pinned, more):
        wanted = [[TOOLS[tool] for tool in tools] for tools in (pinned, more)]
        wait("the lists on the page", lambda: self.lists()[:2] == wanted, 4)

    def saved(self, pinned, more):
        for key, wanted in (("ToolbarPinnedToolIds", pinned), ("ToolbarToolOrderIds", pinned + more)):
            is_saved(self.t, key, wanted)

    def row(self, tool):
        """The middle of its name."""
        keys_of_it = self.pane.see(SHORTCUT + tool)
        title = next(part for part in self.pane.all if TEXT(part) and part.name == tool and part.is_shown and part.top < keys_of_it.middle[1] < part.bottom + 6 and part.left < keys_of_it.left)
        return title

    def menu(self, tool, how="button"):
        """Opens the menu of a row, and gives its rows."""
        if how == "button":
            self.pane.see(f"More options: {tool}").click()
        else:
            self.row(tool).click("right")
        find = lambda: [part for part in self.t.app.parts() if part.kind == "menu item" and part.is_shown and part.name != "System"]
        wait("the menu of the row", find)
        # It slides to its place, and takes no click on the way.
        time.sleep(0.4)
        items = find()
        return {part.name.split("\t")[0]: part for part in items}

    def keys_of(self, tool):
        return self.pane.inner(self.pane.see(SHORTCUT + tool))


@mine("the tools and their keys at first", "Section 2, \"More menu\"", "Section 3, \"Other shortcuts\"", "Other shortcuts are: Copy without saving", "Tools on the page: 25 tools plus", "Default order is Select, ways to capture",
      "Tools without a switch: the capture actions and other shortcuts", "Other capture shortcuts are empty by default", "Keys while capturing: 1 Select", "Keys while capturing: 0 Ruler",
      "Cut out, Black out and Spotlight have no default key")
def _(t):
    begin(t)
    rows = Rows(t)
    same("the lists", rows.lists(), [[TOOLS[tool] for tool in PINNED], [TOOLS[tool] for tool in MORE], list(OTHER.values())])
    with_switch = sorted(part.name.split(": ")[1] for part in rows.pane.all if part.name.startswith("Enable tool: "))
    same("those with a switch", with_switch, sorted(name for tool, name in TOOLS.items() if tool[0] != "_"))
    wanted = dict.fromkeys([*TOOLS.values(), *OTHER.values()], "Add shortcut")
    wanted |= {TOOLS[tool]: key for tool, key in zip(("select", "arrow", "curvedArrow", "text", "highlight", "blur", "step", "draw", "line", "ruler", "magnifier", "rectShape", "circleShape", "emoji", "eraser"), "1234567890-=[]\\")}
    wanted |= {"Rectangle select": "Alt+Shift+S", "OCR": "Alt+Shift+T", "Color picker": "Alt+Shift+C", "Record": "Alt+Shift+R"}

    def compare():
        for name in list(wanted):
            part = rows.pane.visible(SHORTCUT + name)
            if part:
                true(f"{name} shows {wanted[name]}, not {rows.pane.inner(part)}", wanted[name] in rows.pane.inner(part))
                switch = rows.pane.visible(f"Enable tool: {name}", SWITCH)
                true(f"{name} is on", not switch or switch.has("on"))
                del wanted[name]
        return not wanted
    true(f"{list(wanted)} are on the page", rows.pane.look(compare))


@mine("moving tools with the keys and the menu", "Alt+Up and Alt+Down move a row", "Row menu: Move up and Move down, off at the ends", "Row menu: Move to More menu, or Pin to toolbar", "Right-click on a row opens the same menu",
      "Select is always on the toolbar and always first")
def _(t):
    begin(t)
    rows = Rows(t)
    pinned, more = list(PINNED), list(MORE)
    items = rows.menu("Arrow")
    keys("esc")
    time.sleep(0.3)
    keys("alt+down")
    pinned[9:11] = ["rectShape", "arrow"]
    rows.saved(pinned, more)
    keys("alt+up", "alt+up")
    pinned[8:11] = ["arrow", "sticker", "rectShape"]
    rows.saved(pinned, more)
    rows.are(pinned, more)
    # As fast as they come, every one counts.
    for key, to in (("alt+up", 3), ("alt+down", 8)):
        keys(*[key] * 5, pause=0)
        pinned.remove("arrow")
        pinned.insert(to, "arrow")
        rows.saved(pinned, more)
    for how in ("button", "right"):
        items = rows.menu("Select", how)
        true("Move up is off at the start", items["Move up"].has("disabled"))
        keys("esc")
        time.sleep(0.3)
    items = rows.menu(TOOLS[more[-1]])
    true("Move down is off at the end", items["Move down"].has("disabled"))
    true("Move up is not", not items["Move up"].has("disabled"))
    items["Move up"].click()
    more[-2:] = [more[-1], more[-2]]
    rows.saved(pinned, more)
    rows.menu("Arrow", "right")["Move to More menu"].click()
    pinned.remove("arrow")
    more.append("arrow")
    rows.saved(pinned, more)
    rows.are(pinned, more)
    rows.menu("Blur")["Pin to toolbar"].click()
    more.remove("blur")
    pinned.append("blur")
    rows.saved(pinned, more)
    t.app.restart()
    rows = Rows(t)
    rows.are(pinned, more)
    # Nothing gets in front of Select, and it does not go away.
    rows.menu("Rectangle select")["Move up"].click()
    time.sleep(0.6)
    # A row that is gray leaves the menu open.
    keys("esc")
    time.sleep(0.3)
    same("the first tool", rows.lists()[0][0], "Select")
    rows.menu("Select")["Move to More menu"].click()
    time.sleep(0.6)
    keys("esc")
    time.sleep(0.3)
    same("the first tool after moving it away", rows.lists()[0][0], "Select")
    t.app.capture()
    parts = [part for part in t.app.parts("OddSnap") if part.is_shown]
    true("Blur is on the bar", any(part.name.split(" (")[0] == "Blur" for part in parts))
    true("Arrow is not", not any(part.name.split(" (")[0] == "Arrow" for part in parts))


@mine("dragging tools", "Drag rows to reorder, also between toolbar and More menu", "Esc during a drag puts everything back", "The drag handle only shows on the row under the mouse")
def _(t):
    begin(t)
    rows = Rows(t)
    text, sticker = rows.row("Text"), rows.row("Sticker")

    def handle_of(part):
        return screen((part.left - 57, part.top - 2, part.left - 37, part.bottom + 2))

    steps = lambda picture: int(pixels(picture).max() - pixels(picture).min())
    hover(*sticker.middle)
    found = steps(handle_of(text)), steps(handle_of(sticker))
    true(f"no handle on another row ({found[0]})", found[0] < 12)
    true(f"a handle on this one ({found[1]}), the pointer is at {win32gui.GetCursorPos()}, there is a mouse: {user32.GetSystemMetrics(19)}, and that is {win32gui.GetClassName(win32gui.WindowFromPoint(sticker.middle))}", found[1] > 25)
    x = text.left + 6
    drag(x, text.middle[1], x, sticker.middle[1], release=False, steps=20)
    keys("esc")
    mouse_up()
    time.sleep(0.6)
    same("the order in the file", saved(t, "ToolbarToolOrderIds"), None)
    rows.are(PINNED, MORE)
    drag(x, text.middle[1], x, sticker.middle[1] - 8, steps=20)
    wait("the order in the file", lambda: saved(t, "ToolbarToolOrderIds"))
    pinned = [tool for tool in PINNED if tool != "text"]
    pinned.insert(pinned.index("sticker"), "text")
    rows.saved(pinned, MORE)
    rows.are(pinned, MORE)
    # The last one of the toolbar goes into the list below.
    last, below = rows.row("Black out"), rows.pane.visible(SHORTCUT + "Fullscreen capture")
    true("both lists are visible", below)
    drag(last.left + 6, last.middle[1], last.left + 6, below.middle[1] + 6, steps=25)
    wait("it left the toolbar", lambda: "blackout" not in saved(t, "ToolbarPinnedToolIds"))
    time.sleep(0.4)
    order = saved(t, "ToolbarToolOrderIds")
    more = order[len(pinned) - 1:]
    true(f"it is near the start of {more}", "blackout" in more[:3])
    same("no tool got lost", sorted(order), sorted(TOOLS))


@mine("turning tools off", "A switched-off tool has a grayer name", "Turning off the last capture tool is refused", "A switched-off drawing tool loses its default key")
def _(t):
    begin(t)
    rows = Rows(t)

    def strength(name):
        rows.pane.rest()
        time.sleep(0.4)
        found = pixels(screen(rows.row(name).area))
        return int(abs(found - found[0, 0]).max())

    before = strength("Arrow")
    rows.pane.see("Enable tool: Arrow", SWITCH).click()
    wait("the list in the file", lambda: isinstance(saved(t, "EnabledTools"), list))
    same("all the others are on", sorted(saved(t, "EnabledTools")), sorted(tool for tool in TOOLS if tool[0] != "_" and tool != "arrow"))
    after = strength("Arrow")
    true(f"the name is grayer: {before} before, {after} now", after < before * 0.85)
    true("its key is gone", "Add shortcut" in rows.keys_of("Arrow"))
    t.app.restart()
    rows = Rows(t)
    same("Arrow after a restart", rows.pane.see("Enable tool: Arrow", SWITCH).has("on"), False)
    rows.pane.see("Enable tool: Arrow", SWITCH).click()
    wait("Arrow is on again", lambda: saved(t, "EnabledTools") is None or "arrow" in saved(t, "EnabledTools"))
    begin(t, {"EnabledTools": ["rect", "arrow"], "CutOutToolIntroduced": True, "BlackoutToolIntroduced": True, "SpotlightToolIntroduced": True})
    rows = Rows(t)
    same("Rectangle select is on", rows.pane.see("Enable tool: Rectangle select", SWITCH).has("on"), True)
    rows.pane.visible("Enable tool: Rectangle select", SWITCH).click()
    text = t.app.message("Tool required")
    true(f"what the message says: {text!r}", "Keep at least one capture tool enabled." in text)
    true("it is still in the file", "rect" in saved(t, "EnabledTools"))
    same("the switch is on again", rows.pane.see("Enable tool: Rectangle select", SWITCH).has("on"), True)


@mine("the toolbar as at first", "Reset toolbar layout brings back default order and places without asking", "Reset toolbar layout does not touch shortcuts or switches")
def _(t):
    keep = {"EnabledTools": ["rect", "free", "arrow", "text"], "ToolHotkeys": {"arrow": [0, 0x47]}, "CutOutToolIntroduced": True, "BlackoutToolIntroduced": True, "SpotlightToolIntroduced": True}
    begin(t, keep | {"ToolbarPinnedToolIds": ["select", "ruler"], "ToolbarToolOrderIds": ["ruler", "text", "select"]})
    rows = Rows(t)
    same("the toolbar before", rows.lists()[0], ["Select", "Ruler"])
    rows.pane.see("Reset toolbar layout", BUTTON).click()
    rows.are(PINNED, MORE)
    true("nothing of the old layout is in the file", saved(t, "ToolbarPinnedToolIds") in (None, PINNED))
    for key, value in keep.items():
        same(key, saved(t, key), value)


# Shortcuts

class Keys(Rows):
    def press(self, tool, *what):
        """Clicks the shortcut of a tool and presses keys."""
        self.pane.see(SHORTCUT + tool).click()
        time.sleep(0.4)
        keys(*what)
        time.sleep(0.3)


FULL = "Fullscreen capture"


@mine("choosing a shortcut", "A clicked box shows \"Press keys...\"", "Tab moves on and is never recorded", "System-wide shortcuts need Ctrl, Alt, Shift or Win", "Row menu: Add or Change shortcut")
def _(t):
    begin(t)
    rows = Keys(t)
    rows.pane.see(SHORTCUT + "Center select").click()
    time.sleep(0.3)
    rows.pane.read()
    true("the box waits", "Press keys..." in rows.pane.inner(rows.pane.visible(SHORTCUT + "Center select")))
    keys("tab")
    time.sleep(0.3)
    rows.pane.read()
    true("the box is as before", "Add shortcut" in rows.pane.inner(rows.pane.visible(SHORTCUT + "Center select")))
    true("the keyboard is on the switch", rows.pane.visible("Enable tool: Center select", SWITCH).has("keyboard"))
    same("nothing was saved", saved(t, "CenterHotkeyKey") or 0, 0)
    rows.press(FULL, "q")
    text = t.app.message("Hotkey needs a modifier")
    true(f"what it says: {text!r}", "Ctrl, Alt, Shift, or Win" in text)
    same("a letter alone was not saved", saved(t, "FullscreenHotkeyKey") or 0, 0)
    rows.press(FULL, "ctrl+alt+q")
    is_saved(t, "FullscreenHotkeyKey", 0x51)
    same("Ctrl and Alt", saved(t, "FullscreenHotkeyModifiers"), 3)
    true("the box shows it", "Ctrl+Alt+Q" in rows.keys_of(FULL))
    # It works at once.
    user32.ShowWindow(rows.pane.handle, 6)
    t.page.to_front()
    keys("ctrl+alt+q")
    same("the size of what it took", t.picture().size, monitor())
    t.app.restart()
    rows = Keys(t)
    true("the box after a restart", "Ctrl+Alt+Q" in rows.keys_of(FULL))
    for tool, name, other in (("Active window", "Add shortcut", "Change shortcut"), (FULL, "Change shortcut", "Add shortcut")):
        items = rows.menu(tool)
        true(f"{name} in {list(items)}", name in items and other not in items)
        items[name].click()
        time.sleep(0.5)
        rows.pane.read()
        true("the box waits", "Press keys..." in rows.pane.inner(rows.pane.visible(SHORTCUT + tool)))
        keys("esc")
    rows.menu("Active window")["Add shortcut"].click()
    time.sleep(0.5)
    keys("ctrl+shift+f9")
    is_saved(t, "ActiveWindowHotkeyKey", 0x78)
    same("Ctrl and Shift", saved(t, "ActiveWindowHotkeyModifiers"), 6)


@mine("keys that work alone", "Print Screen, Scroll Lock, Pause and F1 to F24 work alone")
def _(t):
    begin(t)
    rows = Keys(t)
    for key, code in (("scroll", 0x91), ("pause", 0x13), ("print", 0x2C)):
        rows.pane.see(SHORTCUT + FULL).click()
        time.sleep(0.4)
        waits = rows.keys_of(FULL)
        true(f"the box waits for {key}: {waits}", "Press keys..." in waits)
        # Windows opens its own program when Print Screen goes down, and only tells others when it is let go.
        key_up(key) if key == "print" else keys(key)
        time.sleep(0.3)
        is_saved(t, "FullscreenHotkeyKey", code)
        same("with nothing else", saved(t, "FullscreenHotkeyModifiers"), 0)
    for button, code in (("Cancel", 0x2C), ("Use hotkey", 0x77), ("Use hotkey", 0x87)):
        rows.press(FULL, "f8" if code != 0x87 else "f24")
        wait("the question", lambda: any(part.name == "Use a function key by itself?" for part in t.app.parts()))
        t.app.press(button)
        is_saved(t, "FullscreenHotkeyKey", code)
        time.sleep(0.4)
    user32.ShowWindow(rows.pane.handle, 6)
    t.page.to_front()
    keys("f24")
    same("the size of what it took", t.picture().size, monitor())


@mine("a shortcut that is taken", "A shortcut already in use asks whether to replace it", "Replacing clears the shortcut of the other tool")
def _(t):
    begin(t)
    rows = Keys(t)
    says = lambda: "\n".join(part.name for part in t.app.parts())
    rows.press(FULL, "alt+shift+c")
    wait("the question", lambda: "Alt+Shift+C is already used by \"Color picker\"." in says() and "Replace it?" in says())
    t.app.press("Cancel")
    time.sleep(0.8)
    same("after Cancel", [saved(t, "FullscreenHotkeyKey") or 0, saved(t, "PickerHotkeyKey") in (None, 0x43)], [0, True])
    rows.press(FULL, "alt+shift+c")
    wait("the question again", lambda: "already used" in says())
    keys("esc")
    time.sleep(0.8)
    same("after Esc", saved(t, "FullscreenHotkeyKey") or 0, 0)
    rows.press(FULL, "alt+shift+c")
    wait("the question once more", lambda: "already used" in says())
    t.app.press("Replace")
    is_saved(t, "FullscreenHotkeyKey", 0x43)
    same("the other one", saved(t, "PickerHotkeyKey"), 0)
    true("the box of the other one", "Add shortcut" in rows.keys_of("Color picker"))
    user32.ShowWindow(rows.pane.handle, 6)
    t.page.to_front()
    keys("alt+shift+c")
    same("the size of what it took", t.picture().size, monitor())
    same("no capture screen for a color", t.app.overlay(), None)


@mine("one letter for a drawing tool", "Drawing tool shortcuts may be a single key")
def _(t):
    begin(t)
    rows = Keys(t)
    rows.press("Blur", "g")
    is_saved(t, "ToolHotkeys.blur", [0, 0x47])
    true("the box shows it", "G" in rows.keys_of("Blur"))
    user32.ShowWindow(rows.pane.handle, 6)
    t.page.to_front()
    began = time.time()
    keys("g")
    time.sleep(0.6)
    true("outside of a capture the page gets the key", any(event["key"] == "g" for event in t.page.heard(began, "key")))
    same("the capture screen", t.app.overlay(), None)
    t.app.capture()
    keys("g")
    time.sleep(0.4)
    drag(500, 400, 700, 560)
    time.sleep(0.4)
    # On the page every row has another green. Blurring makes blocks of about 14 rows that are the same.
    green = pixels(screen((520, 420, 680, 540)))[..., 1]
    same_below = float((green[1:] == green[:-1]).mean())
    true(f"the letter took the tool for blurring: {same_below:.2f} is the same as the row below", same_below > 0.8)
    keys("esc", "esc")


@mine("a shortcut that Windows keeps for itself", "Shortcuts Windows keeps for itself, like Win+Shift+S, can be recorded")
def _(t):
    begin(t)
    rows = Keys(t)
    rows.press(FULL, "win+shift+s")
    is_saved(t, "FullscreenHotkeyKey", 0x53)
    same("Win and Shift", saved(t, "FullscreenHotkeyModifiers"), 12)
    true("the box shows it", "Win+Shift+S" in rows.keys_of(FULL))


@mine("the shortcut for AI", "If the shortcut is in use elsewhere, it asks before taking it over", "AI Redirect hotkey: default empty, with a clear button", "AI Redirect hotkey follows the same rules as other shortcuts", "A key already used by a capture tool asks before replacing")
def _(t):
    begin(t)
    pane = Pane(t, "Uploads")
    fold = pane.see("Capture straight into an AI tool with a shortcut")
    fold.click()
    time.sleep(0.6)
    box = lambda: pane.see("AI Redirect hotkey", BUTTON)
    true("it is empty", "Add shortcut" in pane.inner(box()))

    def press(*what):
        box().click()
        time.sleep(0.4)
        keys(*what)
        time.sleep(0.5)

    press("g")
    same("a letter alone", saved(t, "AiRedirectHotkeyKey") or 0, 0)
    press("ctrl+alt+g")
    is_saved(t, "AiRedirectHotkeyKey", 0x47)
    same("Ctrl and Alt", saved(t, "AiRedirectHotkeyModifiers"), 3)
    press("alt+shift+s")
    wait("the question", lambda: any("already used by \"Rectangle select\"" in part.name for part in t.app.parts()))
    t.app.press("Cancel")
    time.sleep(0.5)
    same("after Cancel", saved(t, "AiRedirectHotkeyKey"), 0x47)
    press("alt+shift+s")
    t.app.press("Replace")
    is_saved(t, "AiRedirectHotkeyKey", 0x53)
    same("the one of Rectangle select", saved(t, "HotkeyKey"), 0)
    box()
    pane.visible("Clear shortcut", BUTTON).click()
    is_saved(t, "AiRedirectHotkeyKey", 0)
    true("it is empty again", "Add shortcut" in pane.inner(box()))
    true("the button to clear it is gone", not pane.visible("Clear shortcut", BUTTON))
