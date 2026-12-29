"""The setup window, the demo, looking for updates, what is new, one copy at a time, logs, questions, quitting while something
runs, and removing OddSnap."""
import importlib.util
import tempfile

import base
from base import *


def tools_of(part):
    """The helpers of another part, without its checks. Under a name of its own, so it stays what it is for `run.py`."""
    before, files = len(CHECKS), dict(sys.modules)
    spec = importlib.util.spec_from_file_location(f"helpers_of_{part}", Path(__file__).with_name(f"part_{part}.py"))
    module = importlib.util.module_from_spec(spec)
    try:
        spec.loader.exec_module(module)
    finally:
        del CHECKS[before:]
        for one in [one for one in sys.modules if one.startswith("part_") and one not in files]:
            del sys.modules[one]
    return module


S = tools_of("more_settings")
SETUP, HOW = "OddSnap", "How it works"
NEW = {"HasCompletedSetup": False}
FREE = (300, 300, 620, 480)
AUTOSTART = CONFIG / "autostart" / "com.jasperdevs.oddsnap.desktop"
ENTRY = SHARE / "applications" / "com.jasperdevs.oddsnap.desktop"
# Where a borrowed check puts frames of an old recording: the program looks in the same folder.
os.environ.setdefault("TEMP", tempfile.gettempdir())


# The setup, as the borrowed checks read it

def set_ups(t, seconds=0):
    find = lambda: [window for window in t.app.windows(SETUP) if window.kind == "managed"]
    return wait("the setup window", find, seconds) if seconds else find()


def beside(t, name, test):
    """The control on the same card as these words. Its own name is what it shows: keys, or what is chosen."""
    def look():
        parts = [part for part in t.app.parts(SETUP) if part.is_shown]
        title = next((part for part in parts if part.kind == "label" and part.name == name), None)
        found = [part for part in parts if title and test(part) and part.left > title.left and abs(part.middle[1] - title.middle[1]) < 22]
        return min(found, key=lambda part: abs(part.middle[1] - title.middle[1])) if found else None
    return wait(f"what is beside {name}", look)


def shown_beside(t, name):
    """What is written on that card, to the right of these words."""
    box = beside(t, name, is_button)
    return [part.name for part in t.app.parts(SETUP) if part.is_shown and part.left >= box.left - 16 and abs(part.middle[1] - box.middle[1]) < 22]


is_button = lambda part: part.kind == "button"
is_list = lambda part: part.kind == "combo box"
is_switch = lambda part: part.kind == "switch"


def choose_keys(t, name, *presses):
    beside(t, name, is_button).click()
    time.sleep(0.2)
    keys(*presses)
    time.sleep(0.5)


def switch_of(t, name, title=SETUP):
    return wait(f"the switch {name}", lambda: next((part for part in t.app.parts(title) if part.is_shown and part.name == name and is_switch(part)), None))


def turn(t, name, title=SETUP):
    switch_of(t, name, title).click()
    time.sleep(0.5)


LISTS = {"Image format": ["PNG", "JPG", "BMP", "WebP"], "Max image size": ["Original", "2160p", "1440p", "1080p", "720p", "480p"]}


def choose_in_list(t, box, name):
    beside(t, box, is_list).click()
    time.sleep(0.4)
    # The list has nothing else, and this order.
    keys("home", *["down"] * LISTS[box].index(name), "enter", pause=0.04)
    wait(f"{box} shows {name}", lambda: any(part.name == name for part in t.app.parts(SETUP) if part.is_shown and part.kind in ("label", "combo box", "toggle button")))
    time.sleep(0.3)


def browse(t, folder):
    """None for Esc."""
    t.app.press("Browse", window=SETUP, kind="button")
    dialog = file_dialog(t)
    if folder is None:
        keys("esc")
    else:
        answer_file(t, folder, dialog)
    wait("the window to choose a folder is gone", lambda: dialog.handle not in [window.handle for window in t.app.windows()], 6)
    time.sleep(0.4)


class Locked(S.held):
    """Others can read the settings, and nobody can write or replace them."""

    def __init__(self):
        super().__init__(DATA / "settings.json", 1)


def open_about(t):
    pane = S.Pane(t, "About", large=False)
    pane.see("Check for updates", S.BUTTON)
    return pane.window


def marked(found):
    """The step with the number in color. A button says that it begins a little further to the right than it does."""
    def color(part):
        middle = part.middle[1]
        square = pixels(screen((part.left - 6, middle - 11, part.left + 38, middle + 11)))
        return (square.max(axis=-1) - square.min(axis=-1)).mean()

    colors = [color(part) for part in found]
    best = max(range(4), key=lambda n: colors[n])
    return best if colors[best] > 20 and sorted(colors)[-2] < colors[best] / 2 else None


BORROWED = (
    "every page of the setup, there and back", "the setup opens the settings at its end", "leaving the setup early keeps what was chosen", "ended halfway through the setup",
    "a command given with the first start waits for the end of the setup", "the setup again with --post-install", "a shortcut that another tool has, in the setup", "keys that cannot be a shortcut alone",
    "a shortcut in the setup that cannot be saved", "the demo in the setup", "the demo without animations", "How it works from the settings", "the kind of picture in the setup", "the longest side in the setup",
    "the folder in the setup", "the end of the setup that cannot be saved", "without history no folder for it", "frames of a recording that was cut off", "settings that cannot be saved",
    "the GIF shortcut stops any recording", "recording by command", "Quit while recording", "Quit while a capture counts down", "when it looks for updates", "looking for updates without an answer", "what is new without an answer",
    "no news after the setup", "news that is turned off", "how many logs there are", "a very long log", "secrets in the log",
)
B = S.lend(
    "setup", BORROWED, SETUP=SETUP, SETTINGS=SETTINGS, move=base.move, bring=to_front, set_ups=set_ups, choose_keys=choose_keys, turn=turn, choose_in_list=choose_in_list, browse=browse, Locked=Locked, open_about=open_about,
    # The other system has a switch for movement that is off on servers.
    marked=marked, user32=SimpleNamespace(SystemParametersInfoW=lambda *_: 1),
)
S.change("looking for updates without an answer", words={"Check for updates": "Check now"})
_how = next(one for one in CHECKS if one.name == "How it works from the settings")
_how.covers = [*_how.covers, "How it works opens a moving demo with 4 steps", "Clicking a step in the demo jumps to it"]
_demo = next(one for one in CHECKS if one.name == "the demo in the setup")
_demo.covers = [*_demo.covers, "The demo shows your real capture shortcut"]
_still = next(one for one in CHECKS if one.name == "the demo without animations")
_still.covers = [*_still.covers, "With animations off each demo step is a still picture"]
set_up_window, set_up_is_gone, press, says, skip, go_to, shortcut, no_capture, Internet = B.set_up_window, B.set_up_is_gone, B.press, B.says, B.skip, B.go_to, B.shortcut, B.no_capture, B.Internet


# The setup

@check("the setup comes first, in the middle and on top", "First start, or setup not finished: the setup window opens before anything else works", "Shortcuts do not work until setup is closed",
       "It stays on top, in the middle, and can't be resized", settings=NEW, fresh=True)
def _(t):
    window = set_up_window(t)
    says(t, "Welcome to OddSnap")
    same("the icon", t.app.tray_item(), None)
    keys("alt+shift+s")
    no_capture(t, "a capture before the end of the setup")
    window = look_now(window.handle)
    x, y = window.middle
    true(f"it is in the middle: {window.area}", abs(x - W // 2) <= 12 and abs(y - H // 2) <= 24)
    before = screen(window.area)
    t.page.to_front()
    same("the page has the keyboard", front(), t.page.window)
    time.sleep(0.5)
    true("it is still over the page", differs(before, screen(window.area), 40) < 0.05)
    to_front(window.handle)
    left, top, right, bottom = window.area
    drag(right - 1, y, right + 120, y)
    drag(right - 1, bottom - 1, right + 90, bottom + 60)
    time.sleep(0.5)
    same("the size after pulling at its edges", look_now(window.handle).size, window.size)
    skip(t)
    wait("the icon in the panel", t.app.tray_item)
    t.app.capture()
    drag(*FREE)
    same("and now it captures", t.picture().size, (FREE[2] - FREE[0], FREE[3] - FREE[1]))


@check("the setup is dragged by an empty place", "It can be dragged by any empty place", settings=NEW, fresh=True)
def _(t):
    set_up_window(t)
    wrong = []
    for where, place in (("the row of the buttons", lambda area: (area[0] + 130, area[3] - 36)), ("the page", lambda area: (area[0] + 12, (area[1] + area[3]) // 2))):
        old = set_ups(t, 1)[0].area
        x, y = place(old)
        drag(x, y, x - 150, y + 30, steps=30)
        time.sleep(0.6)
        new = set_ups(t, 1)[0].area
        # The first dots of a drag only tell that it is one.
        if abs(new[0] - old[0] + 150) > 20 or abs(new[1] - old[1] - 30) > 20:
            wrong.append(f"by {where}: from {old} to {new}")
        same("its size", (new[2] - new[0], new[3] - new[1]), (old[2] - old[0], old[3] - old[1]))
    true(f"it follows the mouse {wrong}", not wrong)


@check("a second start during the setup", settings=NEW, fresh=True)
def _(t):
    set_up_window(t)
    same("how the second one ended", t.app.run().returncode, 0)
    time.sleep(0.7)
    running = subprocess.run(["pgrep", "-cx", t.app.process_name()], capture_output=True, text=True).stdout.strip()
    same("programs that run", running, "1")
    same("windows", [window.title for window in t.app.windows()], [SETUP])


@check("all six shortcuts of the setup", "Page 1 sets six shortcuts: screenshot, center, text, color, sticker, record", "Escape leaves the box as it was", settings=NEW, fresh=True)
def _(t):
    set_up_window(t)
    beside(t, "Screenshot", is_button).click()
    wait("the box waits for keys", lambda: "Alt+Shift+S" not in t.app.text(SETUP))
    keys("esc")
    wait("the box is as it was", lambda: "Alt+Shift+S" in shown_beside(t, "Screenshot"))
    true("the setup is still open", set_ups(t))
    same("the shortcut", shortcut(t, ""), (5, ord("S")))
    # Every box, with keys that no other tool has.
    for name, tool, key in (("Screenshot", "", "q"), ("Center capture", "Center", "w"), ("Text capture", "Ocr", "o"), ("Color picker", "Picker", "p"), ("Sticker", "Sticker", "k"), ("Record", "Gif", "j")):
        choose_keys(t, name, f"ctrl+alt+shift+{key}")
        same(f"the shortcut of {name}", shortcut(t, tool), (7, ord(key.upper())))
        true(f"the box of {name} shows it, not {shown_beside(t, name)}", f"Ctrl+Alt+Shift+{key.upper()}" in shown_beside(t, name))
    skip(t)
    t.page.to_front()
    for key in "qwopkj":
        keys(f"ctrl+alt+shift+{key}")
        wait(f"the capture screen with {key}", t.app.overlay)
        keys("esc")
        t.app.no_overlay()
        time.sleep(0.3)
    keys("alt+shift+s")
    no_capture(t, "the shortcut of before")


@check("keys alone as a shortcut in the setup", "F1 to F24 alone asks first", settings=NEW, fresh=True)
def _(t):
    set_up_window(t)
    for key, code in (("f1", 0x70), ("f9", 0x78)):
        before = shortcut(t, "Center")
        for button in ("Cancel", "Use hotkey"):
            choose_keys(t, "Center capture", key)
            wait(f"the question for {key}", lambda: "Use a function key by itself?" in t.app.text())
            same("before the answer", shortcut(t, "Center"), before)
            press(t, button, None)
            time.sleep(0.5)
            same(f"after {button}", shortcut(t, "Center"), before if button == "Cancel" else (0, code))
    for name, tool, pressed, wanted in (("Center capture", "Center", "print", (0, 0x2C)), ("Sticker", "Sticker", "alt+pause", (1, 0x13))):
        choose_keys(t, name, pressed)
        wait(f"{pressed} is used without a question", lambda: shortcut(t, tool) == wanted)


@check("a switch of the setup that cannot be saved", "Each page is saved as it is changed; what cannot be saved goes back, with a message", settings=NEW, fresh=True, errors=True)
def _(t):
    set_up_window(t)
    go_to(t, 3)
    with Locked():
        turn(t, "Show crosshair guides")
        wait("a message about it", t.app.messages, 8)
    same("not saved", t.app.settings().get("ShowCrosshairGuides", False), False)
    same("the switch is on, though that was not saved", switch_of(t, "Show crosshair guides").has("on"), False)
    # The switch says what is true, so one more click turns it on.
    turn(t, "Show crosshair guides")
    same("saved in the end", t.app.settings().get("ShowCrosshairGuides"), True)
    press(t, "Next")
    says(t, "You're all set!")


# One at a time

@check("a second start when the first does not answer", "The second start gives up after 800 ms without an answer, silently")
def _(t):
    folder = Path(os.environ.get("TMPDIR") or "/tmp")
    sockets = list(folder.glob("OddSnapScreenshotTool_Activation_*"))
    same(f"what the first one listens to: {sockets}", len(sockets), 1)
    # The first one still has the lock, but nobody can tell it anything.
    away = sockets[0].with_name("oddsnap not listening")
    sockets[0].rename(away)
    try:
        began = time.time()
        second = subprocess.Popen([t.app.program, "fullscreen"], env=t.app.environment(), cwd=WORK, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        seen = []
        while second.poll() is None and time.time() - began < 10:
            seen += windows_of(second.pid)
            time.sleep(0.02)
        took = time.time() - began
        same("how it ended", second.poll(), 0)
        true(f"it ended after {took:.1f} seconds", 0.8 <= took < 3)
        same("its windows", seen, [])
        same("what it wrote", second.stdout.read().decode(errors="replace").strip(), "")
    finally:
        away.rename(sockets[0])
    time.sleep(1)
    same("files", t.files(), [])
    t.app.run("fullscreen")
    same("the first one still hears others", t.picture().size, (W, H))


# The page About

@check("looking for updates without internet", "A failed check shows the real reason", "Check now button", "OddSnap row shows the version and whether it is up to date", errors=True)
def _(t):
    with Internet(t, "refuse") as net:
        t.app.start()
        pane = S.Pane(t, "About", large=False)
        labels = lambda: [part.name for part in pane.read() if S.TEXT(part) and part.is_shown]
        # Opening the settings looks too.
        time.sleep(1.5)
        net.asked.clear()
        pane.see("Check for updates", S.BUTTON).click()
        wait("the button asks", lambda: net.asked, 6)
        same("whom it asks", set(net.hosts()), {"github.com"})
        text = t.app.message("Update check failed", 12)
        true(f"the reason in {text!r}", "could not reach GitHub" in text)
        wait("the reason is on the page", lambda: any(re.fullmatch(r"Update check failed · OddSnap could not reach GitHub Releases\..*", name) for name in labels()))
        # Until it is known, the row has the version.
        net.how = "hang"
        pane.see("Check for updates", S.BUTTON).click()
        version = re.sub(r"^v", "", next(name for name in labels() if re.fullmatch(r"v\d+\.\d+\.\d+.*", name)))
        wait(f"Version {version} is on the page", lambda: f"Version {version}" in labels(), 5)


# Questions

@check("a question about something that gets lost", "Escape means no", "The button is red when something gets lost")
def _(t):
    title, file = "Discard changes?", WORK / "asks.png"
    plain((600, 400), (60, 120, 200), file)
    editor = Editor(t, file, (60, 120, 200))
    editor.tool("Rectangle")
    editor.drag(150, 100, 350, 250)
    t.app.tray("Quit")
    window = t.app.window(title)
    time.sleep(0.5)
    move(5, 500)
    time.sleep(0.3)

    def red(name):
        part = t.app.part(name, window=title, kind="button")
        # Beside the word.
        square = pixels(screen((part.left + 4, part.middle[1] - 6, part.left + 12, part.middle[1] + 6)))
        r, g, b = numpy.median(square.reshape(-1, 3), axis=0)
        return r - max(g, b)

    true(f"Discard is red ({red('Discard')})", red("Discard") > 60)
    true(f"Cancel is not ({red('Cancel')})", red("Cancel") < 20)
    to_front(window.handle)
    keys("esc")
    t.app.no_window(title)
    time.sleep(0.8)
    true("it still runs, with the picture", t.app.is_running() and t.app.windows(EDITOR))
    # The picture still has its change, so it asks again.
    t.app.tray("Quit")
    t.app.window(title)
    press(t, "Discard", title)
    same("how it ended", t.app.wait_end(), 0)


# Removing it

ENTRIES = {"StartWithWindows": True, "CreateStartMenuShortcut": True}


def used(t):
    """A copy that was used: with entries, a capture and its history. Gives the files that must stay."""
    wait("the entries", lambda: AUTOSTART.exists() and ENTRY.exists(), 10)
    t.app.run("fullscreen")
    capture = t.file("png")
    wait("the history", (HISTORY / "history.db").exists)
    time.sleep(1)
    kept = {file for file in HISTORY.rglob("*") if file.is_file() and not file.name.endswith(("-wal", "-shm"))}
    return {capture, *kept}


@check("removing it with a command", "--uninstall or /uninstall: removes OddSnap without a question", "Removes the startup entry", "Removes the Start or app menu entry", "Removes settings, logs, sticker models and translation parts",
       "Stops translation programs that still run from its folders", "Captures and history in Pictures stay", "History that an old version kept with the settings is first copied to Pictures", settings=ENTRIES, fresh=True)
def _(t):
    kept = used(t)
    t.app.stop()
    # What was downloaded, with a program that still runs, and the history of a very old version.
    for name in ("parts/model.onnx", "translation/lib/part.txt"):
        (DATA / name).parent.mkdir(parents=True, exist_ok=True)
        (DATA / name).write_bytes(b"part")
    shutil.copy(shutil.which("sleep"), DATA / "translation/python")
    # Newer systems have all of these in one program, which goes by its name.
    runs = subprocess.Popen(["sleep", "120"], executable=str(DATA / "translation/python"))
    (DATA / "history").mkdir()
    (DATA / "history/very old.png").write_bytes(b"very old"), (DATA / "history/clash.png").write_bytes(b"another")
    (HISTORY / "clash.png").write_bytes(b"mine")
    try:
        time.sleep(0.3)
        same("the program from it runs before", runs.poll(), None)
        done = subprocess.run([t.app.program, "--uninstall"], env=t.app.environment(), cwd=WORK, timeout=30)
        same("how it ended, without a question", done.returncode, 0)
        same("the folder of the settings", DATA.exists(), False)
        true("the program from it was ended", runs.wait(5) is not None)
        same("captures and history that are gone", {file for file in kept if not file.exists()}, set())
        same("the old history", (HISTORY / "very old.png").read_bytes(), b"very old")
        same("both pictures with the same name", {file.read_bytes() for file in HISTORY.glob("clash*.png")}, {b"mine", b"another"})
        same("the entries", [str(file) for file in (AUTOSTART, ENTRY) if file.exists()], [])
        true("a copy that is no AppImage stays", Path(t.app.program).exists())
    finally:
        if runs.poll() is None:
            runs.kill()
        for file in (*HISTORY.glob("clash*.png"), HISTORY / "very old.png"):
            file.unlink(missing_ok=True)
    # Another word for the same, when there is nothing left.
    same("how /uninstall ends", subprocess.run([t.app.program, "/uninstall"], env=t.app.environment(), cwd=WORK, timeout=30).returncode, 0)


@check("removing an AppImage from the settings", "Asks first; the button says Uninstall", "Uninstall OddSnap button, captures in Pictures stay", "Uninstall moves the app or AppImage to the trash", fresh=True)
def _(t):
    program, image, mount = t.app.program, WORK / "App-OddSnap test.AppImage", WORK / "mount of it"
    t.app.stop()
    shutil.rmtree(mount, ignore_errors=True)
    (mount / "usr/bin").mkdir(parents=True)
    shutil.copy(program, mount / "usr/bin/OddSnap")
    # The program only gets the path of this file. It is never started itself.
    image.write_bytes(b"in place of the image")
    was = os.environ.get("APPIMAGE")
    os.environ["APPIMAGE"] = str(image)
    try:
        t.app.program = str(mount / "usr/bin/OddSnap")
        t.app.start(ENTRIES, is_new=True)
        t.page.to_front()
        kept = used(t)
        true("the entry starts the image", str(image).replace(" ", "") in ENTRY.read_text().replace(" ", "").replace("\\", ""))
        pane = S.Pane(t, "About", large=False)
        for button in ("Cancel", "Uninstall"):
            pane.see("Uninstall", S.BUTTON).click()
            wait("the question", lambda: any(part.name == "Confirm uninstall" and part.is_shown for part in S.not_in_settings(t)), 6)
            same("what is there while it asks", (image.exists(), DATA.exists(), ENTRY.exists()), (True, True, True))
            S.answer(t, "Confirm uninstall", button)
            if button == "Cancel":
                time.sleep(1)
                same("what is there after Cancel", (image.exists(), DATA.exists(), ENTRY.exists(), t.app.is_running()), (True, True, True, True))
        same("how it ended", t.app.wait_end(30), 0)
        same("the image", image.exists(), False)
        same("in the trash", (TRASH / "files" / image.name).read_bytes(), b"in place of the image")
        same("what is left", [str(file) for file in (DATA, AUTOSTART, ENTRY) if file.exists()], [])
        same("captures and history that are gone", {file for file in kept if not file.exists()}, set())
    finally:
        t.app.stop()
        t.app.program = program
        if was is None:
            del os.environ["APPIMAGE"]
        else:
            os.environ["APPIMAGE"] = was
        image.unlink(missing_ok=True)
        shutil.rmtree(mount, ignore_errors=True)
