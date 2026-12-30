"""OddSnap in a Linux desktop: its files, the clipboard, looks, windows, menus, text fields and the screen itself.

What a desktop has and this one has not is played here: a window for files of the portal, a manager for the clipboard, one
that puts windows together (`Together`), the settings of GNOME, KDE and XFCE, and screens of another kind.
"""
import contextlib
import importlib.util
import select
import struct
import tempfile
from urllib.parse import quote, unquote

import base
from base import *

# What other parts of here know, without their checks.
_count = len(CHECKS)
_about = importlib.util.spec_from_file_location("desktop_more_history", HERE / "part_more_history.py")
H = importlib.util.module_from_spec(_about)
_about.loader.exec_module(H)
del CHECKS[_count:]
O = H.private("more_overlay")
U = H.private("more_uploads")
S, P = U.S, H.previews
preview, Pane, mine, begin, is_saved, saved = P.preview, S.Pane, S.mine, S.begin, S.is_saved, S.saved
SWITCH, LIST, BUTTON, EDIT, TEXT = S.SWITCH, S.LIST, S.BUTTON, S.EDIT, S.TEXT

RED, GREEN, BLUE = (200, 40, 40), (30, 160, 60), (30, 60, 200)
BIN = WORK / "bin"
PORTAL_PLACE = "/org/freedesktop/portal/desktop"


# Stand-ins

@contextlib.contextmanager
def answers_with(name, text):
    """A program of the desktop, such as `gsettings`. `text` is a script of the shell."""
    file = BIN / name
    file.write_text(f"#!/bin/sh\n{text}\n", encoding="utf-8")
    file.chmod(0o755)
    try:
        yield
    finally:
        file.unlink()


def launch_as(t, desktop=None, **more):
    """Starts it as on this desktop. The next check gets the usual one again."""
    t.app.stop()
    t.app.wanted = None
    t.app.launch(**({"XDG_CURRENT_DESKTOP": desktop} if desktop else {}), **more)
    t.page.to_front()


class Own:
    """A window of another program. `states`, `kind`: as in _NET_WM_STATE and _NET_WM_WINDOW_TYPE. `shadow`: how wide the
    border is that it draws around itself, in another color."""

    def __init__(self, title, area, color, kind="NORMAL", states=(), shadow=0, free=False, screen_name=None):
        self.own = display.Display(screen_name)
        name, where_ = self.own.intern_atom, self.own.screen()
        left, top, right, bottom = area
        w, h = right - left + 2 * shadow, bottom - top + 2 * shadow
        dots = lambda color: color if isinstance(color, int) else color[0] << 16 | color[1] << 8 | color[2]
        window = where_.root.create_window(left - shadow, top - shadow, w, h, 0, X.CopyFromParent, override_redirect=free, background_pixel=dots((250, 220, 0)) if shadow else dots(color), event_mask=0)
        if shadow:
            window.create_window(shadow, shadow, right - left, bottom - top, 0, X.CopyFromParent, background_pixel=dots(color)).map()
            window.change_property(name("_GTK_FRAME_EXTENTS"), name("CARDINAL"), 32, [shadow] * 4)
        window.change_property(name("_NET_WM_NAME"), name("UTF8_STRING"), 8, title.encode())
        window.set_wm_name(title)
        window.change_property(name("_NET_WM_WINDOW_TYPE"), name("ATOM"), 32, [name(f"_NET_WM_WINDOW_TYPE_{kind}")])
        window.change_property(name("_MOTIF_WM_HINTS"), name("_MOTIF_WM_HINTS"), 32, [2, 0, 0, 0, 0])
        if states:
            window.change_property(name("_NET_WM_STATE"), name("ATOM"), 32, [name(f"_NET_WM_STATE_{state}") for state in states])
        # It says where it is, as a program does that a person has moved.
        window.set_wm_normal_hints(flags=1 | 2)
        window.map()
        self.own.sync()
        self.handle = window.id
        time.sleep(0.4)

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.own.close()
        time.sleep(0.2)


class Offer:
    """Something that another program copied: its kinds with their bytes. `asked` has every kind that somebody wanted. With
    `is_silent` it never gives an answer to what is in it."""

    def __init__(self, kinds, is_silent=False):
        self.kinds, self.is_silent, self.asked = kinds, is_silent, []
        self.ready, self.ends = threading.Event(), threading.Event()
        self.thread = threading.Thread(target=self.live, daemon=True)
        self.thread.start()
        true("it is copied", self.ready.wait(5))

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.ends.set()
        self.thread.join(5)

    def live(self):
        own = display.Display()
        name = own.intern_atom
        window = own.screen().root.create_window(0, 0, 1, 1, 0, X.CopyFromParent)
        window.set_selection_owner(name("CLIPBOARD"), X.CurrentTime)
        own.sync()
        self.ready.set()
        while not self.ends.is_set():
            if not own.pending_events():
                select.select([own.fileno()], [], [], 0.02)
                continue
            event = own.next_event()
            if event.type != X.SelectionRequest:
                continue
            kind, place = own.get_atom_name(event.target), event.property or event.target
            self.asked.append(kind)
            if kind == "TARGETS":
                event.requestor.change_property(place, name("ATOM"), 32, [name(one) for one in ("TARGETS", *self.kinds)])
            elif self.is_silent:
                continue
            elif kind in self.kinds:
                event.requestor.change_property(place, event.target, 8, self.kinds[kind])
            else:
                place = X.NONE
            event.requestor.send_event(xevent.SelectionNotify(time=event.time, requestor=event.requestor, selection=event.selection, target=event.target, property=place))
            own.flush()
        own.close()


def as_png(color, size=(200, 120)):
    file = io.BytesIO()
    Image.new("RGB", size, color).save(file, "PNG")
    return file.getvalue()


def as_list(*files):
    return "".join(f"file://{quote(str(file))}\r\n" for file in files).encode()


class Together:
    """Puts the windows together, as desktops do that have see-through ones. The X server does the work: every window has a
    picture of its own, and is copied to the screen. Meanwhile `flashes` gets the free windows that open: area, kind of window,
    rows of the outline, rows that take clicks, and how long it was there. `colors` has what was at `watched`, with the time."""

    def __init__(self, watched=None):
        self.watched, self.flashes, self.colors = watched, [], []
        self.ready, self.ends = threading.Event(), threading.Event()
        self.thread = threading.Thread(target=self.live, daemon=True)
        self.thread.start()
        true("somebody puts the windows together", self.ready.wait(5))

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.ends.set()
        self.thread.join(5)

    def live(self):
        from Xlib.ext import composite
        own = display.Display()
        base_ = own.screen().root
        own.composite_query_version()
        window = base_.create_window(0, 0, 1, 1, 0, X.CopyFromParent)
        window.set_selection_owner(own.intern_atom("_NET_WM_CM_S0"), X.CurrentTime)
        base_.composite_redirect_subwindows(composite.RedirectAutomatic)
        base_.change_attributes(event_mask=X.SubstructureNotifyMask)
        own.sync()
        self.ready.set()
        while not self.ends.is_set():
            while own.pending_events():
                event = own.next_event()
                if event.type == X.MapNotify and event.override:
                    with contextlib.suppress(Exception):
                        size, rows = event.window.get_geometry(), lambda kind: [(one.x, one.y, one.width, one.height) for one in event.window.shape_get_rectangles(kind).rectangles]
                        self.flashes.append(SimpleNamespace(handle=event.window.id, area=(size.x, size.y, size.x + size.width, size.y + size.height), outline=rows(0), clicks=rows(2), began=time.time(), ended=None))
                elif event.type in (X.UnmapNotify, X.DestroyNotify):
                    for one in self.flashes:
                        if one.handle == event.window.id and one.ended is None:
                            one.ended = time.time()
            if self.watched:
                with contextlib.suppress(Exception):
                    dots = base_.get_image(*self.watched, 1, 1, X.ZPixmap, 0xFFFFFFFF).data
                    self.colors.append((time.time(), (dots[2], dots[1], dots[0])))
            time.sleep(0.002)
        own.close()

    def of(self, area):
        return [one for one in self.flashes if one.area == tuple(area)]


FLASHES = {"DisableAnimations": False, "ShowCaptureMagnifier": False, "WindowDetection": 0}


def chooser(t, answer):
    """The window for files that a desktop has. `answer` gets what it was asked and gives a file, or None. Gives what was asked."""
    about = """<node><interface name="org.freedesktop.portal.FileChooser">
<method name="OpenFile"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="a{sv}" direction="in"/><arg type="o" direction="out"/></method>
<method name="SaveFile"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="a{sv}" direction="in"/><arg type="o" direction="out"/></method>
<property name="version" type="u" access="read"/></interface></node>"""
    asked = []

    def act(bus, sender, _path, _interface, method, given, reply):
        parent, title, options = given.unpack()
        one = SimpleNamespace(method=method, parent=parent, title=title, options=options)
        asked.append(one)
        place = f"{PORTAL_PLACE}/request/{sender[1:].replace('.', '_')}/{options.get('handle_token', 'none')}"
        reply.return_value(GLib.Variant("(o)", (place,)))
        file = answer(one)
        found = {"uris": GLib.Variant("as", [f"file://{quote(str(file))}"])} if file else {}
        bus.emit_signal(sender, place, "org.freedesktop.portal.Request", "Response", GLib.Variant("(ua{sv})", (0 if file else 1, found)))

    @contextlib.contextmanager
    def there():
        number = t.desktop.bus.register_object(PORTAL_PLACE, Gio.DBusNodeInfo.new_for_xml(about).interfaces[0], act, lambda *_: GLib.Variant("u", 4), None)
        try:
            yield asked
        finally:
            t.desktop.bus.unregister_object(number)
    return there()


# Files

@check("the window for files of the desktop comes first")
def _(t):
    file = WORK / "from the portal é.png"
    plain((500, 300), GREEN, file)
    with chooser(t, lambda asked: file) as asked:
        t.app.tray("Open image...")
        editor = Editor(t, color=GREEN)
        same("what it was asked", [one.method for one in asked], ["OpenFile"])
        kinds = [pattern for _, patterns in asked[0].options.get("filters", []) for _, pattern in patterns]
        true(f"PNG files can be chosen, in small and large letters: {kinds}", "*.[pP][nN][gG]" in kinds)
        true("there is no other window for files", all(window.title in (EDITOR, "OddSnap") for window in t.app.windows()))
        editor.window.close()
        t.app.no_window(EDITOR)
    with chooser(t, lambda asked: None) as asked:
        t.app.tray("Open image...")
        wait("it is asked", lambda: asked)
        time.sleep(1)
        same("windows after nothing was chosen", t.app.windows(), [])


@P.check("saving in the window for files of the desktop", settings={"AfterCapture": 1, "SaveToFile": False})
def _(t):
    folder = WORK / "saved there"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    with chooser(t, lambda asked: folder / "named by hand") as asked:
        preview.shoot(t)
        P.press(t, "Save preview")
        file = wait("the file, with an ending", lambda: next(iter(folder.glob("*")), None))
        same("what it was asked", asked[0].method, "SaveFile")
        true(f"a name is there already: {asked[0].options}", asked[0].options.get("current_name", "").endswith(".png"))
        same("its name", file.name, "named by hand.png")
        time.sleep(0.4)
        with Image.open(file) as picture:
            same("what is in it", place_of(picture), FREE)


@mine("saving over a file that is there", "Saving asks before it replaces a file")
def _(t):
    begin(t)
    file = WORK / "there already.json"
    file.write_text("old")
    pane = Pane(t, "General", large=False)
    question = lambda: next((part for part in t.app.parts() if part.kind == "button" and part.name.strip("_") == "Replace" and part.is_shown), None)
    for answer in ("Cancel", "Replace"):
        pane.see("Export settings", BUTTON).click()
        dialog = file_dialog(t)
        keys("ctrl+a", "delete")
        write(str(file), 0.03)
        time.sleep(0.5)
        for _ in range(2):
            if not question():
                keys("enter")
                time.sleep(0.8)
        replace = true("a question about the file", question())
        same("the file meanwhile", file.read_text(), "old")
        if answer == "Replace":
            replace.click()
            wait("the new file", lambda: file.read_text() != "old")
            true("the settings are in it", "HasCompletedSetup" in json.loads(file.read_text(encoding="utf-8-sig")))
            continue
        keys("esc")
        time.sleep(0.6)
        same("the file after no", file.read_text(), "old")
        if dialog.handle in [window.handle for window in t.app.windows()]:
            S.gone(t, dialog)


@P.check("a file manager that cannot select a file", "Show in folder selects the file if the file manager can; otherwise only the folder opens", "Linux: opens only the folder when the file manager cannot select", buttons=P.EXTRAS)
def _(t):
    name = "org.freedesktop.FileManager1"
    preview.shoot(t)
    file = t.file()
    since = time.time()
    P.press(t, "Show in folder")
    wait("the file is shown", lambda: any(unquote(one.files[0].removeprefix("file://")) == str(file) for one in t.desktop.heard("ShowItems", since)))
    same("no folder is opened", t.opened(), [])
    Gio.bus_unown_name(t.desktop.names[name])
    try:
        wait("no file manager can select", lambda: not t.desktop.owns(name))
        preview.again(t, P.EXTRAS)
        preview.shoot(t)
        P.press(t, "Show in folder")
        wait("the folder opens", t.opened)
        same("what opens", [one.removeprefix("file://").rstrip("/") for one in t.opened()], [str(file.parent)])
    finally:
        t.desktop.names[name] = Gio.bus_own_name_on_connection(t.desktop.bus, name, Gio.BusNameOwnerFlags.REPLACE | Gio.BusNameOwnerFlags.ALLOW_REPLACEMENT, None, None)
        wait("it is there again", lambda: t.desktop.owns(name))


@P.check("printing makes a PDF, and old ones go", "Printing makes a PDF and opens it in the PDF viewer, which prints", "The print window of the system; the PDF viewer prints", buttons=P.EXTRAS)
def _(t):
    folder = Path(tempfile.gettempdir())
    old, new, other = folder / "OddSnap print old.pdf", folder / "OddSnap print new.pdf", folder / "OddSnap else.pdf"
    for file, hours in ((old, 25), (new, 23), (other, 60)):
        file.write_bytes(b"%PDF-1.4")
        os.utime(file, (time.time() - hours * 3600,) * 2)
    try:
        preview.shoot(t)
        P.press(t, "Print")
        same("what is in the PDF", place_of(P.printed(t).pictures[0]), FREE)
        file = Path(unquote(t.opened()[-1].removeprefix("file://")))
        same("where it is", (file.parent, file.name.startswith("OddSnap print "), file.suffix), (folder, True, ".pdf"))
        wait("the one of yesterday is gone", lambda: not old.exists())
        true("the one of today and what is something else stay", new.exists() and other.exists())
        same("windows of OddSnap: only the preview", len(t.app.windows()), 1)
    finally:
        for file in (old, new, other):
            file.unlink(missing_ok=True)


@P.check("printing without a place for the PDF", "A failed print shows \"Printing failed\"", buttons=P.EXTRAS, errors=True)
def _(t):
    launch_as(t, TMPDIR=str(WORK / "not there"))
    preview.shoot(t)
    P.press(t, "Print")
    # Under the mouse the message has a tip, which covers its title.
    move(300, 300)
    H.told(t, "Printing failed")
    same("what was opened", t.opened(), [])


@P.check("two files with one name in the trash", "Files can go to the Trash in the home folder; same names get a number", "Linux: a second file of the same name becomes \"name 2\" in the trash",
         "Linux: the trash knows where the file came from, so it can be restored", settings={"FileNameTemplate": "in ä trash"}, buttons=P.MORE)
def _(t):
    shutil.rmtree(TRASH, ignore_errors=True)
    names = ("in ä trash.png", "in ä trash 2.png")
    for n, area in enumerate((FREE, (400, 400, 700, 600))):
        window = preview.shoot(t, area)
        file = t.file()
        same("the name", file.name, names[0])
        P.press(t, "Delete file")
        wait("it is gone", lambda: not file.exists())
        kept = TRASH / "files" / names[n]
        wait(f"{names[n]} is in the trash", kept.exists)
        with Image.open(kept) as picture:
            same("what is in it", place_of(picture), area)
        said = dict(line.split("=", 1) for line in (TRASH / "info" / f"{names[n]}.trashinfo").read_text().splitlines() if "=" in line)
        same("where it was", unquote(said["Path"]), str(file))
        true(f"the address has no letters that are not allowed: {said['Path']}", said["Path"].isascii() and " " not in said["Path"])
        then = time.mktime(time.strptime(said["DeletionDate"], "%Y-%m-%dT%H:%M:%S"))
        true("when it was deleted", abs(then - time.time()) < 20)
        if P.is_there(window):
            t.app.calm()


# The clipboard

@check("a capture is copied as a picture and a file", "Picture and saved file are copied together (OddSnap.Desktop/Services/ClipboardService.cs:22", settings={"AfterCapture": 1})
def _(t):
    t.app.capture()
    t.take()
    file = t.file()
    same("the picture", place_of(wait("a copied picture", copied_picture)), FREE)
    same("the file", copied_files(), [str(file)])
    same("the file for file managers", (_from("x-special/gnome-copied-files") or b"").decode().splitlines()[0], "copy")


def _from(kind):
    return subprocess.run(["xclip", "-selection", "clipboard", "-o", "-t", kind], capture_output=True, timeout=8).stdout


@P.check("text and files are copied", "Text can be copied", "Files can be copied", buttons=P.EXTRAS)
def _(t):
    preview.shoot(t)
    file = t.file()
    P.press(t, "Copy file path")
    wait("the path", lambda: copied_text() == str(file))
    true("programs that want simple text get it too", _from("STRING").decode("latin-1") == str(file) and "text/plain;charset=utf-8" in [kind.lower() for kind in clipboard_kinds()])
    t.app.calm()
    video = preview.made_video("copied é.mp4", 1)
    shown = preview.recent(t, [(video, 3)])
    click(*shown.row(0))
    same("the copied file", preview.files_after("ctrl+c"), [video.name])


@check("a copied file comes before the picture beside it", "A copied picture file is preferred over the copied pixels", "Reading a picture tries a copied picture file first, then the picture")
def _(t):
    file = WORK / "the file.png"
    plain((300, 200), GREEN, file)
    with Offer({"image/png": as_png(RED), "text/uri-list": as_list(file)}):
        t.app.run("pin-copied")
        window = t.app.window(P.PINNED)
        same("the file is pinned", (window.size, is_near(color_at(*window.middle), GREEN)), ((300, 200), True))
        click(*window.middle), keys("esc")
        t.app.no_window(P.PINNED)
    with Offer({"image/png": as_png(RED), "text/uri-list": as_list(WORK / "gone.png")}):
        t.app.run("pin-copied")
        window = t.app.window(P.PINNED)
        same("the picture, when the file is gone", (window.size, is_near(color_at(*window.middle), RED)), ((200, 120), True))


@check("a copied file that only has the name of a picture", "A copied file only counts as a picture if it can really be read as one")
def _(t):
    file = WORK / "only a name.png"
    names = lambda: [row.name for row in t.app.rows()]
    for content, wanted in ((as_png(RED), True), (b"these are words", False)):
        file.write_bytes(content)
        with Offer({"text/uri-list": as_list(file)}):
            same(f"the menu offers it with {content[:15]}", "Edit copied image" in names(), wanted)


@check("the menu does not load what is copied", "The check for a picture does not load it")
def _(t):
    with Offer({"image/png": as_png(RED)}) as offer:
        true("the menu offers it", "Edit copied image" in [row.name for row in t.app.rows()])
        same("what was asked for", set(offer.asked), {"TARGETS"})
        t.app.run("paste")
        t.app.window(EDITOR)
        true("it is loaded when it is needed", "image/png" in offer.asked)


@check("a program that does not give what is copied", "Says \"The clipboard is busy or unavailable. Try again in a moment.\"", errors=True)
def _(t):
    with Offer({"image/png": as_png(RED)}, is_silent=True):
        began = time.time()
        t.app.run("paste", wait_for=False)
        t.app.says("The clipboard is busy or unavailable", seconds=12)
        true("it waited a moment", 2 < time.time() - began < 11)
        same("no editor", t.app.windows(EDITOR), [])


@check("the clipboard after OddSnap ended", "A copy stays after OddSnap closes where the system allows it", settings={"AfterCapture": 1})
def _(t):
    kept, ready, ends = {}, threading.Event(), threading.Event()

    def manager():
        """Keeps what is copied, as https://freedesktop.org/wiki/ClipboardManager says."""
        own = display.Display()
        name = own.intern_atom
        window = own.screen().root.create_window(0, 0, 1, 1, 0, X.CopyFromParent)
        window.set_selection_owner(name("CLIPBOARD_MANAGER"), X.CurrentTime)
        own.sync()
        ready.set()
        while not ends.is_set():
            if not own.pending_events():
                select.select([own.fileno()], [], [], 0.02)
                continue
            event = own.next_event()
            if event.type == X.SelectionRequest and own.get_atom_name(event.target) == "SAVE_TARGETS":
                kept["asked"] = True
                event.requestor.send_event(xevent.SelectionNotify(time=event.time, requestor=event.requestor, selection=event.selection, target=event.target, property=event.property))
                own.flush()
        own.close()

    thread = threading.Thread(target=manager, daemon=True)
    thread.start()
    true("the manager is there", ready.wait(5))
    try:
        t.app.capture()
        t.take()
        same("what is copied", place_of(wait("a copied picture", copied_picture)), FREE)
        wait("the manager is asked to keep it", lambda: kept.get("asked"))
        png = _from("image/png")
        t.app.quit()
        with Offer({"image/png": png}):
            same("what is there without OddSnap", place_of(copied_picture()), FREE)
    finally:
        ends.set()
        thread.join(5)
        t.app.wanted = None


# The icon and its menu

TIPS = [
    "OddSnap - Click to capture, right-click for menu", "OddSnap - Click for history, right-click for menu", "OddSnap - Click for full screen capture, right-click for menu", "OddSnap - Click to record, right-click for menu",
    "OddSnap - Click for scroll capture, right-click for menu", "OddSnap - Click for settings, right-click for menu", "OddSnap - Click for menu", "OddSnap - Right-click for menu",
]


@mine("the tip and the menu of the icon change with the settings", "The tip says what a click does, in the chosen language", "The menu is made again each time, so language, shortcuts and recording are right")
def _(t):
    def tip():
        t.app.rows()
        return t.app.icon("ToolTip")[2]

    file = DATA / "settings.json"

    def change(**new):
        now = json.loads(file.read_text(encoding="utf-8-sig")) | new
        other = file.with_name("next.json")
        other.write_text(json.dumps(now), encoding="utf-8")
        other.replace(file)
        # What changed in the file counts from the next command on.
        t.page.to_front()
        t.app.capture()
        keys("esc")
        t.app.no_overlay()

    begin(t)
    for number, text in enumerate(TIPS):
        change(TrayLeftClickAction=number)
        wait(f"the tip {text!r}", lambda: tip() == text)
    for code in ("de", "ja"):
        own = S.second.translated(code, TIPS[2])
        true(f"it is another text in {code}", own != TIPS[2])
        change(TrayLeftClickAction=2, InterfaceLanguage=code)
        wait(f"the tip in {code}", lambda: tip() == own)
        wait(f"the menu in {code}", lambda: {S.second.translated(code, name) for name in ("Settings", "Quit")} <= {row.name for row in t.app.rows()})
    change(InterfaceLanguage="en", HotkeyModifiers=7, HotkeyKey=0x4B)
    wait("the new shortcut in the menu", lambda: any(row.name == "Rectangle select" and "Ctrl+Alt+Shift+K" in row.label for row in t.app.rows()))


@check("the desktop draws the menu of the icon", "The menu is drawn by the system", "Icons in the tray menu")
def _(t):
    t.app.rows()
    _, (_, about, rows) = t.app.about_menu("GetLayout", GLib.Variant("(iias)", (0, -1, [])))
    true("it has rows", len(rows) > 10)
    for number, row, _ in rows:
        true(f"the row {row} has no icon", not {"icon-name", "icon-data"} & set(row))
    same("windows of OddSnap", t.app.windows(), [])
    same("where the desktop finds it", t.app.icon("Menu"), "/MenuBar")


@mine("the names of the keys", "The Windows key is called Super", "Redo is shown as Ctrl+Shift+Z")
def _(t):
    begin(t, {"HotkeyModifiers": 12, "HotkeyKey": 0x53})
    row = next(row for row in t.app.rows() if row.name == "Rectangle select")
    true(f"the menu says {row.label!r}", "Super" in row.label and "Win" not in row.label)
    keys("win+shift+s")
    wait("it works", t.app.overlay)
    keys("esc")
    t.app.no_overlay()
    file = WORK / "for the tip.png"
    plain((600, 400), BLUE, file)
    editor = Editor(t, file, BLUE)
    left, _, _, bottom = editor.window.area
    # Undo and Redo only have tips while they do something.
    editor.tool("Rectangle")
    editor.drag(100, 100, 200, 200)
    keys("ctrl+z")
    move(left + 78, bottom - 32), move(left + 80, bottom - 32)
    # The editor draws it itself.
    wait("the tip of Redo with its keys", lambda: "ctrlshiftz" in bare(" ".join(word for word, _ in words((left + 4, bottom - 100, left + 300, bottom - 56)))), 4)
    before = screen(editor.picture)
    keys("ctrl+shift+z")
    time.sleep(0.4)
    true("and that does it again", differs(screen(editor.picture), before) > 0.001)
    keys("ctrl+z")


# Where files are

@check("where files are on a usual desktop", "Settings, logs and extra parts: OddSnap in the user's app data", "Captures: OddSnap in Pictures; history: OddSnap History in Pictures", "File is settings.json in the OddSnap folder of the user's app data")
def _(t):
    t.app.quit()
    base_ = WORK / "home of somebody"
    shutil.rmtree(base_, ignore_errors=True)
    (base_ / ".config" / "OddSnap").mkdir(parents=True)
    file = base_ / ".config" / "OddSnap" / "settings.json"
    file.write_text(json.dumps({key: value for key, value in USUAL.items() if key != "SaveDirectory"} | {"TrayLeftClickAction": 7}), encoding="utf-8")
    t.app.wanted = None
    t.app.launch(HOME=str(base_))
    try:
        same("the settings are read there", t.app.icon("ToolTip")[2], TIPS[7])
        t.page.to_front()
        t.app.capture()
        t.take()
        captured = wait("a capture in Pictures", lambda: next(iter((base_ / "Pictures" / "OddSnap").rglob("*.png")), None))
        time.sleep(0.4)
        with Image.open(captured) as picture:
            same("what is in it", place_of(picture), FREE)
        wait("the history", (base_ / "Pictures" / "OddSnap History" / "history.db").exists)
        true("the logs are beside the settings", list((file.parent / "logs").glob("*.log")))
    finally:
        t.app.stop()


@check("the folder for pictures has another name")
def _(t):
    t.app.quit()
    base_ = WORK / "home in german"
    shutil.rmtree(base_, ignore_errors=True)
    (base_ / ".config" / "OddSnap").mkdir(parents=True)
    (base_ / ".config" / "user-dirs.dirs").write_text('XDG_PICTURES_DIR="$HOME/Bilder"\n')
    (base_ / ".config" / "OddSnap" / "settings.json").write_text(json.dumps({key: value for key, value in USUAL.items() if key != "SaveDirectory"}), encoding="utf-8")
    t.app.wanted = None
    t.app.launch(HOME=str(base_))
    try:
        t.page.to_front()
        t.app.capture()
        t.take()
        wait("a capture in Bilder", lambda: next(iter((base_ / "Bilder" / "OddSnap").rglob("*.png")), None))
        true("nothing in Pictures", not (base_ / "Pictures" / "OddSnap").exists())
    finally:
        t.app.stop()


@check("the settings of the older app", "Without a file, older settings from app data are copied: OddSnap first, then Yoink")
def _(t):
    t.app.quit()
    base_ = WORK / "home of yoink"
    shutil.rmtree(base_, ignore_errors=True)
    old, new = base_ / ".config" / "Yoink" / "settings.json", base_ / ".config" / "OddSnap" / "settings.json"
    old.parent.mkdir(parents=True)
    old.write_text(json.dumps(USUAL | {"TrayLeftClickAction": 6}), encoding="utf-8")
    t.app.wanted = None
    try:
        t.app.launch(HOME=str(base_))
        same("they count", t.app.icon("ToolTip")[2], TIPS[6])
        wait("they are copied", new.exists)
        same("what is copied", json.loads(new.read_text(encoding="utf-8-sig"))["TrayLeftClickAction"], 6)
        true("the old ones stay", old.exists())
        t.app.quit()
        # From now on its own come first.
        new.write_text(json.dumps(USUAL | {"TrayLeftClickAction": 5}), encoding="utf-8")
        t.app.launch(HOME=str(base_))
        same("its own come first", t.app.icon("ToolTip")[2], TIPS[5])
    finally:
        t.app.stop()


@check("a portable copy", "Portable copy keeps it in an \"OddSnap\" folder next to the app", "That folder is \"OddSnap Data\" when the program itself has that name", "A portable copy never takes the settings of an installed one")
def _(t):
    t.app.quit()
    usual, there = t.app.program, WORK / "copy" / "target" / "release"
    shutil.rmtree(WORK / "copy", ignore_errors=True)
    shutil.copytree(Path(usual).parent, there)
    # Those of the installed one.
    (DATA / "settings.json").write_text(json.dumps(USUAL | {"TrayLeftClickAction": 5}), encoding="utf-8")
    mine_ = {key: value for key, value in USUAL.items() if key != "SaveDirectory"} | {"TrayLeftClickAction": 4}
    t.app.wanted = None
    try:
        for name, folder in (("snap", "OddSnap"), ("OddSnap", "OddSnap Data")):
            program = there / name
            # The one that is tried can have this name itself, and then the folder has another.
            (there / "OddSnap").unlink(missing_ok=True)
            shutil.copy2(usual, program)
            t.app.program = str(program)
            t.app.launch()
            true(f"{name} does not take the settings of the other one", t.app.setup())
            t.app.stop()
            # It is only made when there is something to save.
            (there / folder).mkdir(exist_ok=True)
            (there / folder / "settings.json").write_text(json.dumps(mine_), encoding="utf-8")
            t.app.launch()
            same("its own settings count", t.app.icon("ToolTip")[2], TIPS[4])
            t.page.to_front()
            t.app.capture()
            t.take()
            wait("a capture beside it", lambda: next(iter((there / "Screenshots").rglob("*.png")), None))
            t.app.stop()
            shutil.rmtree(there / "Screenshots")
            shutil.rmtree(there / folder)
            program.unlink()
        same("the settings of the installed one", t.app.settings()["TrayLeftClickAction"], 5)
    finally:
        t.app.stop()
        t.app.program = usual
        shutil.rmtree(WORK / "copy", ignore_errors=True)


# Types and sizes of files

@check("types of pictures", "PNG (default)", "WebP always works without a download", "See-through parts become white in JPG and BMP")
def _(t):
    for n, (kind, ending) in enumerate(((None, "png"), (3, "webp"), (1, "jpg"), (2, "bmp"))):
        t.app.start(O.QUIET | ({} if kind is None else {"CaptureImageFormat": kind}))
        shutil.rmtree(CAPTURES, ignore_errors=True)
        t.page.to_front()
        t.app.capture()
        tool("Freeform select")
        O.outline((600, 400), (800, 700), (400, 700))
        mouse_up()
        t.app.no_overlay()
        picture = t.picture(ending)
        same("the type", picture.format, {"png": "PNG", "webp": "WEBP", "jpg": "JPEG", "bmp": "BMP"}[ending])
        corner = picture.convert("RGBA").getpixel((6, 6))
        if ending in ("jpg", "bmp"):
            true(f"the corner of the {ending} is white: {corner}", min(corner) > 235)
        else:
            same(f"the corner of the {ending} can be seen through", corner[3], 0)


@mine("the lists for size and quality", "JPG quality choices: 100, 90, 85, 75, 60", "Max picture size: Original, 2160, 1440, 1080, 720 or 480 on the long side", "Max file size: any (default), 1, 5, 10, 25, 50, 100 or 500 MB")
def _(t):
    begin(t, {"CaptureImageFormat": 1})
    pane = Pane(t, "Capture")
    for name, key, numbers_, usual in (("JPG quality", "JpegQuality", (100, 90, 85, 75, 60), None), ("Max image size", "CaptureMaxLongEdge", (0, 2160, 1440, 1080, 720, 480), None), ("Max file size", "MaxScreenshotMegabytes", (0, 1, 5, 10, 25, 50, 100, 500), 0)):
        if usual is not None:
            same(f"{key} at first", saved(t, key) or 0, usual)
        before = {part.path for part in pane.read()}
        pane.see(name, LIST).click()
        time.sleep(0.5)
        rows = [part.name for part in t.app.parts(SETTINGS) if part.kind == "label" and part.path not in before and part.is_shown and part.name]
        rows = list(dict.fromkeys(rows))
        same(f"how many choices {name} has: {rows}", len(rows), len(numbers_))
        for number, row in zip(numbers_, rows):
            true(f"{row!r} says {number}", re.search(rf"(?<!\d){number}(?!\d)", row) if number else not re.search(r"\d", row))
        keys("esc")
        time.sleep(0.3)
        # From the last, so that every one is a change.
        for place in reversed(range(len(numbers_))):
            pane.see(name, LIST).click()
            time.sleep(0.4)
            keys("home", *["down"] * place, "enter", pause=0.04)
            is_saved(t, key, numbers_[place])


@check("the longest side of a picture, also with a strange number", "A size from the settings file is kept between 128 and 16384")
def _(t):
    for given, area, wanted in ((480, (300, 300, 1100, 900), (480, 360)), (5, (300, 300, 1100, 700), (128, 64)), (99999, (300, 300, 1100, 700), (800, 400))):
        t.app.start({"CaptureMaxLongEdge": given})
        shutil.rmtree(CAPTURES, ignore_errors=True)
        t.page.to_front()
        t.app.capture()
        t.take(area)
        same(f"the size with {given}", t.picture().size, wanted)
    pane = Pane(t, "Capture")
    box = pane.see("Max image size", LIST)
    true(f"what the page says of 99999: {pane.inner(box)}", not any("99999" in one for one in pane.inner(box)))


# Looks

def quick(t):
    """The brightness of the quick toolbar, which OddSnap draws. The ring around the button that has the keyboard is looked at too."""
    t.page.to_front()
    one = O.Quick(t, way=lambda: t.app.run("toolbar"))
    left, top, right, bottom = one.window.area
    bright = float(numpy.median(pixels(screen((left + 6, top + 6, right - 6, bottom - 6)))))
    same("no ring before a key was pressed", one.with_keyboard(), [])
    keys("right")
    time.sleep(0.2)
    same("the ring", one.with_keyboard(), [1])
    keys("esc")
    wait("it is closed", lambda: not t.app.windows())
    return bright


@check("light, dark and the color of the desktop", "Follows light and dark of the system", "Changes while the app runs, without a restart (OddSnap.Desktop", "Uses the accent color of the system (OddSnap.Desktop", "Linux: light and dark follow the desktop", "Linux: the accent color follows the desktop",
       "Without an accent, Mac blue or GNOME blue is used", "Accent without one from the system: blue 0,122,255 on Mac, #3584E4 on Linux", "The focus ring shows only after a key was used", settings=O.ADJUST)
def _(t):
    space, process = "org.freedesktop.appearance", t.app.process.pid
    try:
        for is_dark in (False, True, False):
            t.desktop.set_dark(is_dark)
            bright = quick(t)
            true(f"{'dark' if is_dark else 'light'}: {bright}", bright < 80 if is_dark else bright > 200)
        for given, wanted in (((0.75, 0.2, 0.3), (191, 51, 76)), ((2.0, 2.0, 2.0), (0x35, 0x84, 0xE4))):
            t.desktop.set_look(space, "accent-color", GLib.Variant("(ddd)", given))
            # The button Capture beside an area has it.
            t.page.to_front()
            t.app.capture()
            drag(500, 400, 800, 600)
            time.sleep(0.5)
            # The bar is above the area. `small_bar` finds it by its usual blue, and here it has other colors.
            near = 500, 340, 900, 390
            button = box_of(screen(near), wanted, 3)
            true(f"the button is {wanted}: {button}", button and button[2] - button[0] > 60 and button[3] - button[1] > 20)
            keys("esc")
            t.app.no_overlay()
        same("it is still the same program", t.app.process.pid, process)
    finally:
        t.desktop.set_look(space, "accent-color", GLib.Variant("(ddd)", (0.2, 0.4, 0.9)))


@check("dark in XFCE", "XFCE: dark when the theme's name has \"dark\" in it", settings=O.QUIET)
def _(t):
    for theme, is_dark in (("Greybird-Dark", True), ("Greybird", False)):
        with answers_with("xfconf-query", f'[ "$*" = "-c xsettings -p /Net/ThemeName" ] && echo {theme}'):
            launch_as(t, "XFCE")
            bright = quick(t)
            true(f"with {theme}: {bright}", bright < 80 if is_dark else bright > 200)


@check("the font of the desktop", "GNOME: the font from its settings", "KDE: the font from its settings, else sans-serif", settings=O.QUIET)
def _(t):
    file = CONFIG / "kdeglobals"

    def looks():
        t.page.to_front()
        one = O.Quick(t, way=lambda: t.app.run("toolbar"))
        # The picture of its icons stays the same.
        seen = [screen((cell[0] + 34, cell[1], cell[2], cell[3])) for cell in map(one.cell, range(one.count))]
        keys("esc")
        wait("it is closed", lambda: not t.app.windows())
        return seen

    alike = lambda one, other: len(one) == len(other) and all(a.size == b.size and is_like(a, b) for a, b in zip(one, other))
    of_gnome = {}
    for font in ("DejaVu Sans Mono", "Cantarell"):
        with answers_with("gsettings", f"""[ "$3" = font-name ] && echo "'{font} 11'" """):
            launch_as(t, "GNOME")
            of_gnome[font] = looks()
    true("each font looks different", not alike(*of_gnome.values()))
    try:
        for font in of_gnome:
            file.write_text(f"[General]\nfont={font},10,-1,5,50,0,0,0,0,0\n")
            launch_as(t, "KDE")
            true(f"{font} is the same in KDE", alike(looks(), of_gnome[font]))
        file.unlink()
        launch_as(t, "KDE")
        without = looks()
        usual = subprocess.run(["fc-match", "-f", "%{family[0]}", "sans-serif"], capture_output=True, text=True).stdout
        file.write_text(f"[General]\nfont={usual},10\n")
        launch_as(t, "KDE")
        true(f"without one it is the usual one, {usual}", alike(without, looks()))
    finally:
        file.unlink(missing_ok=True)


BACKDROP = {"AddBackdrop": True, "Backdrop": {"Background": "wallpaper"}}


@check("the wallpaper behind a picture", "The wallpaper can be the backdrop of a picture", "Backdrop wallpaper is found on KDE", "Backdrop wallpaper is found on GNOME, the dark one in dark mode")
def _(t):
    t.app.start(BACKDROP)
    light, dark, of_kde = (WORK / f"wall {name} é.png" for name in ("light", "dark", "kde"))
    for file, color in ((light, (240, 180, 20)), (dark, (90, 0, 120)), (of_kde, (0, 120, 110))):
        plain((1920, 1080), color, file)

    def is_behind(color):
        shutil.rmtree(CAPTURES, ignore_errors=True)
        t.app.capture()
        t.take()
        picture = t.picture().convert("RGB")
        true(f"it got a margin: {picture.size}", picture.width > FREE[2] - FREE[0] + 20)
        found = [picture.getpixel((x_, y)) for x_ in (3, picture.width - 4) for y in (picture.height // 3, picture.height // 2)]
        true(f"the wallpaper {color} is behind it: {found}", all(is_near(one, color, 14) for one in found))
        t.app.calm()

    script = f"""case "$2 $3" in "org.gnome.desktop.background picture-uri") echo "'{'file://' + quote(str(light))}'";; "org.gnome.desktop.background picture-uri-dark") echo "'{'file://' + quote(str(dark))}'";; *) exit 1;; esac"""
    with answers_with("gsettings", script):
        launch_as(t, "GNOME")
        is_behind((240, 180, 20))
        t.desktop.set_dark(True)
        is_behind((90, 0, 120))
        t.desktop.set_look("org.freedesktop.appearance", "color-scheme", GLib.Variant("u", 0))
    file = CONFIG / "plasma-org.kde.plasma.desktop-appletsrc"
    file.write_text(f"[Containments][1][Wallpaper][org.kde.image][General]\nImage=file://{quote(str(of_kde))}\n")
    try:
        launch_as(t, "KDE")
        is_behind((0, 120, 110))
    finally:
        file.unlink()


# The flash

@check("the flash over what was captured", "A white flash shows over what was captured", "It is 18% white and fades in 110 ms", "White flash after a screenshot", "The flash shows only when window effects are on", "Linux without see-through windows shows none", settings=FLASHES)
def _(t):
    middle = (460, 390)
    with Together(middle) as desk:
        began = time.time()
        t.app.capture()
        t.take()
        t.picture()
        time.sleep(0.5)
        found = desk.of(FREE)
        same("how many flashes", len(found), 1)
        flash = found[0]
        same("clicks go through it", flash.clicks, [])
        true("it goes away", flash.ended)
        true(f"after {flash.ended - flash.began:.3f} seconds", 0.07 < flash.ended - flash.began < 0.3)
        # Here nothing can be seen through, so its own color is seen: white, multiplied by how solid it is.
        seen = [color for at, color in desk.colors if flash.began <= at <= flash.ended]
        gray = [color[0] for color in seen if max(color) - min(color) <= 2 and color[0] <= 60]
        true(f"it has a color of its own: {seen[:5]}", len(gray) >= 3)
        true(f"it begins with 18% of white and only gets less: {gray}", 34 <= gray[0] <= 47 and gray == sorted(gray, reverse=True) and gray[-1] < gray[0] / 2)
    with contextlib.closing(display.Display()) as own:
        same("nobody puts windows together now", own.get_selection_owner(own.intern_atom("_NET_WM_CM_S0")), X.NONE)
        own.screen().root.change_attributes(event_mask=X.SubstructureNotifyMask)
        own.sync()
        t.app.capture()
        t.take()
        t.picture(count=2)
        time.sleep(0.5)
        areas = []
        while own.pending_events():
            event = own.next_event()
            if event.type == X.ConfigureNotify or event.type == X.CreateNotify:
                areas.append((event.x, event.y, event.x + event.width, event.y + event.height))
        true("windows without it: none over the area", FREE not in areas)


@check("the flash of an outline", "It has the shape of a freeform capture", "The flash has the shape of a freehand selection", settings=FLASHES)
def _(t):
    with Together() as desk:
        t.app.capture()
        tool("Freeform select")
        O.outline((600, 400), (800, 700), (400, 700))
        mouse_up()
        picture = t.picture()
        time.sleep(0.4)
        flash = next((one for one in desk.flashes if len(one.outline) > 20), None)
        true(f"a flash with an outline in {[one.area for one in desk.flashes]}", flash)
        same("its size is that of the picture", (flash.area[2] - flash.area[0], flash.area[3] - flash.area[1]), picture.size)
        solid = numpy.zeros((picture.height, picture.width), bool)
        for left, top, w, h in flash.outline:
            solid[top:top + h, left:left + w] = True
        wrong = (solid != (numpy.asarray(picture.convert("RGBA"))[..., 3] > 127)).mean()
        true(f"it is the outline of the picture, {wrong:.2%} is not", wrong < 0.02)


@check("captures without a flash", "None for a whole monitor, or within 2 px of it", "None for fullscreen, active window, last region, Text, Scan and Sticker", "Whole screen captures do not flash", settings=FLASHES, errors=True)
def _(t):
    with Together() as desk:
        def none_after(what, act):
            desk.flashes.clear()
            act()
            time.sleep(0.9)
            large = [one.area for one in desk.flashes if one.clicks == [] and one.outline != []]
            # What the mouse goes through and is as large as what was taken.
            same(f"flashes after {what}", [area for area in large if area in (FREE, (0, 0, W, base.H), (1, 1, W - 1, base.H - 1), look_now(t.page.window).area)], [])
            t.app.calm()

        def choose(*how, area=FREE):
            t.app.capture(*how)
            drag(*area)
            t.app.no_overlay()

        desk.flashes.clear()
        choose()
        time.sleep(0.5)
        true("a usual one has it", desk.of(FREE))
        t.app.calm()
        none_after("last", lambda: t.app.run("last"))
        none_after("fullscreen", lambda: t.app.run("fullscreen"))
        none_after("window", lambda: t.app.run("window"))
        none_after("nearly the whole screen", lambda: choose(area=(1, 1, W - 1, base.H - 1)))
        for command in ("text", "scan", "sticker"):
            none_after(command, lambda: choose(command))


@check("less motion", "None with reduced motion", "Linux: less motion follows the desktop's animation switch", settings=FLASHES)
def _(t):
    space, key = "org.gnome.desktop.interface", "enable-animations"
    try:
        with Together() as desk:
            for moves in (True, False, True):
                t.desktop.set_look(space, key, GLib.Variant("b", moves))
                desk.flashes.clear()
                t.app.capture()
                t.take()
                time.sleep(0.6)
                same(f"a flash with animations {moves}", bool(desk.of(FREE)), moves)
                t.app.calm()
    finally:
        t.desktop.set_look(space, key, GLib.Variant("b", True))


@check("the next picture is right after a flash", "Linux ends it before the next picture is taken", "The flash ends before the next picture, so it is never in it", settings=FLASHES | {"FullscreenHotkeyModifiers": 7, "FullscreenHotkeyKey": 0x35})
def _(t):
    was_there = 0
    with Together() as desk:
        for n in range(4):
            t.app.capture()
            drag(*FREE, release=False)
            mouse_up()
            wait("the flash", lambda: len(desk.of(FREE)) > n, 3, every=0.002)
            keys("ctrl+alt+shift+5", pause=0)
            flash = desk.of(FREE)[n]
            t.file(count=2 * n + 2)
            pictures = [Image.open(file) for file in t.files()[-2:]]
            whole = true("the whole screen", next((one for one in pictures if one.size == (W, base.H)), None))
            same("the area is as the page is", place_of(whole.convert("RGB").crop(FREE)), FREE)
            # Without the shortcut it is there for 110 ms.
            was_there += flash.ended is not None and flash.ended - flash.began < 0.1
            t.app.calm()
    true("the shortcut came while it was there at least once", was_there)


# Taking pictures of windows

@check("windows that lie over each other", "X11: the shadow a program draws itself is cut off", "Linux: the title bar counts as part of the window, its shadow does not", settings=O.QUIET)
def _(t):
    with Together(), Own("Below", (500, 300, 900, 600), GREEN, shadow=24) as below:
        to_front(below.handle)
        with Own("Above", (700, 200, 1100, 500), RED, free=True):
            true("a part of it is covered", is_near(color_at(800, 400), RED))
            t.app.run("window")
            picture = t.picture().convert("RGB")
            # What lies over it is in the picture too, as everywhere.
            same("only the window, without its shadow", (picture.size, sorted(picture.getcolors())), ((400, 300), [(200 * 200, RED), (400 * 300 - 200 * 200, GREEN)]))
    with O.Windows({"has_title": True}) as windows:
        handle = windows.handles[0]
        to_front(handle)
        left, right, top, bottom = numbers(object_of(handle), "_NET_FRAME_EXTENTS")
        true("it has a title bar", top > 5)
        inside = look_now(handle).size
        t.app.run("window")
        same("the title bar is part of the picture", t.picture(count=2).size, (inside[0] + left + right, inside[1] + top + bottom))


@check("which windows are found", "The top window under the pointer is outlined on Mac and Linux", "Linux: minimized windows and those on other desktops are not outlined", "Windows of 2 px or less are skipped", "Windows of 2 pixels or less are ignored",
       "Window detection skips hidden windows, the desktop and other workspaces", settings={"ShowCaptureMagnifier": False})
def _(t):
    with O.Windows({"title": "Lower", "area": (500, 250, 1100, 700), "color": GREEN}, {"title": "Upper", "area": (600, 300, 1000, 600), "color": RED}):
        before = screen()
        t.app.capture()
        O.point_at(800, 450)
        true("the upper one is light", O.is_lit(before, (600, 300, 1000, 600)))
        keys("esc")
        t.app.no_overlay()
    whole = O.clicked(t, 800, 450).size
    true(f"without them it is the page: {whole}", whole[0] > 1000)
    t.app.calm()
    for what in ("one of 2 px", "the desktop", "another workspace", "minimized"):
        with Own(what, (799, 449, 801, 451) if what == "one of 2 px" else (600, 300, 1000, 600), BLUE, states=("ABOVE",)) as one:
            if what == "the desktop":
                # Only now, so that it is above the page: there it would be found if it counted.
                object_of(one.handle).change_property(atom("_NET_WM_WINDOW_TYPE"), atom("ATOM"), 32, [atom("_NET_WM_WINDOW_TYPE_DESKTOP")])
                x().sync()
            if what == "minimized":
                ask_window(one.handle, "WM_CHANGE_STATE", 3)
            if what == "another workspace":
                ask_window(one.handle, "_NET_WM_DESKTOP", 1, 2)
                wait("it is on another workspace", lambda: numbers(object_of(one.handle), "_NET_WM_DESKTOP") == [1])
            t.page.to_front()
            time.sleep(0.4)
            if what in ("one of 2 px", "the desktop"):
                true("it is seen above the page", is_near(color_at(800, 450), BLUE))
            same(f"what is taken with {what} there", O.clicked(t, 800, 450).size, whole)
            t.app.calm()


@check("windows are looked for once", "Windows are listed once when a capture begins", settings={"ShowCaptureMagnifier": False})
def _(t):
    windows = O.Windows({"color": RED})
    with windows:
        before = screen()
        t.app.capture()
        windows.pages[0].close()
        time.sleep(0.4)
        O.point_at(800, 450)
        true("the window is still found", O.is_lit(before, (600, 300, 1000, 600)))
        click(800, 450)
        t.app.no_overlay()
        same("what is taken", t.picture().convert("RGB").getcolors(), [(400 * 300, RED)])


@check("why there is no active window", "Active window: says when there is none and to focus one", "Active window: refuses OddSnap's own capture controls, with a message", "Active window: refuses windows that are not normal ones, with a message",
       "Mac and Linux have three of these errors: none found, own controls, not a normal window", errors=True)
def _(t):
    t.app.capture()
    own = t.app.overlay().handle
    keys("esc")
    t.app.no_overlay()
    was = front()

    def said(handle):
        """What a window manager says of the window in use."""
        root().change_property(atom("_NET_ACTIVE_WINDOW"), atom("WINDOW"), 32, [handle])
        x().sync()

    try:
        with Own("Free", (100, 100, 400, 300), RED, free=True) as free:
            for handle, text in ((0, "find the active window"), (own, "capture its own capture controls"), (free.handle, "not a regular capturable window")):
                said(handle)
                t.app.run("window")
                H.told(t, "Capture error", text)
                t.app.calm()
    finally:
        said(was)
    same("files", t.files(), [])


@check("above panels and programs that fill the screen", "The capture screen goes above panels and full screen programs", "After the choice the capture screen is hidden", "Dragging selects an area", "Escape closes the capture screen", settings=O.QUIET)
def _(t):
    with O.Panel(80):
        t.app.capture()
        t.take((100, base.H - 70, 400, base.H - 10))
        same("the panel is in the picture", t.picture().convert("RGB").getcolors(), [(300 * 60, (0x30, 0x30, 0x30))])
        t.app.calm()
    with Own("Film", (0, 0, W, base.H), GREEN, states=("FULLSCREEN", "ABOVE")) as film:
        to_front(film.handle)
        same("it fills the screen", look_now(film.handle).area, (0, 0, W, base.H))
        t.app.capture()
        true("the capture screen is seen", differs(screen(((W - O.LENGTH) // 2, 16, (W + O.LENGTH) // 2, 60)), Image.new("RGB", (O.LENGTH, 44), GREEN)) > 0.5)
        t.take()
        same("the program", t.picture(count=2).convert("RGB").getcolors(), [(320 * 180, GREEN)])
        t.app.capture()
        keys("esc")
        t.app.no_overlay()
        same("files after Escape", len(t.files()), 2)


@P.check("the window manager leaves a preview alone", "A preview is left alone by the window manager", "Small tool windows are not moved by the window manager")
def _(t):
    def is_free(window):
        true("it is free", object_of(window.handle).get_attributes().override_redirect)
        true("the window manager does not have it", window.handle not in numbers(root(), "_NET_CLIENT_LIST"))
        area = window.area
        ask_window(window.handle, "_NET_MOVERESIZE_WINDOW", 0xF << 8 | 2 << 12, 100, 100, 200, 200)
        time.sleep(0.4)
        same("where it is after it was asked to move", look_now(window.handle).area, area)

    is_free(preview.shoot(t))
    t.app.calm()
    is_free(O.Quick(t, way=lambda: t.app.run("toolbar")).window)
    keys("esc")


# Screens

@contextlib.contextmanager
def other_screen(depth):
    number = f":{77 + depth}"
    server = subprocess.Popen(["Xvfb", number, "-screen", "0", f"1280x720x{depth}", "-ac", "-nolisten", "tcp"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        def answers():
            with contextlib.suppress(Exception):
                display.Display(number).close()
                return True
        wait("the other screen", answers, 10)
        # The window manager and everything else stay where they are.
        yield number
    finally:
        server.kill()
        server.wait()


@check("a screen with 16 bits for each dot", "X11: only screens with 32 bits per pixel work", errors=True)
def _(t):
    with other_screen(16) as number:
        try:
            launch_as(t, DISPLAY=number)
            t.app.run("fullscreen")
            wait("it writes down why", lambda: "The screen has 16 bits per pixel, and OddSnap can only read 32." in t.app.log(), 8)
            same("files", t.files(), [])
        finally:
            t.app.stop()


@check("a screen with 10 bits for each color", "X11: screens with 10 bits per color work")
def _(t):
    with other_screen(30) as number, Own("Colors", (100, 100, 400, 300), 1023 << 20 | 512 << 10, free=True, screen_name=number), Own("Blue", (500, 100, 800, 300), 1023, free=True, screen_name=number):
        try:
            launch_as(t, DISPLAY=number)
            t.app.run("fullscreen")
            picture = t.picture().convert("RGB")
            same("the size", picture.size, (1280, 720))
            for at, wanted in (((200, 200), (255, 128, 0)), ((600, 200), (0, 0, 255))):
                true(f"the color at {at}: {picture.getpixel(at)}", is_near(picture.getpixel(at), wanted, 1))
        finally:
            t.app.stop()


def xrandr(*what):
    done = subprocess.run(["xrandr", *what], capture_output=True, text=True, timeout=10)
    true(f"xrandr {what}: {done.stderr}", done.returncode == 0)


@contextlib.contextmanager
def two_monitors(right_high=base.H):
    """The left and the right half of the screen, each as a monitor."""
    output = subprocess.run(["xrandr"], capture_output=True, text=True).stdout
    output = re.search(r"^(\S+) connected", output, re.M)
    try:
        xrandr("--setmonitor", "left", f"960/250x{base.H}/280+0+0", output[1] if output else "none")
        xrandr("--setmonitor", "right", f"960/250x{right_high}/280+960+0", "none")
        time.sleep(1.2)
        yield
    finally:
        for name in ("left", "right"):
            subprocess.run(["xrandr", "--delmonitor", name], capture_output=True, timeout=10)
        time.sleep(1.2)


def is_page(picture):
    try:
        return bool(place_of(picture))
    except Fail:
        return False


@check("monitors of different heights", "X11: parts outside the monitors are black", "A monitor that is added or removed is noticed", "The capture screen can cover all monitors", settings=O.QUIET | {"OverlayCaptureAllMonitors": True})
def _(t):
    t.app.run("fullscreen")
    # At the top is the title bar of the page.
    top = 40
    same("everything is there with one", place_of(t.picture().crop((0, top, W, base.H))), (0, top, W, base.H))
    t.app.calm()
    states, page = (atom("_NET_WM_STATE_MAXIMIZED_VERT"), atom("_NET_WM_STATE_MAXIMIZED_HORZ")), t.page.window
    with two_monitors(600):
        # A large window only has one of the monitors now. This one has both.
        ask_window(page, "_NET_WM_STATE", 0, *states, 2)
        time.sleep(0.5)
        # The page is drawn again with each new size.
        for high in (base.H - 60, base.H - 22):
            # The frame of such a window is one pixel wide, and stays outside.
            resize(page, -1, -1, W, high)
        time.sleep(0.5)
        t.app.run("fullscreen")
        picture = t.picture(count=2).convert("RGB")
        same("the size", picture.size, (W, base.H))
        same("what no monitor shows", picture.crop((960, 600, W, base.H)).getcolors(), [(960 * (base.H - 600), (0, 0, 0))])
        same("what the monitors show", (place_of(picture.crop((0, top, 960, base.H))), place_of(picture.crop((960, top, W, 600)))), ((0, top, 960, base.H), (960, top, W, 600)))
        t.app.calm()
        t.app.capture()
        t.take((700, 200, 1200, 500))
        same("an area over both", place_of(t.picture(count=3)), (700, 200, 1200, 500))
        t.app.calm()
    ask_window(page, "_NET_WM_STATE", 1, *states, 2)
    time.sleep(1)
    # First the page itself, so what is wrong in the capture then is from OddSnap.
    try:
        wait("the page is drawn again", lambda: is_page(screen((0, top, W, base.H))), 6)
    except Fail as why:
        raise Fail(f"{why}, and that is not OddSnap; its window: {look_now(page)}") from None
    t.app.run("fullscreen")
    same("everything is there again", place_of(t.picture(count=4).crop((0, top, W, base.H))), (0, top, W, base.H))


# Windows

@mine("the title bar of the settings", "Linux: double click on the title bar maximizes or restores", "Linux: dragging the title bar moves the window", "Linux: windows are resized at their edges")
def _(t):
    begin(t)
    pane = Pane(t, "General", large=False)
    resize(pane.handle, 300, 150, *look_now(pane.handle).size)
    usual = look_now(pane.handle)
    place = lambda: ((look_now(pane.handle).area[0] + look_now(pane.handle).area[2] * 2) // 3, look_now(pane.handle).area[1] + 14)
    left, top = place()
    drag(left, top, left + 200, top + 90, steps=20)
    time.sleep(0.5)
    moved = look_now(pane.handle)
    true(f"it moved from {usual.area} to {moved.area}", abs(moved.area[0] - usual.area[0] - 200) <= 14 and abs(moved.area[1] - usual.area[1] - 90) <= 14 and moved.size == usual.size)
    click(*place(), times=2)
    wait("it fills the screen", lambda: look_now(pane.handle).size[0] > W - 20)
    time.sleep(0.5)
    click(*place(), times=2)
    wait("it is as before", lambda: all(abs(a - b) <= 4 for a, b in zip(look_now(pane.handle).size, usual.size)))
    time.sleep(0.5)
    left, top, right, bottom = look_now(pane.handle).area
    # Without a compositor GTK has its edge inside of the window, and else around it.
    edge = 1 if look_now(pane.handle).inner[0] else -3
    for from_, by in (((right + edge, (top + bottom) // 2), (90, 0)), (((left + right) // 2, bottom + edge), (0, 60))):
        before = look_now(pane.handle).size
        drag(*from_, from_[0] + by[0], from_[1] + by[1], steps=20)
        time.sleep(0.5)
        now = look_now(pane.handle).size
        true(f"its size went from {before} to {now}", all(abs(b - a - more) <= 14 for a, b, more in zip(before, now, by)))


def title_buttons(t):
    """Those at the top of the settings, from the left."""
    window = t.app.window(SETTINGS)
    top = window.area[1]
    parts = [part for part in t.app.parts(SETTINGS) if part.kind == "button" and part.is_shown and part.bottom < top + 56 and part.name in ("Minimize", "Maximize", "Restore", "Close")]
    return window, sorted(parts, key=lambda part: part.left)


def xsettings(**values):
    """What GNOME tells its programs in this way: texts by name."""
    names = {"layout": "Gtk/DecorationLayout"}
    parts = b""
    for key, text in values.items():
        name, text = names[key].encode(), text.encode()
        pad = lambda data: data + bytes(-len(data) % 4)
        parts += struct.pack("<BxH", 1, len(name)) + pad(name) + struct.pack("<II", 1, len(text)) + pad(text)
    return struct.pack("<BxxxII", 0, 1, len(values)) + parts


@mine("the buttons of the title bar", "GNOME: title buttons follow the user's order and side", "Other Linux desktops: minimize, maximize and close on the right", "Linux: title buttons have names for the screen reader")
def _(t):
    begin(t)
    t.app.run("settings")
    window, parts = title_buttons(t)
    same("from the left", [part.name for part in parts], ["Minimize", "Maximize", "Close"])
    true("on the right", parts[0].left > window.middle[0] and parts[-1].right > window.area[2] - 30)
    t.app.stop()
    own = display.Display()
    name = own.intern_atom
    holder = own.screen().root.create_window(0, 0, 1, 1, 0, X.CopyFromParent)
    holder.change_property(name("_XSETTINGS_SETTINGS"), name("_XSETTINGS_SETTINGS"), 8, xsettings(layout="close,maximize:minimize"))
    holder.set_selection_owner(name("_XSETTINGS_S0"), X.CurrentTime)
    own.sync()
    try:
        t.app.wanted = None
        t.app.launch(XDG_CURRENT_DESKTOP="GNOME")
        t.app.run("settings")
        window, parts = title_buttons(t)
        same("from the left", [part.name for part in parts], ["Close", "Maximize", "Minimize"])
        true("two are on the left", parts[1].right < window.middle[0] < parts[2].left)
        parts[0].click()
        t.app.no_window(SETTINGS)
    finally:
        t.app.stop()
        own.close()


@mine("where the settings open", "A window opens in the middle of the monitor with the mouse", "A window opens inside the free area, not under panels")
def _(t):
    begin(t)

    def place():
        t.app.run("settings")
        area = S.the_window(t).area
        time.sleep(0.4)
        area = S.the_window(t).area
        S.the_window(t).close()
        t.app.no_window(SETTINGS)
        return area

    with two_monitors():
        for at in (1500, 300):
            move(at, 500)
            left, top, right, bottom = place()
            middle = 480 if at < 960 else 1440
            true(f"the middle of {(left, top, right, bottom)} is that of the monitor", abs((left + right) / 2 - middle) <= 20 and abs((top + bottom) / 2 - base.H / 2) <= 30)
    move(900, 300)
    with O.Panel(300):
        area = place()
        true(f"{area} is above the panel", area[1] >= 0 and area[3] <= base.H - 300 + 2)


@mine("a question of the settings", "A question window blocks the others", "After it closes, the window before it is active again")
def _(t):
    begin(t)
    pane = Pane(t, "General", large=False)
    resize(pane.handle, 60, 60, *look_now(pane.handle).size)
    switch = pane.see("Disable animations", SWITCH)
    place, was = switch.middle, switch.has("on")
    pane.see("Reset settings", BUTTON).click()
    dialog = wait("the question", lambda: next((window for window in t.app.windows() if window.kind == "managed" and window.handle != pane.handle), None))
    resize(dialog.handle, 1200, 600, *dialog.size)
    # The switch may have rolled away; the menu of the pages never does.
    entry = next(part for part in pane.menu(True) if part.name == "About")
    click(*entry.middle)
    time.sleep(0.6)
    same("the page behind the question", pane.heading(True), "General")
    click(*place)
    time.sleep(0.5)
    same("the switch", bool(saved(t, "DisableAnimations")), bool(was))
    to_front(dialog.handle)
    keys("esc")
    wait("the question is gone", lambda: dialog.handle not in [window.handle for window in t.app.windows()])
    wait("the settings have the keyboard", lambda: front() == pane.handle)
    click(*entry.middle)
    wait("they work again", lambda: pane.heading(True) == "About")


@check("a question of the editor", "The main button comes last in questions", "The confirming button is last in questions", "Enter presses the main button", "Escape presses Cancel")
def _(t):
    file = WORK / "to discard.png"
    plain((600, 400), (60, 120, 200), file)
    editor = Editor(t, file, (60, 120, 200))
    editor.tool("Rectangle")
    editor.drag(150, 100, 350, 250)
    title = "Discard changes?"
    for key in ("esc", "enter"):
        editor.window.close()
        window = t.app.window(title)
        time.sleep(0.4)
        said = [(word, area) for word, area in words(window.area) if area[1] > window.middle[1]]
        yes, no = find_words("Discard", said), find_words("Cancel", said)
        true(f"both answers are there: {said}", yes and no)
        true("Discard is last", yes[0] > no[2])
        keys(key)
        t.app.no_window(title)
        time.sleep(0.4)
        same(f"the editor is open after {key}", bool(t.app.windows(EDITOR)), key == "esc")
    with Image.open(file) as picture:
        same("the file", picture.convert("RGB").getcolors(), [(600 * 400, (60, 120, 200))])


# Buttons, lists and sliders

@mine("pressing a button", "A button acts only when the mouse is let go on it", "Space and Enter press a button")
def _(t):
    begin(t)
    pane = Pane(t, "General")
    part = pane.see("Export settings", BUTTON)
    others = lambda: [window for window in t.app.windows() if window.kind == "managed" and window.handle != pane.handle]
    move(*part.middle), mouse_down()
    time.sleep(0.8)
    same("windows while the button is down", others(), [])
    move(part.middle[0] - 40, part.middle[1]), move(part.left - 150, part.middle[1] + 5)
    mouse_up()
    time.sleep(0.8)
    same("windows after it was let go beside it", others(), [])
    part.click()
    S.gone(t, file_dialog(t))
    for key in ("space", "enter"):
        to_front(pane.handle)
        time.sleep(0.3)
        keys(key)
        S.gone(t, file_dialog(t))


@mine("a list that is closed", "The wheel over a closed list does not change it", "Space opens a closed list")
def _(t):
    begin(t, {"CaptureImageFormat": 0})
    pane = Pane(t, "Capture")
    box = pane.see("Default format", LIST)
    for clicks in (-2, 2):
        move(*box.middle)
        wheel(clicks)
        time.sleep(0.5)
    time.sleep(0.6)
    same("the format", saved(t, "CaptureImageFormat") or 0, 0)
    box = pane.see("Default format", LIST)
    pane.shows(box, "PNG")
    box.click()
    time.sleep(0.4)
    keys("esc")
    time.sleep(0.4)
    before = {part.path for part in pane.read()}
    is_open = lambda: any(part.name == "WebP" and part.path not in before and part.is_shown for part in pane.read())
    true("it is closed", not is_open())
    keys("space")
    wait("the list opens", is_open)
    keys("home", "down", "enter")
    is_saved(t, "CaptureImageFormat", 1)


@mine("a slider", "A slider moves with arrows, Page Up, Page Down, Home and End", "A click beside the slider knob jumps there", "The volume is saved once, when the slider rests")
def _(t):
    begin(t)
    pane = Pane(t, "General")
    part = pane.see("Sound volume", lambda part: part.kind == "slider")
    left, top, right, bottom = part.area
    click(left + (right - left) // 4, (top + bottom) // 2)
    time.sleep(1)
    now = saved(t, "SoundVolume")
    true(f"after a click at a quarter: {now}", 12 <= now <= 38)
    for key, wanted in (("home", 0), ("right", 5), ("end", 100), ("left", 95)):
        keys(key)
        is_saved(t, "SoundVolume", wanted)
    keys("home"), is_saved(t, "SoundVolume", 0)
    keys("right", "right", "right", "right", "right", "right"), is_saved(t, "SoundVolume", 30)
    found = []
    for key in ("pageup", "pagedown"):
        keys(key)
        time.sleep(0.8)
        found.append(saved(t, "SoundVolume"))
    true(f"Page Up goes further than an arrow, and Page Down goes back: {found}", abs(found[0] - 30) > 5 and found[1] == 30)
    time.sleep(0.5)
    file, changes, ends = DATA / "settings.json", [file_time(DATA / "settings.json")], threading.Event()

    def look():
        while not ends.is_set():
            at = file_time(file)
            if at and at != changes[-1]:
                changes.append(at)
            time.sleep(0.004)

    watcher = threading.Thread(target=look, daemon=True)
    watcher.start()
    knob = left + round((right - left) * 0.3)
    S.pull(knob, (top + bottom) // 2, right - 30, (top + bottom) // 2)
    time.sleep(1.5)
    ends.set(), watcher.join()
    true("it moved", saved(t, "SoundVolume") > 60)
    same("how often it was saved", len(changes) - 1, 1)


def file_time(file):
    with contextlib.suppress(OSError):
        return file.stat().st_mtime_ns


# Menus and tips that are drawn

def menu_open(t):
    """The capture screen with the menu behind More tools. Gives what was there before the menu, and its area."""
    t.app.capture()
    move(300, 800), time.sleep(0.3)
    before = screen()
    click(BAR["More tools"], 38)
    place = O.rows_of_menu(before)[0]
    return before, place


def row_at(place, n):
    return place[0] + 60, place[1] + 4 + 32 * n + 16


@check("the keys of a menu", "Up, Down, Home, End, Enter, Space and Escape work in menus", settings=O.QUIET)
def _(t):
    # Fullscreen capture is the second row, and shows by its picture that it was chosen.
    for count, presses in enumerate((("down", "down", "enter"), ("end", "home", "down", "space"), ("end", *["up"] * 14, "enter"))):
        menu_open(t)
        keys(*presses, pause=0.04)
        same(f"after {presses}", t.picture(count=count + 1).size, (W, base.H))
        t.app.no_overlay()
        t.app.calm()
    menu_open(t)
    keys("esc")
    # As on Windows, it cancels the whole capture.
    t.app.no_overlay()
    time.sleep(0.4)
    same("files", len(t.files()), 3)


@check("a menu and the mouse", "The right mouse button also chooses", "Capture menus choose when the mouse is let go", "A click beside a menu closes it", settings=O.QUIET)
def _(t):
    for count, button in enumerate(("left", "right")):
        _, place = menu_open(t)
        move(*row_at(place, 1)), mouse_down(button)
        time.sleep(0.6)
        same("files while the button is down", len(t.files()), count)
        true("the capture screen is still there", t.app.overlay())
        mouse_up(button)
        same(f"with the {button} button", t.picture(count=count + 1).size, (W, base.H))
        t.app.no_overlay()
        t.app.calm()
    before, place = menu_open(t)
    click(500, 800)
    time.sleep(0.5)
    true("the menu is gone", O.box(before, place) is None)
    true("the capture screen is there", t.app.overlay())
    same("files", len(t.files()), 2)


@check("a menu in a menu", "Right opens and Left closes a menu inside a menu", "A menu inside a menu opens after 180 ms", "The focus goes back to where it was", "Capture menus open to the left or up when there is no room")
def _(t):
    shown = preview.recent(t, [(file, 0) for file in preview.many(3)])
    known = {window.handle for window in t.app.windows()}
    menus = lambda: [window for window in t.app.windows("OddSnap") if window.handle not in known and window.size[0] >= 100 and window.kind == "free"]
    menu = P.new_menu(t, lambda: click(*shown.more(0)))
    rows = [str(row) for row in P.recent_rows(t, menu)]
    place = next((n for n, row in enumerate(rows) if bare(row).startswith("openin") and "app" not in bare(row)), None)
    true(f"Open in is in {rows}", place is not None)
    keys("home", *["down"] * place)
    keys("right")
    wait("the menu in it", lambda: len(menus()) == 2, 2)
    keys("left")
    wait("only the first one", lambda: len(menus()) == 1, 2)
    move(menu.middle[0], menu.area[1] + 20)
    time.sleep(0.4)
    # The line above Delete is no row, but everything before this one has the same height.
    y = menu.area[1] + 4 + 32 * place + 16
    move(menu.middle[0] - 1, y), move(menu.middle[0], y)
    began = time.time()
    while len(menus()) < 2 and time.time() - began < 3:
        time.sleep(0.005)
    took = time.time() - began
    true(f"it opens after {took:.2f} seconds", 0.12 <= took <= 0.6)
    keys("esc")
    wait("one is left", lambda: len(menus()) == 1, 2)
    keys("esc")
    wait("none is left", lambda: not menus(), 2)
    wait("the window has the keyboard", lambda: front() == shown.window.handle)
    keys("esc")
    t.app.no_window(RECENT)
    # At the right end of the screen and far down.
    shown = preview.recent(t)
    size = look_now(shown.window.handle).size
    resize(shown.window.handle, W - size[0] - 4, base.H - 400, size[0], 360)
    shown = preview.Recent(t)
    at = shown.row(1)
    at = shown.window.area[2] - 100, at[1]
    menu = P.new_menu(t, lambda: click(*at, "right"))
    true(f"{menu.area} is on the screen", menu.area[2] <= W and menu.area[3] <= base.H)
    true(f"it is left of and above {at}", menu.area[0] < at[0] - 40 and menu.area[1] < at[1] - 20)
    keys("esc")


@P.check("tips and the mouse", "A tip stays as long as the mouse does", "A click closes a tip", "The mouse goes through a tip")
def _(t):
    window = preview.shoot(t)
    known = {one.handle for one in t.app.windows()}
    tips = lambda: [one for one in t.app.windows() if one.handle not in known]
    x_, y = preview_button(window, "Keep open")
    move(x_ - 1, y), move(x_, y)
    tip = wait("a tip", lambda: next(iter(tips()), None), 3)
    same("the parts of it that take clicks", object_of(tip.handle).shape_get_rectangles(2).rectangles, [])
    time.sleep(7)
    true("it is still there", tips())
    click(x_, y)
    wait("it is closed", lambda: not tips(), 2)


@check("how fast a double click is", "A double click may take 500 ms")
def _(t):
    shown = preview.recent(t, [(file, 0) for file in preview.many(2)])
    for pause, opens in ((0.75, False), (0.35, True)):
        click(*shown.row(1))
        time.sleep(pause)
        click(*shown.row(1))
        time.sleep(1.5)
        same(f"the editor after a pause of {pause}", bool(t.app.windows(EDITOR)), opens)
        time.sleep(0.6)


# Fields for text

FIELD = "File name pattern"


@contextlib.contextmanager
def field(t, text):
    """A field on the page Capture with this text in it, and the function that says what is in it now."""
    begin(t)
    pane = Pane(t, "Capture")
    part = pane.see(FIELD, EDIT)
    click(part.left + 12, part.middle[1])
    keys("ctrl+a", "delete")
    write(text)
    value = lambda: pane.see(FIELD, EDIT).value
    same("what was typed", value(), text)
    yield pane, part, value


def chosen():
    """What is selected in it."""
    copy()
    keys("ctrl+c")
    time.sleep(0.2)
    return copied_text()


@mine("selecting in a field", "Double click selects a word (OddSnap.Toolkit", "Triple click selects the line", "Shift+click selects up to there", "Dragging selects (OddSnap.Toolkit", "Tab into a field of one line selects all")
def _(t):
    with field(t, "first second third") as (pane, part, value):
        y = part.middle[1]
        left, _, right, _ = part.area
        # Without the ring around it. The cursor stands right behind the words.
        seen = pixels(screen((left + 6, y - 5, right - 6, y + 5))).astype(int)
        inked = numpy.flatnonzero((abs(seen - numpy.median(seen, axis=(0, 1))).max(axis=-1) > 90).any(axis=0))
        true("there are words", len(inked) > 30)
        begins, end = left + 6 + int(inked[0]), left + 6 + int(inked[-1])
        middle = (begins + end) // 2
        click(middle, y, times=2)
        same("two clicks", (chosen() or "").strip(), "second")
        time.sleep(0.6)
        click(middle, y, times=3)
        same("three clicks", chosen(), "first second third")
        time.sleep(0.6)
        # Left of the first letter. On it the cursor can also come behind it.
        click(begins - 3, y)
        time.sleep(0.6)
        key_down("shift"), click(end + 20, y), key_up("shift")
        same("a click with Shift", chosen(), "first second third")
        time.sleep(0.6)
        click(end + 20, y)
        time.sleep(0.6)
        drag(end + 20, y, middle, y)
        found = chosen()
        true(f"dragging: {found!r}", found and "first second third".endswith(found) and 5 < len(found) < 14)
        keys("end", "shift+tab")
        time.sleep(0.2)
        keys("tab")
        same("Tab goes into it", chosen(), "first second third")


@mine("moving in a field", "Going by word uses Alt on Mac and Ctrl on Linux", "Ctrl+Home and Ctrl+End go to the start or end", "An emoji is one step for the text cursor")
def _(t):
    with field(t, "one two three") as (pane, part, value):
        for presses, text in ((("end", "ctrl+left"), "one two |three"), (("ctrl+left",), "one |two three"), (("ctrl+home",), "|one two three"), (("ctrl+end",), "one two three|")):
            keys(*presses)
            write("|")
            same(f"after {presses}", value(), text)
            keys("back")
        copy("a\U0001f468\u200d\U0001f469\u200d\U0001f467b")
        keys("ctrl+a", "ctrl+v", "end", "left", "shift+left", "delete")
        same("one step over the family", value(), "ab")


@mine("undo in a field", "Ctrl+Z undoes a word at a time", "Ctrl+Shift+Z does it again", "Ctrl+Y does too")
def _(t):
    with field(t, "one two three") as (pane, part, value):
        for again in ("ctrl+shift+z", "ctrl+y"):
            keys("ctrl+z")
            now = value()
            true(f"only the last word is gone: {now!r}", now.strip() == "one two")
            keys(again)
            same(f"after {again}", value(), "one two three")


@mine("the clipboard and a field", "Right click has Cut, Copy, Paste and Select all", "Shift+Insert pastes", "Shift+Delete cuts", "The menu key and Shift+F10 open the right-click menu")
def _(t):
    with field(t, "cut me") as (pane, part, value):
        keys("ctrl+a")
        copy()
        keys("shift+delete")
        same("what is left", (value(), copied_text()), ("", "cut me"))
        copy("from elsewhere")
        keys("shift+insert")
        same("what is pasted", value(), "from elsewhere")
        wanted = ["Cut", "Copy", "Paste", "Select All"]
        for what, act in (("the right button", lambda: click(part.left + 30, part.middle[1], "right")), ("the menu key", lambda: keys("Menu")), ("Shift+F10", lambda: keys("shift+f10"))):
            before = {one.path for one in pane.read()}
            act()
            rows = lambda: {one.name.replace("_", "") for one in pane.read() if one.path not in before and one.is_shown}
            # A screen reader is not told of this menu of GTK everywhere. What it has can be read on the screen.
            seen = lambda: {word for word in ("Paste", "Select", "Insert") if any(word == found for found, _ in words((part.left - 40, part.top - 260, part.left + 320, part.bottom + 260)))}
            wait(f"the menu with {what}", lambda: set(wanted) <= rows() or len(seen()) == 3, 6)
            keys("esc")
            time.sleep(0.5)
        same("the text after that", value(), "from elsewhere")


@mine("a password", "A password cannot be cut or copied", "A password shows as dots")
def _(t):
    begin(t)
    pane = Pane(t, "OCR")
    part = pane.see("Google Translate API key", EDIT)
    part.click()
    write("WiMlij")
    time.sleep(0.5)
    left, top, right, bottom = part.area
    # Without the ring around it.
    middle = (top + bottom) // 2
    seen = pixels(screen((left + 6, middle - 5, right - 6, middle + 5))).astype(int)
    dark = (abs(seen - numpy.median(seen, axis=(0, 1))).max(axis=-1) > 90).any(axis=0)
    ends = numpy.flatnonzero(numpy.diff(numpy.concatenate([[0], dark.astype(int), [0]])))
    long = [int(b - a) for a, b in zip(ends[::2], ends[1::2])]
    # The cursor behind them is thinner, and the eye at the end is wider.
    usual = max(set(long), key=long.count)
    same(f"dots of the same width in {long}", sum(abs(one - usual) <= 1 for one in long), 6)
    copy("something else")
    keys("ctrl+a", "ctrl+c")
    time.sleep(0.3)
    same("what is copied", copied_text(), "something else")
    keys("ctrl+x")
    time.sleep(1)
    same("what is copied after cutting", copied_text(), "something else")
    same("the key", S.plain_text(saved(t, "GoogleTranslateApiKey")), "WiMlij")


@mine("the field for searching", "A hint shows in an empty field", "A field can have a button that empties it", "Search hints are translated", "Search finds a setting")
def _(t):
    begin(t)
    pane = Pane(t, "General")
    true("the volume is found", "Sound volume" in pane.titles("volume"))
    box = pane.box
    shown = lambda text: find_words(text, words((box.left - 30, box.top - 4, box.right + 10, box.bottom + 4)))
    true("no hint beside a text", not shown("Find a setting"))
    right = box.right - 14
    for place in (right, right + 8, right - 8, right + 22):
        if pane.typed():
            click(place, box.middle[1])
            time.sleep(0.4)
            pane.read()
    same("what is in it after its button was pressed", pane.typed(), "")
    pane.go("About")
    wait("the hint", lambda: shown("Find a setting"), 3)
    begin(t, {"InterfaceLanguage": "de"})
    t.app.run("settings")
    window = wait("the settings in German", lambda: next((one for one in t.app.windows() if one.kind == "managed"), None))
    time.sleep(1)
    own = S.second.translated("de", "Find a setting")
    true("it has a German text", own != "Find a setting")
    left, top, _, _ = window.area
    wait(f"the hint {own!r}", lambda: find_words(own, words((left, top, left + 260, top + 140))), 4)


# Dragging, and what comes from outside

@check("a recent capture is dropped in another program", "Captures can be dragged out as files", "A capture can be dragged out of Recent captures as a file")
def _(t):
    files = preview.many(2)
    shown = preview.recent(t, [(file, 0) for file in files])
    resize(shown.window.handle, 300, 200, *look_now(shown.window.handle).size)
    shown = preview.Recent(t)
    with P.DropWindow() as drop:
        P.drag_to(drop, *shown.row(1))
        same("only copying", drop.offered, "XdndActionCopy")
        mouse_up()
        wait("the drop", lambda: drop.dropped == 1)
        same("the file", (drop.files, drop.contents), ([str(files[1])], [files[1].read_bytes()]))
        time.sleep(0.4)
        true("the file stays, and the window", files[1].exists() and t.app.windows(RECENT))


@check("the editor and a pasted picture", "A pasted picture keeps its pixels", "The editor draws an arrow and undoes it")
def _(t):
    picture = page_picture((0, 0, 600, 400)).convert("RGB")
    copy(picture)
    t.app.run("paste")
    editor = Editor(t)
    copy()
    keys("ctrl+c")
    true("every pixel", is_like(wait("a copied picture", copied_picture).convert("RGB"), picture, by=0))
    editor.window.close()
    t.app.no_window(EDITOR)
    file = WORK / "arrow.png"
    plain((600, 400), BLUE, file)
    editor = Editor(t, file, BLUE)
    editor.tool("Arrow")
    editor.drag(100, 100, 400, 300)

    def result():
        copy()
        keys("ctrl+c")
        return wait("a copied picture", copied_picture).convert("RGB")

    drawn = result()
    true("a line where it was dragged", not is_near(drawn.getpixel((250, 200)), BLUE, 40) and is_near(drawn.getpixel((100, 300)), BLUE, 2))
    keys("ctrl+z")
    time.sleep(0.3)
    same("after undo", result().getcolors(), [(600 * 400, BLUE)])


# Languages

@mine("the desktop is told of right to left", "The system menus and title bar are told the direction too", "Linux: title buttons move to the other side")
def _(t):
    direction = lambda: ask(t.desktop.bus, t.app.item, "/MenuBar", "org.freedesktop.DBus.Properties", "Get", GLib.Variant("(ss)", ("com.canonical.dbusmenu", "TextDirection")))[0]
    for code, wanted in (("en", "ltr"), ("ar", "rtl")):
        begin(t, {"InterfaceLanguage": code})
        t.app.run("settings")
        window = wait("the settings", lambda: next((one for one in t.app.windows() if one.kind == "managed"), None))
        time.sleep(1)
        same(f"the menu in {code}", direction(), wanted)
        close = next(part for part in t.app.parts(window.title) if part.kind == "button" and part.name == "Close" and part.is_shown and part.bottom < window.area[1] + 56)
        true(f"the button to close is on the {'right' if code == 'en' else 'left'}", (close.left > window.middle[0]) == (code == "en"))


@mine("no words about Windows", "No text names Windows", "Texts say macOS, Linux or \"the system\" instead of Windows")
def _(t):
    begin(t)
    found = [row.label for row in t.app.rows()]
    pane = Pane(t)
    for page in S.PAGE_NAMES:
        pane.go(page)
        found += [part.name for part in pane.read() if part.name]
    # A choice for what is found on the screen: windows of programs.
    same("texts", sorted({text for text in found if re.search(r"\bWindows\b|\bExplorer\b|Recycle Bin|\bWin\+", text) and text != "Windows only"}), [])
    true("they are the texts of a system without Windows", any("Super" in text or "the system" in text or "Linux" in text or "app menu" in text for text in found))
