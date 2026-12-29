"""More of History: clearing by age, repair, older versions, uploads on cards, menus, codes and the filters of the search.

Many checks are those of Windows. Here the lists and menus of GTK are read in another way, files go to the trash of the
desktop, and a disk that is not there is a folder in /media.
"""
import contextlib
import importlib.util

import base
from base import *

PAGES = ["Image history", "Text history", "Video and GIF history", "Color history", "Sticker history", "Code history"]
# What is in each list, from the top.
LISTS = {
    "History category": PAGES,
    "upload state filter": ["All uploads", "Uploaded history items", "Not uploaded history items", "Failed upload history items"],
    "Auto-clear history": ["Never", "1 day", "7 days", "30 days", "3 months"],
}
NOWHERE = "/media/not-there"


def lend(part, names, behind=None, **other):
    """`borrow`, and everything is as before: `run.py` finds the parts of this folder by the same names. `behind`: other
    parts of Windows that this one takes its helpers from."""
    files = {name: file for name, file in sys.modules.items() if name.startswith("part_")}
    ours, own_keys = {name: getattr(base, name) for name in ("move", "KEYS")}, dict(base.KEYS)
    import ctypes
    import ctypes.wintypes
    only_there = {"ctypes": ctypes, "wintypes": ctypes.wintypes, "work_area": lambda: (0, 0, W, H), "_open_clipboard": None}
    for name, value in only_there.items():
        setattr(base, name, value)
    sys.modules.update(behind or {})
    try:
        return borrow(part, names, **other)
    finally:
        for name in [name for name in sys.modules if name.startswith("part_")]:
            del sys.modules[name]
        sys.modules.update(files)
        for name in only_there:
            delattr(base, name)
        base.move = ours["move"]
        ours["KEYS"].clear()
        ours["KEYS"].update(own_keys)
        base.KEYS = ours["KEYS"]


def private(name):
    """Another part of here, for what it knows and without its checks."""
    count, files = len(CHECKS), {name: file for name, file in sys.modules.items() if name.startswith("part_")}
    groups = [(one, one.group) for one in CHECKS if hasattr(one, "group")]
    about = importlib.util.spec_from_file_location(f"own_{name}", HERE / f"part_{name}.py")
    module = importlib.util.module_from_spec(about)
    try:
        about.loader.exec_module(module)
    finally:
        del CHECKS[count:]
        for one, group in groups:
            one.group = group
        for one in [one for one in sys.modules if one.startswith("part_")]:
            del sys.modules[one]
        sys.modules.update(files)
    return module


def change(name, words, without=()):
    """Other words where Linux says something else. `without`: lines that this check does not prove here."""
    # The newest one: this file can be read twice.
    one = next(one for one in reversed(CHECKS) if one.name == name)

    def again(code):
        what = lambda part: again(part) if isinstance(part, types.CodeType) else words.get(part, part) if isinstance(part, str) else part
        return code.replace(co_consts=tuple(what(part) for part in code.co_consts))

    act = one.act
    one.act = types.FunctionType(again(act.__code__), act.__globals__, act.__name__, act.__defaults__, act.__closure__)
    true(f"the lines of {name}", set(without) <= set(one.covers))
    one.covers = [line for line in one.covers if line not in without]


def choose(t, box, item):
    """The list opens on what is chosen, and Home goes to the first."""
    names = next(names for ending, names in LISTS.items() if box.endswith(ending))
    t.app.part(box, window=SETTINGS, seconds=12).click()
    time.sleep(0.5)
    keys("home", *["down"] * names.index(item), "enter")
    time.sleep(0.6)


def listed(t, box):
    """What is in a list, from the top. It is closed again."""
    before = {part.path for part in t.app.parts(SETTINGS)}
    t.app.part(box, window=SETTINGS, seconds=12).click()
    time.sleep(0.5)
    found = [part for part in t.app.parts(SETTINGS) if part.kind == "label" and part.path not in before and part.is_shown and part.name]
    keys("esc")
    time.sleep(0.4)
    return [part.name for part in sorted(found, key=lambda part: part.top)]


def show_picture(picture):
    file = WORK / "shown.png"
    picture.save(file)
    page = Page("picture", "Shown", file, "managed")
    return page.process, (300, 300, 300 + picture.width, 300 + picture.height)


@contextlib.contextmanager
def installed(t, errors=False):
    """The program of these checks is an installed one already, with the folders of a home that is only for them."""
    yield


def in_trash(name):
    return (TRASH / "files" / name).exists() and (TRASH / "info" / f"{name}.trashinfo").exists()


def desk():
    """`USER32`, and every size is as it is."""
    return SimpleNamespace(**vars(USER32) | {"GetDpiForWindow": lambda _: 96})


HERE_TOO = dict(choose=choose, show_picture=show_picture, READER="tesseract-v1", SETTINGS=SETTINGS, installed=installed, in_bin=in_trash, YOINK=CONFIG / "Yoink", YOINK_PICTURES=HOME / "Pictures" / "Yoink History", user32=desk())
NAMES = [
    "the newest 200 texts, colors and codes, and a code scanned twice", "an edited capture that is saved again", "what is listed after files changed on the disk", "quitting while the history file stays busy",
    "damage while OddSnap runs", "history that can't be read has a Retry button", "history of older versions moves in", "sizes, and the cards of recordings and stickers", "cards fill the row at every width",
    "5050 captures", "how often the page looks at the files", "small pictures of videos", "a video that could not be read gets another try", "deleting a capture that is open and pinned", "selecting",
    "clear all with the files elsewhere", "a delete that can't be written", "codes are copied and found", "pictures that can't be read", "what the cards say about reading", "search data of older versions",
]
past = lend("history", NAMES, **HERE_TOO)
_shot = past.shot


def shot(*what, path=None, **more):
    """A drive of Windows that is not there is a disk that is not there. Here `Q:` would only be a name in the folder."""
    return _shot(*what, path=path and re.sub(r"^[A-Z]:/", f"{NOWHERE}/", path.replace("\\", "/")), **more)


past.shot = shot
change("clear all with the files elsewhere", {"are moved to the Recycle Bin": "are moved to the Trash"})
# What is on the button itself is read further down.
change("selecting", {}, without=["\"Delete selected (3)\" takes the place of \"Clear all\""])
begin, open_page, card, cards, no_card, order, says, search, do, asks, answer = (getattr(past, name) for name in "begin open_page card cards no_card order says search do asks answer".split())
IMAGES, TEXTS, VIDEOS, COLORS, STICKERS, CODES = PAGES
previews = private("more_preview")
RED, GREEN, BLUE, DAY = past.RED, past.GREEN, past.BLUE, past.DAY
QUIET = {"AutoIndexImages": False}


def told(t, title, *texts, seconds=8):
    """A message with this title says all this. Also a high one, with more lines."""
    seen = []
    # Under the mouse a message has a tip, which can cover what it says.
    pointer = root().query_pointer()
    if pointer.root_x > W - 340 and pointer.root_y > H - 260:
        move(300, 300)

    def look():
        seen[:] = [Said(" ".join(word for word, _ in t.app.said(window))) for window in t.app.corner()]
        return any(title in one and all(text in one for text in texts) for one in seen)

    try:
        wait(title, look, seconds)
    except Fail:
        raise Fail(f"no message {title!r} with {texts}, but {[str(one) for one in seen]}") from None


def rows_now(t):
    """The rows of the menu that is open."""
    return [part for part in t.app.parts(SETTINGS) if part.is_row and part.is_shown and part.name]


def to_settings(t):
    """The second tab of the page."""
    t.app.press("Settings", window=SETTINGS, kind="toggle button")


# What is kept, and for how long

@check("captures are kept until that is turned off", "History is on by default", "History page has two tabs: Captures and Settings", "Save capture history: on or off, default on", settings=QUIET)
def _(t):
    begin(t)
    t.app.run("fullscreen")
    first = t.file("png")
    wait("it is in history", lambda: past.names_in_db(t) == [first.name])
    open_page(t)
    card(t, first.name)
    to_settings(t)
    true("the captures are away", not cards(t))
    switch = t.app.part("Save capture history", window=SETTINGS, kind="check box")
    true("it is on", switch.has("on"))
    switch.click()
    wait("it is saved", lambda: t.app.settings().get("SaveHistory") is False)
    t.app.press("Captures", window=SETTINGS, kind="toggle button")
    card(t, first.name)
    t.app.calm()
    t.app.run("fullscreen")
    t.file("png", count=2)
    time.sleep(1.5)
    same("captures in history", past.names_in_db(t), [first.name])


@check("every choice of how long captures stay", "Auto-clear: Never (default), 1 day, 7 days, 30 days, 3 months", "Choosing an auto-clear time clears old items at once", "Only history's own files are deleted; files saved elsewhere stay", settings=QUIET)
def _(t):
    outside = [shot("outside old.png", 40 * DAY, folder=past.OUTSIDE), shot("outside new.png", 60, folder=past.OUTSIDE)]
    begin(t, *past.aged(), *outside)
    open_page(t)
    time.sleep(1)
    same("captures with Never", len(t.app.history()), 8)
    to_settings(t)
    same("the choices", listed(t, "Auto-clear history"), LISTS["Auto-clear history"])
    for choice, stays in (("3 months", 7), ("30 days", 4), ("7 days", 3), ("1 day", 2)):
        choose(t, "Auto-clear history", choice)
        wait(f"{stays} are left after choosing {choice}", lambda: len(t.app.history()) == stays, 8)
    same("what is left", past.names_in_db(t), ["half a day.png", "outside new.png"])
    same("the setting", t.app.settings()["HistoryRetention"], 1)
    wait("the own old files are gone", lambda: [file.name for file in (HISTORY / past.month()).glob("*.png")] == ["half a day.png"])
    true("the old file elsewhere stays", Path(outside[0].path).exists())


@check("old files elsewhere go to the trash", "On Mac and Linux \"Also delete the saved files\" moves them to the trash", "Also delete the saved files: on or off, default off", settings=QUIET)
def _(t):
    old = shot("outside with history.png", 40 * DAY, folder=past.OUTSIDE)
    begin(t, old, shot("new.png", 60))
    open_page(t)
    to_settings(t)
    switch = t.app.part("Also delete the saved files", window=SETTINGS, kind="check box")
    true("it is off", not switch.has("on"))
    switch.click()
    wait("it is saved", lambda: t.app.settings().get("HistoryRetentionRecyclesFiles") is True)
    choose(t, "Auto-clear history", "1 day")
    wait("it left history", lambda: past.names_in_db(t) == ["new.png"])
    wait("it is in the trash", lambda: in_trash("outside with history.png"))
    true("it is no longer where it was", not Path(old.path).exists())


@check("the switches for the search at first", "Show image search bar: on or off, default on", "Find screenshots by their text: on or off, default on")
def _(t):
    begin(t, shot("a.png", read=""))
    open_page(t)
    there = lambda: t.app.find("Screenshot history search", window=SETTINGS)
    true("the bar is there", there())
    to_settings(t)
    for name, key in (("Show image search bar", "ShowImageSearchBar"), ("Find screenshots by their text", "AutoIndexImages")):
        switch = t.app.part(name, window=SETTINGS, kind="check box")
        true(f"{name} is on", switch.has("on"))
        switch.click()
        wait(f"{name} is saved", lambda: t.app.settings().get(key) is False)
    t.app.press("Captures", window=SETTINGS, kind="toggle button")
    card(t, "a.png")
    true("the bar is gone", not there())


@check("an old folder that can't be emptied yet", "If moving fails, everything is put back and tried again at the next start", settings=QUIET, errors=True)
def _(t):
    lists, folder = [], HERE_TOO["YOINK_PICTURES"]

    def hold():
        lists.extend(past.old_folders())
        # Files in it can be read, but not taken out.
        folder.chmod(0o500)

    begin(t, shot("already here.png"), before=hold)
    try:
        open_page(t)
        card(t, "already here.png", seconds=12)
        time.sleep(1)
        same("captures", past.names_in_db(t), ["already here.png"])
        for file in (DATA / "history" / "same.png", CONFIG / "Yoink" / "history" / "same.png", CONFIG / "Yoink" / "history" / "loose.png", folder / "third.png", *lists):
            true(f"{file} is where it was", file.exists())
        same("nothing is left half moved", [file.name for file in HISTORY.glob("*.png")], [])
    finally:
        folder.chmod(0o700)
    t.app.quit()
    t.app.launch()
    open_page(t)
    wait("now everything is there", lambda: len(t.app.history()) == 6, 15)


# The page

EMPTY = {
    IMAGES: ("No captures yet", "Screenshots will appear here after capture."), TEXTS: ("No text captures yet", "OCR results will appear here after text capture."),
    VIDEOS: ("No videos or GIFs yet", "Recordings and GIF captures will appear here."), COLORS: ("No colors yet", "Picked colors will appear here."),
    STICKERS: ("No stickers yet", "Sticker captures will appear here."), CODES: ("No QR/barcode scans yet", "Scanned codes will appear here."),
}
FIELDS = {IMAGES: "Screenshot history search", TEXTS: "Text history search", COLORS: "Color history search", CODES: "Code history search"}


@check("every kind has its own list", "Kinds: Images, Text, Videos/GIFs, Colors, Stickers, Codes", "Empty lists say so and what will appear there", "The search box is there for images, text, colors and codes", settings=QUIET)
def _(t):
    begin(t)
    open_page(t)
    same("the kinds", len(listed(t, "History category")), 6)
    for kind in PAGES:
        choose(t, "History category", kind)
        for text in EMPTY[kind]:
            says(t, text)
        shown = [part.name for part in t.app.parts(SETTINGS) if part.is_shown and part.name in FIELDS.values()]
        same(f"the search box for {kind}", sorted(set(shown)), [FIELDS[kind]] if kind in FIELDS else [])


@check("what is on a card", "A card shows the picture, name and time", "The bottom line shows how many captures there are and their total size", "Newest is first", settings=QUIET)
def _(t):
    shots = [shot("old.png", 3 * 3600, color=RED), shot("newest.png", 60, color=GREEN), shot("middle.png", 600, color=BLUE)]
    begin(t, *shots)
    open_page(t)
    card(t, "old.png")
    same("the order", order(t), ["newest.png", "middle.png", "old.png"])
    for name, color, ago in (("newest.png", GREEN, "1m ago"), ("middle.png", BLUE, "10m ago"), ("old.png", RED, "3h ago")):
        past.shows(t, name, color)
        one = card(t, name)
        inside = [part.name for part in t.app.parts(SETTINGS) if one.left <= part.left and part.right <= one.right and one.top < part.top and part.bottom <= one.bottom + 4]
        true(f"the name and the time are in {inside}", name in inside and f"History capture time: {ago}" in inside)
    says(t, f"3 captures \u00b7 {sum(len(one.data) for one in shots) / 1024:.1f} KB")


@check("signs on a recording", "Video cards have a play sign", "Video and GIF cards show the file size", settings=QUIET)
def _(t):
    moving = io.BytesIO()
    Image.new("RGB", (320, 200), (254, 0, 0)).save(moving, "GIF")
    begin(t, shot("film.mp4", 60, 3, b"-"), shot("moving.gif", 60, 1, moving.getvalue(), size=(320, 200)), before=lambda: past.film("film.mp4", ("red", 3)))
    open_page(t, VIDEOS)

    def share_of_red(name, kind):
        """In the middle of the picture, and at its side."""
        past.shows(t, name, (254, 0, 0), kind, 25)
        one = card(t, name, kind)
        beside = pixels(screen((one.left + 8, one.top + 8, one.left + 9, one.bottom)))[:, 0]
        high = next((n for n, color in enumerate(beside) if not is_near(tuple(map(int, color)), (254, 0, 0), 40)), 0) + 8
        x_, y = one.middle[0], one.top + high // 2
        red = lambda area: bool_share(pixels(screen(area)))
        return red((x_ - 9, y - 9, x_ + 9, y + 9)), red((one.left + 8, y - 9, one.left + 26, y + 9))

    def bool_share(seen):
        return float((abs(seen.astype(int) - (254, 0, 0)).max(axis=-1) < 40).mean())

    middle, side = share_of_red("film.mp4", "video")
    true(f"a sign in the middle of the film: {middle:.0%} red there, {side:.0%} beside it", middle < 0.4 and side > 0.95)
    middle, _ = share_of_red("moving.gif", "GIF")
    true(f"no sign in the middle of a GIF: {middle:.0%} red", middle > 0.95)
    text = t.app.text(SETTINGS)
    for name in ("film.mp4", "moving.gif"):
        size = (HISTORY / past.month() / name).stat().st_size
        says_it = f"{size / 1024:.1f} KB" if size >= 1024 else f"{size} B"
        true(f"the size of {name}, {says_it}", f"Media capture time: {says_it} \u00b7 1m ago" in text)


@check("a program for videos that hangs", "It gives up on a video after 12 seconds per try", settings=QUIET)
def _(t):
    program, log = WORK / "bin" / "ffmpeg", WORK / "tries.txt"
    log.unlink(missing_ok=True)
    # One that hangs with everything is not used at all, and the next one in the PATH is.
    real = true("FFmpeg", shutil.which("ffmpeg"))
    program.write_text(f'#!/bin/sh\ncase "$*" in *slow.mp4*) echo "$$ $(date +%s.%N) $*" >> {log}; exec sleep 100;; esac\nexec {real} "$@"\n', encoding="utf-8")
    program.chmod(0o755)
    tries = lambda: [line.split(" ", 2) for line in log.read_text().splitlines() if "slow.mp4" in line] if log.exists() else []
    try:
        begin(t, shot("slow.mp4", 60, 3, b"no video " * 300))
        open_page(t, VIDEOS)
        wait("the first try", tries, 10)
        wait("the second try", lambda: len(tries()) == 2, 20)
        (one, began, _), (_, then, _) = tries()
        after = float(then) - float(began)
        true(f"it waited {after:.1f} seconds", 11.5 < after < 14)
        true("the first one was ended", not Path(f"/proc/{one}").exists())
        true("OddSnap still answers", t.app.answers())
    finally:
        program.unlink()
        t.app.stop()
        for one, *_ in tries():
            subprocess.run(["kill", one], capture_output=True)


# Uploads on the page

SENT = lambda: [
    shot("sent.png", 60, url="https://localhost/sent", provider="Imgur"), shot("broken.png", 70, provider="Zebra", error="The host said no"),
    shot("again.png", 80, url="https://localhost/again", provider="Imgur", error="Second try failed"), shot("never.png", 90),
    shot("clip.mp4", 60, 3, b"x" * 100, url="https://localhost/clip", provider="Catbox"), shot("cut.png", 60, 2),
]


@check("where a capture went is on its card", "A card shows the upload link or the upload error", "A card shows the logo of the upload host, or up to 4 letters of its name", settings=QUIET)
def _(t):
    begin(t, *SENT())
    open_page(t)
    card(t, "sent.png")
    text = t.app.text(SETTINGS)
    for wanted in ("Upload link: https://localhost/sent", "Upload error: The host said no", "Upload error: Second try failed"):
        true(f"a card says {wanted}", wanted in text)
    signs = [part for part in t.app.parts(SETTINGS) if part.is_shown and part.name.startswith("Uploaded with ")]
    same("the signs", sorted(part.name for part in signs), ["Uploaded with Imgur.", "Uploaded with Imgur.", "Uploaded with Zebra."])
    for part in signs:
        logo = part.name == "Uploaded with Imgur."
        same(f"the letters of {part.name}", part.text, "" if logo else "ZEBR")
        true(f"{part.name} shows something", len(screen(part.area).convert("RGB").getcolors(1 << 16) or ()) > 3)


@check("captures by what became of their upload", "Filter: All uploads, Uploaded, Not uploaded, Failed", "Filter by host: only hosts that were used are listed", "The host filter goes back to all when that host is gone from the list",
       "With a filter or search it shows \"x of y\"", "The filters are there for images, videos/GIFs and stickers", settings=QUIET)
def _(t):
    begin(t, *SENT(), texts=[("text", 60)])
    open_page(t)
    kilo, states, hosts = len(past.png()) / 1024, "Screenshot upload state filter", "Screenshot upload provider filter"
    same("the states", listed(t, states), ["All uploads", "Uploaded", "Not uploaded", "Failed"])
    for item, names in (("Uploaded history items", ["sent.png"]), ("Not uploaded history items", ["never.png"]), ("Failed upload history items", ["broken.png", "again.png"])):
        choose(t, states, item)
        says(t, f"{len(names)} of 4 captures shown by filter \u00b7 {len(names) * kilo:.1f} KB")
        same(item, order(t), names)
    choose(t, states, "All uploads")
    says(t, f"4 captures \u00b7 {4 * kilo:.1f} KB")
    same("the hosts of screenshots", listed(t, hosts), ["All providers", "Imgur", "Zebra"])
    t.app.part(hosts, window=SETTINGS).click()
    time.sleep(0.5)
    keys("home", "down", "down", "enter")
    says(t, f"1 of 4 captures shown by filter \u00b7 {kilo:.1f} KB")
    same("those of Zebra", order(t), ["broken.png"])
    (HISTORY / past.month() / "broken.png").unlink()
    says(t, f"3 captures \u00b7 {3 * kilo:.1f} KB", 10)
    same("then all are there", sorted(order(t)), ["again.png", "never.png", "sent.png"])
    for tab, name in ((VIDEOS, "Video/GIF"), (STICKERS, "Sticker")):
        choose(t, "History category", tab)
        true(f"filters for {tab}", t.app.find(f"{name} upload state filter", window=SETTINGS) and t.app.find(f"{name} upload provider filter", window=SETTINGS))
    choose(t, "Sticker upload state filter", "Uploaded history items")
    says(t, "0 of 1 sticker shown by filter \u00b7 0 B")
    choose(t, "Sticker upload state filter", "All uploads")
    choose(t, "History category", TEXTS)
    true("texts have none", not any("upload state filter" in part.name for part in t.app.parts(SETTINGS) if part.is_shown))
    search(t, "nothing like it")
    says(t, "0 of 1 text capture")


# Menus

SITES = ["ChatGPT", "Claude", "Gemini", "Google Lens"]


@check("the menu of every kind of capture", "Menu: Open in AI, for screenshots", "Menu: Edit, for screenshots, stickers, videos and GIFs", "\"Open in\" lists ChatGPT, Claude, Gemini and Google Lens", settings=QUIET)
def _(t):
    begin(t, shot("a.png", 60), shot("b.gif", 60, 1), shot("c.mp4", 70, 3, b"x" * 99), shot("d.png", 60, 2))
    open_page(t)
    picture = ["Copy image", "Upload now", "Open in", "Edit", "Pin on top", "Print", "Make smaller", "Open in default app", "Show in folder", "Delete"]
    moving = ["Upload now", "Edit", "Make smaller", "Open in default app", "Show in folder", "Delete"]

    def menu(name, kind="screenshot"):
        card(t, name, kind).click("right")
        wait("the menu", lambda: any(row.name == "Delete" for row in rows_now(t)))
        found = [row.name for row in rows_now(t) if row.name not in SITES]
        keys("esc")
        wait("the menu is closed", lambda: not rows_now(t))
        return found

    same("a screenshot", menu("a.png"), picture)
    one = card(t, "a.png")
    move(*one.middle)
    time.sleep(0.4)
    dots = next(part for part in t.app.parts(SETTINGS) if part.name == "Open history item actions" and one.left <= part.left and part.right <= one.right + 6)
    dots.click()
    wait("its menu", lambda: any(row.name == "Delete" for row in rows_now(t)))
    same("the same with the ...", [row.name for row in rows_now(t) if row.name not in SITES], picture)
    next(row for row in rows_now(t) if row.name == "Open in").act()
    wait("the sites", lambda: [row.name for row in rows_now(t) if row.name in SITES] == SITES)
    keys("esc", "esc")
    choose(t, "History category", VIDEOS)
    same("a GIF", menu("b.gif", "GIF"), ["Copy GIF", *moving])
    same("a video", menu("c.mp4", "video"), ["Copy video", *moving])
    choose(t, "History category", STICKERS)
    same("a sticker", menu("d.png", "sticker"), ["Copy image", "Upload now", "Edit", "Open in default app", "Show in folder", "Delete"])


@check("what the menu does with a capture", "Menu: Pin on top, for screenshots", "Menu: Make smaller, for screenshots, videos and GIFs", "Menu: Open in default app", "Menu: Show in folder", settings=QUIET)
def _(t):
    one = shot("one.png")
    begin(t, one)
    open_page(t)
    since = time.time()
    do(t, card(t, "one.png"), "Open in default app")
    wait("it is opened", lambda: t.opened() == [one.path])
    do(t, card(t, "one.png"), "Show in folder")
    wait("the file manager shows it", lambda: any(asked.files and asked.files[0].endswith("/one.png") for asked in t.desktop.heard("ShowItems", since)), 8)
    do(t, card(t, "one.png"), "Pin on top")
    pin = t.app.window("Pinned capture")
    wait("the pin shows it", lambda: is_near(color_at(*pin.middle), BLUE, 12))
    pin.close()
    t.app.no_window("Pinned capture")
    to_front(t.app.window(SETTINGS).handle)
    do(t, card(t, "one.png"), "Make smaller")
    t.app.window("Make smaller")


@check("the menu opens at the pointer", "Right-click opens the same menu at the mouse", settings=QUIET)
def _(t):
    begin(t, *(shot(f"{n}.png", 60 + n) for n in range(6)))
    open_page(t)
    for name in ("0.png", "3.png"):
        x_, y = card(t, name).middle
        move(x_, y)
        time.sleep(0.8)
        before = pixels(screen()).astype(int)
        click(x_, y, "right")
        wait("the menu", lambda: rows_now(t))
        time.sleep(0.5)
        other = abs(pixels(screen()).astype(int) - before).max(axis=-1) > 12
        down, across = other.any(axis=1).nonzero()[0], other.any(axis=0).nonzero()[0]
        left, top, right, bottom = across[0], down[0], across[-1], down[-1]
        true(f"a menu at {left, top, right, bottom} for a click at {x_, y}", abs(left - x_) < 40 and abs(top - y) < 40 and right - left < 500)
        keys("esc")
        wait("the menu is closed", lambda: not rows_now(t))


@check("actions on a capture whose disk is away", "Every action on a missing file says the file is gone", settings=QUIET)
def _(t):
    actions = ["Copy image", "Edit", "Pin on top", "Print", "Make smaller", "Open in default app", "Show in folder"]
    names = [f"away {word}.png" for word in "apple banana cherry damson elder fig grape hazel".split()]
    begin(t, *(shot(name, 60 + n, path=f"{NOWHERE}/x/{name}") for n, name in enumerate(names)))
    open_page(t)
    windows, since = len(t.app.windows(SETTINGS)), time.time()
    for name, action in zip(names, actions):
        card(t, name).click("right")
        wait("the menu", lambda: any(row.name == "Delete" for row in rows_now(t)))
        true("nothing to upload", not any("pload" in row.name for row in rows_now(t)))
        next(row for row in rows_now(t) if row.name == action).act()
        told(t, "File missing", name)
    card(t, names[-1]).click()
    told(t, "File missing", names[-1])
    same("no other window", (len(t.app.windows(EDITOR)), len(t.app.windows(SETTINGS)), t.app.windows("Pinned capture"), t.app.windows("Make smaller")), (0, windows, [], []))
    same("nothing was opened", (t.opened(), t.desktop.heard("ShowItems", since)), ([], []))
    same("they are all still listed", len(t.app.history()), len(names))


@check("links that are no pages", "Only http and https links are opened", "Menu: Open URL", settings=QUIET, errors=True)
def _(t):
    begin(t, shot("file.png", 60, url="file:///etc/hostname", provider="Custom"), shot("page.png", 70, url="https://localhost/page?a=1&b=2", provider="Custom"))
    open_page(t)
    do(t, card(t, "file.png"), "Open URL")
    told(t, "Open failed", "could not open the upload URL")
    time.sleep(1)
    same("what was opened", t.opened(), [])
    do(t, card(t, "page.png"), "Open URL")
    wait("a page is opened", lambda: t.opened() == ["https://localhost/page?a=1&b=2"])


@check("a card is dragged into a program", "Cards can be dragged into other apps", settings=QUIET)
def _(t):
    one = shot("dragged \u00e9 1.png")
    begin(t, one)
    open_page(t, size=(820, 640))
    with previews.DropWindow() as drop:
        previews.drag_to(drop, *card(t, "dragged \u00e9 1.png").middle)
        mouse_up()
        wait("the file is there", lambda: drop.dropped)
        same("which one", (drop.files, drop.contents == [one.data]), ([one.path], True))
        same("what may be done with it: only copying", drop.offered, "XdndActionCopy")
    true("history still has it", Path(one.path).exists() and past.names_in_db(t) == ["dragged \u00e9 1.png"])
    same("editors", t.app.windows(EDITOR), [])


@check("how many are selected is on the button", "\"Delete selected (3)\" takes the place of \"Clear all\"", settings=QUIET)
def _(t):
    begin(t, *(shot(f"{n}.png", 60 + n) for n in range(4)))
    open_page(t)
    on_it = lambda name: Said(" ".join(word for word, _ in words(t.app.part(name, window=SETTINGS).area)))
    before = t.app.part("Delete all 4 screenshots", window=SETTINGS)
    true(f"it says Clear all: {on_it('Delete all 4 screenshots')}", "Clear all" in on_it("Delete all 4 screenshots"))
    t.app.press("Select screenshots", window=SETTINGS)
    for n in range(3):
        card(t, f"{n}.png").click()
    move(20, 1000)
    wait("it says how many", lambda: "Delete selected (3)" in on_it("Delete selected screenshots"), 6)
    now = t.app.part("Delete selected screenshots", window=SETTINGS)
    true(f"it is where the other was: {now}, {before}", now.top == before.top and abs(now.right - before.right) <= 2)
    true("the other is gone", not t.app.find("Delete all 4 screenshots", window=SETTINGS))


# Texts, colors and codes

@check("how much of a text is on its card", "A cut text shows up to 1200 characters")
def _(t):
    long = "".join(f"w{n} " for n in range(900))
    begin(t, texts=[(long, 60), ("only this", 70)])
    open_page(t, TEXTS)
    says(t, "2 text captures")
    shown = [part.text for part in t.app.parts(SETTINGS) if part.name == "Recognized text" and part.is_shown]
    same("cards", len(shown), 2)
    first = max(shown, key=len)
    true(f"it has {len(first)} letters", 1190 <= len(first) <= 1203 and first[:1190] == long[:1190])
    true("the short one is whole", "only this" in shown)


@check("what is on the card of a color", "Each color has a round swatch, its hex code and RGB numbers")
def _(t):
    begin(t, colors=[("D22828", 60), ("1EA046", 70)])
    open_page(t, COLORS)
    says(t, "2 colors")
    text = t.app.text(SETTINGS)
    for one, name, color in zip(cards(t, "color"), ("#D22828", "#1EA046"), (RED, GREEN)):
        true(f"{name} is the one", one.name == f"Color history item {name}")
        true(f"{name} and its numbers are there", name in text and f"RGB{color}" in text)
        # GTK says a little less than where the card is, so it is measured from the swatch itself.
        near = (one.left, one.top, one.left + 70, one.bottom + 8)
        left, top, right, bottom = true(f"{name} has a swatch", box_of(screen(near), color, 12))
        true(f"it is {right - left} x {bottom - top}", 28 <= right - left <= 38 and abs((right - left) - (bottom - top)) <= 2)
        x_, y = near[0] + (left + right) // 2, near[1] + (top + bottom) // 2
        inside = [past.color_at(x_ + across, y + down) for across, down in ((0, 0), (-14, 0), (14, 0), (0, -14), (0, 14))]
        true(f"the swatch is {inside}", all(is_near(found, color, 12) for found in inside))
        corners = [past.color_at(x_ + across, y + down) for across in (-16, 16) for down in (-16, 16)]
        true(f"it is round: {corners}", not any(is_near(found, color, 30) for found in corners))


@check("what is on the card of a code", "Each code is drawn again as a small picture", "It shows the kind of code, like QR Code or EAN-13", "Links have an Open button")
def _(t):
    begin(t, codes=[("https://localhost/from-a-code", "QR_CODE", 60), ("4006381333931", "EAN_13", 70)])
    open_page(t, CODES)
    says(t, "2 codes")
    rows = sorted((part for part in t.app.parts(SETTINGS) if part.is_shown and part.name in ("QR Code history item", "EAN-13 history item")), key=lambda part: part.top)
    same("the kinds", [part.name for part in rows], ["QR Code history item", "EAN-13 history item"])
    text = t.app.text(SETTINGS)
    true("the kinds are written on them", "QR Code \u00b7 1m ago" in text and "EAN-13 \u00b7 1m ago" in text)
    square, wide = (pixels(screen((part.left + 12, part.middle[1] - 28, part.left + 12 + across, part.middle[1] + 28))).max(axis=-1) for part, across in zip(rows, (56, 88)))
    for name, seen in (("the square one", square), ("the one with lines", wide)):
        true(f"{name} is dark and light", (seen < 120).mean() > 0.05 and (seen > 200).mean() > 0.1)
    # Lines go from the top to the bottom, and squares do not.
    lines = lambda seen: float((seen[18:38].max(axis=0) < 130).mean())
    true(f"only one has lines: {lines(wide):.2f} and {lines(square):.2f}", lines(wide) > 0.1 > lines(square))
    same("buttons for links", len([part for part in t.app.parts(SETTINGS) if part.name == "Open code URL" and part.is_shown]), 1)
    t.app.press("Open code URL", window=SETTINGS)
    wait("the page is opened", lambda: t.opened() == ["https://localhost/from-a-code"])


# Search

def filters(t, name=None):
    """What is on in the menu: name, text, exact. Then this one is pressed."""
    names = ["File name", "OCR text", "Exact match"]
    t.app.press("Image search filters", window=SETTINGS)
    wait("the menu of the filters", lambda: [row.name for row in rows_now(t)] == names, 5)
    rows = rows_now(t)
    now = [row.has("on") for row in rows]
    if name:
        rows[names.index(name)].act()
        time.sleep(0.5)
    if rows_now(t):
        keys("esc")
        wait("the menu is closed", lambda: not rows_now(t))
    time.sleep(0.3)
    return now


@check("where the search looks", "Escape clears the box", "A Filters menu has File name, OCR text and Exact match", "Both sources are on by default", "Exact match is off by default", "With both sources off it says the search sources are off",
       "Filters menu: File name, default on", "Filters menu: OCR text, default on", "Filters menu: Exact match, default off", settings=QUIET)
def _(t):
    begin(t, shot("walrus.png", 60, read="mountain"), shot("mountain.png", 70, read="walrus river"), shot("else.png", 80, read="river walrus"))
    open_page(t)
    same("name, text, exact", filters(t, "OCR text"), [True, True, False])
    wait("the setting", lambda: t.app.settings().get("ImageSearchSources") == 1)
    search(t, "walrus")
    wait("only by name", lambda: order(t) == ["walrus.png"])
    filters(t, "OCR text")
    filters(t, "File name")
    wait("only by text", lambda: sorted(order(t)) == ["else.png", "mountain.png"])
    search(t, "walrus river")
    wait("in any order", lambda: len(order(t)) == 2)
    filters(t, "Exact match")
    wait("exactly so", lambda: order(t) == ["mountain.png"])
    wait("the setting", lambda: t.app.settings().get("ImageSearchExactMatch") is True)
    same("name, text, exact", filters(t, "OCR text"), [False, True, True])
    choose(t, "Screenshot upload state filter", "Failed upload history items")
    says(t, "Search sources are off")
    choose(t, "Screenshot upload state filter", "All uploads")
    field = lambda: t.app.part("Screenshot history search", window=SETTINGS)
    field().click()
    same("what is in the box", field().value, "walrus river")
    keys("esc")
    wait("an empty box", lambda: not field().value)
    wait("all cards", lambda: len(order(t)) == 3)
    true("the window is still open", t.app.windows(SETTINGS))


@check("a filter when nothing can be saved", "If a filter change can't be saved, the old choice comes back", settings=QUIET, errors=True)
def _(t):
    begin(t, shot("a.png", read=""))
    open_page(t)
    card(t, "a.png")
    file = DATA / "settings.json"
    # Neither the file nor another one in its place.
    file.chmod(0o400)
    DATA.chmod(0o500)
    try:
        same("before", filters(t, "Exact match")[2], False)
        time.sleep(1)
        same("it is off again", filters(t)[2], False)
    finally:
        DATA.chmod(0o700)
        file.chmod(0o600)
    same("the setting", t.app.settings().get("ImageSearchExactMatch", False), False)


@check("a button reads what is left", "A button reads what is left: \"Index 5 remaining\"", "Progress shows as \"Indexing screenshots 12/80\"", settings=QUIET)
def _(t):
    text = "\n".join(f"Line {n} with many words that take a while to read" for n in range(14))
    many = past.png((1800, 1000), "white", text)
    begin(t, *(shot(f"{n}.png", 60 + n, data=many, size=(1800, 1000)) for n in range(8)))
    open_page(t)
    card(t, "0.png")
    says(t, "Index 8 remaining", 15)
    time.sleep(2)
    same("read by itself", len(past.readings(t)), 0)
    t.app.press("Index 8 remaining", window=SETTINGS)
    wait("the progress", lambda: any(re.fullmatch(r"Indexing screenshots \d/8", part.name) for part in t.app.parts(SETTINGS) if part.is_shown), 20, 0)
    wait("all are read", lambda: len(past.readings(t)) == 8, 90, 1)
    true("the words are known", all("many words" in row["ocrText"] for row in past.readings(t).values()))
    wait("nothing is left to press", lambda: not any(part.is_shown and ("remaining" in part.name or part.name.startswith("Indexing")) for part in t.app.parts(SETTINGS)), 10)


@check("everything is read once more", "\"Reset cache\" throws away what was read and starts again", "Search index: Reset cache button, asks first")
def _(t):
    begin(t, shot("words.png", text="Purple elephant", color="white", read="what it said before"))
    open_page(t)
    card(t, "words.png")
    time.sleep(1)
    kept = lambda: past.readings(t).get("words.png", {"ocrText": ""})["ocrText"]
    same("it is not read by itself", kept(), "what it said before")
    to_settings(t)
    for button in ("Cancel", "Reset"):
        t.app.press("Reset image search cache", "Reset cache", window=SETTINGS)
        asks(t, "Reset Image Indexes")
        answer(t, button)
        if button == "Cancel":
            time.sleep(1)
            same("after Cancel", kept(), "what it said before")
    told(t, "Image indexes reset")
    wait("it is read again", lambda: "elephant" in kept().lower(), 30)
