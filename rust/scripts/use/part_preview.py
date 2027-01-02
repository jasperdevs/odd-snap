"""What comes after a capture: the preview and its buttons, saving, the clipboard, pinned captures, the recent captures,
PDF, printing, making smaller and changing stickers."""
import datetime
import hashlib
import io
import struct
import subprocess
import tempfile
import threading
import winreg
import zipfile
import zlib

import pythoncom
import win32com.client
import win32com.server.util
import win32print
from PIL import BmpImagePlugin

from base import *
from base import App

FREE = (300, 300, 620, 480)
WIDE, HIGH = 320, 180
MADE = WORK / "made"
SETTINGS, EDITOR, PINNED, RECENT, STICKER = "Settings", "Edit picture", "Pinned capture", "Recent captures", "Edit sticker"
# Everything that a check here changes, as it is usually. Settings stay in the file from one check to the next.
CLEAN = {
    "AfterCapture": 1, "SaveToFile": True, "SaveHistory": True, "AskForFileNameOnSave": False, "CaptureImageFormat": 0, "JpegQuality": 85,
    "CaptureMaxLongEdge": 0, "MaxScreenshotMegabytes": 0, "RevealAfterCapture": False, "OpenEditorAfterCapture": False, "ToastPosition": 0,
    "ToastFadeOutEnabled": False, "ToastFadeOutSeconds": 1, "AutoPinPreviews": False, "ClosePreviewAfterCopy": False,
    "ShowRecentCapturesAfterCapture": False, "OpenWithApps": {}, "RecordingFormat": 0, "AdjustRecordingArea": False,
    "RecordingCountdownSeconds": 0, "OpenEditorAfterRecording": False, "ToolHotkeys": {}, "OcrAutoCopyToClipboard": True,
}
BUTTONS_USUAL = {
    "ShowClose": True, "CloseSlot": 3, "ShowPin": True, "PinSlot": 0, "ShowSave": True, "SaveSlot": 7, "ShowCopy": False, "CopySlot": 5,
    "ShowOffice": False, "OfficeSlot": 1, "ShowAiRedirect": True, "AiRedirectSlot": 4, "ShowDelete": False, "DeleteSlot": 2,
    "ShowShare": True, "ShareSlot": 6, "ShowEdit": False, "EditSlot": 9, "ShowFloat": True, "FloatSlot": 8, "Extra": {},
}
# Only turned on, so each has to be where it is by itself.
MORE = {"ShowCopy": True, "ShowOffice": True, "ShowDelete": True, "ShowEdit": True}
EXTRAS = {"ShowAiRedirect": False, "ShowShare": False, "ShowFloat": False,
          "Extra": {"Pdf": 1, "Folder": 2, "CopyPath": 4, "CopyText": 5, "Print": 6, "Upload": 8, "Smaller": 9}}
EXTRA_NAMES = ("Save as PDF", "Show in folder", "Copy file path", "Copy text", "Print", "Upload", "Make smaller")


def buttons_now(t):
    return BUTTONS_USUAL | (t.app.settings().get("ToastButtons") or {})


def seen(name, *covers, settings=None, buttons=None, errors=False, fresh=False):
    """A check that starts with everything as usual but `settings` and the `buttons` of the preview, and puts away what
    other programs opened."""
    def add(act):
        whole = CLEAN | (settings or {})

        def run(t):
            if buttons_now(t) != BUTTONS_USUAL | (buttons or {}):
                t.app.start(whole | {"ToastButtons": buttons or {}})
                t.app.wanted = whole
                t.page.to_front()
            before = {window.handle for window in windows_of()}
            try:
                act(t)
            except BaseException:
                # What other programs show is gone in the usual picture.
                t.snap("when-it-failed")
                raise
            finally:
                put_away(t, before)
                now = t.app.settings()
                if t.app.wanted == whole and any(now.get(key) != value for key, value in whole.items()):
                    t.app.wanted = None

        check(name, *covers, settings=whole, errors=errors, fresh=fresh)(run)
        CHECKS[-1].group = json.dumps([whole, buttons, fresh, errors], sort_keys=True)
        return act
    return add


def again(t, buttons=None, **settings):
    """Starts it once more in the middle of a check, with other settings."""
    t.app.start(CLEAN | settings | {"ToastButtons": buttons or {}})
    t.page.to_front()


def program_of(window):
    handle = kernel32.OpenProcess(0x1000, False, win32process.GetWindowThreadProcessId(window.handle)[1])
    name, length = ctypes.create_unicode_buffer(1024), wintypes.DWORD(1024)
    kernel32.QueryFullProcessImageNameW(handle, 0, name, ctypes.byref(length))
    kernel32.CloseHandle(handle)
    return Path(name.value).name.lower()


def put_away(t, before):
    let_go()
    if t.app.menu():
        keys("esc", "esc")
    for _ in range(4):
        new = [window for window in windows_of() if window.handle not in before and (window.kind == "#32770" or window.kind == "CabinetWClass"
               or program_of(window) in ("notepad.exe", "openwith.exe"))]
        if not new:
            return
        for window in new:
            win32gui.PostMessage(window.handle, win32con.WM_CLOSE, 0, 0)
        time.sleep(0.5)


# Looking

def shot(area):
    """The screen with windows that are partly see-through, as previews and pins are."""
    return ImageGrab.grab(area, include_layered_windows=True, all_screens=True).convert("RGB")


def cards(t):
    """Previews and messages, the newest first."""
    w, h = monitor()
    return [window for window in t.app.windows("OddSnap") if 150 <= window.size[0] < w and 60 <= window.size[1] < h]


def shoot(t, area=FREE):
    """Captures this, and gives the window of its preview."""
    before = {window.handle for window in cards(t)}
    t.app.capture()
    drag(*area)
    t.app.no_overlay()
    return wait("a new preview", lambda: next((window for window in cards(t) if window.handle not in before), None))


def is_there(window):
    return bool(win32gui.IsWindow(window.handle) and win32gui.IsWindowVisible(window.handle))


def gone(window, seconds=6):
    wait("it closes", lambda: not is_there(window), seconds, every=0.02)


def life(window, began, seconds):
    """How long it was there."""
    gone(window, seconds)
    return time.time() - began


def place_now(window):
    return win32gui.GetWindowRect(window.handle)


def press(t, *names):
    return t.app.press(*names, window="OddSnap")


def has(t, *names):
    """Which of these a preview has."""
    parts = [part.name for part in t.app.parts("OddSnap") if part.is_shown]
    return [name for name in names if name in parts]


def get(t, *names, wanted=None):
    """The same once it has all of them, or `wanted`. Some come only when the file is written."""
    wanted = list(names if wanted is None else wanted)
    try:
        wait("the buttons", lambda: has(t, *names) == wanted)
    except Fail:
        pass
    return has(t, *names)


def of_picture(t):
    """The window of the newest preview, and not of a message."""
    x, y = t.app.preview(15).middle
    return wait("the preview", lambda: next((window for window in cards(t) if window.area[0] <= x < window.area[2] and window.area[1] <= y < window.area[3]), None))


def says(t, *texts):
    """For what has no button to close it, which `message` does not find."""
    for text in texts:
        t.app.part(text, window="OddSnap", kind="text", seconds=8)


def away():
    move(700, 700)
    time.sleep(0.3)


def shell_folders():
    """Path, chosen files and the thing itself of every window of Explorer."""
    found = []
    for window in win32com.client.Dispatch("Shell.Application").Windows():
        try:
            found.append((window.Document.Folder.Self.Path, [item.Path for item in window.Document.SelectedItems()], window))
        except Exception:
            pass
    return found


def seen_in(t, window):
    """What screen readers find in the program of a window that is not OddSnap's."""
    process = win32process.GetWindowThreadProcessId(window.handle)[1]
    try:
        return App.parts(SimpleNamespace(names=t.app.names, process=SimpleNamespace(pid=process)))
    except subprocess.TimeoutExpired:
        return []


def explorers():
    return [window for window in windows_of() if window.kind == "CabinetWClass"]


# How long the first window of Explorer took, once there was one.
_warm = {}


def warm_explorer(t, folder=None):
    """Chooses a file in this folder until that works, once. The first windows of Explorer on a new machine forget what to
    choose, whoever asks."""
    folder, began = folder or CAPTURES, time.time()
    if folder in _warm:
        return
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "a file.txt").write_text("a", encoding="utf-8")
    file = folder / "a file.txt"
    find = lambda: next((window for path, _, window in shell_folders() if path.lower() == str(folder).lower()), None)
    try:
        for n in range(1, 6):
            subprocess.Popen(f'explorer.exe /select,"{folder / "a file.txt"}"')
            window = wait("the first window of Explorer", find, 60, every=0.4)
            time.sleep(3)
            has_chosen = any(chosen for path, chosen, _ in shell_folders() if path.lower() == str(folder).lower())
            window.Quit()
            wait("it is closed", lambda: not find(), 15, every=0.4)
            if has_chosen:
                break
        _warm[folder] = f"{'' if has_chosen else 'not '}warm after {time.time() - began:.0f} seconds and {n} tries"
    except Exception as why:
        # What comes next says whether that matters.
        _warm[folder] = f"not warm: {why}"
    file.unlink(missing_ok=True)
    print("      Explorer is", _warm[folder])
    t.page.to_front()


def shown_in_folder(t, file):
    """Explorer has it chosen. Asked in two ways, because not every window of it tells the first one."""
    def told():
        return any(one.lower() == str(file).lower() for _, chosen, _ in shell_folders() for one in chosen)

    def seen():
        there = [window for window in explorers() if window.title.lower().startswith(file.parent.name.lower())]
        return any(part.name in (file.name, file.stem) and part.has("chosen") for window in there for part in seen_in(t, window))

    began = time.time()
    try:
        wait(f"Explorer with {file} chosen", lambda: told() or seen(), 30, every=0.4)
    except Fail as why:
        facts = lambda: f"{[(path, chosen) for path, chosen, _ in shell_folders()]}, windows: {[(window.title, window.area) for window in explorers()]}"
        first = facts()
        t.snap("explorer-of-oddsnap")
        # Is it this PC? The same from here.
        subprocess.Popen(f'explorer.exe /select,"{file}"')
        end = time.time() + 30
        while time.time() < end and not told():
            time.sleep(0.4)
        t.snap("explorer-of-the-check")
        raise Fail(f"{why}; Explorer was {_warm.get(file.parent, 'never opened before')}; it said {first}; asked from the check, it is {'' if told() else 'not '}chosen after {time.time() - began - 30:.0f} seconds: {facts()}") from None


# Files and pictures

def made(name, picture, **how):
    MADE.mkdir(parents=True, exist_ok=True)
    picture.save(MADE / name, **how)
    return MADE / name


def noise(width, height, strong=False):
    """`strong`: every color is nearly none or nearly all."""
    dots = numpy.random.default_rng(7).integers(0, 256, (height, width, 3), dtype=numpy.uint8)
    return Image.fromarray(numpy.where(dots > 127, 255 - dots % 32, dots % 32).astype(numpy.uint8) if strong else dots)


def opened(file):
    with Image.open(file) as picture:
        picture.load()
        return picture


def quality_of(file):
    """Of a JPEG, found by the numbers that it was divided by."""
    with Image.open(file) as picture:
        same("the type", picture.format, "JPEG")
        ours = sorted(picture.quantization[0])

    def table(quality):
        to = io.BytesIO()
        Image.new("RGB", (16, 16)).save(to, "JPEG", quality=quality)
        with Image.open(to) as other:
            return sorted(other.quantization[0])

    return min(range(1, 101), key=lambda quality: sum(abs(a - b) for a, b in zip(ours, table(quality))))


def has_quality(file, wanted):
    found = quality_of(file)
    true(f"quality {found}, not {wanted}", abs(found - wanted) <= 1)


# Windows of Windows

def dialog(title=None, seconds=8):
    """The question for a file, or another window like it. `title`: how it begins."""
    find = lambda: next((window for window in windows_of() if window.kind == "#32770" and (title is None or window.title.startswith(title))), None)
    found = wait(f"a dialog {title or ''}", find, seconds)
    time.sleep(0.8)
    return found


def inside(window, kind):
    found = []

    def one(handle, _):
        if win32gui.GetClassName(handle) == kind and win32gui.IsWindowVisible(handle):
            found.append(handle)
        return True

    win32gui.EnumChildWindows(window.handle, one, None)
    return found


def text_of(handle):
    text = ctypes.create_unicode_buffer(2048)
    user32.SendMessageW(wintypes.HWND(handle), win32con.WM_GETTEXT, 2048, text)
    return text.value


def name_in(window):
    """The file name that a dialog suggests. It comes a moment after the dialog."""
    end = time.time() + 4
    while not (name := next((text for text in map(text_of, inside(window, "Edit")) if text), "")) and time.time() < end:
        time.sleep(0.1)
    return name


def types_in(window):
    """The types that a dialog offers, and which is chosen."""
    for handle in inside(window, "ComboBox"):
        box, rows = wintypes.HWND(handle), []
        for n in range(user32.SendMessageW(box, win32con.CB_GETCOUNT, 0, 0)):
            text = ctypes.create_unicode_buffer(512)
            user32.SendMessageW(box, win32con.CB_GETLBTEXT, n, text)
            rows.append(text.value)
        if any(row.split()[0].isupper() or row.startswith("WebP") for row in rows if row.split()):
            return [row.split()[0] for row in rows], user32.SendMessageW(box, win32con.CB_GETCURSEL, 0, 0)
    raise Fail("the dialog offers no types")


def answer(path):
    keys("ctrl+a")
    write(str(path))
    time.sleep(0.2)
    keys("enter")


def answer_name(path, title=None):
    window = dialog(title)
    answer(path)
    return window


# Dropping files

class DropWindow:
    """A window that takes files, and writes down what it was offered and got."""
    _com_interfaces_ = [pythoncom.IID_IDropTarget]
    _public_methods_ = ["DragEnter", "DragOver", "DragLeave", "Drop"]
    AREA = (1000, 150, 1300, 400)

    def __init__(self):
        self.files, self.offered, self.entered, self.dropped, self.is_over = [], None, 0, 0, False
        self.ready, self.ends = threading.Event(), threading.Event()
        self.thread = threading.Thread(target=self.live, daemon=True)
        self.thread.start()
        if not self.ready.wait(10):
            raise Fail("the window for dropping did not open")

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.ends.set()
        self.thread.join(5)

    def live(self):
        pythoncom.OleInitialize()
        kind = win32gui.WNDCLASS()
        kind.lpszClassName, kind.lpfnWndProc, kind.hbrBackground = f"DropHere{time.time_ns()}", {}, win32con.COLOR_WINDOW + 1
        kind.hInstance = win32api.GetModuleHandle(None)
        win32gui.RegisterClass(kind)
        left, top, right, bottom = self.AREA
        window = win32gui.CreateWindowEx(win32con.WS_EX_TOPMOST | win32con.WS_EX_TOOLWINDOW | win32con.WS_EX_NOACTIVATE, kind.lpszClassName, "Drop here",
                                         win32con.WS_POPUP, left, top, right - left, bottom - top, 0, 0, kind.hInstance, None)
        pythoncom.RegisterDragDrop(window, win32com.server.util.wrap(self, pythoncom.IID_IDropTarget))
        win32gui.ShowWindow(window, win32con.SW_SHOWNOACTIVATE)
        self.ready.set()
        while not self.ends.is_set():
            pythoncom.PumpWaitingMessages()
            time.sleep(0.01)
        pythoncom.RevokeDragDrop(window)
        win32gui.DestroyWindow(window)
        pythoncom.CoUninitialize()

    @property
    def middle(self):
        return (self.AREA[0] + self.AREA[2]) // 2, (self.AREA[1] + self.AREA[3]) // 2

    def DragEnter(self, data, held, point, effect):
        self.entered, self.offered, self.is_over = self.entered + 1, effect, True
        return effect & 1

    def DragOver(self, held, point, effect):
        return effect & 1

    def DragLeave(self):
        self.is_over = False

    def Drop(self, data, held, point, effect):
        medium = data.GetData((win32con.CF_HDROP, None, pythoncom.DVASPECT_CONTENT, -1, pythoncom.TYMED_HGLOBAL))
        start = int.from_bytes(medium.data[:4], "little")
        self.files = [name for name in medium.data[start:].decode("utf-16-le", "ignore").split("\0\0")[0].split("\0") if name]
        # Read now: a temporary file may be gone later.
        self.contents = [Path(name).read_bytes() for name in self.files if Path(name).is_file()]
        self.dropped, self.is_over = self.dropped + 1, False
        return effect & 1


def drag_to(drop, x, y):
    drag(x, y, *drop.middle, release=False, steps=20)
    wait("it is over the window", lambda: drop.is_over)
    time.sleep(0.2)


# The history

def fill_history(t, rows, **settings):
    """Starts it again with only these in the history, the newest first: file, kind (0 picture, 1 GIF, 2 sticker, 3 video)."""
    t.app.stop()
    HISTORY.mkdir(parents=True, exist_ok=True)
    base = sqlite3.connect(HISTORY / "history.db", timeout=10)
    with base:
        base.execute("""CREATE TABLE IF NOT EXISTS history_entries (file_path TEXT PRIMARY KEY, file_name TEXT NOT NULL, captured_at_ticks INTEGER NOT NULL,
            width INTEGER NOT NULL, height INTEGER NOT NULL, file_size_bytes INTEGER NOT NULL, kind INTEGER NOT NULL, upload_url TEXT NULL,
            upload_provider TEXT NULL, upload_error TEXT NULL)""")
        base.execute("DELETE FROM history_entries")
        for n, (file, kind) in enumerate(rows):
            width, height = (320, 180) if kind in (1, 3) else opened(file).size
            ticks = int((time.time() - 60 - n * 60 + 62135596800) * 10_000_000) | 1 << 62
            base.execute("INSERT INTO history_entries VALUES (?,?,?,?,?,?,?,NULL,NULL,NULL)", (str(file), file.name, ticks, width, height, file.stat().st_size, kind))
    base.close()
    t.app.start(CLEAN | settings)
    t.page.to_front()


def many(count):
    """Files with another color each."""
    return [made(f"one {n:02}.png", Image.new("RGB", (200, 120), (n * 8, 90, 160))) for n in range(count)]


# Where and how long

@seen("a preview does not disturb", "It never takes the keyboard from the app in use", "It is always on top and not in the taskbar",
      "A missing folder is made")
def _(t):
    same("there is no folder yet", CAPTURES.exists(), False)
    window = shoot(t)
    same("who has the keyboard", front(), t.page.window)
    since = time.time()
    keys("k")
    wait("the page hears the key", lambda: t.page.heard(since, "key"))
    look = win32gui.GetWindowLong(window.handle, win32con.GWL_EXSTYLE)
    true("it is on top", look & win32con.WS_EX_TOPMOST)
    true("it has no button in the taskbar", look & (win32con.WS_EX_TOOLWINDOW | win32con.WS_EX_NOACTIVATE) and not look & win32con.WS_EX_APPWINDOW)
    same("the file", place_of(t.picture()), FREE)


@seen("what is on and off by itself", "Default: show the preview and copy", "It stays 4 seconds by default", "Seven extra buttons are off until added",
      "Previews can be kept open automatically; off by default", "The preview can close after copying; off by default", "A portable copy saves in its own Screenshots folder",
      "Opening the folder after each capture can be turned on; off by default", "Asking for the file name each time can be turned on; off by default",
      "Copy: off by default, bottom inner left", "Open with / Office: off by default, top inner left", "Delete: off by default, top inner right", "Edit: off by default, bottom center",
      "Fade-out can be turned on; it is off by default", "Captures are saved to a file by default; this can be turned off", "It can show after every capture without taking the keyboard; off by default", fresh=True)
def _(t):
    t.app.quit()
    file = DATA / "settings.json"
    now = json.loads(file.read_text(encoding="utf-8-sig"))
    for key in (*CLEAN, "ToastButtons", "ToastDurationSeconds", "SaveDirectory", "FileNameTemplate", "DisableAnimations"):
        now.pop(key, None)
    file.write_text(json.dumps(now), encoding="utf-8")
    t.app.wanted = None
    # This copy is not installed, so everything is beside it.
    folder = DATA.parent / "Screenshots"
    before = set(folder.rglob("*.*")) if folder.exists() else set()
    t.app.launch()
    t.page.to_front()
    folders = len(shell_folders())
    with Motion():
        window = shoot(t)
        lived = life(window, time.time(), 8)
    # Fading away would take a second more.
    true(f"it stayed {lived:.1f} seconds", 3.3 < lived < 4.8)
    file = wait("a file in the usual folder", lambda: next((one for one in folder.rglob("*.*") if one not in before), None))
    try:
        same("the file", place_of(opened(file)), FREE)
        same("copied", place_of(wait("a copied picture", copied_picture)), FREE)
        same("windows of Explorer", len(shell_folders()), folders)
        same("the recent captures", t.app.windows(RECENT), [])
        window = shoot(t)
        away()
        same("buttons that are on", has(t, "Close preview", "Keep open", "Save preview", "Pin on top"), ["Close preview", "Keep open", "Save preview", "Pin on top"])
        same("buttons that are off", has(t, "Copy image", "Open with or send to Office", "Delete file", "Edit", *EXTRA_NAMES), [])
        true("nothing went to the pictures", not (Path.home() / "Pictures" / "OddSnap").exists())
    finally:
        for one in set(folder.rglob("*.*")) - before:
            one.unlink(missing_ok=True)


for _number, _where, _line in ((1, "bottom left", "Corner choice: bottom left"), (2, "top left", "Corner choice: top left"), (3, "top right", "Corner choice: top right")):
    @seen(f"a preview {_where}", _line, settings={"ToastPosition": _number})
    def _(t, where=_where):
        left, top, right, bottom = work_area()
        window = shoot(t, (900, 500, 1220, 680))
        w, h = window.size
        same("the place", place_now(window)[:2], (left + 8 if "left" in where else right - 8 - w, top + 8 if "top" in where else bottom - 8 - h))


@seen("a time that is too short and one that is too long", "Time can be set from 1 to 10 seconds; other values are pulled into that range")
def _(t):
    for seconds, least, most in ((0.1, 0.95, 2), (60, 9, 11.5)):
        again(t, ToastDurationSeconds=seconds)
        window = shoot(t)
        lived = life(window, time.time(), 14)
        # It was there for a moment before it was found.
        true(f"with {seconds} seconds it stayed {lived:.2f}", least - 0.2 < lived < most)


@seen("pointing at it stops the clock", "Pointing at it pauses the clock", "When the mouse leaves, it goes on with the time that was left", settings={"ToastDurationSeconds": 3})
def _(t):
    window = shoot(t)
    began = time.time()
    time.sleep(1.2)
    move(*window.middle)
    used = time.time() - began
    time.sleep(4)
    true("it is still there", is_there(window))
    move(700, 700)
    left = life(window, time.time(), 6)
    true(f"it stayed {left:.1f} seconds more after {used:.1f}", 0.8 < left < 2.5)


class Motion:
    """Windows for servers can have all movement off, and then OddSnap does not move either."""
    def __enter__(self):
        self.before = wintypes.BOOL()
        user32.SystemParametersInfoW(0x1042, 0, ctypes.byref(self.before), 0)
        user32.SystemParametersInfoW(0x1043, 0, ctypes.c_void_p(1), 2)

    def __exit__(self, *_):
        user32.SystemParametersInfoW(0x1043, 0, ctypes.c_void_p(self.before.value), 2)


def way_out(window, seconds=6):
    """Where it was until it was gone, and how long that took."""
    home, places, end = place_now(window), [], time.time() + seconds
    while time.time() < end:
        try:
            now = place_now(window)
        except Exception:
            return home, places
        if now != home:
            places.append((time.time(), now))
        time.sleep(0.004)
    raise Fail("it did not close")


@seen("it slides away", "Without fade-out it slides away in 150 ms", "It slides off to its own side, or up for the top corners")
def _(t):
    with Motion():
        for corner, name in ((0, "right"), (1, "left"), (2, "up"), (3, "up")):
            again(t, ToastPosition=corner, DisableAnimations=False, ToastDurationSeconds=1.5)
            home, places = way_out(shoot(t, (900, 500, 1220, 680)))
            true(f"it moved: {len(places)} places", len(places) > 2)
            last = places[-1][1]
            x, y = last[0] - home[0], last[1] - home[1]
            true(f"it went {name}: {x}, {y}", {"right": x > 60 and y == 0, "left": x < -60 and y == 0, "up": y < -40 and x == 0}[name])
            true(f"it took {places[-1][0] - places[0][0]:.2f} seconds", places[-1][0] - places[0][0] < 0.35)


@seen("it fades away, and comes back", "Fade-out can be turned on; it is off by default", "Pointing at it while it is closing brings it back",
      "A preview brought back that way closes when the mouse leaves", settings={"ToastFadeOutEnabled": True, "ToastFadeOutSeconds": 4, "ToastDurationSeconds": 2, "DisableAnimations": False})
def _(t):
    with Motion():
        again(t, ToastFadeOutEnabled=True, ToastFadeOutSeconds=4, ToastDurationSeconds=2, DisableAnimations=False)
        window = shoot(t)
        began, home = time.time(), place_now(window)
        # Without its edge, where nothing of the preview may be.
        area = (home[0] + 60, home[1] + 60, home[2] - 60, home[3] - 60)
        time.sleep(0.6)
        whole, behind = pixels(shot(area)), pattern(area)
        strength = lambda: float(((pixels(shot(area)) - behind) * (whole - behind)).sum() / ((whole - behind) ** 2).sum())
        time.sleep(max(0.0, began + 4 - time.time()))
        half = strength()
        true(f"half as strong in the middle: {half:.2f}", 0.15 < half < 0.85)
        same("it did not move", place_now(window), home)
        move(*window.middle)
        time.sleep(0.6)
        true("it is back", is_there(window) and strength() > 0.8)
        time.sleep(4)
        true("it stays while pointed at", is_there(window))
        move(700, 700)
        lived = life(window, time.time(), 7)
        true(f"it closed after {lived:.1f} seconds, with no new time before it fades", lived < 5)


@seen("how long it fades", "Fade-out length is 1 to 10 seconds, 1 by default")
def _(t):
    with Motion():
        # Shown for one second, and then this.
        for seconds, least, most in ((0.1, 1.7, 3), (None, 1.7, 3), (60, 10, 13)):
            wanted = {"ToastFadeOutEnabled": True, "ToastDurationSeconds": 1, "DisableAnimations": False, "ToastFadeOutSeconds": seconds or 1}
            again(t, **wanted)
            if seconds is None:
                t.app.stop()
                file = DATA / "settings.json"
                now = json.loads(file.read_text(encoding="utf-8-sig"))
                del now["ToastFadeOutSeconds"]
                file.write_text(json.dumps(now), encoding="utf-8")
                t.app.launch()
                t.page.to_front()
            lived = life(shoot(t), time.time(), 16)
            true(f"with a length of {seconds} it was there for {lived:.2f} seconds", least < lived < most)


# Several at once

@seen("one after another", "A new preview replaces the current one unless that is kept open", "Previews that are kept open stay, and new ones go beyond them",
      "There is 8 px between them", "When one closes, the others move up to fill the gap", "Keep open stops the clock; pressing it again starts the full time",
      "Close closes it, also when kept open", settings={"ToastDurationSeconds": 4})
def _(t):
    first = shoot(t)
    home = place_now(first)
    press(t, "Keep open")
    away()
    second = shoot(t)
    true("the first one stays", is_there(first))
    same("where it is", place_now(first), home)
    same("the next one is above", place_now(second)[3], home[1] - 8)
    third = shoot(t)
    true("the second one is replaced", not is_there(second) and is_there(first))
    same("the third takes its place", place_now(third)[3], home[1] - 8)
    time.sleep(5)
    same("which are left", (is_there(first), is_there(third)), (True, False))
    fourth = shoot(t)
    x, y = place_now(first)[2] - 24, place_now(first)[1] + 24
    click(x, y)
    away()
    gone(first)
    same("the other one moved down", place_now(fourth), home)
    # Kept open and let go again.
    press(t, "Keep open")
    away()
    time.sleep(5)
    true("it is kept open", is_there(fourth))
    press(t, "Let it close")
    away()
    lived = life(fourth, time.time(), 7)
    true(f"it had its whole time again: {lived:.1f}", 3 < lived < 4.8)


@seen("more than fit", "When there is no room left, the oldest kept-open ones close first", "Previews can be kept open automatically; off by default", settings={"AutoPinPreviews": True, "ToastDurationSeconds": 1})
def _(t):
    left, top, right, bottom = work_area()
    height = place_now(shoot(t))
    height = height[3] - height[1]
    fit = (bottom - top - 16 + 8) // (height + 8)
    first = cards(t)[0]
    others = [shoot(t) for _ in range(fit - 1)]
    true(f"all {fit} are there after their time", is_there(first) and all(map(is_there, others)))
    last = shoot(t)
    same("only the oldest is gone", (is_there(first), all(map(is_there, others)), is_there(last)), (False, True, True))
    same("the lowest is in the corner again", max(place_now(window)[3] for window in cards(t)), bottom - 8)


# Sizes

@seen("sizes of the preview", "The picture is at most 332 x 220", "It is at least 140 x 56", "Small pictures are enlarged at most 2 times", "The shape of the picture is kept",
      "It is at least 152 wide and 100 high so buttons fit; smaller pictures get a frame")
def _(t):
    # The capture, the preview, and the picture in it.
    cases = (((320, 180), (332, 187), (332, 187)), ((400, 400), (220, 220), (220, 220)), ((1200, 150), (332, 100), (332, 42)), ((100, 90), (200, 180), (200, 180)),
             ((60, 60), (152, 140), (140, 140)), ((40, 10), (224, 100), (224, 56)))
    for (w, h), size, inner in cases:
        window = shoot(t, (300, 300, 300 + w, 300 + h))
        same(f"the preview of {w} x {h}", window.size, size)
        away()
        left, top = place_now(window)[:2]
        x, y = left + (size[0] - inner[0]) // 2, top + (size[1] - inner[1]) // 2
        # Rounded corners and the edge are not the picture.
        cut = 6
        found = shot((x + cut, y + cut, x + inner[0] - cut, y + inner[1] - cut))
        wanted = t.picture(count=len(t.files())).convert("RGB").resize(inner, Image.LANCZOS).crop((cut, cut, inner[0] - cut, inner[1] - cut))
        # Where the colors of the page begin again, a pixel to the side is another color.
        part = differs(found, wanted, by=24)
        true(f"the whole picture of {w} x {h} is in it: {part:.2f} is different", part < 0.08)


@seen("many buttons on a small preview", "It gets wider when many buttons share a row, so they never overlap", buttons=MORE)
def _(t):
    window = shoot(t, (300, 300, 340, 340))
    same("its width", window.size[0], 208)
    t.app.part("Delete file", window="OddSnap")
    parts = [part for part in t.app.parts("OddSnap") if part.kind == "button" and part.is_shown]
    same(f"all are there: {[part.name for part in parts]}", len(parts), 10)
    for n, one in enumerate(parts):
        for other in parts[n + 1:]:
            true(f"{one} and {other} are apart", one.right <= other.left or other.right <= one.left or one.bottom <= other.top or other.bottom <= one.top)


# Buttons

SPOT = {0: (8, 8), 1: (48, 8), 2: (-80, 8), 3: (-40, 8), 4: (8, -40), 5: (48, -40), 6: (-80, -40), 7: (-40, -40), 8: (None, 8), 9: (None, -40)}


def is_at(part, window, slot):
    left, top, right, bottom = place_now(window)
    x, y = SPOT[slot]
    x = (right - left - 32) // 2 if x is None else x if x >= 0 else right - left + x
    y = y if y >= 0 else bottom - top + y
    same(f"where {part.name} is", part.area, (left + x, top + y, left + x + 32, top + y + 32))


@seen("where the other buttons are", "Copy: off by default, bottom inner left", "Open with / Office: off by default, top inner left", "Delete: off by default, top inner right",
      "Edit: off by default, bottom center", buttons=MORE)
def _(t):
    window = shoot(t)
    t.file()
    for name, slot in (("Copy image", 5), ("Open with or send to Office", 1), ("Delete file", 2), ("Edit", 9), ("Close preview", 3), ("Keep open", 0), ("Save preview", 7), ("Pin on top", 8)):
        is_at(t.app.part(name, window="OddSnap"), window, slot)


@seen("ten buttons with tips", "There are 10 spots: 5 at the top and 5 at the bottom", "The outer spots are 8 px in, the inner ones 48 px in",
      "Every button has a tooltip and a name for screen readers", buttons=EXTRAS)
def _(t):
    window = shoot(t)
    t.file()
    names = {"Keep open": 0, "Save as PDF": 1, "Show in folder": 2, "Close preview": 3, "Copy file path": 4, "Copy text": 5, "Print": 6, "Save preview": 7, "Upload": 8, "Make smaller": 9}
    parts = wait("all buttons", lambda: (lambda all: all if len(all) == 10 else None)([part for part in t.app.parts("OddSnap") if part.name in names]))
    for part in parts:
        is_at(part, window, names[part.name])
        away()
        wait("no tip", lambda: len(t.app.windows()) == 1)
        move(*part.middle)
        wait(f"a tip for {part.name}", lambda: len(t.app.windows()) == 2, 4)


@seen("the button of one that is kept open", "On a kept-open preview the Keep open button stays visible at 70% when the mouse is away")
def _(t):
    window = shoot(t)
    left, top = place_now(window)[:2]
    # The left upper part of the button, where its icon is not.
    area = (left + 12, top + 12, left + 15, top + 36)
    away()
    plain = pixels(shot(area)).mean(axis=(0, 1))
    press(t, "Keep open")
    move(*window.middle)
    time.sleep(0.5)
    pointed = pixels(shot(area)).mean(axis=(0, 1))
    away()
    still = pixels(shot(area)).mean(axis=(0, 1))
    way = pointed - plain
    part = float(((still - plain) * way).sum() / (way * way).sum())
    true(f"how strong it is when nobody points at it: {part:.2f}", 0.6 < part < 0.8)
    right = place_now(window)[2]
    other = (right - 36, top + 12, right - 33, top + 36)
    before = shot(other)
    move(*window.middle)
    time.sleep(0.4)
    true("the button to close is only there when pointed at", differs(shot(other), before) > 0.5)


@seen("buttons that need a file", "The AI button only shows for a saved capture", settings={"SaveToFile": False, "SaveHistory": False})
def _(t):
    shoot(t)
    time.sleep(1)
    same("without a file", has(t, "Open in AI", "Save preview"), ["Save preview"])
    again(t)
    shoot(t)
    t.file()
    same("with one", get(t, "Open in AI", "Save preview"), ["Open in AI", "Save preview"])


@seen("extra buttons that need a file", "Upload, Show in folder, Make smaller and Copy file path need a saved file", buttons=EXTRAS)
def _(t):
    needs, others = ("Upload", "Show in folder", "Make smaller", "Copy file path"), ("Copy text", "Print", "Save as PDF")
    shoot(t)
    t.file()
    same("with a file", get(t, *needs, *others), [*needs, *others])
    again(t, EXTRAS, SaveToFile=False, SaveHistory=False)
    shoot(t)
    time.sleep(1)
    same("without one", has(t, *needs, *others), [*others])


@seen("a file that goes away under its preview", "Delete only shows while the file is on disk", "A click when the file is gone shows a \"missing\" message", buttons=MORE)
def _(t):
    window = shoot(t)
    file = t.file()
    t.app.part("Delete file")
    file.unlink()
    away()
    move(*window.middle)
    time.sleep(0.5)
    same("the button", has(t, "Delete file", "Save preview"), ["Save preview"])
    click(*window.middle)
    true("why", "no longer on disk" in t.app.message("File missing"))


@seen("messages have a cross of their own", "Text messages have their own X, if the Close button is on", "Copy file path copies it and shows \"Path copied\"", buttons=EXTRAS)
def _(t):
    shoot(t)
    file = t.file()
    press(t, "Copy file path")
    same("the message", t.app.message("Path copied"), str(file))
    same("the clipboard", copied_text(), str(file))
    message = cards(t)[0]
    press(t, "Close notification")
    gone(message)
    again(t, EXTRAS | {"ShowClose": False})
    shoot(t)
    press(t, "Copy file path")
    says(t, "Path copied")
    same("without the button", has(t, "Close notification"), [])


# What the buttons do

def saves(t, name):
    """Presses Save on the preview and answers with a name."""
    press(t, "Save preview")
    answer_name(name)


@seen("saving from the preview", "Save asks where to save, and the preview stays open meanwhile", "The save window suggests the file name, or screenshot.png when there is none",
      "It offers PNG, JPEG, WebP, BMP and PDF, starting on the type the capture has", "JPEG saved here has quality 92", "An unknown file ending is saved as PNG",
      "After saving, a \"Saved\" message shows the file name", settings={"ToastDurationSeconds": 2, "CaptureImageFormat": 1})
def _(t):
    folder = MADE / "saved"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    window = shoot(t)
    t.file("jpg")
    press(t, "Save preview")
    question = dialog()
    away()
    wait("the window has a name for the file", lambda: name_in(question))
    true(f"the name {name_in(question)!r}", name_in(question).lower() in ("shot.jpg", "shot"))
    same("the types", types_in(question), (["PNG", "JPEG", "WebP", "BMP", "PDF"], 1))
    time.sleep(3)
    true("the preview waits", is_there(window))
    answer(folder / "a.jpg")
    same("the message", t.app.message("Saved"), "a.jpg")
    has_quality(folder / "a.jpg", 92)
    same("its size", opened(folder / "a.jpg").size, (WIDE, HIGH))
    again(t, SaveToFile=False, SaveHistory=False)
    shoot(t)
    press(t, "Save preview")
    question = dialog()
    true(f"the name of one without a file: {name_in(question)!r}", name_in(question).lower() in ("screenshot.png", "screenshot"))
    same("its type", types_in(question)[1], 0)
    answer(folder / "b.txt")
    same("the message for the other", t.app.message("Saved"), "b.txt")
    with Image.open(folder / "b.txt") as picture:
        same("what is in it", picture.format, "PNG")
        same("the pixels", place_of(picture), FREE)


@seen("saving in every type, and not at all", "It asks before overwriting")
def _(t):
    folder = MADE / "saved"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    for ending, kind in (("webp", "WEBP"), ("bmp", "BMP"), ("png", "PNG"), ("pdf", None)):
        window = shoot(t)
        saves(t, folder / f"a.{ending}")
        t.app.message("Saved")
        if kind:
            with Image.open(folder / f"a.{ending}") as picture:
                same(f"the type of {ending}", picture.format, kind)
                same(f"the pixels of {ending}", place_of(picture), FREE)
        else:
            true("a PDF", (folder / "a.pdf").read_bytes().startswith(b"%PDF-"))
    # Esc in the middle changes nothing.
    window = shoot(t)
    press(t, "Save preview")
    dialog()
    keys("esc")
    time.sleep(0.5)
    true("the preview is still there", is_there(window))
    same("files", len(list(folder.iterdir())), 4)
    # A name that is there already.
    (folder / "old.png").write_bytes(b"old")
    press(t, "Save preview")
    answer_name(folder / "old.png")
    dialog("Confirm")
    keys("alt+n")
    time.sleep(0.4)
    same("after No", (folder / "old.png").read_bytes(), b"old")
    keys("esc")


@seen("saving where that is not possible", "A failed save shows why and says to choose another folder", errors=True)
def _(t):
    file = made("locked.png", Image.new("RGB", (20, 20)))
    before = file.read_bytes()
    shoot(t)
    handle = kernel32.CreateFileW(str(file), 0x80000000, 1, None, 3, 0, None)
    try:
        press(t, "Save preview")
        answer_name(file)
        dialog("Confirm")
        keys("alt+y")
        said = t.app.message("Save failed")
        true(f"what it says: {said}", "Choose another folder" in said and len(said.splitlines()) > 1)
        same("the file", file.read_bytes(), before)
    finally:
        kernel32.CloseHandle(handle)


@seen("copying from the preview", "Copy copies the picture", "After copying, the button shows a tick, or a warning when it failed, for 1.4 seconds", "Preview only (",
      settings={"AfterCapture": 2}, buttons=MORE)
def _(t):
    window = shoot(t)
    t.file()
    same("nothing is copied by itself", clipboard_kinds(), [])
    press(t, "Copy image")
    began = time.time()
    t.app.part("Copied", window="OddSnap", seconds=1.5)
    t.app.part("Copy image", window="OddSnap", seconds=3)
    true("the tick went away", time.time() - began > 0.9)
    same("copied", place_of(copied_picture()), FREE)
    true("the preview stays", is_there(window))
    x, y = t.app.part("Copy image").middle
    open_clipboard()
    try:
        click(x, y)
        t.app.part("Copy failed", window="OddSnap", seconds=4)
    finally:
        win32clipboard.CloseClipboard()
    t.app.part("Copy image", window="OddSnap", seconds=4)


@seen("it closes after copying", "The preview can close after copying; off by default", settings={"ClosePreviewAfterCopy": True, "AfterCapture": 2}, buttons=MORE)
def _(t):
    window = shoot(t)
    press(t, "Copy image")
    gone(window, 3)
    same("copied", place_of(copied_picture()), FREE)


@seen("edit and pin from the preview", "Edit opens the editor and closes the preview", "Pin on top keeps the capture as a window above others and closes the preview", buttons=MORE)
def _(t):
    window = shoot(t)
    t.file()
    press(t, "Pin on top")
    gone(window)
    pin = t.app.window(PINNED)
    same("its size", pin.size, (WIDE, HIGH))
    away()
    t.page.to_front()
    true("it is above the page", win32gui.GetWindowLong(pin.handle, win32con.GWL_EXSTYLE) & win32con.WS_EX_TOPMOST)
    shows(pin, FREE)
    window = shoot(t)
    t.file(count=2)
    press(t, "Edit")
    t.app.window(EDITOR)
    gone(window)


def deleted_from(folder):
    """Names in the recycle bin that came from there."""
    bin_ = win32com.client.Dispatch("Shell.Application").NameSpace(10)
    return [item.Name for item in bin_.Items() if str(item.ExtendedProperty("System.Recycle.DeletedFrom")).lower() == str(folder).lower()]


@seen("deleting from the preview", "Delete moves the file to the Recycle Bin", "After Delete the preview closes, and a message says it was deleted",
      "The Recycle Bin is used without a Windows window", buttons=MORE)
def _(t):
    window = shoot(t)
    file = t.file()
    before = len(deleted_from(file.parent))
    others = {one.handle for one in windows_of()}
    press(t, "Delete file")
    asked = [one for one in windows_of() if one.handle not in others and one.kind == "#32770"]
    same("the message", t.app.message("Deleted"), "shot.png")
    same("windows that asked", asked, [])
    gone(window)
    same("the file is there", file.exists(), False)
    wait("it is in the recycle bin", lambda: len(deleted_from(file.parent)) == before + 1)
    # Only the file is deleted. History forgets it when someone opens it.
    t.app.run("history")
    wait("it is out of the history", lambda: all(row["file_path"] != str(file) for row in t.app.history()), 10)


@seen("the menu for other apps", "The Open with menu starts with \"Open with...\"", "The menu closes with Escape", "The menu closes with a click outside", "The preview stays open while the menu is open",
      "\"Insert into Word\", \"PowerPoint\" and \"Excel\" are there only if installed", "Insert into Word, PowerPoint or Excel, only the ones installed",
      settings={"ToastDurationSeconds": 2}, buttons=MORE)
def _(t):
    def names():
        found = wait("the menu", lambda: [part.name for part in t.app.parts() if part.kind == "menu item"] if t.app.menu() else None)
        return found

    office = [name for name in ("Word", "PowerPoint", "Excel") if is_known(name)]
    window = shoot(t)
    press(t, "Open with or send to Office")
    same("the rows", names(), ["Open with...", *(f"Insert into {name}" for name in office)])
    keys("esc")
    wait("no menu after Esc", lambda: not t.app.menu())
    if "Word" in office:
        raise Fail("this machine has Word, so nothing shows that the row can be missing")
    key = r"Software\Classes\Word.Application"
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER, key + r"\CLSID") as made_up:
        winreg.SetValueEx(made_up, None, 0, winreg.REG_SZ, "{000209FF-0000-0000-C000-000000000046}")
    try:
        press(t, "Open with or send to Office")
        same("the rows with Word", names(), ["Open with...", "Insert into Word", *(f"Insert into {name}" for name in office)])
        time.sleep(3)
        true("the preview waits", is_there(window))
        click(700, 700)
        wait("no menu after a click beside it", lambda: not t.app.menu())
    finally:
        winreg.DeleteKey(winreg.HKEY_CURRENT_USER, key + r"\CLSID")
        winreg.DeleteKey(winreg.HKEY_CURRENT_USER, key)


def is_known(name):
    try:
        winreg.CloseKey(winreg.OpenKey(winreg.HKEY_CLASSES_ROOT, f"{name}.Application\\CLSID"))
        return True
    except OSError:
        return False


def ask_open_with(t):
    press(t, "Open with or send to Office")
    t.app.choose("Open with...")


NOTEPAD = r"C:\Windows\System32\notepad.exe"


@seen("the app that was chosen for a type", "It uses the app chosen in Settings for that file type", "\"Open with...\" opens the app set for that file type",
      settings={"OpenWithApps": {".png": NOTEPAD}}, buttons=MORE)
def _(t):
    shoot(t)
    t.file()
    ask_open_with(t)
    found = wait("Notepad with the file", lambda: next((one for one in windows_of() if "shot.png" in one.title.lower() and "notepad" in program_of(one)), None), 15)
    true("a window of its own", found.handle)


def question_of_windows(t, before):
    """Which program of Windows asks is not the same everywhere, and its window is not always in the list. So it is what is
    new in front, or in the middle of the screen."""
    def find():
        w, h = monitor()
        handles = [front(), win32gui.GetAncestor(win32gui.WindowFromPoint((w // 2, h // 2)), win32con.GA_ROOT), *(one.handle for one in windows_of())]
        for handle in handles:
            if not handle or handle in before or not win32gui.IsWindowVisible(handle) or win32process.GetWindowThreadProcessId(handle)[1] == t.app.process.pid:
                continue
            area = win32gui.GetWindowRect(handle)
            if area[2] - area[0] > 250 and area[3] - area[1] > 250:
                return Window(handle=handle, title=win32gui.GetWindowText(handle), kind=win32gui.GetClassName(handle), area=area)
        return None

    try:
        return wait("the question of Windows", find, 15)
    except Fail as why:
        raise Fail(f"{why}; new windows: {[(one.title, one.kind, program_of(one), one.area) for one in windows_of() if one.handle not in before]}, in front: {win32gui.GetClassName(front()) if front() else None}") from None


@seen("no app was chosen, or it is gone", "Without a chosen app Windows asks which one to use", "Without a set app, Windows asks which one", "A set app that is gone is ignored", "A chosen app that is gone from disk is ignored",
      settings={"OpenWithApps": {".png": r"C:\use\not there.exe"}}, buttons=MORE)
def _(t):
    for settings in ({".png": r"C:\use\not there.exe"}, {}):
        if not settings:
            again(t, MORE)
        shoot(t)
        t.file()
        before = {one.handle for one in windows_of()}
        ask_open_with(t)
        asks = question_of_windows(t, before)
        time.sleep(1)
        t.snap("the-question-of-windows")
        inside_it = [part.name for part in seen_in(t, asks)]
        true(f"it asks for an app: {asks}, {program_of(asks)}: {inside_it[:40]}", any(".png" in name or "Just once" in name for name in inside_it))
        keys("esc")
        try:
            wait("it is gone", lambda: not is_there(asks), 8)
        finally:
            if is_there(asks):
                win32gui.PostMessage(asks.handle, win32con.WM_CLOSE, 0, 0)
        same("messages", t.app.messages(), [("Open with", "Choose an app from Windows.")])
        t.app.calm()


@seen("sharing a capture that is no file", "The share window opens in the middle of the screen with file and picture", "Share opens the Windows share window", "Sharing an unsaved capture first makes a temporary PNG", settings={"SaveToFile": False, "SaveHistory": False})
def _(t):
    folder = Path(tempfile.gettempdir())
    before = set(folder.glob("oddsnap_*.png"))
    shoot(t)
    press(t, "Share")
    file = wait("a temporary PNG", lambda: next((one for one in folder.glob("oddsnap_*.png") if one not in before and "drag" not in one.name and one.stat().st_size), None))
    time.sleep(0.3)
    same("what is in it", place_of(opened(file)), FREE)
    time.sleep(1)
    keys("esc")


# Click and drag

@seen("a click on a preview", "A click opens the folder with the file selected", "Show in folder selects the file in Explorer")
def _(t):
    warm_explorer(t)
    window = shoot(t)
    file = t.file()
    click(*window.middle)
    shown_in_folder(t, file)


@seen("a click on one without a file", "A click without any file closes the preview", settings={"SaveToFile": False, "SaveHistory": False})
def _(t):
    folders = len(shell_folders())
    window = shoot(t)
    click(*window.middle)
    away()
    gone(window, 3)
    same("windows of Explorer", len(shell_folders()), folders)


@seen("show in folder", "Show in folder opens the folder with the file selected", buttons=EXTRAS)
def _(t):
    warm_explorer(t)
    # Something else is there too, and a name that has to be written with care.
    shoot(t)
    t.file()
    file = t.file().with_name("a, b & c.png")
    t.files()[0].rename(file)
    window = shoot(t)
    new = wait("the new file", lambda: next((one for one in t.files() if one != file), None))
    press(t, "Show in folder")
    shown_in_folder(t, new)


@seen("dragging a preview out", "Dragging more than 5 px takes the file out into another app, as a copy", "While dragging, the preview shrinks to 96% and gets lighter", "After the drop the preview closes",
      "A kept-open preview stays, so it can be dropped in several apps", "A cancelled drag puts it back")
def _(t):
    with DropWindow() as drop:
        window = shoot(t)
        file = t.file()
        before = file.read_bytes()
        x, y = window.middle
        # Less than that is a shaky click, not a drag.
        move(x, y)
        mouse_down()
        move(x + 3, y)
        time.sleep(0.3)
        edge = (*place_now(window)[:2], place_now(window)[0] + 3, place_now(window)[3])
        whole = shot(edge)
        inside_ = (x - 40, y - 30, x + 40, y + 30)
        plain, behind = pixels(shot(inside_)), pattern(inside_)
        for n in range(1, 15):
            move(x + (drop.middle[0] - x) * n / 14, y + (drop.middle[1] - y) * n / 14)
        wait("it is over the window", lambda: drop.is_over)
        time.sleep(0.4)
        same("what may be done with it: only copying", drop.offered, 1)
        true("its edge went inside", differs(shot(edge), whole) > 0.5)
        now = pixels(shot(inside_))
        true("the page shines through it", abs(now - plain).max(axis=-1).mean() > 3)
        # Let go over a window that takes nothing: nothing happened.
        move(700, 600)
        move(700, 700)
        wait("it left the window", lambda: not drop.is_over)
        time.sleep(0.2)
        mouse_up()
        time.sleep(0.4)
        same("dropped", drop.dropped, 0)
        true("it is still there", is_there(window))
        away()
        true("it looks as before", differs(shot(inside_), Image.fromarray(plain.astype(numpy.uint8))) < 0.02)
        press(t, "Keep open")
        for count in (1, 2):
            drag_to(drop, x, y)
            mouse_up()
            wait("the drop", lambda: drop.dropped == count)
            same("the file", [name.lower() for name in drop.files], [str(file).lower()])
            true("the kept one stays", is_there(window))
        press(t, "Let it close")
        drag_to(drop, x, y)
        mouse_up()
        wait("the drop", lambda: drop.dropped == 3)
        gone(window, 3)
        same("the file stays as it was", file.read_bytes(), before)


@seen("a drop that Explorer asks about", "Dragging more than 5 px takes the file out into another app, as a copy")
def _(t):
    from win32com.shell import shell, shellcon
    # The desktop has a file with that name already. OddSnap goes on while Explorer asks what to do.
    window = shoot(t)
    file = t.file()
    there = Path(shell.SHGetKnownFolderPath(shellcon.FOLDERID_Desktop)) / file.name
    there.write_bytes(b"the older one")
    asks = lambda: next((one for one in windows_of() if one.kind == "OperationStatusWindow"), None)
    try:
        # Also the one of the machine itself, which lies on the desktop.
        for one in windows_of():
            if one.handle != window.handle and one.title and one.kind not in ("Progman", "WorkerW", "Shell_TrayWnd"):
                win32gui.ShowWindow(one.handle, win32con.SW_MINIMIZE)
        time.sleep(1.5)
        drag(*window.middle, 900, 480, steps=20)
        try:
            question = wait("Explorer asks", asks, 15)
        except Fail:
            t.snap("nothing-asks")
            raise Fail(f"nothing asks; the file is {there.read_bytes()[:20]}, windows: {[(one.title, one.kind) for one in windows_of()]}") from None
        time.sleep(1)
        try:
            t.app.capture()
        except Fail as why:
            raise Fail(f"{why}; it does this: {crash.now(t.app.process.pid)}") from None
        keys("esc")
        t.app.no_overlay()
        t.app.run("settings")
        settings = t.app.window(SETTINGS)
        win32gui.PostMessage(settings.handle, win32con.WM_CLOSE, 0, 0)
        gone(settings)
        true("it still asks", asks())
        # Its answer comes much later, and the file is still given then.
        user32.SetForegroundWindow(question.handle)
        time.sleep(0.5)
        keys("enter")
        wait("the new one took its place", lambda: there.read_bytes() == file.read_bytes(), 10)
        # And it goes on as after any drop.
        gone(window, 8)
        t.app.capture()
        keys("esc")
        t.app.no_overlay()
    finally:
        for _ in range(3):
            if asks():
                win32gui.PostMessage(asks().handle, win32con.WM_CLOSE, 0, 0)
                time.sleep(0.5)
        there.unlink(missing_ok=True)
        win32gui.ShowWindow(t.page.window, win32con.SW_SHOWMAXIMIZED)
        t.page.to_front()


@seen("settings for the first time while Explorer asks")
def _(t):
    t.app.restart()
    t.page.to_front()
    window = shoot(t)
    file = t.file()
    with explorer_asks(t, file.name, lambda: drag(*window.middle, 900, 480, steps=20), own=(window.handle,)) as answer:
        settings_open(t, 4, at_once=3)
        answer(file.read_bytes())
        settings_open(t, 2)


@seen("settings again while Explorer asks, and other things meanwhile")
def _(t):
    t.app.restart()
    t.page.to_front()
    settings_open(t, 1)
    t.page.to_front()
    window = shoot(t)
    file = t.file()
    with explorer_asks(t, file.name, lambda: drag(*window.middle, 900, 480, steps=20), own=(window.handle,)) as answer:
        for word in ("fullscreen", "history", "capture", "settings", "recent", "color", "settings", "toolbar"):
            t.app.run(word, wait_for=False)
            time.sleep(0.4)
            # Not when the question has the keyboard: it would be the answer.
            if front() in {window.handle for window in t.app.windows()}:
                keys("esc")
        t.app.calm()
        settings_open(t, 3, at_once=2)
        answer(file.read_bytes())
        settings_open(t, 2)


@seen("dragging one that is no file", "An unsaved picture is dragged as a temporary PNG", "The temporary file is deleted when the preview closes", settings={"SaveToFile": False, "SaveHistory": False})
def _(t):
    folder = Path(tempfile.gettempdir())
    temporary = lambda: set(folder.glob("oddsnap_toast_drag_*.png"))
    before = temporary()
    with DropWindow() as drop:
        window = shoot(t)
        drag_to(drop, *window.middle)
        mouse_up()
        wait("the drop", lambda: drop.dropped == 1)
        true(f"a PNG: {drop.files}", len(drop.files) == 1 and drop.files[0].lower().endswith(".png"))
        same("what is in it", place_of(Image.open(io.BytesIO(drop.contents[0]))), FREE)
        gone(window, 3)
    # The other app may still need that one. Without a drop nobody does.
    dropped = temporary() - before
    window = shoot(t)

    def is_ready():
        # It can still have been on its way to its place.
        move(*next((card for card in cards(t) if card.handle == window.handle), window).middle)
        return temporary() - before - dropped
    wait("a file is made ready", is_ready)
    press(t, "Close preview")
    gone(window)
    wait("it is deleted", lambda: not temporary() - before - dropped)


# After a capture

@seen("only copied", "Copy only (App/App.Capture.Handlers.cs", settings={"AfterCapture": 0})
def _(t):
    t.app.capture()
    drag(*FREE)
    t.app.no_overlay()
    same("copied", place_of(wait("a copied picture", copied_picture)), FREE)
    t.file()
    time.sleep(0.5)
    same("previews", cards(t), [])


@seen("neither copied nor shown", "Neither (", settings={"AfterCapture": 3})
def _(t):
    t.app.capture()
    drag(*FREE)
    t.app.no_overlay()
    same("the file", place_of(t.picture()), FREE)
    time.sleep(0.7)
    same("previews", cards(t), [])
    same("the clipboard", clipboard_kinds(), [])


@seen("nothing would be left of it", "If nothing was saved and nothing was copied, the preview shows anyway", settings={"AfterCapture": 3, "SaveToFile": False, "SaveHistory": False})
def _(t):
    window = shoot(t)
    same("its size", window.size, (332, 187))
    same("files", t.files(), [])
    same("the clipboard", clipboard_kinds(), [])


@seen("the folder opens after each capture", "Opening the folder after each capture can be turned on; off by default", settings={"RevealAfterCapture": True})
def _(t):
    warm_explorer(t)
    t.app.capture()
    drag(*FREE)
    t.app.no_overlay()
    shown_in_folder(t, t.file())


@seen("saving failed", "If saving failed, the preview stays open with an error, so nothing is lost", settings={"SaveDirectory": r"Q:\nowhere", "ToastDurationSeconds": 1.5}, errors=True)
def _(t):
    shoot(t)
    t.app.message("Save failed")
    # The message is a new window too.
    window = of_picture(t)
    time.sleep(4)
    true("the preview is still there", is_there(window))
    same("it is kept open", has(t, "Let it close"), ["Let it close"])
    press(t, "Save preview")
    MADE.mkdir(parents=True, exist_ok=True)
    file = MADE / "saved after all.png"
    file.unlink(missing_ok=True)
    answer_name(file)
    t.app.message("Saved")
    same("nothing is lost", place_of(opened(file)), FREE)


# Saving

@seen("names that are taken, and folders for months", "The month folder name is year-month", "A name that is taken gets \" (2)\", \" (3)\" and so on up to 9999", settings={"SaveInMonthlyFolders": True})
def _(t):
    for _ in range(3):
        count = len(t.files())
        shoot(t)
        t.file(count=count + 1)
    month = datetime.date.today().strftime("%Y-%m")
    same("the files", sorted(str(file.relative_to(CAPTURES)) for file in t.files()), sorted(rf"{month}\shot{more}.png" for more in ("", " (2)", " (3)")))


@seen("only in the history", "With saving off but history on, history keeps its own copy", "Captures are saved to a file by default; this can be turned off", settings={"SaveToFile": False})
def _(t):
    before = {row["file_path"] for row in t.app.history()}
    shoot(t)
    row = wait("a new row", lambda: next((row for row in t.app.history() if row["file_path"] not in before), None))
    file = Path(row["file_path"])
    true(f"{file} is in the folder of the history", HISTORY in file.parents)
    same("what is in it", place_of(opened(file)), FREE)
    same("files in the folder for captures", t.files(), [])


@seen("asked for the name", "Asking for the file name each time can be turned on; off by default", "Cancelling that window cancels the capture", "The type picked in that window wins over the setting",
      settings={"AskForFileNameOnSave": True})
def _(t):
    before = len(t.app.history())
    t.app.capture()
    drag(*FREE)
    question = dialog("Save As")
    t.snap("the-question-for-a-name")
    # The field can be filled a moment later than the window is there.
    try:
        wait("a name", lambda: name_in(question), 4)
    except Fail:
        pass
    others = [(one.title, one.area) for one in windows_of() if one.kind == "#32770"]
    true(f"the name {name_in(question)!r}; the folder is there: {CAPTURES.exists()}; windows that ask: {others}", name_in(question).lower() in ("shot.png", "shot"))
    keys("esc")
    time.sleep(1.2)
    same("after Esc: files, previews, history, clipboard", (t.files(), cards(t), len(t.app.history()), clipboard_kinds()), ([], [], before, []))
    MADE.mkdir(parents=True, exist_ok=True)
    file = MADE / "my name é 日本.bmp"
    file.unlink(missing_ok=True)
    t.app.capture()
    drag(*FREE)
    answer_name(file)
    wait("the file", file.exists)
    time.sleep(0.4)
    with Image.open(file) as picture:
        same("its type", picture.format, "BMP")
        same("what is in it", place_of(picture), FREE)
    wait("it is in the history", lambda: any(row["file_path"] == str(file) for row in t.app.history()))


# Types and sizes

@seen("every type", "JPG, BMP and WebP can be chosen", "WebP is saved without loss", "JPG quality is 85 by default", "PNG files say 96 dots per inch")
def _(t):
    shoot(t)
    dots = opened(t.file()).info["dpi"]
    true(f"dots per inch: {dots}", all(abs(one - 96) < 0.1 for one in dots))
    for number, ending, kind in ((1, "jpg", "JPEG"), (2, "bmp", "BMP"), (3, "webp", "WEBP")):
        again(t, CaptureImageFormat=number)
        if number == 1:
            t.app.stop()
            file = DATA / "settings.json"
            now = json.loads(file.read_text(encoding="utf-8-sig"))
            del now["JpegQuality"]
            file.write_text(json.dumps(now), encoding="utf-8")
            t.app.launch()
            t.page.to_front()
        shoot(t)
        file = t.file(ending)
        with Image.open(file) as picture:
            same("the type", picture.format, kind)
            if number == 1:
                same("the size", picture.size, (WIDE, HIGH))
            else:
                same(f"every pixel of {ending}", place_of(picture), FREE)
        if number == 1:
            has_quality(file, 85)


@seen("a quality outside 1 to 100", "Quality is kept between 1 and 100")
def _(t):
    for asked, wanted in ((900, 100), (-5, 1)):
        again(t, CaptureImageFormat=1, JpegQuality=asked)
        count = len(t.files("jpg"))
        shoot(t)
        has_quality(t.file("jpg", count=count + 1), wanted)


@seen("a longest side that is too small", "Pictures are only made smaller, never larger", settings={"CaptureMaxLongEdge": 5})
def _(t):
    shoot(t)
    same("the size", t.picture().size, (128, 72))
    shoot(t, (300, 300, 400, 350))
    same("a small one", t.picture(count=2).size, (100, 50))


@seen("a file that would be too large", "A file above the limit becomes a JPEG, with fewer pixels if needed", settings={"MaxScreenshotMegabytes": 1})
def _(t):
    # Strong dots are the hardest for a JPEG, so fewer pixels are needed too. As a PNG they are more than 2 MB.
    pin = pinned(t, noise(1800, 960, strong=True), "dots.png")
    left, top, right, bottom = pin.area
    away()
    t.app.capture()
    drag(left + 20, top + 20, right - 20, bottom - 20)
    t.app.no_overlay()
    file = t.file("jpg", seconds=30)
    size = opened(file).size
    true(f"{file.stat().st_size} bytes", file.stat().st_size <= 1_000_000)
    true(f"fewer pixels: {size}", size[0] < right - left - 40)
    true("the shape is the same", abs(size[0] / size[1] - (right - left - 40) / (bottom - top - 40)) < 0.02)
    same("files", len(t.files()), 1)
    # A small one stays what it is.
    t.app.calm()
    shoot(t)
    same("a small one", place_of(t.picture("png")), FREE)


# Names of files

def name_with(t, template):
    again(t, FileNameTemplate=template)
    before = set(t.files())
    shoot(t)
    return wait("a new file", lambda: next((file for file in t.files() if file not in before), None)).stem


@seen("everything that a name can have", *(f"{{{part}}}: " for part in ("datetime", "date", "time", "month", "day", "hour", "min", "sec", "ms", "w", "h", "aspect")))
def _(t):
    before = datetime.datetime.now()
    name = name_with(t, "+".join(f"{{{part}}}" for part in ("datetime", "date", "time", "year", "month", "day", "hour", "min", "sec", "ms", "process", "w", "h", "aspect", "rand")))
    after = datetime.datetime.now()
    both, date, clock, year, month, day, hour, minute, second, ms, process, w, h, aspect, rand = name.split("+")
    same("date and time", both, f"{date}_{clock}")
    same("the date", date, year + month + day)
    same("the time", clock, hour + minute + second)
    for part, digits in ((year, 4), (month, 2), (day, 2), (hour, 2), (minute, 2), (second, 2), (ms, 3)):
        true(f"{part} has {digits} digits", re.fullmatch(rf"\d{{{digits}}}", part))
    when = datetime.datetime.strptime(both, "%Y%m%d_%H%M%S")
    true(f"{when} is when it was taken", before.replace(microsecond=0) <= when <= after)
    same("the app in front", process.lower(), Path(sys.executable).stem.lower())
    same("the size", (w, h, aspect), ("320", "180", "16x9"))
    true(f"random letters: {rand}", re.fullmatch(r"[0-9a-f]{4}", rand))


@seen("odd names", "An empty template uses the default", "The old default template is changed to the new one", "Characters that are not allowed in file names become _", "Double __ becomes one",
      "_, -, dots and spaces at the ends are cut off", "If only \"oddsnap\" or nothing is left, the name is oddsnap with date, time and random letters",
      "Forms without braces or with ( ) or [ ] are understood too, like (rand)")
def _(t):
    usual = r"\d{4}-\d\d-\d\d-\d\d-\d\d-\d\d-[0-9a-f]{4}"
    ours = r"oddsnap_\d{4}-\d\d-\d\d_\d\d-\d\d-\d\d_[0-9a-f]{4}"
    for template, wanted in (("", usual), ("oddsnap_{year}-{month}-{day}_{hour}-{min}-{sec}_{rand}", usual), ('a<b>c:d"e|f?g*h', "a_b_c_d_e_f_g_h"), ("a____b", "a_b"),
                             (" ._-name-_. ", "name"), ("OddSnap", ours), ("___", ours), ("x (rand) [rand] rand", r"x ([0-9a-f]{4}) \1 \1"),
                             ("nice picture " + "é" * 90, "nice picture é{90}")):
        name = name_with(t, template)
        true(f"{template!r} gives {name!r}", re.fullmatch(wanted, name))


# The clipboard

def open_clipboard():
    for _ in range(40):
        try:
            return win32clipboard.OpenClipboard()
        except Exception:
            time.sleep(0.05)
    raise Fail("another program keeps the clipboard")


def copied_plain():
    """What a program gets that only knows plain pictures."""
    open_clipboard()
    try:
        data = win32clipboard.GetClipboardData(win32con.CF_DIB)
    finally:
        win32clipboard.CloseClipboard()
    picture = BmpImagePlugin.DibImageFile(io.BytesIO(data))
    picture.load()
    return picture.convert("RGB")


@seen("what is copied", "The saved file is copied along with the picture")
def _(t):
    shoot(t)
    file = t.file()
    kinds = wait("the kinds", clipboard_kinds)
    true(f"a picture, a PNG and a file: {kinds}", win32con.CF_DIB in kinds and "PNG" in kinds and win32con.CF_HDROP in kinds)
    same("the file", [one.lower() for one in copied_files()], [str(file).lower()])
    same("the plain picture", place_of(copied_plain()), FREE)
    again(t, SaveToFile=False, SaveHistory=False)
    copy()
    shoot(t)
    same("files without saving", copied_files(), [])


@seen("copying a very large and a see-through picture", "A picture is copied as a normal picture with see-through parts on white", "It is also copied as PNG, up to 12 megapixels")
def _(t):
    half = Image.new("RGBA", (200, 120), (200, 40, 40, 255))
    half.paste((0, 0, 200, 0), (100, 0, 200, 120))
    # A click on what is see-through goes to the window behind it.
    pinned(t, half, "half.png", at=(50, 60))
    keys("ctrl+c")
    kinds = wait("the kinds", clipboard_kinds)
    true(f"with a PNG: {kinds}", "PNG" in kinds)
    plain = copied_plain()
    same("the left and the right half", (plain.getpixel((40, 60)), plain.getpixel((160, 60))), ((200, 40, 40), (255, 255, 255)))
    keys("esc")
    t.app.no_window(PINNED)
    copy()
    # 12.4 megapixels.
    pinned(t, Image.new("RGB", (4000, 3100), (20, 90, 160)), "huge.png")
    keys("ctrl+c")
    kinds = wait("the kinds of the large one", clipboard_kinds, 15)
    true(f"without a PNG: {kinds}", win32con.CF_DIB in kinds and "PNG" not in kinds)


def copy_more(png=None, files=(), plain=None):
    """More than one kind at once, each something else."""
    open_clipboard()
    try:
        win32clipboard.EmptyClipboard()
        if plain is not None:
            to = io.BytesIO()
            plain.save(to, "BMP")
            win32clipboard.SetClipboardData(win32con.CF_DIB, to.getvalue()[14:])
        if files:
            win32clipboard.SetClipboardData(win32con.CF_HDROP, struct.pack("<IiiII", 20, 0, 0, 0, 1) + ("\0".join(map(str, files)) + "\0\0").encode("utf-16-le"))
        if png is not None:
            to = io.BytesIO()
            png.save(to, "PNG")
            win32clipboard.SetClipboardData(win32clipboard.RegisterClipboardFormat("PNG"), to.getvalue())
    finally:
        win32clipboard.CloseClipboard()


@seen("what is read from the clipboard first", "Reading a picture tries PNG first, then a copied picture file, then the plain picture", "A copied picture can be pinned")
def _(t):
    red, green, blue = (Image.new("RGB", (240, 160), color) for color in ("#c02020", "#20a020", "#2020c0"))
    file = made("green.png", green)
    for what, wanted in (({"png": red, "files": [file], "plain": blue}, (192, 32, 32)), ({"files": [file], "plain": blue}, (32, 160, 32)), ({"plain": blue}, (32, 32, 192))):
        copy_more(**what)
        t.app.run("pin-copied")
        pin = t.app.window(PINNED)
        away()
        time.sleep(0.3)
        same(f"what is pinned of {list(what)}", shot(pin.area).getpixel((120, 80)), wanted)
        same("its size", pin.size, (240, 160))
        t.app.calm()


# Pinned captures

def pinned(t, picture, name="pin.png", at=None):
    """A pin of this. It has the keyboard afterwards, and the mouse is on it. `at`: where it is clicked."""
    file = made(name, picture)
    away()
    before = {window.handle for window in t.app.windows(PINNED)}
    t.app.run("pin", str(file))
    window = wait("a new pin", lambda: next((window for window in t.app.windows(PINNED) if window.handle not in before), None), 12)
    time.sleep(0.3)
    click(*(window.middle if at is None else (window.area[0] + at[0], window.area[1] + at[1])))
    time.sleep(0.2)
    return next(one for one in t.app.windows(PINNED) if one.handle == window.handle)


def checks(width=400, height=240):
    """A picture of which every pixel is another color, unlike the page behind."""
    y, x = numpy.mgrid[0:height, 0:width]
    return Image.fromarray(numpy.stack([255 - (x >> 1), 255 - y, (x ^ y) & 127], axis=-1).astype(numpy.uint8))


def near(what, found, wanted, by=2):
    if any(abs(a - b) > by for a, b in zip(found, wanted)):
        raise Fail(f"{what}: {found}, not {wanted}")


def shows(pin, area, cut=10):
    """This part of the page, pixel by pixel. Without its corners, which Windows can round."""
    less = lambda one: (one[0] + cut, one[1] + cut, one[2] - cut, one[3] - cut)
    time.sleep(0.2)
    same("what the pin shows", place_of(shot(less(pin.area))), less(area))


def pin_place(t):
    time.sleep(0.15)
    return t.app.window(PINNED).area


@seen("a pin opens", "A pin has no taskbar button", "Any picture file can be pinned")
def _(t):
    left, top, right, bottom = work_area()
    for ending in ("png", "bmp", "webp"):
        window = pinned(t, checks(), f"pin.{ending}")
        near("the middle of the screen", window.middle, ((left + right) // 2, (top + bottom) // 2))
        same("its size", window.size, (400, 240))
        look = win32gui.GetWindowLong(window.handle, win32con.GWL_EXSTYLE)
        true("no button in the taskbar", look & win32con.WS_EX_TOOLWINDOW and not look & win32con.WS_EX_APPWINDOW)
        away()
        if ending != "webp":
            true(f"every pixel of the {ending}", is_like(shot(window.area).crop((10, 10, 390, 230)), checks().crop((10, 10, 390, 230)), by=0))
        keys("esc")
        t.app.no_window(PINNED)


@seen("a pin is dragged and resized", "Drag a pin to move it", "Drag an edge or corner (10 pixels) to resize; proportions stay", "Smallest is 48 pixels on the short side",
      "Largest is 5 times, and never larger than the screens")
def _(t):
    left, top, right, bottom = pinned(t, checks()).area
    x, y = (left + right) // 2, (top + bottom) // 2
    drag(x, y, x - 200, y + 90)
    left, top, right, bottom = left - 200, top + 90, right - 200, bottom + 90
    same("after moving", pin_place(t), (left, top, right, bottom))
    # The right edge, held 4 pixels inside, to twice the width.
    drag(right - 4, y + 90, right - 4 + 200, y + 90)
    found = pin_place(t)
    near("the left edge stays", (found[0],), (left,), 1)
    near("the size", (found[2] - found[0], found[3] - found[1]), (600, 360), 8)
    near("the middle stays", ((found[1] + found[3]) // 2,), ((top + bottom) // 2,), 2)
    # The left upper corner, back again.
    drag(found[0] + 3, found[1] + 3, found[0] + 203, found[1] + 123)
    now = pin_place(t)
    near("the other corner stays", now[2:], found[2:], 1)
    near("the size again", (now[2] - now[0], now[3] - now[1]), (400, 240), 10)
    # Far too small and far too large.
    drag(now[0] + 3, now[1] + 3, now[2] + 100, now[3] + 100)
    small = pin_place(t)
    near("the smallest", (small[2] - small[0], small[3] - small[1]), (80, 48), 1)
    keys("esc")
    t.app.no_window(PINNED)
    pinned(t, checks(100, 80), "small.png")
    for _ in range(25):
        keys("+", pause=0.02)
    large = pin_place(t)
    near("five times", (large[2] - large[0], large[3] - large[1]), (500, 400), 1)
    keys("esc")
    t.app.no_window(PINNED)
    pinned(t, checks(800, 240), "wide.png")
    for _ in range(15):
        keys("+", pause=0.02)
    large = pin_place(t)
    near("as wide as the screen", (large[2] - large[0],), (monitor()[0],), 1)


@seen("the wheel on a pin", "Wheel resizes by 10% at the pointer", "Ctrl and wheel changes how solid it is by 10%, from 20 to 100%")
def _(t):
    window = pinned(t, checks())
    left, top, right, bottom = window.area
    x, y = left + 100, top + 60
    move(x, y)
    wheel(2)
    found = pin_place(t)
    near("the size", (found[2] - found[0], found[3] - found[1]), (484, 290))
    near("what was under the pointer is still there", ((x - found[0]) / 484, (y - found[1]) / 290), (0.25, 0.25), 0.01)
    wheel(-2)
    near("back again", pin_place(t), (left, top, right, bottom), 1)
    away()
    area = (left + 60, top + 60, right - 60, bottom - 60)
    whole, behind = pixels(shot(area)), pattern(area)

    def strength():
        away()
        return float(((pixels(shot(area)) - behind) * (whole - behind)).sum() / ((whole - behind) ** 2).sum())

    for turns, wanted in ((-3, 0.7), (-20, 0.2), (1, 0.3), (20, 1.0)):
        move(x, y)
        key_down("ctrl")
        wheel(turns)
        key_up("ctrl")
        time.sleep(0.1)
        near(f"how solid after {turns}", (strength(),), (wanted,), 0.03)
    near("the size is as before", pin_place(t), (left, top, right, bottom), 1)


@seen("the keys of a pin", "Esc closes it (UI/PinnedCaptureWindow.cs", "Ctrl+C copies it", "0 sets the real size", "+ and − resize it", "Arrow keys move it 1, with Shift 10")
def _(t):
    left, top, right, bottom = pinned(t, checks()).area
    keys("right", "right", "down")
    same("after arrows", pin_place(t), (left + 2, top + 1, right + 2, bottom + 1))
    keys("shift+left", "shift+up")
    same("with Shift", pin_place(t), (left - 8, top - 9, right - 8, bottom - 9))
    keys("+", "+")
    found = pin_place(t)
    near("larger", (found[2] - found[0], found[3] - found[1]), (484, 290))
    keys("-", "-", "-")
    found = pin_place(t)
    near("smaller", (found[2] - found[0], found[3] - found[1]), (364, 218))
    keys("0")
    near("its real size, in the same middle", pin_place(t), (left - 8, top - 9, right - 8, bottom - 9), 1)
    keys("ctrl+c")
    true("copied", is_like(wait("a copied picture", copied_picture), checks(), by=0))
    keys("esc")
    t.app.no_window(PINNED)


@seen("the close button of a pin", "Close button shows when the mouse is over it, not on very small pins")
def _(t):
    window = pinned(t, checks())
    right, top = window.area[2], window.area[1]
    corner = (right - 40, top + 8, right - 8, top + 40)
    away()
    plain = shot(corner)
    move(*window.middle)
    time.sleep(0.3)
    true("it is there when pointed at", differs(shot(corner), plain) > 0.5)
    away()
    same("and gone again", differs(shot(corner), plain), 0.0)
    click(right - 24, top + 24)
    t.app.no_window(PINNED)
    window = pinned(t, checks(70, 60), "tiny.png")
    away()
    plain = shot(window.area)
    move(window.area[0] + 20, window.area[1] + 40)
    time.sleep(0.3)
    same("none on a small one", differs(shot(window.area), plain), 0.0)


def pin_menu(t, name, window=None):
    window = window or t.app.window(PINNED)
    x, y = window.middle
    click(x, y, "right")
    t.app.choose(name)


@seen("the menu of a pin", "Right click: Copy", "Right click: Actual size", "Right click: Opacity 100, 75, 50 or 25%", "Right click: Close (", "Right click: Close all pinned captures")
def _(t):
    window = pinned(t, checks())
    home = window.area
    pin_menu(t, "Copy")
    true("copied", is_like(wait("a copied picture", copied_picture), checks(), by=0))
    move(*window.middle)
    wheel(3)
    true("larger", pin_place(t)[2] - pin_place(t)[0] > 500)
    pin_menu(t, "Actual size")
    near("its real size", pin_place(t), home, 1)
    away()
    area = (home[0] + 60, home[1] + 60, home[2] - 60, home[3] - 60)
    whole, behind = pixels(shot(area)), pattern(area)
    for percent in (75, 50, 25, 100):
        pin_menu(t, "Opacity")
        wait(f"{percent}%", lambda: next((part for part in t.app.parts() if part.kind == "menu item" and part.is_shown and part.name == f"{percent}%"), None)).click()
        away()
        found = float(((pixels(shot(area)) - behind) * (whole - behind)).sum() / ((whole - behind) ** 2).sum())
        near(f"how solid it is at {percent}%", (found,), (percent / 100,), 0.02)
    # A second one, beside it.
    click(*window.middle)
    keys(*["shift+up"] * 26, pause=0.02)
    second = pinned(t, checks(300, 200), "second.png")
    same("pins", len(t.app.windows(PINNED)), 2)
    pin_menu(t, "Close", second)
    wait("one is left", lambda: len(t.app.windows(PINNED)) == 1)
    pinned(t, checks(300, 200), "second.png")
    wait("two again", lambda: len(t.app.windows(PINNED)) == 2)
    pin_menu(t, "Close all pinned captures")
    t.app.no_window(PINNED)


@seen("editing a pin", "Right click: Edit, opens the editor and closes the pin", "Editing a pin whose file is gone edits the shown picture", "Editing such a pin never writes over its file, unless it is in the history")
def _(t):
    pinned(t, checks())
    file, before = MADE / "pin.png", (MADE / "pin.png").read_bytes()
    pin_menu(t, "Edit")
    editor = t.app.window(EDITOR)
    t.app.no_window(PINNED)
    t.app.press("Black out", window=EDITOR)
    x, y = editor.middle
    drag(x - 40, y - 30, x + 40, y + 30)
    keys("ctrl+s")
    new = opened(t.file(seconds=10))
    same("the size of the new one", new.size, (400, 240))
    same("it was changed", new.convert("RGB").getpixel((200, 120)), (0, 0, 0))
    same("the file that was pinned", file.read_bytes(), before)
    t.app.calm()
    # A capture whose file is deleted while it is pinned.
    window = shoot(t)
    capture = t.file(count=2)
    press(t, "Pin on top")
    pin = t.app.window(PINNED)
    capture.unlink()
    time.sleep(0.2)
    pin_menu(t, "Edit", pin)
    t.app.window(EDITOR)
    keys("ctrl+c")
    same("what the editor has", place_of(wait("a copied picture", lambda: copied_picture() if (copied_picture() or Image.new("RGB", (1, 1))).size == (WIDE, HIGH) else None)), FREE)


@seen("the shortcut that pins the last capture", "A shortcut pins the last capture", settings={"ToolHotkeys": {"_pinLast": [7, 0x50]}})
def _(t):
    shoot(t, (500, 300, 700, 420))
    shoot(t)
    t.file(count=2)
    time.sleep(0.5)
    t.app.calm()
    keys("ctrl+alt+shift+p")
    pin = t.app.window(PINNED)
    away()
    shows(pin, FREE)


@seen("nothing to pin", "With no capture yet it says \"Nothing to pin yet\" and offers to take one", "A message with an action button stays at least 10 seconds",
      "A message can have one action button; it closes the message and then runs", settings={"ToastDurationSeconds": 2}, fresh=True)
def _(t):
    away()
    t.app.run("pin")
    message = wait("a message", lambda: next(iter(cards(t)), None))
    began = time.time()
    t.app.message("Nothing to pin yet")
    lived = life(message, began, 14)
    true(f"it stayed {lived:.1f} seconds", 9.3 < lived < 11.5)
    t.app.run("pin")
    message = wait("a message", lambda: next(iter(cards(t)), None))
    press(t, "Start Region Capture")
    wait("the capture screen", t.app.overlay)
    gone(message, 2)
    drag(*FREE)
    t.app.no_overlay()
    same("and a capture", place_of(t.picture()), FREE)


@seen("a file that is no picture", "A picture that can't be opened says \"Pin failed\"", errors=True)
def _(t):
    MADE.mkdir(parents=True, exist_ok=True)
    (MADE / "broken.png").write_bytes(b"\x89PNG\r\n\x1a\nno picture")
    t.app.run("pin", str(MADE / "broken.png"))
    t.app.message("Pin failed")
    same("pins", t.app.windows(PINNED), [])


# The recent captures

class Recent:
    """Its places. It says nothing to screen readers, so they come from its design."""

    def __init__(self, t):
        self.window = t.app.window(RECENT, 10)
        time.sleep(0.6)
        self.left, self.top = win32gui.ClientToScreen(self.window.handle, (0, 0))
        _, _, self.wide, self.high = win32gui.GetClientRect(self.window.handle)

    def at(self, x, y):
        return self.left + (x if x >= 0 else self.wide + x), self.top + (y if y >= 0 else self.high + y)

    def row(self, n):
        return self.at(150, 52 + 62 * n + 30)

    def copy(self, n):
        return self.at(-12 - 8 - 48, 52 + 62 * n + 30)

    def more(self, n):
        return self.at(-12 - 8 - 16, 52 + 62 * n + 30)

    @property
    def status(self):
        return shot((*self.at(12, -36), *self.at(-170, -4)))


def recent(t, rows=None, **settings):
    if rows is not None:
        fill_history(t, rows, **settings)
    t.app.run("recent")
    return Recent(t)


def files_after(*presses):
    copy()
    keys(*presses)
    return [Path(one).name for one in wait("copied files", copied_files)]


@seen("the window with recent captures", "It is 400 x 640, at least 340 x 320, at most 520 wide", "It stays on top and is not in the taskbar", "Escape closes it (UI/RecentCapturesWindow.cs",
      "Minimizing hides it")
def _(t):
    window = recent(t, [(file, 0) for file in many(3)]).window
    near("its size", window.size, (400, 640), 16)
    look = win32gui.GetWindowLong(window.handle, win32con.GWL_EXSTYLE)
    true(f"on top: {look:x}", look & win32con.WS_EX_TOPMOST)
    # A window that belongs to another one has no button either.
    owner = win32gui.GetWindow(window.handle, win32con.GW_OWNER)
    true(f"no button in the taskbar: {look:x}, {owner}", (look & win32con.WS_EX_TOOLWINDOW or owner) and not look & win32con.WS_EX_APPWINDOW)
    for asked, wanted in (((100, 100), (340, 320)), ((900, 700), (520, 700))):
        win32gui.SetWindowPos(window.handle, 0, 900, 60, *asked, win32con.SWP_NOZORDER | win32con.SWP_NOACTIVATE)
        near(f"its size after {asked}", t.app.window(RECENT).size, wanted, 16)
    click(*Recent(t).row(0))
    keys("esc")
    t.app.no_window(RECENT)
    win32gui.PostMessage(recent(t).window.handle, win32con.WM_SYSCOMMAND, win32con.SC_MINIMIZE, 0)
    t.app.no_window(RECENT)


@seen("the shortcut for recent captures", "Its shortcut opens it, and closes it again", "It does not open while a capture is running", settings={"ToolHotkeys": {"_recent": [7, 0x52]}})
def _(t):
    keys("ctrl+alt+shift+r")
    t.app.window(RECENT)
    keys("ctrl+alt+shift+r")
    t.app.no_window(RECENT)
    t.app.capture()
    keys("ctrl+alt+shift+r")
    time.sleep(1)
    same("during a capture", t.app.windows(RECENT), [])
    keys("esc")
    t.app.no_overlay()


@seen("the newest 24", "It shows the newest 24 captures", "Ctrl+C copies (")
def _(t):
    files = many(30)
    shown = recent(t, [(file, 0) for file in files])
    click(*shown.row(0))
    same("the first", files_after("ctrl+c"), [files[0].name])
    true("its picture too", is_like(copied_picture(), opened(files[0]), by=0))
    same("the last", files_after("end", "ctrl+c"), [files[23].name])
    same("not further than that", files_after("down", "down", "ctrl+c"), [files[23].name])
    same("and up again", files_after("home", "down", "ctrl+c"), [files[1].name])


@seen("what a row can do", "Double-click or Enter edits the capture", "The Delete key deletes, after asking", "The list updates by itself when history changes")
def _(t):
    files = many(4)
    shown = recent(t, [(file, 0) for file in files])
    click(*shown.row(1), times=2)
    t.app.window(EDITOR)
    keys("ctrl+c")
    wait("the editor has the right one", lambda: (copied_picture() or Image.new("RGB", (1, 1))).convert("RGB").getpixel((0, 0)) == (8, 90, 160))
    keys("alt+f4")
    t.app.no_window(EDITOR)
    click(*shown.row(2))
    keys("enter")
    t.app.window(EDITOR)
    keys("ctrl+c")
    wait("the editor has the other one", lambda: (copied_picture() or Image.new("RGB", (1, 1))).convert("RGB").getpixel((0, 0)) == (16, 90, 160))
    keys("alt+f4")
    t.app.no_window(EDITOR)
    # Delete, once with no and once with yes.
    click(*shown.row(0))
    keys("delete")
    wait("the question", lambda: "Delete capture?" in t.app.text())
    keys("esc")
    wait("no question", lambda: "Delete capture?" not in t.app.text())
    true("the file is still there", files[0].exists())
    click(*shown.row(0))
    keys("delete")
    wait("the question", lambda: "Delete capture?" in t.app.text())
    t.app.press("Delete", kind="button")
    wait("the file is gone", lambda: not files[0].exists())
    wait("and its row in the history", lambda: len(t.app.history()) == 3)
    time.sleep(0.5)
    click(*shown.row(0))
    same("the next one is the first now", files_after("ctrl+c"), [files[1].name])
    # A new capture comes in at the top.
    t.app.run("fullscreen")
    new = t.file()
    wait("it is in the history", lambda: len(t.app.history()) == 4)
    time.sleep(0.7)
    click(*shown.row(0))
    same("the first is the new one", files_after("ctrl+c"), [new.name])


def recent_menu(t, at, button="left"):
    click(*at, button)
    names = [part.name.split("\t")[0] for part in wait("a menu", t.app.rows)]
    return names


@seen("the menu of a row", "Menu (right-click or ...): Edit, Pin on top, Copy, Copy file path, Show in folder, Open in default app, Open in AI, Delete",
      "Pin on top and Open in AI are not there for recordings", "Recordings are copied as a file")
def _(t):
    warm_explorer(t, MADE)
    files = many(1)
    video = made_video("clip.mp4", 1)
    shown = recent(t, [(files[0], 0), (video, 3)])
    all_ = ["Edit", "Pin on top", "Copy", "Copy file path", "Show in folder", "Open in default app", "Open in", "Delete"]
    same("behind the button", recent_menu(t, shown.more(0)), all_)
    keys("esc")
    same("with the right button", recent_menu(t, shown.row(0), "right"), all_)
    t.app.choose("Copy file path")
    wait("the path", lambda: copied_text() == str(files[0]))
    recent_menu(t, shown.more(0))
    t.app.choose("Show in folder")
    shown_in_folder(t, files[0])
    for _, _, window in shell_folders():
        window.Quit()
    recent_menu(t, shown.more(0))
    t.app.choose("Pin on top")
    same("the pin", t.app.window(PINNED).size, (200, 120))
    same("of a recording", recent_menu(t, shown.more(1)), [name for name in all_ if name not in ("Pin on top", "Open in")])
    copy()
    t.app.choose("Copy")
    same("the copied recording", [Path(one).name for one in wait("a file", copied_files)], ["clip.mp4"])
    true(f"no picture: {clipboard_kinds()}", win32con.CF_DIB not in clipboard_kinds())


@seen("dragging a row out", "Rows can be dragged into other apps", "It is always a copy, so the file stays")
def _(t):
    files = many(3)
    shown = recent(t, [(file, 0) for file in files])
    with DropWindow() as drop:
        drag_to(drop, *shown.row(1))
        same("what may be done with it: only copying", drop.offered, 1)
        mouse_up()
        wait("the drop", lambda: drop.dropped == 1)
        same("the file", [Path(name).name for name in drop.files], [files[1].name])
    true("the file stays", files[1].exists())


@seen("a row whose file is gone", "A capture whose file is gone shows an error")
def _(t):
    files = many(3)
    shown = recent(t, [(file, 0) for file in files])
    files[1].unlink()
    before = shown.status
    click(*shown.copy(1))
    away()
    time.sleep(0.5)
    true("it says something else at the bottom", differs(shown.status, before) > 0.005)
    same("the clipboard", clipboard_kinds(), [])
    click(*shown.row(1))
    keys("enter")
    time.sleep(1)
    same("editors", t.app.windows(EDITOR), [])


@seen("the buttons of the window with recent captures", "A button starts a new capture", "A menu next to it has Screenshot and Record", "A button opens the capture folder, and makes it if missing", "A button opens Settings", "A link opens the full history")
def _(t):
    shown = recent(t, [(file, 0) for file in many(2)])
    same("there is no folder yet", CAPTURES.exists(), False)
    click(*shown.at(-12 - 32 - 4 - 16, 24))
    wait("Explorer with the folder", lambda: any(path.lower() == str(CAPTURES).lower() for path, _, _ in shell_folders()), 20, every=0.4)
    for _, _, window in shell_folders():
        window.Quit()
    click(*shown.at(-12 - 16, 24))
    t.app.window(SETTINGS, 12)
    win32gui.PostMessage(t.app.window(SETTINGS).handle, win32con.WM_CLOSE, 0, 0)
    t.app.no_window(SETTINGS)
    click(*shown.at(-60, -42 + 16))
    t.app.window(SETTINGS, 12)
    t.app.part("History category", window=SETTINGS, seconds=12)
    win32gui.PostMessage(t.app.window(SETTINGS).handle, win32con.WM_CLOSE, 0, 0)
    t.app.no_window(SETTINGS)
    t.app.press("Capture options", window=RECENT)
    same("the menu", [part.name.split("\t")[0] for part in wait("the menu", t.app.rows)], ["Screenshot", "Record"])
    keys("esc")
    time.sleep(0.3)
    t.app.press("New capture", window=RECENT)
    wait("the capture screen", t.app.overlay)
    drag(*FREE)
    t.app.no_overlay()
    same("and a capture", place_of(t.picture()), FREE)


@seen("recent captures after each capture", "It can show after every capture without taking the keyboard; off by default", "That only works while history is on", settings={"ShowRecentCapturesAfterCapture": True})
def _(t):
    shoot(t)
    t.app.window(RECENT)
    time.sleep(0.4)
    same("who has the keyboard", front(), t.page.window)
    again(t, ShowRecentCapturesAfterCapture=True, SaveHistory=False)
    shoot(t)
    t.file()
    time.sleep(1.2)
    same("without a history", t.app.windows(RECENT), [])


# Choosing the buttons

def previews_page(t):
    t.app.run("settings")
    window = t.app.window(SETTINGS, 12)
    # Higher, so that the buttons and the shelf below them fit in it. The preview is beside it.
    win32gui.SetWindowPos(window.handle, 0, 300, 20, 1100, 980, win32con.SWP_NOZORDER | win32con.SWP_NOACTIVATE)
    time.sleep(0.3)
    t.app.press("Previews", window=SETTINGS)
    # It is far down, and what is not in sight has no place.
    wait("the page for previews", lambda: any(part.name == "Reset layout" for part in t.app.parts(SETTINGS)), 10)
    return window


def reach(t, name):
    """The part, once it can be clicked."""
    left, top, right, bottom = t.app.window(SETTINGS).area
    for turn in range(36):
        part = t.app.find(name, window=SETTINGS)
        if part and top + 80 < part.middle[1] < bottom - 30:
            return part
        move((left + right) // 2 + 60, (top + bottom) // 2)
        # Down to the end first, and then up again.
        wheel(2 if turn >= 12 or part and part.middle[1] <= top + 80 else -2)
        time.sleep(0.35)
    raise Fail(f"{name} cannot be reached; there are {[part.name for part in t.app.parts(SETTINGS) if name.split()[0] in part.name]}")


def take(t, name):
    reach(t, name).click()
    time.sleep(0.4)


def buttons_are(t, **wanted):
    try:
        wait("the setting", lambda: all(buttons_now(t)[key] == value for key, value in wanted.items()))
    except Fail:
        raise Fail(f"the buttons are {({key: buttons_now(t)[key] for key in wanted})}, not {wanted}") from None
    # It is saved before the page shows it.
    time.sleep(0.4)


def spots(t):
    return [part.name for part in t.app.parts(SETTINGS) if part.name.endswith(" spot")]


OFF_USUALLY = ("Copy", "Office export", "Delete", "Edit", "Upload", "Show in folder", "Copy text", "Print", "Make smaller", "Copy file path", "Save as PDF")


@seen("buttons are moved in the settings", "A picture of the preview shows every button in its spot", "A click picks a button up, and a click on a spot puts it there", "Free spots only show while a button is being moved",
      "A changed button layout applies at once to open previews", "The shelf lists every button that is off", "A reset button brings back the standard layout")
def _(t):
    window = shoot(t)
    press(t, "Keep open")
    previews_page(t)
    reach(t, "Save button")
    places = {name: t.app.part(f"{name} button", window=SETTINGS).middle for name in ("Close", "Keep open", "Save", "AI redirect", "Share", "Pin on top")}
    true(f"left to right and top to bottom: {places}", places["Keep open"][0] < places["Pin on top"][0] < places["Close"][0] and places["AI redirect"][0] < places["Share"][0] < places["Save"][0]
         and places["Close"][1] < places["Save"][1])
    names = [part.name for part in t.app.parts(SETTINGS)]
    same("what is on the shelf", [name for name in OFF_USUALLY + tuple(places) if f"{name}, not on the preview" in names], list(OFF_USUALLY))
    same("free spots", spots(t), [])
    take(t, "Save button")
    true(f"free spots now: {spots(t)}", "top inner-left spot" in spots(t) and "bottom center spot" in spots(t))
    take(t, "top inner-left spot")
    buttons_are(t, SaveSlot=1, ShowSave=True)
    same("free spots after it", spots(t), [])
    is_at(t.app.part("Save preview", window="OddSnap"), window, 1)
    take(t, "Reset layout")
    question = t.app.find("Reset", kind="button")
    if question and question.name == "Reset":
        question.click()
    buttons_are(t, **BUTTONS_USUAL)
    is_at(t.app.part("Save preview", window="OddSnap"), window, 7)


@seen("buttons are dragged in the settings", "Buttons can be dragged to another spot; it starts after 2 px", "Dropping a button on another one makes them trade places", "Dropping a button on the shelf takes it off the preview")
def _(t):
    previews_page(t)
    reach(t, "Save button")
    place = lambda name: t.app.part(name, window=SETTINGS).middle
    save, close, share = place("Save button"), place("Close button"), place("Share button")
    drag(*save, *close, steps=20)
    buttons_are(t, SaveSlot=3, CloseSlot=7)
    # The free spot between the AI and the Share button.
    ai = place("AI redirect button")
    drag(*share, (ai[0] + share[0]) // 2, share[1], steps=20)
    buttons_are(t, ShareSlot=9)
    shelf = reach(t, "Copy, not on the preview")
    drag(*place("Share button"), *shelf.middle, steps=20)
    buttons_are(t, ShowShare=False)
    t.app.part("Share, not on the preview", window=SETTINGS)


@seen("from the shelf to a spot that is taken", "A button from the shelf that lands on a taken spot moves the other to a free spot")
def _(t):
    previews_page(t)
    take(t, "Copy, not on the preview")
    take(t, "Save button")
    # The first that is free is the inner one at the top left.
    buttons_are(t, ShowCopy=True, CopySlot=7, ShowSave=True, SaveSlot=1)


@seen("from the shelf when all spots are taken", "If there is no free spot, the other button is hidden", buttons=EXTRAS)
def _(t):
    previews_page(t)
    take(t, "Share, not on the preview")
    take(t, "Save button")
    buttons_are(t, ShowShare=True, ShareSlot=7, ShowSave=False)
    t.app.part("Save, not on the preview", window=SETTINGS)


@seen("broken buttons in the settings file", "Broken or doubled extra buttons in the settings file are dropped", buttons={"Extra": {"Print": 7, "Pdf": 99, "Nothing": 1, "Folder": 5, "CopyPath": 5, "Upload": 2}})
def _(t):
    shoot(t)
    t.file()
    t.app.part("Upload", window="OddSnap")
    found = has(t, "Save preview", "Upload", "Print", "Save as PDF", "Show in folder", "Copy file path")
    true(f"what is left: {found}", found[:2] == ["Save preview", "Upload"] and len(found) == 3 and found[2] in ("Show in folder", "Copy file path"))


# PDF

class Pdf:
    """As much of one as OddSnap writes."""

    def __init__(self, file):
        data = Path(file).read_bytes()
        true("it is a whole PDF", data.startswith(b"%PDF-") and b"%%EOF" in data[-32:])
        self.pages = [(float(w), float(h)) for w, h in re.findall(rb"/MediaBox \[0 0 ([\d.]+) ([\d.]+)\]", data)]
        self.pictures, drawn, letters = [], [], {}
        for found in re.finditer(rb"/Length (\d+) >>\s*stream\r?\n", data):
            about = data[data.rfind(b" obj", 0, found.start()):found.start()]
            content = data[found.end():found.end() + int(found[1])]
            if b"/Subtype /Image" in about:
                w, h = (int(re.search(rb"/" + name + rb" (\d+)", about)[1]) for name in (b"Width", b"Height"))
                self.pictures.append(self.picture(w, h, content))
                continue
            text = zlib.decompress(content) if b"/FlateDecode" in about else content
            letters.update({int(code, 16): bytes.fromhex(letter.decode()).decode("utf-16-be") for code, letter in re.findall(rb"<([0-9A-Fa-f]{2})> <([0-9A-Fa-f]{4,8})>", text)})
            drawn += re.findall(rb"<([0-9A-Fa-f]+)> Tj", text)
        self.text = "".join(letters.get(code, " ") for one in drawn for code in bytes.fromhex(one.decode()))

    @staticmethod
    def picture(w, h, packed):
        """Its rows are packed as those of a PNG."""
        part = lambda kind, content: struct.pack(">I", len(content)) + kind + content + struct.pack(">I", zlib.crc32(kind + content))
        file = b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + part(b"IDAT", packed) + part(b"IEND", b"")
        return opened(io.BytesIO(file))


@seen("a PDF from the preview", "From the preview the PDF goes next to the picture without asking", "A PDF from the preview never replaces a file; it gets a free name", "The PDF page is as large as the picture on a 100% screen",
      "No quality is lost in the PDF", "A finished PDF says \"Saved\"", "Save as PDF puts a PDF next to the picture without asking", "An existing PDF is not overwritten; the new one gets a number",
      "Extra buttons use the full-size file, not the reduced preview", buttons=EXTRAS)
def _(t):
    area = (300, 300, 1100, 700)
    shoot(t, area)
    file = t.file("png")
    press(t, "Save as PDF")
    same("the message", t.app.message("Saved", 20), "shot.pdf")
    pdf = Pdf(file.with_suffix(".pdf"))
    same("the page", pdf.pages, [(600.0, 300.0)])
    same("the picture in it", place_of(pdf.pictures[0]), area)
    first = file.with_suffix(".pdf").read_bytes()
    file.unlink()
    shoot(t)
    t.file("png")
    press(t, "Save as PDF")
    same("the message for the second", t.app.message("Saved", 20), "shot (2).pdf")
    same("the first", file.with_suffix(".pdf").read_bytes(), first)
    same("the second", place_of(Pdf(file.with_name("shot (2).pdf")).pictures[0]), FREE)


@seen("a PDF of a capture that is no file", "Save as PDF for an unsaved picture uses the normal folder and file name", settings={"SaveToFile": False, "SaveHistory": False}, buttons=EXTRAS)
def _(t):
    shoot(t)
    press(t, "Save as PDF")
    same("the message", t.app.message("Saved", 20), "shot.pdf")
    same("what is in it", place_of(Pdf(CAPTURES / "shot.pdf").pictures[0]), FREE)


@seen("text in a PDF", "Text in the picture can be searched and copied in the PDF", "Copy text reads the text in the full-size picture", buttons=EXTRAS)
def _(t):
    notes = Page("notes")
    try:
        notes.to_front()
        left, top = win32gui.ClientToScreen(notes.window, (0, 0))
        click(left + 300, top + 200)
        write("Invoice 2048 for the harbour\nTotal amount 731 euros")
        wait("the text", lambda: "731 euros" in notes.text())
        t.app.capture()
        drag(left, top, left + 420, top + 90)
        t.app.no_overlay()
    finally:
        notes.close()
    file = t.file("png")
    press(t, "Save as PDF")
    t.app.message("Saved", 30)
    text = Pdf(file.with_suffix(".pdf")).text
    true(f"the words are in {text!r}", all(word in text for word in ("Invoice", "2048", "harbour", "Total", "731")))
    copy()
    # The message took the place of the preview, and the page has no words. So the capture is taken again, from a pin.
    t.app.calm()
    same_one = pinned(t, opened(file), "words.png")
    away()
    shoot(t, same_one.area)
    press(t, "Copy text")
    text = wait("copied text", copied_text, 30)
    true(f"the words are in {text!r}", all(word in text for word in ("Invoice", "2048", "harbour", "Total", "731")))


def editor_button(t, name):
    if not t.app.find(name, window=EDITOR):
        t.app.press("More tools", window=EDITOR)
    t.app.press(name)


@seen("a PDF from the editor", "Save as PDF asks where, with the capture's name and folder", "Pictures over 200 inches long become several pages", "See-through parts are white in the PDF")
def _(t):
    picture = Image.new("RGBA", (120, 19400), (200, 40, 40, 255))
    picture.paste((0, 0, 0, 0), (0, 0, 60, 100))
    picture.paste((20, 90, 200, 255), (0, 19250, 120, 19400))
    file = made("tall one.png", picture)
    file.with_suffix(".pdf").unlink(missing_ok=True)
    fill_history(t, [(file, 0)])
    t.app.run("open", str(file))
    t.app.window(EDITOR, 12)
    time.sleep(0.5)
    editor_button(t, "Save as PDF")
    dialog()
    # Windows can put another one in its place while it opens.
    question = wait("the window has a name for the file", lambda: (now := dialog()) and name_in(now) and now, 20)
    true(f"the name {name_in(question)!r}", name_in(question).lower() in ("tall one.pdf", "tall one"))
    # With the folder of the capture, so Enter alone is enough.
    keys("enter")
    wait("the PDF beside the capture", file.with_suffix(".pdf").exists, 90)
    t.app.message("Saved", 20)
    pdf = Pdf(file.with_suffix(".pdf"))
    same("the pages", pdf.pages, [(90.0, 14400.0), (90.0, 150.0)])
    same("the pictures", [one.size for one in pdf.pictures], [(120, 19200), (120, 200)])
    same("the see-through part and the one beside it", (pdf.pictures[0].getpixel((20, 50)), pdf.pictures[0].getpixel((90, 50))), ((255, 255, 255), (200, 40, 40)))
    same("the end", (pdf.pictures[1].getpixel((5, 40)), pdf.pictures[1].getpixel((5, 199))), ((200, 40, 40), (20, 90, 200)))


# Printing

TO_PDF = "Microsoft Print to PDF"


class Printer:
    """The printer that writes PDF, and the print window that programs know. Newer Windows has another one."""
    KEY = r"Software\Microsoft\Print\UnifiedPrintDialog"

    def __enter__(self):
        if TO_PDF not in [one[2] for one in win32print.EnumPrinters(2)]:
            raise Fail(f"this machine has no {TO_PDF}")
        try:
            self.before = win32print.GetDefaultPrinter()
        except Exception:
            self.before = None
        win32print.SetDefaultPrinter(TO_PDF)
        with winreg.CreateKey(winreg.HKEY_CURRENT_USER, self.KEY) as key:
            winreg.SetValueEx(key, "PreferLegacyPrintDialog", 0, winreg.REG_DWORD, 1)
        return self

    def __exit__(self, *_):
        if self.before:
            win32print.SetDefaultPrinter(self.before)

    def prints(self, name):
        """Answers the print window, and gives the sheets as pictures, 96 dots to the inch."""
        file = MADE / f"{name}.pdf"
        MADE.mkdir(parents=True, exist_ok=True)
        file.unlink(missing_ok=True)
        dialog("Print", 15)
        keys("enter")
        answer_name(file, "Save Print Output As")
        size = lambda: file.stat().st_size if file.exists() else 0
        wait("the printed file", lambda: size() > 0 and (time.sleep(1) or size()) == size(), 40)
        return sheets_of(file)


SHOW_PDF = r"""
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$all = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 }
$gives = ($all | Where-Object { $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
$does = @($all | Where-Object { $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncAction' })[0]
function Get-Result($what, $type) { $task = $gives.MakeGenericMethod($type).Invoke($null, @($what)); [void]$task.Wait(); $task.Result }
[void][Windows.Storage.StorageFile, Windows.Storage, ContentType = WindowsRuntime]
[void][Windows.Data.Pdf.PdfDocument, Windows.Data.Pdf, ContentType = WindowsRuntime]
[void][Windows.Storage.Streams.InMemoryRandomAccessStream, Windows.Storage.Streams, ContentType = WindowsRuntime]
$file = Get-Result ([Windows.Storage.StorageFile]::GetFileFromPathAsync($env:PDF)) ([Windows.Storage.StorageFile])
$pdf = Get-Result ([Windows.Data.Pdf.PdfDocument]::LoadFromFileAsync($file)) ([Windows.Data.Pdf.PdfDocument])
for ($i = 0; $i -lt $pdf.PageCount; $i++) {
    $stream = New-Object Windows.Storage.Streams.InMemoryRandomAccessStream
    [void]$does.Invoke($null, @($pdf.GetPage($i).RenderToStreamAsync($stream))).Wait()
    $from = [System.IO.WindowsRuntimeStreamExtensions]::AsStreamForRead($stream.GetInputStreamAt(0))
    $to = [System.IO.File]::Create("$env:PDF.$i.png")
    $from.CopyTo($to)
    $to.Close()
}
"""


def sheets_of(file):
    for old in file.parent.glob(f"{file.name}.*.png"):
        old.unlink()
    done = subprocess.run(["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", SHOW_PDF], env=os.environ | {"PDF": str(file)}, capture_output=True, text=True, timeout=60)
    found = sorted(file.parent.glob(f"{file.name}.*.png"), key=lambda one: int(one.name.split(".")[-2]))
    if done.returncode or not found:
        raise Fail(f"the printed file cannot be shown: {done.stderr[-600:]}")
    return [opened(one).convert("RGB") for one in found]


def ink(sheet):
    """Where something is on the paper: left, top, right, bottom."""
    is_ink = (pixels(sheet) < 245).any(axis=-1)
    rows, columns = numpy.flatnonzero(is_ink.any(axis=1)), numpy.flatnonzero(is_ink.any(axis=0))
    true("something is printed", len(rows) and len(columns))
    return int(columns[0]), int(rows[0]), int(columns[-1]) + 1, int(rows[-1]) + 1


@seen("printing from the preview", "A wide preview or pin prints sideways", "Printing shows the print window of Windows", "Print prints the full-size picture", "Print prints at real size (96 to the inch), smaller when needed, never larger",
      "Paper has margins of 0.4 inch", "Pictures are fitted on the page and never enlarged", buttons=EXTRAS)
def _(t):
    with Printer() as printer:
        for area, name in ((FREE, "small"), ((100, 100, 1700, 500), "large")):
            shoot(t, area)
            press(t, "Print")
            sheets = printer.prints(name)
            same("sheets", len(sheets), 1)
            w, h = sheets[0].size
            true(f"the sheet lies on its side: {w} x {h}", w > h)
            left, top, right, bottom = ink(sheets[0])
            wide = min(area[2] - area[0], w - 76.8)
            near(f"the size of the {name} one", (right - left, bottom - top), (wide, wide * (area[3] - area[1]) / (area[2] - area[0])), 4)
            near("in the middle, below the margin", ((left + right) / 2, top), (w / 2, 38.4), 4)
            t.app.calm()


@seen("printing a pin", "A very long preview or pin goes on several sheets", "Right click: Print")
def _(t):
    # Bands, so that every sheet shows which rows it has.
    picture = Image.new("RGB", (300, 3600))
    for n in range(36):
        picture.paste((n * 7, 60, 220 - n * 6), (0, n * 100, 300, n * 100 + 100))
    pinned(t, picture, "long.png")
    with Printer() as printer:
        pin_menu(t, "Print")
        sheets = printer.prints("long")
    w, h = sheets[0].size
    true(f"the paper stands: {w} x {h}", h > w)
    rows = h - 76.8
    same("sheets", len(sheets), int(-(-3600 // rows)))
    for n, sheet in enumerate(sheets):
        left, top, right, bottom = ink(sheet)
        near(f"sheet {n}", (right - left, top, bottom - top), (300, 38.4, min(rows, 3600 - n * rows)), 4)
        middle = min(rows, 3600 - n * rows) / 2
        band = int((n * rows + middle) // 100)
        near(f"what is in the middle of sheet {n}", sheet.getpixel(((left + right) // 2, int(top + middle))), (band * 7, 60, 220 - band * 6), 9)


@seen("the print window of the editor", "Print opens the Windows print window in front of the editor")
def _(t):
    file = made("to print.png", checks())
    t.app.run("open", str(file))
    editor = t.app.window(EDITOR)
    time.sleep(0.4)
    with Printer():
        keys("ctrl+p")
        window = dialog("Print", 15)
        same("whose window it is", win32gui.GetWindow(window.handle, win32con.GW_OWNER), editor.handle)
        same("it has the keyboard", front(), window.handle)
        keys("esc")
    time.sleep(0.5)
    same("messages after Esc", t.app.messages(), [])
    true("the editor is still there", t.app.windows(EDITOR))


# Making smaller

SMALLER = "Make smaller"


def make_smaller(t, content):
    """Captures, puts something else in that file, and asks for a smaller one. The preview only knows the file."""
    ending = "mp4" if isinstance(content, Path) else "png"
    window = record(t, ending, FREE) if ending == "mp4" else shoot(t)
    file = whole_file(t, ending, seconds=20)
    time.sleep(0.4)
    if isinstance(content, Path):
        shutil.copyfile(content, file)
    else:
        file.write_bytes(content)
    press(t, "Make smaller")
    gone(window, 4)
    t.app.window(SMALLER, 10)
    t.app.part("Megabytes", window=SMALLER)
    return file


def limit(t, text):
    t.app.part("Megabytes", window=SMALLER, kind="edit").click()
    keys("ctrl+a", "delete")
    write(text)
    time.sleep(0.4)


def png(picture, level=6):
    to = io.BytesIO()
    picture.save(to, "PNG", compress_level=level)
    return to.getvalue()


@seen("limits for a smaller file", "Own limit in MB, at least 0.01 and under the size now", "Starts with the largest button up to 10 MB, or half the size", "Make smaller asks for a size and closes the preview",
      "It asks how large the file may be and saves a smaller copy", buttons=EXTRAS)
def _(t):
    content = png(noise(2300, 1800), 0)
    file = make_smaller(t, content)
    parts = [part.name for part in t.app.parts(SMALLER)]
    true(f"it says the size: {parts}", any("12.4 MB now" in name for name in parts))
    same("the buttons", [part.name for part in t.app.parts(SMALLER) if part.kind == "button" and re.fullmatch(r"\d+ MB", part.name)], ["1 MB", "5 MB", "10 MB"])
    same("the limit", t.app.part("Megabytes", window=SMALLER, kind="edit").value, "10")
    for text, is_off in (("0.009", True), ("0.01", False), ("12.5", True), ("12.3", False), ("", True), ("many", True), ("-5", True)):
        limit(t, text)
        same(f"no way to save with {text!r}", t.app.part("Save as new", window=SMALLER).has("disabled"), is_off)
    t.app.press("1 MB", window=SMALLER)
    same("after a button", t.app.part("Megabytes", window=SMALLER, kind="edit").value, "1")
    t.app.press("Save as new", window=SMALLER)
    t.app.no_window(SMALLER, 60)
    small = t.file("jpg")
    true(f"{small.name}: {small.stat().st_size} bytes", small.name == "shot-small.jpg" and small.stat().st_size <= 1_000_000)
    same("the old one", file.stat().st_size, len(content))
    # One that no button is for.
    t.app.calm()
    file.unlink()
    content = png(noise(400, 300), 0)
    make_smaller(t, content)
    near("half of it", (float(t.app.part("Megabytes", window=SMALLER, kind="edit").value),), (len(content) / 2_000_000,), 0.006)


@seen("a smaller PNG and a smaller JPEG", "\"Make smaller\" saves a copy that fits a limit", "A picture stays PNG when that fits", "Otherwise it becomes JPEG at quality 92, 85, 78, then 70", "Then it gets 20% smaller each time until it fits",
      "See-through parts turn white in the JPEG", "The copy is called name-small and never replaces a file", "The smaller picture goes in the history and shows a preview", "The new picture is put in history and shown as a preview", buttons=EXTRAS)
def _(t):
    # Not packed at all, so packing it is enough.
    picture = checks(640, 480)
    file = make_smaller(t, png(picture, 0))
    file.with_name("shot-small.png").write_bytes(b"mine")
    limit(t, "0.5")
    t.app.press("Save as new", window=SMALLER)
    t.app.no_window(SMALLER, 15)
    small = wait("the copy", lambda: next(iter(t.files("png")[2:]), None))
    same("its name", small.name, "shot-small (2).png")
    true("nothing is lost", is_like(opened(small), picture, by=0))
    same("the one with that name", file.with_name("shot-small.png").read_bytes(), b"mine")
    wait("it is in the history", lambda: any(row["file_path"] == str(small) for row in t.app.history()))
    t.app.preview()
    t.app.calm()
    shutil.rmtree(CAPTURES)
    # Dots of every color, without a part that is see-through.
    picture = noise(600, 400).convert("RGBA")
    picture.paste((0, 0, 0, 0), (0, 0, 200, 150))
    to = io.BytesIO()
    # Quality 70 is less than this in any case, whatever the program does with colors.
    picture.convert("RGB").save(to, "JPEG", quality=80, subsampling=0)
    whole = len(to.getvalue())
    for bytes_, is_whole in ((whole, True), (whole / 5, False)):
        make_smaller(t, png(picture))
        limit(t, f"{bytes_ / 1_000_000:.2f}")
        t.app.press("Save as new", window=SMALLER)
        t.app.no_window(SMALLER, 20)
        small = t.file("jpg")
        true(f"{small.stat().st_size} bytes for {bytes_:.0f}", small.stat().st_size <= bytes_ + 5000)
        w, h = opened(small).size
        steps = round(float(numpy.log(w / 600) / numpy.log(0.8)))
        near(f"smaller {steps} times", (w, h), (600 * 0.8 ** steps, 400 * 0.8 ** steps), 1)
        same("as many pixels as before", steps == 0, is_whole)
        true(f"quality {quality_of(small)}", any(abs(quality_of(small) - one) <= 1 for one in (92, 85, 78, 70)))
        corner = opened(small).convert("RGB").getpixel((w // 8, h // 8))
        true(f"the see-through part is {corner}", min(corner) > 235)
        t.app.calm()
        shutil.rmtree(CAPTURES)


def ffmpeg():
    return shutil.which("ffmpeg") or str(next((WORK / "ffmpeg").rglob("ffmpeg.exe")))


def made_video(name, seconds, size="320x180", bits="400k"):
    MADE.mkdir(parents=True, exist_ok=True)
    subprocess.run([ffmpeg(), "-y", "-v", "error", "-f", "lavfi", "-i", f"testsrc2=size={size}:rate=30:duration={seconds}", "-vf", "noise=alls=30:allf=t", "-c:v", "libx264", "-preset", "ultrafast",
                    "-b:v", bits, "-minrate", bits, "-maxrate", bits, "-bufsize", bits, "-pix_fmt", "yuv420p", str(MADE / name)], check=True, timeout=120)
    return MADE / name


@seen("a smaller recording", "A smaller recording is added to the history and says \"Recording saved\"", "A smaller recording is put in history and a message shows its size",
      "Closing the window stops the work", settings={"RecordingFormat": 1}, buttons=EXTRAS)
def _(t):
    content = made_video("large.mp4", 25, "1280x720", "3M")
    true(f"{content.stat().st_size} bytes", content.stat().st_size > 6_000_000)
    file = make_smaller(t, content)
    folder = set(file.parent.iterdir())
    t.app.press("5 MB", window=SMALLER)
    t.app.press("Save as new", window=SMALLER)
    wait("a percentage", lambda: re.search(r"Saving, \d+%", t.app.text(SMALLER)), 20, every=0)
    t.app.press("Cancel", window=SMALLER)
    t.app.no_window(SMALLER)
    time.sleep(3)
    same("new files after closing it", set(file.parent.iterdir()) - folder, set())
    same("it still writes", [one for one in subprocess.run(["tasklist", "/fi", "imagename eq ffmpeg.exe", "/fo", "csv", "/nh"], capture_output=True, text=True).stdout.splitlines() if "ffmpeg" in one], [])
    # And once to the end, from the history.
    fill_history(t, [(file, 3)], RecordingFormat=1, ToastButtons=EXTRAS)
    window = record(t, "mp4", FREE)
    new = wait("the new recording", lambda: next((one for one in t.files("mp4") if one != file), None), 20)
    time.sleep(0.4)
    shutil.copyfile(content, new)
    press(t, "Make smaller")
    gone(window, 4)
    t.app.press("5 MB", window=SMALLER, seconds=10)
    t.app.press("Save as new", window=SMALLER)
    said = t.app.message("Recording saved", 120)
    small = new.with_name(f"{new.stem}-small.mp4")
    true(f"{said!r} has the name and a size", small.name in said and re.search(r"[\d.]+ MB", said))
    true(f"{small.stat().st_size} bytes", 100_000 < small.stat().st_size <= 5_000_000)
    same("the old one", new.stat().st_size, content.stat().st_size)
    wait("it is in the history", lambda: any(row["file_path"] == str(small) for row in t.app.history()))


# Recordings

def whole_file(t, ending, count=1, seconds=8):
    """While a recording is finished there is another file beside it for a moment."""
    def newest():
        try:
            files = [file for file in t.files(ending) if not file.stem.endswith("_finished")]
            if len(files) < count:
                return None
            size = files[-1].stat().st_size
            time.sleep(0.3)
            return files[-1] if size and files[-1].stat().st_size == size else None
        except FileNotFoundError:
            return None

    return wait(f"{count} files *.{ending}", newest, seconds)


def record(t, ending, area, seconds=1.5):
    """Records this, and gives the window of its preview."""
    count = len(t.files(ending))
    keys("alt+shift+r")
    wait("the capture screen", t.app.overlay)
    time.sleep(0.3)
    drag(*area)
    t.app.part("Stop", seconds=12)
    time.sleep(seconds)
    keys("alt+shift+r")
    whole_file(t, ending, count + 1, 25)
    return of_picture(t)


@seen("a GIF was recorded", "A finished recording is copied as a file", "A finished recording shows its first picture with \"GIF recorded\" or \"Video recorded\"", "A preview with title text has a picture 200 to 340 wide and 80 to 200 high",
      "Videos go in a Videos folder inside it, GIFs do not", "A recording is copied as it is, and only its own type is offered", "Saving a recording onto itself does nothing",
      "Copy text, Print and Save as PDF are not there for recordings")
def _(t):
    everything = {"ShowShare": False, "ShowFloat": False, "Extra": {"Pdf": 1, "Folder": 2, "CopyText": 5, "Print": 6, "CopyPath": 8}}
    again(t, everything)
    window = record(t, "gif", FREE)
    file = t.file("gif")
    same("its folder", file.parent, CAPTURES)
    says(t, "GIF recorded")
    same("copied", [one.lower() for one in copied_files()], [str(file).lower()])
    picture = t.app.preview()
    near("the picture", (picture.right - picture.left, picture.bottom - picture.top), (320, 180), 2)
    kept = ["Save preview", "Show in folder", "Copy file path"]
    same("buttons", get(t, *kept, "Copy text", "Print", "Save as PDF", wanted=kept), kept)
    before = file.read_bytes()
    press(t, "Save preview")
    question = dialog()
    same("the types", types_in(question)[0], ["GIF"])
    other = MADE / "copy.gif"
    MADE.mkdir(parents=True, exist_ok=True)
    other.unlink(missing_ok=True)
    answer(other)
    t.app.message("Saved")
    same("the copy", other.read_bytes(), before)
    # Onto itself. The message took the place of the preview.
    window = record(t, "gif", FREE)
    file = t.files("gif")[-1]
    before = file.read_bytes()
    press(t, "Save preview")
    answer_name(file)
    dialog("Confirm")
    keys("alt+y")
    t.app.message("Saved")
    same("the recording", file.read_bytes(), before)
    true("there was a preview", window)


@seen("a video was recorded", "A finished recording shows its first picture with \"GIF recorded\" or \"Video recorded\"", "Videos go in a Videos folder inside it, GIFs do not", "Pin on top is not there for recordings",
      "A preview with title text has a picture 200 to 340 wide and 80 to 200 high", "On a recording the Edit button is for cutting it", "Width, height and shape are empty when the size is not known, as for recordings",
      settings={"RecordingFormat": 1, "FileNameTemplate": "clip {w}x{h} {aspect} end"}, buttons={"ShowEdit": True})
def _(t):
    # Tall and narrow.
    window = record(t, "mp4", (300, 200, 500, 700))
    file = t.file("mp4")
    same("where it is", str(file.relative_to(CAPTURES)), r"Videos\clip x  end.mp4")
    says(t, "Video recorded")
    picture = t.app.preview()
    near("the picture", (picture.right - picture.left, picture.bottom - picture.top), (200, 200), 2)
    # Sharing is not there on every Windows.
    wanted = [name for name in ("Save preview", "Share") if has(t, name)]
    same("buttons", get(t, "Pin on top", "Save preview", "Share", wanted=wanted), wanted)
    edit = t.app.find("Edit", "Cut", "Trim", "Edit recording", window="OddSnap")
    true("a button to cut it", edit)
    edit.click()
    t.app.window("Edit recording", 15)
    gone(window)


# Stickers

W, H = 400, 300
RED, GREEN = (200, 40, 40), (20, 160, 60)


def sticker_file(t, name="sticker.png", source=True, **settings):
    """Opens a sticker of which the left half was cut out, in red. The picture it came from is green."""
    cutout = Image.new("RGBA", (W, H), (*RED, 255))
    cutout.paste((0, 0, 0, 0), (W // 2, 0, W, H))
    folder = MADE if source else HISTORY / "stickers"
    folder.mkdir(parents=True, exist_ok=True)
    file = folder / name
    cutout.save(file, **({"lossless": True} if name.endswith("webp") else {}))
    t.app.stop()
    if source:
        kept = DATA / "drawings"
        kept.mkdir(parents=True, exist_ok=True)
        with zipfile.ZipFile(kept / f"{hashlib.sha256(file.read_bytes()).hexdigest().upper()}.sticker", "w") as whole:
            whole.writestr("source.png", png(Image.new("RGB", (W, H), GREEN)))
            whole.writestr("cutout.png", png(cutout))
            whole.writestr("mask", cutout.getchannel("A").tobytes())
            whole.writestr("drawing.json", json.dumps({"Outline": False, "Shadow": False, "SavedAs": str(file)}))
    fill_history(t, [(file, 2)], **settings)
    t.app.run("open", str(file))
    return file, Canvas(t)


class Canvas:
    """Where the sticker is in its editor."""

    def __init__(self, t):
        self.window = t.app.window(STICKER, 12)
        time.sleep(0.5)
        left, top = win32gui.ClientToScreen(self.window.handle, (0, 0))
        _, _, wide, high = win32gui.GetClientRect(self.window.handle)
        # The bar below is as far around its buttons at the top as at the bottom.
        below = 2 * (t.app.part("Save", window=STICKER).top - top) + 32 - high
        self.scale = min((wide - 48) / W, (below - 56 - 48) / H, 4)
        self.left, self.top = left + (wide - W * self.scale) / 2, top + 56 + (below - 56 - H * self.scale) / 2

    def at(self, x, y):
        return round(self.left + x * self.scale), round(self.top + y * self.scale)

    def dab(self, x, y, button="left"):
        click(*self.at(x, y), button)
        time.sleep(0.1)


def saved_sticker(t, file, press_="ctrl+s"):
    """Saves it over the old one, and gives what is in the file then."""
    before = file.read_bytes()
    keys(press_)
    t.app.no_window(STICKER, 10)
    wait("the file changes", lambda: file.read_bytes() != before)
    time.sleep(0.2)
    return numpy.asarray(opened(file).convert("RGBA")).astype(int)


def across(line):
    """How many of these pixels are there at all."""
    return int((line > 0).sum())


@seen("bringing back a part of a sticker", "Shows the sticker on a checkerboard, with the cut-away part faint", "Bring back (B): paint parts of the picture back", "Starts with Bring back", "Brush circle is green to bring back and red to erase",
      "Save is grey until something changed", "Save (Ctrl+S) replaces the sticker", "After saving it is copied and previewed", "Brush has a soft edge")
def _(t):
    file, canvas = sticker_file(t)
    true("Save is grey", t.app.part("Save", window=STICKER).has("disabled"))
    move(*canvas.window.middle[:1], canvas.window.area[1] + 12)
    time.sleep(0.3)
    x, y = canvas.at(60, 150)
    near("the part that was cut out", shot((x, y, x + 1, y + 1)).getpixel((0, 0)), RED, 1)
    x, y = canvas.at(260, 60)
    tones = shot((x, y, x + 60, y + 60)).getcolors()
    tones = sorted(tones, reverse=True)[:2]
    true(f"two tones, as of a checkerboard: {tones}", len(tones) == 2 and min(count for count, _ in tones) > 600)
    true("the rest shines through, faint", all(g - r > 8 and max(r, g, b) - min(r, g, b) < 70 for _, (r, g, b) in tones))

    def brush(x, y):
        """How the circle of the brush, 44 wide, changes the picture below it: red, green, blue, and what its edge has."""
        x, y = canvas.at(x, y)
        area = (x - 26, y - 26, x + 27, y + 27)
        move(canvas.window.middle[0], canvas.window.area[1] + 12)
        time.sleep(0.25)
        before = pixels(shot(area))
        move(x, y)
        time.sleep(0.25)
        now = pixels(shot(area))
        rows, columns = numpy.mgrid[-26:27, -26:27]
        far = numpy.hypot(rows, columns)
        edge = now[(far > 20) & (far < 24)]
        true("the edge is dark and light", (edge.max(axis=-1) < 90).sum() > 20 and (edge.min(axis=-1) > 200).sum() > 20)
        same("nothing is outside of it", int((abs(now - before)[far > 25] > 3).sum()), 0)
        return [float(one) for one in (now - before)[far < 18].mean(axis=0)]

    # The color is only a tint, so it is seen by how it changes what is there.
    red, green, _ = brush(80, 150)
    true(f"a green circle: red {red:+.0f}, green {green:+.0f}", green > 20 and red < -15)
    keys("e")
    red, green, _ = brush(300, 150)
    true(f"a red circle: red {red:+.0f}, green {green:+.0f}", green < -20 and red - green > 25)
    keys("b")
    canvas.dab(300, 150)
    wait("Save is not grey", lambda: not t.app.part("Save", window=STICKER).has("disabled"))
    copy()
    now = saved_sticker(t, file)
    same("what was painted", tuple(now[150, 300]), (*GREEN, 255))
    same("what was there before", tuple(now[150, 60]), (*RED, 255))
    same("what was not painted", now[30, 380, 3], 0)
    near("how wide the brush was", (across(now[150, 210:, 3]),), (44 / canvas.scale,), 2)
    edge = now[150, 210:, 3]
    true(f"its edge is soft: {[int(v) for v in edge if 0 < v < 255]}", ((edge > 0) & (edge < 255)).sum() >= 2)
    t.app.preview()
    true("copied", tuple(wait("a copied picture", copied_picture).convert("RGB").getpixel((300, 150))) == GREEN)
    same("files in the folder for captures", t.files(), [])


@seen("erasing a part of a sticker", "Erase (E): paint parts away", "The right button does the other one", "Ctrl+Y or Ctrl+Shift+Z redoes (UI/StickerEditorWindow.cs")
def _(t):
    file, canvas = sticker_file(t)
    keys("e")
    canvas.dab(60, 60)
    canvas.dab(300, 60, "right")
    keys("b")
    canvas.dab(60, 150, "right")
    canvas.dab(300, 240)
    keys("ctrl+z", "ctrl+z", "ctrl+z")
    keys("ctrl+y", "ctrl+shift+z")
    now = saved_sticker(t, file)
    same("erased with the left button", now[60, 60, 3], 0)
    same("brought back with the right one", tuple(now[60, 300]), (*GREEN, 255))
    same("erased with the right one", now[150, 60, 3], 0)
    same("undone and not done again", now[240, 300, 3], 0)
    same("the rest", tuple(now[240, 60]), (*RED, 255))


@seen("sixty steps back in the sticker editor", "Ctrl+Z undoes a stroke, up to 60")
def _(t):
    file, canvas = sticker_file(t)
    keys(*["["] * 8)
    places = [(215 + n % 9 * 20, 15 + n // 9 * 30) for n in range(63)]
    for x, y in places:
        click(*canvas.at(x, y))
    time.sleep(0.3)
    keys(*["ctrl+z"] * 70, pause=0.03)
    now = saved_with_one_more(t, file)
    same("strokes that are left", [n for n, (x, y) in enumerate(places) if now[y, x, 3] == 255], [0, 1, 2])


def saved_with_one_more(t, file):
    """After undoing as far as it goes there is nothing to save by that name, so one stroke more makes it a change."""
    canvas = Canvas(t)
    canvas.dab(390, 290)
    return saved_sticker(t, file)


@seen("the size of the brush", "Brush size 6 to 240, 44 to start", "Ctrl and wheel changes the brush by 15%", "[ and ] change the brush by 20%")
def _(t):
    _, canvas = sticker_file(t)
    # Told in whole numbers.
    size = lambda: float(t.app.part("Brush size", window=STICKER, kind="slider").value)
    same("at first", size(), 44)
    keys("]")
    near("after ]", (size(),), (52.8,), 0.6)
    keys("[")
    near("after [", (size(),), (44,), 0.6)
    move(*canvas.at(200, 150))
    key_down("ctrl")
    wheel(1)
    key_up("ctrl")
    near("after Ctrl and the wheel", (size(),), (50.6,), 0.6)
    keys(*["["] * 25, pause=0.03)
    same("the smallest", size(), 6)
    keys(*["]"] * 25, pause=0.03)
    same("the largest", size(), 240)


@seen("zooming a sticker", "Zooming in makes the brush finer", "Wheel zooms by 1.2 at the pointer, up to 12 times", "Ctrl+0 or the button fits it to the window")
def _(t):
    file, canvas = sticker_file(t)
    x, y = canvas.at(300, 80)
    move(x, y)
    wheel(3)
    time.sleep(0.2)
    click(x, y)
    keys("ctrl+0")
    x, y = canvas.at(300, 150)
    move(x, y)
    wheel(30)
    time.sleep(0.2)
    click(x, y)
    t.app.press("Fit to window", window=STICKER)
    canvas.dab(300, 230)
    now = saved_sticker(t, file)
    for row, zoom in ((80, 1.2 ** 3), (150, 12), (230, 1)):
        part = numpy.flatnonzero(now[row, 205:, 3]) + 205
        near(f"how wide the brush was at {zoom:.2f}", (len(part),), (44 / canvas.scale / zoom,), 1.6)
        near("where the pointer was", (part.mean(),), (300,), 1.5)


@seen("moving a zoomed sticker", "Middle button drag moves around", "Space and drag moves around")
def _(t):
    file, canvas = sticker_file(t)
    x, y = canvas.at(300, 80)
    for how in ("middle", "space"):
        x, y = canvas.at(300, 80 if how == "middle" else 200)
        move(x, y)
        wheel(4)
        if how == "middle":
            drag(x, y, x + 60, y + 30, button="middle")
        else:
            key_down("space")
            time.sleep(0.1)
            drag(x, y, x + 60, y + 30)
            key_up("space")
        time.sleep(0.2)
        # The same place of the sticker is under the pointer.
        click(x + 60, y + 30)
        time.sleep(0.1)
        keys("ctrl+0")
    now = saved_sticker(t, file)
    for row in (80, 200):
        part = numpy.flatnonzero(now[row, 205:, 3]) + 205
        near("the only place that was painted", (part.mean(), len(part)), (300, 44 / canvas.scale / 1.2 ** 4), 1.6)


@seen("an outline and a shadow for a sticker", "Outline switch, can be changed later", "Shadow switch, can be changed later", "The sticker grows by 18 pixels a side for the shadow and 4 for the outline", "Save as new (Ctrl+Shift+S) keeps the old one",
      "Stickers are always PNG, with \"_sticker\" at the end of the name", "Stickers are saved as PNG, with _sticker in the name", "PNG only stores see-through when the picture has it", settings={"CaptureImageFormat": 1})
def _(t):
    file, _ = sticker_file(t, CaptureImageFormat=1)
    before = file.read_bytes()
    t.app.press("Outline", window=STICKER)
    keys("ctrl+shift+s")
    t.app.no_window(STICKER, 10)
    new = t.file("png")
    same("its name", new.name, "shot_sticker.png")
    same("the old one", file.read_bytes(), before)
    picture = opened(new)
    same("size and kind", (picture.size, picture.mode), ((W + 8, H + 8), "RGBA"))
    r, g, b, a = picture.getpixel((2, 150))
    true(f"white beside it: {(r, g, b, a)}", min(r, g, b) > 250 and a > 200)
    same("nothing further out", picture.getpixel((W // 2 + 14, 150))[3], 0)
    # It is there again, with its switches, also in the new file.
    t.app.calm()
    t.app.run("open", str(new))
    t.app.window(STICKER, 12)
    true("the outline is on", t.app.part("Outline", window=STICKER).has("on"))
    t.app.press("Outline", window=STICKER)
    t.app.press("Shadow", window=STICKER)
    keys("ctrl+s")
    t.app.no_window(STICKER, 10)
    wait("the other size", lambda: opened(new).size == (W + 36, H + 36))
    picture = opened(new)
    r, g, b, a = picture.getpixel((18 + W // 2 + 2, 18 + H // 2))
    true(f"a shadow at the right: {(r, g, b, a)}", max(r, g, b) < 60 and 10 < a < 160)
    same("none at the left", picture.getpixel((15, 18 + H // 2))[3], 0)
    # A capture has nothing see-through.
    again(t)
    shoot(t)
    same("how a capture is stored", opened(next(one for one in t.files("png") if "sticker" not in one.name)).mode, "RGB")


@seen("a sticker without its picture", "Stickers without their picture can only be erased, with a note")
def _(t):
    file, canvas = sticker_file(t, "old one.png", source=False)
    true("Bring back is grey", t.app.part("Bring back", window=STICKER).has("disabled"))
    keys("b")
    canvas.dab(300, 150)
    canvas.dab(60, 150)
    canvas.dab(300, 60, "right")
    now = saved_sticker(t, file)
    same("nothing can come back", across(now[:, W // 2:, 3]), 0)
    same("what was erased", now[150, 60, 3], 0)
    same("the rest", tuple(now[60, 60]), (*RED, 255))


@seen("a sticker that is no PNG", "A sticker file that is not PNG is always saved as new")
def _(t):
    file, canvas = sticker_file(t, "sticker.webp")
    before = file.read_bytes()
    canvas.dab(300, 150)
    keys("ctrl+s")
    t.app.no_window(STICKER, 10)
    same("the new one", opened(t.file("png")).convert("RGBA").getpixel((300, 150)), (*GREEN, 255))
    same("the old one", file.read_bytes(), before)


@seen("closing the sticker editor", "Closing with changes asks to discard", "Opening the same sticker again brings its window to the front")
def _(t):
    file, canvas = sticker_file(t)
    before = file.read_bytes()
    t.page.to_front()
    t.app.run("open", str(file))
    time.sleep(0.6)
    same("windows", len(t.app.windows(STICKER)), 1)
    same("which is in front", front(), canvas.window.handle)
    canvas.dab(300, 150)
    keys("alt+f4")
    wait("the question", lambda: "Discard changes?" in t.app.text())
    keys("esc")
    wait("no question", lambda: "Discard changes?" not in t.app.text())
    true("it is still open", t.app.windows(STICKER))
    keys("alt+f4")
    t.app.press("Discard", kind="button")
    t.app.no_window(STICKER)
    same("the file", file.read_bytes(), before)
    # Without changes it does not ask.
    t.app.run("open", str(file))
    t.app.window(STICKER)
    time.sleep(0.3)
    keys("alt+f4")
    t.app.no_window(STICKER)


@seen("a sticker that cannot be saved", "A failed save says \"Save failed\"", errors=True)
def _(t):
    file, canvas = sticker_file(t)
    before = file.read_bytes()
    canvas.dab(300, 150)
    handle = kernel32.CreateFileW(str(file), 0x80000000, 1, None, 3, 0, None)
    try:
        keys("ctrl+s")
        t.app.message("Save failed", 12)
        true("what was painted is not lost", t.app.windows(STICKER))
        same("the file", file.read_bytes(), before)
    finally:
        kernel32.CloseHandle(handle)
    now = saved_sticker(t, file)
    same("the second time it works", tuple(now[150, 300]), (*GREEN, 255))


@seen("a sticker without a model", "Missing setup shows a message with a button to the sticker settings", fresh=True)
def _(t):
    t.app.capture("sticker")
    drag(*FREE)
    t.app.no_overlay()
    t.app.message("Sticker setup needed", 12)
    same("files", t.files(), [])
    press(t, "Open Sticker Settings")
    t.app.window(SETTINGS, 12)
    wait("the page for stickers", lambda: any(word in t.app.text(SETTINGS) for word in ("Download model", "Sticker provider")), 10)


# Those that start with the same settings come after each other, because every start takes seconds.
_mine = [one for one in CHECKS if hasattr(one, "group")]
_groups = [one.group for one in _mine]
CHECKS[:] = [one for one in CHECKS if not hasattr(one, "group")] + sorted(_mine, key=lambda one: _groups.index(one.group))
