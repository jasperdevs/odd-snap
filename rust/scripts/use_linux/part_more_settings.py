"""The rest of the window with the settings: every switch and list, its search, shortcuts, tools, buttons of previews, services
for uploads, export, import and reset, light and dark, sizes.

Most of it is written once, in `use/part_settings.py` and `use/part_settings2.py`. What is another thing with GTK is here: how the
window is read, dialogs, menus, and what a scrambled value says.
"""
import base64
import types
import wave

import base
from base import *

PAGE_NAMES = ["General", "Previews", "Tools", "Capture", "Recording", "OCR", "Stickers", "History", "Uploads", "About"]


def lend(part, names, **other):
    """`borrow`, and everything is as before: `run.py` finds the parts of this folder by the same names, and the file for
    Windows puts its own mouse and keys in `base`."""
    files = {name: file for name, file in sys.modules.items() if name.startswith("part_")}
    ours = {name: getattr(base, name) for name in ("move", "KEYS")}
    own_keys = dict(base.KEYS)
    import ctypes
    import ctypes.wintypes
    for name, value in (("ctypes", ctypes), ("wintypes", ctypes.wintypes), ("work_area", lambda: (0, 0, W, H))):
        setattr(base, name, value)
    if "with_part" in other:
        sys.modules["part_settings"] = other.pop("with_part")
        # For a check that is in `part_more_uploads.py` here.
        sys.modules["part_uploads"] = types.SimpleNamespace(web=None)
    try:
        return borrow(part, names, **other)
    finally:
        for name in [name for name in sys.modules if name.startswith("part_")]:
            del sys.modules[name]
        sys.modules.update(files)
        for name in ("ctypes", "wintypes", "work_area"):
            delattr(base, name)
        base.move = ours["move"]
        ours["KEYS"].clear()
        ours["KEYS"].update(own_keys)
        base.KEYS = ours["KEYS"]


def change(name, new=None, words=None):
    """Another name for a check that was borrowed, and other words where Linux says something else."""
    one = next(one for one in CHECKS if one.name == name)

    def again(code):
        what = lambda part: again(part) if isinstance(part, types.CodeType) else words.get(part, part) if isinstance(part, str) else part
        return code.replace(co_consts=tuple(what(part) for part in code.co_consts))

    if words:
        act = one.act
        one.act = types.FunctionType(again(act.__code__), act.__globals__, act.__name__, act.__defaults__, act.__closure__)
    one.name = new or name


# The window, as those checks read it

SWITCH = lambda part: part.kind in ("switch", "check box")
LIST = lambda part: part.kind == "combo box"
BUTTON = lambda part: part.kind in ("button", "toggle button")
EDIT = lambda part: part.kind in ("text box", "entry", "text", "search box", "password text", "spin button")
TEXT = lambda part: part.kind in ("label", "heading")
ANY = lambda part: not TEXT(part) and part.kind not in ("image", "group", "tool tip")

# A list that is a whole row has the title of the row, and one beside other controls says what is chosen. On Windows each has
# the name that is given to it.
ROWS = {
    "Format": ["Recording format"], "Resolution": ["Recording resolution"], "FPS": ["Recording FPS"], "Tray icon left click": ["Tray icon left click action"], "Run on": ["Sticker execution mode"],
    "CPU model": ["Sticker CPU model"], "GPU model": ["Sticker GPU model"], "Show keys": ["Which keys to show"], "Amount to cut": ["Cut from the start", "Cut from the end"],
    "Camera placement": ["Camera position", "Camera size"], "Record microphone": ["Microphone input device"], "Record desktop audio": ["Desktop audio output device"], "Show camera in recordings": ["Camera"],
}
SWITCHES = {"Copy text right away": "Auto-copy OCR text"}
SHORTCUT = "Keyboard shortcuts: "


class Seen(Part):
    # What is written on a button. Its name can be another one.
    letters = ""

    @property
    def number(self):
        return self.get("Value", "CurrentValue")

    @property
    def value(self):
        number = self.number if self.kind == "spin button" else None
        return self.text if number is None else str(int(number))


def named(parts):
    """With the names that the same controls have on Windows."""
    row, lists, button = None, 0, None
    for n, part in enumerate(parts):
        if isinstance(part, MenuRow):
            part.first = part.name
            continue
        part.__class__ = Seen
        part.first = part.name
        if button is not None and part.depth > button.depth:
            if TEXT(part) and part.name:
                button.letters = part.name
        else:
            button = part if BUTTON(part) else None
        if part.kind == "list item":
            row, lists = part, 0
            continue
        inside = row is not None and part.depth > row.depth
        if not inside:
            row = None
        title = row.first if row else ""
        if part.kind == "combo box":
            if not inside:
                part.name = ROWS.get(part.name, [part.name])[0]
            else:
                part.name = [*ROWS.get(title, [title]), part.name][lists]
                lists += 1
        elif not inside:
            continue
        elif SWITCH(part):
            part.name = SWITCHES.get(title, part.name)
        elif part.kind == "button":
            if title == "AI Redirect hotkey" and part.name != "Clear shortcut":
                part.name = title
            elif part.name.startswith("More options: "):
                # The button before it, which says only its keys.
                tool = part.name.split(": ", 1)[1]
                before = next((one for one in reversed(parts[:n]) if one.kind in ("button", "list item")), None)
                if before is not None and before.kind == "button" and not before.name.startswith("More options: "):
                    before.name = SHORTCUT + tool
    return parts


def the_window(t, seconds=15, title=SETTINGS):
    return t.app.window(title, seconds)


def is_open(t):
    return bool(t.app.windows(SETTINGS))


def size_of(area):
    return area[2] - area[0], area[3] - area[1]


def client(handle):
    return look_now(handle).area


def make_large(handle):
    ask_window(handle, "_NET_WM_STATE", 1, atom("_NET_WM_STATE_MAXIMIZED_VERT"), atom("_NET_WM_STATE_MAXIMIZED_HORZ"))
    wait("the window is large", lambda: look_now(handle).size[0] > W - 40, 5)
    time.sleep(0.4)


def show_window(handle, how):
    """3 is large and 6 is away, as on Windows."""
    if how == 3:
        return make_large(handle)
    ask_window(handle, "WM_CHANGE_STATE", 3)
    wait("the window is away", lambda: not is_shown(handle), 4)


def is_shown(handle):
    try:
        return object_of(handle).get_attributes().map_state == X.IsViewable
    except Exception:
        return False


def place_window(handle, _over, left, top, w, h, flags):
    now = look_now(handle)
    if flags & 1:
        w, h = now.size
    if flags & 2:
        left, top = now.area[:2]
    resize(handle, left, top, w, h)


user32 = SimpleNamespace(ShowWindow=show_window, SetWindowPos=place_window, IsIconic=lambda handle: not is_shown(handle), SetForegroundWindow=lambda handle: to_front(handle), mouse_event=turn_wheel)
win32gui = SimpleNamespace(**vars(WIN32GUI) | {"GetWindowText": lambda handle: text_of(object_of(handle), "_NET_WM_NAME")})


def write(text, pause=0.015):
    """Letters that this keyboard does not have take longer."""
    base.write(text, max(pause, 0.008) if text.isascii() else 0.04)


def pull(left, top, right, bottom, meanwhile=None):
    """As a person drags: it starts a moment after the first move, and the place below is asked once the pointer is there."""
    move(left, top)
    time.sleep(0.3)
    mouse_down()
    time.sleep(0.15)
    for n in range(1, 31):
        move(left + (right - left) * n / 30, top + (bottom - top) * n / 30)
        time.sleep(0.008)
    for by in (1, 0, 1, 0):
        move(right + by, bottom)
        time.sleep(0.15)
    if meanwhile:
        meanwhile()
    mouse_up()
    time.sleep(0.5)


class Pane:
    """The window with the settings, and what is in it. The same functions as on Windows."""

    def __init__(self, t, page=None, large=True, tab=None):
        self.t, self.all = t, []
        t.app.run("settings")
        self.window = the_window(t)
        wait("the pages are there", lambda: len(self.menu(True)) >= 10 or self.is_there("Open menu"), 15)
        # It goes to the middle once the window manager has it.
        places = [self.area]
        wait("it stays where it is", lambda: places.append(self.area) or places[-3:].count(places[-1]) == 3, 5, 0.15)
        if large:
            make_large(self.handle)
        to_front(self.handle)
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

    def read(self):
        self.all = named(self.t.app.parts(SETTINGS))
        return self.all

    def menu(self, again=False):
        """The pages in the menu, from the top."""
        if again:
            self.read()
        left, top = self.area[:2]
        found = [part for part in self.all if part.kind == "label" and part.name in PAGE_NAMES and part.is_shown and part.left < left + 120 and part.top > top + 60]
        return sorted(found, key=lambda part: part.top)

    def go(self, page):
        item = next((part for part in self.menu(True) if part.name == page), None)
        true(f"the page {page} in {[part.name for part in self.menu()]}", item)
        click(*item.middle)
        wait(f"the page {page}", lambda: self.heading(True) == page)
        time.sleep(0.4)

    def heading(self, again=False):
        """The title of the page."""
        if again:
            self.read()
        top = self.area[1]
        beside = max([part.right for part in self.menu()], default=self.area[0])
        return next((part.name for part in self.all if part.kind == "label" and part.name in PAGE_NAMES and part.is_shown and part.top < top + 60 and part.left >= beside), None)

    def tab(self, name):
        part = next(part for part in self.read() if part.name == name and BUTTON(part) and part.is_shown)
        part.click()
        time.sleep(0.6)

    def rest(self):
        """The pointer goes where it touches nothing."""
        left, top, right, bottom = self.area
        move(right - 6, (top + bottom) // 2)

    def visible(self, name, test=ANY):
        """Everything of the page can be read, also what is rolled away, and is rolled into view before it is clicked."""
        return next((part for part in self.all if part.name == name and test(part) and part.is_shown), None)

    is_there = visible

    def scroll(self, clicks):
        left, top, right, bottom = self.area
        move(right - 60, (top + bottom) // 2)
        wheel(clicks)
        time.sleep(0.4)

    def look(self, find, seconds=2.5):
        end = time.time() + seconds
        while True:
            self.read()
            found = find()
            if found or time.time() > end:
                return found
            time.sleep(0.15)

    def see(self, name, test=ANY):
        part = self.look(lambda: self.visible(name, test))
        true(f"{name} is on the page: {[one.name for one in self.all if ANY(one) and one.name]}", part)
        before = part.area
        part.show()
        if part.area == before:
            return part
        # It rolls on for a moment.
        time.sleep(0.5)
        self.read()
        return self.visible(name, test) or part

    def inner(self, part):
        """What is written in a control."""
        found = [part.value] if EDIT(part) else []
        n = self.all.index(part)
        for other in self.all[n + 1:]:
            if other.depth <= part.depth:
                break
            found.append(other.first)
        return [name for name in [*found, part.first] if name]

    def flip(self, name, key, on):
        part = self.see(name, SWITCH)
        same(f"{name} is on before", part.has("on"), not on)
        part.click()
        first.is_saved(self.t, key, on)

    def shows(self, box, label):
        inner = self.inner(box)
        true(f"{box.name} shows {label!r}, not {inner}", label in inner)

    def choose(self, name, key, choices, shown=None, is_long=False):
        """Takes every one of these, with its value. `choices`: label, value, place in the list."""
        box = self.see(name, LIST)
        if shown:
            self.shows(box, shown)
        for n, (label, value, place) in enumerate(choices):
            before = {part.path for part in self.read()}
            self.see(name, LIST).click()
            time.sleep(0.4)
            if n == 0 and not is_long:
                labels = list(dict.fromkeys(one[0] for one in sorted(choices, key=lambda one: one[2])))
                found = [part.name for part in self.t.app.parts(SETTINGS) if part.kind == "label" and part.path not in before and part.name in labels]
                same(f"the list of {name}", found, labels)
            keys("home", *["down"] * place, "enter", pause=0.04)
            first.is_saved(self.t, key, value)
            time.sleep(0.2)
            if label:
                self.read()
                self.shows(self.visible(name, LIST) or box, label)

    def search(self, text):
        """Types this in the box, and gives the results."""
        self.read()
        self.box = next(part for part in self.all if part.name == "Search settings" and EDIT(part) and part.is_shown)
        self.box.click()
        keys("ctrl+a", "delete")
        write(text)
        time.sleep(0.7)
        self.read()
        same("what is in the search box", self.typed(), text)
        return self.results()

    def typed(self):
        return next((part.value for part in self.all if part.name == "Search settings" and EDIT(part) and part.is_shown), "")

    def results(self):
        """Each is its name and, after a comma, its page and section."""
        found = []
        for n, part in enumerate(self.all):
            if part.kind == "list item" and part.is_shown and part.right < self.area[0] + 240 and part.top > self.box.bottom:
                said = [name for name in self.inner(part) if name]
                if len(said) >= 2 and said[1].split(" \u203a ")[0] in PAGE_NAMES:
                    part.name = f"{said[0]}, {said[1]}"
                    found.append(part)
        return found

    def titles(self, text):
        return [part.name.rsplit(", ", 1)[0] for part in self.search(text)]

    def close(self):
        self.window.close()
        wait("the window is closed", lambda: not is_open(self.t))


def choose_file(t, path):
    answer_file(t, path)


def plain_text(kept):
    """What a scrambled value says: AES of 256 bits in GCM, with the key in a file beside the settings. The bytes are 12 of a
    number, 16 to prove it, and the text."""
    true(f"{kept!r} is scrambled", isinstance(kept, str) and kept.startswith("dpapi:v1:"))
    data = base64.b64decode(kept[9:])
    key = (DATA / "secrets.key").read_bytes()
    same("the length of the key", len(key), 32)
    # GCM counts from 2 for the text.
    how = ["openssl", "enc", "-d", "-aes-256-ctr", "-nopad", "-K", key.hex(), "-iv", (data[:12] + bytes([0, 0, 0, 2])).hex()]
    return subprocess.run(how, input=data[28:], capture_output=True, check=True, timeout=10).stdout.decode("utf-8")


class held:
    """The file cannot be changed meanwhile. `lets`: with 2 it can be written, but no other one can take its place."""

    def __init__(self, path, lets):
        self.path, self.lets = Path(path), lets

    def __enter__(self):
        self.path.parent.chmod(0o500)
        if not self.lets & 2:
            self.path.chmod(0o400)
        return self

    def __exit__(self, *_):
        self.path.parent.chmod(0o700)
        self.path.chmod(0o600)


COMMON = dict(
    SETTINGS=SETTINGS, Pane=Pane, SWITCH=SWITCH, LIST=LIST, BUTTON=BUTTON, EDIT=EDIT, ANY=ANY, TEXT=TEXT, the_window=the_window, is_open=is_open, client=client, frame=client, size_of=size_of, pull=pull,
    free_area=lambda: (0, 0, W, H), move=base.move, hover=lambda left, top: base.move(left, top), to_front=to_front, choose_file=choose_file, plain=plain_text, user32=user32, win32gui=win32gui, write=write, held=held,
)

FIRST = (
    "the frame rate of GIF is another one", "copy and preview are one of four choices", "a choice counts for the next capture", "two fast clicks on a switch leave it as it was",
    "drawings are deleted when they need not stay", "recent captures need history", "private info", "History from the icon also when the window is small", "what the search finds, and in which order",
    "one letter finds nothing and says nothing", "every kind of file for a sound", "the buttons of a preview at first", "moving the buttons of a preview", "moving a button of a preview with the keys",
    "a preview without room for another button", "the tools and their keys at first", "turning tools off", "the toolbar as at first", "choosing a shortcut", "a shortcut that is taken", "one letter for a drawing tool",
    "the shortcut for AI",
)
first = lend("settings", FIRST, **COMMON)
# Entries for the menu and the start are checked in `part_start.py`.
first.FEW.update(StartWithWindows=False, CreateStartMenuShortcut=False)
change("choosing a shortcut", words={"Ctrl, Alt, Shift, or Win": "Ctrl, Alt, Shift, or Super"})


class Layout(first.Layout):
    def read(self):
        """Brings the small preview and the list below it into view."""
        self.pane.read()
        below = [part for part in self.pane.all if part.name.endswith(", not on the preview") and part.is_shown]
        if below:
            before = below[-1].area
            below[-1].show()
            if below[-1].area != before:
                time.sleep(0.5)
                self.pane.read()

    def unused(self):
        # Each is there twice: the row and the button in it.
        return list(dict.fromkeys(super().unused()))

    def button(self, label):
        self.read()
        return next((part for part in self.pane.all if part.name == f"{label} button" and BUTTON(part) and part.is_shown), None)


first.Layout = Layout

SECOND = (
    "the services for uploads and their fields", "looking at a page changes nothing that is hidden on it", "the settings for AI tools", "what is not in the file is as usual",
    "a file that nobody may replace is written directly", "a layout and a shortcut that cannot be saved", "values that are too low or unknown", "values that are not in a list", "a file from an older version", "old keys",
    "another program changes the file",
)
second = lend("settings2", SECOND, with_part=first, **COMMON)
change("another program changes the file", "another program changes the file while a page is open")
begin, is_saved, saved, stays, touch, has_all, mine = first.begin, first.is_saved, first.saved, first.stays, second.touch, second.has_all, first.mine
Rows, Keys, TOOLS, PINNED, OTHER = first.Rows, first.Keys, first.TOOLS, first.PINNED, first.OTHER


def not_in_settings(t):
    """The parts of a question that is open."""
    main = t.app.windows(SETTINGS)
    return [part for part in t.app.parts() if not main or part.window.handle != main[0].handle]


def answer(t, title, name):
    """Waits for this question, and presses a button of it."""
    wait(f"the question {title}", lambda: any(part.name == title and part.is_shown for part in not_in_settings(t)), 6)
    next(part for part in not_in_settings(t) if part.name == name and part.kind == "button" and part.is_shown).click()
    time.sleep(0.5)


def gone(t, dialog):
    keys("esc")
    wait("the window to choose a file is gone", lambda: dialog.handle not in [window.handle for window in t.app.windows()], 4)


# Every switch and list

def for_linux(rows):
    names = {"Show saved file in Explorer": "Show saved file in the file manager"}
    skipped = ("Older HDR capture method", "Launch on startup", "Create Start Menu shortcut")
    return [(names.get(row[0], row[0]), *row[1:]) for row in rows if row[0] not in skipped]


for _name, (_rows, _covers) in first.PAGES.items():
    _lines = [begins for begins in _covers if all(is_for_linux(line) for line in features() if line.startswith(begins)) and not begins.startswith(("Launch on startup", "Start Menu shortcut"))]
    if _name == "Previews":
        _lines += ["Fade-out duration is hidden while fading is off", "Show what's new after an update: on or off"]

    @mine(f"every switch and list, one by one: {_name}", *_lines)
    def _(t, name=_name, rows=for_linux(_rows)):
        first.look_at_page(t, name, rows)


# The window

@mine("the smallest window, and the menu in a large one", "Smallest window size is 500 x 440", "Sidebar shows the logo, \"OddSnap\" and the version", "Page 8, after a line, is History", "Page 9 is Uploads",
      "Page 10, after a line, is About")
def _(t):
    pane = Pane(t, large=False)
    tops = [part.top for part in pane.menu(True)]
    same("the pages", [part.name for part in pane.menu()], PAGE_NAMES)
    steps = [below - above for above, below in zip(tops, tops[1:])]
    usual = steps[0]
    true(f"more room for a line only before History and before About: {steps}", [n for n, step in enumerate(steps) if step > usual + 4] == [6, 8] and steps.count(usual) == 7)
    left, top, right, bottom = pane.area
    said = [part.name for part in pane.all if TEXT(part) and part.is_shown and part.left < left + 220 and part.top > bottom - 90]
    true(f"the name and the version are below the menu: {said}", said[:1] == ["OddSnap"] and re.fullmatch(r"v\d+\.\d+\.\d+.*", said[1]))
    logo = pixels(screen((left + 8, bottom - 64, left + 46, bottom - 16)))
    true("the logo is beside it", (abs(logo - logo[0, 0]).max(axis=-1) > 60).mean() > 0.1)
    drag(right - 1, bottom - 1, left + 200, top + 200, steps=20)
    wait("it became smaller", lambda: look_now(pane.handle).size[0] < 700, 4)
    time.sleep(0.5)
    w, h = look_now(pane.handle).size
    true(f"{w} x {h} is 500 x 440", abs(w - 500) <= 3 and abs(h - 440) <= 3)


@mine("the pages in a narrow window", "Choosing a page closes the menu", "Opening the menu puts the keyboard on the current page", "The search button opens the menu and puts the cursor in the search box",
      "A narrow window gets a menu button and a search button in the title bar", "A narrow window shows the page name in the title")
def _(t):
    pane = Pane(t, large=False)
    true("no such buttons in a wide window", not pane.is_there("Open menu", BUTTON) and not pane.is_there("Search settings", BUTTON))
    left, top = pane.area[:2]
    resize(pane.handle, left, top, 560, 600)
    wait("the button for the menu", lambda: pane.read() and pane.is_there("Open menu", BUTTON))
    same("pages beside it", [part.name for part in pane.menu()], [])
    same("the title", pane.heading(), "General")
    true("there is a button to search", pane.is_there("Search settings", BUTTON))
    for page, other in (("General", "Recording"), ("Recording", "About")):
        next(part for part in pane.read() if part.name == "Open menu" and BUTTON(part)).click()
        wait("the menu", lambda: len(pane.menu(True)) == 10)
        time.sleep(0.4)
        pane.read()
        # The row has no name of its own, only what is in it.
        has = [name for part in pane.all if part.has("keyboard") and part.kind == "list item" for name in pane.inner(part)]
        same("what has the keyboard", has[:1], [page])
        click(*next(part for part in pane.menu() if part.name == other).middle)
        try:
            wait("the page closes the menu", lambda: not pane.menu(True) and pane.heading() == other)
        except Fail as fail:
            raise Fail(f"{fail}, from {page} to {other}: pages {[part.name for part in pane.menu(True)]}, the title is {pane.heading()!r}") from None
    next(part for part in pane.read() if part.name == "Search settings" and BUTTON(part)).click()
    time.sleep(0.7)
    write("zoom")
    wait("what was typed is looked for", lambda: any(part.name == "UI scale" and TEXT(part) for part in pane.read()))


# Search

@mine("search in German", "Finds settings by English words and by the words of the current language", settings={"InterfaceLanguage": "de"})
def _(t):
    title = "OddSnap-Einstellungen"
    t.app.run("settings")
    the_window(t, title=title)
    time.sleep(0.8)
    for text in ("ui scale", "ui-skalierung"):
        next(part for part in t.app.parts(title) if part.kind == "search box" and part.is_shown).click()
        keys("ctrl+a", "delete")
        wait("nothing is found any more", lambda: not any("Allgemein \u203a" in part.name for part in t.app.parts(title)))
        write(text)
        wait(f"what {text} finds", lambda: any(part.name == "UI-Skalierung" and part.left < part.window.area[0] + 200 for part in t.app.parts(title)) and any("Allgemein \u203a" in part.name for part in t.app.parts(title)))


@mine("opening a setting that was found", "Click or Enter opens the chosen result", "Arrow down goes into the results", "Opening a result opens a closed section or the History settings tab", "The box is emptied after opening a result",
      "Each result shows the setting name and \"Page > Section\"", "The found setting scrolls into view", "The keyboard goes to the first control of the found setting", "AI tools are in a closed section")
def _(t):
    pane = Pane(t, large=False)
    has = lambda name: lambda: any(name in (part.name, *pane.inner(part)) and part.has("keyboard") for part in pane.read())
    in_view = lambda name, test=ANY: lambda: pane.read() and pane.visible(name, test) and pane.visible(name, test).is_in_view
    found = pane.search("crosshair")
    true(f"its page and its section: {found[0].name!r}", re.fullmatch(r"Show crosshair guides, Capture \u203a .+", found[0].name))
    keys("enter")
    wait("the switch has the keyboard", has("Show crosshair guides"))
    wait("it is in view", in_view("Show crosshair guides", SWITCH))
    same("the page", pane.heading(), "Capture")
    same("what is in the box", pane.typed(), "")
    # The keyboard is really there.
    keys("space")
    is_saved(t, "ShowCrosshairGuides", True)
    second_one = pane.titles("sound")[1]
    keys("down", "down", "enter")
    wait(f"the second, {second_one}, is in view", in_view(second_one))
    same("the page of it", pane.heading(), "General")
    next(part for part in pane.search("countdown") if part.name.startswith("Countdown, ")).click()
    wait("what was clicked has the keyboard", has("Countdown"))
    same("the page of what was clicked", pane.heading(), "Recording")
    pane.search("auto-clear")
    keys("enter")
    wait("the tab with the settings of History", in_view("Auto-clear history", LIST))
    pane.go("Uploads")
    pane.read()
    true("the tools for AI are in a section that is closed", not pane.is_there("AI tool", LIST))
    pane.search("ai tool")
    keys("enter")
    wait("what is in the closed section", in_view("AI tool", LIST))


@mine("Esc while the keyboard is in the results", "Esc in the results goes back to the box")
def _(t):
    pane = Pane(t, large=False)
    true("there are results", pane.search("sound"))
    keys("down", "esc", pause=0.3)
    time.sleep(0.4)
    pane.read()
    same("results after Esc", pane.results(), [])
    same("what is in the box", pane.typed(), "sound")
    # What is written now goes into the box.
    keys("end")
    write("s")
    time.sleep(0.5)
    pane.read()
    same("what is in the box after another letter", pane.typed(), "sounds")


@mine("a click beside the results", "Clicking outside closes the results")
def _(t):
    pane = Pane(t, large=False)
    true("there are results", pane.search("sound"))
    left, top, right, bottom = pane.area
    click(right - 6, bottom - 30)
    time.sleep(0.6)
    pane.read()
    same("results after a click beside them", pane.results(), [])


@mine("the setting that was found is marked for a moment", "The found setting gets an accent border for 1.2 seconds")
def _(t):
    pane = Pane(t, "Capture")
    pane.search("crosshair")
    keys("enter", pause=0)
    began, shots = time.time(), []
    for at in (0.7, 1.0, 2.3, 2.8):
        time.sleep(max(0, began + at - time.time()))
        shots.append(screen(pane.area))
    pane.read()
    row = next(part for part in pane.all if part.kind == "list item" and part.name == "Show crosshair guides")
    left, top = pane.area[:2]
    card = row.left - left - 6, row.top - top - 6, row.right - left + 6, row.bottom - top + 6
    pictures = [shot.crop(card) for shot in shots]
    dots = lambda one, other: int((abs(pixels(one) - pixels(other)).max(axis=-1) > 24).sum())
    true(f"it stays for a second ({dots(pictures[0], pictures[1])})", dots(pictures[0], pictures[1]) < 100)
    true(f"it goes away ({dots(pictures[1], pictures[2])})", dots(pictures[1], pictures[2]) > 500)
    true("nothing changes after that", dots(pictures[2], pictures[3]) < 100)


# Text, files and sound

@mine("the tags for file names", "15 tag buttons: year, month, day", "A live example of the file name is shown below", "A clicked tag gets a \"-\" before it when needed", "Backspace or Delete removes a whole tag",
      "An empty pattern goes back to the default")
def _(t):
    usual = "{year}-{month}-{day}-{hour}-{min}-{sec}-{rand}"
    begin(t)
    pane = Pane(t, "Capture")
    box = pane.see("File name pattern", EDIT)
    same("what is there at first", box.value, usual)
    box.click()
    keys("ctrl+a")
    write("shot")
    pane.see("Random", BUTTON)

    def tag(name):
        pane.visible(name, BUTTON).click()

    tag("Year")
    write("_")
    tag("Month")
    is_saved(t, "FileNameTemplate", "shot-{year}_{month}")
    keys("back")
    is_saved(t, "FileNameTemplate", "shot-{year}_")
    keys("ctrl+a")
    write("{w}x{h}")
    wait("the example", lambda: any(part.name == "Preview: 1920x1080.png" and part.is_shown for part in pane.read()))
    keys("home", "delete")
    is_saved(t, "FileNameTemplate", "x{h}")
    keys("ctrl+a", "delete")
    for name in first.TAGS:
        tag(name)
        time.sleep(0.05)
    is_saved(t, "FileNameTemplate", "-".join(f"{{{one}}}" for one in first.TAGS.values()))
    keys("ctrl+a", "delete")
    time.sleep(1)
    t.app.restart()
    pane = Pane(t, "Capture")
    box = pane.see("File name pattern", EDIT)
    same("an empty one after a restart", box.value, usual)
    box.click()
    keys("ctrl+a")
    write("x1-{w}x{h}")
    # The window closes before the moment after which text is saved.
    pane.close()
    is_saved(t, "FileNameTemplate", "x1-{w}x{h}")


@mine("choosing another folder for captures", "Save folder is shown also when saving is off", "Save folder: shown path with a Browse button", settings={"SaveToFile": False})
def _(t):
    pane = Pane(t, "Capture")
    folder = CAPTURES / "another \u00e9"
    folder.mkdir(parents=True, exist_ok=True)
    pane.see("Choose save folder", BUTTON)
    true("the folder is shown while saving is off", any(part.name == str(CAPTURES) and part.is_shown for part in pane.all))
    pane.visible("Choose save folder", BUTTON).click()
    gone(t, file_dialog(t))
    stays(t, "SaveDirectory", str(CAPTURES))
    pane.see("Choose save folder", BUTTON).click()
    answer_file(t, folder)
    is_saved(t, "SaveDirectory", str(folder))
    wait("the new folder is shown", lambda: any(part.name == str(folder) and part.is_shown for part in pane.read()))
    pane.flip("Save screenshots to file", "SaveToFile", True)
    pane.close()
    t.page.to_front()
    t.app.capture()
    t.take()
    true(f"the capture is there: {t.file()}", folder in t.file().parents)


def tone(path, seconds=0.3):
    with wave.open(str(path), "wb") as file:
        file.setparams((1, 2, 44100, 0, "NONE", ""))
        at = numpy.arange(int(44100 * seconds)) / 44100
        file.writeframes((numpy.sin(at * 2765) * 8000).astype("<i2").tobytes())
    return path


@mine("a sound of the user", "Sound pack: Default, Custom, Soft", "Choosing Custom without a file asks for one", "Cancelling that question keeps the old pack", "With Custom the file name is shown instead of the description",
      "\"Change file\" button shows only with Custom", "A file that can't play is refused with \"Sound not supported\"", errors=True)
def _(t):
    says, what = lambda text: any(part.name == text and part.is_shown for part in pane.read()), "Choose the sounds OddSnap plays."
    pane = Pane(t, "General")
    true("the description", says(what))
    true("no button for a file", not pane.is_there(first.SOUND, BUTTON))

    def custom():
        pane.see("Sound pack", LIST).click()
        time.sleep(0.4)
        keys("home", "down", "enter")

    custom()
    gone(t, file_dialog(t))
    same("the pack after cancelling", saved(t, "SoundPack") or 0, 0)
    pane.read()
    pane.shows(pane.see("Sound pack", LIST), "Default")
    bad = WORK / "not a sound.wav"
    bad.write_text("nothing to hear")
    custom()
    answer_file(t, bad)
    t.app.message("Sound not supported")
    same("the pack after a bad file", saved(t, "SoundPack") or 0, 0)
    good = tone(WORK / "my sound \u00e9.wav")
    custom()
    answer_file(t, good)
    is_saved(t, "SoundPack", 8)
    same("the file", saved(t, "CustomCaptureSoundPath"), str(good))
    wait("its name is shown", lambda: says(good.name))
    true("the description is gone", not says(what))
    pane.see(first.SOUND, BUTTON)
    t.app.restart()
    pane = Pane(t, "General")
    # The file is known now, so nobody asks.
    pane.choose("Sound pack", "SoundPack", [(label, value, n) for n, (label, value) in enumerate(first.PACKS)], "Custom")
    pane.read()
    true("the button is gone", not pane.is_there(first.SOUND, BUTTON))


@mine("how loud, with the mouse and the keys", "Sound volume: slider 0 to 100, steps of 5, default 100", "A volume change is also saved when the window closes at once")
def _(t):
    begin(t)
    pane = Pane(t, "General")
    slider = lambda: pane.see("Sound volume", lambda part: part.kind == "slider")
    same("at first", slider().number, 100)
    left, top, right, bottom = slider().area
    pull((left + right) // 2, (top + bottom) // 2, left + (right - left) // 4, (top + bottom) // 2)
    time.sleep(0.8)
    now = saved(t, "SoundVolume")
    true(f"about a quarter: {now}", 5 <= now <= 45 and now % 5 == 0)
    same("what it shows", slider().number, now)
    true("the number is beside it", any(part.name == f"{now}%" and part.is_shown for part in pane.all))
    for press, wanted in ((("end",), 100), (("left",), 95), (("left", "left"), 85), (("home",), 0), (("left",), 0), (("right",), 5)):
        keys(*press)
        is_saved(t, "SoundVolume", wanted)
    keys("right", pause=0)
    pane.window.close()
    wait("the window is closed", lambda: not is_open(t))
    is_saved(t, "SoundVolume", 10)


# Previews and tools

@mine("an open preview changes while its buttons are moved", "Open previews change while you edit", settings={"AutoPinPreviews": True})
def _(t):
    t.app.capture()
    t.take((300, 300, 700, 560))
    preview = t.app.preview()
    move(300, 200)
    time.sleep(0.8)
    # Share is not on a preview here.
    at_x, at_y = preview_button(preview, "Save")

    def look():
        """A pinned one only shows its buttons while the mouse is on it."""
        left, top, right, bottom = preview.area
        move((left + right) // 2, (top + bottom) // 2)
        time.sleep(0.5)
        return screen((at_x - 13, at_y - 13, at_x + 13, at_y + 13))
    before, picture = look(), screen(preview.area)
    layout = Layout(t, large=False)
    layout.button("Save").click()
    time.sleep(0.3)
    layout.pane.see("Drop to take it off", BUTTON).click()
    layout.is_saved(ShowSave=False)
    wait(f"Save is gone from the open one ({differs(before, look(), 24):.0%})", lambda: differs(before, look(), 24) > 0.15, 5)
    same("the preview is still there", [window.handle for window in t.app.corner() if window.handle == preview.handle], [preview.handle])
    true("the rest of it is the same", differs(picture, screen(preview.area), 24) < 0.1)


@mine("the page says which button of a preview is chosen", "The page says which button is selected")
def _(t):
    begin(t)
    layout = Layout(t)
    before = layout.button("Close").get("Accessible", "Description")
    layout.button("Close").click()
    time.sleep(0.4)
    after = layout.button("Close").get("Accessible", "Description")
    true(f"it says so: {before!r} before, {after!r} now", after != before and "Close" in after and "selected" in after.lower())


@mine("moving tools with the keys and the menu of a row", "Alt+Up and Alt+Down move a row", "Row menu: Move up and Move down, off at the ends", "Row menu: Move to More menu, or Pin to toolbar", "Right-click on a row opens the same menu",
      "Select is always on the toolbar and always first", "Focus stays on the row that was moved", "Section 1, \"Toolbar\", lists the tools on the toolbar")
def _(t):
    begin(t)
    rows, pinned, more = Rows(t), list(PINNED), list(first.MORE)
    rows.menu("Arrow")
    keys("esc")
    time.sleep(0.4)
    keys("alt+down")
    pinned[9:11] = ["rectShape", "arrow"]
    rows.saved(pinned, more)
    # It only goes on when the keyboard is still on that row.
    keys("alt+up", "alt+up", pause=0.4)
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
        true("Move up is off at the start", rows.menu("Select", how)["Move up"].has("disabled"))
        keys("esc")
        time.sleep(0.4)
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
    rows.menu("Blur")["Pin to toolbar"].click()
    more.remove("blur")
    pinned.append("blur")
    rows.saved(pinned, more)
    t.app.restart()
    rows = Rows(t)
    rows.are(pinned, more)
    # Nothing gets in front of Select, and it does not go away.
    true("the next one cannot go up", rows.menu("Rectangle select")["Move up"].has("disabled"))
    keys("esc", pause=0.4)
    keys("alt+up", pause=0.6)
    same("the first tool", rows.lists()[0][:2], ["Select", "Rectangle select"])
    true("Select cannot go to the other menu", rows.menu("Select")["Move to More menu"].has("disabled"))
    keys("esc")


@mine("what a row of a tool has", "Each row has a picture, a name, a shortcut, a switch and a menu", "Row menu: Clear shortcut")
def _(t):
    begin(t)
    rows = Keys(t)
    title = rows.row("Arrow")
    line = [part for part in rows.pane.all if part.is_shown and abs(part.middle[1] - title.middle[1]) < 14 and part.left > title.left - 60 and BUTTON(part) or SWITCH(part) and abs(part.middle[1] - title.middle[1]) < 14]
    same("beside the name", [part.name for part in sorted(line, key=lambda part: part.left)], ["Keyboard shortcuts: Arrow", "Enable tool: Arrow", "More options: Arrow"])
    picture = pixels(screen((title.left - 34, title.middle[1] - 11, title.left - 10, title.middle[1] + 11)))
    true("the picture is before it", (abs(picture - picture[0, 0]).max(axis=-1) > 60).mean() > 0.03)
    true("it has a key", "2" in rows.keys_of("Arrow"))
    rows.menu("Arrow")["Clear shortcut"].click()
    is_saved(t, "ToolHotkeys.arrow", [0, 0])
    true("it has none now", "Add shortcut" in rows.keys_of("Arrow"))
    true("there is nothing to clear any more", rows.menu("Arrow")["Clear shortcut"].has("disabled"))
    keys("esc")


@mine("dragging tools to another place", "Drag rows to reorder, also between toolbar and More menu", "Esc during a drag puts everything back")
def _(t):
    begin(t)
    rows = Rows(t)
    text, sticker = rows.row("Text"), rows.row("Sticker")
    pull(text.left + 6, text.middle[1], text.left + 6, sticker.middle[1] - 8, lambda: keys("esc", pause=0.4))
    same("the order in the file after Esc", saved(t, "ToolbarToolOrderIds"), None)
    rows.are(PINNED, first.MORE)
    text, sticker = rows.row("Text"), rows.row("Sticker")
    pull(text.left + 6, text.middle[1], text.left + 6, sticker.middle[1] - 8)
    pinned = [tool for tool in PINNED if tool != "text"]
    pinned.insert(pinned.index("sticker"), "text")
    rows.saved(pinned, first.MORE)
    rows.are(pinned, first.MORE)
    # The last one of the toolbar goes into the list below.
    last = rows.row("Black out")
    below = rows.pane.visible(SHORTCUT + "Fullscreen capture")
    if not below.is_in_view:
        rows.pane.scroll(-3)
        last, below = rows.row("Black out"), rows.pane.visible(SHORTCUT + "Fullscreen capture")
    pull(last.left + 6, last.middle[1], last.left + 6, below.middle[1] + 6)
    wait("it left the toolbar", lambda: "blackout" not in saved(t, "ToolbarPinnedToolIds"))
    order = saved(t, "ToolbarToolOrderIds")
    more = order[len(pinned) - 1:]
    true(f"it is near the start of {more}", "blackout" in more[:3])
    same("no tool got lost", sorted(order), sorted(TOOLS))


@mine("keys that are a shortcut without others", "Print Screen, Scroll Lock, Pause and F1 to F24 work alone", "They start working at once after a change")
def _(t):
    begin(t)
    rows = Keys(t)
    for key, code in (("Scroll_Lock", 0x91), ("pause", 0x13), ("print", 0x2C)):
        rows.press(first.FULL, key)
        is_saved(t, "FullscreenHotkeyKey", code)
        same("with nothing else", saved(t, "FullscreenHotkeyModifiers"), 0)
    for button, code in (("Cancel", 0x2C), ("Use hotkey", 0x77)):
        rows.press(first.FULL, "f8")
        answer(t, "Use a function key by itself?", button)
        is_saved(t, "FullscreenHotkeyKey", code)
    show_window(rows.pane.handle, 6)
    t.page.to_front()
    keys("f8")
    same("the size of what it took", t.picture().size, monitor())


# Uploads

@mine("a port that is not a number", "A port that is not a number is ignored")
def _(t):
    begin(t, {"ImageUploadDestination": 16})
    pane = Pane(t, "Uploads")
    for text, wanted in (("abc", 22), ("2022", 2022), ("", 2022)):
        pane.see("SFTP port", EDIT).click()
        keys("ctrl+a", "delete")
        write(text) if text else None
        # A number counts when the keyboard leaves its box: half of one is another number.
        keys("tab")
        time.sleep(0.8)
        same(f"the port after {text!r}", 22 if (found := saved(t, "ImageUploadSettings.SftpPort")) is None else found, wanted)
        same("and on the page", pane.see("SFTP port", EDIT).value, str(wanted))


@mine("other keys, scrambled with a key in a file", "Scrambled: Google Translate key", "Scrambled: remove.bg and Photoroom keys", "remove.bg API key shows only for Remove.bg", "Photoroom API key shows only for Photoroom",
      "Local model settings show only for Local model", "Google Translate API key: hidden box, default empty", "On Mac and Linux they are scrambled with a key in secrets.key", "Only the user can read secrets.key", "The file that opens them can be read only by the user")
def _(t):
    (DATA / "secrets.key").unlink(missing_ok=True)
    begin(t)
    pane = Pane(t, "OCR")
    part = pane.see("Google Translate API key", EDIT)
    true("the box is empty", not part.value)
    part.click()
    write("translating")
    wait("the key is saved", lambda: saved(t, "GoogleTranslateApiKey"))
    time.sleep(0.7)
    same("the key", plain_text(saved(t, "GoogleTranslateApiKey")), "translating")
    same("who can use secrets.key", oct((DATA / "secrets.key").stat().st_mode & 0o777), "0o600")
    true("the key is not in the settings", "translating" not in (DATA / "settings.json").read_text(encoding="utf-8"))
    left, top, right, bottom = pane.see("Google Translate API key", EDIT).area
    said = " ".join(word for word, _ in words((left - 10, top - 4, right + 10, bottom + 4)))
    true(f"nobody can read it on the page: {said!r}", "transl" not in said.lower())
    pane.go("Stickers")
    names = {"remove.bg API key": "RemoveBgApiKey", "Photoroom API key": "PhotoroomApiKey"}
    for place, wanted in enumerate((None, "remove.bg API key", "Photoroom API key", None)):
        pane.choose("Sticker provider", "StickerUploadSettings.Provider", [("", place, place)], is_long=True)
        pane.read()
        same("the keys on the page", [name for name in names if pane.is_there(name, EDIT)], [wanted] if wanted else [])
        same("the lists for the local model", bool(pane.is_there("Sticker CPU model", LIST) and pane.is_there("Sticker execution mode", LIST)), place == 3)
        if wanted:
            pane.see(wanted, EDIT).click()
            write(f"{place} key")
            time.sleep(0.9)
            same(wanted, plain_text(saved(t, f"StickerUploadSettings.{names[wanted]}")), f"{place} key")


# The file

@mine("a change that could not be saved", "A change that fails to save is put back", "A failed save shows \"... was not saved. Previous setting restored.\"", "A failed save also shows an error message with the reason",
      "A failed write tells the app", errors=True)
def _(t):
    begin(t, {"FastCapture": False, "CaptureImageFormat": 0})
    pane = Pane(t, "Capture", large=False)
    says = lambda what: any(part.name == f"{what} change was not saved. Previous setting restored." and part.is_shown for part in pane.read())
    with held(DATA / "settings.json", 1):
        pane.see("Fast capture", SWITCH).click()
        text = t.app.message("Settings save failed")
        true(f"a reason in {text!r}", len(str(text)) > len("Settings save failed") + 12)
        wait("the page says so", lambda: says("Fast capture"))
        same("the switch", pane.see("Fast capture", SWITCH).has("on"), False)
        same("the file", saved(t, "FastCapture"), False)
        pane.see("Default format", LIST).click()
        time.sleep(0.4)
        keys("home", "down", "enter")
        wait("the page says it of the other one", lambda: says("Default format"))
        pane.shows(pane.see("Default format", LIST), "PNG")
        same("the format in the file", saved(t, "CaptureImageFormat"), 0)
    pane.flip("Fast capture", "FastCapture", True)
    time.sleep(0.4)
    pane.read()
    true("the page does not say it any more", not any("was not saved" in part.name and part.is_shown for part in pane.all))


@mine("odd lists in the file", "An empty tool list means all tools", "Broken or doubled extra buttons in the settings file are dropped", "Max file sizes are kept between 0", "Save folder may use names like %USERPROFILE%")
def _(t):
    begin(t, second.INTRODUCED | {"EnabledTools": [], "MaxScreenshotMegabytes": 99999, "MaxRecordingMegabytes": 99999, "SaveDirectory": "%HOME%/shots \u00e9", "ToastButtons": {"Extra": {"Upload": 99, "Print": 7, "Folder": 9}}})
    touch(t)
    has_all(t, {"EnabledTools": None, "MaxScreenshotMegabytes": 10000, "MaxRecordingMegabytes": 10000, "SaveDirectory": str(HOME / "shots \u00e9"), "ToastButtons.Extra": {"Folder": 9}})


@mine("a file with the settings", "Export settings saves a file, suggested name oddsnap-settings.json", "A successful export shows \"Settings exported\" with the file path", "Export leaves out all keys, tokens and passwords",
      "Export leaves out the private words list", "A failed export keeps the old export file whole", errors=True)
def _(t):
    folder = WORK / "exports"
    if folder.exists():
        folder.chmod(0o700)
        shutil.rmtree(folder)
    folder.mkdir()
    begin(t, {"SoundVolume": 40, "GoogleTranslateApiKey": "g-key", "PrivateInfoKeywords": "my secret", "ImageUploadSettings": {"ImgBBApiKey": "i-key", "FtpPassword": "f-key", "FtpUrl": "ftp://here"},
              "StickerUploadSettings": {"RemoveBgApiKey": "r-key"}})
    pane, file = Pane(t, "General", large=False), folder / "exported.json"
    pane.see("Export settings", BUTTON).click()
    dialog = file_dialog(t)
    names = [part.text for part in t.app.parts(dialog.title) if part.kind in ALSO["edit"]]
    true(f"the suggested name: {names}", any(name.startswith("oddsnap-settings") for name in names))
    gone(t, dialog)
    pane.see("Export settings", BUTTON).click()
    answer_file(t, file)
    text = t.app.message("Settings exported")
    true(f"the path is in {text!r}", "exports" in text)
    before = file.read_text(encoding="utf-8")
    found = json.loads(before)
    same("a setting in it", found["SoundVolume"], 40)
    same("an address in it", found["ImageUploadSettings"]["FtpUrl"], "ftp://here")
    for part, key in ((found, "GoogleTranslateApiKey"), (found, "PrivateInfoKeywords"), (found["ImageUploadSettings"], "ImgBBApiKey"), (found["ImageUploadSettings"], "FtpPassword"), (found["StickerUploadSettings"], "RemoveBgApiKey")):
        true(f"{key} is empty", not part.get(key))
    true("nothing scrambled is in it", "dpapi" not in before and "-key" not in before and "my secret" not in before)
    with held(file, 1):
        pane.see("Export settings", BUTTON).click()
        dialog = file_dialog(t)
        try:
            answer_file(t, file, dialog)
        except Fail:
            # GTK asks whether to take the place of the old one.
            again = next((part for part in t.app.parts() if part.kind == "button" and part.name in ("Replace", "_Replace") and part.is_shown), None)
            true("a question about the old file", again)
            again.click()
        t.app.message("Export failed")
    same("the old file", file.read_text(encoding="utf-8"), before)


@mine("taking the settings of a file", "Import settings opens a JSON file", "Import refuses files over 2 MB", "Import refuses a file that is not a settings file", "Import keeps your current keys and passwords when the file has none",
      "Import uses keys from the file when it has them", "Import works right away, no restart", errors=True)
def _(t):
    begin(t, {"SoundVolume": 40, "ImageUploadSettings": {"ImgBBApiKey": "my key", "GyazoAccessToken": "old"}})
    file = WORK / "to-import.json"

    def take(content):
        file.write_text(content if isinstance(content, str) else json.dumps(content), encoding="utf-8")
        pane.see("Import settings", BUTTON).click()
        answer_file(t, file)

    touch(t).close()
    pane = Pane(t, "General", large=False)
    before = (DATA / "settings.json").read_text(encoding="utf-8")
    for content, said in (("hello", "Invalid settings file"), ('{"SoundVolume": 10} ' + " " * 2 * 1024 * 1024, "too large"), ("[1]", "Invalid settings file")):
        take(content)
        text = t.app.message("Import failed")
        true(f"{said!r} is in {text!r}", said in text)
        same("the settings after that", (DATA / "settings.json").read_text(encoding="utf-8"), before)
        for window in t.app.corner():
            window.close()
        wait("the message is gone", lambda: not t.app.corner())
    take({"SoundVolume": 20, "CaptureImageFormat": 1, "MuteSounds": True, "HasCompletedSetup": True, "DisableAnimations": True, "SaveDirectory": str(CAPTURES), "AutoCheckForUpdates": False,
          "ImageUploadSettings": {"GyazoAccessToken": "new", "FtpUrl": "ftp://there"}})
    true("it says so", "have been applied" in t.app.message("Settings imported"))
    has_all(t, {"SoundVolume": 20, "CaptureImageFormat": 1, "ImageUploadSettings.FtpUrl": "ftp://there"})
    same("a key that is not in the file", plain_text(saved(t, "ImageUploadSettings.ImgBBApiKey")), "my key")
    same("a key that is in the file", plain_text(saved(t, "ImageUploadSettings.GyazoAccessToken")), "new")
    same("the page", pane.see("Sound volume", lambda part: part.kind == "slider").number, 20)
    pane.close()
    t.page.to_front()
    t.app.capture()
    t.take()
    t.file("jpg")


@mine("everything as at first", "Reset puts every setting back to default", "Reset asks three times", "A failed reset puts the old settings back", "A failed import puts the old settings back", errors=True)
def _(t):
    begin(t, {"SoundVolume": 40, "CaptureImageFormat": 1, "HotkeyKey": 0x58, "ToolbarPinnedToolIds": ["ruler"], "ImageUploadSettings": {"ImgBBApiKey": "my key"}, "ToastButtons": {"ShowClose": False}})
    touch(t).close()
    pane = Pane(t, "General", large=False)
    titles, slider = ("Reset Settings", "Confirm Reset", "Final Confirmation"), lambda part: part.kind == "slider"
    before = lambda: [saved(t, key) for key in ("SoundVolume", "CaptureImageFormat", "HotkeyKey", "ToolbarPinnedToolIds", "ImageUploadSettings.ImgBBApiKey")]
    old = before()

    def ask_it(answers):
        pane.see("Reset settings", BUTTON).click()
        for title, one in zip(titles, answers):
            same("the settings meanwhile", before(), old)
            answer(t, title, one)

    for answers in (["Cancel"], ["Reset", "Cancel"], ["Reset", "Reset", "Cancel"]):
        ask_it(answers)
        time.sleep(0.6)
        same(f"the settings after {answers}", before(), old)
        same("windows", [window.title for window in t.app.windows() if window.kind == "managed"], [SETTINGS])
    with held(DATA / "settings.json", 1):
        ask_it(["Reset"] * 3)
        time.sleep(1)
        same("the settings when it could not be saved", before(), old)
        same("the page", pane.see("Sound volume", slider).number, 40)
        file = WORK / "to-import-too.json"
        file.write_text('{"SoundVolume": 10}')
        pane.see("Import settings", BUTTON).click()
        answer_file(t, file)
        time.sleep(1)
        same("the settings when an import could not be saved", before(), old)
        same("the page after that", pane.see("Sound volume", slider).number, 40)
    ask_it(["Reset"] * 3)
    t.app.message("Settings reset")
    has_all(t, {
        "SoundVolume": 100, "CaptureImageFormat": 0, "HotkeyKey": 0x53, "HotkeyModifiers": 5, "ToolbarPinnedToolIds": None, "ImageUploadSettings.ImgBBApiKey": "", "MuteSounds": False, "DisableAnimations": False,
        "ClosePreviewAfterCopy": False, "SaveDirectory": str(HOME / "Pictures" / "OddSnap"), "ToastButtons": first.USUAL_LAYOUT,
    })
    same("the page after it", pane.see("Sound volume", slider).number, 100)


# About

@mine("the links on the page About", "Issues link opens the browser", "Releases link, hidden in the Store version", "License link says GPL-3.0", "Ko-fi link", "PayPal link", "Logo, version and \"Free and open source screenshot tool\" at the bottom")
def _(t):
    pane = Pane(t, "About")
    said = "\n".join(part.name for part in pane.all if TEXT(part))
    true("the license", "GPL-3.0" in said)
    true("what it is", "Free and open source screenshot tool" in said)
    project = "https://github.com/jasperdevs/odd-snap"
    for name, address in (("Issues", f"{project}/issues"), ("Releases", f"{project}/releases/latest"), ("License", f"{project}/blob/main/LICENSE"), ("Ko-fi", "https://ko-fi.com/T6T71X9ZAM"), ("PayPal", "https://www.paypal.com/paypalme/9KGFX")):
        before = len(t.opened())
        # The whole row is the button.
        part = pane.look(lambda: next((part for part in pane.all if part.name == name and TEXT(part) and part.is_shown), None))
        true(f"{name} is on the page", part)
        part.click()
        wait(f"what {name} opens", lambda: len(t.opened()) > before)
        same(name, t.opened()[before:], [address])


# Light and dark, and sizes

def middle_of(handle):
    """How bright a window is, from 0 to 255."""
    left, top, right, bottom = client(handle)
    return float(numpy.median(pixels(screen((left + 6, top + 6, right - 6, bottom - 6)))))


def how_it_works(t, pane):
    """Its window beside the settings."""
    part = pane.look(lambda: next((part for part in pane.all if part.name == "How it works" and TEXT(part) and part.is_shown), None))
    true("How it works is on the page", part)
    part.click()
    small = t.app.window("How it works", 10)
    time.sleep(0.6)
    resize(small.handle, W - 620, 60, *look_now(small.handle).size)
    return small


@mine("light and dark while windows are open", "There is no light/dark choice, the system decides")
def _(t):
    try:
        t.desktop.set_dark(False)
        begin(t)
        pane = Pane(t, "About", large=False)
        small = how_it_works(t, pane)
        for is_dark in (False, True, False, True):
            t.desktop.set_dark(is_dark)
            looks = lambda: [middle_of(handle) for handle in (pane.handle, small.handle)]
            try:
                wait("the windows", lambda: all(bright < 80 if is_dark else bright > 200 for bright in looks()), 5)
            except Fail:
                raise Fail(f"both windows are {'dark' if is_dark else 'light'}: {looks()}") from None
        for page in PAGE_NAMES:
            pane.go(page)
            true(f"{page} has no choice for it", not any(part.name.lower() in ("theme", "dark mode", "light mode", "color scheme") for part in pane.all))
        t.app.restart()
        true(f"dark after a restart: {middle_of(Pane(t, large=False).handle)}", middle_of(the_window(t).handle) < 80)
    finally:
        t.desktop.set_look("org.freedesktop.appearance", "color-scheme", GLib.Variant("u", 0))


@mine("bigger and smaller windows", "UI scale: 80, 90, 100, 110, 120, 130, 140%, default 100%", "UI scale changes all open windows right away", "UI scale also changes the size and smallest size of windows")
def _(t):
    begin(t)
    pane = Pane(t, "About", large=False)
    small = how_it_works(t, pane)
    usual, usual_small = look_now(pane.handle).size, look_now(small.handle).size
    texts = lambda: {part.name: part.bottom - part.top for part in t.app.parts(SETTINGS) if part.name.startswith("v0.") or part.name == "Appearance"}
    usual_texts = {}
    true(f"the settings are 800 x 640: {usual}", abs(usual[0] - 800) <= 3 and abs(usual[1] - 640) <= 3)
    pane.go("General")
    shown = "100%"
    for place, percent in ((6, 140), (0, 80), (1, 90), (3, 110), (4, 120), (5, 130), (2, 100), (6, 140)):
        box = pane.see("UI scale", LIST)
        pane.shows(box, shown)
        box.click()
        time.sleep(0.4)
        keys("home", *["down"] * place, "enter", pause=0.04)
        is_saved(t, "UiScale", percent / 100)
        shown = f"{percent}%"
        for handle, begins, name in ((pane.handle, usual, "the settings"), (small.handle, usual_small, "the other window")):
            wanted = [n * percent / 100 for n in begins]
            end = time.time() + 5
            # That one is as high as what is in it, and the edges of buttons and the title bar stay as they are.
            more = 0 if handle == pane.handle else abs(percent - 100) / 100 * begins[1] * 0.45
            while not all(abs(n - to) <= by for n, to, by in zip(look_now(handle).size, wanted, (14, 14 + more))):
                if time.time() > end:
                    raise Fail(f"{name} at {shown} is {look_now(handle).size}, not {wanted}, from {begins}")
                time.sleep(0.1)
        time.sleep(0.5)
        if percent == 100:
            usual_texts = texts()
    larger = texts()
    true(f"small texts and headings are larger too: {usual_texts}, {larger}", len(larger) >= 2 and all(high >= 1.25 * usual_texts[name] for name, high in larger.items()))
    left, top, right, bottom = look_now(pane.handle).area
    resize(pane.handle, 20, 20, *look_now(pane.handle).size)
    left, top, right, bottom = look_now(pane.handle).area
    drag(right - 1, bottom - 1, left + 200, top + 200, steps=20)
    time.sleep(0.8)
    w, h = look_now(pane.handle).size
    true(f"{w} x {h} is 700 x 616", abs(w - 700) <= 4 and abs(h - 616) <= 4)
