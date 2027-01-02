"""Starting, the icon by the clock and its menu, commands, shortcuts that work everywhere, and quitting."""
import subprocess

from base import *


def area_of_file(t, count=1):
    return place_of(t.picture(count=count))


def full():
    return (0, 0, *monitor())


# The icon

@check("a left click on the icon starts a capture", "Left click does what is chosen in settings; area capture by default")
def _(t):
    t.app.tray_click()
    wait("the capture screen", t.app.overlay)
    drag(300, 300, 500, 400)
    same("what was captured", area_of_file(t), (300, 300, 500, 400))


@check("a double click on the icon is one capture")
def _(t):
    t.app.tray_click(times=2)
    wait("the capture screen", t.app.overlay)
    time.sleep(0.6)
    true("the second click did not end it", t.app.overlay())
    keys("esc")
    t.app.no_overlay()
    time.sleep(0.8)
    same("a second capture screen", t.app.overlay(), None)


@check("a middle click on the icon opens History", "Middle click opens History")
def _(t):
    t.app.tray_click("middle")
    window = t.app.window("Settings") if t.app.windows("Settings") else wait("a window", t.app.windows)[0]
    true("History is what it shows", "History" in t.app.text())


@check("the menu of the icon has every row", "Right click opens the menu at the pointer", "First the capture tools, in the order chosen in settings",
       "Settings (UI/TrayIcon.cs:68", "Recent captures (UI/TrayIcon.cs:69", "History (UI/TrayIcon.cs:70", "Quit (UI/TrayIcon.cs:72", "\"Open image...\"")
def _(t):
    rows = t.app.open_tray()
    names = [row.name.split("\t")[0] for row in rows]
    print("     ", names)
    for name in ("Rectangle select", "Record", "OCR", "Color picker", "Open image...", "Settings", "Recent captures", "History", "Quit"):
        true(f"{name} is in {names}", any(row.startswith(name) for row in names))
    true("nothing about a copied picture", not any("copied" in name for name in names))
    left, top, right, bottom = t.app.tray_place()
    area = t.app.menu()[0].area
    true(f"the menu {area} is at the icon {left, top}", area[0] - 5 <= right and area[2] + 5 >= left and area[3] <= bottom + 5)


@check("with a copied picture the menu can edit and pin it", "\"Edit copied image\", only when a picture is copied", "\"Pin copied image\", only when a picture is copied")
def _(t):
    copy(Image.new("RGB", (320, 200), (10, 120, 220)))
    names = [row.name for row in t.app.open_tray()]
    true(f"both rows are in {names}", any(n.startswith("Edit copied image") for n in names) and any(n.startswith("Pin copied image") for n in names))
    t.app.choose("Edit copied image")
    t.app.window("Edit picture")
    t.app.calm()
    before = len(t.app.windows())
    t.app.tray("Pin copied image")
    pin = wait("the pinned picture", lambda: next((w for w in t.app.windows() if w.size[0] >= 320 and w.size[1] >= 200), None))
    time.sleep(0.4)
    x, y = pin.middle
    same("the color in the middle of the pin", screen((x, y, x + 1, y + 1)).convert("RGB").getpixel((0, 0)), (10, 120, 220))


@check("a click beside the menu closes it", "A click elsewhere closes the menu")
def _(t):
    t.app.open_tray()
    click(400, 400)
    wait("the menu is gone", lambda: not t.app.menu(), 3)
    t.app.open_tray()
    keys("esc")
    wait("the menu is gone with Esc", lambda: not t.app.menu(), 3)


for _name, _of in (("Rectangle select", "rect"), ("Freeform select", "free"), ("Center select", "center")):
    @check(f"tray menu: {_name}")
    def _(t, name=_name, _of=_of):
        t.app.tray(name)
        wait("the capture screen", t.app.overlay)
        time.sleep(0.3)
        if _of == "free":
            # A line that goes around nothing chooses nothing.
            drag(600, 300, 700, 300, release=False)
            for (x, y), (right, bottom) in (((700, 300), (700, 380)), ((700, 380), (600, 380)), ((600, 380), (600, 304))):
                for n in range(1, 9):
                    move(x + (right - x) * n / 8, y + (bottom - y) * n / 8)
            mouse_up()
        else:
            drag(600, 300, 700, 380)
        t.app.no_overlay()
        picture = t.picture()
        true(f"a picture of {picture.size}", picture.width > 90)


@check("tray menu: Fullscreen capture", "Takes all monitors in one picture")
def _(t):
    t.app.tray("Fullscreen capture")
    same("the size", t.picture().size, monitor())


@check("tray menu: Color picker")
def _(t):
    t.app.tray("Color picker")
    wait("the capture screen", t.app.overlay)
    click(300, 400)
    t.app.no_overlay()
    r, g, b = pattern((300, 400, 301, 401))[0, 0]
    wait("the color is copied", lambda: (copied_text() or "").upper() == f"{r:02X}{g:02X}{b:02X}")


@check("tray menu: Settings, twice and minimized", "Opening Settings again brings the open window forward, also when minimized")
def _(t):
    t.app.tray("Settings")
    window = t.app.window("Settings", 12)
    user32.ShowWindow(window.handle, 6)
    time.sleep(0.5)
    t.app.tray("Settings")
    wait("it is in front again", lambda: front() == window.handle and not user32.IsIconic(window.handle))
    same("windows of the settings", len(t.app.windows("Settings")), 1)


@check("tray menu: Recent captures")
def _(t):
    t.app.tray("Recent captures")
    t.app.window("Recent captures")


@check("tray menu: History")
def _(t):
    t.app.tray("History")
    wait("History", lambda: "History" in t.app.text(), 12)


@check("tray menu: Open image", "open, edit: opens a picture in the editor; asks for one when no file is given")
def _(t):
    file = WORK / "to open.png"
    Image.new("RGB", (500, 300), (200, 80, 40)).save(file)
    t.app.tray("Open image...")
    wait("a window to choose a file", lambda: [w for w in t.app.windows() if w.kind == "#32770"])
    time.sleep(0.8)
    write(str(file))
    keys("enter")
    t.app.window("Edit picture")
    t.app.calm()
    t.app.run("open", str(file))
    t.app.window("Edit picture")


@check("the icon while recording", "Left click while recording always stops the recording", "While recording, Record becomes \"Stop recording\"",
       "While recording there is also Pause or Resume", settings={"RecordingFormat": 0, "AdjustRecordingArea": False, "RecordingCountdownSeconds": 0, "TrayLeftClickAction": 5})
def _(t):
    before = screen(t.app.tray_place())
    t.app.tray("Record")
    wait("the capture screen", t.app.overlay)
    drag(300, 300, 600, 500)
    t.app.part("Stop", seconds=10)
    time.sleep(1)
    after = screen(t.app.tray_place())
    # The taskbar is dark while recording, and so is the dot. Nothing else on the icon has a color.
    red = [int((seen[..., 0] - seen[..., 1:].max(axis=-1) > 60).sum()) for seen in (pixels(before), pixels(after))]
    true(f"a red dot on the icon, and none before: {red} pixels", red[0] == 0 and red[1] > 5)
    names = [row.name for row in t.app.open_tray()]
    true(f"Stop recording and Pause in {names}", any(n.startswith("Stop recording") for n in names) and any(n.startswith("Pause") for n in names))
    t.app.choose("Pause")
    t.app.part("Resume")
    names = [row.name for row in t.app.open_tray()]
    true(f"Resume in {names}", any(n.startswith("Resume") for n in names))
    keys("esc")
    t.app.tray_click()
    wait("the recording is over", lambda: not t.app.find("Stop"), 10)
    same("the settings opened", t.app.windows("Settings"), [])


CLICKS = {1: "History", 2: "a full picture", 5: "Settings", 6: "the menu", 7: "nothing"}
for _number, _what in CLICKS.items():
    @check(f"a click on the icon set to {_what}", settings={"TrayLeftClickAction": _number})
    def _(t, number=_number):
        t.app.tray_click()
        if number == 1:
            wait("History", lambda: "History" in t.app.text(), 12)
        elif number == 2:
            same("the size", t.picture().size, monitor())
        elif number == 5:
            t.app.window("Settings", 12)
        elif number == 6:
            wait("the menu", t.app.menu)
        else:
            time.sleep(1.5)
            same("windows", t.app.windows(), [])


# Commands

@check("capture and area", "A command does the same as its shortcut, also when OddSnap was not running yet", "Words work plain, as --word or as /word, in any case; the first known one counts")
def _(t):
    for n, word in enumerate(("capture", "--area", "/CAPTURE")):
        t.app.capture(word)
        drag(300 + n * 100, 300, 380 + n * 100, 350)
        same(f"what {word} captured", area_of_file(t, n + 1), (300 + n * 100, 300, 380 + n * 100, 350))
        time.sleep(0.3)


@check("a command when it was not running")
def _(t):
    t.app.quit()
    t.app.launch("fullscreen")
    same("the size", t.picture().size, monitor())


@check("window", "window: takes the active window", "Takes the window in front")
def _(t):
    t.app.run("window")
    picture = t.picture()
    left, top, right, bottom = win32gui.GetClientRect(t.page.window)
    true(f"a picture of the whole window: {picture.size}", picture.width >= right - 2 and picture.height >= bottom)


@check("last", "last: takes the last area again", "A captured area is remembered as the last region", "Takes the same area again, live", "It is kept after a restart")
def _(t):
    t.app.capture()
    drag(310, 320, 510, 440)
    same("the first", area_of_file(t), (310, 320, 510, 440))
    t.app.run("last")
    same("the same again", area_of_file(t, 2), (310, 320, 510, 440))
    t.app.restart()
    t.app.run("last")
    same("after a restart", area_of_file(t, 3), (310, 320, 510, 440))


@check("last without one", "Without one: \"No previous region\" with a button \"Start Region Capture\"", fresh=True)
def _(t):
    t.app.run("last")
    t.app.message("No previous region")
    t.app.press("Start Region Capture")
    wait("the capture screen", t.app.overlay)


@check("copy", "copy: captures to the clipboard only", "Copy only: no file, no history and no upload")
def _(t):
    before = len(t.app.history())
    t.app.capture("copy")
    drag(700, 300, 900, 420)
    picture = wait("a copied picture", copied_picture)
    same("what was copied", place_of(picture), (700, 300, 900, 420))
    time.sleep(1.5)
    same("files", t.files(), [])
    same("new in history", len(t.app.history()) - before, 0)


@check("color", "color, colour: picks a color", "The hex code is copied without #")
def _(t):
    for word, at in (("color", (333, 444)), ("colour", (900, 500))):
        t.app.capture(word)
        click(*at)
        t.app.no_overlay()
        r, g, b = pattern((*at, at[0] + 1, at[1] + 1))[0, 0]
        wait("the color is copied", lambda: (copied_text() or "").upper() == f"{r:02X}{g:02X}{b:02X}")


@check("pin", "pin: pins the last capture on top", "pin with a picture file: pins that file")
def _(t):
    t.app.capture()
    drag(300, 300, 640, 520)
    t.file()
    t.app.calm()
    t.app.run("pin")
    pin = wait("the pin", lambda: next((w for w in t.app.windows() if w.size[0] >= 340), None))
    t.app.calm()
    file = WORK / "to pin.png"
    Image.new("RGB", (401, 301), (1, 200, 3)).save(file)
    t.app.run("pin", str(file))
    pin = wait("the pinned file", lambda: next((w for w in t.app.windows() if w.size[0] >= 401), None))
    time.sleep(0.4)
    same("its color", screen((pin.middle[0], pin.middle[1], pin.middle[0] + 1, pin.middle[1] + 1)).convert("RGB").getpixel((0, 0)), (1, 200, 3))


@check("toolbar and recent open and close", "toolbar: shows or hides the quick toolbar", "recent: shows or hides recent captures")
def _(t):
    for word in ("toolbar", "recent"):
        t.app.run(word)
        wait(f"{word} is open", t.app.windows)
        time.sleep(0.5)
        t.app.run(word)
        wait(f"{word} is closed", lambda: not t.app.windows())


@check("paste and pin-copied", "paste: edits the copied picture", "pin-copied: pins the copied picture")
def _(t):
    copy(Image.new("RGB", (333, 222), (90, 10, 200)))
    t.app.run("paste")
    t.app.window("Edit picture")
    t.app.calm()
    t.app.run("pin-copied")
    wait("the pin", lambda: next((w for w in t.app.windows() if w.size[0] >= 333), None))


@check("a picture alone opens in the editor", "A picture file alone opens in the editor, as from \"Open with\"", "A relative file path is read from the folder the command was typed in",
       "Picture files are png, jpg, jpeg, bmp, webp and gif; only the first is used")
def _(t):
    for ending in ("png", "jpg", "jpeg", "bmp", "webp", "gif"):
        file = WORK / f"alone é.{ending}"
        Image.new("RGB", (300, 200), (250, 250, 10)).save(file)
        subprocess.Popen([t.app.program, file.name], cwd=WORK).wait(15)
        t.app.window("Edit picture")
        true(f"{ending} was closed again", t.app.calm())


@check("started again without a word", "Started again with nothing asked, the running one opens Settings", "Only one OddSnap runs; a second start waits 250 ms, passes on what was asked and ends")
def _(t):
    t.app.run()
    t.app.window("Settings", 12)
    running = subprocess.run(["tasklist", "/fi", "imagename eq OddSnap.exe", "/fo", "csv", "/nh"], capture_output=True, text=True).stdout.count("OddSnap.exe")
    same("programs that run", running, 1)


@check("an unknown word", "Unknown words are ignored: OddSnap just starts")
def _(t):
    t.app.quit()
    t.app.launch("bananas")
    time.sleep(1)
    same("windows", t.app.windows(), [])


# Shortcuts

ALL_KEYS = {
    "Center": 0x31, "Scan": 0x32, "Fullscreen": 0x35, "ActiveWindow": 0x36, "ScrollCapture": 0x37,
}


@check("every shortcut", settings={f"{name}HotkeyModifiers": 7 for name in ALL_KEYS} | {f"{name}HotkeyKey": key for name, key in ALL_KEYS.items()} | {"ToolHotkeys": {"_lastRegion": [7, 0x38], "_copyOnly": [7, 0x39]}})
def _(t):
    keys("ctrl+alt+shift+5")
    same("the full picture", t.picture().size, monitor())
    keys("ctrl+alt+shift+6")
    true("the window", t.picture(count=2).width > 1000)
    for key in "17":
        keys(f"ctrl+alt+shift+{key}")
        wait(f"the capture screen for {key}", t.app.overlay)
        keys("esc")
        t.app.no_overlay()
    keys("alt+shift+c")
    wait("the capture screen for a color", t.app.overlay)
    keys("esc")
    t.app.no_overlay()
    keys("alt+shift+t")
    wait("the capture screen for text", t.app.overlay)
    keys("esc")
    t.app.no_overlay()
    keys("alt+shift+s")
    wait("the capture screen", t.app.overlay)
    drag(300, 300, 400, 360)
    same("an area", area_of_file(t, 3), (300, 300, 400, 360))
    keys("ctrl+alt+shift+8")
    same("the last area", area_of_file(t, 4), (300, 300, 400, 360))


@check("holding a shortcut down does it once", "Holding the keys down does it once")
def _(t):
    key_down("alt"), key_down("shift")
    for _ in range(15):
        key_down("s")
        time.sleep(0.03)
    key_up("s"), key_up("shift"), key_up("alt")
    wait("the capture screen", t.app.overlay)
    keys("esc")
    t.app.no_overlay()
    time.sleep(1)
    same("another capture screen", t.app.overlay(), None)


@check("Win+Shift+S can be taken over", "Shortcuts Windows uses itself, like Win+Shift+S, can be taken over", "Doing that does not open the Start menu", settings={"HotkeyModifiers": 12, "HotkeyKey": 0x53})
def _(t):
    keys("win+shift+s")
    wait("the capture screen", t.app.overlay)
    time.sleep(0.5)
    drag(300, 300, 450, 400)
    same("what was captured", area_of_file(t), (300, 300, 450, 400))


@check("a shortcut without Ctrl, Alt, Shift or Win", "A saved single letter without Ctrl, Alt, Shift or Win is silently not used", settings={"HotkeyModifiers": 0, "HotkeyKey": 0x51})
def _(t):
    began = time.time()
    keys("q")
    time.sleep(0.8)
    same("the capture screen", t.app.overlay(), None)
    true("the page got the key", any(event["key"] == "q" for event in t.page.heard(began, "key")))
    same("messages", t.app.messages(), [])


@check("another program has the shortcut", "Shortcuts that another app has are named in one \"Hotkey conflict\" message", "That message has a button that opens the shortcuts in Settings")
def _(t):
    t.app.quit()
    try:
        true("this takes Alt+Shift+S", user32.RegisterHotKey(None, 1, 5, 0x53))
        true("and Alt+Shift+C", user32.RegisterHotKey(None, 2, 5, 0x43))
        t.app.launch()
        text = t.app.message("Hotkey conflict")
        true(f"both are in {text!r}", "Alt+Shift+S" in text and "Alt+Shift+C" in text)
        t.app.press("Open Keyboard Shortcuts")
        t.app.window("Settings", 12)
    finally:
        user32.UnregisterHotKey(None, 1), user32.UnregisterHotKey(None, 2)
        t.app.stop()


@check("a tool shortcut during a capture", "The shortcut of another tool, pressed while the capture screen is open, switches to that tool", "A capture shortcut during a capture changes the tool of the open capture screen")
def _(t):
    t.app.capture()
    keys("alt+shift+c")
    time.sleep(0.4)
    click(500, 500)
    t.app.no_overlay()
    r, g, b = pattern((500, 500, 501, 501))[0, 0]
    wait("the color is copied", lambda: (copied_text() or "").upper() == f"{r:02X}{g:02X}{b:02X}")


# Quitting

@check("Quit in the menu ends it")
def _(t):
    t.app.tray("Quit")
    same("how it ended", t.app.wait_end(), 0)


@check("Quit asks about a changed picture", "Quit asks \"Discard changes?\" when an editor has unsaved changes")
def _(t):
    file = WORK / "changed.png"
    Image.new("RGB", (600, 400), "white").save(file)
    t.app.run("open", str(file))
    window = t.app.window("Edit picture")
    time.sleep(0.5)
    # Windows keeps the page in front, because it was used last and this program is not.
    user32.keybd_event(0x87, 0, 0, 0)
    user32.keybd_event(0x87, 0, 2, 0)
    user32.SetForegroundWindow(window.handle)
    wait("the editor is in front", lambda: front() == window.handle)
    t.app.press("Rectangle", window="Edit picture")
    x, y = window.middle
    drag(x - 80, y - 60, x + 80, y + 40)
    time.sleep(0.4)
    t.snap("drawn")
    true("something was drawn", not t.app.part("Undo", window="Edit picture").has("disabled"))
    t.app.tray("Quit")
    wait("the question", lambda: "Discard changes?" in t.app.text())
    keys("esc")
    time.sleep(0.8)
    true("it still runs", t.app.is_running())
    # Twice: there is only one question.
    t.app.tray("Quit")
    wait("the question again", lambda: "Discard changes?" in t.app.text())
    t.app.press("Discard")
    same("how it ended", t.app.wait_end(), 0)
