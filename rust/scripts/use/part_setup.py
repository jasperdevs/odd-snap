"""The setup window, the demo, what is new, looking for updates, other copies, uninstalling, logs, questions, memory and
signing out."""
import datetime
import socket
import threading
import winreg

import win32file

from base import *

FREE = (300, 300, 620, 480)
SETUP, SETTINGS, NEWS, HOW = "OddSnap", "Settings", "What's new in OddSnap", "How it works"
NEW = {"HasCompletedSetup": False}
# Of another system.
TWICE_CAN_BE_ONCE = False
RECORDS = {"RecordingFormat": 1, "AdjustRecordingArea": False, "RecordingCountdownSeconds": 0}
PICTURES = Path.home() / "Pictures"
VERSION = "0.11.5"
APP_DATA = Path(os.environ["APPDATA"])
# Of a copy that is installed.
USUAL_DATA, USUAL_HISTORY = APP_DATA / "OddSnap", PICTURES / "OddSnap History"
START_MENU = APP_DATA / "Microsoft/Windows/Start Menu/Programs/OddSnap.lnk"
RUN = r"Software\Microsoft\Windows\CurrentVersion\Run"
LIST = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\OddSnap"
LOOKS = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"


def manifest(folder, version=VERSION):
    """Makes the program in this folder one that the installer put there."""
    folder = Path(folder)
    text = f"<package><metadata><id>JasperDevs.OddSnap</id><version>{version}</version><channel>win-x64</channel></metadata></package>"
    (folder / "sq.version").write_text(text, encoding="utf-8")
    if not (folder.parent / "Update.exe").exists():
        (folder.parent / "Update.exe").touch()


# What several checks need

def bring(handle):
    """To the front, as Page.to_front does it."""
    if front() != handle:
        user32.keybd_event(0x87, 0, 0, 0)
        user32.keybd_event(0x87, 0, 2, 0)
        user32.SetForegroundWindow(handle)
        time.sleep(0.3)


def write_settings(settings, file=DATA / "settings.json"):
    """Only these. Everything else is as for someone who never chose it."""
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_text(json.dumps(settings), encoding="utf-8")


def add_settings(t, **settings):
    """While it does not run, or before something that reads the file again."""
    write_settings(t.app.settings() | settings)


def set_ups(t, seconds=0):
    """The windows of the setup. Messages have the same title. With `seconds` it waits for one."""
    find = lambda: [window for window in t.app.windows(SETUP) if window.kind == "OddSnapSmall"]
    return wait("the setup window", find, seconds) if seconds else find()


def set_up_is_gone(t):
    wait("the setup is gone", lambda: not set_ups(t))
    # The shortcuts and the icon come right after it.
    time.sleep(0.5)


def set_up_window(t):
    window = set_ups(t, 12)[0]
    t.app.part("Next", window=SETUP, kind="button", seconds=12)
    bring(window.handle)
    return window


def press(t, name, title=SETUP):
    t.app.press(name, window=title, kind="button")


def turn(t, name, title=SETUP):
    """Clicks the switch, not the words beside it."""
    wait(f"the switch {name}", lambda: next((part for part in t.app.parts(title) if part.is_shown and part.name == name and (part.has("on") or part.has("off"))), None)).click()
    time.sleep(0.5)


def says(t, text, title=SETUP, seconds=6):
    wait(f"{title} says {text!r}", lambda: text in t.app.text(title), seconds)


def skip(t):
    press(t, "Skip setup")
    set_up_is_gone(t)


def go_to(t, page):
    """From the first page of the setup."""
    for text in ("How it works", "Screenshots and saving", "You're all set!")[:page - 1]:
        press(t, "Next")
        says(t, text)


def choose_keys(t, name, *presses):
    """In the box of this tool on the first page."""
    press(t, name)
    keys(*presses)
    time.sleep(0.5)


# What is not in the file yet is as at first.
FIRST_KEYS = {"": (5, ord("S")), "Ocr": (5, ord("T")), "Picker": (5, ord("C")), "Gif": (5, ord("R"))}


def shortcut(t, tool):
    settings, (modifiers, key) = t.app.settings(), FIRST_KEYS.get(tool, (0, 0))
    return settings.get(f"{tool}HotkeyModifiers", modifiers), settings.get(f"{tool}HotkeyKey", key)


def no_capture(t, what="the capture screen", seconds=1.2):
    time.sleep(seconds)
    same(what, t.app.overlay(), None)


class Locked:
    """Others can read the settings, and nobody can write or replace them."""
    def __enter__(self):
        self.file = win32file.CreateFile(str(DATA / "settings.json"), win32con.GENERIC_READ, win32con.FILE_SHARE_READ, None, win32con.OPEN_EXISTING, 0, None)
        return self

    def __exit__(self, *_):
        self.file.Close()


class Internet:
    """What OddSnap gets to see of the internet: "refuse" for none, "hang" for one that never answers, "real". It asks for
    a way there with the name of the server, so `asked` knows them without reading anything."""
    NAMES = ("HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy", "NO_PROXY", "no_proxy")

    def __init__(self, t, how):
        self.t, self.how, self.asked, self.open = t, how, [], []
        self.listens = socket.create_server(("127.0.0.1", 0))

    def __enter__(self):
        self.before = {name: os.environ.pop(name, None) for name in self.NAMES}
        os.environ["HTTPS_PROXY"] = f"http://127.0.0.1:{self.listens.getsockname()[1]}"
        threading.Thread(target=self.serve, daemon=True).start()
        return self

    def __exit__(self, *_):
        del os.environ["HTTPS_PROXY"]
        os.environ.update({name: value for name, value in self.before.items() if value is not None})
        # The next check starts it without this one.
        self.t.app.stop()
        self.listens.close()
        for one in self.open:
            one.close()

    def serve(self):
        while True:
            try:
                one = self.listens.accept()[0]
            except OSError:
                return
            self.open.append(one)
            threading.Thread(target=self.answer, args=(one,), daemon=True).start()

    def answer(self, one):
        try:
            head = b""
            while b"\r\n\r\n" not in head:
                part = one.recv(4096)
                if not part:
                    return
                head += part
            host, port = head.split()[1].decode().rsplit(":", 1)
            self.asked.append((time.time(), host))
            if self.how == "refuse":
                one.sendall(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n")
                one.close()
            elif self.how == "real":
                other = socket.create_connection((host, int(port)), 10)
                other.settimeout(None)
                self.open.append(other)
                one.sendall(b"HTTP/1.1 200 Connection established\r\n\r\n")
                threading.Thread(target=self.pass_on, args=(other, one), daemon=True).start()
                self.pass_on(one, other)
        except (OSError, IndexError, ValueError):
            one.close()

    @staticmethod
    def pass_on(one, other):
        try:
            while data := one.recv(65536):
                other.sendall(data)
        except OSError:
            pass
        for end in (one, other):
            try:
                end.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass

    def hosts(self):
        return [host for _, host in self.asked]


def open_about(t):
    t.app.run("settings")
    window = t.app.window(SETTINGS, 12)
    bring(window.handle)
    t.app.press("About", window=SETTINGS)
    t.app.part("Check for updates", window=SETTINGS)
    return window


def is_moving(area, seconds=1.0):
    before = screen(area)
    time.sleep(seconds)
    return differs(before, screen(area)) > 0.001


# The setup

@check("the first start: the setup comes before everything", "First start, or setup not finished: the setup window opens before anything else works", "Shortcuts do not work until setup is closed",
       "It stays on top, in the middle, and can't be resized", settings=NEW, fresh=True)
def _(t):
    window = set_up_window(t)
    says(t, "Welcome to OddSnap")
    try:
        t.app.tray_place()
        raise Fail("the icon by the clock is there already")
    except Fail as why:
        same("the icon", str(why), "Windows does not show the icon")
    keys("alt+shift+s")
    no_capture(t, "a capture before the end of the setup")
    left, top, right, bottom = win32api.GetMonitorInfo(win32api.MonitorFromPoint((0, 0), 1))["Work"]
    x, y = window.middle
    true(f"it is in the middle: {window.area}", abs(x - (left + right) // 2) <= 8 and abs(y - (top + bottom) // 2) <= 8)
    t.page.to_front()
    same("the page has the keyboard", front(), t.page.window)
    same("what is on top there", win32gui.GetAncestor(win32gui.WindowFromPoint((x, y)), 2), window.handle)
    bring(window.handle)
    drag(window.area[2] - 1, y, window.area[2] + 120, y)
    drag(window.area[2] - 9, window.area[3] - 9, window.area[2] + 90, window.area[3] + 60)
    same("the size after pulling at its edges", set_ups(t, 1)[0].size, window.size)
    skip(t)
    wait("the icon by the clock", t.app.tray_place)
    t.app.capture()
    drag(*FREE)
    same("and now it captures", place_of(t.picture()), FREE)


@check("the setup can be dragged", "It can be dragged by any empty place", settings=NEW, fresh=True)
def _(t):
    set_up_window(t)
    wrong = []
    # Between the dots and the buttons, and beside what is on the page.
    for where, place in (("the row of the buttons", lambda area: (area[0] + 150, area[3] - 45)), ("the page", lambda area: (area[0] + 14, (area[1] + area[3]) // 2))):
        old = set_ups(t, 1)[0].area
        x, y = place(old)
        on_it = [part for part in t.app.parts(SETUP) if part.is_shown and part.kind not in ("window", "pane") and part.left <= x < part.right and part.top <= y < part.bottom]
        same(f"what is there in {where}", on_it, [])
        move(x, y)
        time.sleep(0.3)
        mouse_down()
        time.sleep(0.3)
        for n in range(1, 31):
            move(x - 5 * n, y + n)
        time.sleep(0.2)
        mouse_up()
        time.sleep(0.4)
        new = set_ups(t, 1)[0].area
        if abs(new[0] - old[0] + 150) > 6 or abs(new[1] - old[1] - 30) > 6:
            wrong.append(f"by {where}: from {old} to {new}")
        same("its size", (new[2] - new[0], new[3] - new[1]), (old[2] - old[0], old[3] - old[1]))
    true(f"it follows the mouse {wrong}", not wrong)


@check("every page of the setup, there and back", settings=NEW, fresh=True)
def _(t):
    set_up_window(t)
    same("Back on the first page", t.app.find("Back", window=SETUP, kind="button"), None)
    go_to(t, 3)
    for text in ("How it works", "Welcome to OddSnap"):
        press(t, "Back")
        says(t, text)
    # Enter presses the main button.
    keys("enter")
    says(t, "Draw first, then capture")
    # Twice at once is one page each. For GTK it can be one.
    t.app.part("Next", window=SETUP, kind="button").click(times=2)
    if TWICE_CAN_BE_ONCE and not wait_or_not(lambda: "You're all set!" in t.app.text(SETUP), 2):
        press(t, "Next")
    says(t, "You're all set!")
    same("Skip on the last page", t.app.find("Skip setup", window=SETUP, kind="button"), None)
    same("finished before the end", t.app.settings()["HasCompletedSetup"], False)
    press(t, "Get started")
    set_up_is_gone(t)
    wait("finished", lambda: t.app.settings()["HasCompletedSetup"])
    t.app.restart()
    time.sleep(1)
    same("windows after the next start", t.app.windows(), [])


@check("the setup opens the settings at its end", settings=NEW, fresh=True)
def _(t):
    with Internet(t, "refuse"):
        t.app.start(NEW, is_new=True)
        set_up_window(t)
        go_to(t, 4)
        press(t, "Open Settings")
        t.app.window(SETTINGS, 12)
        set_up_is_gone(t)
        true("finished", t.app.settings()["HasCompletedSetup"])


@check("leaving the setup early keeps what was chosen", "Skipping or closing also saves the page and counts as finished", settings=NEW, fresh=True)
def _(t):
    for n, how in enumerate(("Skip setup", "the cross", "Alt+F4")):
        if n:
            t.app.start(NEW, is_new=True)
        window = set_up_window(t)
        go_to(t, 3)
        turn(t, "Show crosshair guides")
        if how == "Alt+F4":
            same("what has the keyboard", front(), window.handle)
            keys("alt+f4")
        elif how == "the cross":
            win32gui.PostMessage(window.handle, win32con.WM_CLOSE, 0, 0)
        else:
            press(t, how)
        set_up_is_gone(t)
        time.sleep(0.6)
        settings = t.app.settings()
        same(f"finished and the crosshair after {how}", (settings["HasCompletedSetup"], settings["ShowCrosshairGuides"]), (True, True))
        t.app.capture()
        keys("esc")


@check("ended halfway through the setup", settings=NEW, fresh=True)
def _(t):
    set_up_window(t)
    choose_keys(t, "Text capture", "ctrl+alt+shift+o")
    go_to(t, 3)
    t.app.stop()
    t.app.launch()
    set_up_window(t)
    says(t, "Welcome to OddSnap")
    same("the shortcut of before", shortcut(t, "Ocr"), (7, ord("O")))


@check("started a second time during the setup", settings=NEW, fresh=True)
def _(t):
    set_up_window(t)
    t.app.run()
    time.sleep(1)
    running = subprocess.run(["tasklist", "/fi", "imagename eq OddSnap.exe", "/fo", "csv", "/nh"], capture_output=True, text=True).stdout.count("OddSnap.exe")
    same("programs that run", running, 1)
    same("windows of the setup", len(set_ups(t)), 1)


@check("a command given with the first start waits for the end of the setup", settings=NEW, fresh=True)
def _(t):
    t.app.stop()
    write_settings(USUAL | NEW)
    t.app.launch("fullscreen")
    set_up_window(t)
    time.sleep(1)
    same("files during the setup", t.files(), [])
    skip(t)
    same("the picture", t.picture().size, monitor())


@check("the setup again with --post-install", "--post-install: shows setup again", fresh=True)
def _(t):
    t.app.stop()
    t.app.launch("--post-install")
    set_up_window(t)
    skip(t)
    t.app.capture()
    keys("esc")
    t.app.restart()
    time.sleep(1)
    same("windows after a usual start", t.app.windows(), [])


@check("shortcuts chosen in the setup", "Escape leaves the box as it was", settings=NEW, fresh=True)
def _(t):
    set_up_window(t)
    box = t.app.part("Screenshot", window=SETUP, kind="button")
    around = (box.left - 4, box.top - 4, box.right + 4, box.bottom + 4)
    # Beside the box, in the window: it only sees the pointer leave when the pointer is still over the window.
    title = next(part for part in t.app.parts(SETUP) if part.is_shown and part.kind == "text" and part.name == "Welcome to OddSnap")

    def rest():
        for y in (title.middle[1] + 2, title.middle[1]):
            move(title.left + 4, y)
            time.sleep(0.3)

    rest()
    before = screen(around)
    box.click()
    time.sleep(0.4)
    rest()
    true("the box waits for keys", differs(before, screen(around)) > 0.01)
    keys("esc")
    time.sleep(0.4)
    true("the setup is still open", set_ups(t))
    # Only the frame that shows where the keyboard is may be new.
    inside = (box.left + 6, box.top + 6, box.right - 6, box.bottom - 6)
    frozen = before.crop((10, 10, before.width - 10, before.height - 10))
    changed = differs(frozen, screen(inside))
    true(f"the box is as it was ({changed:.3f} is different)", changed < 0.02)
    same("the shortcut", shortcut(t, ""), (5, ord("S")))

    # Every box, with keys that no other tool has.
    for name, tool, key in (("Screenshot", "", "q"), ("Center capture", "Center", "w"), ("Text capture", "Ocr", "o"), ("Color picker", "Picker", "p"), ("Sticker", "Sticker", "k"), ("Record", "Gif", "j")):
        choose_keys(t, name, f"ctrl+alt+shift+{key}")
        same(f"the shortcut of {name}", shortcut(t, tool), (7, ord(key.upper())))
    skip(t)
    for key in "qwopkj":
        keys(f"ctrl+alt+shift+{key}")
        wait(f"the capture screen with {key}", t.app.overlay)
        keys("esc")
        t.app.no_overlay()
        time.sleep(0.3)
    keys("alt+shift+s")
    no_capture(t, "the shortcut of before")


@check("a shortcut that another tool has, in the setup", "A shortcut in use asks \"Replace it?\" and is then taken from the other tool", settings=NEW, fresh=True)
def _(t):
    set_up_window(t)
    choose_keys(t, "Color picker", "alt+shift+s")
    wait("the question", lambda: "Replace it?" in t.app.text())
    true("it says which tool has it", "Alt+Shift+S" in t.app.text())
    press(t, "Cancel", None)
    time.sleep(0.4)
    same("both after Cancel", (shortcut(t, "Picker"), shortcut(t, "")), ((5, ord("C")), (5, ord("S"))))
    choose_keys(t, "Color picker", "alt+shift+s")
    press(t, "Replace", None)
    wait("both after Replace", lambda: (shortcut(t, "Picker"), shortcut(t, "")) == ((5, ord("S")), (0, 0)))
    skip(t)
    t.app.capture()
    click(500, 400)
    r, g, b = pattern((500, 400, 501, 401))[0, 0]
    wait("a color", lambda: (copied_text() or "").upper() == f"{r:02X}{g:02X}{b:02X}")


@check("keys that cannot be a shortcut alone", "A key without Ctrl, Alt, Shift or Win gives \"Hotkey needs a modifier\"", "Tab and Shift+Tab can never be a shortcut", settings=NEW, fresh=True)
def _(t):
    set_up_window(t)
    choose_keys(t, "Text capture", "k")
    t.app.message("Hotkey needs a modifier")
    same("the shortcut after K", shortcut(t, "Ocr"), (5, ord("T")))
    for tab in ("tab", "shift+tab"):
        choose_keys(t, "Text capture", tab)
        same(f"the shortcut after {tab}", shortcut(t, "Ocr"), (5, ord("T")))
        keys("esc") if t.app.find("Press keys...", window=SETUP) else None
    true("the setup is still open", set_ups(t))
    # Somebody wrote it into the file.
    t.app.start({"HotkeyModifiers": 4, "HotkeyKey": 9, "OcrHotkeyModifiers": 0, "OcrHotkeyKey": 9}, is_new=True)
    t.page.to_front()
    keys("shift+tab", "tab")
    no_capture(t, "a capture with Tab")


@check("F keys as a shortcut in the setup", "F1 to F24 alone asks first", settings=NEW, fresh=True)
def _(t):
    set_up_window(t)
    for key, code in (("f1", 0x70), ("f24", 0x87)):
        before = shortcut(t, "Center")
        choose_keys(t, "Center capture", key)
        wait(f"the question for {key}", lambda: "Use a function key by itself?" in t.app.text())
        same("before the answer", shortcut(t, "Center"), before)
        press(t, "Cancel", None)
        time.sleep(0.4)
        same("after Cancel", shortcut(t, "Center"), before)
        choose_keys(t, "Center capture", key)
        press(t, "Use hotkey", None)
        wait(f"{key} is used", lambda: shortcut(t, "Center") == (0, code))


@check("Print Screen and Pause in the setup", "Print Screen and Pause are read when let go", settings=NEW, fresh=True)
def _(t):
    set_up_window(t)
    press(t, "Center capture")
    # Windows only tells programs when Print Screen is let go.
    key_up("print")
    wait("Print Screen is used", lambda: shortcut(t, "Center") == (0, 0x2C))
    press(t, "Sticker")
    key_down("alt"), key_down("pause"), time.sleep(0.1), key_up("pause"), key_up("alt")
    wait("Alt+Pause is used", lambda: shortcut(t, "Sticker") == (1, 0x13))


@check("a shortcut in the setup that cannot be saved", "When saving fails, both shortcuts are put back and a message says so", settings=NEW, fresh=True, errors=True)
def _(t):
    set_up_window(t)
    with Locked():
        choose_keys(t, "Color picker", "alt+shift+s")
        press(t, "Replace", None)
        wait("a message about it", t.app.messages, 8)
    time.sleep(0.5)
    # A later save must not bring the new ones back.
    go_to(t, 3)
    turn(t, "Show crosshair guides")
    wait("the later save", lambda: t.app.settings()["ShowCrosshairGuides"])
    same("both shortcuts", (shortcut(t, "Picker"), shortcut(t, "")), ((5, ord("C")), (5, ord("S"))))


@check("the demo in the setup", "Page 2 shows a moving demo with the shortcut that was just chosen", settings=NEW | {"DisableAnimations": False}, fresh=True)
def _(t):
    # Servers have the animations of Windows off.
    user32.SystemParametersInfoW(0x1043, 0, ctypes.c_void_p(1), 0)
    # The keys are only there at the start of the first step while it moves, and not in its still picture.
    t.app.start(NEW | {"DisableAnimations": False}, is_new=True)
    set_up_window(t)
    go_to(t, 2)
    area = demo_area(t)

    def first_step():
        """What was seen of its first moments."""
        first = steps(t)[0]
        first.click()
        began, seen = time.time(), []
        while time.time() < began + 1.4:
            seen.append((time.time() - began, screen(area)))
            time.sleep(0.03)
        return seen

    def unlike(some, others):
        """While the keys are there. The same moment is never met exactly, so each picture is held against the one most like it."""
        some = [picture for at, picture in some if 0.55 < at < 1.15]
        true("pictures with the keys", some)
        return float(numpy.median([min(differs(one, other) for _, other in others) for one in some]))

    before = first_step()
    usual = unlike(first_step(), before)
    press(t, "Back")
    says(t, "Welcome to OddSnap")
    choose_keys(t, "Screenshot", "ctrl+alt+shift+q")
    press(t, "Next")
    says(t, "Draw first, then capture")
    other = unlike(first_step(), before)
    t.snap("the first step with other keys")
    true(f"the first step shows other keys ({other:.4f} different, {usual:.4f} with the same keys)", other > usual * 1.5 + 0.001)
    true("it moves", is_moving(demo_area(t), 1.5))


STEPS = ("Press your shortcut", "Draw on the screen", "Drag over what you want", "Paste it anywhere")


def steps(t, title=SETUP):
    found = [next((part for part in t.app.parts(title) if part.kind == "button" and part.is_shown and step in part.name), None) for step in STEPS]
    true(f"four steps in {[part.name for part in t.app.parts(title)]}", all(found))
    return found


def demo_area(t, title=SETUP):
    """The picture above the steps."""
    first = steps(t, title)[0]
    return first.left, first.top - 220, first.right, first.top - 12


def click_step(t, n, title=SETUP):
    steps(t, title)[n].click()
    move(5, 500)
    time.sleep(0.5)


def marked(found):
    """The step with the number in color."""
    def color(part):
        y = (part.top + part.bottom) // 2
        square = pixels(screen((part.left + 8, y - 12, part.left + 40, y + 12)))
        return (square.max(axis=-1) - square.min(axis=-1)).mean()

    colors = [color(part) for part in found]
    best = max(range(4), key=lambda n: colors[n])
    return best if colors[best] > 20 and sorted(colors)[-2] < colors[best] / 2 else None


@check("the demo without animations", "With animations off each step is a still picture", settings=NEW, fresh=True)
def _(t):
    set_up_window(t)
    go_to(t, 2)
    area, found, pictures = demo_area(t), steps(t), []
    for n in (0, 1, 2, 3):
        click_step(t, n)
        same("the marked step", marked(found), n)
        true(f"step {n + 1} does not move", not is_moving(area))
        pictures.append(screen(area))
    for n in range(3):
        true(f"steps {n + 1} and {n + 2} are not the same picture", differs(pictures[n], pictures[n + 1]) > 0.002)


@check("How it works from the settings", "It can be opened from Settings in a window of its own", "It plays by itself and marks the step below; a click on a step jumps there", settings={"DisableAnimations": False})
def _(t):
    user32.SystemParametersInfoW(0x1043, 0, ctypes.c_void_p(1), 0)
    with Internet(t, "refuse"):
        t.app.start({"DisableAnimations": False})
        open_about(t)
        t.app.press("How it works", window=SETTINGS)
        window = t.app.window(HOW)
        bring(window.handle)
        true("the settings stay open", t.app.windows(SETTINGS))
        found = steps(t, HOW)
        move(5, 500)
        seen, end = [], time.time() + 14.5
        while time.time() < end:
            now = marked(found)
            if now is not None and now not in seen[-1:]:
                seen.append(now)
            time.sleep(0.15)
        true(f"the marks go on by themselves: {seen}", len(seen) >= 4 and all((one + 1) % 4 == other for one, other in zip(seen, seen[1:])))
        for n in (2, 0, 3):
            found[n].click()
            time.sleep(0.35)
            same(f"the mark after a click on step {n + 1}", marked(found), n)
        press(t, "Done", HOW)
        t.app.no_window(HOW)
        true("only that window closed", t.app.windows(SETTINGS))


def choose_in_list(t, box, name):
    t.app.press(box, window=SETUP, kind="combo box")
    t.app.part(name, kind="list item").click()
    time.sleep(0.4)


@check("the kind of picture in the setup", "Page 3: Image format PNG, JPG, BMP or WebP", settings=NEW, fresh=True)
def _(t):
    set_up_window(t)
    go_to(t, 3)
    for number, name in ((1, "JPG"), (2, "BMP"), (0, "PNG"), (3, "WebP")):
        choose_in_list(t, "Image format", name)
        same(f"the setting for {name}", t.app.settings()["CaptureImageFormat"], number)
    skip(t)
    t.app.capture()
    drag(*FREE)
    same("a picture as WebP", t.picture("webp").size, (320, 180))


@check("the longest side in the setup", "Page 3: Max image size original, 2160p, 1440p, 1080p, 720p or 480p", settings=NEW, fresh=True)
def _(t):
    set_up_window(t)
    go_to(t, 3)
    for name, size in (("2160p", 2160), ("1440p", 1440), ("1080p", 1080), ("720p", 720), ("Original", 0), ("480p", 480)):
        choose_in_list(t, "Max image size", name)
        same(f"the setting for {name}", t.app.settings()["CaptureMaxLongEdge"], size)
    skip(t)
    t.app.run("fullscreen")
    same("the longest side", max(t.picture().size), 480)


def browse(t, folder):
    """Chooses it in the window of Windows. None for Escape."""
    press(t, "Browse")
    wait("the window to choose a folder", lambda: [window for window in t.app.windows() if window.kind == "#32770"], 10)
    time.sleep(1)
    if folder is None:
        keys("esc")
    else:
        write(str(folder))
        keys("enter")
        time.sleep(0.7)
        if any(window.kind == "#32770" for window in t.app.windows()):
            keys("enter")
    wait("the window to choose a folder is gone", lambda: not [window for window in t.app.windows() if window.kind == "#32770"])
    time.sleep(0.4)


@check("the folder in the setup", "Page 3: Save directory with Browse; saved at once, put back if that fails", settings=NEW, fresh=True, errors=True)
def _(t):
    set_up_window(t)
    go_to(t, 3)
    folder, other = WORK / "a folder é", WORK / "another folder"
    folder.mkdir(exist_ok=True), other.mkdir(exist_ok=True)
    browse(t, None)
    same("after Esc", t.app.settings()["SaveDirectory"], str(CAPTURES))
    browse(t, folder)
    same("the folder in the settings", Path(t.app.settings()["SaveDirectory"]), folder)
    says(t, str(folder))
    with Locked():
        browse(t, other)
        wait("a message about it", t.app.messages, 8)
        true("the old folder is shown again", str(folder) in t.app.text(SETUP) and str(other) not in t.app.text(SETUP))
    skip(t)
    t.app.run("fullscreen")
    file = wait("a picture in that folder", lambda: list(folder.glob("*.png")))
    same("pictures there", len(file), 1)
    shutil.rmtree(folder, ignore_errors=True)


@check("a page of the setup that cannot be saved", "Each page is saved as it is changed; what cannot be saved goes back, with a message", settings=NEW, fresh=True, errors=True)
def _(t):
    set_up_window(t)
    go_to(t, 3)
    with Locked():
        turn(t, "Show crosshair guides")
        wait("a message about it", t.app.messages, 8)
    same("not saved", t.app.settings().get("ShowCrosshairGuides", False), False)
    switch = next(part for part in t.app.parts(SETUP) if part.name == "Show crosshair guides" and (part.has("on") or part.has("off")))
    same("the switch is on, though that was not saved", switch.has("on"), False)
    # The switch says what is true, so one more click turns it on.
    turn(t, "Show crosshair guides")
    press(t, "Next")
    says(t, "You're all set!")
    same("saved in the end", t.app.settings().get("ShowCrosshairGuides"), True)


@check("the end of the setup that cannot be saved", settings=NEW, fresh=True, errors=True)
def _(t):
    set_up_window(t)
    go_to(t, 4)
    with Locked():
        press(t, "Get started")
        time.sleep(1.5)
        true("the setup stays open", set_ups(t))
    press(t, "Get started")
    set_up_is_gone(t)
    same("finished", t.app.settings()["HasCompletedSetup"], True)


# Starting

@check("the folders of someone who chose nothing", "Captures: OddSnap in Pictures; history: OddSnap History in Pictures", "On by default; off writes nothing and makes no folder")
def _(t):
    captures = PICTURES / "OddSnap"
    before = set(captures.rglob("*.*")) if captures.exists() else set()
    with Copy(t, "installed", "installed") as copy:
        shutil.rmtree(USUAL_HISTORY, ignore_errors=True)
        write_settings({name: value for name, value in QUIET.items() if name != "FileNameTemplate"} | {"StartWithWindows": False, "CreateStartMenuShortcut": False}, copy.data / "settings.json")
        copy.launch()
        copy.run("fullscreen")
        new = wait("a picture in Pictures", lambda: set(captures.rglob("*.*")) - before if captures.exists() else None, 10)
        wait("the history in Pictures", (USUAL_HISTORY / "history.db").exists)
        true("a log", list((copy.data / "logs").glob("oddsnap-*.log")))
        same("a folder beside the program", (copy.root / "OddSnap").exists() or (copy.root / "current/OddSnap").exists(), False)
        for file in new:
            file.unlink()
    t.app.start({"WriteDiagnosticLogs": False}, is_new=True)
    t.page.to_front()
    t.app.run("fullscreen")
    t.file()
    time.sleep(1)
    same("a folder for logs that are off", (DATA / "logs").exists(), False)


@check("without history no folder for it", "With history off, no history folder is made at start", settings={"SaveHistory": False}, fresh=True)
def _(t):
    time.sleep(1.5)
    same("the folder at the start", HISTORY.exists(), False)


@check("frames of a recording that was cut off", "Leftover frames of a GIF recording that was cut off are deleted")
def _(t):
    t.app.stop()
    folders = [Path(os.environ["TEMP"]) / f"oddsnap_gif_{name}" for name in ("old", "new")]
    for folder in folders:
        folder.mkdir(exist_ok=True)
        (folder / "frame_0001.png").write_bytes(b"frame")
    before = time.time() - 3 * 86400
    os.utime(folders[0] / "frame_0001.png", (before, before)), os.utime(folders[0], (before, before))
    t.app.launch()
    wait("the old frames are gone", lambda: not folders[0].exists())
    # They can belong to a recording that is made right now.
    true("new frames stay", (folders[1] / "frame_0001.png").exists())
    shutil.rmtree(folders[1])


@check("settings that cannot be saved", "Failure to save settings shows \"Settings save failed\"", errors=True)
def _(t):
    with Internet(t, "refuse"):
        t.app.start()
        open_about(t)
        with Locked():
            turn(t, "Automatically check for updates", SETTINGS)
            true("why", len(t.app.message("Settings save failed")) > 10)
        same("the file", t.app.settings()["AutoCheckForUpdates"], False)


def working_set(t):
    handle = kernel32.OpenProcess(0x1410, False, t.app.process.pid)
    try:
        return win32process.GetProcessMemoryInfo(handle)["WorkingSetSize"]
    finally:
        kernel32.CloseHandle(handle)


def next_drop(t, seconds):
    """When most of the memory went back."""
    most, end = working_set(t), time.time() + seconds
    while time.time() < end:
        now = working_set(t)
        if now < most * 0.6:
            return time.time()
        most = max(most, now)
        time.sleep(0.2)
    raise Fail(f"it keeps {most >> 20} MB for {seconds} seconds")


@check("memory goes back when nothing happens", "After 10 idle seconds it gives memory back, at most every 20 seconds")
def _(t):
    t.app.stop()
    began = time.time()
    t.app.launch()
    first = next_drop(t, 20)
    true(f"the first time after {first - began:.1f} seconds", 9.5 <= first - began <= 16)
    t.app.capture()
    keys("esc")
    t.app.no_overlay()
    second = next_drop(t, 45)
    true(f"again {second - first:.1f} seconds later", second - first >= 19.5)


# The icon and its messages

def explorer_says(t):
    """What a screen reader finds on the taskbar. The names of icons are their tips."""
    process = win32process.GetWindowThreadProcessId(win32gui.FindWindow("Shell_TrayWnd", None))[1]
    return subprocess.run([t.app.names, str(process), "--state"], capture_output=True, timeout=60).stdout.decode("utf-8", "replace")


def tip(t, text):
    wait(f"the icon says {text!r}", lambda: text in explorer_says(t), 10, 0.5)


@check("the tip of the icon", "The tip says what a click does, in the chosen language", "The tip while recording says a click stops it")
def _(t):
    tip(t, "OddSnap - Click to capture, right-click for menu")
    t.app.start({"TrayLeftClickAction": 1})
    tip(t, "Click for history")
    t.app.start(RECORDS | {"InterfaceLanguage": "de"})
    tip(t, "Klicken zum Aufnehmen")
    t.app.start(RECORDS)
    t.page.to_front()
    t.app.capture("record")
    drag(*FREE)
    t.app.part("Stop", seconds=10)
    tip(t, "OddSnap recording - click to stop")
    t.app.press("Discard")
    tip(t, "OddSnap - Click to capture, right-click for menu")


@check("the icon on a light and a dark taskbar", "Icon is the logo in white on a dark taskbar and black on a light one", "It changes at once when Windows switches between light and dark")
def _(t):
    def switch(is_light):
        with winreg.CreateKey(winreg.HKEY_CURRENT_USER, LOOKS) as looks:
            winreg.SetValueEx(looks, "SystemUsesLightTheme", 0, winreg.REG_DWORD, is_light)
        answer = ctypes.c_size_t()
        user32.SendMessageTimeoutW(0xFFFF, 0x1A, 0, "ImmersiveColorSet", 2, 2000, ctypes.byref(answer))

    def look():
        """How many pixels of the icon are light, and how many are dark."""
        move(500, 500)
        seen = pixels(screen(t.app.tray_place()))
        return int((seen.min(axis=-1) > 225).sum()), int((seen.max(axis=-1) < 25).sum())

    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, LOOKS) as looks:
            before = winreg.QueryValueEx(looks, "SystemUsesLightTheme")[0]
    except OSError:
        before = 0
    try:
        for is_light in (1, 0, 1):
            switch(is_light)
            wait(f"a {'black' if is_light else 'white'} logo, not {look()}", lambda: look()[is_light] >= 8 and (is_light or look()[0] < 300), 5)
    finally:
        switch(before)
        time.sleep(1)


@check("the rows of the menu of the icon", "Each shows its icon and its shortcut", "The menu is made again each time, so language, shortcuts and recording are right", settings=RECORDS)
def _(t):
    def written(row):
        """How much is written at the end of a row, where its shortcut is. Its name does not tell the shortcut."""
        found = pixels(screen((row.right - 60, row.top + 4, row.right - 4, row.bottom - 4)))
        return int((abs(found - found[0, 0]).max(axis=-1) > 60).sum())

    rows = {row.name.split("\t")[0]: row for row in t.app.open_tray()}
    move(5, 500)
    time.sleep(0.3)
    ends = {name: written(row) for name, row in rows.items()}
    with_keys = ("Rectangle select", "OCR", "Color picker", "Record")
    true(f"a shortcut at the end of {with_keys}: {ends}", all(ends[name] >= 40 for name in with_keys))
    true(f"none at the end of the others: {ends}", all(ends[name] < 12 for name in ends if name not in with_keys))
    for name, row in rows.items():
        # The icon is before the text. There is more than one color where something is drawn.
        square = pixels(screen((row.left + 4, row.top + 3, row.left + 30, row.bottom - 3)))
        drawn = int((abs(square - square[0, 0]).max(axis=-1) > 60).sum())
        true(f"an icon for {name} ({drawn} pixels)", drawn >= 12)
    keys("esc")
    wait("the menu is gone", lambda: not t.app.menu())

    add_settings(t, InterfaceLanguage="de", ScanHotkeyModifiers=7, ScanHotkeyKey=ord("9"))
    # It reads the file again before it opens this.
    t.app.run("toolbar"), t.app.run("toolbar")
    rows = t.app.open_tray()
    names = [row.name for row in rows]
    move(5, 500)
    time.sleep(0.3)
    true(f"German in {names}", any("Einstellungen" in name for name in names) and not any(name.startswith("Settings") for name in names))
    ends = {row.name: written(row) for row in rows}
    true(f"five rows have a shortcut now: {ends}", sum(end >= 40 for end in ends.values()) == 5)
    keys("esc")
    before = len(names)
    t.app.capture("record")
    drag(*FREE)
    time.sleep(1.5)
    names = [row.name for row in t.app.open_tray()]
    same(f"rows with Pause: {names}", len(names), before + 1)
    keys("esc")
    t.app.tray_click()
    t.file("mp4", seconds=15)
    t.app.stop()


NOTIFICATIONS = Path(os.environ.get("LOCALAPPDATA", ".")) / "Microsoft/Windows/Notifications"


def told(text):
    """How often Windows keeps this text of a notification."""
    count = 0
    for file in NOTIFICATIONS.glob("wpndatabase.db*"):
        try:
            count += file.read_bytes().count(text.encode("utf-8"))
        except OSError:
            pass
    return count


READY = {"ShowReadyNotification": True}


@check("the ready message", "Setting: \"OddSnap ready\" message from the system at start, with the shortcuts to use; off by default", "The ready message changes when the capture or color shortcut is not set", fresh=True)
def _(t):
    def after(settings, title="OddSnap ready"):
        """The texts of the message that is new after a start with these."""
        texts = ["Alt+Shift+S to capture, Alt+Shift+C for colors", "Alt+Shift+S to capture. Right-click the tray icon for more tools.",
                 "Alt+Shift+C for colors. Left-click the tray icon to capture.", "Left-click the tray icon to capture; right-click it for tools."]
        before = {text: told(text) for text in texts}
        t.app.start(settings, is_new=True)
        end = time.time() + 5
        while time.time() < end:
            new = [n for n, text in enumerate(texts) if told(text) > before[text]]
            if new:
                return new
            time.sleep(0.3)
        return []

    no_s, no_c = {"HotkeyModifiers": 0, "HotkeyKey": 0}, {"PickerHotkeyModifiers": 0, "PickerHotkeyKey": 0}
    same("with both shortcuts", after(READY), [0])
    same("without the color", after(READY | no_c), [1])
    same("without the capture", after(READY | no_s), [2])
    same("without both", after(READY | no_s | no_c), [3])
    same("by default", after({}), [])


@check("no ready message when there is something else to say", "The ready message is not shown when \"What's new\" is due, or when a shortcut failed", settings=READY)
def _(t):
    text = "Alt+Shift+S to capture, Alt+Shift+C for colors"
    before = told(text)
    t.app.restart()
    wait("the message when all is well", lambda: told(text) > before)
    with Internet(t, "refuse"):
        before = told(text)
        t.app.start(READY | {"ShowNewsAfterUpdate": True, "LastNewsSeen": "v0.1.0"})
        time.sleep(4)
        # Windows can have forgotten older ones meanwhile.
        true(f"messages when there is news: {told(text) - before}", told(text) <= before)
    t.app.start(READY)
    t.app.quit()
    try:
        true("this takes Alt+Shift+T", user32.RegisterHotKey(None, 1, 5, ord("T")))
        before = told(text)
        t.app.launch()
        t.app.message("Hotkey conflict")
        time.sleep(3)
        same("messages when a shortcut failed", told(text) - before, 0)
    finally:
        user32.UnregisterHotKey(None, 1)
        t.app.stop()


# Shortcuts

@check("the GIF shortcut stops any recording", "The GIF shortcut stops a running recording of any kind", settings=RECORDS | {"ToolHotkeys": {"_recordGif": [7, 0x39]}})
def _(t):
    t.app.capture("record")
    drag(*FREE)
    t.app.part("Stop", seconds=10)
    time.sleep(1.2)
    keys("ctrl+alt+shift+9")
    wait("the recording is over", lambda: not t.app.find("Stop"), 10)
    true("it is a video", t.file("mp4", seconds=15).stat().st_size > 1000)
    same("the capture screen", t.app.overlay(), None)


# Commands

@check("reading text by command", "text, ocr: reads text", settings={"OcrAutoCopyToClipboard": True})
def _(t):
    notes = Page("notes")
    try:
        notes.to_front()
        write("Seven green houses")
        # The line that blinks would be read as a part of the last letter.
        keys(*["enter"] * 6)
        time.sleep(0.4)
        same("what is written there", notes.text().strip(), "Seven green houses")
        left, top, right, _ = win32gui.GetWindowRect(notes.window)
        for word in ("text", "ocr"):
            copy()
            t.app.capture(word)
            time.sleep(0.4)
            drag(left + 10, top + 34, right - 40, top + 90, steps=20)
            t.app.no_overlay()
            t.snap(f"after {word}")
            end = time.time() + 15
            while "seven green houses" not in (copied_text() or "").lower():
                if time.time() > end:
                    raise Fail(f"after {word}: {copied_text()!r} is copied, and it says {t.app.text()!r}")
                time.sleep(0.2)
            t.app.calm()
    finally:
        notes.close()


@check("recording by command", "record: starts or stops recording in the chosen format", "gif: starts a GIF recording, or stops the recording that runs", settings=RECORDS)
def _(t):
    # What starts it, what stops it, and what comes of it.
    for starts, stops, ending in (("record", "record", "mp4"), ("record", "gif", "mp4"), ("gif", "gif", "gif")):
        shutil.rmtree(CAPTURES, ignore_errors=True)
        t.app.capture(starts)
        drag(*FREE)
        t.app.part("Stop", seconds=10)
        time.sleep(1.5)
        t.app.run(stops)
        file = t.file(ending, seconds=20)
        same(f"files after {starts} and {stops}", [one.suffix for one in t.files()], [f".{ending}"])
        wait("the recording is over", lambda: not t.app.find("Stop"), 10)
        true(f"{file.name} is not empty", file.stat().st_size > 1000)
        t.app.calm()


# Quitting

def length_of(file):
    """Seconds of a recording that can be played to its end."""
    told = subprocess.run(["ffprobe", "-v", "error", "-count_frames", "-select_streams", "v:0", "-show_entries", "stream=nb_read_frames:format=duration", "-of", "json", str(file)], capture_output=True, text=True)
    same("what ffprobe complains about", told.stderr.strip(), "")
    told = json.loads(told.stdout)
    true("it has pictures", int(told["streams"][0]["nb_read_frames"]) > 5)
    return float(told["format"]["duration"])


def start_recording(t):
    t.app.capture("record")
    drag(*FREE)
    t.app.part("Stop", seconds=10)
    time.sleep(2.5)


@check("Quit while recording", "Quit while recording stops and saves the recording first", settings=RECORDS)
def _(t):
    start_recording(t)
    t.app.tray("Quit")
    same("how it ended", t.app.wait_end(30), 0)
    files = t.files("mp4")
    same("recordings", len(files), 1)
    true("its length", 1.5 < length_of(files[0]) < 12)


@check("signing out while recording", "Signing out or shutting down waits for the recording, as long as the system allows", "Signing out or shutting down also waits for the recording, as long as Windows allows", settings=RECORDS)
def _(t):
    start_recording(t)
    answer = ctypes.c_size_t()
    handles = [t.app.tray_window()] + [window.handle for window in t.app.windows()]
    for handle in handles:
        true("it answers whether Windows may end", user32.SendMessageTimeoutW(handle, 0x11, 0, 0, 2, 5000, ctypes.byref(answer)))
        same("what it answers", answer.value, 1)
    # Windows ends the program once all of them have answered this.
    for handle in handles:
        user32.SendMessageTimeoutW(handle, 0x16, 1, 0, 0, 20000, ctypes.byref(answer))
    t.app.stop()
    files = t.files("mp4")
    same("recordings", len(files), 1)
    true("its length", 1.5 < length_of(files[0]) < 12)


@check("signing out that was called off", settings=RECORDS)
def _(t):
    answer = ctypes.c_size_t()
    user32.SendMessageTimeoutW(t.app.tray_window(), 0x11, 0, 0, 2, 5000, ctypes.byref(answer))
    user32.SendMessageTimeoutW(t.app.tray_window(), 0x16, 0, 0, 2, 5000, ctypes.byref(answer))
    t.app.capture()
    drag(*FREE)
    same("it still captures", place_of(t.picture()), FREE)


@check("Quit while a capture counts down", "A capture that is counting down is cancelled", settings={"CaptureDelaySeconds": 5})
def _(t):
    t.app.run("fullscreen")
    began = time.time()
    wait("the countdown", lambda: any("Capturing in" in " ".join(message) for message in t.app.messages()), 3)
    t.app.tray("Quit")
    same("how it ended", t.app.wait_end(), 0)
    true("it ended before the picture was due", time.time() - began < 5)
    time.sleep(max(0, began + 6.5 - time.time()))
    same("files", t.files(), [])


# The internet

@check("when it looks for updates", "Looked for 3 seconds after start, when the setting is on")
def _(t):
    with Internet(t, "refuse") as net:
        began = time.time()
        t.app.start({"AutoCheckForUpdates": True})
        wait("it asks", lambda: net.asked, 12)
        after = net.asked[0][0] - began
        true(f"it asks {after:.1f} seconds after the start", 3 <= after < 8)
        time.sleep(1)
        same("messages without internet", t.app.messages(), [])
        net.asked.clear()
        t.app.start({"AutoCheckForUpdates": False})
        time.sleep(7)
        same("what it asks with the setting off", net.asked, [])


@check("looking for updates without an answer", "A check gives up after 8 seconds (Services/UpdateService.cs:161", errors=True)
def _(t):
    with Internet(t, "hang") as net:
        t.app.start()
        open_about(t)
        # Opening the settings looks too, and it has to end first.
        time.sleep(9)
        net.asked.clear()
        t.app.press("Check for updates", window=SETTINGS)
        wait("it asks", lambda: net.asked, 3)
        text = t.app.message("Update check failed", 14)
        after = time.time() - net.asked[0][0]
        true(f"it gives up after {after:.1f} seconds", 7.5 <= after <= 12)
        true(f"too slow in {text!r}", "timed out" in text)
        net.how = "refuse"
        t.app.calm()
        open_about(t)
        time.sleep(1.5)
        t.app.press("Check for updates", window=SETTINGS)
        wait("another text without internet", lambda: any("could not reach" in text for _, text in t.app.messages()), 14)


@check("what is new without an answer", "Gives up after 15 seconds")
def _(t):
    with Internet(t, "hang") as net:
        t.app.start({"ShowNewsAfterUpdate": True, "LastNewsSeen": "v0.1.0"}, is_new=True)
        wait("it asks", lambda: net.asked, 5)
        since = net.asked[0][0]
        time.sleep(max(0, since + 13 - time.time()))
        true("it still waits after 13 seconds", "whats-new.load" not in t.app.log())
        wait("it gives up", lambda: "whats-new.load" in t.app.log(), 6)
        same("windows", t.app.windows(), [])
        same("the version that was seen", t.app.settings()["LastNewsSeen"], "v0.1.0")


@check("no news after the setup", "Not shown to someone who just did setup", "Version whose news was last shown", settings=NEW, fresh=True)
def _(t):
    with Internet(t, "refuse") as net:
        t.app.start(NEW | {"ShowNewsAfterUpdate": True}, is_new=True)
        set_up_window(t)
        skip(t)
        wait("this version counts as seen", lambda: t.app.settings().get("LastNewsSeen") == f"v{VERSION}")
        time.sleep(1.5)
        same("what it asks", net.asked, [])
        same("windows", t.app.windows(NEWS), [])


@check("news that is turned off", "Turned off, that version counts as seen, so old news never comes back")
def _(t):
    with Internet(t, "refuse") as net:
        t.app.start({"ShowNewsAfterUpdate": False, "LastNewsSeen": "v0.1.0"})
        wait("this version counts as seen", lambda: t.app.settings()["LastNewsSeen"] == f"v{VERSION}")
        # The same file goes on, with what was seen in it.
        t.app.stop()
        net.asked.clear()
        add_settings(t, ShowNewsAfterUpdate=True)
        t.app.launch()
        time.sleep(3)
        same("what it asks after turning it on", net.asked, [])


@check("the real list of releases on GitHub", "A new version shows \"Update available\" once per start; nothing is downloaded by itself",
       "It reads a small file of the newest GitHub release, not GitHub's API, which has an hourly limit", "The answer is kept 15 minutes; \"Check now\" always asks again",
       "A check by hand without news says \"OddSnap is up to date\"", "Shown once per version, in the bottom right corner, without taking the keyboard",
       "The text comes from the release on GitHub, only the part under \"What's new\"", "Without internet or notes nothing shows; without internet the next start tries again",
       "The notes are in English, left to right, in every language", "Buttons: Don't show again, Website, Close; Escape closes")
def _(t):
    """The only check that asks a real service. An older version is written next to the program, so there is a newer one."""
    with Copy(t, "installed", "installed") as copy:
        ask_github(Tools(app=copy, page=t.page, log_start=0, began=time.time()), copy.root)


def ask_github(t, root):
    folder = root / "current"
    news = {"ShowNewsAfterUpdate": True, "LastNewsSeen": "v0.1.0"}
    title = "الجديد في OddSnap"
    is_news = lambda: t.app.windows(NEWS) or t.app.windows(title)
    with Internet(t, "real") as net:
        t.app.stop()
        manifest(folder, "0.11.3")
        t.app.start({"AutoCheckForUpdates": True})
        true("which one", "is ready" in t.app.message("Update available", 20))
        true(f"what it asks: {net.hosts()}", "github.com" in net.hosts() and "api.github.com" not in net.hosts())
        packages = root / "packages"
        same("what it downloaded", [file for file in packages.rglob("*") if file.is_file()] if packages.exists() else [], [])
        t.app.calm()
        net.asked.clear()
        open_about(t)
        time.sleep(3)
        same("what it asks again after a minute", net.asked, [])
        same("a second message", [title for title, _ in t.app.messages()], [])
        t.app.press("Check for updates", window=SETTINGS)
        wait("the button asks again", lambda: net.asked, 8)
        true(f"what the button asks: {net.hosts()}", "api.github.com" not in net.hosts())

        t.app.stop()
        manifest(folder, "99.0.0")
        t.app.start()
        open_about(t)
        time.sleep(4)
        t.app.press("Check for updates", window=SETTINGS)
        t.app.message("OddSnap is up to date", 14)

        # What is new. First without internet, then with a version that has no notes, then a real one in Arabic.
        t.app.stop()
        manifest(folder, "0.11.4")
        net.how = "refuse"
        net.asked.clear()
        t.app.start(news)
        wait("it asks for the notes", lambda: net.asked, 8)
        time.sleep(2)
        same("windows without internet", is_news(), [])
        same("remembered without internet", t.app.settings()["LastNewsSeen"], "v0.1.0")
        net.how = "real"
        t.app.stop()
        t.page.to_front()
        t.app.launch()
        window = wait("the news at the next start", is_news, 20)[0]
        wait("this version counts as seen", lambda: t.app.settings()["LastNewsSeen"] == "v0.11.4")
        same("what has the keyboard", front(), t.page.window)
        work = win32api.GetMonitorInfo(win32api.MonitorFromPoint((0, 0), 1))["Work"]
        true(f"{window.area} is in the corner of {work}", 0 <= work[2] - window.area[2] <= 32 and 0 <= work[3] - window.area[3] <= 32)
        time.sleep(0.5)
        text = t.app.text()
        true("the notes are there", len(text) > 200)
        for other in ("Other downloads", "Report it here", "Already installed", "winget", "These are for most computers"):
            true(f"nothing of {other!r}", other not in text)

        t.app.start(news | {"InterfaceLanguage": "ar"})
        window = wait("the news in Arabic", is_news, 20)[0]
        same("its title", window.title, title)
        time.sleep(0.5)
        notes = [part for part in t.app.parts(title) if part.kind == "text" and part.is_shown and len(part.name) > 25 and window.area[1] + 60 < part.top < window.area[3] - 90]
        true("the notes are there", notes)
        english = [part for part in notes if sum(letter.isascii() for letter in part.name) > 0.9 * len(part.name)]
        same("notes in English", len(english), len(notes))
        # Read from the left: that is where lines begin.
        true(f"they begin at the left: {notes[0]}", notes[0].left - window.area[0] < 70)
        t.app.part("عدم الإظهار مجددًا", window=title, kind="button")
        bring(window.handle)
        keys("esc")
        t.app.no_window(title)
        true("Esc is not Don't show again", t.app.settings()["ShowNewsAfterUpdate"])
        net.asked.clear()
        t.app.stop()
        t.app.launch()
        time.sleep(4)
        same("the same news again", (is_news(), net.asked), ([], []))

        t.app.start(news)
        wait("the news", is_news, 20)
        for name in ("Don't show again", "Website", "Close"):
            t.app.part(name, window=NEWS, kind="button")
        press(t, "Close", NEWS)
        t.app.no_window(NEWS)
        true("Close is not Don't show again", t.app.settings()["ShowNewsAfterUpdate"])
        t.app.start(news)
        wait("the news", is_news, 20)
        press(t, "Don't show again", NEWS)
        t.app.no_window(NEWS)
        wait("never again", lambda: not t.app.settings()["ShowNewsAfterUpdate"])

        t.app.stop()
        manifest(folder, "0.0.1")
        t.app.start(news)
        wait("a version without notes counts as seen", lambda: t.app.settings()["LastNewsSeen"] == "v0.0.1", 20)
        time.sleep(1)
        same("windows without notes", is_news(), [])


# Other copies

class Copy(App):
    """The program in another folder. `kind`: "alone", "portable" or "installed"."""
    def __init__(self, t, name, kind):
        t.app.stop()
        self.root = WORK / name
        shutil.rmtree(self.root, ignore_errors=True)
        folder = self.root if kind == "alone" else self.root / "current"
        folder.mkdir(parents=True)
        shutil.copy(t.app.program, folder / "OddSnap.exe")
        if kind != "alone":
            manifest(folder)
        if kind == "portable":
            (self.root / ".portable").touch()
        super().__init__(folder / "OddSnap.exe", t.app.names)
        self.data, self.wanted = USUAL_DATA if kind == "installed" else self.root / "OddSnap", {}
        if kind == "installed":
            shutil.rmtree(self.data, ignore_errors=True)

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.stop()
        time.sleep(0.3)
        shutil.rmtree(self.root, ignore_errors=True), shutil.rmtree(USUAL_DATA, ignore_errors=True)

    def start(self, settings=None, arguments=(), is_new=False):
        self.stop()
        file = self.data / "settings.json"
        now = self.settings() if file.exists() and not is_new else {}
        write_settings(now | USUAL | (settings or {}), file)
        self.launch(*arguments)

    def settings(self):
        return json.loads((self.data / "settings.json").read_text(encoding="utf-8-sig"))


def forget_usual():
    """The settings of other copies. Before and after a check that has some."""
    for folder in (USUAL_DATA, APP_DATA / "Yoink"):
        shutil.rmtree(folder, ignore_errors=True)


# Whoever has the program alone chose nothing about starting with Windows.
QUIET = {"HasCompletedSetup": True, "MuteSounds": True, "AutoCheckForUpdates": False, "ShowNewsAfterUpdate": False, "LastNewsSeen": "v0.1.0", "DisableAnimations": True, "FileNameTemplate": "shot"}


def registry(path, name):
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, path) as key:
            return winreg.QueryValueEx(key, name)[0]
    except OSError:
        return None


def forget_entries():
    START_MENU.unlink(missing_ok=True)
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, RUN, 0, winreg.KEY_SET_VALUE) as key:
            winreg.DeleteValue(key, "OddSnap")
    except OSError:
        pass
    try:
        winreg.DeleteKey(winreg.HKEY_CURRENT_USER, LIST)
    except OSError:
        pass


def list_as_app(folder):
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER, LIST) as key:
        for name, value in (("DisplayName", "OddSnap"), ("InstallLocation", str(folder)), ("UninstallString", f'"{folder}\\OddSnap.exe" --uninstall')):
            winreg.SetValueEx(key, name, 0, winreg.REG_SZ, value)


@check("the program alone in a folder", "Any copy that is not installed counts as portable", "It is not in Windows' list of apps", "Start with Windows and Start menu are off by default", "History is in OddSnap\\History, captures in Screenshots next to it")
def _(t):
    with Copy(t, "alone é", "alone") as copy:
        forget_entries()
        # As an older version left it. Not with this folder: then it would be an installed one.
        list_as_app(WORK / "no longer there")
        forget_usual()
        write_settings(QUIET, copy.data / "settings.json")
        copy.launch()
        copy.run("fullscreen")
        files = wait("a picture in Screenshots", lambda: list((copy.root / "Screenshots").rglob("*.png")), 10)
        same("pictures", len(files), 1)
        wait("the history", lambda: (copy.data / "History/history.db").exists())
        wait("its own settings are written", lambda: copy.settings()["LastNewsSeen"] == f"v{VERSION}")
        same("starting with Windows and the Start menu", (copy.settings()["StartWithWindows"], copy.settings()["CreateStartMenuShortcut"]), (False, False))
        time.sleep(1)
        same("what Windows starts, and the Start menu", (registry(RUN, "OddSnap"), START_MENU.exists()), (None, False))
        # The entry of another folder is not its own to take away, and it makes none.
        same("the entry of another one", registry(LIST, "InstallLocation"), str(WORK / "no longer there"))
        copy.stop()
        forget_entries()
        copy.launch()
        time.sleep(2)
        same("the list of apps", registry(LIST, "DisplayName"), None)
        same("pictures in the usual folder", t.files(), [])
        same("the usual folder of settings", USUAL_DATA.exists(), False)


@check("the first start of the program alone")
def _(t):
    with Copy(t, "alone and new", "alone") as copy:
        copy.launch()
        window = copy.window(SETUP, 12)
        win32gui.PostMessage(window.handle, win32con.WM_CLOSE, 0, 0)
        wait("its own settings", lambda: (copy.data / "settings.json").exists() and copy.settings()["HasCompletedSetup"])


@check("the portable copy", "A zip that keeps settings, history and pictures in its own folder", "Data is in the outer folder, so updates don't delete it", "Data that older versions kept in the update folder is moved out once")
def _(t):
    with Copy(t, "portable", "portable") as copy:
        forget_usual()
        history = set(USUAL_HISTORY.rglob("*")) if USUAL_HISTORY.exists() else set()
        old = copy.root / "current/OddSnap"
        write_settings(QUIET | {"FileNameTemplate": "from before"}, old / "settings.json")
        copy.launch()
        copy.run("fullscreen")
        files = wait("a picture in Screenshots", lambda: list((copy.root / "Screenshots").rglob("*.png")), 10)
        true(f"its name has the old settings: {files}", files[0].name.startswith("from before"))
        wait("the history", lambda: (copy.data / "History/history.db").exists())
        same("the old folder", old.exists(), False)
        same("the usual folder of settings", USUAL_DATA.exists(), False)
        same("the usual history", set(USUAL_HISTORY.rglob("*")) if USUAL_HISTORY.exists() else set(), history)
        # What is there now is not replaced by something old.
        copy.stop()
        write_settings(QUIET | {"FileNameTemplate": "older"}, old / "settings.json")
        copy.launch()
        same("the settings", copy.settings()["FileNameTemplate"], "from before")


@check("the portable copy where OddSnap was before", "It keeps using the usual data folder if older OddSnap or Yoink settings are there")
def _(t):
    for name in ("OddSnap", "Yoink"):
        with Copy(t, "portable", "portable") as copy:
            forget_usual()
            write_settings(QUIET | {"FileNameTemplate": f"from {name}", "SaveDirectory": str(CAPTURES)}, APP_DATA / name / "settings.json")
            copy.launch()
            copy.run("fullscreen")
            file = wait("a picture", lambda: t.files("png"), 10)[-1]
            true(f"{file.name} has the settings of {name}", file.name.startswith(f"from {name}"))
            wait("the usual settings", (USUAL_DATA / "settings.json").exists)
            same("a folder of its own", copy.data.exists(), False)
        forget_usual()
        shutil.rmtree(CAPTURES, ignore_errors=True)


@check("another copy while the installed one runs")
def _(t):
    with Internet(t, "refuse"), Copy(t, "installed", "installed") as copy:
        copy.start()
        written = (DATA / "settings.json").stat().st_mtime_ns
        same("how the other one ended", subprocess.Popen([t.app.program]).wait(15), 0)
        copy.window(SETTINGS, 12)
        same("the settings of the other one", (DATA / "settings.json").stat().st_mtime_ns, written)


@check("a second start when the first hangs", "The second start waits up to 30 s until the first one listens, so nothing that was asked during a slow start is lost")
def _(t):
    handle = kernel32.OpenProcess(0x800, False, t.app.process.pid)
    ctypes.windll.ntdll.NtSuspendProcess(handle)
    try:
        # Windows itself takes one call for a program that hangs, so the first one ends at once. The next finds nobody.
        subprocess.Popen([t.app.program, "settings"]).wait(10)
        second = subprocess.Popen([t.app.program, "fullscreen"])
        time.sleep(3)
        same("it still waits", second.poll(), None)
        same("its windows", windows_of(second.pid), [])
    finally:
        ctypes.windll.ntdll.NtResumeProcess(handle)
        kernel32.CloseHandle(handle)
    same("how it ended", second.wait(10), 0)
    t.picture()


@check("asked while the first one is starting", "The second start waits up to 30 s until the first one listens, so nothing that was asked during a slow start is lost")
def _(t):
    for asked in ("history", "settings", "history"):
        t.app.stop()
        first = t.app.process = subprocess.Popen([t.app.program])
        time.sleep(0.05)
        second = subprocess.Popen([t.app.program, asked])
        # Either of them can be the one that stays.
        gone = wait("one of them ends", lambda: next((one for one in (first, second) if one.poll() is not None), None), 20)
        t.app.process = second if gone is first else first
        t.app.window(SETTINGS, 15)


# Removing it

def updater_that_tells(folder):
    """In place of Update.exe: it writes down what it was asked. Windows has a compiler for it."""
    source, told = WORK / "told.cs", WORK / "asked of the updater.txt"
    told.unlink(missing_ok=True)
    source.write_text('class P { static void Main(string[] a) { System.IO.File.WriteAllText(@"%s", string.Join(" ", a)); } }' % told, encoding="utf-8")
    compiler = Path(os.environ["WINDIR"]) / "Microsoft.NET/Framework64/v4.0.30319/csc.exe"
    made = subprocess.run([str(compiler), "/nologo", "/target:winexe", f"/out:{folder / 'Update.exe'}", str(source)], capture_output=True, text=True)
    same(f"making it: {made.stdout}", made.returncode, 0)
    return told


@check("removing the installed copy", "Removes settings, logs, sticker models and translation parts", "Stops translation programs that still run from its folders", "Captures and history in Pictures stay",
       "History that an old version kept with the settings is first copied to Pictures", "The installed copy is then removed by its installer")
def _(t):
    with Copy(t, "to remove", "installed") as copy:
        forget_entries()
        (copy.root / "Update.exe").unlink()
        told = updater_that_tells(copy.root)
        write_settings(QUIET | {"StartWithWindows": True, "CreateStartMenuShortcut": True, "WriteDiagnosticLogs": True, "SaveDirectory": str(CAPTURES)}, USUAL_DATA / "settings.json")
        copy.launch()
        wait("the startup entry", lambda: registry(RUN, "OddSnap"))
        wait("the shortcut in the Start menu", START_MENU.exists)
        copy.run("fullscreen")
        capture = t.file("png")
        time.sleep(1)
        kept = {file for file in USUAL_HISTORY.rglob("*") if file.is_file() and not file.name.endswith(("-wal", "-shm"))}
        true("history", kept)
        copy.stop()
        # What was downloaded, with a program that still runs, and the history of a very old version.
        for name in ("parts/model.onnx", "translation/lib/part.txt"):
            (USUAL_DATA / name).parent.mkdir(parents=True, exist_ok=True)
            (USUAL_DATA / name).write_bytes(b"part")
        shutil.copy(Path(os.environ["WINDIR"]) / "System32/PING.EXE", USUAL_DATA / "translation/python.exe")
        runs = subprocess.Popen([str(USUAL_DATA / "translation/python.exe"), "-n", "120", "127.0.0.1"], stdout=subprocess.DEVNULL)
        (USUAL_DATA / "history").mkdir()
        old = {USUAL_HISTORY / "very old.png": b"very old", USUAL_HISTORY / "clash.png": b"mine"}
        (USUAL_DATA / "history/very old.png").write_bytes(b"very old"), (USUAL_DATA / "history/clash.png").write_bytes(b"another")
        (USUAL_HISTORY / "clash.png").write_bytes(b"mine")
        try:
            same("how it ended, without a question", subprocess.Popen([copy.program, "--uninstall"]).wait(30), 0)
            same("the folder of the settings", USUAL_DATA.exists(), False)
            true("the program from it was ended", runs.wait(5) is not None)
            true("the capture stays", capture.exists())
            same("history that is gone", {file for file in kept if not file.exists()}, set())
            for file, content in old.items():
                true(f"{file.name} is in the history", file.exists() and file.read_bytes() == content)
            true("both pictures with the same name", any(file.read_bytes() == b"another" for file in USUAL_HISTORY.glob("clash*.png")))
            same("what the updater was asked", wait("the updater is asked", lambda: told.exists() and told.read_text(), 10), "--uninstall --silent")
            same("what Windows starts, and the Start menu", (registry(RUN, "OddSnap"), START_MENU.exists()), (None, False))
        finally:
            if runs.poll() is None:
                runs.kill()
            for file in USUAL_HISTORY.glob("clash*.png"):
                file.unlink()
            (USUAL_HISTORY / "very old.png").unlink(missing_ok=True)
            forget_entries()


@check("removing one from before the installer", "Removes the entry in the list of apps")
def _(t):
    with Copy(t, "Programs", "alone") as copy:
        forget_entries()
        list_as_app(copy.root)
        write_settings(QUIET | {"StartWithWindows": False, "CreateStartMenuShortcut": False}, USUAL_DATA / "settings.json")
        copy.launch()
        time.sleep(1)
        true("it is in the list", registry(LIST, "DisplayName"))
        copy.stop()
        same("how it ended", subprocess.Popen([copy.program, "/uninstall"]).wait(30), 0)
        same("the list of apps", registry(LIST, "DisplayName"), None)
        same("the folder of the settings", USUAL_DATA.exists(), False)


@check("removed from the list of Windows", "Uninstall from Windows' list keeps settings and only removes startup and menu entries")
def _(t):
    with Copy(t, "installed", "installed") as copy:
        try:
            copy.start({"StartWithWindows": True, "CreateStartMenuShortcut": True})
            wait("the startup entry", lambda: registry(RUN, "OddSnap"))
            wait("the shortcut in the Start menu", START_MENU.exists)
            time.sleep(0.5)
            copy.stop()
            settings, files = (USUAL_DATA / "settings.json").read_bytes(), {file for file in USUAL_DATA.rglob("*") if file.is_file()}
            # This is how the updater asks it before it deletes the program.
            same("how it ended", subprocess.Popen([copy.program, "--veloapp-uninstall", VERSION]).wait(30), 0)
            same("what Windows starts, and the Start menu", (registry(RUN, "OddSnap"), START_MENU.exists()), (None, False))
            same("the settings", (USUAL_DATA / "settings.json").read_bytes(), settings)
            same("files that are gone", files - set(USUAL_DATA.rglob("*")), set())
        finally:
            forget_entries()


# Logs

@check("how many logs there are", "Keeps 30 files")
def _(t):
    t.app.stop()
    folder = DATA / "logs"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    days = [(datetime.date(2024, 1, 1) + datetime.timedelta(days=n)).strftime("%Y%m%d") for n in range(45)]
    for day in days:
        (folder / f"oddsnap-{day}.log").write_text("old\n")
    (folder / "mine.txt").write_text("stays")
    t.app.launch()
    logs = lambda: sorted(file.name for file in folder.glob("*.log"))
    wait("30 files", lambda: len(logs()) == 30)
    same("the newest stay", logs()[:29], [f"oddsnap-{day}.log" for day in days[-29:]])
    true("a file of somebody else stays", (folder / "mine.txt").exists())


@check("a very long log", "Over 5 MB, only the last 5000 lines are kept")
def _(t):
    t.app.stop()
    file = DATA / "logs" / time.strftime("oddsnap-%Y%m%d.log")
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_text("".join(f"[a line] number {n} of a very long log that nobody has looked at\n" for n in range(90000)), encoding="utf-8")
    true("it is over 5 MB", file.stat().st_size > 5 << 20)
    t.app.launch()
    t.app.capture()
    drag(*FREE)
    t.file()
    wait("it is short", lambda: file.stat().st_size < 1 << 20)
    lines = file.read_text(encoding="utf-8").splitlines()
    old = [line for line in lines if line.startswith("[a line]")]
    true(f"{len(old)} old lines", 4900 <= len(old) <= 5000)
    true(f"the last ones stay, not {old[-1]!r}", "number 89999 " in old[-1])
    true("and new ones come after them", len(lines) > len(old) and not lines[-1].startswith("[a line]"))


@check("secrets in the log", "Keys, tokens and passwords are replaced by [redacted]", fresh=True)
def _(t):
    # The name of a header is wrong, so nothing is sent, and the reason has all of it.
    header = "apikey=AAA111&token=BBB222&password=CCC333: x"
    t.app.start({"AutoUploadScreenshots": True, "ImageUploadDestination": 19,
                 "ImageUploadSettings": {"CustomUploadUrl": "https://127.0.0.1:9/upload", "CustomFileFormName": "file", "CustomResponseUrlPath": "url", "CustomHeaders": header}})
    t.app.run("fullscreen")
    wait("it says why", lambda: "upload.failed" in t.app.log(), 15)
    line = next(line for line in t.app.log().splitlines() if "upload.failed" in line)
    for secret in ("AAA111", "BBB222", "CCC333"):
        true(f"{secret} is not in the log", secret not in t.app.log())
    same(f"what is there instead: {line}", line.count("[redacted]"), 3)


# Questions

@check("a question of OddSnap", "Escape means no", "The button is red when something gets lost", "Without a window behind it, it stays on top in the middle of the screen")
def _(t):
    title = "Discard changes?"
    file = WORK / "asks.png"
    Image.new("RGB", (600, 400), "white").save(file)
    t.app.run("open", str(file))
    editor = t.app.window("Edit picture")
    time.sleep(0.5)
    t.app.press("Rectangle", window="Edit picture")
    x, y = editor.middle
    drag(x - 80, y - 60, x + 80, y + 40)
    t.app.tray("Quit")
    window = t.app.window(title)
    time.sleep(0.4)
    left, top, right, bottom = win32api.GetMonitorInfo(win32api.MonitorFromPoint((0, 0), 1))["Work"]
    true(f"{window.area} is in the middle", abs(window.middle[0] - (left + right) // 2) <= 10 and abs(window.middle[1] - (top + bottom) // 2) <= 40)
    t.page.to_front()
    same("what is on top there", win32gui.GetAncestor(win32gui.WindowFromPoint(window.middle), 2), window.handle)
    move(5, 500)
    time.sleep(0.3)

    def red(name):
        part = t.app.part(name, window=title, kind="button")
        square = pixels(screen((part.left + 3, part.top + 6, part.left + 9, part.bottom - 6)))
        r, g, b = numpy.median(square.reshape(-1, 3), axis=0)
        return r - max(g, b)

    true(f"Discard is red ({red('Discard')})", red("Discard") > 60)
    true(f"Cancel is not ({red('Cancel')})", red("Cancel") < 20)
    bring(window.handle)
    keys("esc")
    t.app.no_window(title)
    time.sleep(0.8)
    true("it still runs, with the picture", t.app.is_running() and t.app.windows("Edit picture"))
    # The picture still has its change, so it asks again.
    t.app.tray("Quit")
    t.app.window(title)
    press(t, "Discard", title)
    same("how it ended", t.app.wait_end(), 0)
