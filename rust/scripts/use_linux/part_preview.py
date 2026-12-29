"""What comes after a capture: the preview and its buttons, saving, names, the clipboard, pins and the recent captures.

Most checks are those of Windows. Here the buttons have no names to read, so `press` knows where they are.
"""
import datetime
from urllib.parse import quote

from base import *

SLOTS = {
    "Close preview": "CloseSlot", "Keep open": "PinSlot", "Let it close": "PinSlot", "Save preview": "SaveSlot", "Copy image": "CopySlot", "Delete file": "DeleteSlot",
    "Pin on top": "FloatSlot", "Edit": "EditSlot", "Open with or send to Office": "OfficeSlot", "Share": "ShareSlot",
}
EXTRAS = {"Save as PDF": "Pdf", "Show in folder": "Folder", "Copy file path": "CopyPath", "Copy text": "CopyText", "Print": "Print", "Make smaller": "Smaller"}


def cards(t):
    """Previews and messages, the newest first."""
    return [one for one in reversed(t.app.windows("OddSnap")) if one.kind == "free" and 150 <= one.size[0] < 700 and 40 <= one.size[1] < 400]


def press(t, name):
    """A button of the newest preview. It shows them once the mouse is there."""
    if name == "Close notification":
        left, top, right, _ = cards(t)[0].area
        move((left + right) // 2, top + 20)
        time.sleep(0.3)
        return click(right - 24, top + 24)
    if name == "Start Region Capture":
        return t.app.press(name)
    # A preview is higher than a message.
    left, top, right, bottom = wait("a preview", lambda: next((one for one in cards(t) if one.size[1] >= 100), None)).area
    now = preview.buttons_now(t)
    if find_words("recorded", words((left, bottom - 70, right, bottom))):
        # Below the picture of a recording are two lines of text.
        bottom -= 70
    across, down = preview.SPOT[now["Extra"][EXTRAS[name]] if name in EXTRAS else now[SLOTS[name]]]
    move((left + right) // 2, (top + bottom) // 2)
    time.sleep(0.35)
    at_x = (left + right) // 2 if across is None else left + across + 16 if across >= 0 else right + across + 16
    click(at_x, top + down + 16 if down >= 0 else bottom + down + 16)
    time.sleep(0.3)


def is_there(window):
    return is_open(window.handle)


def shown_in_folder(t, file, since):
    wait(f"the file manager shows {file}", lambda: any(one.files and one.files[0].endswith(quote(Path(file).name)) for one in t.desktop.heard("ShowItems", since)), 8)


class Nothing:
    def __enter__(self):
        return self

    def __exit__(self, *_):
        pass


NAMES = [
    "pointing at it stops the clock", "it slides away", "one after another", "more than fit", "sizes of the preview",
    "the button of one that is kept open", "it closes after copying", "a click on one without a file", "only copied", "neither copied nor shown",
    "nothing would be left of it", "saving failed", "only in the history", "every type", "a quality outside 1 to 100", "a longest side that is too small",
    "a file that would be too large", "odd names", "a PDF from the preview", "a pin is dragged and resized", "the wheel on a pin", "the keys of a pin",
    "the close button of a pin", "the shortcut that pins the last capture", "nothing to pin", "a file that is no picture", "the shortcut for recent captures",
    "the newest 24", "a row whose file is gone", "a preview bottom left", "a preview top left", "a preview top right",
]
preview = borrow("preview", NAMES, cards=cards, press=press, is_there=is_there, Motion=Nothing, shot=screen, work_area=lambda: (0, 0, W, H),
                 put_away=lambda *_: let_go(), shell_folders=lambda: [], answer_name=lambda path, title=None: answer_file(SimpleNamespace(app=App.now), path))


def of_picture(t):
    """The window of the newest preview. A message can be newer, but is not as high."""
    return wait("the preview", lambda: max((one for one in cards(t) if one.size[1] >= 130), key=lambda one: one.size[1], default=None))


def steady(area):
    """The screen once it stays the same."""
    seen = [pixels(screen(area))]
    wait("the screen stays the same", lambda: seen.append(pixels(screen(area))) or (seen[-1] == seen[-2]).all(), 3)
    return seen[-1]


def with_steady(act):
    def add(t):
        preview.shot = steady
        try:
            # Without a compositor a pin only gets darker.
            with see_through():
                act(t)
        finally:
            preview.shot = screen
    return add


_has = preview.has


def has(t, *names):
    """Whether one is kept open is seen by its button, which stays there without the mouse. It is light, and the page is not."""
    if names != ("Let it close",):
        return _has(t, *names)
    left, top = of_picture(t).area[:2]
    preview.away()
    light = pixels(screen((left + 12, top + 12, left + 15, top + 36))).min(axis=-1).mean()
    return list(names) if light > 100 else []


preview.of_picture, preview.has = of_picture, has
for _one in CHECKS:
    if _one.name == "the wheel on a pin":
        _one.act = with_steady(_one.act)


@check("a time that is too short and one that is too long", "Time can be set from 1 to 10 seconds; other values are pulled into that range", settings=preview.CLEAN)
def _(t):
    for seconds, least, most in ((0.1, 0.95, 2), (60, 9, 11.5)):
        preview.again(t, ToastDurationSeconds=seconds)
        t.app.wanted = None
        t.app.capture()
        drag(*FREE)
        # To look for windows takes a part of a second. It came after the last look without it, and before the first with it.
        new, before, until = None, time.time(), time.time() + 5
        while new is None:
            true("a preview", time.time() < until)
            now = time.time()
            new = next((one for one in cards(t) if one.size[1] >= 100), None)
            before = before if new else now
        began = time.time()
        wait("it closes", lambda: not is_there(new), 14, 0.02)
        longest, shortest = time.time() - before, time.time() - began
        print("     ", f"with {seconds} seconds it stayed {shortest:.2f} to {longest:.2f}")
        true(f"with {seconds} seconds it stayed {shortest:.2f} to {longest:.2f}", longest > least and shortest < most)


@check("the preview does not disturb", "It is always on top and not in the taskbar", "A missing folder is made")
def _(t):
    same("there is no folder yet", CAPTURES.exists(), False)
    window = preview.shoot(t)
    same("who has the keyboard", front(), t.page.window)
    since = time.time()
    keys("k")
    wait("the page hears the key", lambda: t.page.heard(since, "key"))
    true("no window for a taskbar", window.handle not in numbers(root(), "_NET_CLIENT_LIST") or atom("_NET_WM_STATE_SKIP_TASKBAR") in numbers(object_of(window.handle), "_NET_WM_STATE"))
    t.page.to_front()
    with Page("plain", "Comes later", "#c83214", "700x400+1200+660") as later:
        later.to_front()
        time.sleep(0.4)
        left, top, right, bottom = window.area
        same("nothing of the other window is seen through it", box_of(screen((left + 12, top + 12, right - 12, bottom - 12)), (200, 50, 20), 0), None)
    same("the file", place_of(t.picture()), FREE)


@check("a click shows the file in its folder", "Linux: shows a file selected in the file manager", "A click opens the folder with the file selected")
def _(t):
    window = preview.shoot(t)
    file = t.file()
    since = time.time()
    click(*window.middle)
    shown_in_folder(t, file, since)


@check("the folder after each capture", "Opening the folder after each capture can be turned on; off by default", settings={"RevealAfterCapture": True})
def _(t):
    since = time.time()
    t.app.capture()
    t.take()
    shown_in_folder(t, t.file(), since)


@check("saving from the preview", "Save asks where to save, and the preview stays open meanwhile", "After saving, a \"Saved\" message shows the file name", "An unknown file ending is saved as PNG",
       "Saving adds the file ending when it is missing", settings={"ToastDurationSeconds": 2})
def _(t):
    folder = WORK / "saved"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir()
    for name, wanted, kind in (("a.jpg", "a.jpg", "JPEG"), ("b.txt", "b.txt.png", "PNG"), ("c", "c.png", "PNG"), ("d.webp", "d.webp", "WEBP")):
        window = preview.shoot(t)
        press(t, "Save preview")
        dialog = file_dialog(t)
        move(700, 700)
        time.sleep(2.5)
        true("the preview waits", is_there(window))
        answer_file(t, folder / name, dialog)
        true(f"the message for {name}", wanted in t.app.message("Saved"))
        with Image.open(folder / wanted) as picture:
            same(f"what is in {name}", picture.format, kind)
            same("its size", picture.size, (320, 180))
        t.app.calm()


@check("copying from the preview", "Copy copies the picture", settings={"AfterCapture": 2, "ToastButtons": {"ShowCopy": True}})
def _(t):
    preview.shoot(t)
    same("nothing is copied yet", clipboard_kinds(), [])
    press(t, "Copy image")
    same("copied", place_of(wait("a copied picture", copied_picture)), FREE)


@check("deleting from the preview", "After Delete the preview closes, and a message says it was deleted", settings={"ToastButtons": {"ShowDelete": True}})
def _(t):
    window = preview.shoot(t)
    file = t.file()
    press(t, "Delete file")
    true("the message", "shot.png" in t.app.message("Deleted"))
    wait("the preview closes", lambda: not is_there(window))
    same("the file is there", file.exists(), False)
    # The history looks for what is gone once it is opened, as in the C# app.
    t.app.run("history")
    t.app.window(SETTINGS, 12)
    wait("it is out of the history", lambda: all(row["file_path"] != str(file) for row in t.app.history()))


@check("the path of the file", "Copy file path copies it and shows \"Path copied\"", settings={"ToastButtons": preview.EXTRAS})
def _(t):
    preview.shoot(t)
    file = t.file()
    press(t, "Copy file path")
    t.app.message("Path copied")
    same("the clipboard", copied_text(), str(file))


@check("printing makes a PDF", "Print makes a PDF and opens it in the viewer of the system", "Print files over a day old are deleted", settings={"ToastButtons": preview.EXTRAS})
def _(t):
    import tempfile
    old = Path(tempfile.gettempdir()) / "OddSnap print 2020-01-01 10-00-00 abcd.pdf"
    old.write_bytes(b"old")
    os.utime(old, (time.time() - 3 * 86400,) * 2)
    preview.shoot(t)
    t.file()
    press(t, "Print")
    wait("a program is asked to open it", t.opened, 15)
    file = Path(t.opened()[-1].removeprefix("file://").replace("%20", " "))
    true(f"a PDF: {file}", file.suffix == ".pdf" and file.read_bytes().startswith(b"%PDF"))
    wait("the old one is deleted", lambda: not old.exists(), 5)


@check("edit and pin from the preview", "Edit opens the editor and closes the preview", "Pin on top keeps the capture as a window above others and closes the preview", settings={"ToastButtons": preview.MORE})
def _(t):
    window = preview.shoot(t)
    t.file()
    press(t, "Pin on top")
    wait("the preview closes", lambda: not is_there(window))
    pin = t.app.window(preview.PINNED)
    same("its size", pin.size, (320, 180))
    move(700, 900)
    t.page.to_front()
    time.sleep(0.3)
    left, top, right, bottom = pin.area
    same("it is above the page and shows the capture", differs(screen((left + 40, top + 40, right - 60, bottom - 40)), page_picture((FREE[0] + 40, FREE[1] + 40, FREE[2] - 60, FREE[3] - 40))) < 0.01, True)
    keys("esc")
    window = preview.shoot(t, (900, 700, 1220, 880))
    t.file(count=2)
    press(t, "Edit")
    t.app.window(EDITOR)
    wait("the preview closes", lambda: not is_there(window))


@check("names that are taken, and folders for months", "The month folder name is year-month", "A name that is taken gets \" (2)\", \" (3)\" and so on up to 9999", settings={"SaveInMonthlyFolders": True})
def _(t):
    for n in range(3):
        preview.shoot(t)
        t.file(count=n + 1)
    month = datetime.date.today().strftime("%Y-%m")
    same("the files", sorted(str(file.relative_to(CAPTURES)) for file in t.files()), sorted(f"{month}/shot{more}.png" for more in ("", " (2)", " (3)")))


@check("a name with parts of the time", *(f"{{{part}}}: " for part in ("datetime", "date", "time", "month", "day", "hour", "min", "sec", "ms", "w", "h", "aspect")),
       settings={"FileNameTemplate": "+".join(f"{{{part}}}" for part in ("datetime", "date", "time", "year", "month", "day", "hour", "min", "sec", "ms", "w", "h", "aspect"))})
def _(t):
    before = datetime.datetime.now()
    preview.shoot(t)
    name = t.file().stem
    after = datetime.datetime.now()
    both, date, clock, year, month, day, hour, minute, second, ms, w, h, aspect = name.split("+")
    same("date and time", both, f"{date}_{clock}")
    same("the date", date, year + month + day)
    same("the time", clock, hour + minute + second)
    true(f"thousandths: {ms}", re.fullmatch(r"\d{3}", ms))
    when = datetime.datetime.strptime(both, "%Y%m%d_%H%M%S")
    true(f"{when} is when it was taken", before.replace(microsecond=0) <= when <= after)
    same("the size", (w, h, aspect), ("320", "180", "16x9"))
