"""Starting, the icon in the panel and its menu, commands, shortcuts that work everywhere, and quitting."""
from base import *


def area_of_file(t, count=1):
    return place_of(t.picture(count=count))


def hex_at(at_x, at_y):
    r, g, b = pattern((at_x, at_y, at_x + 1, at_y + 1))[0, 0]
    return f"{r:02X}{g:02X}{b:02X}"


def shows_history(t):
    wait("the History page", lambda: t.app.find("History category", window=SETTINGS), 12, 0.3)


def pin_of(t, w, h):
    """A pinned picture of at least this size."""
    return wait("the pin", lambda: next((one for one in t.app.small_ones() if one.size[0] >= w and one.size[1] >= h), None))


# The icon

@check("a left click on the icon starts a capture", "Left click does what is chosen in settings; area capture by default", "A click does the action chosen for left click")
def _(t):
    t.app.tray_click()
    wait("the capture screen", t.app.overlay)
    drag(300, 300, 500, 400)
    same("what was captured", area_of_file(t), (300, 300, 500, 400))


@check("a middle click on the icon opens History")
def _(t):
    t.app.tray_click("middle")
    shows_history(t)


@check("the menu of the icon has every row", "First the capture tools, in the order chosen in settings", "Settings (UI/TrayIcon.cs:68", "Recent captures (UI/TrayIcon.cs:69",
       "History (UI/TrayIcon.cs:70", "Quit (UI/TrayIcon.cs:72", "\"Open image...\"", "Linux: shortcuts are in brackets after the names")
def _(t):
    rows = t.app.rows()
    names = [row.name for row in rows]
    print("     ", [row.label for row in rows])
    wanted = ["Rectangle select", "Center select", "Freeform select", "Fullscreen capture", "Active window", "Scroll capture", "Record", "OCR", "Color picker", "QR/Barcode", "Sticker"]
    same("the capture tools, first", names[:len(wanted)], wanted)
    same("and then", [name for name in names if name in ("Open image...", "Settings", "Recent captures", "History", "Quit")], ["Open image...", "Settings", "Recent captures", "History", "Quit"])
    true("nothing about a copied picture", not any("copied" in name for name in names))
    labels = [row.label for row in rows]
    true(f"the shortcuts are in brackets: {labels}", "Record  (Alt+Shift+R)" in labels and "Color picker  (Alt+Shift+C)" in labels)


@check("the menu knows of a copied picture", "\"Edit copied image\", only when a picture is copied", "\"Pin copied image\", only when a picture is copied", "The menu is up to date each time it opens")
def _(t):
    true("not without one", not any("copied" in row.name for row in t.app.rows()))
    copy(plain((320, 200), (10, 120, 220)))
    names = [row.name for row in t.app.rows()]
    true(f"both rows are in {names}", "Edit copied image" in names and "Pin copied image" in names)
    t.app.tray("Edit copied image")
    editor = t.app.window(EDITOR)
    wait("the picture is in it", lambda: box_of(screen(editor.area), (10, 120, 220), 3))
    editor.close()
    t.app.no_window(EDITOR)
    t.app.tray("Pin copied image")
    pin = pin_of(t, 300, 180)
    wait("the color in the middle of the pin", lambda: color_at(*pin.middle) == (10, 120, 220))
    copy()
    wait("the rows are gone again", lambda: not any("copied" in row.name for row in t.app.rows()), 4)


for _name in ("Rectangle select", "Freeform select", "Center select"):
    @check(f"tray menu: {_name}")
    def _(t, name=_name):
        t.app.tray(name)
        wait("the capture screen", t.app.overlay)
        if name == "Freeform select":
            # A line that goes around nothing chooses nothing.
            drag(600, 300, 700, 300, release=False)
            for (x, y), (right, bottom) in (((700, 300), (700, 380)), ((700, 380), (600, 380)), ((600, 380), (600, 304))):
                for n in range(1, 9):
                    move(x + (right - x) * n / 8, y + (bottom - y) * n / 8)
            mouse_up()
        else:
            drag(600, 300, 700, 380)
        t.app.no_overlay()
        size = t.picture().size
        wanted = {"Rectangle select": (100, 80), "Center select": (200, 160)}.get(name)
        true(f"a picture of {size}", size == wanted if wanted else size[0] > 90)


@check("tray menu: Fullscreen capture", "Takes all monitors in one picture")
def _(t):
    t.app.tray("Fullscreen capture")
    picture = t.picture()
    same("the size", picture.size, (W, H))
    same("the page in it", place_of(picture.crop((300, 200, 1700, 900))), (300, 200, 1700, 900))


@check("tray menu: Color picker, Recent captures and History")
def _(t):
    t.app.tray("Color picker")
    wait("the capture screen", t.app.overlay)
    click(300, 400)
    t.app.no_overlay()
    wait("the color is copied", lambda: (copied_text() or "").upper() == hex_at(300, 400))
    t.app.tray("Recent captures")
    t.app.window(RECENT).close()
    t.app.no_window(RECENT)
    t.app.tray("History")
    shows_history(t)


@check("tray menu: Settings, twice and minimized", "Opening Settings again brings the open window forward, also when minimized")
def _(t):
    t.app.tray("Settings")
    window = t.app.window(SETTINGS, 12)
    # As the button of the title bar does it.
    ask_window(window.handle, "WM_CHANGE_STATE", 3)
    t.app.no_window(SETTINGS)
    t.app.tray("Settings")
    wait("it is in front again", lambda: front() == window.handle and t.app.windows(SETTINGS))
    same("windows of the settings", len(t.app.windows(SETTINGS)), 1)


@check("tray menu: Open image", "open, edit: opens a picture in the editor; asks for one when no file is given", "Open, save and folder windows are those of the system")
def _(t):
    file = WORK / "to open.png"
    plain((500, 300), (200, 80, 40), file)
    t.app.tray("Open image...")
    answer_file(t, file)
    editor = t.app.window(EDITOR)
    wait("the picture is in it", lambda: box_of(screen(editor.area), (200, 80, 40), 3))
    editor.close()
    t.app.no_window(EDITOR)
    for word in ("open", "edit"):
        t.app.run(word, file)
        t.app.window(EDITOR).close()
        t.app.no_window(EDITOR)
    t.app.run("open")
    file_dialog(t)
    keys("esc")


RECORD = {"RecordingFormat": 0, "AdjustRecordingArea": False, "RecordingCountdownSeconds": 0}


@check("the icon while recording", "While recording, Record becomes \"Stop recording\"", "While recording there is also Pause or Resume",
       "A click while recording stops it", "A red dot shows while recording", "The tip then says to click to stop", settings={**RECORD, "TrayLeftClickAction": 5})
def _(t):
    def red():
        found = numpy.asarray(t.app.icon_picture()).astype(int)
        return int(((abs(found[..., :3] - (239, 68, 68)).max(axis=-1) < 30) & (found[..., 3] > 200)).sum())

    same("red on the icon before", red(), 0)
    t.app.tray("Record")
    wait("the capture screen", t.app.overlay)
    drag(300, 300, 600, 500)
    names = lambda: [row.name for row in t.app.rows()]
    wait("Stop recording is in the menu", lambda: "Stop recording" in names(), 10)
    wait("a red dot on the icon", lambda: red() > 5)
    true("Pause is in the menu, and no Record", "Pause" in names() and "Record" not in names())
    tip = " ".join(str(part) for part in t.app.icon("ToolTip")[2:])
    true(f"the tip {tip!r}", "click to stop" in tip and "right-click for menu" in tip)
    t.app.tray("Pause")
    wait("Resume is in the menu", lambda: "Resume" in names() and "Pause" not in names())
    t.app.tray_click()
    wait("the recording is over", lambda: "Stop recording" not in names(), 10)
    t.file("gif")
    same("the settings opened", t.app.windows(SETTINGS), [])
    wait("the red dot is gone", lambda: red() == 0)


CLICKS = {1: "History", 2: "a full picture", 3: "Record", 5: "Settings", 7: "nothing"}
for _number, _what in CLICKS.items():
    @check(f"a click on the icon set to {_what}", settings={**RECORD, "TrayLeftClickAction": _number})
    def _(t, number=_number):
        t.app.tray_click()
        if number == 1:
            shows_history(t)
        elif number == 2:
            same("the size", t.picture().size, (W, H))
        elif number == 3:
            wait("the capture screen", t.app.overlay)
            drag(300, 300, 500, 400)
            wait("it records", lambda: any(row.name == "Stop recording" for row in t.app.rows()), 10)
        elif number == 5:
            t.app.window(SETTINGS, 12)
        else:
            time.sleep(1.5)
            same("windows", t.app.windows(), [])


@check("the icon in the dark", "Linux: the icon is white in dark mode")
def _(t):
    def light():
        found = numpy.asarray(t.app.icon_picture()).astype(int)
        return float(found[..., :3][found[..., 3] > 200].mean())

    t.desktop.set_dark(False)
    wait("dark on a light panel", lambda: light() < 90)
    t.desktop.set_dark(True)
    wait("white on a dark panel", lambda: light() > 240)


@check("the panel starts again")
def _(t):
    # Another program takes the name and gives it back, as when the panel crashed.
    with t.desktop.lock:
        t.desktop.items.clear()
    other = Gio.DBusConnection.new_for_address_sync(os.environ["DBUS_SESSION_BUS_ADDRESS"], Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION, None, None)
    ask(other, "org.freedesktop.DBus", "/", "org.freedesktop.DBus", "RequestName", GLib.Variant("(su)", (WATCHER, 2)))
    time.sleep(0.5)
    other.close_sync()
    wait("the icon tells the new panel", t.app.tray_item, 8)
    t.app.tray("Settings")
    t.app.window(SETTINGS, 12)


# Commands

@check("capture and area", "A command does the same as its shortcut, also when OddSnap was not running yet", "Words work plain, as --word or as /word, in any case; the first known one counts")
def _(t):
    for n, word in enumerate(("capture", "--area", "/CAPTURE")):
        t.app.capture(word)
        drag(300 + n * 100, 300, 380 + n * 100, 350)
        same(f"what {word} captured", area_of_file(t, n + 1), (300 + n * 100, 300, 380 + n * 100, 350))
        time.sleep(0.3)
    t.app.quit()
    t.app.launch("capture")
    wait("the capture screen after a start", t.app.overlay)
    drag(700, 300, 800, 360)
    same("what was captured", area_of_file(t, 4), (700, 300, 800, 360))


@check("fullscreen, screen and window", "window: takes the active window", "Takes the window in front")
def _(t):
    for n, word in enumerate(("fullscreen", "screen")):
        t.app.run(word)
        same(f"the size with {word}", t.picture(count=n + 1).size, (W, H))
    with Page("plain", "Front", "#c81e5a", "500x300+600+400"):
        front_now = wait("a window in front", lambda: next((w for w in windows_of() if w.title == "Front"), None))
        to_front(front_now.handle)
        t.app.run("window")
        picture = t.picture(count=3).convert("RGB")
        same("the inside of the window", box_of(picture, (0xC8, 0x1E, 0x5A), 0)[2:][0] - box_of(picture, (0xC8, 0x1E, 0x5A), 0)[0], 500)
        true(f"not more than the window: {picture.size}", picture.width < 540 and picture.height < 360)


@check("last", "last: takes the last area again", "A captured area is remembered as the last region", "Takes the same area again, live", "It is kept after a restart")
def _(t):
    t.app.capture()
    drag(310, 320, 510, 440)
    same("the first", area_of_file(t), (310, 320, 510, 440))
    t.app.no_overlay()
    with Page("plain", "Over it", "#1450f0", "300x300+300+300", "free"):
        t.app.run("last")
        same("the same place, as it is now", t.picture(count=2).convert("RGB").getextrema(), ((0x14, 0x14), (0x50, 0x50), (0xF0, 0xF0)))
    t.app.restart()
    t.app.run("last")
    same("after a restart", area_of_file(t, 3), (310, 320, 510, 440))


@check("last without one", "Without one: \"No previous region\" with a button \"Start Region Capture\"", fresh=True)
def _(t):
    t.app.run("last")
    t.app.message("No previous region")
    t.app.press_words("Start Region Capture")
    wait("the capture screen", t.app.overlay)


@check("copy", "copy: captures to the clipboard only", "Copy only: no file, no history and no upload")
def _(t):
    before = len(t.app.history())
    t.app.capture("copy")
    drag(700, 300, 900, 420)
    same("what was copied", place_of(wait("a copied picture", copied_picture)), (700, 300, 900, 420))
    time.sleep(1.5)
    same("files", t.files(), [])
    same("new in history", len(t.app.history()) - before, 0)


@check("color", "color, colour: picks a color", "The hex code is copied without #")
def _(t):
    for word, at in (("color", (333, 444)), ("colour", (900, 500))):
        t.app.capture(word)
        click(*at)
        t.app.no_overlay()
        wait("the color is copied", lambda: (copied_text() or "").upper() == hex_at(*at))


@check("pin", "pin: pins the last capture on top", "pin with a picture file: pins that file", "Any picture file can be pinned")
def _(t):
    t.app.capture()
    drag(300, 300, 740, 620)
    t.app.no_overlay()
    t.file()
    click(t.app.preview().area[2] - 24, t.app.preview().area[1] + 24)
    wait("the preview is gone", lambda: not t.app.corner())
    t.app.run("pin")
    pin = pin_of(t, 430, 310)
    left, top = pin.area[0] + (pin.size[0] - 440) // 2, pin.area[1] + (pin.size[1] - 320) // 2
    wait("it shows the capture", lambda: differs(screen((left + 40, top + 40, left + 400, top + 280)), page_picture((340, 340, 700, 580))) < 0.01)
    file = WORK / "to pin.png"
    plain((501, 401), (1, 200, 3), file)
    t.app.run("pin", file)
    wait("the pinned file", lambda: any(color_at(*one.middle) == (1, 200, 3) for one in t.app.small_ones()))


@check("toolbar and recent open and close", "toolbar: shows or hides the quick toolbar", "recent: shows or hides recent captures")
def _(t):
    for word in ("toolbar", "recent"):
        t.app.run(word)
        wait(f"{word} is open", t.app.windows)
        time.sleep(0.5)
        t.app.run(word)
        wait(f"{word} is closed", lambda: not t.app.windows())


@check("a tool of the quick toolbar")
def _(t):
    t.app.run("toolbar")
    t.app.press_words("Center select")
    wait("the capture screen", t.app.overlay)
    drag(900, 500, 1000, 560)
    same("around the middle", area_of_file(t), (800, 440, 1000, 560))


@check("paste and pin-copied", "paste: edits the copied picture", "pin-copied: pins the copied picture", "A copied picture can be pinned")
def _(t):
    copy(plain((333, 222), (90, 10, 200)))
    t.app.run("paste")
    editor = t.app.window(EDITOR)
    wait("the picture is in it", lambda: box_of(screen(editor.area), (90, 10, 200), 3))
    editor.close()
    t.app.no_window(EDITOR)
    t.app.run("pin-copied")
    pin = pin_of(t, 320, 210)
    wait("its color", lambda: color_at(*pin.middle) == (90, 10, 200))


@check("a picture alone opens in the editor", "A picture file alone opens in the editor, as from \"Open with\"", "A relative file path is read from the folder the command was typed in",
       "Picture files are png, jpg, jpeg, bmp, webp and gif; only the first is used", "WebP pictures open without a download", "A picture given at start is opened")
def _(t):
    for ending in ("png", "jpg", "jpeg", "bmp", "webp", "gif"):
        file = WORK / f"alone é.{ending}"
        plain((300, 200), (250, 250, 10), file)
        t.app.run(file.name, WORK / "to open.png", cwd=WORK)
        editor = t.app.window(EDITOR)
        wait(f"the {ending} is in it", lambda: box_of(screen(editor.area), (250, 250, 10), 14))
        editor.close()
        t.app.no_window(EDITOR)
    t.app.quit()
    t.app.launch(str(WORK / "alone é.png"))
    editor = t.app.window(EDITOR)
    wait("the picture of the start", lambda: box_of(screen(editor.area), (250, 250, 10), 3))


@check("started again without a word", "Started again with nothing asked, the running one opens Settings", "Only one OddSnap runs; a second start waits 250 ms, passes on what was asked and ends",
       "Only one copy runs per user", "A second start opens Settings, or passes its command word on")
def _(t):
    second = t.app.run()
    same("how the second one ended", second.returncode, 0)
    t.app.window(SETTINGS, 12)
    t.app.window(SETTINGS).close()
    t.app.no_window(SETTINGS)
    t.app.run("fullscreen")
    same("the size", t.picture().size, (W, H))
    running = subprocess.run(["pgrep", "-cx", t.app.process_name()], capture_output=True, text=True).stdout.strip()
    same("programs that run", running, "1")


@check("two starts at once")
def _(t):
    t.app.quit()
    both = [subprocess.Popen([t.app.program], env=t.app.environment(), cwd=WORK, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) for _ in range(2)]
    try:
        wait("one of them ends", lambda: sum(one.poll() is None for one in both) == 1, 20)
        time.sleep(1)
        t.app.process = next(one for one in both if one.poll() is None)
        wait("the icon of the other one", t.app.tray_item, 10)
        t.app.run("fullscreen")
        same("it works", t.picture().size, (W, H))
    finally:
        for one in both:
            if one.poll() is None and one is not t.app.process:
                one.kill()


@check("an unknown word", "Unknown words are ignored: OddSnap just starts")
def _(t):
    t.app.quit()
    t.app.launch("bananas")
    time.sleep(1)
    same("windows", t.app.windows(), [])


@check("a start without a screen", "Without X or Xwayland it writes", "A start without a screen says so only in the terminal and ends with code 1")
def _(t):
    t.app.quit()
    without = {key: value for key, value in t.app.environment().items() if key not in ("DISPLAY", "WAYLAND_DISPLAY")}
    done = subprocess.run([t.app.program], env=without, capture_output=True, text=True, timeout=30)
    same("the code", done.returncode, 1)
    true(f"what it says: {done.stdout + done.stderr!r}", "OddSnap needs X or Xwayland, and neither is running." in done.stdout + done.stderr)


@check("a new account", "Makes the settings folder on a new account that has none", "Linux settings are in ~/.config/OddSnap", "Setup opens at the first start")
def _(t):
    t.app.stop()
    shutil.rmtree(CONFIG, ignore_errors=True)
    t.app.launch()
    window = wait("the setup", t.app.windows, 12)[0]
    true(f"the setup has the middle of the screen: {window.area}", window.kind == "managed" and window.size[0] > 300)
    # Leaving it writes them.
    t.app.press("Skip setup", window="OddSnap")
    wait("the settings are written", lambda: (DATA / "settings.json").exists(), 10)
    t.app.stop()
    t.app.wanted = None


@check("the folders without settings", "Captures go to an OddSnap folder in Pictures", "History pictures go to \"OddSnap History\" in Pictures")
def _(t):
    t.app.stop()
    folder = HOME / "Pictures" / "OddSnap"
    shutil.rmtree(folder, ignore_errors=True)
    (DATA / "settings.json").write_text(json.dumps({key: value for key, value in USUAL.items() if key not in ("SaveDirectory", "SaveInMonthlyFolders")}), encoding="utf-8")
    t.app.wanted = None
    t.app.launch()
    t.page.to_front()
    t.app.capture()
    t.take()
    file = wait("a file in the usual folder", lambda: next(iter(folder.rglob("*.png")), None))
    time.sleep(0.4)
    with Image.open(file) as picture:
        same("where", place_of(picture), FREE)
    true("the history is beside it", (HISTORY / "history.db").exists())


@check("settings in another folder")
def _(t):
    t.app.quit()
    other = WORK / "other config"
    shutil.rmtree(other, ignore_errors=True)
    (other / "OddSnap").mkdir(parents=True)
    (other / "OddSnap" / "settings.json").write_text(json.dumps(USUAL | {"TrayLeftClickAction": 2}), encoding="utf-8")
    t.app.launch(XDG_CONFIG_HOME=str(other))
    t.app.tray_click()
    same("the size", t.picture().size, (W, H))
    t.app.stop()


# Shortcuts

ALL_KEYS = {"Center": 0x31, "Scan": 0x32, "Fullscreen": 0x35, "ActiveWindow": 0x36, "ScrollCapture": 0x37}


@check("every shortcut", "X11: shortcuts are taken directly from the system",
       settings={f"{name}HotkeyModifiers": 7 for name in ALL_KEYS} | {f"{name}HotkeyKey": key for name, key in ALL_KEYS.items()} | {"ToolHotkeys": {"_lastRegion": [7, 0x38], "_copyOnly": [7, 0x39]}})
def _(t):
    began = time.time()
    keys("ctrl+alt+shift+5")
    same("the full picture", t.picture().size, (W, H))
    keys("ctrl+alt+shift+6")
    true("the window", t.picture(count=2).width > 1000)
    for key in ("ctrl+alt+shift+1", "ctrl+alt+shift+2", "ctrl+alt+shift+7", "alt+shift+c", "alt+shift+t", "alt+shift+r"):
        keys(key)
        wait(f"the capture screen for {key}", t.app.overlay)
        keys("esc")
        t.app.no_overlay()
        time.sleep(0.2)
    keys("alt+shift+s")
    wait("the capture screen", t.app.overlay)
    drag(300, 300, 400, 360)
    same("an area", area_of_file(t, 3), (300, 300, 400, 360))
    t.app.no_overlay()
    keys("ctrl+alt+shift+8")
    same("the last area", area_of_file(t, 4), (300, 300, 400, 360))
    copy()
    keys("ctrl+alt+shift+9")
    wait("the capture screen to copy", t.app.overlay)
    t.take((500, 300, 600, 380))
    same("what was copied", place_of(wait("a copied picture", copied_picture)), (500, 300, 600, 380))
    same("files", len(t.files()), 4)
    same("letters that reached the page", [event["key"] for event in t.page.heard(began, "key") if event["key"].lower() in "sctr156789"], [])


@check("Caps Lock and Num Lock", "X11: they also work with Caps Lock or Num Lock on")
def _(t):
    for locks in (("caps",), ("num",), ("caps", "num")):
        keys(*locks)
        try:
            t.app.capture()
            keys("esc")
            t.app.no_overlay()
        finally:
            keys(*locks)
        time.sleep(0.2)


@check("holding a shortcut down does it once", "X11: a held shortcut counts once",
       settings={"FullscreenHotkeyModifiers": 7, "FullscreenHotkeyKey": 0x35})
def _(t):
    key_down("ctrl"), key_down("alt"), key_down("shift"), key_down("5")
    # The server repeats a key by itself, 25 times a second.
    time.sleep(2)
    key_up("5"), key_up("shift"), key_up("alt"), key_up("ctrl")
    t.file()
    time.sleep(1.5)
    same("pictures", len(t.files()), 1)


@check("a shortcut without Ctrl, Alt, Shift or Win", "A saved single letter without Ctrl, Alt, Shift or Win is silently not used", "A key without Ctrl, Alt and so on is ignored unless it is safe", settings={"HotkeyModifiers": 0, "HotkeyKey": 0x51})
def _(t):
    began = time.time()
    keys("q")
    time.sleep(0.8)
    same("the capture screen", t.app.overlay(), None)
    true("the page got the key", any(event["key"] == "q" for event in t.page.heard(began, "key")))
    same("messages", t.app.corner(), [])


for _key, _name, _code in (("f9", "F9", 0x78), ("print", "Print Screen", 0x2C), ("pause", "Pause", 0x13)):
    @check(f"{_name} alone", settings={"HotkeyModifiers": 0, "HotkeyKey": _code})
    def _(t, key=_key):
        keys(key)
        wait("the capture screen", t.app.overlay)
        t.take()
        same("what was captured", area_of_file(t), FREE)


@check("Super+Shift+S", settings={"HotkeyModifiers": 12, "HotkeyKey": 0x53})
def _(t):
    keys("win+shift+s")
    wait("the capture screen", t.app.overlay)
    t.take()
    same("what was captured", area_of_file(t), FREE)


@check("another program has the shortcut", "Shortcuts that another app has are named in one \"Hotkey conflict\" message", "That message has a button that opens the shortcuts in Settings",
       "A shortcut another program has is reported as not working")
def _(t):
    t.app.quit()
    other = display.Display()
    try:
        for key in "sc":
            other.screen().root.grab_key(other.keysym_to_keycode(XK.string_to_keysym(key)), X.Mod1Mask | X.ShiftMask, True, X.GrabModeAsync, X.GrabModeAsync)
        other.sync()
        t.app.launch()
        text = bare(t.app.message("Hotkey conflict"))
        true(f"both are in {text!r}", "shifts" in text and "shiftc" in text and "inuse" in text)
        t.app.press_words("Open Keyboard Shortcuts")
        t.app.part("Other shortcuts", window=SETTINGS, seconds=12)
    finally:
        other.close()
        t.app.stop()


@check("a tool shortcut during a capture", "The shortcut of another tool, pressed while the capture screen is open, switches to that tool", "A capture shortcut during a capture changes the tool of the open capture screen")
def _(t):
    t.app.capture()
    keys("alt+shift+c")
    time.sleep(0.4)
    click(500, 500)
    t.app.no_overlay()
    wait("the color is copied", lambda: (copied_text() or "").upper() == hex_at(500, 500))


# The system

@check("a message when it is ready", "Tray messages go to the notifications of the system", "Linux: system notifications are silent and do not stay in the list", "Linux: they have the OddSnap icon", settings={"ShowReadyNotification": True})
def _(t):
    began = time.time()
    t.app.restart()
    told = wait("the notification", lambda: t.desktop.heard("notice", began), 8)[0]
    same("the title", told.title, "OddSnap ready")
    true(f"it is silent and goes away: {told.hints}", told.hints.get("suppress-sound") is True and told.hints.get("transient") is True)
    picture = told.icon or str(told.hints.get("image-path", "")) or str(told.hints.get("desktop-entry", ""))
    true(f"the icon {picture!r}", "oddsnap" in picture.lower() or "image-data" in told.hints)


AUTOSTART = CONFIG / "autostart" / "com.jasperdevs.oddsnap.desktop"
ENTRY = SHARE / "applications" / "com.jasperdevs.oddsnap.desktop"


@check("starts with the system", "Linux: starts with the system through an autostart entry", settings={"StartWithWindows": True})
def _(t):
    wait("the entry", AUTOSTART.exists, 8)
    text = AUTOSTART.read_text()
    true(f"it starts this program: {text}", f'Exec="{t.app.program}"' in text)
    done = subprocess.run(["desktop-file-validate", str(AUTOSTART)], capture_output=True, text=True)
    same("what the system thinks of it", (done.returncode, "error" in done.stdout), (0, False))
    t.app.start({"StartWithWindows": False})
    wait("it is gone again", lambda: not AUTOSTART.exists(), 8)


@check("the entry in the menu", "Linux: makes a menu entry with a 512 pixel icon", "Linux: the entry says \"Screenshots, recordings and text from the screen\"",
       "Linux: the entry is found by screenshot, capture, record, gif and ocr", "Linux: the menu entry can be turned off", settings={"CreateStartMenuShortcut": True})
def _(t):
    wait("the entry", ENTRY.exists, 8)
    text = ENTRY.read_text()
    true(text, "Comment=Screenshots, recordings and text from the screen" in text)
    words_ = re.search(r"^Keywords=(.*)$", text, re.M)[1].split(";")
    true(f"found by {words_}", {"screenshot", "capture", "record", "gif", "ocr"} <= set(words_))
    icons = [file for file in (SHARE / "icons").rglob("*oddsnap*.png")]
    true(f"an icon in {icons}", icons)
    with Image.open(icons[0]) as picture:
        same("its size", picture.size, (512, 512))
    done = subprocess.run(["desktop-file-validate", str(ENTRY)], capture_output=True, text=True)
    same("what the system thinks of it", (done.returncode, "error" in done.stdout), (0, False))
    t.app.start({"CreateStartMenuShortcut": False})
    wait("it is gone again", lambda: not ENTRY.exists(), 8)


# Quitting

@check("Quit in the menu ends it")
def _(t):
    t.app.tray("Quit")
    same("how it ended", t.app.wait_end(), 0)


@check("the system ends it", settings={"TrayLeftClickAction": 7})
def _(t):
    t.app.process.terminate()
    same("how it ended", t.app.wait_end(), 0)
    same("the settings are whole", t.app.settings()["TrayLeftClickAction"], 7)
    t.app.launch()


@check("Quit asks about a changed picture", "Quit asks \"Discard changes?\" when an editor has unsaved changes")
def _(t):
    file = WORK / "changed.png"
    # Not the gray of the squares behind the picture.
    plain((600, 400), (60, 120, 200), file)
    editor = Editor(t, file, (60, 120, 200))
    editor.tool("Rectangle")
    editor.drag(150, 100, 350, 250)
    t.app.tray("Quit")
    t.app.says("Discard changes?")
    keys("esc")
    time.sleep(0.8)
    true("it still runs", t.app.is_running() and t.app.windows(EDITOR))
    t.app.tray("Quit")
    t.app.says("Discard changes?")
    t.app.press("Discard", window="Discard changes?")
    same("how it ended", t.app.wait_end(), 0)
