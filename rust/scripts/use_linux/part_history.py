"""History: what is kept, clearing by age, repair, and the History page with its search.

Most checks are those of Windows. The page is GTK here and has the same names; its lists are chosen from with the keys.
"""
import hashlib

from base import *

PAGES = ["Image history", "Text history", "Video and GIF history", "Color history", "Sticker history", "Code history"]


def choose(t, box, item):
    """The list opens on what is chosen, and Home goes to the first."""
    same("the list", box, "History category")
    t.app.part(box, window=SETTINGS, seconds=12).click()
    time.sleep(0.5)
    keys("home", *["down"] * PAGES.index(item), "enter")
    time.sleep(0.6)


def show_picture(picture):
    file = WORK / "shown.png"
    picture.save(file)
    page = Page("picture", "Shown", file, "managed")
    return page.process, (300, 300, 300 + picture.width, 300 + picture.height)


NAMES = [
    "own copies when nothing is saved as a file", "an own copy as a JPEG", "a saved capture is only listed",
    "a history file that is busy", "quitting while the history file is busy", "deleted texts are wiped from the file", "90 days are cleared at the start",
    "a history file with a broken page", "a file that is no database at all",
    "a repair that loses nothing keeps no copy, and pictures are read again", "days, ages and the count", "the list stays where it is after deleting",
    "small pictures are kept, and new ones made", "a click, Enter and Space open a capture", "a double click opens one editor", "copying from the menu",
    "deleting one from the menu and with the key", "very long names", "clear all asks three times", "texts are copied, opened and searched",
    "colors are copied and found by what they are", "the search field for images can be hidden", "what the search of pictures finds", "the exact words",
    "what is read again, and what never", "a new screenshot is read by itself", "a capture while the page is open",
]
past = borrow("history", NAMES, choose=choose, show_picture=show_picture, READER="tesseract-v1", SETTINGS=SETTINGS)
_shot = past.shot


def shot(*what, path=None, **more):
    """A drive of Windows that is not there is a disk that is not there. Here `Q:` would only be a name in the folder."""
    return _shot(*what, path=path and re.sub(r"^[A-Z]:/", "/media/not-there/", path.replace("\\", "/")), **more)


past.shot = shot


@check("clearing by age with the files elsewhere", settings={"AutoIndexImages": False, "HistoryRetention": 1, "HistoryRetentionRecyclesFiles": True})
def _(t):
    # The C# app leaves them on Linux, which was a mistake: here they go to the trash of the desktop.
    name = f"outside {time.time_ns()}.png"
    old, young = past.shot(name, 3 * past.DAY, folder=past.OUTSIDE), past.shot("young.png", 60, folder=past.OUTSIDE)
    past.begin(t, old, young)
    wait("the old one left history", lambda: past.names_in_db(t) == ["young.png"], 15)
    wait("the file is gone", lambda: not Path(old.path).exists())
    same("it is whole in the trash", (TRASH / "files" / name).read_bytes() == old.data, True)
    true("the trash knows where it was", (TRASH / "info" / f"{name}.trashinfo").exists())
    true("the young one stays", Path(young.path).exists())


@check("deleting some that are selected", "The found text of a deleted capture is deleted too", "What was drawn on a deleted capture is deleted too", "Delete selected asks once",
       "Select turns on ticking of cards; it becomes Done", "Leaving select mode forgets the selection", settings={"AutoIndexImages": False})
def _(t):
    shots = [past.shot(f"{name}.png", 60 + n, color=color, read=f"{name} secret") for n, (name, color) in enumerate((("one", past.RED), ("two", past.GREEN), ("three", past.BLUE)))]
    drawings = [DATA / "drawings" / f"{hashlib.sha256(one.data).hexdigest().upper()}.drawing" for one in shots]

    def draw():
        drawings[0].parent.mkdir(parents=True)
        for file in drawings:
            file.write_bytes(b"made up")

    past.begin(t, *shots, before=draw)
    past.open_page(t)
    t.app.press("Select screenshots", window=SETTINGS)
    true("nothing to delete yet", t.app.part("Delete selected screenshots", window=SETTINGS).has("disabled"))
    past.card(t, "one.png").click()
    true("one can be deleted", t.app.part("Delete selected screenshots", window=SETTINGS).has("sensitive"))
    t.app.press("Finish selecting screenshots", window=SETTINGS)
    t.app.press("Select screenshots", window=SETTINGS)
    true("nothing is selected any more", t.app.part("Delete selected screenshots", window=SETTINGS).has("disabled"))
    past.card(t, "one.png").click()
    past.card(t, "three.png").click()
    same("no editor opened", t.app.windows(EDITOR), [])
    t.app.press("Delete selected screenshots", window=SETTINGS)
    past.asks(t, "Delete 2 selected screenshots")
    past.answer(t, "Delete")
    past.no_card(t, "one.png")
    wait("the rows are gone", lambda: past.names_in_db(t) == ["two.png"])
    wait("the files are gone", lambda: [Path(one.path).exists() for one in shots] == [False, True, False])
    wait("their text is gone", lambda: list(past.readings(t)) == ["two.png"])
    wait("their drawings are gone", lambda: [file.exists() for file in drawings] == [False, True, False])


@check("show in folder and the default app from the menu", settings={"AutoIndexImages": False})
def _(t):
    past.begin(t, past.shot("a.png", 60, color=past.GREEN))
    past.open_page(t)
    since = time.time()
    past.do(t, past.card(t, "a.png"), "Show in folder")
    wait("the file manager is asked", lambda: any(one.files and one.files[0].endswith("a.png") for one in t.desktop.heard("ShowItems", since)), 8)
    past.do(t, past.card(t, "a.png"), "Open in default app")
    wait("the viewer is asked", lambda: any(line.endswith("a.png") for line in t.opened()), 8)
    past.do(t, past.card(t, "a.png"), "Pin on top")
    pin = t.app.window("Pinned capture")
    move(20, 1000)
    wait("the pin has the color", lambda: color_at(*pin.middle) == past.GREEN)


@check("a capture whose file is gone", "They stay listed when their drive is just not connected", settings={"AutoIndexImages": False})
def _(t):
    # On a disk that is not there it stays on the page.
    past.begin(t, past.shot("gone.png", 60, path="/media/not-there/x/gone.png"), past.shot("here.png", 70))
    past.open_page(t)
    time.sleep(1)
    same("both are kept", past.names_in_db(t), ["gone.png", "here.png"])
    past.card(t, "gone.png").click()
    true("it says so", "gone.png" in t.app.message("File missing"))
    same("no editor", t.app.windows(EDITOR), [])
    past.card(t, "here.png").click()
    t.app.window(EDITOR)


@check("clearing by age", "Changing the setting clears at once", settings={"AutoIndexImages": False})
def _(t):
    outside = past.shot("outside old.png", 400 * past.DAY, folder=past.OUTSIDE)
    past.begin(t, *past.aged(), outside)
    time.sleep(1)
    same("captures with Never", len(t.app.history()), 7)
    t.app.run("settings")
    t.app.window(SETTINGS, 12)
    t.app.press("History", window=SETTINGS)
    # The page begins with the captures.
    t.app.press("Settings", window=SETTINGS, kind="toggle button")
    t.app.press("Auto-clear history", window=SETTINGS)
    # From Never to 1 day.
    keys("down", "enter")
    wait("one is left", lambda: past.names_in_db(t) == ["half a day.png"], 10)
    same("the setting", t.app.settings()["HistoryRetention"], 1)
    true("the old file elsewhere stays", Path(outside.path).exists())
