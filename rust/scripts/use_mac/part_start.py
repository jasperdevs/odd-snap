"""Starting, the icon in the menu bar and its menu, commands, shortcuts that work everywhere, and quitting."""
from base import *


def area_of_file(t, count=1):
    return place_of(t.picture(count=count))


def is_whole_page(picture):
    """A picture of the whole screen: its size, and the page where nothing else is."""
    same("the size", picture.size, monitor())
    same("the page in it", place_of(picture.crop((60, 100, 700, 600))), (60, 100, 700, 600))


def pin_with(t, w, h, color):
    pin = wait("the pinned picture", lambda: t.app.panel_of(w, h))
    # The pointer is in pictures of the screen too.
    move(8, monitor()[1] // 2)
    time.sleep(0.5)
    x, y = pin.middle
    found = screen((x, y, x + 1, y + 1)).getpixel((0, 0))
    # Another program made these colors, so the monitor may change them a little.
    true(f"the color of the pin: {found}, about {color}", max(abs(a - b) for a, b in zip(found, color)) < 40)


# The icon

@check("a left click on the icon starts a capture", "Left click does what is chosen in settings; area capture by default")
def _(t):
    t.app.icon_click()
    wait("the capture screen", t.app.overlay)
    t.app.take(300, 300, 500, 400)
    same("what was captured", area_of_file(t), (300, 300, 500, 400))


@check("the menu of the icon has every row", "First the capture tools, in the order chosen in settings",
       "Settings (UI/TrayIcon.cs:68", "Recent captures (UI/TrayIcon.cs:69", "History (UI/TrayIcon.cs:70", "Quit (UI/TrayIcon.cs:72", "\"Open image...\"")
def _(t):
    names = [row.name for row in t.app.open_tray()]
    print("     ", names)
    same("the rows", names, ["Rectangle select", "Center select", "Freeform select", "Fullscreen capture", "Active window", "Scroll capture", "Record", "OCR",
                             "Color picker", "QR/Barcode", "Sticker", "Open image...", "Settings", "Recent captures", "History", "Quit"])
    icon, menu = t.app.icon(), t.app.menu_area()
    true(f"the menu {menu} is below the icon {icon}", menu[0] <= icon[2] and menu[2] >= icon[0] and icon[3] - 6 <= menu[1] <= icon[3] + 14)


@check("Control and a click open the menu too")
def _(t):
    key_down("ctrl")
    t.app.icon_click()
    key_up("ctrl")
    wait("the menu", t.app.menu)


@check("with a copied picture the menu can edit and pin it", "\"Edit copied image\", only when a picture is copied", "\"Pin copied image\", only when a picture is copied")
def _(t):
    names = [row.name for row in t.app.open_tray()]
    true(f"neither without one: {names}", not any("copied" in name for name in names))
    keys("esc")
    wait("the menu is gone", lambda: not t.app.menu(), 3)
    copy(Image.new("RGB", (320, 200), (10, 120, 220)))
    t.app.tray("Edit copied image")
    t.app.window(EDITOR)
    true("the editor closes", t.app.calm())
    t.app.tray("Pin copied image")
    pin_with(t, 320, 200, (10, 120, 220))


@check("a click beside the menu closes it", "A click beside a menu closes it")
def _(t):
    t.app.open_tray()
    click(400, 400)
    wait("the menu is gone", lambda: not t.app.menu(), 3)
    t.app.open_tray()
    keys("esc")
    wait("the menu is gone with Esc", lambda: not t.app.menu(), 3)


@check("menu: the ways to choose an area")
def _(t):
    t.app.tray("Rectangle select")
    wait("the capture screen", t.app.overlay)
    t.app.take(600, 300, 700, 380)
    same("a rectangle", area_of_file(t), (600, 300, 700, 380))
    t.app.tray("Center select")
    wait("the capture screen", t.app.overlay)
    t.app.take(600, 400, 660, 440)
    same("around a middle", area_of_file(t, 2), (540, 360, 660, 440))
    t.app.tray("Freeform select")
    wait("the capture screen", t.app.overlay)
    move(500, 300), mouse_down()
    for x, y in ((700, 300), (700, 500), (500, 500)):
        for n in range(1, 11):
            fx, fy = pointer()
            move(fx + (x - fx) * n / 10, fy + (y - fy) * n / 10)
    mouse_up()
    t.app.no_overlay()
    w, h = t.picture(count=3).size
    true(f"what is inside the line: {w} × {h}", abs(w - 200) < 6 and abs(h - 200) < 6)


@check("menu: Fullscreen capture and Active window", "Takes all monitors in one picture")
def _(t):
    t.app.tray("Fullscreen capture")
    is_whole_page(t.picture())
    t.app.calm()
    with Page("small") as small:
        small.to_front()
        t.app.tray("Active window")
        same("the small window", place_of(t.picture(count=2)), small.window.area)


@check("menu: Color picker", "The hex code is copied without #")
def _(t):
    wanted = hex_at(300, 400)
    t.app.tray("Color picker")
    wait("the capture screen", t.app.overlay)
    click(300, 400)
    t.app.no_overlay()
    wait(f"{wanted} is copied", lambda: is_color(copied_text(), wanted))


@check("menu: OCR and QR/Barcode open the capture screen, and Scroll capture its own")
def _(t):
    for name in ("OCR", "QR/Barcode"):
        t.app.tray(name)
        wait(f"the capture screen for {name}", t.app.overlay)
        true(f"{name} is chosen", t.app.part(name).is_on)
        keys("esc")
        t.app.no_overlay()
    t.app.tray("Scroll capture")
    wait("something to choose the area on", t.app.windows)
    keys("esc")
    wait("it is gone", lambda: not t.app.windows())


@check("menu: Sticker without a key says what is missing", "Missing setup shows a message with a button to the sticker settings")
def _(t):
    t.app.tray("Sticker")
    wait("the capture screen, or a message", lambda: t.app.overlay() or t.app.messages(), 8)
    if t.app.overlay():
        t.app.take()
    # First it says that it is working on it.
    print("     ", t.app.message("Sticker setup needed", 15))
    t.app.press("Open Sticker Settings", kind="AXButton")
    t.app.window("Stickers", seconds=12)


@check("menu: Settings, twice and minimized", "Opening Settings again brings the open window forward, also when minimized")
def _(t):
    t.app.tray("Settings")
    t.app.window(*PAGES, seconds=12)
    time.sleep(0.6)
    keys("cmd+m")
    wait("it is minimized", lambda: not t.app.windows(), 6)
    t.app.tray("Settings")
    window = t.app.window(*PAGES)
    wait("it has the keyboard", lambda: front() == t.app.process.pid)
    same("windows of the settings", len(t.app.windows()), 1)
    true("a page is shown", window.size[0] > 500)


@check("menu: Recent captures and History")
def _(t):
    t.app.tray("Recent captures")
    t.app.window("Recent captures")
    t.app.calm()
    t.app.tray("History")
    t.app.window("History", seconds=12)


@check("menu: Open image", "open, edit: opens a picture in the editor; asks for one when no file is given")
def _(t):
    file = made("to open.png")
    before = windows_of()
    t.app.tray("Open image...")
    panel_for_files(t, before)
    keys("cmd+shift+g")
    time.sleep(1)
    write(str(file))
    time.sleep(0.5)
    keys("enter")
    time.sleep(1)
    keys("enter")
    t.app.window(EDITOR, seconds=10)
    true("the editor closes", t.app.calm())
    t.app.run("open", str(file))
    t.app.window(EDITOR)


@check("the icon while recording", "A click while recording stops it", "The menu is up to date each time it opens", "While recording, Record becomes \"Stop recording\"",
       "While recording there is also Pause or Resume", settings={"RecordingFormat": 0, "AdjustRecordingArea": False, "RecordingCountdownSeconds": 0, "OpenEditorAfterRecording": False,
                                                                 "TrayLeftClickAction": 5})
def _(t):
    before = screen(t.app.icon())
    t.app.tray("Record")
    wait("the capture screen", t.app.overlay)
    drag(300, 300, 600, 500)
    t.app.part("Stop", seconds=12)
    time.sleep(1)
    true("the icon looks different", differs(before, screen(t.app.icon()).resize(before.size)) > 0.01)
    true(f"its name says so: {t.app.icon_says()}", "recording" in t.app.icon_says().lower())
    names = [row.name for row in t.app.open_tray()]
    true(f"Stop recording and Pause, and no Record: {names}", "Stop recording" in names and "Pause" in names and "Record" not in names)
    t.app.choose("Pause")
    t.app.part("Resume")
    names = [row.name for row in t.app.open_tray()]
    true(f"Resume in {names}", "Resume" in names)
    keys("esc")
    t.app.icon_click()
    wait("the recording is over", lambda: not t.app.find("Stop"), 10)
    t.file("gif", seconds=20)
    same("the settings opened", [window.title for window in t.app.windows() if window.title], [])


CLICKS = {1: "History", 2: "a full picture", 3: "Record", 4: "Scroll capture", 5: "Settings", 6: "the menu", 7: "nothing"}


@check("each choice for a click on the icon", "Tray icon left click: Area capture, History, Full screen capture, Record, Scroll capture, Settings, Open menu, Do nothing", "A click does the action chosen for left click")
def _(t):
    for number, what in CLICKS.items():
        t.app.start({"TrayLeftClickAction": number})
        t.app.icon_click()
        if number == 1:
            t.app.window("History", seconds=12)
        elif number == 2:
            is_whole_page(t.picture())
        elif number in (3, 4):
            wait(what, t.app.windows)
            keys("esc")
        elif number == 5:
            t.app.window(*PAGES, seconds=12)
        elif number == 6:
            wait("the menu", t.app.menu)
            keys("esc")
        else:
            time.sleep(1.5)
            same("windows", t.app.windows(), [])


# Commands

@check("capture and area", "A command does the same as its shortcut, also when OddSnap was not running yet", "Words work plain, as --word or as /word, in any case; the first known one counts")
def _(t):
    for n, word in enumerate(("capture", "--area", "/CAPTURE")):
        t.app.capture(word)
        t.app.take(300 + n * 100, 300, 380 + n * 100, 350)
        same(f"what {word} captured", area_of_file(t, n + 1), (300 + n * 100, 300, 380 + n * 100, 350))
    t.app.quit()
    t.app.launch("fullscreen")
    is_whole_page(t.picture(count=4, seconds=12))


@check("fullscreen, screen and window", "window: takes the active window", "Takes the window in front")
def _(t):
    for n, word in enumerate(("fullscreen", "screen")):
        t.app.run(word)
        is_whole_page(t.picture(count=n + 1))
        t.app.calm()
    with Page("small") as small:
        small.to_front()
        t.app.run("window")
        same("only the small window", place_of(t.picture(count=3)), small.window.area)


@check("last", "last: takes the last area again", "A captured area is remembered as the last region", "Takes the same area again, live", "It is kept after a restart")
def _(t):
    t.app.capture()
    t.app.take(310, 320, 510, 440)
    same("the first", area_of_file(t), (310, 320, 510, 440))
    t.app.run("last")
    same("the same again", area_of_file(t, 2), (310, 320, 510, 440))
    t.app.restart()
    # Another window is there now, so an old picture would be wrong.
    with Page("notes"):
        t.app.run("last")
        true("what is there now", bool(changed(t.picture(count=3), (310, 320, 510, 440)).mean() > 0.5))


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
    t.app.take(600, 300, 800, 420)
    same("what was copied", place_of(wait("a copied picture", copied_picture)), (600, 300, 800, 420))
    time.sleep(1.5)
    same("files", t.files(), [])
    same("new in history", len(t.app.history()) - before, 0)


@check("color and colour", "color, colour: picks a color")
def _(t):
    for word, at in (("color", (333, 444)), ("colour", (800, 500))):
        wanted = hex_at(*at)
        t.app.capture(word)
        click(*at)
        t.app.no_overlay()
        wait(f"{wanted} is copied", lambda: is_color(copied_text(), wanted))
        t.app.calm()


@check("text, ocr, scan and qr")
def _(t):
    for word, tool in (("text", "OCR"), ("ocr", "OCR"), ("scan", "QR/Barcode"), ("qr", "QR/Barcode")):
        t.app.capture(word)
        true(f"{word} chooses {tool}", t.app.part(tool).is_on)
        keys("esc")
        t.app.no_overlay()


@check("pin", "pin: pins the last capture on top", "pin with a picture file: pins that file")
def _(t):
    t.app.capture()
    t.app.take(300, 300, 640, 520)
    t.file()
    t.app.calm()
    t.app.run("pin")
    wait("the pin", lambda: t.app.panel_of(340, 220))
    t.app.calm()
    keys("esc")
    t.app.run("pin", str(made("to pin.png", (401, 301), (1, 200, 3))))
    pin_with(t, 401, 301, (1, 200, 3))


@check("toolbar and recent open and close", "toolbar: shows or hides the quick toolbar", "recent: shows or hides recent captures")
def _(t):
    for word, part in (("toolbar", "Rectangle select"), ("recent", "No recent captures")):
        t.app.run(word)
        wait(f"{word} is open", t.app.windows)
        if word == "toolbar":
            t.app.part(part)
        else:
            t.app.window("Recent captures")
        time.sleep(0.4)
        t.app.run(word)
        wait(f"{word} is closed", lambda: not t.app.windows())


@check("paste and pin-copied", "paste: edits the copied picture", "pin-copied: pins the copied picture")
def _(t):
    copy(Image.new("RGB", (333, 222), (90, 10, 200)))
    t.app.run("paste")
    t.app.window(EDITOR)
    true("the editor closes", t.app.calm())
    t.app.run("pin-copied")
    pin_with(t, 333, 222, (90, 10, 200))


@check("settings, open-settings and history", "settings, open-settings: opens Settings", "history: opens History")
def _(t):
    for word, titles in (("settings", PAGES), ("open-settings", PAGES), ("history", ("History",))):
        t.app.run(word)
        t.app.window(*titles, seconds=12)
        true(f"the window of {word} closes", t.app.calm())


@check("a picture alone opens in the editor", "A picture file alone opens in the editor, as from \"Open with\"", "A relative file path is read from the folder the command was typed in",
       "Picture files are png, jpg, jpeg, bmp, webp and gif; only the first is used")
def _(t):
    for ending in ("png", "jpg", "jpeg", "bmp", "webp", "gif"):
        file = made(f"alone é.{ending}", (300, 200), (250, 250, 10))
        t.app.run(file.name, folder=WORK)
        t.app.window(EDITOR)
        true(f"{ending} was closed again", t.app.calm())


@check("started again without a word", "Started again with nothing asked, the running one opens Settings", "Only one OddSnap runs; a second start waits 250 ms, passes on what was asked and ends")
def _(t):
    t.app.run()
    t.app.window(*PAGES, seconds=12)
    running = subprocess.run(["pgrep", "-x", "OddSnap"], capture_output=True, text=True).stdout.split()
    same("programs that run", running, [str(t.app.process.pid)])


@check("two starts in the same moment")
def _(t):
    t.app.quit()
    both = [subprocess.Popen([t.app.program]) for _ in range(2)]
    try:
        ended = wait("one of them ends", lambda: next((one for one in both if one.poll() is not None), None), 15)
        same("how it ended", ended.returncode, 0)
        t.app.process = next(one for one in both if one is not ended)
        wait("the other one has its icon", t.app.icon, 15)
        stays("the other one runs", t.app.is_running, 2)
        # Since macOS 27 they are no windows of the program any more.
        same("icons in the menu bar", len(ask(ask(t.app.element, "AXExtrasMenuBar"), "AXChildren") or ()), 1)
    finally:
        for one in both:
            if one is not t.app.process and one.poll() is None:
                one.kill()


@check("an unknown word", "Unknown words are ignored: OddSnap just starts")
def _(t):
    t.app.quit()
    t.app.launch("bananas")
    time.sleep(1)
    same("windows", t.app.windows(), [])


# Shortcuts

OWN = {"Center": "1", "Scan": "2", "Fullscreen": "5", "ActiveWindow": "6", "ScrollCapture": "7"}


@check("every shortcut", "Ctrl in a saved shortcut is Command, and the Windows key is Control", settings={f"{name}HotkeyModifiers": 7 for name in OWN} | {f"{name}HotkeyKey": ord(key) for name, key in OWN.items()}
       | {"ToolHotkeys": {"_lastRegion": [7, 0x38], "_copyOnly": [7, 0x39]}, "ActiveWindowHotkeyModifiers": 9})
def _(t):
    keys("cmd+option+shift+5")
    is_whole_page(t.picture())
    t.app.calm()
    with Page("small") as small:
        small.to_front()
        keys("ctrl+option+6")
        same("the window", place_of(t.picture(count=2)), small.window.area)
    # Its preview would be taken for the screen for scrolling.
    true("the previews are gone", t.app.calm())
    t.page.to_front()
    for press, tool in (("cmd+option+shift+1", "Center select"), ("cmd+option+shift+2", "QR/Barcode"), ("option+shift+c", "Color picker"), ("option+shift+t", "OCR")):
        keys(press)
        wait(f"the capture screen for {tool}", t.app.overlay)
        if tool != "Center select":
            true(f"{press} chooses {tool}", t.app.part(tool).is_on)
        keys("esc")
        t.app.no_overlay()
    keys("cmd+option+shift+7")
    wait("the screen for scrolling", t.app.windows)
    time.sleep(0.4)
    keys("esc")
    wait("it is gone", lambda: not t.app.windows())
    keys("option+shift+s")
    wait("the capture screen", t.app.overlay)
    t.app.take(300, 300, 400, 360)
    same("an area", area_of_file(t, 3), (300, 300, 400, 360))
    keys("cmd+option+shift+8")
    same("the last area", area_of_file(t, 4), (300, 300, 400, 360))
    copy()
    keys("cmd+option+shift+9")
    wait("the capture screen", t.app.overlay)
    t.app.take(500, 300, 620, 380)
    same("only copied", place_of(wait("a copied picture", copied_picture)), (500, 300, 620, 380))
    time.sleep(1)
    same("files", len(t.files()), 4)


@check("holding a shortcut down does it once")
def _(t):
    key_down("option"), key_down("shift")
    for _ in range(15):
        key_down("s")
        time.sleep(0.03)
    key_up("s"), key_up("shift"), key_up("option")
    wait("the capture screen", t.app.overlay)
    keys("esc")
    t.app.no_overlay()
    time.sleep(1)
    same("another capture screen", t.app.overlay(), None)


@check("a shortcut without Command, Option, Shift or Control", "A saved single letter without Ctrl, Alt, Shift or Win is silently not used", "A key without Ctrl, Alt and so on is ignored unless it is safe", settings={"HotkeyModifiers": 0, "HotkeyKey": 0x51})
def _(t):
    began = time.time()
    keys("q")
    time.sleep(0.8)
    same("the capture screen", t.app.overlay(), None)
    true("the page got the key", any(event["key"] == "q" for event in t.page.heard(began, "key")))
    same("messages", t.app.messages(), [])


@check("a tool shortcut during a capture", "The shortcut of another tool, pressed while the capture screen is open, switches to that tool", "A capture shortcut during a capture changes the tool of the open capture screen")
def _(t):
    wanted = hex_at(500, 500)
    t.app.capture()
    keys("option+shift+c")
    time.sleep(0.4)
    click(500, 500)
    t.app.no_overlay()
    wait(f"{wanted} is copied", lambda: is_color(copied_text(), wanted))


# Quitting

@check("Quit in the menu ends it")
def _(t):
    t.app.tray("Quit")
    same("how it ended", t.app.wait_end(), 0)


# 0.11.4 has the menu that Avalonia gives every program on a Mac, with "Quit" and this key.
@check("Command and Q with the settings in front quits")
def _(t):
    t.app.run("settings")
    t.app.window(*PAGES, seconds=12)
    wait("it has the keyboard", lambda: front() == t.app.process.pid)
    keys("cmd+q")
    same("how it ended", t.app.wait_end(8), 0)


@check("Command and Q in the page behind does not end OddSnap")
def _(t):
    began = time.time()
    keys("cmd+q")
    wait("the page got it", lambda: t.page.heard(began, "key"))
    stays("OddSnap runs", t.app.is_running, 1.5)


@check("Quit asks about a changed picture", "Quit asks \"Discard changes?\" when an editor has unsaved changes")
def _(t):
    t.app.run("open", str(made("changed.png", (600, 400), "white")))
    window = t.app.window(EDITOR)
    time.sleep(0.6)
    keys("r")
    x, y = window.middle
    drag(x - 80, y - 60, x + 80, y + 40)
    t.app.tray("Quit")
    wait("the question", lambda: "Discard changes?" in [window.title for window in t.app.windows()] or "Discard changes?" in t.app.text())
    keys("esc")
    time.sleep(0.8)
    true("it still runs", t.app.is_running())
    t.app.tray("Quit")
    t.app.press("Discard", kind="AXButton")
    same("how it ended", t.app.wait_end(), 0)
