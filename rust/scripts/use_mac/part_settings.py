"""The settings, changed with the mouse and looked at again after a restart, and what happens when something is broken."""
import random

from base import *

# What is not here is as OddSnap has it by itself.
SWITCHES = {
    "General": (("Disable animations", "DisableAnimations"), ("Mute capture sounds", "MuteSounds")),
    "Previews": (("Auto-pin screenshot previews", "AutoPinPreviews"), ("Fade out instead of sliding away", "ToastFadeOutEnabled"), ("Show startup notification", "ShowReadyNotification"),
                 ("Show what's new after an update", "ShowNewsAfterUpdate"), ("Close preview after copying", "ClosePreviewAfterCopy")),
    "Capture": (("Resize the area before capturing", "AdjustScreenshotArea"), ("Show pixel magnifier while selecting", "ShowCaptureMagnifier"), ("Show crosshair guides", "ShowCrosshairGuides"),
                ("Smooth freehand strokes", "SmoothFreehand"), ("Open editor after capture", "OpenEditorAfterCapture"), ("Keep drawings changeable", "KeepDrawingsChangeable"),
                ("Create monthly subfolders", "SaveInMonthlyFolders"), ("Ask for file name every time", "AskForFileNameOnSave"), ("Save screenshots to file", "SaveToFile")),
    "Recording": (("Resize the area first", "AdjustRecordingArea"), ("Show clicks", "ShowClicksInRecordings"), ("Show keys", "ShowKeysInRecordings"), ("Trim automatically", "TrimRecordings"),
                  ("Edit after recording", "OpenEditorAfterRecording")),
}
LISTS = {
    "General": (("Menu bar icon left click action", "Settings", "TrayLeftClickAction", 5),),
    "Previews": (("Preview position", "Top Left", "ToastPosition", 2), ("Preview duration", "3 seconds", "ToastDurationSeconds", 3)),
    "Capture": (("Default capture tool", "Freeform", "DefaultCaptureMode", 1), ("Window detection", "Off", "WindowDetection", 0), ("Center aspect ratio", "16:9", "CenterSelectionAspectRatio", 2),
                ("Scrolling capture mode", "Manual", "ScrollingCaptureMode", 1), ("Capture delay", "5 seconds", "CaptureDelaySeconds", 5), ("Default format", "WebP", "CaptureImageFormat", 3),
                ("Max image size", "1080p", "CaptureMaxLongEdge", 1080)),
    "Recording": (("Recording format", "MKV", "RecordingFormat", 3), ("Recording resolution", "720p max", "RecordingQuality", 2), ("Recording FPS", "24", "RecordingFps", 24),
                  ("Countdown", "5 seconds", "RecordingCountdownSeconds", 5)),
}
LINES = {
    "General": ("Disable animations: on or off", "Mute capture sounds: on or off", "Tray icon left click: Area capture"),
    "Previews": ("Auto-pin screenshot previews: on or off", "Fade out instead of sliding away: on or off", "Show startup notification: on or off", "Show what's new after an update: on or off",
                 "Close preview after copying: on or off", "Preview position: Right, Left", "Preview duration: 1.5, 2"),
    "Capture": ("Resize the area before capturing: on or off", "Show pixel magnifier while selecting: on or off", "Show crosshair guides: on or off", "Smooth freehand strokes: on or off",
                "Open editor after capture: on or off", "Keep drawings changeable: on or off", "Create monthly subfolders: on or off", "Ask for file name every time: on or off",
                "Save screenshots to file: on or off", "Default capture tool: Rectangle, Center, Freeform", "Window detection: Off, Windows only", "Center aspect ratio: Free, Square",
                "Scrolling capture mode: Automatic, Manual", "Capture delay: None, 3, 5, 10", "Default format: PNG, JPG", "Max image size: Original, 2160p"),
    "Recording": ("Resize the area first: on or off", "Show clicks: on or off", "Show keys: on or off", "Trim automatically: on or off", "Edit after recording: on or off",
                  "Format: GIF, MP4, WebM, MKV", "Resolution: Original, 1080p", "FPS: 15, 24, 30, 60", "Countdown: None, 3, 5, 10 seconds"),
}


def saved(t, key, wanted):
    def is_so():
        try:
            return t.app.settings().get(key) == wanted
        except (OSError, ValueError):
            return False
    wait(f"{key} is {wanted!r} in the file", is_so, 4)


def still_works(t, before=None):
    """An area is captured and is a file. `before`: what is there when it is not only the page."""
    count = len(t.files("png"))
    t.app.capture()
    t.app.take()
    picture = t.picture(count=count + 1)
    if before:
        true(f"a capture of what was there: {differs(before, picture):.3f} is different", differs(before, picture) < 0.01)
    else:
        same("a capture", place_of(picture), FREE)
    t.app.calm()


def all_of(page):
    """Changes everything on it, and looks again after a restart."""
    @check(f"everything on the page {page}", *LINES[page])
    def _(t):
        t.app.open_settings(page)
        now = {}
        for name, key in SWITCHES[page]:
            was = t.app.control(name, kind="AXCheckBox").is_on
            true(f"{name} says what is in the file", t.app.settings().get(key, was) in (was, None))
            t.app.switch(name)
            same(f"the switch {name}", t.app.control(name, kind="AXCheckBox").is_on, not was)
            saved(t, key, not was)
            now[name] = not was
        chosen = {}
        for name, choice, key, wanted in LISTS[page]:
            t.app.pick(name, choice)
            saved(t, key, wanted)
            chosen[name] = choice
        t.app.calm()
        t.app.restart()
        for name, key in SWITCHES[page]:
            same(f"{key} after a restart", t.app.settings()[key], now[name])
        t.app.open_settings(page)
        for name, is_on in now.items():
            same(f"the switch {name} after a restart", t.app.control(name, kind="AXCheckBox").is_on, is_on)
        for name, choice in chosen.items():
            shows = str(t.app.control(name, kind="AXPopUpButton").now() or "")
            true(f"{name} shows {shows!r} after a restart, chosen was {choice!r}", shows.startswith(choice))
        same("messages", t.app.messages(), [])


for page in SWITCHES:
    all_of(page)


@check("every page opens", "Page 1 is General", "Page 2 is Previews", "Page 3 is Tools", "Page 4 is Capture", "Page 5 is Recording", "Page 6 is OCR", "Page 7 is Stickers", "Page 8, after a line, is History",
       "Page 9 is Uploads", "Page 10, after a line, is About", "Opens on the General page")
def _(t):
    t.app.run("settings")
    same("the first page", t.app.window(*PAGES, seconds=12).title, "General")
    seen = {}
    for page in PAGES:
        t.app.go_to(page)
        seen[page] = t.app.text()
        true(f"there is something on {page}", len(seen[page].split("\n")) > 14)
    same("different pages", len(set(seen.values())), len(PAGES))
    places = [min(part.area[1] for part in t.app.parts() if part.kind == "AXStaticText" and part.is_named(page) and part.area[2] - part.around[0] < 300 * scale()) for page in PAGES]
    same("their order", places, sorted(places))


@check("what a Mac does not have is hidden", "The Start menu card is hidden", "The setting for all monitors is hidden", "The HDR setting is hidden")
def _(t):
    t.app.open_settings("General")
    true("the text of the page can be read", "Disable animations" in t.app.text())
    true("no Start menu", "Start menu" not in t.app.text() and "Start Menu" not in t.app.text())
    t.app.go_to("Capture")
    text = t.app.text()
    true("the text of the page can be read", "Smooth freehand strokes" in text)
    same("what should not be there", [line for line in text.split("\n") if "all monitors" in line.lower() or "HDR" in line], [])


@check("the names are those of a Mac", "On Mac it is named \"Menu bar icon left click\"")
def _(t):
    t.app.open_settings("Capture")
    text = t.app.text()
    true("Finder", "Show saved file in Finder" in text)
    true("no Explorer", "Explorer" not in text)
    t.app.go_to("General")
    true("the menu bar", "Menu bar icon left click" in t.app.text())


@check("copy and preview are one of four choices", "These two switches are saved as one of four choices", "Copy to clipboard: on or off", "Show image preview: on or off")
def _(t):
    t.app.open_settings("Capture")
    for name, wanted in (("Copy to clipboard", 2), ("Show image preview", 3), ("Copy to clipboard", 0), ("Show image preview", 1)):
        t.app.switch(name)
        saved(t, "AfterCapture", wanted)


@check("a choice counts for the next capture", "Every change is saved at once, no OK button")
def _(t):
    t.app.open_settings("Capture")
    t.app.pick("Default format", "JPG")
    t.app.control("JPG quality", kind="AXPopUpButton")
    t.app.switch("Create monthly subfolders")
    saved(t, "SaveInMonthlyFolders", True)
    t.app.calm()
    t.app.capture()
    t.app.take()
    file = t.file("jpg")
    same("the folder above that of the month", file.parent.parent, CAPTURES)
    true(f"{file.parent.name} is a month", re.fullmatch(time.strftime("%Y-%m"), file.parent.name))


@check("the pattern for file names")
def _(t):
    t.app.open_settings("Capture")
    t.app.control("File name pattern", kind="AXTextField").click()
    keys("cmd+a")
    write("mine {w}x{h}")
    saved(t, "FileNameTemplate", "mine {w}x{h}")
    t.app.calm()
    t.app.capture()
    t.app.take()
    same("the name", t.file().name, "mine 320x180.png")


@check("the sound volume", "Sound volume: slider 0 to 100, steps of 5, default 100")
def _(t):
    t.app.open_settings("General")
    slider = t.app.control("Sound volume", kind="AXSlider")
    same("at first", round(float(slider.now())), 100)
    left, top, right, bottom = slider.area
    click((left + right) // 2, (top + bottom) // 2)
    wait("it is saved", lambda: t.app.settings().get("SoundVolume", 100) != 100)
    value = t.app.settings()["SoundVolume"]
    true(f"{value} is about the middle, in steps of 5", 35 <= value <= 65 and value % 5 == 0)


@check("the history settings", "Save capture history: on or off", "Auto-clear history: Never, 1 day")
def _(t):
    t.app.open_settings("History")
    t.app.press("Settings", kind="AXRadioButton")
    t.app.switch("Save capture history")
    saved(t, "SaveHistory", False)
    t.app.pick("Auto-clear history", "30 days")
    saved(t, "HistoryRetention", 3)
    t.app.calm()
    t.app.capture()
    t.app.take()
    t.file()
    time.sleep(1.2)
    same("rows of this capture", [row for row in t.app.history() if row["file_path"].startswith(str(CAPTURES)) and Path(row["file_path"]).exists()], [])


@check("another language", "A new language shows at once in all open windows")
def _(t):
    t.app.open_settings("General")
    t.app.control("Interface language", kind="AXPopUpButton").click()
    # A list with a search field, which has the keyboard.
    time.sleep(0.8)
    write("German")
    time.sleep(0.6)
    keys("enter")
    saved(t, "InterfaceLanguage", "de")
    wait("the page is German", lambda: "Animationen" in t.app.text())
    t.app.calm()
    t.app.restart()
    names = [row.name for row in t.app.open_tray()]
    true(f"the menu is German: {names}", "Einstellungen" in names and "Settings" not in names)
    keys("esc")


@check("everything bigger", "UI scale: 80, 90, 100, 110, 120, 130, 140%, default 100%")
def _(t):
    window = t.app.open_settings("General")
    high = lambda: t.app.control("Disable animations", kind="AXCheckBox").around
    before = window.size
    t.app.pick("UI scale", "120%")
    saved(t, "UiScale", 1.2)
    time.sleep(0.6)
    true(f"the window {before} is larger: {high()}", high()[2] - high()[0] > before[0])


@check("searching the settings", "Search box says \"Find a setting\"", "Enter opens the first result", "Nothing found shows \"No matching settings\"", "Esc empties the search box", "Finds other words for the same thing, like hotkey for shortcut or webcam for camera",
       "In the search box Up, Down, Enter and Escape work")
def _(t):
    t.app.open_settings("General")
    field = t.app.part("Find a setting")
    field.click()
    write("crosshair")
    time.sleep(0.5)
    keys("enter")
    t.app.window("Capture")
    t.app.part("Show crosshair guides", kind="AXCheckBox")
    t.app.part("Find a setting").click()
    keys("cmd+a")
    write("webcam")
    wait("camera is found", lambda: "Show camera in recordings" in t.app.text())
    keys("cmd+a")
    write("qqqqzz")
    wait("nothing is found", lambda: "No matching settings" in t.app.text())
    keys("esc")
    wait("the field is empty", lambda: not t.app.part("Find a setting").now())
    # The second of what is found, and not the first.
    write("preview")
    time.sleep(0.5)
    keys("down", "down", "enter")
    time.sleep(0.6)
    true("a page with previews", t.app.windows("Previews") or t.app.windows("Capture"))


@check("a shortcut is chosen, and works", "A clicked box shows \"Press keys...\"", "Esc leaves the box without a change")
def _(t):
    t.app.open_settings("Tools")
    find = lambda: next((part for part in t.app.parts("Tools") if ": Fullscreen capture, " in part.name), None)
    box = wait("the box for the keys of Fullscreen capture", find).into_view()
    box.click()
    wait("it asks for keys", lambda: "Press keys" in t.app.text())
    keys("esc")
    wait("it does not ask any more", lambda: "Press keys" not in t.app.text())
    find().into_view().click()
    time.sleep(0.4)
    keys("cmd+option+shift+5")
    wait("it is saved", lambda: (t.app.settings().get("FullscreenHotkeyModifiers"), t.app.settings().get("FullscreenHotkeyKey")) == (7, 0x35))
    t.app.calm()
    t.page.to_front()
    keys("cmd+option+shift+5")
    same("the size", t.picture().size, monitor())
    t.app.restart()
    keys("cmd+option+shift+5")
    same("the size after a restart", t.picture(count=2).size, monitor())


@check("a tool is turned off", "A switched-off drawing tool loses its default key")
def _(t):
    t.app.open_settings("Tools")
    before = t.app.control("Enable tool: Arrow", kind="AXCheckBox")
    same("at first", before.is_on, True)
    before.click()
    wait("it is saved", lambda: "arrow" not in (t.app.settings().get("EnabledTools") or ["arrow"]))
    t.app.calm()
    t.app.capture()
    true("Text is on the bar", t.app.find("Text"))
    same("Arrow is not", t.app.find("Arrow"), None)
    keys("a", "2")
    t.app.take()
    same("the area is captured without an arrow", place_of(t.picture()), FREE)


@check("reset puts everything back", "Reset asks three times")
def _(t):
    t.app.start({"ToastPosition": 2, "CaptureDelaySeconds": 5})
    t.app.open_settings("General")
    t.app.control("Reset settings", kind="AXButton").click()
    for title in ("Reset Settings", "Confirm Reset", "Final Confirmation"):
        wait(f"the question {title!r}", lambda: title in t.app.text().split("\n"))
        time.sleep(0.4)
        saved(t, "ToastPosition", 2)
        cancel = t.app.part("Cancel", kind="AXButton")
        # The page behind has a button with this word too.
        next(part for part in t.app.parts() if part.kind == "AXButton" and part.is_named("Reset") and abs(part.middle[1] - cancel.middle[1]) < 60 * scale()).click()
        time.sleep(0.8)
    wait("the usual again", lambda: (t.app.settings().get("ToastPosition", 0), t.app.settings().get("CaptureDelaySeconds", 0)) == (0, 0))


# What is broken

def with_file(t, content, is_set_up=True):
    t.app.stop()
    for old in DATA.glob("settings.json*"):
        old.unlink()
    (DATA / "settings.json").write_bytes(content)
    t.app.wanted = None
    t.app.launch(is_set_up=is_set_up)


@check("damaged settings", "Without a good copy, defaults are used", errors=True)
def _(t):
    good = json.dumps(USUAL).encode()
    for content in (b"", b"\0" * 400, b"{", b"[]", b"null", good[:len(good) // 2], b"\xff\xfe" + good):
        # With the defaults it is as new, so it begins with the setup.
        with_file(t, content, is_set_up=False)
        true(f"it runs with {content[:20]!r}", t.app.answers())
        t.app.stop()


@check("values that make no sense", errors=True)
def _(t):
    # What is of another kind makes the whole file one that cannot be read.
    for strange in ({"UiScale": "large"}, {"HotkeyKey": -5}, {"ToastButtons": 7}, {"EnabledTools": {}}, {"RecordingFps": 10 ** 12}):
        with_file(t, json.dumps(USUAL | strange).encode(), is_set_up=False)
        true(f"it runs with {strange}", t.app.answers())
        t.app.stop()
    # A number that is too small or too large is only put right.
    with_file(t, json.dumps(USUAL | {"UiScale": 50.0, "ToastPosition": 99, "RecordingFps": 10 ** 9, "SoundVolume": -7, "CaptureMaxLongEdge": -1}).encode())
    t.app.capture("capture")
    t.app.take()
    same("a capture", place_of(t.picture()), FREE)
    t.app.calm()
    t.app.open_settings("Previews")
    same("the position", t.app.control("Preview position", kind="AXPopUpButton").now(), "Right")


@check("damaged settings with a good copy", "A broken file is replaced by that copy", "The broken file is kept as settings.json.unused-date-time", errors=True)
def _(t):
    with_file(t, json.dumps(USUAL | {"SoundVolume": 35}).encode())
    t.app.open_settings("General")
    t.app.switch("Mute capture sounds")
    saved(t, "MuteSounds", False)
    t.app.restart()
    true("there is a copy", (DATA / "settings.json.bak").exists())
    t.app.stop()
    (DATA / "settings.json").write_bytes(b"{ broken")
    t.app.launch()
    t.app.open_settings("General")
    same("the volume", round(float(t.app.control("Sound volume", kind="AXSlider").now())), 35)
    # It is put aside when the next one is written.
    was = t.app.control("Mute capture sounds", kind="AXCheckBox").is_on
    t.app.switch("Mute capture sounds")
    saved(t, "MuteSounds", not was)
    aside = list(DATA.glob("settings.json.unused-*"))
    same("kept", [file.read_bytes() for file in aside], [b"{ broken"])


@check("the settings cannot be written", "A failed save shows \"... was not saved. Previous setting restored.\"", errors=True)
def _(t):
    t.app.open_settings("Capture")
    was = t.app.control("Show crosshair guides", kind="AXCheckBox").is_on
    file = DATA / "settings.json"
    DATA.chmod(0o500), file.chmod(0o400)
    try:
        t.app.switch("Show crosshair guides")
        wait("it says so", lambda: "was not saved" in t.app.text())
        same("the switch", t.app.control("Show crosshair guides", kind="AXCheckBox").is_on, was)
    finally:
        DATA.chmod(0o700), file.chmod(0o600)
    t.app.switch("Show crosshair guides")
    saved(t, "ShowCrosshairGuides", not was)


@check("a damaged history", errors=True, fresh=True)
def _(t):
    still_works(t)
    wait("a row", t.app.history)
    t.app.stop()
    for more in HISTORY.glob("history.db-*"):
        more.unlink()
    (HISTORY / "history.db").write_bytes(b"this is no database" * 300)
    t.app.launch()
    still_works(t)

    def has_it():
        try:
            return any("shot" in row["file_path"] for row in t.app.history())
        except sqlite3.DatabaseError:
            return False
    wait("the new capture is in a new history", has_it, 10)


@check("the history is locked by another program", errors=True, fresh=True)
def _(t):
    still_works(t)
    base = sqlite3.connect(HISTORY / "history.db", timeout=5, isolation_level=None)
    try:
        base.execute("begin exclusive")
        still_works(t)
        true("it answers", t.app.answers())
    finally:
        base.rollback()
        base.close()
    still_works(t)


@check("files that are no pictures", "A picture that can't be opened shows", errors=True)
def _(t):
    good = made("good.png").read_bytes()
    # The third one ends before anything of the picture.
    for name, content in (("empty.png", b""), ("text.png", b"hello"), ("start.png", good[:40])):
        file = WORK / name
        file.write_bytes(content)
        for word in ("open", "pin"):
            t.app.run(word, str(file))
            wait(f"a message for {word} {name}", t.app.messages)
            same(f"editors after {word} {name}", t.app.windows(EDITOR), [])
            true("the message goes away", t.app.calm())
    t.app.run("open", str(WORK / "not there.png"))
    wait("a message for a file that is not there", t.app.messages)
    true("the message goes away", t.app.calm())
    # Of one that was cut off later, what is there is shown.
    (WORK / "half.png").write_bytes(good[:len(good) // 2])
    t.app.run("open", str(WORK / "half.png"))
    t.app.window(EDITOR)


@check("odd pictures and names")
def _(t):
    long = "ü漢🙂 " + "n" * 180 + ".png"
    for name, size in (("one.png", (1, 1)), ("line.png", (1, 3000)), ("flat.png", (9000, 2)), ("large.png", (12000, 9000)), (long, (300, 200)), ("a'b\"c $x;&.png", (300, 200))):
        t.app.run("open", str(made(name, size)))
        t.app.window(EDITOR, seconds=20)
        true(f"the editor of {name[:20]} closes", t.app.calm())


@check("ten editors at once", "Several editors can be open at once")
def _(t):
    for n in range(10):
        t.app.run("open", str(made(f"many {n}.png", (300 + n * 10, 200))))
    wait("ten editors", lambda: len(t.app.windows(EDITOR)) == 10, 20)
    keys("option+shift+s")
    wait("the capture screen", t.app.overlay)
    keys("esc")
    t.app.no_overlay()
    for left in range(9, -1, -1):
        t.app.close(t.app.windows(EDITOR)[0])
        wait(f"{left} editors", lambda: len(t.app.windows(EDITOR)) == left)


@check("a capture while the settings and the menu are open")
def _(t):
    t.app.open_settings("General")
    # The settings are above the page there.
    move(8, monitor()[1] // 2)
    time.sleep(0.5)
    still_works(t, screen(FREE))
    t.app.open_tray()
    keys("esc")
    still_works(t)


@check("one minute of clicking and typing anything", errors=True)
def _(t):
    dice = random.Random(11)
    end = time.time() + 60
    w, h = monitor()
    presses = ("option+shift+s", "option+shift+c", "option+shift+t", "esc", "enter", "cmd+z", "a", "r", "tab", "down", "space")
    while time.time() < end:
        what = dice.random()
        if what < 0.35:
            keys(dice.choice(presses), pause=0.02)
        elif what < 0.6 and t.app.overlay():
            drag(*(dice.randrange(200, limit - 200) for limit in (w, h, w, h)), steps=4)
        elif what < 0.75 and t.app.windows():
            window = dice.choice(t.app.windows())
            # Not at the top, where the menu bar of macOS is.
            click(dice.randrange(window.area[0] + 1, window.area[2]), max(60, dice.randrange(window.area[1] + 1, window.area[3])))
        elif what < 0.8:
            t.app.run(dice.choice(("settings", "recent", "toolbar", "last", "fullscreen")), wait_for=False)
        time.sleep(0.05)
        true("it runs", t.app.is_running())
    let_go()
    keys("esc", "esc", "esc")
    # Dialogs of macOS may be open, so it starts new with the same files.
    true("it answers", t.app.answers())
    t.app.start()
    t.page.to_front()
    still_works(t)
