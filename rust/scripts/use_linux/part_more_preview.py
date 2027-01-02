"""More of what comes after a capture: every button of a preview with its tip, other apps, dragging out, pins, the recent
captures, choosing the buttons, PDF, smaller files and changing stickers.

Many checks are those of Windows. What the buttons of a preview are is told by their tips, read from the screen.
"""
import contextlib
import importlib.util
import select
import tempfile

from base import *

_before = {name: one for name, one in sys.modules.items() if name.startswith("part_")}
_count = len(CHECKS)
_about = importlib.util.spec_from_file_location("own_more_editor", HERE / "part_more_editor.py")
more = importlib.util.module_from_spec(_about)
_about.loader.exec_module(more)
del CHECKS[_count:]
Spot, Desk, is_blue = more.Spot, more.Desk, more.is_blue
shown = more.private("preview")
cards, is_there = shown.cards, shown.is_there

STICKER, SMALLER = "Edit sticker", "Make smaller"


def answers(window, wide=96):
    """The place of the one at the right end, which says yes."""
    left, top, right, bottom = window.area
    return right - 24 - wide, bottom - 52, right - 24, bottom - 20


class Stickers:
    """The window for changing a sticker."""
    # Those without words, and how far they begin from the right end.
    ICONS = {"Fit to window": 160, "Undo": 112, "Redo": 64}

    def __init__(self, window):
        self.window = window

    def find(self, name, kind=None):
        left, top, right, bottom = self.window.area
        if name == "Save":
            area = answers(self.window)
            return Spot(area, is_off=not is_blue(area[0] + 6, area[1] + 16))
        if name in self.ICONS:
            start = right - self.ICONS[name]
            return Spot((start, top + 12, start + 40, top + 44))
        below = name in ("Outline", "Shadow", "Cancel", "Save as new")
        place = find_words(name, words((left + 4, bottom - 58, right - 124, bottom - 14) if below else (left + 4, top + 6, right - 4, top + 50)))
        if place is None:
            return None
        if name in ("Outline", "Shadow"):
            start, middle = place[0] - 48, (place[1] + place[3]) // 2
            return Spot((start, middle - 10, start + 40, middle + 10), is_on=is_blue(start + 8, middle))
        # Words of what cannot be pressed are nearly as dark, or as light, as what is around them.
        seen = pixels(screen(place))
        back = pixels(screen((place[0], place[1] - 3, place[0] + 1, place[1] - 2)))[0, 0]
        return Spot(place, is_off=abs(seen - back).max() < 130)


class Table(Desk):
    """`Desk` with the windows of this part, and with the menus of a preview, which open in the corner."""
    DRAWN = Desk.DRAWN | {STICKER: Stickers}

    def __init__(self, app):
        super().__init__(app)
        object.__setattr__(self, "known", None)

    def menu(self):
        # A menu is on top of the preview that it belongs to, and has rows of 32 in it.
        return [one for one in self.app.windows("OddSnap") if one.kind == "free" and 160 <= one.size[0] < 500 and (one.size[1] - 8) % 32 in (0, 9, 18, 27) and one.size[1] < 420
                and one.handle not in (self.known or ())]


def press(t, name):
    """A button of the newest preview, or of a window."""
    return shown.press(t, name)


class Canvas:
    """Where the sticker is in its editor."""

    def __init__(self, t):
        self.window = t.app.window(STICKER, 12)
        time.sleep(0.5)
        left, top, right, bottom = self.window.area
        wide, below = right - left, bottom - top - 72
        self.scale = min((wide - 48) / preview.W, (below - 56 - 48) / preview.H, 4)
        self.left, self.top = left + (wide - preview.W * self.scale) / 2, top + 56 + (below - 56 - preview.H * self.scale) / 2

    def at(self, x_, y):
        return round(self.left + x_ * self.scale), round(self.top + y * self.scale)

    def dab(self, x_, y, button="left"):
        click(*self.at(x_, y), button)
        time.sleep(0.1)


def previews_page(t):
    t.app.run("settings")
    window = t.app.window(SETTINGS, 12)
    resize(window.handle, 300, 20, 1100, 980)
    t.app.press("Previews", window=SETTINGS)
    wait("the page for previews", lambda: t.app.find("Reset layout", window=SETTINGS), 10)
    return window


def reach(t, name):
    part = t.app.part(name, window=SETTINGS)
    part.show()
    return t.app.part(name, window=SETTINGS)


def record(t, ending, area, seconds=1.5):
    """Records this, and gives its preview. The bar with Stop has no names here."""
    count = len(t.files(ending))
    keys("alt+shift+r")
    wait("the capture screen", t.app.overlay)
    time.sleep(0.3)
    drag(*area)
    wait("it records", lambda: subprocess.run(["pgrep", "-P", str(t.app.process.pid), "ffmpeg"], capture_output=True).stdout, 15)
    time.sleep(1 + seconds)
    keys("alt+shift+r")
    preview.whole_file(t, ending, count + 1, 25)
    return wait("its preview", lambda: next((one for one in cards(t) if one.size[1] >= 100), None), 12)


NAMES = [
    "how long it fades", "recent captures after each capture", "a PDF of a capture that is no file", "text in a PDF", "a smaller PNG and a smaller JPEG",
    "from the shelf to a spot that is taken", "bringing back a part of a sticker", "erasing a part of a sticker", "sixty steps back in the sticker editor", "zooming a sticker",
    "moving a zoomed sticker", "an outline and a shadow for a sticker", "a sticker without its picture", "a sticker that is no PNG",
]
with more.apart():
    preview = borrow("preview", NAMES, cards=cards, press=press, is_there=is_there, Motion=shown.Nothing, shot=screen, work_area=lambda: (0, 0, W, H),
                     put_away=lambda *_: let_go(), shell_folders=lambda: [], Canvas=Canvas, record=record, previews_page=previews_page, reach=reach)
_sticker_file = preview.sticker_file


def sticker_file(t, *names, source=True, **settings):
    # The checks before make the same sticker, and what they kept belongs to every file with these bytes.
    for kept in (DATA / "drawings").glob("*.sticker"):
        kept.unlink()
    return _sticker_file(t, *names, source=source, **settings)


preview.sticker_file = sticker_file
CLEAN, EXTRAS, SPOT, PINNED = preview.CLEAN, preview.EXTRAS, preview.SPOT, preview.PINNED
# Those that are off, each at its own place.
MORE = preview.MORE


def check(name, *covers, settings=None, buttons=None, **others):
    return shown.check(name, *covers, settings=CLEAN | {"ToastDurationSeconds": 20} | (settings or {}) | {"ToastButtons": buttons or {}}, **others)


TIPS = {
    "Close preview": "Close this preview", "Keep open": "Keep this preview in its corner", "Save preview": "Save this preview image", "Copy image": "Copy this preview image",
    "Open with": "Open this preview with another app", "Open in AI": "configured AI destination", "Delete file": "Delete the saved file", "Edit": "Draw on this capture",
    "Pin on top": "Float this capture above", "Upload": "Upload this capture", "Show in folder": "Show this file in", "Copy text": "Copy the text in this capture", "Print": "Print this capture",
    "Make smaller": "a copy that fits into", "Copy file path": "Copy where this file is saved", "Save as PDF": "Save a PDF of this capture",
}


def tip_at(t, window, slot, seconds=2.0):
    """The words of the tip at this spot of a preview, "" without one."""
    left, top, right, bottom = window.area
    across, down = SPOT[slot]
    x_ = (left + right) // 2 if across is None else left + across + 16 if across >= 0 else right + across + 16
    y = top + down + 16 if down >= 0 else bottom + down + 16
    move(700, 700)
    time.sleep(0.35)
    known = {one.handle for one in t.app.windows()}
    move((left + right) // 2, (top + bottom) // 2)
    time.sleep(0.2)
    move(x_ - 1, y), move(x_, y)
    end = time.time() + seconds
    while time.time() < end:
        new = [one for one in t.app.windows() if one.handle not in known]
        if new:
            time.sleep(0.2)
            return " ".join(word for word, _ in words(new[-1].area)) or "?"
        time.sleep(0.05)
    return ""


def is_button(said, name):
    """Whether this is the tip of that button."""
    wanted, said = bare(TIPS[name]), bare(said)
    if wanted in said:
        return True
    return any(difflib.SequenceMatcher(None, wanted, said[n:n + len(wanted)], autojunk=False).ratio() > 0.85 for n in range(max(1, len(said) - len(wanted) + 1)))


def buttons_at(t, window, wanted):
    """`wanted`: a name for each spot, or None where nothing has to be."""
    for slot, name in wanted.items():
        said = tip_at(t, window, slot, 2.5 if name else 1.4)
        true(f"at spot {slot} is {name}: its tip is {said!r}", is_button(said, name) if name else said == "")


def new_menu(t, act):
    """The menu that this opens."""
    known = {one.handle for one in t.app.windows()}
    act()
    found = wait("the menu", lambda: next((one for one in t.app.windows("OddSnap") if one.handle not in known and one.size[0] >= 160), None), 4)
    time.sleep(0.2)
    return found


def rows_of(t, menu):
    """How many rows it has, and what they say."""
    return (menu.size[1] - 8) // 32, words(menu.area)


# Time

@check("four seconds, shown and copied", "It stays 4 seconds by default", "Default: show the preview and copy", fresh=True)
def _(t):
    t.app.quit()
    file = DATA / "settings.json"
    now = json.loads(file.read_text(encoding="utf-8-sig"))
    for key in ("ToastDurationSeconds", "AfterCapture"):
        now.pop(key, None)
    file.write_text(json.dumps(now), encoding="utf-8")
    t.app.wanted = None
    t.app.launch()
    t.page.to_front()
    window = preview.shoot(t)
    lived = preview.life(window, time.time(), 8)
    true(f"it stayed {lived:.1f} seconds", 3.2 < lived < 5)
    same("copied", place_of(wait("a copied picture", copied_picture)), FREE)


@check("pointing at one that fades", "Pointing at it while it is closing brings it back", "A preview brought back that way closes when the mouse leaves",
       settings={"ToastFadeOutEnabled": True, "ToastFadeOutSeconds": 4, "ToastDurationSeconds": 2, "DisableAnimations": False})
def _(t):
    window = preview.shoot(t)
    began = time.time()
    move(700, 700)
    time.sleep(max(0.0, began + 4 - time.time()))
    # Two seconds are over, so it has to be on its way out now.
    move(*window.middle)
    time.sleep(4.5)
    true("it stays while pointed at", is_there(window))
    move(700, 700)
    lived = preview.life(window, time.time(), 7)
    true(f"it closed after {lived:.1f} seconds, with no new time before it fades", lived < 5)


# Buttons

@check("the buttons that are off at first", "Copy: off by default, bottom inner left", "Open with / Office: off by default, top inner left", "Delete: off by default, top inner right",
       "Edit: off by default, bottom center", "Close: on by default, top right", "Keep open: on by default, top left", "Save: on by default, bottom right", "AI: on by default, bottom left",
       "Pin on top: on by default, top center", "The Share button is hidden on Linux", "Seven extra buttons are off until added")
def _(t):
    window = preview.shoot(t)
    t.file()
    usual = {0: "Keep open", 3: "Close preview", 4: "Open in AI", 7: "Save preview", 8: "Pin on top"}
    buttons_at(t, window, usual | {1: None, 2: None, 5: None, 6: None, 9: None})
    preview.again(t, MORE)
    window = preview.shoot(t)
    t.file(count=2)
    buttons_at(t, window, usual | {1: "Open with", 2: "Delete file", 5: "Copy image", 9: "Edit", 6: None})


@check("ten buttons, each with its tip", "There are 10 spots: 5 at the top and 5 at the bottom", "The outer spots are 8 px in, the inner ones 48 px in", buttons=EXTRAS)
def _(t):
    window = preview.shoot(t)
    t.file()
    buttons_at(t, window, {0: "Keep open", 1: "Save as PDF", 2: "Show in folder", 3: "Close preview", 4: "Copy file path", 5: "Copy text", 6: "Print", 7: "Save preview", 8: "Upload", 9: "Make smaller"})


@check("ten buttons on the smallest preview", "It gets wider when many buttons share a row, so they never overlap", buttons=EXTRAS)
def _(t):
    window = preview.shoot(t, (300, 300, 340, 340))
    t.file()
    same("its width", window.size[0], 208)
    # Five of 32 in a row, with at least the space between two spots.
    buttons_at(t, window, {4: "Copy file path", 5: "Copy text", 9: "Make smaller", 6: "Print", 7: "Save preview"})


@check("buttons that need a file, by their tips", "The AI button only shows for a saved capture", settings={"SaveToFile": False, "SaveHistory": False})
def _(t):
    window = preview.shoot(t)
    time.sleep(1)
    buttons_at(t, window, {4: None, 7: "Save preview"})
    preview.again(t)
    window = preview.shoot(t)
    t.file()
    buttons_at(t, window, {4: "Open in AI"})


@check("extra buttons without a file", "Upload, Show in folder, Make smaller and Copy file path need a saved file", settings={"SaveToFile": False, "SaveHistory": False}, buttons=EXTRAS)
def _(t):
    window = preview.shoot(t)
    time.sleep(1)
    buttons_at(t, window, {8: None, 2: None, 9: None, 4: None, 5: "Copy text", 6: "Print", 1: "Save as PDF"})


@check("the file is gone while its preview is open", "Delete only shows while the file is on disk", "A click when the file is gone shows a \"missing\" message", buttons=MORE)
def _(t):
    window = preview.shoot(t)
    file = t.file()
    buttons_at(t, window, {2: "Delete file"})
    file.unlink()
    buttons_at(t, window, {2: None, 7: "Save preview"})
    click(*window.middle)
    true("why", "no longer on disk" in t.app.message("File missing"))


@check("the cross of a message", "Text messages have their own X, if the Close button is on", buttons=EXTRAS)
def _(t):
    def cross(message):
        """Whether there is something at the right end. It is there all the time."""
        left, top, right, bottom = message.area
        move(700, 700)
        time.sleep(0.4)
        seen = pixels(screen((right - 40, top + 10, right - 10, top + 38))).astype(int)
        return (abs(seen - seen[0, 0]).max(axis=-1) > 60).sum() > 10

    preview.shoot(t)
    t.file()
    press(t, "Copy file path")
    t.app.message("Path copied")
    message = cards(t)[0]
    true("it has one", cross(message))
    press(t, "Close notification")
    preview.gone(message)
    preview.again(t, EXTRAS | {"ShowClose": False})
    preview.shoot(t)
    t.file(count=2)
    press(t, "Copy file path")
    t.app.message("Path copied")
    true("none when the button is off", not cross(cards(t)[0]))


@check("broken extra buttons", "Broken or doubled extra buttons in the settings file are dropped", buttons={"Extra": {"Print": 7, "Pdf": 99, "Nothing": 1, "Folder": 5, "CopyPath": 5, "Upload": 2}})
def _(t):
    window = preview.shoot(t)
    t.file()
    buttons_at(t, window, {7: "Save preview", 2: "Upload", 1: None})
    said = tip_at(t, window, 5)
    true(f"one of the two at the same spot: {said!r}", is_button(said, "Show in folder") or is_button(said, "Copy file path"))


@check("a changed layout and the open preview", "A changed button layout applies at once to open previews", "A picture of the preview shows every button in its spot", "A click picks a button up, and a click on a spot puts it there",
       "Free spots only show while a button is being moved", "The shelf lists every button that is off", "A reset button brings back the standard layout")
def _(t):
    window = preview.shoot(t)
    press(t, "Keep open")
    previews_page(t)
    reach(t, "Save button")
    places = {name: t.app.part(f"{name} button", window=SETTINGS).middle for name in ("Close", "Keep open", "Save", "AI redirect", "Pin on top")}
    true(f"left to right and top to bottom: {places}", places["Keep open"][0] < places["Pin on top"][0] < places["Close"][0] and places["AI redirect"][0] < places["Save"][0]
         and places["Close"][1] < places["Save"][1])
    names = [part.name for part in t.app.parts(SETTINGS)]
    same("what is on the shelf", [name for name in (*preview.OFF_USUALLY, *places) if f"{name}, not on the preview" in names], list(preview.OFF_USUALLY))
    same("free spots", preview.spots(t), [])
    preview.take(t, "Save button")
    wait("the free spots", lambda: {"top inner-left spot", "bottom center spot"} <= set(preview.spots(t)), 5)
    preview.take(t, "top inner-left spot")
    preview.buttons_are(t, SaveSlot=1, ShowSave=True)
    same("free spots after it", preview.spots(t), [])
    buttons_at(t, window, {1: "Save preview", 7: None})
    preview.take(t, "Reset layout")
    question = t.app.app.find("Reset", window=None, kind="button")
    if question:
        question.click()
    preview.buttons_are(t, SaveSlot=7, ShowSave=True)
    buttons_at(t, window, {7: "Save preview", 1: None})


@check("dragging the buttons in the settings", "Buttons can be dragged to another spot; it starts after 2 px", "Dropping a button on another one makes them trade places", "Dropping a button on the shelf takes it off the preview")
def _(t):
    previews_page(t)
    reach(t, "Save button")
    place = lambda name: t.app.part(name, window=SETTINGS).middle
    drag(*place("Save button"), *place("Close button"), steps=25)
    preview.buttons_are(t, SaveSlot=3, CloseSlot=7)
    # The free spot between the two at the bottom.
    ai, close_ = place("AI redirect button"), place("Close button")
    drag(*close_, (ai[0] + close_[0]) // 2, close_[1], steps=25)
    preview.buttons_are(t, CloseSlot=9)
    shelf = reach(t, "Copy, not on the preview")
    drag(*place("Close button"), *shelf.middle, steps=25)
    preview.buttons_are(t, ShowClose=False)
    t.app.part("Close, not on the preview", window=SETTINGS)


@check("a button from the shelf when every spot is taken", "If there is no free spot, the other button is hidden", buttons=EXTRAS)
def _(t):
    previews_page(t)
    preview.take(t, "Edit, not on the preview")
    preview.take(t, "Save button")
    preview.buttons_are(t, ShowEdit=True, EditSlot=7, ShowSave=False)
    t.app.part("Save, not on the preview", window=SETTINGS)


# Other apps

@check("the menu for other apps, and what closes it", "The Open with menu starts with \"Open with...\"", "The menu closes with Escape", "The menu closes with a click outside", "The preview stays open while the menu is open",
       settings={"ToastDurationSeconds": 2}, buttons=MORE)
def _(t):
    window = preview.shoot(t)
    t.file()
    menu = new_menu(t, lambda: press(t, "Open with or send to Office"))
    count, said = rows_of(t, menu)
    same("rows: Office is not there on Linux", count, 1)
    true(f"it says {said}", find_words("Open with...", said))
    time.sleep(3)
    true("the preview waits", is_there(window))
    keys("esc")
    wait("no menu after Esc", lambda: not is_there(menu))
    true("the preview is still there", is_there(window))
    menu = new_menu(t, lambda: press(t, "Open with or send to Office"))
    click(700, 700)
    wait("no menu after a click beside it", lambda: not is_there(menu))


PROGRAM = WORK / "bin" / "a-viewer"


def ask_open_with(t):
    menu = new_menu(t, lambda: press(t, "Open with or send to Office"))
    click(*menu.middle)


@check("the app of the user for a type", "It uses the app chosen in Settings for that file type", settings={"OpenWithApps": {".png": str(PROGRAM)}}, buttons=MORE)
def _(t):
    given = WORK / "given.txt"
    given.unlink(missing_ok=True)
    PROGRAM.parent.mkdir(parents=True, exist_ok=True)
    PROGRAM.write_text(f'#!/bin/sh\nprintf "%s\\n" "$@" > {given}\n', encoding="utf-8")
    PROGRAM.chmod(0o755)
    preview.shoot(t)
    file = t.file()
    ask_open_with(t)
    wait("the program got something", lambda: given.exists() and given.read_text().strip(), 8)
    same("what it got", given.read_text().splitlines(), [str(file)])
    true("the message", "a-viewer" in t.app.message("Open with"))


PORTAL_FOR_FILES = """<node><interface name="org.freedesktop.portal.OpenURI">
<method name="OpenFile"><arg type="s" direction="in"/><arg type="h" direction="in"/><arg type="a{sv}" direction="in"/><arg type="o" direction="out"/></method>
</interface></node>"""


@contextlib.contextmanager
def asks_for_a_program(t):
    """The part of the desktop that shows a window with programs. It writes down which file it is about."""
    asked = []

    def act(_bus, _sender, _path, _interface, _method, given, answer):
        files = answer.get_message().get_unix_fd_list()
        number = files.get(given.unpack()[1])
        asked.append((os.readlink(f"/proc/self/fd/{number}"), given.unpack()[2]))
        os.close(number)
        answer.return_value(GLib.Variant("(o)", ("/org/freedesktop/portal/desktop/request/use/1",)))

    about = Gio.DBusNodeInfo.new_for_xml(PORTAL_FOR_FILES).interfaces[0]
    number = t.desktop.bus.register_object("/org/freedesktop/portal/desktop", about, act, None, None)
    try:
        yield asked
    finally:
        t.desktop.bus.unregister_object(number)


@check("a chosen app that is gone", "A chosen app that is gone from disk is ignored", settings={"OpenWithApps": {".png": "/nowhere/at all"}}, buttons=MORE)
def _(t):
    with asks_for_a_program(t) as asked:
        preview.shoot(t)
        file = t.file()
        ask_open_with(t)
        wait("the desktop is asked for a program", lambda: asked, 6)
        same("the file", asked[0][0], str(file))
        same("it always asks", asked[0][1].get("ask"), True)
        t.app.message("Open with")


@check("showing a file with a difficult name", "Show in folder opens the folder with the file selected", buttons=EXTRAS)
def _(t):
    preview.shoot(t)
    t.file().rename(CAPTURES / "shot (2).png")
    preview.again(t, EXTRAS, FileNameTemplate="a, b & c é")
    preview.shoot(t)
    file = wait("the new file", lambda: next((one for one in t.files() if one.name != "shot (2).png"), None))
    time.sleep(0.5)
    since = time.time()
    press(t, "Show in folder")
    from urllib.parse import unquote
    wait(f"the file manager shows {file.name}", lambda: any(unquote(one.files[0].removeprefix("file://")) == str(file) for one in t.desktop.heard("ShowItems", since)), 8)


# Dragging out

class DropWindow:
    """A window of another program that takes files, as https://freedesktop.org/wiki/Specifications/XDND says."""
    AREA = (1000, 150, 1300, 400)

    def __init__(self):
        self.files, self.contents, self.offered, self.entered, self.dropped, self.is_over = [], [], None, 0, 0, False
        self.ready, self.ends = threading.Event(), threading.Event()
        self.thread = threading.Thread(target=self.live, daemon=True)
        self.thread.start()
        true("the window for dropping opens", self.ready.wait(10))

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.ends.set()
        self.thread.join(5)

    @property
    def middle(self):
        return (self.AREA[0] + self.AREA[2]) // 2, (self.AREA[1] + self.AREA[3]) // 2

    def live(self):
        own = display.Display()
        name = own.intern_atom
        left, top, right, bottom = self.AREA
        window = own.screen().root.create_window(left, top, right - left, bottom - top, 0, X.CopyFromParent, override_redirect=True, background_pixel=0x40A060, event_mask=X.PropertyChangeMask)
        window.change_property(name("XdndAware"), name("ATOM"), 32, [5])
        window.map()
        window.raise_window()
        own.sync()
        self.ready.set()
        copying, source = name("XdndActionCopy"), None

        def say(what, *values):
            source.send_event(xevent.ClientMessage(window=source, client_type=name(what), data=(32, [window.id, *values, *[0] * (4 - len(values))])))
            own.flush()

        while not self.ends.is_set():
            if not own.pending_events():
                select.select([own.fileno()], [], [], 0.02)
                continue
            event = own.next_event()
            if event.type == X.SelectionNotify:
                found = window.get_full_property(name("USE_DROP"), X.AnyPropertyType)
                from urllib.parse import unquote
                lines = bytes(found.value).decode().splitlines() if found else []
                self.files = [unquote(line.removeprefix("file://")) for line in lines if line.startswith("file://")]
                # Read now: a temporary file may be gone later.
                self.contents = [Path(one).read_bytes() for one in self.files if Path(one).is_file()]
                say("XdndFinished", 1, copying)
                self.dropped, self.is_over = self.dropped + 1, False
            elif event.type == X.ClientMessage:
                what, data = own.get_atom_name(event.client_type), event.data[1]
                source = own.create_resource_object("window", data[0])
                if what == "XdndEnter":
                    self.entered, self.is_over = self.entered + 1, True
                elif what == "XdndPosition":
                    self.offered = own.get_atom_name(data[4])
                    say("XdndStatus", 1, 0, 0, copying)
                elif what == "XdndLeave":
                    self.is_over = False
                elif what == "XdndDrop":
                    window.convert_selection(name("XdndSelection"), name("text/uri-list"), name("USE_DROP"), data[2])
                    own.flush()
        window.destroy()
        own.close()


def drag_to(drop, x_, y):
    drag(x_, y, *drop.middle, release=False, steps=25)
    wait("it is over the window", lambda: drop.is_over)
    time.sleep(0.3)


@check("dragging a preview to another app", "Dragging more than 5 px takes the file out into another app, as a copy", "After the drop the preview closes", "A kept-open preview stays, so it can be dropped in several apps",
       "A cancelled drag puts it back")
def _(t):
    with DropWindow() as drop:
        window = preview.shoot(t)
        file = t.file()
        before = file.read_bytes()
        x_, y = window.middle
        # Less than that is a shaky click, not a drag. It is let go over nothing, so it stays.
        drag(x_, y, *drop.middle, release=False, steps=25)
        wait("it is over the window", lambda: drop.is_over)
        time.sleep(0.3)
        same("what may be done with it: only copying", drop.offered, "XdndActionCopy")
        for step in range(1, 12):
            move(drop.middle[0] - step * 40, drop.middle[1] + step * 50)
        wait("it left the window", lambda: not drop.is_over)
        time.sleep(0.2)
        mouse_up()
        time.sleep(0.6)
        same("dropped", drop.dropped, 0)
        true("it is still there", is_there(window))
        press(t, "Keep open")
        for count in (1, 2):
            drag_to(drop, x_, y)
            mouse_up()
            wait("the drop", lambda: drop.dropped == count)
            same("the file", drop.files, [str(file)])
            time.sleep(0.6)
            true("the kept one stays", is_there(window))
        press(t, "Let it close")
        drag_to(drop, x_, y)
        mouse_up()
        wait("the drop", lambda: drop.dropped == 3)
        preview.gone(window, 4)
        same("the file stays as it was", file.read_bytes(), before)


@check("dragging a picture that is no file", "An unsaved picture is dragged as a temporary PNG", "The temporary file is deleted when the preview closes", settings={"SaveToFile": False, "SaveHistory": False})
def _(t):
    folder = Path(tempfile.gettempdir())
    temporary = lambda: set(folder.glob("oddsnap_toast_drag_*.png"))
    before = temporary()
    with DropWindow() as drop:
        window = preview.shoot(t)
        drag_to(drop, *window.middle)
        mouse_up()
        wait("the drop", lambda: drop.dropped == 1)
        true(f"a PNG: {drop.files}", len(drop.files) == 1 and drop.files[0].endswith(".png"))
        same("what is in it", place_of(Image.open(io.BytesIO(drop.contents[0]))), FREE)
        preview.gone(window, 4)
    # The other app may still need that one. Without a drop nobody does.
    dropped = temporary() - before
    window = preview.shoot(t)
    move(*window.middle)
    wait("a file is made ready", lambda: temporary() - before - dropped)
    press(t, "Close preview")
    preview.gone(window)
    wait("it is deleted", lambda: not temporary() - before - dropped)


# Saving

@check("saving as every type from the preview", "It asks before overwriting")
def _(t):
    folder = WORK / "types"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir()
    for ending, kind in (("bmp", "BMP"), ("webp", "WEBP"), ("pdf", None)):
        preview.shoot(t)
        press(t, "Save preview")
        answer_file(t, folder / f"a.{ending}")
        t.app.message("Saved")
        if kind:
            with Image.open(folder / f"a.{ending}") as picture:
                same(f"the type of {ending}", picture.format, kind)
                same(f"the pixels of {ending}", place_of(picture), FREE)
        else:
            same("what is in the PDF", place_of(preview.Pdf(folder / "a.pdf").pictures[0]), FREE)
        t.app.calm()
    old = folder / "old.png"
    old.write_bytes(b"old")
    window = preview.shoot(t)
    press(t, "Save preview")
    file_dialog(t)
    keys("ctrl+a", "delete")
    write(str(old), 0.03)
    time.sleep(0.5)
    asks = lambda: t.app.app.find("Replace", "_Replace", "Overwrite")
    for _ in range(3):
        keys("enter")
        time.sleep(0.7)
        if asks():
            break
    true("it asks before it writes over that file", asks())
    same("nothing was written", old.read_bytes(), b"old")
    keys("esc")
    time.sleep(0.4)
    keys("esc")
    wait("the windows are gone", lambda: all(one.kind == "free" for one in t.app.windows()), 5)
    same("still nothing", old.read_bytes(), b"old")
    true("the preview is still there", is_there(window))


@check("saving in a folder that cannot be written", "A failed save shows why and says to choose another folder", errors=True)
def _(t):
    folder = WORK / "locked"
    folder.mkdir(exist_ok=True)
    folder.chmod(0o555)
    try:
        preview.shoot(t)
        press(t, "Save preview")
        answer_file(t, folder / "a.png")
        said = t.app.message("Save failed")
        true(f"what it says: {said}", "Choose another folder" in said)
        same("files", list(folder.iterdir()), [])
    finally:
        folder.chmod(0o755)


@check("the type in the window for a name", "The type picked in that window wins over the setting", settings={"AskForFileNameOnSave": True, "CaptureImageFormat": 1})
def _(t):
    file = WORK / "my name é.bmp"
    file.unlink(missing_ok=True)
    t.app.capture()
    t.take()
    answer_file(t, file)
    wait("the file", file.exists)
    time.sleep(0.4)
    with Image.open(file) as picture:
        same("its type", picture.format, "BMP")
        same("what is in it", place_of(picture), FREE)
    wait("it is in the history", lambda: any(row["file_path"] == str(file) for row in t.app.history()))


@check("what is on the clipboard after a capture", "A copied capture has the picture, and the file too when saved")
def _(t):
    preview.shoot(t)
    file = t.file()
    wait("a picture and a file", lambda: {"image/png", "text/uri-list"} <= set(clipboard_kinds()))
    same("the file", copied_files(), [str(file)])
    same("the picture", place_of(copied_picture()), FREE)
    preview.again(t, SaveToFile=False, SaveHistory=False)
    copy()
    preview.shoot(t)
    same("the picture without saving", place_of(wait("a copied picture", copied_picture)), FREE)
    same("files without saving", copied_files(), [])


# PDF and printing

@check("a tall picture as PDF from the editor", "Save as PDF asks where, with the capture's name and folder", "Pictures over 200 inches long become several pages", "See-through parts are white in the PDF")
def _(t):
    picture = Image.new("RGBA", (120, 19400), (200, 40, 40, 255))
    picture.paste((0, 0, 0, 0), (0, 0, 60, 100))
    picture.paste((20, 90, 200, 255), (0, 19250, 120, 19400))
    file = preview.made("tall one.png", picture)
    file.with_suffix(".pdf").unlink(missing_ok=True)
    preview.fill_history(t, [(file, 0)])
    t.app.run("open", str(file))
    window = t.app.window(EDITOR, 12)
    time.sleep(0.6)
    client = window.area[0], window.area[1], *window.size
    more.drawing.drawn_button(SimpleNamespace(client=client), "Save as PDF").click()
    dialog = file_dialog(t)
    field = wait("the field for a name", lambda: next((part for part in t.app.parts(dialog.title) if part.kind in ALSO["edit"] and part.is_shown), None))
    same("the name", field.text, "tall one.pdf")
    # In the folder of the capture, so that is enough. A window of the system can miss a key right after it came.
    for _ in range(3):
        keys("enter")
        if wait_or_not(lambda: not any(window.title == dialog.title for window in t.app.windows()), 4):
            break
    wait("the PDF beside the capture", file.with_suffix(".pdf").exists, 60)
    t.app.message("Saved", 20)
    pdf = preview.Pdf(file.with_suffix(".pdf"))
    same("the pages", pdf.pages, [(90.0, 14400.0), (90.0, 150.0)])
    same("the pictures", [one.size for one in pdf.pictures], [(120, 19200), (120, 200)])
    same("the see-through part and the one beside it", (pdf.pictures[0].getpixel((20, 50)), pdf.pictures[0].getpixel((90, 50))), ((255, 255, 255), (200, 40, 40)))
    same("the end", (pdf.pictures[1].getpixel((5, 40)), pdf.pictures[1].getpixel((5, 199))), ((200, 40, 40), (20, 90, 200)))


def printed(t, count=1):
    """What the viewer of the system was asked to open."""
    wait("a program is asked to open it", lambda: len(t.opened()) >= count, 15)
    from urllib.parse import unquote
    return preview.Pdf(unquote(t.opened()[-1].removeprefix("file://")))


@check("what is printed", "Print prints the full-size picture", "Right click: Print", buttons=EXTRAS)
def _(t):
    area = (100, 100, 1500, 700)
    preview.shoot(t, area)
    t.file()
    press(t, "Print")
    same("every pixel of the capture", place_of(printed(t).pictures[0]), area)
    t.app.calm()
    preview.pinned(t, preview.checks(), "to print.png")
    preview.pin_menu(t, "Print")
    true("the picture of the pin", is_like(printed(t, 2).pictures[0], preview.checks(), 0))
    true("the pin stays", t.app.windows(PINNED))


# Pinned captures

@check("pins of every kind of file", "A pin has no taskbar button", "Any picture file can be pinned", "Opens in the middle of the screen with the mouse", "Opens at real size, or at most 90% of the screen")
def _(t):
    for ending in ("png", "bmp", "webp"):
        window = preview.pinned(t, preview.checks(), f"pin.{ending}")
        preview.near("the middle of the screen", window.middle, (W // 2, H // 2))
        same("its size", window.size, (400, 240))
        true("no button in the taskbar", window.handle not in numbers(root(), "_NET_CLIENT_LIST") or atom("_NET_WM_STATE_SKIP_TASKBAR") in numbers(object_of(window.handle), "_NET_WM_STATE"))
        preview.away()
        if ending != "webp":
            true(f"every pixel of the {ending}", is_like(screen(window.area).crop((10, 10, 390, 230)), preview.checks().crop((10, 10, 390, 230)), by=0))
        click(*window.middle)
        keys("esc")
        t.app.no_window(PINNED)
    large = preview.pinned(t, preview.checks(3000, 1500), "large.png")
    preview.near("as wide as 90% of the screen", large.size, (W * 0.9, W * 0.45), 2)


@check("what the menu of a pin does", "Right click: Copy", "Right click: Actual size", "Right click: Close (", "Right click: Close all pinned captures")
def _(t):
    window = preview.pinned(t, preview.checks())
    home = window.area
    preview.pin_menu(t, "Copy")
    true("copied", is_like(wait("a copied picture", copied_picture), preview.checks(), by=0))
    move(*window.middle)
    wheel(3)
    true("larger", preview.pin_place(t)[2] - preview.pin_place(t)[0] > 500)
    preview.pin_menu(t, "Actual size")
    preview.near("its real size", preview.pin_place(t), home, 1)
    # A second one, beside it.
    click(*window.middle)
    keys(*["shift+up"] * 26, pause=0.02)
    second = preview.pinned(t, preview.checks(300, 200), "second.png")
    same("pins", len(t.app.windows(PINNED)), 2)
    preview.pin_menu(t, "Close", second)
    wait("one is left", lambda: len(t.app.windows(PINNED)) == 1)
    same("the other one is left", t.app.window(PINNED).size, (400, 240))
    preview.pinned(t, preview.checks(300, 200), "second.png")
    wait("two again", lambda: len(t.app.windows(PINNED)) == 2)
    preview.pin_menu(t, "Close all pinned captures")
    t.app.no_window(PINNED)


@check("a pin goes to the editor", "Right click: Edit, opens the editor and closes the pin", "Editing a pin whose file is gone edits the shown picture", "Editing such a pin never writes over its file, unless it is in the history")
def _(t):
    preview.pinned(t, preview.checks())
    file = preview.MADE / "pin.png"
    before = file.read_bytes()
    preview.pin_menu(t, "Edit")
    editor = t.app.window(EDITOR)
    t.app.no_window(PINNED)
    wait("the editor has the keyboard", lambda: front() == editor.handle, 3)
    time.sleep(0.4)
    keys("x")
    x_, y = editor.middle
    drag(x_ - 40, y - 30, x_ + 40, y + 30)
    keys("esc", "ctrl+s")
    new = preview.opened(t.file(seconds=10))
    same("the size of the new one", new.size, (400, 240))
    same("it was changed", new.convert("RGB").getpixel((200, 120)), (0, 0, 0))
    same("the file that was pinned", file.read_bytes(), before)
    t.app.calm()
    # A capture whose file is deleted while it is pinned.
    preview.shoot(t)
    capture = t.file(count=2)
    press(t, "Pin on top")
    pin = t.app.window(PINNED)
    capture.unlink()
    time.sleep(0.2)
    preview.pin_menu(t, "Edit", pin)
    editor = t.app.window(EDITOR)
    wait("the editor has the keyboard", lambda: front() == editor.handle, 3)
    time.sleep(0.4)
    copy()
    keys("ctrl+c")
    same("what the editor has", place_of(wait("a copied picture", copied_picture)), FREE)


# Recent captures

def recent_rows(t, menu):
    """What the rows of this menu say, from the top."""
    said, rows, y = words(menu.area), [], menu.area[1] + 4
    for _ in range(12):
        row = [word for word, area in said if y <= (area[1] + area[3]) // 2 < y + 32]
        if row:
            rows.append(more.Read(" ".join(row)))
        y += 32
    return rows


@check("the window for recent captures", "It is 400 x 640, at least 340 x 320, at most 520 wide", "It stays on top and is not in the taskbar", "Escape closes it (UI/RecentCapturesWindow.cs", "Minimizing hides it")
def _(t):
    window = preview.recent(t, [(file, 0) for file in preview.many(3)]).window
    frame = numbers(object_of(window.handle), "_NET_FRAME_EXTENTS") or [0] * 4
    whole = window.size[0] + frame[0] + frame[1], window.size[1] + frame[2] + frame[3]
    preview.near("its size", whole, (400, 640), 26)
    states = numbers(object_of(window.handle), "_NET_WM_STATE")
    true("on top", atom("_NET_WM_STATE_ABOVE") in states)
    true("not in the taskbar", atom("_NET_WM_STATE_SKIP_TASKBAR") in states)
    for asked, wanted in (((100, 100), (340, 320)), ((900, 700), (520, 700))):
        ask_window(window.handle, "_NET_MOVERESIZE_WINDOW", 0xF << 8 | 2 << 12, 900, 60, *asked)
        time.sleep(0.5)
        preview.near(f"its size after {asked}", t.app.window(RECENT).size, wanted, 26)
    click(*preview.Recent(t).row(0))
    keys("esc")
    t.app.no_window(RECENT)
    ask_window(preview.recent(t).window.handle, "WM_CHANGE_STATE", 3)
    t.app.no_window(RECENT)


@check("rows of the recent captures", "Double-click or Enter edits the capture", "The Delete key deletes, after asking", "The list updates by itself when history changes")
def _(t):
    def in_editor():
        window = t.app.window(EDITOR)
        time.sleep(0.4)
        copy()
        keys("ctrl+c")
        found = wait("a copied picture", copied_picture).convert("RGB").getpixel((0, 0))
        look_now(window.handle).close()
        t.app.no_window(EDITOR)
        return found

    files = preview.many(4)
    seen = preview.recent(t, [(file, 0) for file in files])
    click(*seen.row(1), times=2)
    same("two clicks open the second", in_editor(), (8, 90, 160))
    click(*seen.row(2))
    keys("enter")
    same("Enter opens the third", in_editor(), (16, 90, 160))
    # Delete, once with no and once with yes.
    click(*seen.row(0))
    keys("delete")
    t.app.window("Delete capture?")
    time.sleep(0.3)
    keys("esc")
    t.app.no_window("Delete capture?")
    true("the file is still there", files[0].exists())
    click(*seen.row(0))
    keys("delete")
    window = t.app.window("Delete capture?")
    time.sleep(0.3)
    left, top, right, bottom = answers(window)
    click((left + right) // 2, (top + bottom) // 2)
    wait("the file is gone", lambda: not files[0].exists())
    wait("and its row in the history", lambda: len(t.app.history()) == 3)
    time.sleep(0.5)
    click(*seen.row(0))
    same("the next one is the first now", preview.files_after("ctrl+c"), [files[1].name])
    # A new capture comes in at the top.
    t.app.run("fullscreen")
    new = t.file()
    wait("it is in the history", lambda: len(t.app.history()) == 4)
    time.sleep(0.7)
    click(*seen.row(0))
    same("the first is the new one", preview.files_after("ctrl+c"), [new.name])


@check("the menu of a recent capture", "Menu (right-click or ...): Edit, Pin on top, Copy, Copy file path, Show in folder, Open in default app, Open in AI, Delete",
       "Pin on top and Open in AI are not there for recordings", "Recordings are copied as a file")
def _(t):
    files = preview.many(1)
    video = preview.made_video("clip.mp4", 1)
    seen = preview.recent(t, [(files[0], 0), (video, 3)])
    everything = ["Edit", "Pin on top", "Copy", "Copy file path", "Show in folder", "Open in default app", "Open in", "Delete"]

    def opens(act, wanted):
        menu = new_menu(t, act)
        same("how many rows", (menu.size[1] - 8) // 32, len(wanted))
        rows = recent_rows(t, menu)
        true(f"the rows are {rows}", all(any(row == name or bare(str(row)).startswith(bare(name)) for row in rows) for name in wanted))
        return menu

    def choose(menu, wanted, name):
        """The line before the last row is 9 high."""
        click(menu.middle[0], menu.area[1] + 4 + 32 * wanted.index(name) + 16 if name != wanted[-1] else menu.area[3] - 20)
        time.sleep(0.3)

    opens(lambda: click(*seen.more(0)), everything)
    keys("esc")
    menu = opens(lambda: click(*seen.row(0), "right"), everything)
    choose(menu, everything, "Copy file path")
    wait("the path", lambda: copied_text() == str(files[0]))
    since = time.time()
    choose(new_menu(t, lambda: click(*seen.more(0))), everything, "Show in folder")
    shown.shown_in_folder(t, files[0], since)
    choose(new_menu(t, lambda: click(*seen.more(0))), everything, "Open in default app")
    wait("the program of the system gets it", lambda: any(Path(one).name == files[0].name or one.endswith("one%2000.png") for one in t.opened()))
    choose(new_menu(t, lambda: click(*seen.more(0))), everything, "Pin on top")
    same("the pin", t.app.window(PINNED).size, (200, 120))
    fewer = [name for name in everything if name not in ("Pin on top", "Open in")]
    menu = opens(lambda: click(*seen.more(1)), fewer)
    copy()
    choose(menu, fewer, "Copy")
    same("the copied recording", [Path(one).name for one in wait("a file", copied_files)], ["clip.mp4"])
    true(f"no picture: {clipboard_kinds()}", "image/png" not in clipboard_kinds())


@check("dragging a recent capture out", "Rows can be dragged into other apps", "It is always a copy, so the file stays")
def _(t):
    files = preview.many(3)
    seen = preview.recent(t, [(file, 0) for file in files])
    with DropWindow() as drop:
        drag_to(drop, *seen.row(1))
        same("what may be done with it: only copying", drop.offered, "XdndActionCopy")
        mouse_up()
        wait("the drop", lambda: drop.dropped == 1)
        same("the file", [Path(name).name for name in drop.files], [files[1].name])
    true("the file stays", files[1].exists())


@check("the buttons of the recent captures", "A button starts a new capture", "A menu next to it has Screenshot and Record", "A button opens the capture folder, and makes it if missing", "A button opens Settings", "A link opens the full history")
def _(t):
    seen = preview.recent(t, [(file, 0) for file in preview.many(2)])
    shutil.rmtree(CAPTURES, ignore_errors=True)
    since = time.time()
    click(*seen.at(-12 - 32 - 4 - 16, 24))
    wait("the folder is opened", lambda: any(one.rstrip("/").endswith(str(CAPTURES)) for one in t.opened()) or t.desktop.heard("ShowFolders", since))
    true("it was made", CAPTURES.is_dir())
    click(*seen.at(-12 - 16, 24))
    t.app.window(SETTINGS, 12).close()
    t.app.no_window(SETTINGS)
    click(*seen.at(-60, -42 + 16))
    t.app.window(SETTINGS, 12)
    wait("the page with the history", lambda: t.app.app.find("one 00.png", "Search history", "History category", window=SETTINGS), 12)
    t.app.window(SETTINGS).close()
    t.app.no_window(SETTINGS)
    corner = seen.at(8, 4)
    new = wait("the blue button", lambda: box_of(screen((*corner, *seen.at(-100, 44))), ACCENT, 12), 5)
    new = (corner[0] + new[0], corner[1] + new[1], corner[0] + new[2], corner[1] + new[3])
    # The arrow is its right end.
    menu = new_menu(t, lambda: click(new[2] - 14, (new[1] + new[3]) // 2))
    count, said = rows_of(t, menu)
    same("rows", count, 2)
    true(f"they are {said}", find_words("Screenshot", said) and find_words("Record", said))
    keys("esc")
    wait("the menu is gone", lambda: not is_there(menu))
    click(new[0] + 50, (new[1] + new[3]) // 2)
    wait("the capture screen", t.app.overlay)
    time.sleep(0.3)
    t.take()
    same("and a capture", place_of(t.picture()), FREE)


# Smaller files

@check("the limit for a smaller file", "Own limit in MB, at least 0.01 and under the size now", "Starts with the largest button up to 10 MB, or half the size", "Make smaller asks for a size and closes the preview",
       "It asks how large the file may be and saves a smaller copy", "It shows how large the file is now", "Buttons for 1, 5, 10, 25, 50, 100, 500 MB, only those under the size now", buttons=EXTRAS)
def _(t):
    content = preview.png(preview.noise(2300, 1800), 0)
    file = preview.make_smaller(t, content)
    said = t.app.text(SMALLER)
    true(f"it says the size: {said}", "It is 12.4 MB now" in said)
    sizes = [part for part in t.app.parts(SMALLER) if part.kind == "button" and part.is_shown and part.name.endswith(" MB")]
    same("buttons", [part.name for part in sorted(sizes, key=lambda part: part.left)], ["1 MB", "5 MB", "10 MB"])
    same("the limit", t.app.part("Megabytes", window=SMALLER).value, "10")
    for text, is_off in (("0.009", True), ("0.01", False), ("12.5", True), ("12.3", False), ("", True), ("many", True), ("-5", True)):
        preview.limit(t, text)
        same(f"no way to save with {text!r}", t.app.part("Save as new", window=SMALLER).has("disabled"), is_off)
    t.app.press("1 MB", window=SMALLER)
    same("after a button", t.app.part("Megabytes", window=SMALLER).value, "1")
    t.app.press("Save as new", window=SMALLER)
    t.app.no_window(SMALLER, 60)
    small = t.file("jpg")
    true(f"{small.name}: {small.stat().st_size} bytes", small.name == "shot-small.jpg" and small.stat().st_size <= 1_000_000)
    same("the old one", file.stat().st_size, len(content))
    # One that no button is for.
    t.app.calm()
    file.unlink()
    content = preview.png(preview.noise(400, 300), 0)
    preview.make_smaller(t, content)
    preview.near("half of it", (float(t.app.part("Megabytes", window=SMALLER).value),), (len(content) / 2_000_000,), 0.006)


@check("a recording that is made smaller", "A smaller recording is added to the history and says \"Recording saved\"", "Closing the window stops the work", settings={"RecordingFormat": 1}, buttons=EXTRAS)
def _(t):
    content = preview.made_video("large.mp4", 25, "1280x720", "3M")
    true(f"{content.stat().st_size} bytes", content.stat().st_size > 6_000_000)
    working = lambda: [one for one in subprocess.run(["pgrep", "-x", "ffmpeg"], capture_output=True, text=True).stdout.split()]
    file = preview.make_smaller(t, content)
    folder = set(file.parent.iterdir())
    t.app.press("5 MB", window=SMALLER)
    t.app.press("Save as new", window=SMALLER)
    wait("it works on it", working, 20, 0.05)
    t.app.press("Cancel", window=SMALLER)
    t.app.no_window(SMALLER)
    wait("nothing works on it any more", lambda: not working(), 5)
    time.sleep(1)
    same("new files after closing it", set(file.parent.iterdir()) - folder, set())
    # And once to the end.
    t.app.calm()
    shutil.rmtree(CAPTURES, ignore_errors=True)
    new = preview.make_smaller(t, content)
    t.app.press("5 MB", window=SMALLER)
    t.app.press("Save as new", window=SMALLER)
    said = t.app.message("Recording saved", 120)
    small = new.with_name(f"{new.stem}-small.mp4")
    true(f"{said!r} has the name", small.name in said)
    true(f"{small.stat().st_size} bytes", 100_000 < small.stat().st_size <= 5_000_000)
    same("the old one", new.stat().st_size, content.stat().st_size)
    wait("it is in the history", lambda: any(row["file_path"] == str(small) for row in t.app.history()))


# Stickers

@check("how large the brush is", "Brush size 6 to 240, 44 to start", "Ctrl and wheel changes the brush by 15%", "[ and ] change the brush by 20%")
def _(t):
    file, canvas = preview.sticker_file(t)

    def paint(y):
        canvas.dab(300, y)
        return y

    rows = [(paint(20), 44)]
    keys("]")
    rows.append((paint(52), 52.8))
    keys("[")
    move(*canvas.at(300, 85))
    key_down("ctrl")
    wheel(1)
    key_up("ctrl")
    rows.append((paint(85), 50.6))
    keys(*["["] * 25, pause=0.03)
    rows.append((paint(112), 6))
    keys(*["]"] * 25, pause=0.03)
    rows.append((paint(225), 240))
    now = preview.saved_sticker(t, file)
    for y, size in rows:
        preview.near(f"how wide the brush of {size} was", (preview.across(now[y, 202:, 3]),), (size / canvas.scale,), 2)


@check("closing the window of a sticker", "Closing with changes asks to discard", "Opening the same sticker again brings its window to the front")
def _(t):
    file, canvas = preview.sticker_file(t)
    before = file.read_bytes()
    t.page.to_front()
    t.app.run("open", str(file))
    wait("it is in front again", lambda: front() == canvas.window.handle, 4)
    same("windows", len(t.app.windows(STICKER)), 1)
    canvas.dab(300, 150)
    look_now(canvas.window.handle).close()
    t.app.window("Discard changes?")
    time.sleep(0.3)
    keys("esc")
    t.app.no_window("Discard changes?")
    true("it is still open", t.app.windows(STICKER))
    look_now(canvas.window.handle).close()
    question = t.app.window("Discard changes?")
    time.sleep(0.3)
    left, top, right, bottom = answers(question)
    click((left + right) // 2, (top + bottom) // 2)
    t.app.no_window(STICKER)
    same("the file", file.read_bytes(), before)
    # Without changes it does not ask.
    t.app.run("open", str(file))
    window = t.app.window(STICKER)
    time.sleep(0.3)
    window.close()
    t.app.no_window(STICKER)


@check("a sticker in a folder that cannot be written", "A failed save says \"Save failed\"", errors=True)
def _(t):
    file, canvas = preview.sticker_file(t)
    before = file.read_bytes()
    canvas.dab(300, 150)
    file.chmod(0o444)
    file.parent.chmod(0o555)
    try:
        keys("ctrl+s")
        t.app.message("Save failed", 12)
        true("what was painted is not lost", t.app.windows(STICKER))
        same("the file", file.read_bytes(), before)
    finally:
        file.parent.chmod(0o755)
        file.chmod(0o644)
    to_front(canvas.window.handle)
    now = preview.saved_sticker(t, file)
    same("the second time it works", tuple(now[150, 300]), (*preview.GREEN, 255))


@check("a sticker before anything is set up", "Missing setup shows a message with a button to the sticker settings", fresh=True)
def _(t):
    t.app.capture("sticker")
    t.take()
    t.app.message("Sticker setup needed", 12)
    same("files", t.files(), [])
    t.app.press_words("Open Sticker Settings")
    t.app.window(SETTINGS, 12)
    wait("the page for stickers", lambda: any(word in t.app.text(SETTINGS) for word in ("Download model", "Sticker provider", "Local engine")), 10)


for _one in CHECKS[_count:]:
    # The file for Windows sorts by it, and would move these when it is read again.
    vars(_one).pop("group", None)
more.dress(CHECKS[_count:], Table)
sys.modules.update(_before)
