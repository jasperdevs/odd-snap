"""The window with the settings: every page, a good share of the switches and lists, its search, and the file they are kept in.

A switch or list is used with the mouse and the keys. Then settings.json has to have it, also after OddSnap was started again.
"""
from base import *

# As good as nothing, so that everything else has its default.
FEW = {name: USUAL[name] for name in ("HasCompletedSetup", "MuteSounds", "InterfaceLanguage", "ShowNewsAfterUpdate", "AutoCheckForUpdates", "SaveDirectory", "AutoUploadScreenshots",
                                      "StartWithWindows", "CreateStartMenuShortcut", "WriteDiagnosticLogs")}


def begin(t, values=None, text=None):
    """Starts it with only these settings in the file, or with a file that has this text."""
    t.app.stop()
    DATA.mkdir(parents=True, exist_ok=True)
    for old in DATA.glob("settings.json*"):
        old.unlink()
    (DATA / "settings.json").write_text(json.dumps(FEW | (values or {})) if text is None else text, encoding="utf-8")
    # The next check gets its own again.
    t.app.wanted = None
    t.app.launch()
    t.log_start = 0


def kept(key):
    """What the file has. It is written a moment after the change."""
    for _ in range(20):
        try:
            value = json.loads((DATA / "settings.json").read_text(encoding="utf-8-sig"))
            for part in key.split("."):
                value = value.get(part) if isinstance(value, dict) else None
            return value
        except (OSError, ValueError):
            time.sleep(0.05)
    raise Fail("settings.json cannot be read")


def becomes(key, wanted):
    try:
        wait(key, lambda: kept(key) == wanted and type(kept(key)) in (type(wanted), int, float), 4)
    except Fail:
        raise Fail(f"{key} is {kept(key)!r} in the file, not {wanted!r}") from None


def press_page(t, page):
    """In the list at the left. The title of the window and headings can have the same name."""
    found = lambda: min((part for part in t.app.parts(SETTINGS) if part.name == page and part.is_shown), key=lambda part: part.left, default=None)
    part = wait(f"the page {page} in the list", lambda: (lambda one: one if one and one.left < one.window.area[0] + 230 else None)(found()), 8)
    part.click()
    time.sleep(0.3)
    return part


def open_page(t, page):
    if not t.app.windows(SETTINGS):
        t.app.run("settings")
        t.app.window(SETTINGS, 15)
        time.sleep(0.8)
    press_page(t, page)
    time.sleep(0.5)


def touch(t):
    """Any change, so that the whole file is written."""
    open_page(t, "Capture")
    t.app.press("Fast capture", window=SETTINGS)
    becomes("FastCapture", True)


def next_choice(t, name):
    t.app.press(name, window=SETTINGS)
    time.sleep(0.4)
    keys("down", "enter")
    time.sleep(0.3)


# Page, name, key, what it is at first, and the line that says so.
SWITCHES = {
    "General": [("Disable animations", "DisableAnimations", False, "Disable animations: on or off, default off")],
    "Previews": [
        ("Auto-pin screenshot previews", "AutoPinPreviews", False, "Auto-pin screenshot previews: on or off, default off"),
        ("Fade out instead of sliding away", "ToastFadeOutEnabled", False, "Fade out instead of sliding away: on or off, default off"),
        ("Show startup notification", "ShowReadyNotification", False, "Show startup notification: on or off, default off"),
        ("Close preview after copying", "ClosePreviewAfterCopy", False, "Close preview after copying: on or off, default off"),
    ],
    "Capture": [
        ("Resize the area before capturing", "AdjustScreenshotArea", False, "Resize the area before capturing: on or off, default off"),
        ("Add a background to screenshots", "AddBackdrop", False, "Add a background to screenshots: on or off, default off"),
        ("Hide private info", "HidePrivateInfo", False, "Hide private info: on or off, default off"),
        ("Show pixel magnifier while selecting", "ShowCaptureMagnifier", True, "Show pixel magnifier while selecting: on or off, default on"),
        ("Show crosshair guides", "ShowCrosshairGuides", False, "Show crosshair guides: on or off, default off"),
        ("Outline and shadow on drawings", "AnnotationStrokeShadow", True, "Outline and shadow on drawings: on or off, default on"),
        ("Smooth freehand strokes", "SmoothFreehand", True, "Smooth freehand strokes: on or off, default on"),
        ("Show cursor in captures and recordings", "ShowCursor", False, "Show cursor in captures and recordings: on or off, default off"),
    ],
    "Capture, further down": [
        ("Open editor after capture", "OpenEditorAfterCapture", False, "Open editor after capture: on or off, default off"),
        ("Keep drawings changeable", "KeepDrawingsChangeable", True, "Keep drawings changeable: on or off, default on"),
        ("Show recent captures after capture", "ShowRecentCapturesAfterCapture", False, "Show recent captures after capture: on or off, default off"),
        ("Save screenshots to file", "SaveToFile", True, "Save screenshots to file: on or off, default on"),
        ("Create monthly subfolders", "SaveInMonthlyFolders", True, "Create monthly subfolders: on or off, default on"),
        ("Ask for file name every time", "AskForFileNameOnSave", False, "Ask for file name every time: on or off, default off"),
    ],
    "Recording": [
        ("Resize the area first", "AdjustRecordingArea", True, "Resize the area first: on or off, default on"),
        ("Show clicks", "ShowClicksInRecordings", False, "Show clicks: on or off, default off"),
    ],
}
LISTS = {
    "General": [("Tray icon left click", "TrayLeftClickAction", 1), ("UI scale", "UiScale", 1.1)],
    "Previews": [("Preview position", "ToastPosition", 1), ("Preview duration", "ToastDurationSeconds", 5)],
    "Capture": [
        ("Default capture tool", "DefaultCaptureMode", 22), ("Window detection", "WindowDetection", None), ("Center aspect ratio", "CenterSelectionAspectRatio", 1),
        ("Scrolling capture mode", "ScrollingCaptureMode", 1), ("Capture delay", "CaptureDelaySeconds", 3), ("Toolbar position", "CaptureDockSide", 1),
        ("Default format", "CaptureImageFormat", 1), ("Max image size", "CaptureMaxLongEdge", 2160),
    ],
    "Recording": [("Resolution", "RecordingQuality", 1), ("Countdown", "RecordingCountdownSeconds", 5)],
}

for _page, _rows in SWITCHES.items():
    @check(f"switches: {_page}", *(row[3] for row in _rows))
    def _(t, page=_page.split(",")[0], rows=_rows):
        begin(t)
        open_page(t, page)
        for name, key, at_first, _line in rows:
            same(f"{key} is not in the file yet", kept(key) in (None, at_first), True)
            t.app.press(name, window=SETTINGS)
            becomes(key, not at_first)
        t.app.restart()
        for name, key, at_first, _line in rows:
            same(f"{key} after another start", kept(key), not at_first)
        open_page(t, page)
        # Another click only takes it back when the switch shows what the file has.
        for name, key, at_first, _line in rows:
            t.app.press(name, window=SETTINGS)
            becomes(key, at_first)

for _page, _rows in LISTS.items():
    @check(f"lists: {_page}", *(["Every change is saved at once, no OK button"] if _page == "General" else []))
    def _(t, page=_page, rows=_rows):
        begin(t)
        open_page(t, page)
        for name, key, second in rows:
            if second is None:
                # The last one is chosen at first.
                t.app.press(name, window=SETTINGS)
                time.sleep(0.4)
                keys("up", "enter")
                second = 0
            else:
                next_choice(t, name)
            becomes(key, second)
            if key == "UiScale":
                # Everything has another size now.
                time.sleep(1)
        before = {key: kept(key) for _, key, _ in rows}
        t.app.restart()
        same("after another start", {key: kept(key) for key in before}, before)


@check("every page opens", "Page 1 is General", "Page 2 is Previews", "Page 3 is Tools", "Page 4 is Capture", "Page 5 is Recording", "Page 6 is OCR", "Page 7 is Stickers",
       "Opens on the General page", "Settings is one window named \"OddSnap Settings\", 800 x 640")
def _(t):
    begin(t)
    t.app.run("settings")
    window = t.app.window(SETTINGS, 15)
    time.sleep(1)
    w, h = t.app.window(SETTINGS).size
    true(f"about 800 by 640: {w} by {h}", abs(w - 800) <= 4 and abs(h - 640) <= 50)
    true("the page General", t.app.find("Tray icon left click", window=SETTINGS))
    tops = []
    for page, row in (("Previews", "Preview position"), ("Tools", "Toolbar"), ("Capture", "Default capture tool"), ("Recording", "Format"), ("OCR", "Default target language"),
                      ("Stickers", "Add drop shadow"), ("History", "History category"), ("Uploads", None), ("About", "Diagnostic logs"), ("General", "Tray icon left click")):
        part = press_page(t, page)
        tops.append((part.top, page))
        time.sleep(0.4)
        if row:
            wait(f"{row} on the page {page}", lambda: any(part.name == row for part in t.app.parts(SETTINGS)), 6)
    same("their order", [page for _, page in sorted(tops)], ["General", "Previews", "Tools", "Capture", "Recording", "OCR", "Stickers", "History", "Uploads", "About"])
    same("one window", [one.handle for one in t.app.windows(SETTINGS)], [window.handle])


@check("the search for a setting", "Nothing found shows \"No matching settings\"", "Enter opens the first result", "Esc empties the search box", "The box is emptied after opening a result")
def _(t):
    begin(t)
    open_page(t, "General")
    field = t.app.part("Search settings", "Find a setting", window=SETTINGS)
    field.click()
    write("zzqqxx")
    wait("it says so", lambda: "No matching settings" in t.app.text(SETTINGS), 5)
    keys("esc")
    wait("the box is empty", lambda: not (t.app.part("Search settings", "Find a setting", window=SETTINGS).text or ""), 4)
    t.app.part("Search settings", "Find a setting", window=SETTINGS).click()
    write("crosshair")
    time.sleep(0.8)
    keys("enter")
    found = t.app.part("Show crosshair guides", window=SETTINGS)
    wait("it is in view", lambda: t.app.find("Show crosshair guides", window=SETTINGS).is_in_view, 4)
    found.click()
    becomes("ShowCrosshairGuides", True)
    true("the box is empty", not (t.app.part("Search settings", "Find a setting", window=SETTINGS).text or ""))


@check("the pattern for file names", "File name pattern: text, default {year}-{month}-{day}-{hour}-{min}-{sec}-{rand}")
def _(t):
    begin(t)
    t.app.capture()
    t.take()
    name = t.file().stem
    true(f"the default name {name}", re.fullmatch(r"\d{4}-\d\d-\d\d-\d\d-\d\d-\d\d-[0-9a-f]{4}", name))
    open_page(t, "Capture")
    field = t.app.part("File name pattern", window=SETTINGS, kind="edit")
    field.click()
    keys("ctrl+a", "delete")
    write("mine-{w}")
    becomes("FileNameTemplate", "mine-{w}")
    t.app.window(SETTINGS).close()
    t.app.no_window(SETTINGS)
    t.app.capture()
    t.take()
    same("the name", t.file(count=2).stem, "mine-320")


@check("rows that are not for every choice", "JPG quality is hidden unless the format is JPG", "Look: \"Choose look\" button, hidden while backgrounds are off", "Words to hide is hidden while Hide private info is off",
       "The HDR setting is hidden")
def _(t):
    is_there = lambda *names: bool(t.app.find(*names, window=SETTINGS))
    begin(t)
    open_page(t, "Capture")
    same("at first", (is_there("JPG quality"), is_there("Choose look"), is_there("Words to hide"), is_there("Older HDR capture method")), (False,) * 4)
    next_choice(t, "Default format")
    wait("the quality is there", lambda: is_there("JPG quality"))
    t.app.press("Add a background to screenshots", window=SETTINGS)
    wait("the look is there", lambda: is_there("Choose look"))
    t.app.press("Hide private info", window=SETTINGS)
    wait("the words are there", lambda: is_there("Words to hide"))


@check("another language at once")
def _(t):
    begin(t, {"InterfaceLanguage": "de"})
    t.app.run("settings")
    t.app.window(SETTINGS, 15) if t.app.windows(SETTINGS) else wait("a window", lambda: [one for one in t.app.windows() if one.kind == "managed"], 15)
    time.sleep(1)
    words_there = t.app.text()
    true("German words", "Einstellung" in words_there or "Allgemein" in words_there)
    true("the English ones are gone", "Tray icon left click" not in words_there)


@check("exporting, resetting and importing", "Import needs at least one known setting name in the file")
def _(t):
    file, wrong = WORK / "exported.json", WORK / "wrong.json"
    file.unlink(missing_ok=True)
    wrong.write_text('{"nothing": 1}', encoding="utf-8")
    begin(t, {"ShowCrosshairGuides": True, "ImageUploadSettings": {"ImgBBApiKey": "secret-key-1"}})
    open_page(t, "General")
    t.app.press("Export settings", window=SETTINGS)
    dialog = file_dialog(t)
    keys("ctrl+a")
    answer_file(t, file, dialog)
    wait("the file", file.exists)
    text = file.read_text(encoding="utf-8-sig")
    same("the setting in it", json.loads(text)["ShowCrosshairGuides"], True)
    true("no key of the user is in it", "secret-key-1" not in text)
    t.app.press("Import settings", window=SETTINGS)
    answer_file(t, wrong)
    time.sleep(1)
    same("nothing changed", kept("ShowCrosshairGuides"), True)


# The file

@check("every good read makes a copy", "Every good read makes a copy named settings.json.bak")
def _(t):
    text = json.dumps(FEW | {"SoundVolume": 40})
    begin(t, text=text)
    same("the copy", (DATA / "settings.json.bak").read_text(encoding="utf-8"), text)


@check("a broken file", "A broken file is replaced by that copy", "The broken file is kept as settings.json.unused-date-time", "Without a good copy, defaults are used", errors=True)
def _(t):
    for copy_of_it, wanted in ((json.dumps(FEW | {"SoundVolume": 35}), 35), (None, 100)):
        t.app.stop()
        for old in DATA.glob("settings.json*"):
            old.unlink()
        (DATA / "settings.json").write_text('{"SoundVolume": 12, ', encoding="utf-8")
        if copy_of_it:
            (DATA / "settings.json.bak").write_text(copy_of_it, encoding="utf-8")
        t.app.wanted = None
        t.app.launch()
        for window in t.app.windows():
            if window.kind == "managed" and window.title != SETTINGS:
                window.close()
        touch(t)
        same("the volume", kept("SoundVolume"), wanted)
        same("broken files that were kept", len(list(DATA.glob("settings.json.unused-*"))), 1)


@check("values that are too low, too high or unknown", "UI scale is kept between 80 and 140%", "Preview time is kept between 0.75", "Fade time is kept between 0.25", "JPG quality is kept between 1 and 100",
       "Sound volume is kept between 0 and 100", "Max image size is 0 or between 128", "GIF FPS is kept between 5 and 30", "Video FPS is kept between 5 and 60", "Capture delay other than 3, 5 or 10",
       "Countdown other than 0, 5 or 10", "Unknown choices go back to the default")
def _(t):
    low = {"UiScale": 0.1, "ToastDurationSeconds": 0.1, "ToastFadeOutSeconds": 0.01, "JpegQuality": 0, "SoundVolume": -5, "CaptureMaxLongEdge": 50, "GifFps": 0, "RecordingFps": -2, "CaptureDelaySeconds": 4,
           "RecordingCountdownSeconds": 7, "TrayLeftClickAction": 99, "AfterCapture": 9, "CaptureImageFormat": 9, "ToastPosition": 44, "RecordingFormat": 9}
    begin(t, low)
    touch(t)
    same("too low or unknown", {name: kept(name) for name in low}, {
        "UiScale": 0.8, "ToastDurationSeconds": 0.75, "ToastFadeOutSeconds": 0.25, "JpegQuality": 1, "SoundVolume": 0, "CaptureMaxLongEdge": 128, "GifFps": 15, "RecordingFps": 60, "CaptureDelaySeconds": 0,
        "RecordingCountdownSeconds": 3, "TrayLeftClickAction": 0, "AfterCapture": 1, "CaptureImageFormat": 0, "ToastPosition": 0, "RecordingFormat": 1})
    high = {"UiScale": 5, "ToastDurationSeconds": 99, "ToastFadeOutSeconds": 99, "JpegQuality": 400, "SoundVolume": 400, "CaptureMaxLongEdge": 99999, "GifFps": 99, "RecordingFps": 500}
    begin(t, high)
    touch(t)
    same("too high", {name: kept(name) for name in high}, {
        "UiScale": 1.4, "ToastDurationSeconds": 30, "ToastFadeOutSeconds": 10, "JpegQuality": 100, "SoundVolume": 100, "CaptureMaxLongEdge": 16384, "GifFps": 30, "RecordingFps": 60})


@check("another program changes the file")
def _(t):
    begin(t, {"CaptureImageFormat": 0})
    file = DATA / "settings.json"
    file.write_text(json.dumps(json.loads(file.read_text(encoding="utf-8-sig")) | {"CaptureImageFormat": 1}), encoding="utf-8")
    t.app.capture()
    t.take()
    t.file("jpg")
    touch(t)
    same("the other change is still there", kept("CaptureImageFormat"), 1)


@check("diagnostic logs stop at once", "Diagnostic logs: on or off, default on, works at once")
def _(t):
    begin(t)
    open_page(t, "About")
    t.app.press("Diagnostic logs", window=SETTINGS)
    becomes("WriteDiagnosticLogs", False)
    t.app.window(SETTINGS).close()
    t.app.no_window(SETTINGS)
    before = len(t.app.log())
    t.app.capture()
    t.take()
    t.file()
    time.sleep(1)
    same("what was written", len(t.app.log()) - before, 0)
