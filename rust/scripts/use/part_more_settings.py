"""More of the settings: what a choice does to the next capture, saving and what goes wrong with it, where a copy keeps its
things, the window, the lists of languages, moving pages, and more of History. Windows, without a sound."""
import contextlib
import importlib

import pywintypes
import win32event
import win32file

from base import *



def helpers():
    """The tools of the other files, without their checks. Those that come later are read again then, with their checks."""
    before, known = len(CHECKS), set(sys.modules)
    names = ("part_history", "part_more_uploads", "part_preview", "part_reading", "part_recording", "part_settings", "part_settings2", "part_setup")
    found = [importlib.import_module(name) for name in names]
    del CHECKS[before:]
    for name in set(sys.modules) - known:
        if name.startswith("part_") and name > __name__:
            del sys.modules[name]
    return found


past, web, shown_there, reading, recording, page, page2, setup = helpers()
BUTTON, LIST, SWITCH, TEXT, Pane, begin, is_saved, mine, saved = (page.BUTTON, page.LIST, page.SWITCH, page.TEXT, page.Pane, page.begin, page.is_saved, page.mine, page.saved)

AREA = (300, 300, 900, 600)
PICTURES = Path.home() / "Pictures"
KEEPS = {"SaveToFile": True, "SaveHistory": True, "AfterCapture": 1, "CaptureImageFormat": 0, "CaptureMaxLongEdge": 0, "MaxScreenshotMegabytes": 0, "HistoryRetention": 0}


def take(t, area=AREA, how="capture"):
    t.page.to_front()
    t.app.capture(how)
    drag(*area)
    t.app.no_overlay()


def noise(size):
    """Nothing can make this small."""
    return Image.fromarray(numpy.random.default_rng(7).integers(0, 256, (size[1], size[0], 3), dtype="uint8"))


# How large a picture is

@mine("how many pixels a picture may have", "Max picture size: Original, 2160, 1440, 1080, 720 or 480 on the long side")
def _(t):
    begin(t, KEEPS)
    w, h = monitor()
    pane = Pane(t, "Capture", large=False)
    area = (0, 0, w, h - 200)
    for n, edge in enumerate((480, 720, 1080, 1440, 2160, 0)):
        # The list is on the page still, below the picture that was taken.
        page.to_front(pane.handle)
        label = f"{edge}p" if edge else "Original"
        pane.choose("Max image size", "CaptureMaxLongEdge", [(label, edge, [0, 2160, 1440, 1080, 720, 480].index(edge))], is_long=True)
        take(t, area)
        size = t.picture(count=n + 1).size
        long = min(edge or w, w)
        same(f"the long side with {label}", max(size), long)
        true(f"{size} has the shape of {area}", abs(size[1] - long * area[3] / area[2]) <= 1)


@mine("sizes that only a file can have", "A size from the settings file is kept between 128 and 16384")
def _(t):
    begin(t, KEEPS | {"CaptureMaxLongEdge": 5})
    take(t)
    same("the long side with 5", max(t.picture().size), 128)
    begin(t, KEEPS | {"CaptureMaxLongEdge": 99999})
    pane = Pane(t, "Capture")
    pane.flip("Show recent captures after capture", "ShowRecentCapturesAfterCapture", True)
    is_saved(t, "CaptureMaxLongEdge", 16384)


@mine("how good a JPG is", "JPG quality choices: 100, 90, 85, 75, 60")
def _(t):
    begin(t, KEEPS | {"CaptureImageFormat": 1, "JpegQuality": 85})
    pane = Pane(t, "Capture", large=False)
    pictures, sizes = [], []
    content = Image.fromarray(numpy.dstack([numpy.add.outer(numpy.arange(260), numpy.arange(420) * k) % 256 for k in (1, 2, 3)]).astype("uint8"))
    for n, (label, quality) in enumerate((("100 - Best", 100), ("90 - High", 90), ("85 - Balanced", 85), ("75 - Smaller", 75), ("60 - Tiny", 60))):
        page.to_front(pane.handle)
        pane.choose("JPG quality", "JpegQuality", [(label, quality, n)], is_long=True)
        with reading.Shown(t, content) as shown:
            t.app.capture("capture")
            drag(*shown.place)
            t.app.no_overlay()
            file = t.file("jpg", n + 1)
        sizes.append(file.stat().st_size)
        with Image.open(file) as picture:
            same("it is a JPEG", picture.format, "JPEG")
            pictures.append(float(abs(pixels(picture.convert("RGB")) - pixels(content)).mean()))
    true(f"each is smaller than the one before: {sizes}", all(one > other for one, other in zip(sizes, sizes[1:])))
    true(f"the first is the nearest and the last is the farthest from the page: {pictures}", pictures[0] == min(pictures) and pictures[-1] == max(pictures))


@mine("how many bytes a picture may have", "Max file size: any (default), 1, 5, 10, 25, 50, 100 or 500 MB")
def _(t):
    begin(t, {key: value for key, value in KEEPS.items() if key != "MaxScreenshotMegabytes"})
    pane = Pane(t, "Capture", large=False)
    choices = [("Any size", 0, 0), *((f"{size} MB", size, n) for n, size in enumerate((1, 5, 10, 25, 50, 100, 500), 1))]
    pane.choose("Max file size", "MaxScreenshotMegabytes", choices[1:] + choices[:1], shown="Any size")
    content = noise((1100, 700))

    def file_with(count):
        with reading.Shown(t, content) as shown:
            t.app.capture("capture")
            drag(*shown.place)
            t.app.no_overlay()
            return t.file(count=count, seconds=20)

    any_size = file_with(1)
    true(f"{any_size.name} with any size has {any_size.stat().st_size} bytes", any_size.suffix == ".png" and any_size.stat().st_size > 2_000_000)
    page.to_front(pane.handle)
    pane.choose("Max file size", "MaxScreenshotMegabytes", [("1 MB", 1, 1)], is_long=True)
    small = file_with(2)
    true(f"{small.name} with 1 MB has {small.stat().st_size} bytes", small.suffix == ".jpg" and 300_000 < small.stat().st_size <= 1_000_000)
    page.to_front(pane.handle)
    pane.choose("Max file size", "MaxScreenshotMegabytes", [("5 MB", 5, 2)], is_long=True)
    same("with 5 MB it stays as it is", file_with(3).stat().st_size, any_size.stat().st_size)


@mine("what is not in a picture is white in JPG and BMP", "See-through parts become white in JPG and BMP")
def _(t):
    for number, ending in ((1, "jpg"), (2, "bmp"), (0, "png")):
        begin(t, KEEPS | {"CaptureImageFormat": number, "LastCaptureMode": 1, "DefaultCaptureMode": 1})
        t.page.to_front()
        t.app.capture("capture")
        t.app.press("Freeform select")
        move(600, 300), mouse_down()
        for x, y in ((700, 400), (800, 500), (600, 500), (400, 500), (500, 400), (602, 302)):
            move(x, y)
            time.sleep(0.03)
        mouse_up()
        t.app.no_overlay()
        file = t.file(ending)
        with Image.open(file) as picture:
            corner, middle = picture.convert("RGBA").getpixel((3, 3)), picture.convert("RGB").getpixel((picture.width // 2, picture.height - 20))
        if ending == "png":
            same("how much of the corner is seen in the PNG", corner[3], 0)
        else:
            true(f"the corner of the {ending} is {corner}", min(corner) >= 252)
        true(f"the middle of the {ending} is the page, not {middle}", min(middle) < 235)


# Where it goes, and its name

@mine("a folder that is not there", "A full disk or missing folder shows \"Save failed\" with the reason", "A failed path or folder shows an error that says to choose another folder", errors=True)
def _(t):
    true("this computer has no drive Q", not Path("Q:/").exists())
    begin(t, KEEPS | {"SaveDirectory": "Q:\\captures", "AfterCapture": 1})
    take(t)
    text = t.app.message("Save failed", 12)
    true(f"{text!r} says what to do", "Choose another folder or check write permissions." in text)
    true(f"{text!r} says which folder and why", "Q:\\captures" in text and len(text.split("Q:\\captures", 1)[1]) > 8)
    true("the picture is copied all the same", copied_picture())
    true("its preview stays", t.app.preview())


@mine("ten thousand files with the same name", "After that a random name is used")
def _(t):
    begin(t, KEEPS | {"FileNameTemplate": "many", "SaveInMonthlyFolders": False})
    folder = CAPTURES
    folder.mkdir(parents=True, exist_ok=True)
    names = ["many.png", *(f"many ({n}).png" for n in range(2, 10_000))]
    try:
        for name in names[:-1]:
            (folder / name).touch()
        take(t)
        last = folder / names[-1]
        new = lambda: [(file.name, file.stat().st_size) for file in folder.iterdir() if file.name not in names[:-1] or file.stat().st_size]
        try:
            wait("the last number is used", lambda: last.exists() and last.stat().st_size, 40)
        except Fail as why:
            raise Fail(f"{why}; new are {new()[:5]}") from None
        before = set(names)
        take(t)
        new = wait("one more file", lambda: next((file for file in folder.glob("many*.png") if file.name not in before and file.stat().st_size), None), 15)
        true(f"{new.name} has something else than a number", re.fullmatch(r"many \([0-9a-f]{8,32}\)\.png", new.name) and not new.name[6:-5] == "10000")
    finally:
        for file in folder.glob("many*.png"):
            file.unlink()


@mine("the app in the name", "{process}: the app in front, or \"unknown\"", "An example name is shown with fixed values")
def _(t):
    begin(t, KEEPS | {"FileNameTemplate": "of {process} {w}x{h}"})
    take(t)
    program = Path(sys.executable).stem.lower()
    wait("a capture over the page", lambda: t.files("png"))
    same("its name", t.file("png").name.lower(), f"of {program} 600x300.png")
    pane = Pane(t, "Capture")
    pane.see("File name pattern")
    true("the example has other values, always the same", any(part.name == "Preview: of game 1920x1080.png" for part in pane.read()))


class Watch:
    """Every change of the names in a folder: (what, name)."""
    WHAT = {1: "new", 2: "gone", 3: "changed", 4: "was", 5: "is"}

    def __init__(self, folder):
        self.folder = str(folder)

    def __enter__(self):
        self.handle = win32file.CreateFile(self.folder, 1, 7, None, win32con.OPEN_EXISTING, win32con.FILE_FLAG_BACKUP_SEMANTICS | win32con.FILE_FLAG_OVERLAPPED, None)
        self.overlapped = pywintypes.OVERLAPPED()
        self.overlapped.hEvent = win32event.CreateEvent(None, True, False, None)
        self.buffer = win32file.AllocateReadBuffer(65536)
        self.found = []
        self.ask()
        return self

    def ask(self):
        win32event.ResetEvent(self.overlapped.hEvent)
        win32file.ReadDirectoryChangesW(self.handle, self.buffer, False, 1 | 8 | 16, self.overlapped)

    def seen(self):
        while win32event.WaitForSingleObject(self.overlapped.hEvent, 300) == win32event.WAIT_OBJECT_0:
            size = win32file.GetOverlappedResult(self.handle, self.overlapped, True)
            self.found += [(self.WHAT[what], name) for what, name in win32file.FILE_NOTIFY_INFORMATION(self.buffer, size)]
            self.ask()
        return self.found

    def __exit__(self, *_):
        self.handle.Close()


def swapped(events, name):
    """A new file beside it got the content, and then its name."""
    events = [event for event in events if event[1].startswith(name)]
    names = [event for event in events if event[0] != "changed" or event[1] == name]
    true(f"{name} is written as a whole: {events}", ("new", name + ".tmp") in events and ("was", name + ".tmp") in events and events.index(("new", name + ".tmp")) < events.index(("was", name + ".tmp")))
    after = names[names.index(("was", name + ".tmp")) + 1]
    same("what became of it", after, ("is", name))
    # Until then the old one is as it was.
    same("what happened to it before", [event for event in events[:events.index(("was", name + ".tmp"))] if event == ("changed", name)], [])


@mine("settings are written beside the old ones", "The file is written whole to .tmp first, then swapped in")
def _(t):
    begin(t, {"ShowCursor": False})
    pane = Pane(t, "Capture")
    part = pane.see("Show recent captures after capture", SWITCH)
    with Watch(page.data()) as watch:
        part.click()
        is_saved(t, "ShowRecentCapturesAfterCapture", True)
        swapped(watch.seen(), "settings.json")


@mine("a picture is written beside the old one", "The file is written beside the old one and then swapped, so a crash never leaves half a file")
def _(t):
    begin(t, KEEPS)
    take(t)
    file = t.file("png")
    before = file.read_bytes()
    t.app.run("open", str(file))
    window = t.app.window(past.EDITOR, 15)
    time.sleep(0.6)
    page.to_front(window.handle)
    keys("r")
    x, y = (window.area[0] + window.area[2]) // 2, (window.area[1] + window.area[3]) // 2
    drag(x - 80, y - 40, x + 80, y + 40)
    time.sleep(0.3)
    with Watch(file.parent) as watch:
        keys("ctrl+s")
        wait("the file has the drawing", lambda: file.read_bytes() != before)
        swapped(watch.seen(), file.name)
    with Image.open(file) as picture:
        picture.load()
        same("its size", picture.size, (600, 300))


# The clipboard

@mine("the clipboard is taken during a capture", "Then a message says the Windows clipboard is busy", "A failed copy shows an error, and saving goes on", errors=True)
def _(t):
    begin(t, KEEPS)
    t.page.to_front()
    t.app.capture("capture")
    move(*AREA[:2])
    mouse_down()
    move(*AREA[2:])
    with reading.HeldClipboard():
        mouse_up()
        text = t.app.message("Copy failed", 10)
    true(f"{text!r}", "Windows clipboard is busy or unavailable. Try again in a moment." in text)
    same("the size of the file", t.picture().size, (600, 300))
    wait("history has it", lambda: t.app.history())


@mine("copying a capture whose file is gone", "Copying files that are gone or an empty list gives a clear error (Services/Clip", errors=True)
def _(t):
    one = past.shot("soon gone.png")
    film = past.shot("gone too.mp4", 90, kind=3, data=b"no film")
    past.begin(t, one, film)
    past.open_page(t)
    card = past.card(t, "soon gone.png")
    copy("as before")
    # The card and its menu go soon after its file, so this has to be fast.
    past.rows_of_menu(t, card)
    row = t.app.part("Copy image", kind="menu item")
    Path(one.path).unlink()
    row.click()
    text = t.app.message("File missing")
    true(f"{text!r} names it", "soon gone.png" in text)
    same("the clipboard", copied_text(), "as before")


# Deleting a recording

@check("deleting waits for another program", "A recording deleted in its editor goes to the bin or Trash", "It waits up to 5 seconds for another app to let go of the recording", fresh=True, settings=recording.PLAIN)
def _(t):
    file = recording.edited(t, recording.SIX())
    held = win32file.CreateFile(str(file), win32con.GENERIC_READ, win32con.FILE_SHARE_READ | win32con.FILE_SHARE_WRITE, None, win32con.OPEN_EXISTING, 0, None)
    try:
        t.app.press("Delete", window=recording.EDITING)
        time.sleep(2)
        true("it is still there after 2 seconds", file.exists())
        same("messages until then", [title for title, _ in t.app.messages() if "failed" in title], [])
    finally:
        held.Close()
    wait("it is deleted once nobody has it", lambda: not file.exists(), 4)
    true("it is in the Recycle Bin", past.in_bin(file.name))


@check("deleting gives up after a while", "After that it says another app is still using it", errors=True, fresh=True, settings=recording.PLAIN)
def _(t):
    file = recording.edited(t, recording.SIX())
    held = win32file.CreateFile(str(file), win32con.GENERIC_READ, win32con.FILE_SHARE_READ | win32con.FILE_SHARE_WRITE, None, win32con.OPEN_EXISTING, 0, None)
    try:
        t.app.press("Delete", window=recording.EDITING)
        true("the reason", "Another app is still using this recording." in t.app.message("Delete failed", 15))
    finally:
        held.Close()
    true("the recording is still there", file.exists())
    wait("history still has it", lambda: any(row["file_path"].lower() == str(file).lower() for row in t.app.history()))


# Recent captures

@check("recent captures of nobody", "With no captures it says so", fresh=True)
def _(t):
    shown_there.recent(t, [])
    wait("it says that there are none", lambda: "No recent captures" in t.app.text(shown_there.RECENT))


@check("copying a recent capture says so", "After copying it says \"Copied\"", fresh=True)
def _(t):
    files = shown_there.many(2)
    window = shown_there.recent(t, [(file, 0) for file in files])
    copy()
    quiet = window.status
    click(*window.copy(1))
    same("what is copied", wait("a copied picture", copied_picture).size, (200, 120))
    true("a text comes below the list", differs(window.status, quiet) > 0.01)
    true("the text is Copied", "Copied" in t.app.text(shown_there.RECENT))


# History

@check("a menu for each kind", "Menu: Print, for screenshots", fresh=True)
def _(t):
    past.begin(t, past.shot("picture.png"), past.shot("moving.gif", 90, kind=1), past.shot("cut out.png", 120, kind=2))
    past.open_page(t)
    rows = past.rows_of_menu(t, past.card(t, "picture.png"))
    true(f"Print is one of {rows}", "Print" in rows)
    keys("esc")
    for tab, kind, name in ((past.VIDEOS, "GIF", "moving.gif"), (past.STICKERS, "sticker", "cut out.png")):
        past.choose(t, "History category", tab)
        one = wait(f"the card of {name}", lambda: next((part for part in t.app.parts(past.SETTINGS) if part.is_shown and part.name.endswith(f", {name}")), None))
        rows = past.rows_of_menu(t, one)
        true(f"no Print for {name}: {rows}", "Print" not in rows)
        keys("esc")
        time.sleep(0.3)


@check("deleted is deleted", "There is no undo or restore in the app itself; files come back only from the bin", fresh=True)
def _(t):
    name = f"away {time.time_ns()}.png"
    past.begin(t, past.shot(name), past.shot("stays.png", 90))
    past.open_page(t)
    past.do(t, past.card(t, name), "Delete")
    past.asks(t, "Delete")
    past.answer(t, "Delete")
    past.no_card(t, name)
    true("it is in the Recycle Bin", past.in_bin(name))
    window = t.app.window(past.SETTINGS)
    # Below the title bar of Windows.
    top = window.area[1] + 40
    page.to_front(window.handle)
    keys("ctrl+z")
    time.sleep(0.8)
    past.no_card(t, name)
    names = [part.name for part in t.app.parts(past.SETTINGS) if part.is_shown and part.top > top] + past.rows_of_menu(t, past.card(t, "stays.png"))
    same("anything that brings it back", [one for one in names if re.search(r"\b(undo|restore)\b", one, re.I)], [])
    keys("esc")


@check("a long text on its card", "A cut text shows up to 1200 characters", fresh=True)
def _(t):
    words = " ".join(f"word{n:04}" for n in range(400))
    past.begin(t, texts=[(words, 60)])
    past.open_page(t, past.TEXTS)
    # Its name is not what it says, like in the old app. So how high it is has to do.
    high = lambda: (part := t.app.part("Recognized text", window=past.SETTINGS)).bottom - part.top
    cut = high()
    t.app.press("Show more text", window=past.SETTINGS)
    wait("everything is there", lambda: high() > cut * 2)
    copy("before")
    t.app.press("Copy text history item", window=past.SETTINGS)
    wait("the whole text is copied", lambda: copied_text() == words)


@check("old captures go at the start and with the page", "It runs in the background after start and when the history page is refreshed", fresh=True)
def _(t):
    past.begin(t, past.shot("old.png", 3 * past.DAY), past.shot("nearly.png", past.DAY - 75), past.shot("young.png", 60), more={"HistoryRetention": 1})
    old_at = time.time() + 75
    # The page was never open.
    wait("the old one is gone after the start", lambda: sorted(past.names_in_db(t)) == ["nearly.png", "young.png"], 15)
    past.open_page(t)
    past.card(t, "nearly.png")
    past.close_settings(t)
    time.sleep(max(0, old_at - time.time()) + 3)
    same("before the page is opened again", sorted(past.names_in_db(t)), ["nearly.png", "young.png"])
    past.open_page(t)
    wait("the one that became old goes when the page is opened", lambda: past.names_in_db(t) == ["young.png"], 15)


@check("clearing by age and the files", "Also delete the saved files: on or off, default off, goes to the Recycle Bin", fresh=True)
def _(t):
    for recycles in (None, True):
        name = f"outside {time.time_ns()}.png"
        one = past.shot(name, 3 * past.DAY, folder=past.OUTSIDE)
        past.begin(t, one, past.shot("young.png", 60), more={"HistoryRetention": 1, "HistoryRetentionRecyclesFiles": bool(recycles)})
        wait("history lost it", lambda: past.names_in_db(t) == ["young.png"], 15)
        if recycles:
            wait("its file is gone", lambda: not Path(one.path).exists(), 5)
            true("it is in the Recycle Bin", past.in_bin(name))
        else:
            time.sleep(1.5)
            true("its file stays", Path(one.path).exists())
            Path(one.path).unlink()
    settings = json.loads((DATA / "settings.json").read_text(encoding="utf-8-sig"))
    settings.pop("HistoryRetentionRecyclesFiles")
    t.app.stop()
    (DATA / "settings.json").write_text(json.dumps(settings), encoding="utf-8")
    t.app.launch()
    past.open_page(t)
    t.app.press("Settings", window=past.SETTINGS, kind="radio button")
    true("it is off by itself", wait("the switch", lambda: next((part for part in t.app.parts(past.SETTINGS) if SWITCH(part) and part.is_shown and part.name.startswith("Also delete the saved files")), None)).has("off"))


@check("a portable copy leaves the history of others alone", "A portable copy only looks in its own folder", fresh=True)
def _(t):
    folders = [setup.APP_DATA / "OddSnap/history/2025-01", setup.APP_DATA / "Yoink/history/2025-01", past.YOINK_PICTURES / "2025-01"]
    was = [folder.parent.parent if folder.parent.name == "history" else folder.parent for folder in folders]
    same("folders of other copies before", [str(folder) for folder in was if folder.exists()], [])

    def fill():
        for n, folder in enumerate(folders):
            folder.mkdir(parents=True)
            (folder / f"of another {n}.png").write_bytes(past.png())

    try:
        past.begin(t, past.shot("own.png"), before=fill)
        past.open_page(t)
        past.card(t, "own.png")
        time.sleep(3)
        same("history", past.names_in_db(t), ["own.png"])
        for n, folder in enumerate(folders):
            true(f"{folder} is as it was", (folder / f"of another {n}.png").read_bytes() == past.png())
    finally:
        for folder in was:
            shutil.rmtree(folder, ignore_errors=True)


# Where a copy has its things

@contextlib.contextmanager
def alone(t, name, kind):
    """Another copy, with nothing of others before and after."""
    setup.forget_usual()
    copy_of_it = setup.Copy(t, name, kind)
    try:
        yield copy_of_it
        log = "".join(file.read_text(encoding="utf-8", errors="replace") for file in (copy_of_it.data / "logs").glob("*.log"))
        bad = [line for line in log.splitlines() if "unexpected:" in line or "[ERROR]" in line]
        same("what went wrong in its log", bad, [])
    finally:
        copy_of_it.__exit__()
        setup.forget_entries()
        setup.forget_usual()
        shutil.rmtree(setup.USUAL_HISTORY, ignore_errors=True)
        t.app.wanted = None


def simple(**more):
    return json.dumps(setup.QUIET | {"StartWithWindows": False, "CreateStartMenuShortcut": False, "InterfaceLanguage": "en"} | more)


@check("where an installed copy has its things", "File is settings.json in the OddSnap folder of the user's app data", "The folder is OddSnap in Pictures", fresh=True)
def _(t):
    own = PICTURES / "OddSnap"
    before = set(own.rglob("*")) if own.exists() else set()
    try:
        with alone(t, "installed one", "installed") as other:
            setup.USUAL_DATA.mkdir(parents=True, exist_ok=True)
            file = setup.USUAL_DATA / "settings.json"
            file.write_text(simple(SoundVolume=35, SaveInMonthlyFolders=False), encoding="utf-8")
            other.launch()
            time.sleep(1.5)
            t.page.to_front()
            other.capture("capture")
            drag(*AREA)
            other.no_overlay()
            new = wait("a capture in Pictures", lambda: [one for one in own.glob("*.png") if one not in before], 12)
            same("its name", new[0].name, "shot.png")
            pane = Pane(SimpleNamespace(app=other), "General", large=False)
            same("the volume in that file is used", pane.see("Sound volume", lambda part: part.number is not None).number, 35)
            true("nothing is beside the program", not (Path(other.program).parent / "OddSnap").exists())
    finally:
        for one in own.rglob("*.png") if own.exists() else []:
            if one not in before:
                one.unlink()
        if own.exists() and not before:
            shutil.rmtree(own, ignore_errors=True)


@check("settings of the version before", "Without a file, older settings from app data are copied: OddSnap first, then Yoink", fresh=True)
def _(t):
    with alone(t, "after yoink", "installed") as other:
        old = setup.APP_DATA / "Yoink"
        old.mkdir(parents=True, exist_ok=True)
        text = simple(SoundVolume=45)
        (old / "settings.json").write_text(text, encoding="utf-8")
        other.launch()
        wait("they are copied", lambda: (setup.USUAL_DATA / "settings.json").exists())
        time.sleep(1)
        same("the volume of before", other.settings()["SoundVolume"], 45)
        same("the old file", (old / "settings.json").read_text(encoding="utf-8"), text)
        # Once there are own ones, the old ones do not count.
        other.stop()
        (setup.USUAL_DATA / "settings.json").write_text(simple(SoundVolume=55), encoding="utf-8")
        other.launch()
        time.sleep(1.5)
        same("the own volume", other.settings()["SoundVolume"], 55)


@check("a portable copy with older data elsewhere", "A portable copy with older data in app data keeps using that", fresh=True)
def _(t):
    with alone(t, "older portable", "portable") as other:
        setup.USUAL_DATA.mkdir(parents=True, exist_ok=True)
        (setup.USUAL_DATA / "settings.json").write_text(simple(SoundVolume=25), encoding="utf-8")
        other.launch()
        time.sleep(1.5)
        pane = Pane(SimpleNamespace(app=other), "General", large=False)
        same("the volume of before", pane.see("Sound volume", lambda part: part.number is not None).number, 25)
        true("it makes no folder of its own", not (other.root / "OddSnap").exists())


@check("portable data in the folder of updates", "Portable data left in an update folder is moved out", fresh=True)
def _(t):
    with alone(t, "rescued", "portable") as other:
        old = other.root / "current" / "OddSnap"
        old.mkdir()
        (old / "settings.json").write_text(simple(SoundVolume=65), encoding="utf-8")
        (old / "mine.txt").write_text("keep me", encoding="utf-8")
        other.launch()
        wait("the data is beside the folder", lambda: (other.root / "OddSnap/settings.json").exists())
        time.sleep(1)
        same("the volume", other.settings()["SoundVolume"], 65)
        same("everything else came along", (other.root / "OddSnap/mine.txt").read_text(encoding="utf-8"), "keep me")
        true("the old place is gone", not old.exists())


@mine("a shortcut of old that means nothing", "Old ruler shortcut pair, not used any more")
def _(t):
    begin(t, KEEPS | {"RulerHotkeyModifiers": 7, "RulerHotkeyKey": 0x59, "ToolHotkeys": None})
    t.page.to_front()
    keys("ctrl+alt+shift+y")
    # Nothing in the settings changes it any more, but it still opens the ruler for who has it, like in the old app.
    wait("the capture screen", t.app.overlay)
    true("the ruler is chosen", "mode=ruler" in t.app.log())
    keys("esc")
    t.app.no_overlay()


# The window

@mine("one window with its name", "Settings is one window named \"OddSnap Settings\", 800 x 640")
def _(t):
    begin(t)
    for _ in range(2):
        t.app.run("settings")
        window = page.the_window(t)
        time.sleep(0.5)
    same("windows with settings", len([one for one in windows_of() if one.kind == page.SETTINGS and win32gui.IsWindowVisible(one.handle)]), 1)
    w, h = page.size_of(win32gui.GetWindowRect(window.handle))
    left, top, right, bottom = work_area()
    # As tall as three quarters of the screen allow, and Windows counts the edges that nobody sees.
    wanted = min(max((bottom - top) * 0.75, 480), 640)
    true(f"{w} x {h} is 800 x {wanted}", abs(w - 800) <= 2 and -8 <= h - wanted <= 2)
    same("its name", win32gui.GetWindowText(window.handle), "Settings")


@mine("the title fades behind another window", "Title text fades to 55% when the window is not active")
def _(t):
    begin(t)
    pane = Pane(t, large=False)
    # The bar at the top is not told as a text.
    title = SimpleNamespace(area=(pane.area[0] + 36, pane.area[1] + 8, pane.area[0] + 120, pane.area[1] + 30))

    def strength():
        found = pixels(screen(title.area)).mean(axis=-1)
        return float(abs(found - numpy.median(found)).max())

    move(900, 900)
    page.to_front(pane.handle)
    time.sleep(0.6)
    strong = strength()
    # The other window stays below, so the title can be seen.
    user32.SetWindowPos(t.page.window, 1, 0, 0, 0, 0, 0x13)
    t.page.to_front()
    user32.SetWindowPos(pane.handle, -1, 0, 0, 0, 0, 0x13)
    time.sleep(0.6)
    true("another window is active", front() != pane.handle)
    share = strength() / strong
    true(f"the title has {share:.2f} of its strength", 0.35 <= share <= 0.65)


@mine("the buttons of a narrow window", "A narrow window gets a menu button and a search button in the title bar")
def _(t):
    begin(t)
    pane = Pane(t, large=False)
    in_bar = lambda: sorted(part.name for part in pane.read() if part.is_shown and BUTTON(part) and part.bottom <= pane.area[1] + 50 and part.name in ("Open menu", "Search settings"))
    user32.SetWindowPos(pane.handle, 0, 0, 0, 800, 634, 0x16)
    time.sleep(0.5)
    same("in a wide window", in_bar(), [])
    user32.SetWindowPos(pane.handle, 0, 0, 0, 640, 600, 0x16)
    time.sleep(0.5)
    same("in a narrow window", in_bar(), ["Open menu", "Search settings"])


@mine("sizes of texts and fields", "Page title is shown at the top in size 28", "Page titles are 28", "Normal text is 14", "Small text is 12", "Buttons, fields and menu rows are 32 high", "Answer buttons are at least 96 wide",
      "Small question windows are 448 wide", "Dialog titles are 20")
def _(t):
    begin(t, {"CaptureImageFormat": 0})
    pane = Pane(t, "Capture")
    height = lambda part: part.bottom - part.top
    text = lambda name: next(part for part in pane.read() if TEXT(part) and part.is_shown and part.name == name)
    heading = next(part for part in pane.read() if TEXT(part) and part.name == "Capture" and part.is_shown and part.left > pane.area[0] + 200)
    true(f"the title is at the top: {heading.top - pane.area[1]}", heading.top - pane.area[1] < 110)
    # A line of Segoe UI is a third higher than its letters.
    line = lambda name, part, size: true(f"{name} is {height(part)} high, for size {size}", abs(height(part) - size * 1.33) <= 1.5)
    line("the title of the page", heading, 28)
    box = pane.see("Max image size", LIST)
    line("the name of a row", text("Max image size"), 14)
    line("its description", text("Shrink captures that are larger than this."), 12)
    same("how high a list is", height(box), 32)
    pane.go("General")
    button = pane.see("Export settings", BUTTON)
    same("how high a button is", height(button), 32)
    pane.see("Reset settings", BUTTON).click()
    title = wait("the question", lambda: next((part for part in t.app.parts(past.SETTINGS) if TEXT(part) and part.is_shown and part.name == "Reset Settings"), None))
    time.sleep(0.5)
    parts = [part for part in t.app.parts(past.SETTINGS) if part.is_shown and title.left - 24 <= part.left and part.right <= title.left + 424 and title.top - 24 <= part.top <= title.top + 200]
    answers = [part for part in parts if BUTTON(part) and part.name in ("Reset", "Cancel")]
    # 24 on both sides, and 1 for the border.
    wide = max(part.right for part in answers) - min(part.left for part in answers) + 50
    true(f"the question is {wide} wide", abs(wide - 448) <= 2)
    true(f"answers: {[(part.name, part.right - part.left, height(part)) for part in answers]}", len(answers) >= 2 and all(part.right - part.left >= 96 and height(part) == 32 for part in answers))
    line(f"{title.name!r}", title, 20)
    keys("esc")
    wait("the question is gone", lambda: not any(part.is_shown and part.name == "Reset Settings" for part in t.app.parts(past.SETTINGS)))


def frames(area, seconds):
    """What is there, again and again."""
    found, began = [], time.perf_counter()
    while time.perf_counter() - began < seconds:
        at = time.perf_counter() - began
        found.append((at, numpy.asarray(screen(area).convert("L")).astype(int)))
    return found


def top_of(picture, back):
    """The first row with something on it, or None."""
    rows = (abs(picture - back) > 12).any(axis=1).nonzero()[0]
    return int(rows[0]) if len(rows) else None


@mine("a page slides in", "A new page slides in 28 pixels in 200 ms, from below or above depending on the page order", "Disable animations works at once")
def _(t):
    was = ctypes.c_int()
    user32.SystemParametersInfoW(0x1042, 0, ctypes.byref(was), 0)
    user32.SystemParametersInfoW(0x1043, 0, ctypes.c_void_p(1), 2)
    try:
        begin(t, {"DisableAnimations": False})
        pane = Pane(t, "General")
        for name in ("Recording", "General"):
            pane.go(name)
        # The title stays, and what is below it moves. So this is the name of the first group.
        find = lambda: next(part for part in pane.read() if TEXT(part) and part.is_shown and part.name in ("Startup", "Recording") and part.left > pane.area[0] + 200 and part.bottom - part.top <= 26)
        title = find()
        area = (title.left - 2, title.top - 32, title.left + 240, title.top + 74)

        def offsets(name):
            """How far from its place the title is, in each frame where it is seen."""
            item = next(part for part in pane.menu(True) if part.name == name)
            move(*item.middle)
            time.sleep(0.4)
            mouse_down(), mouse_up()
            found = frames(area, 0.8)
            back = int(numpy.median(found[-1][1]))
            end = 28 + top_of(found[-1][1][28:], back)
            # What the title looks like at its place, so rows of the old page are not taken for it.
            letters = (abs(found[-1][1] - back) > 40)[end:end + 24]
            moved = []
            for at, picture in found:
                now = abs(picture - back) > 40
                for by in range(-28, 29):
                    part = now[end + by:end + by + 24] if end + by >= 0 else now[:0]
                    if part.shape == letters.shape and letters.any() and (part == letters).mean() > 0.985 and part.any():
                        moved.append((round(at, 3), by))
                        break
            return moved

        for name, sign, side in (("Recording", 1, "below"), ("General", -1, "above")):
            moved = offsets(name)
            away = [(at, by) for at, by in moved if by]
            true(f"{name} comes from {side}: {moved[:12]}", away and all(by * sign > 0 for _, by in away))
            true(f"{name} is at its place in time: {away[-1]}", away[-1][0] < 0.45)
        pane.go("General")
        pane.flip("Disable animations", "DisableAnimations", True)
        pane.scroll(40)
        for name in ("Recording", "General"):
            moved = offsets(name)
            same(f"places of {name} without animations", sorted({by for _, by in moved}), [0])
    finally:
        user32.SystemParametersInfoW(0x1043, 0, ctypes.c_void_p(was.value), 2)


# Tools

@mine("every tool is on at first", "All tools are on by default")
def _(t):
    begin(t)
    rows = page.Rows(t)
    rows.pane.read()
    switches = [part for part in rows.pane.all if SWITCH(part)]
    tools = [part for part in switches if part.name.startswith("Enable tool: ")]
    same("the tools with a switch", sorted(part.name.split(": ", 1)[1] for part in tools), sorted(name for tool, name in page.TOOLS.items() if tool[0] != "_"))
    same("those that are off", [part.name for part in tools if part.has("off")], [])


@mine("a tool that is dragged to the edge", "Dragging within 56 pixels of the edge scrolls the page")
def _(t):
    begin(t)
    rows = page.Rows(t)
    user32.SetWindowPos(rows.pane.handle, 0, 40, 40, 820, 560, 0x14)
    time.sleep(0.5)
    one = rows.row("Text")
    left, top, right, bottom = rows.pane.area
    x = one.left + 6
    place = lambda: next((part.top for part in rows.pane.read() if TEXT(part) and part.name == "Toolbar"), None)
    before = place()
    drag(x, one.middle[1], x, bottom - 120, release=False, steps=20)
    time.sleep(0.7)
    same("the page while the row is far from the edge", place(), before)
    move(x, bottom - 24)
    time.sleep(1)
    after = place()
    true(f"the page goes down near the edge: {before} -> {after}", after is None or after <= 0 or before - after > 150)
    keys("esc")
    mouse_up()
    time.sleep(0.5)
    same("the order after Esc", saved(t, "ToolbarToolOrderIds"), None)


# Languages

@mine("shortcuts in Arabic", "Shortcuts always read left to right with English digits")
def _(t):
    looks = []
    for language in ("en", "ar"):
        begin(t, {"InterfaceLanguage": language, "FullscreenHotkeyModifiers": 3, "FullscreenHotkeyKey": 0x37})
        t.app.run("settings")
        window = page.the_window(t)
        user32.SetWindowPos(window.handle, 0, 40, 20, 1100, 940, 0x14)
        time.sleep(1)
        items = sorted((part for part in t.app.parts() if part.kind == "list item" and part.is_shown and 150 < part.right - part.left < 230), key=lambda part: part.top)
        # General, Previews, Tools.
        items[2].click()
        time.sleep(0.8)
        find = lambda: next((part for part in t.app.parts() if BUTTON(part) and part.is_shown and part.top > window.area[1] + 60 and part.bottom < window.area[1] + 900
                             and any(re.fullmatch(r"Ctrl ?\+ ?Alt ?\+ ?7|Alt ?\+ ?Ctrl ?\+ ?7", text) for text in (page.help_of(part) or "", part.value or "", part.name))), None)
        move(window.area[0] + 600, window.area[1] + 500)
        part = None
        for _ in range(12):
            part = find()
            if part:
                break
            wheel(-3)
            time.sleep(0.3)
        true(f"the shortcut with a 7 in {language}", part)
        move(window.area[0] + 600, window.area[1] + 50)
        time.sleep(0.4)
        found = pixels(screen((part.left + 4, part.top + 4, part.right - 4, part.bottom - 4))).mean(axis=-1)
        ink = abs(found - numpy.median(found)) > 60
        columns, lines = ink.any(axis=0).nonzero()[0], ink.any(axis=1).nonzero()[0]
        looks.append(ink[lines[0]:lines[-1] + 1, columns[0]:columns[-1] + 1])
    true(f"the same letters in the same order: {[look.shape for look in looks]}", looks[0].shape == looks[1].shape and (looks[0] == looks[1]).mean() > 0.97)


@mine("digits in Arabic", "Digits are the English ones in every language")
def _(t):
    for language in ("ar", "hi", "th"):
        begin(t, {"InterfaceLanguage": language})
        t.app.run("settings")
        window = page.the_window(t)
        time.sleep(1)
        count = lambda: sorted((part for part in t.app.parts() if part.kind == "list item" and part.is_shown and 150 < part.right - part.left < 230), key=lambda part: part.top)
        texts = []
        wait(f"the pages in {language}", lambda: len(count()) > 8)
        for n in range(len(count())):
            count()[n].click()
            time.sleep(0.6)
            texts += [text for part in t.app.parts() for text in (part.name, part.value or "")]
        true(f"there are digits in {language}, {len(texts)} texts", sum(bool(re.search("[0-9]", text)) for text in texts) > 10)
        same(f"other digits in {language}", [text for text in texts if any(letter.isdigit() and letter not in "0123456789\u00b2\u00b3" for letter in text)], [])
        win32gui.PostMessage(window.handle, win32con.WM_CLOSE, 0, 0)


def readers():
    """The languages that Windows can read, as it says itself."""
    ask = "[Windows.Media.Ocr.OcrEngine,Windows.Foundation,ContentType=WindowsRuntime] > $null; [Windows.Media.Ocr.OcrEngine]::AvailableRecognizerLanguages | ForEach-Object { $_.LanguageTag + '|' + $_.DisplayName }"
    done = subprocess.run(["powershell.exe", "-NoProfile", "-Command", "[Console]::OutputEncoding=[Text.Encoding]::UTF8; " + ask], capture_output=True, timeout=60)
    return [line.split("|", 1) for line in done.stdout.decode("utf-8", "replace").splitlines() if "|" in line]


@mine("the languages that Windows can read", "OCR language: Auto or a language the system can read, default Auto", "Windows uses its own text reader", "Language list shows the languages the system has, and \"Auto (system language)\" first", "Settings say how many languages there are")
def _(t):
    known = readers()
    true("Windows can read a language", known)
    begin(t)
    pane = Pane(t, "OCR")
    count = len(known)
    pane.see("OCR language")
    said = "1 language available from Windows" if count == 1 else f"{count} languages available from Windows"
    true(f"the page says {said!r}", any(part.name == said for part in pane.read()))
    button = next(part for part in pane.read() if part.name == "OCR language" and page.ANY(part) and part.is_shown)
    pane.shows(button, "Auto (system language)")
    button.click()
    time.sleep(0.5)
    rows = [part.name for part in sorted((part for part in t.app.parts() if part.kind == "list item" and part.is_shown and part.name.endswith(")")), key=lambda part: part.top)]
    same("the first one", rows[0], "Auto (system language)")
    same("all others", sorted(row.rsplit("(", 1)[1][:-1] for row in rows[1:]), sorted(tag for tag, _ in known))
    # One of them, and it stays.
    write(known[0][0])
    time.sleep(0.4)
    keys("enter")
    is_saved(t, "OcrLanguageTag", known[0][0])
    t.app.restart()
    pane = Pane(t, "OCR")
    same("the language after a restart", saved(t, "OcrLanguageTag"), known[0][0])


@mine("typing in a list of languages", "Language lists can be filtered by typing (UI/Settings")
def _(t):
    begin(t)
    pane = Pane(t, "OCR")
    pane.see("Default target language", page.ANY).click()
    time.sleep(0.5)
    before = {(part.name, part.area) for part in t.app.parts() if part.kind == "list item" and not part.is_shown}
    rows = lambda: [part.name for part in t.app.parts() if part.kind == "list item" and part.is_shown and part.right - part.left > 230 and (part.name, part.area) not in before]
    write("germ")
    wait(f"only German, not {rows()[:5]}", lambda: rows() and all("German" in name for name in rows()))
    keys("ctrl+a", "delete")
    write("qqqq")
    wait("it says that there are none", lambda: any(part.name == "No languages match that filter." and part.is_shown for part in t.app.parts()))
    keys("esc")
    time.sleep(0.4)
    true("nothing was chosen", saved(t, "OcrDefaultTranslateTo") in (None, "auto"))


# Contrast themes

@mine("a color of the theme that somebody changed", "Colors people changed in the theme are used too")
def _(t):
    back_of, is_near, set_contrast = page2.back_of, page2.is_near, page2.set_contrast
    begin(t)
    pane = Pane(t, large=False)
    index, old = (ctypes.c_int * 1)(5), None
    try:
        set_contrast(True)
        wait("the theme is on", lambda: user32.GetSysColor(5) != 0xFFFFFF, 20)
        time.sleep(2)
        old = user32.GetSysColor(5)
        # Dark blue. Windows keeps its colors with blue first.
        user32.SetSysColors(1, index, (wintypes.DWORD * 1)(0x40 << 16 | 0x10 << 8 | 0x08))
        # Windows only says that to programs that start later, unless it is changed in its own settings.
        begin(t)
        pane = Pane(t, large=False)
        wait(f"the window is dark blue, not {back_of(pane.handle)}", lambda: is_near(back_of(pane.handle), (0x08, 0x10, 0x40), 3), 10)
    finally:
        if old is not None:
            user32.SetSysColors(1, index, (wintypes.DWORD * 1)(old))
        set_contrast(False)
        time.sleep(3)


# Private info

@check("private info is hidden before anything gets the picture", "Private info is hidden before the file, history, copy or upload", "Works before the picture is saved, copied, uploaded or added to History", fresh=True)
def _(t):
    got = []

    def answer(asked):
        got.append(asked.body)
        return 200, web.said(success=True, data={"link": "https://i.imgur.com/hidden.png", "deletehash": "h"})

    with web.World(t, {"api.imgur.com": answer}) as world:
        web.ready(t, web.IMGUR, top={"HidePrivateInfo": True, "FindPrivateInfo": True, "AutoUploadScreenshots": True, "AutoIndexImages": False}, ImgurClientId="my id")
        picture, places = reading.private_page([["Mail", "jane.doe@example.com", "today"]])
        # The link takes the place of the copied picture.
        with reading.Shown(t, picture, (300, 60)) as shown:
            t.app.capture("capture")
            drag(*shown.place)
            t.app.no_overlay()
            file = t.picture(seconds=40)
        true("it is covered in the file", reading.is_black(file, places[0][1]))
        body = wait("the upload", lambda: next((bytes(one) for one in got if one), None), 20)
        start = body.find(b"\x89PNG")
        true("a PNG was sent", start >= 0)
        with Image.open(io.BytesIO(body[start:])) as sent:
            sent.load()
            true("it is covered in what was sent", reading.is_black(sent.convert("RGB"), places[0][1]))
        same("other servers", world.elsewhere, [])
        # OddSnap is stopped at the end of this.
        row = wait("history has it", lambda: t.app.history())[0]
    with Image.open(row["file_path"]) as kept:
        true("it is covered in history", reading.is_black(kept.convert("RGB"), places[0][1]))


@check("private info in a sticker stays", "Not used for stickers", fresh=True)
def _(t):
    sent = []

    def answer(asked):
        sent.append(asked.body)
        return web.ONLINE["api.remove.bg"]

    picture, places = reading.private_page([["Mail", "jane.doe@example.com", "today"]])
    with web.World(t, {"api.remove.bg": answer}):
        web.stickers(t, web.REMOVE_BG, HidePrivateInfo=True, FindPrivateInfo=True)
        with reading.Shown(t, picture, (300, 60)) as shown:
            t.app.capture("sticker")
            drag(*shown.place)
            t.app.no_overlay()
            body = wait("it is sent", lambda: next((bytes(one) for one in sent if one), None), 30)
    start = body.find(b"\x89PNG")
    true("a PNG was sent", start >= 0)
    with Image.open(io.BytesIO(body[start:])) as found:
        found.load()
        true("nothing is covered", reading.is_like(found.convert("RGB"), picture, 2))
