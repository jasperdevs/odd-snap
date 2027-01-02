"""What nobody should do, and people do anyway: two things at once, windows closed halfway, broken files, and hours of use."""
import random
import winreg

from base import *

FREE = (300, 300, 620, 480)
EDITOR = "Edit picture"


def still_works(t, count=None):
    """One capture from beginning to end."""
    t.app.calm()
    before = len(t.files())
    t.app.capture()
    drag(*FREE)
    t.app.no_overlay()
    same("a capture afterwards", place_of(t.picture(count=before + 1)), FREE)


def open_picture(t, name="picture", size=(700, 460), color="white"):
    file = WORK / f"{name}.png"
    Image.new("RGB", size, color).save(file)
    t.app.run("open", str(file))
    t.app.window(EDITOR)
    time.sleep(0.4)
    return file


@check("a capture while the menu of the icon is open")
def _(t):
    t.app.open_tray()
    keys("alt+shift+s")
    time.sleep(1)
    keys("esc"), keys("esc")
    time.sleep(0.5)
    still_works(t)


@check("a capture while the settings are open", "Settings and other windows are in screenshots by default")
def _(t):
    for is_in in (True, False):
        if not is_in:
            t.app.calm()
            t.app.start({"ShowOddSnapUiInScreenshots": False})
            t.page.to_front()
        t.app.run("settings")
        window = t.app.window("Settings", 12)
        time.sleep(0.8)
        x, y = window.middle
        place = (x - 60, y - 40, x + 60, y + 40)
        before = screen(place)
        keys("alt+shift+s")
        wait("the capture screen", t.app.overlay)
        drag(*place)
        t.app.no_overlay()
        found = t.picture(count=1 if is_in else 2)
        if is_in:
            true(f"the settings are in it: {differs(before, found):.3f} is different", differs(before, found) < 0.01)
            true("and not the page", differs(found, Image.fromarray(pattern(place).astype(numpy.uint8))) > 0.9)
        else:
            same("the page, not the settings", place_of(found), place)
        true("the settings are still open", t.app.windows("Settings"))


@check("a capture while an editor asks about its changes")
def _(t):
    open_picture(t)
    t.app.press("Rectangle", window=EDITOR)
    x, y = t.app.window(EDITOR).middle
    drag(x - 100, y - 60, x + 40, y + 40)
    keys("alt+f4")
    wait("the question", lambda: t.app.find("Discard"))
    keys("alt+shift+s")
    time.sleep(1)
    if t.app.overlay():
        drag(100, 100, 160, 150)
        t.app.no_overlay()
    question = t.app.find("Discard")
    true("the question is still there", question)
    question.click()
    t.app.no_window(EDITOR)
    still_works(t)


@check("a capture while something is recorded", settings={"AdjustRecordingArea": False, "RecordingCountdownSeconds": 0, "RecordingFormat": 0})
def _(t):
    # As people have it: the darkness beside a recording is in no picture.
    t.app.stop()
    t.app.process = subprocess.Popen([t.app.program], env={key: value for key, value in os.environ.items() if key != "ODDSNAP_IN_PICTURES"})
    # The next check gets the other one again.
    t.app.wanted = None
    wait("the icon by the clock", t.app.tray_window, 20)
    wait("it answers", t.app.answers, 20)
    time.sleep(0.7)
    keys("alt+shift+r")
    wait("the capture screen", t.app.overlay)
    drag(800, 300, 1100, 500)
    t.app.part("Stop", seconds=10)
    time.sleep(0.5)
    t.app.capture()
    drag(300, 560, 500, 700)
    t.app.no_overlay()
    same("the picture", place_of(t.picture()), (300, 560, 500, 700))
    true("it still records", t.app.find("Stop"))
    keys("alt+shift+r")
    wait("the recording", lambda: t.files("gif"), 15)
    with Image.open(t.file("gif", seconds=15)) as picture:
        same("its size", picture.size, (300, 200))


@check("a recording that is stopped at once", settings={"AdjustRecordingArea": False, "RecordingCountdownSeconds": 0, "RecordingFormat": 0})
def _(t):
    keys("alt+shift+r")
    wait("the capture screen", t.app.overlay)
    drag(300, 300, 500, 440)
    wait("it records", lambda: t.app.find("Stop"), 10, every=0.01)
    keys("alt+shift+r")
    with Image.open(t.file("gif", seconds=15)) as picture:
        same("its size", picture.size, (200, 140))


@check("the capture screen is closed by another program")
def _(t):
    t.app.capture()
    drag(*FREE, release=False)
    win32gui.PostMessage(t.app.overlay().handle, win32con.WM_CLOSE, 0, 0)
    t.app.no_overlay()
    mouse_up()
    still_works(t)


@check("another window takes the keyboard during a capture", "Escape works even when another program has the keyboard")
def _(t):
    t.app.capture()
    notes = Page("notes")
    try:
        time.sleep(0.5)
        keys("esc")
        t.app.no_overlay()
    finally:
        notes.close()
    still_works(t)


@check("the mouse button goes up somewhere else")
def _(t):
    t.app.capture()
    drag(*FREE, release=False)
    # As when Windows shows the lock screen: nobody hears of the button.
    user32.ReleaseCapture()
    win32gui.PostMessage(t.app.overlay().handle, 0x1F, 0, 0)
    mouse_up()
    time.sleep(0.5)
    if t.app.overlay():
        keys("esc")
        t.app.no_overlay()
    still_works(t)


@check("ten editors at once")
def _(t):
    for n in range(10):
        file = WORK / f"many {n}.png"
        Image.new("RGB", (300 + n * 20, 200), (n * 20, 100, 200)).save(file)
        t.app.run("open", str(file))
    wait("10 editors", lambda: len(t.app.windows(EDITOR)) == 10, 15)
    for window in t.app.windows(EDITOR)[::2]:
        win32gui.PostMessage(window.handle, win32con.WM_CLOSE, 0, 0)
    wait("5 editors", lambda: len(t.app.windows(EDITOR)) == 5)
    still_works(t)


@check("the file of an open editor is deleted, and then saved")
def _(t):
    file = open_picture(t, "gone")
    t.app.press("Black out", window=EDITOR)
    x, y = t.app.window(EDITOR).middle
    drag(x - 60, y - 40, x + 60, y + 40)
    file.unlink()
    time.sleep(0.3)
    keys("ctrl+s")
    wait("there is a file again, or a message", lambda: file.exists() or t.files() or t.app.messages(), 8)
    found = file if file.exists() else (t.files() or [None])[-1]
    true("nothing is lost", found is not None or t.app.windows(EDITOR))
    if found:
        with Image.open(found) as picture:
            same("the middle is black", picture.convert("RGB").getpixel((picture.width // 2, picture.height // 2)), (0, 0, 0))


@check("the file of an open editor is locked by another program", errors=True)
def _(t):
    file = open_picture(t, "locked")
    before = file.read_bytes()
    handle = kernel32.CreateFileW(str(file), 0x80000000, 1, None, 3, 0, None)
    try:
        t.app.press("Black out", window=EDITOR)
        x, y = t.app.window(EDITOR).middle
        drag(x - 60, y - 40, x + 60, y + 40)
        keys("ctrl+s")
        wait("it says so, or saves somewhere else", lambda: any("fail" in (a + b).lower() for a, b in t.app.messages()) or t.files(), 8)
        same("the file is as it was", file.read_bytes(), before)
        true("the drawing is not lost", t.app.windows(EDITOR) or t.files())
    finally:
        kernel32.CloseHandle(handle)


def processes_of(t):
    said = subprocess.run(["tasklist", "/fo", "csv", "/nh", "/fi", f"imagename eq {Path(t.app.program).name}"], capture_output=True, text=True).stdout
    return [int(line.split('","')[1]) for line in said.splitlines() if line.startswith('"')]


@check("Settings that cannot be opened: OddSnap starts again", errors=True)
def _(t):
    # Windows does this by itself about once in a hundred hours of clicking, and nobody knows how to cause it.
    os.environ["ODDSNAP_NO_SETTINGS"] = "1"
    try:
        t.app.stop()
        t.app.launch()
        first = t.app.process.pid
        # With something open it only says so.
        time.sleep(21)
        open_picture(t, "open while it fails")
        t.app.run("settings", wait_for=False)
        t.app.message("Settings failed to open")
        true("the editor is still there", t.app.windows(EDITOR))
        t.app.calm()
        wait("nothing is open", lambda: not t.app.windows(), 10)
        t.app.run("settings", wait_for=False)
        found = wait("the settings of a new copy", lambda: next((window for window in windows_of() if window.kind == "OddSnapSettings"), None), 20)
        process = win32process.GetWindowThreadProcessId(found.handle)[1]
        true("it is another process", process != first)
        same("the old one has ended", t.app.process.wait(10), 0)
        time.sleep(1)
        win32gui.PostMessage(found.handle, win32con.WM_CLOSE, 0, 0)
        same("only one icon", len(processes_of(t)), 1)
    finally:
        del os.environ["ODDSNAP_NO_SETTINGS"]
        for one in processes_of(t):
            subprocess.run(["taskkill", "/f", "/pid", str(one)], capture_output=True)
    t.app.launch()
    still_works(t)


@check("a picture that is none", errors=True)
def _(t):
    for name, content in (("empty.png", b""), ("text.png", b"this is no picture"), ("half.png", None)):
        file = WORK / name
        if content is None:
            Image.effect_noise((400, 300), 80).save(file)
            content = file.read_bytes()[: file.stat().st_size // 3]
        file.write_bytes(content)
        t.app.run("open", str(file))
        wait(f"a message about {name}, or the editor", lambda: t.app.messages() or t.app.windows(EDITOR), 8)
        t.app.calm()
    t.app.run("open", str(WORK / "is not there.png"))
    wait("a message about a file that is not there", t.app.messages, 8)
    still_works(t)


@check("a picture of 12000 × 9000")
def _(t):
    file = WORK / "huge.png"
    Image.new("RGB", (12000, 9000), (30, 60, 90)).save(file, compress_level=1)
    t.app.run("open", str(file))
    t.app.window(EDITOR, 25)
    wait("it answers", t.app.answers, 20)
    x, y = t.app.window(EDITOR).middle
    keys("x")
    drag(x - 80, y - 40, x + 80, y + 40)
    before = file.stat().st_mtime_ns
    keys("ctrl+s")
    began = time.time()
    # It is no capture of OddSnap, so it becomes a new one and the file stays as it is.
    with Image.open(t.file("png", seconds=40)) as picture:
        print("     ", f"saved after {time.time() - began:.1f} seconds")
        same("its size", picture.size, (12000, 9000))
        colors = [picture.convert("RGB").getpixel(at) for at in ((6000, 4500), (100, 100))]
    same("black in the middle, and as it was beside it", colors, [(0, 0, 0), (30, 60, 90)])
    same("the file that was opened is not touched", file.stat().st_mtime_ns, before)


@check("a picture of 1 × 1 and one of 1 × 3000")
def _(t):
    for size in ((1, 1), (1, 3000), (3000, 1)):
        open_picture(t, f"thin {size[0]}", size)
        keys("ctrl+r"), keys("ctrl+z")
        t.app.calm()
    still_works(t)


STRANGE = "ä漢 {}: * ? < > | \" / \\"


@check("very long names and strange letters", errors=True, settings={"FileNameTemplate": STRANGE.format("long " * 30)})
def _(t):
    t.app.capture()
    drag(*FREE)
    file = t.file()
    print("     ", len(str(file)), file.name[:60])
    true(f"the letters of it: {file.name[:20]}", file.name.startswith("ä漢 long long"))
    same("where", place_of(t.picture()), FREE)
    t.app.run("open", str(file))
    t.app.window(EDITOR)
    t.app.calm()
    # Windows takes no name of more than 255 letters. Then the picture must not be lost.
    t.app.start({"FileNameTemplate": STRANGE.format("long " * 60)})
    copy()
    t.app.capture()
    drag(*FREE)
    wait("a second file, or a message", lambda: len(t.files()) > 1 or any(title == "Save failed" for title, _ in t.app.messages()), 8)
    same("it is copied", place_of(wait("a copied picture", copied_picture)), FREE)


# Damaged files

def with_settings(t, text):
    t.app.stop()
    file = DATA / "settings.json"
    for old in DATA.glob("settings.json*"):
        old.unlink()
    file.write_bytes(text)
    t.app.launch()
    t.app.wanted = None


@check("damaged settings", errors=True)
def _(t):
    good = json.dumps(USUAL).encode()
    for text in (b"", b"\0" * 400, b"{", b"[]", b"null", good[: len(good) // 2], b"\xef\xbb\xbf" + good, json.dumps(USUAL | {"UiScale": "large", "HotkeyKey": -5, "ToastButtons": 7, "EnabledTools": {}, "SaveDirectory": None}).encode()):
        with_settings(t, text)
        time.sleep(0.5)
        true(f"it runs with {text[:20]!r}", t.app.answers())
        if t.app.windows():
            t.app.calm()
        t.app.stop()


@check("a damaged history", errors=True)
def _(t):
    t.app.capture()
    drag(*FREE)
    t.file()
    time.sleep(1)
    t.app.stop()
    file = HISTORY / "history.db"
    file.write_bytes(b"this is no database" * 200)
    for more in HISTORY.glob("history.db-*"):
        more.unlink()
    t.app.launch()
    still_works(t)

    def is_there():
        try:
            return any("shot" in str(row.get("file_path", "")) for row in t.app.history())
        except sqlite3.DatabaseError:
            return False  # not made again yet
    wait("the new one is in history", is_there, 8)


@check("the history is locked by another program", errors=True)
def _(t):
    base = sqlite3.connect(HISTORY / "history.db", timeout=5)
    try:
        base.execute("begin exclusive")
        t.app.capture()
        drag(*FREE)
        t.app.no_overlay()
        same("the picture is saved", place_of(t.picture()), FREE)
        time.sleep(2)
        true("it answers", t.app.answers())
    finally:
        base.rollback()
        base.close()
    still_works(t)


@check("the folder for captures is a file", errors=True)
def _(t):
    CAPTURES.parent.mkdir(exist_ok=True)
    shutil.rmtree(CAPTURES, ignore_errors=True)
    CAPTURES.write_text("a file")
    try:
        t.app.capture()
        drag(*FREE)
        t.app.message("Save failed")
        same("it is copied", place_of(wait("a copied picture", copied_picture)), FREE)
    finally:
        CAPTURES.unlink()


@check("the clipboard is kept by another program")
def _(t):
    t.app.capture()
    win32clipboard.OpenClipboard()
    try:
        drag(*FREE)
        t.app.no_overlay()
        time.sleep(0.4)
    finally:
        win32clipboard.CloseClipboard()
    same("the file", place_of(t.picture()), FREE)
    same("and the copy", place_of(wait("a copied picture", copied_picture)), FREE)


# The screen and the look change

def look(dark):
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", 0, winreg.KEY_SET_VALUE) as key:
        for name in ("AppsUseLightTheme", "SystemUsesLightTheme"):
            winreg.SetValueEx(key, name, 0, winreg.REG_DWORD, 0 if dark else 1)
    user32.SendMessageTimeoutW(0xFFFF, 0x1A, 0, "ImmersiveColorSet", 2, 3000, None)
    time.sleep(0.8)


@check("light and dark change while everything is open", "It changes at once when Windows switches between light and dark", "Icon is the logo in white on a dark taskbar and black on a light one")
def _(t):
    try:
        look(False)
        light = screen(t.app.tray_place())
        open_picture(t)
        t.app.run("settings")
        t.app.window("Settings", 12)
        look(True)
        dark = screen(t.app.tray_place())
        true("the icon is another one", differs(light, dark) > 0.05)
        true(f"it is light on dark: {pixels(dark).max()} and dark on light: {pixels(light).min()}", pixels(dark).max() > 230 and pixels(light).min() < 30)
        for window in t.app.windows():
            left, top, right, bottom = window.area
            print("     ", window.title, "brightness", int(pixels(screen((left + 12, bottom - 30, right - 12, bottom - 12))).mean()))
        look(False)
    finally:
        look(False)
    still_works(t)


def screen_size(w, h):
    mode = win32api.EnumDisplaySettings(None, -1)
    mode.PelsWidth, mode.PelsHeight, mode.Fields = w, h, win32con.DM_PELSWIDTH | win32con.DM_PELSHEIGHT
    return win32api.ChangeDisplaySettings(mode, 0)


@check("another resolution between captures and during one", "Monitors plugged in, removed or changed between captures still work")
def _(t):
    w, h = monitor()
    try:
        if screen_size(1280, 1024):
            raise Fail("this machine does not change its screen")
        time.sleep(2)
        t.app.run("fullscreen")
        same("the size", t.picture().size, (1280, 1024))
        t.app.calm()
        t.app.capture()
        same("the capture screen", t.app.overlay().size, (1280, 1024))
        screen_size(w, h)
        time.sleep(2)
        if t.app.overlay():
            same("the capture screen covers everything", t.app.overlay().size, (w, h))
            keys("esc")
    finally:
        screen_size(w, h)
        time.sleep(1)
    still_works(t)


@check("the taskbar starts again")
def _(t):
    subprocess.run(["taskkill", "/f", "/im", "explorer.exe"], capture_output=True)
    time.sleep(2)
    if b"explorer.exe" not in subprocess.run(["tasklist"], capture_output=True).stdout:
        subprocess.Popen(["explorer.exe"])
    wait("the taskbar", lambda: win32gui.FindWindow("Shell_TrayWnd", None), 30)

    def is_there():
        try:
            return t.app.tray_place()
        except Fail:
            return None

    wait("the icon is back", is_there, 30)
    time.sleep(3)
    for window in windows_of():
        if window.kind == "CabinetWClass":
            win32gui.PostMessage(window.handle, win32con.WM_CLOSE, 0, 0)
    t.page.to_front()
    still_works(t)


@check("what is open closes when another window is clicked", errors=True)
def _(t):
    """A list stayed open over the other window, and a click into it broke OddSnap."""
    t.app.run("settings")
    pane = t.app.window("Settings")
    left, top, right, bottom = pane.area
    outside = right + 60, top + 40
    wrong = []
    for page, what, opens, inside in (
            ("Stickers", "a list", lambda: t.app.part("Sticker CPU model", kind="combo box").click(), ("BiRefNet Lite (High quality)", None)),
            ("Tools", "the menu of a tool", lambda: t.app.part("More options: Select").click(), (None, "menu item")),
            ("Tools", "what a search finds", lambda: (t.app.press("Search settings", kind="edit"), write("desktop audio")), ("Record desktop audio", None))):
        t.app.press(page)
        time.sleep(0.8)
        is_open = lambda: [part for part in t.app.parts() if part.is_shown and part.name != "System" and inside[0] in (None, part.name.split(",")[0]) and inside[1] in (None, part.kind)]
        for n in range(4):
            opens()
            found = wait(f"{what} is open", is_open)
            time.sleep(0.4)
            click(*outside)
            is_gone = wait_or_not(lambda: not is_open(), 3)
            if not is_gone:
                wrong.append(f"{what} stays open")
            # Where it was. With it still there this ended OddSnap.
            click(*found[0].middle)
            time.sleep(0.4)
            true(f"it runs after {what}", t.app.is_running() and wait_or_not(t.app.answers, 10))
            click(*outside)
            time.sleep(0.3)
            true(f"the other window keeps the keyboard after {what}", front() != pane.handle)
            pane = t.app.window("Settings")
            win32gui.PostMessage(pane.handle, win32con.WM_CLOSE, 0, 0)
            t.app.no_window("Settings")
            t.app.run("settings")
            pane = t.app.window("Settings")
            t.app.press(page)
            time.sleep(0.5)
    # The capture screen comes over it by a shortcut, and has the keys.
    t.app.press("Stickers")
    time.sleep(0.5)
    t.app.part("Sticker CPU model", kind="combo box").click()
    time.sleep(0.5)
    t.app.capture()
    same("the capture screen has the keyboard", front(), t.app.overlay().handle)
    keys("esc")
    t.app.no_overlay()
    same("what stays open", sorted(set(wrong)), [])


@check("a list of the settings while something else is clicked", errors=True)
def _(t):
    """Once OddSnap broke when a list was open, another program was clicked, and then the list again at once."""
    t.app.run("settings")
    pane = t.app.window("Settings")
    t.app.press("Stickers")
    time.sleep(0.8)
    lists = [t.app.part(name, kind="combo box") for name in ("Sticker CPU model", "Sticker execution mode", "Sticker provider")]
    dice = random.Random(5)
    left, top, right, bottom = pane.area
    outside = right + 60, top + 40
    for n in range(150):
        middle = lists[n % 3].middle
        wait_for = lambda: time.sleep(dice.choice((0, 0.02, 0.05, 0.1, 0.2, 0.35)))
        click(*middle), wait_for()
        if dice.random() < 0.5:
            keys(dice.choice(("ctrl+v", "ctrl+d", "down", "u")))
        click(*outside), wait_for()
        click(*middle), wait_for()
        keys(dice.choice(("ctrl+c", "esc", "enter", "up")))
        if dice.random() < 0.3:
            click(*middle)
        if not t.app.is_running():
            raise Fail(f"{t.app.how_it_ended()} the {n}th time")
    true("it answers", wait_or_not(t.app.answers, 10))
    keys("esc")
    still_works(t)


@check("settings after parts of Windows started again", errors=True)
def _(t):
    """Updates of Windows do that too. OddSnap runs all the time meanwhile, and has shown its settings before."""
    bad = []
    for name in ("TextInputHost", "ctfmon", "ShellExperienceHost", "StartMenuExperienceHost", "SearchHost", "RuntimeBroker", "ShellHost", "explorer", "sihost"):
        t.app.restart()
        settings_open(t, 1)
        if name == "TextInputHost":
            # It only runs once something needs it, such as the window with the emojis. The settings know it then.
            t.app.run("settings")
            pane = t.app.window("Settings")
            keys("win+.", pause=2)
            keys("esc", pause=0.5)
            user32.PostMessageW(pane.handle, win32con.WM_CLOSE, 0, 0)
            t.app.no_window("Settings")
        ended = subprocess.run(["taskkill", "/f", "/im", f"{name}.exe"], capture_output=True, text=True).stdout.count("SUCCESS")
        print(f"      {name}: {ended} ended", flush=True)
        if not ended:
            continue
        for pause in (0, 3):
            time.sleep(pause)
            try:
                settings_open(t, 1)
            except Fail as why:
                print(f"      {name}, after {pause} s: {str(why)[:3000]}", flush=True)
                bad.append((name, pause, str(why)[:300]))
        if name in ("explorer", "sihost") and not wait_or_not(lambda: win32gui.FindWindow("Shell_TrayWnd", None), 10):
            subprocess.Popen(["explorer.exe"])
            wait("the taskbar", lambda: win32gui.FindWindow("Shell_TrayWnd", None), 30)
        def icon_is_there():
            """And it stays where it is: a new taskbar moves its icons for a while."""
            try:
                before = t.app.tray_place()
                time.sleep(1.5)
                return before if t.app.tray_place() == before else None
            except Fail:
                return None

        # Explorer needs a while before it shows the icons again.
        wait("the icon", icon_is_there, 40)
        for window in windows_of():
            if window.kind == "CabinetWClass":
                win32gui.PostMessage(window.handle, win32con.WM_CLOSE, 0, 0)
    same("settings that did not open", bad, [])
    t.page.to_front()
    still_works(t)


# A long time

@check("300 captures: speed, memory and handles", settings={"ToastDurationSeconds": 1})
def _(t):
    seen, waits = [], []
    for n in range(300):
        began = time.time()
        keys("alt+shift+s", pause=0)
        wait("the capture screen", t.app.overlay, every=0.005)
        waits.append(time.time() - began)
        time.sleep(0.05)
        if n % 5 == 4:
            keys("esc")
        else:
            drag(300, 300, 700, 600, steps=3)
        t.app.no_overlay()
        if n % 50 == 49:
            time.sleep(3)
            seen.append(t.app.memory())
            print("     ", n + 1, "memory %d MB, handles %d, drawing %d, windows %d" % (seen[-1][0] >> 20, *seen[-1][1:]), "| capture screen after %.0f ms" % (1000 * sorted(waits[-50:])[25]), flush=True)
    files = wait("240 files", lambda: len(t.files()) == 240 and t.files(), 20)
    same("different names", len({file.name for file in files}), 240)
    first, last = seen[1], seen[-1]
    true(f"memory {first[0] >> 20} to {last[0] >> 20} MB", last[0] < first[0] * 1.25 + (30 << 20))
    for what, a, b in zip(("handles", "drawing objects", "window objects"), first[1:], last[1:]):
        true(f"{what} {a} to {b}", b <= a + 40)


@check("60 editors one after the other: memory and handles")
def _(t):
    seen = []
    for n in range(60):
        open_picture(t, f"one {n % 3}")
        keys("r")
        x, y = t.app.window(EDITOR).middle
        drag(x - 60, y - 40, x + 60, y + 40, steps=3)
        keys("ctrl+z")
        for window in t.app.windows(EDITOR):
            win32gui.PostMessage(window.handle, win32con.WM_CLOSE, 0, 0)
        time.sleep(0.15)
        if t.app.windows(EDITOR):
            t.app.calm()
        if n % 20 == 19:
            time.sleep(2)
            seen.append(t.app.memory())
            print("     ", n + 1, "memory %d MB, handles %d, drawing %d, windows %d" % (seen[-1][0] >> 20, *seen[-1][1:]), flush=True)
    first, last = seen[0], seen[-1]
    true(f"memory {first[0] >> 20} to {last[0] >> 20} MB", last[0] < first[0] * 1.25 + (30 << 20))
    for what, a, b in zip(("handles", "drawing objects", "window objects"), first[1:], last[1:]):
        true(f"{what} {a} to {b}", b <= a + 40)


# Anything, in any order

@check("six minutes of clicking and typing anything", errors=True)
def _(t):
    clicks_anything(t, int(time.time()))


def clicks_anything(t, seed, seconds=360):
    # A dialog for files can be given anything on the desktop.
    for link in os.environ.get("GITHUB_ACTIONS") and {Path(os.environ[name]) / "Desktop" for name in ("USERPROFILE", "PUBLIC")} or ():
        for file in link.glob("*.lnk"):
            file.unlink(missing_ok=True)
    print("      seed", seed)
    if os.environ.get("GITHUB_ACTIONS"):
        # The program that runs all this has a window too. Ctrl+C or a click on its cross ends the whole computer.
        for window in windows_of():
            if window.kind in ("CASCADIA_HOSTING_WINDOW_CLASS", "ConsoleWindowClass", "PseudoConsoleWindow"):
                print("      hidden:", window.kind, window.title)
                user32.ShowWindow(window.handle, win32con.SW_HIDE)
    dice = random.Random(seed)
    w, h = monitor()
    words = ("capture", "fullscreen", "window", "last", "copy", "text", "color", "scan", "scroll", "gif", "pin", "toolbar", "recent", "history", "paste", "pin-copied", "settings")
    some_keys = ("esc", "enter", "tab", "space", "delete", "left", "down", "a", "r", "t", "x", "n", "ctrl+z", "ctrl+y", "ctrl+c", "ctrl+v", "ctrl+a", "ctrl+s", "ctrl+d", "shift+tab", "home")
    done, end, before = [], time.time() + seconds, []
    while time.time() < end:
        if len(done) % 4 == 0:
            before = [*before[-4:], (len(done), screen().convert("RGB"))]
        what = dice.choice(("word", "click", "click", "drag", "drag", "key", "key", "key", "part", "part", "right", "wheel", "icon"))
        if what == "word":
            how = dice.choice(words)
            t.app.run(how, wait_for=False)
        elif what == "part":
            # Not what installs, uploads or opens other programs.
            parts = [part for part in t.app.parts() if part.is_shown and part.kind in ("button", "tab item", "list item", "check box", "menu item") and not re.search("install|download|upload|web|site|open in|share|print|uninstall|quit|lens|browse|folder|system", part.name, re.I)]
            if not parts:
                continue
            part = dice.choice(parts)
            how = part.name
            part.click()
        elif what in ("click", "right"):
            how = dice.randrange(w), dice.randrange(h - 60)
            click(*how, button="left" if what == "click" else "right", times=dice.choice((1, 1, 2)))
        elif what == "drag":
            how = [dice.randrange(w), dice.randrange(h - 60), dice.randrange(w), dice.randrange(h - 60)]
            drag(*how, steps=5)
        elif what == "key":
            how = dice.choice(some_keys)
            keys(how)
        elif what == "wheel":
            how = dice.randrange(-5, 6)
            wheel(how)
        else:
            how = dice.choice(("left", "right", "middle"))
            if t.app.is_running():
                t.app.tray_click(how)
        done.append(f"{what} {how}")
        time.sleep(dice.choice((0, 0.05, 0.2, 0.5)))
        if len(done) % 10 == 0:
            for window in windows_of():
                # Other programs that it opened.
                if window.kind in ("CabinetWClass", "Chrome_WidgetWin_1", "ApplicationFrameWindow") and window.title:
                    win32gui.PostMessage(window.handle, win32con.WM_CLOSE, 0, 0)
        if len(done) % 15 == 0 and not t.app.answers():
            # A short wait on a slow computer, or for ever. And which window it is.
            began, answer = time.time(), ctypes.c_size_t()
            slow = [window for window in t.app.windows() if not user32.SendMessageTimeoutW(window.handle, 0, 0, 0, 2, 500, ctypes.byref(answer))]
            while t.app.is_running() and not t.app.answers() and time.time() < began + 60:
                pass
            took = 3 + time.time() - began
            print(f"      no answer for {took:.0f} s from {[(window.title, window.kind) for window in slow]} after {done[-4:]}")
            if t.app.is_running() and took > 10:
                raise Fail(f"it hangs for {took:.0f} s, {slow}, after {done[-25:]}")
        if t.app.is_running() and "Settings failed to open" in t.new_log():
            said = t.app.what_it_does()
            (t.out / f"{t.number:03}-whole-log.txt").write_text("\n".join(done[-150:]) + "\n\n" + t.new_log(), encoding="utf-8")
            for n, picture in before:
                picture.save(t.out / f"{t.number:03}-before-{len(done) - n:02}.jpg", quality=80)
            raise Fail(f"settings do not open after {len(done)} things, the last ones {done[-25:]}; {said}")
        if not t.app.is_running():
            for n, picture in before:
                picture.save(t.out / f"{t.number:03}-before-{len(done) - n:02}.jpg", quality=80)
            raise Fail(f"{t.app.how_it_ended()} after {done[-25:]}")
    print("     ", len(done), "things done")
    let_go()
    for _ in range(4):
        keys("esc")
    if t.app.find("Discard recording", "Discard") and t.app.find("Stop"):
        t.app.press("Stop")
        time.sleep(3)
    # A long recording takes a while to finish, and then opens its window.
    count = lambda name: t.new_log().count(f"perf.recording.{name}:")
    wait_or_not(lambda: count("stop") >= count("start"), 60)
    # The last commands can still be on their way, and there can be many editors that ask something.
    for _ in range(6):
        time.sleep(1.5)
        if t.app.calm():
            break
    else:
        others = [(window.title, window.kind) for window in windows_of() if window.kind in ("OperationStatusWindow", "#32770")]
        # Many editors that ask are no problem. Standing still is one.
        shots = len(t.files())
        t.app.run("fullscreen", wait_for=False)
        if not wait_or_not(lambda: len(t.files()) > shots, 15):
            raise Fail(f"its windows do not close: {t.app.windows()}; others ask: {others}; it does this: {crash.now(t.app.process.pid)}")
        print("      too many windows to close, but it goes on")
        t.app.stop()
        t.app.launch()
    # The clicks can have made the page small, or closed it.
    other = None if t.page.window else Page("pattern")
    page = other or t.page
    try:
        user32.ShowWindow(page.window, win32con.SW_SHOWMAXIMIZED)
        page.to_front()
        wait("the page is behind everything again", lambda: is_like(screen(FREE), Image.fromarray(pattern(FREE).astype(numpy.uint8)), 0), 5)
        shutil.rmtree(CAPTURES, ignore_errors=True)
        # A click can have chosen another way to take a capture, and that is kept.
        t.app.capture()
        t.app.press("Rectangle select")
        keys("esc"), keys("esc")
        t.app.no_overlay()
        # A click in the settings can also have chosen that every capture starts from its middle.
        t.app.calm()
        before = len(t.files())
        t.app.capture()
        t.app.press("Rectangle select")
        drag(*FREE)
        t.app.no_overlay()
        same("a capture afterwards", place_of(t.picture(count=before + 1)), FREE)
    finally:
        if other:
            other.close()
    # A dialog for files can be given a folder or a program, and then OddSnap is right to say no.
    bad = [line for line in t.new_log().splitlines() if "[ERROR]" in line and "Edit failed" not in line]
    true(f"no errors: {bad[:5]}", not bad)
