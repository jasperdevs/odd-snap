"""The pages of the settings with everything on them, uploads to a server of this file on this Mac, languages, light and
dark, and frames and shapes of backgrounds. Many checks are those of Windows, see part_more_capture.py."""
import atexit
import ctypes
import socket
import ssl
import tempfile
import threading

from contextlib import contextmanager

from base import *

_before = len(CHECKS)
from part_more_capture import LikeWindows as like, borrow, resize  # noqa: E402
from part_more_drawing import close, first, flat, opened_here, second  # noqa: E402

# Those checks belong to the other parts.
del CHECKS[_before:]

import part_more_capture as shared  # noqa: E402


# Each page: a change, a restart, and it is still there

def value_of(t, key, usual=None):
    """`A.B` is B inside of A."""
    found = t.app.settings()
    for name in key.split("."):
        found = found.get(name) if isinstance(found, dict) else None
    return usual if found is None else found


def saved(t, key, wanted):
    def is_so():
        try:
            return value_of(t, key) == wanted
        except (OSError, ValueError):
            return False
    wait(f"{key} is {wanted!r} in the file", is_so, 5)


def shown_in(t, name):
    return str(t.app.control(name, kind="AXPopUpButton").now() or "")


def go_to(t, page):
    window = t.app.open_settings(page)
    if page == "History":
        t.app.press("Settings", kind="AXRadioButton")
        time.sleep(0.4)
    return window


SIZES = ["Any size", *(f"{size} MB" for size in (1, 5, 10, 25, 50, 100, 500))]
CUTS = ["Nothing", "0.5 seconds", "1 second", "2 seconds", "3 seconds", "5 seconds", "10 seconds"]
MODELS = ["BRIA RMBG", "BiRefNet Lite (High quality)", "ISNet General Use (Balanced)", "U2Netp (Fastest)"]
# Page: switches (name, setting, on at first, line), and lists (name, setting, choices, at first, chosen here, how it is saved, line).
# In the order of the page. A switch comes before the lists that need it.
TABLES = {
    "General": ([], [
        ("Sound pack", "SoundPack", ["Default", "Custom", "Soft", "Retro", "Shutter", "Chime", "Pop", "Click", "Arcade"], "Default", "Chime", 4, "Sound pack: Default, Custom, Soft"),
    ]),
    "Previews": ([("Fade out instead of sliding away", "ToastFadeOutEnabled", False, None)], [
        ("Fade-out duration", "ToastFadeOutSeconds", ["1 second", "2 seconds", "3 seconds", "5 seconds"], "1 second", "5 seconds", 5, "Fade-out duration: 1, 2, 3, 5 seconds"),
    ]),
    "Capture": ([
        ("Hide private info", "HidePrivateInfo", False, "Hide private info: on or off"), ("Find private info by itself", "FindPrivateInfo", False, "Find private info by itself: on or off"),
        ("Add a background to screenshots", "AddBackdrop", False, "Add a background to screenshots: on or off"),
        ("Outline and shadow on drawings", "AnnotationStrokeShadow", True, "Outline and shadow on drawings: on or off"),
        ("Show cursor in captures and recordings", "ShowCursor", False, "Show cursor in captures and recordings: on or off"),
        ("Show OddSnap in screenshots", "ShowOddSnapUiInScreenshots", True, "Show OddSnap in screenshots: on or off"),
        ("Show saved file in Finder", "RevealAfterCapture", False, "Show saved file in Explorer: on or off"),
        ("Show recent captures after capture", "ShowRecentCapturesAfterCapture", False, "Show recent captures after capture: on or off"),
    ], [
        ("Toolbar position", "CaptureDockSide", ["Top", "Bottom", "Left", "Right"], "Top", "Left", 2, "Toolbar position: Top, Bottom, Left, Right"),
        ("Default format", "CaptureImageFormat", ["PNG", "JPG", "BMP", "WebP"], "PNG", "JPG", 1, None),
        ("JPG quality", "JpegQuality", ["100 - Best", "90 - High", "85 - Balanced", "75 - Smaller", "60 - Tiny"], "85 - Balanced", "60 - Tiny", 60, "JPG quality: 100, 90, 85, 75, 60"),
        ("Max file size", "MaxScreenshotMegabytes", SIZES, "Any size", "10 MB", 10, "Max file size: any, 1, 5"),
    ]),
    "Recording": ([("Show keys", "ShowKeysInRecordings", False, None), ("Trim automatically", "TrimRecordings", False, None)], [
        ("Which keys to show", "RecordingKeys", ["Shortcuts only", "All keys"], "Shortcuts only", "All keys", 1, "Which keys: Shortcuts only, All keys"),
        ("Cut from the start", "TrimRecordingStartSeconds", CUTS, "1 second", "3 seconds", 3, "Amount to cut at the start"),
        ("Cut from the end", "TrimRecordingEndSeconds", CUTS, "1 second", "0.5 seconds", 0.5, "Amount to cut at the end"),
        ("Max recording size", "MaxRecordingMegabytes", SIZES, "Any size", "25 MB", 25, "Max recording size: any, 1, 5"),
    ]),
    "OCR": ([("Auto-copy OCR text", "OcrAutoCopyToClipboard", False, "Copy text right away: on or off")], [
        ("Translation engine", "TranslationModel", ["Local model", "Argos Translate", "Google Translate"], "Local model", "Google Translate", 1, "Translation engine: Local model, Argos"),
    ]),
    "Stickers": ([
        ("Add drop shadow", "StickerUploadSettings.AddShadow", False, "Add drop shadow: on or off"), ("Add white outline", "StickerUploadSettings.AddStroke", False, "Add white outline: on or off"),
    ], [
        ("Sticker CPU model", "StickerUploadSettings.LocalCpuEngine", MODELS, "U2Netp (Fastest)", "ISNet General Use (Balanced)", 4, "CPU model: BRIA RMBG"),
        ("Sticker provider", "StickerUploadSettings.Provider", ["None", "Remove.bg", "Photoroom", "Local model"], "Local model", "Photoroom", 2, "Sticker provider: None, Remove.bg"),
    ]),
    "History": ([
        ("Also delete the saved files", "HistoryRetentionRecyclesFiles", False, "Also delete the saved files: on or off"), ("Show image search bar", "ShowImageSearchBar", True, None),
        ("Show search diagnostics", "ShowImageSearchDiagnostics", False, "Show search diagnostics: on or off"),
    ], []),
    "Uploads": ([
        ("Auto-upload screenshots", "AutoUploadScreenshots", True, "Auto-upload screenshots: on or off"), ("Auto-upload GIFs", "AutoUploadGifs", False, "Auto-upload GIFs: on or off"),
        ("Auto-upload videos", "AutoUploadVideos", False, "Auto-upload videos: on or off"),
    ], []),
}


def forget(t, key):
    """Starts it with a file that says nothing about this, so that what it has by itself is seen."""
    t.app.quit()
    now = t.app.settings()
    now.pop(key, None)
    (DATA / "settings.json").write_text(json.dumps(now), encoding="utf-8")
    t.app.launch()


def everything_else_on(page):
    switches, lists = TABLES[page]

    @check(f"the rest of the page {page}", *(one[-1] for one in switches + lists if one[-1]))
    def _(t):
        if page == "Uploads":
            # Every check starts with this one turned off.
            forget(t, "AutoUploadScreenshots")
        go_to(t, page)
        for name, key, at_first, _ in switches:
            same(f"{name} at first", t.app.control(name, kind="AXCheckBox").is_on, at_first)
            t.app.switch(name)
            saved(t, key, not at_first)
        for name, key, choices, at_first, chosen, value, _ in lists:
            same(f"{name} at first", shown_in(t, name), at_first)
            t.app.control(name, kind="AXPopUpButton").click()
            rows = wait("the choices", t.app.rows)
            same(f"the choices of {name}", [row.name for row in rows], choices)
            t.app.choose(chosen, rows)
            saved(t, key, value)
        t.app.calm()
        t.app.restart()
        go_to(t, page)
        for name, key, at_first, _ in switches:
            same(f"{name} after a restart", t.app.control(name, kind="AXCheckBox").is_on, not at_first)
        for name, key, _, at_first, chosen, value, _ in reversed(lists):
            same(f"{name} after a restart", (shown_in(t, name), value_of(t, key)), (chosen, value))
            if name == "Sticker provider":
                # The model for the CPU is only there for the one of this Mac.
                t.app.pick(name, at_first)


for _page in TABLES:
    everything_else_on(_page)


HIDDEN_WHILE_OFF = (
    ("Previews", "Fade out instead of sliding away", ("Fade-out duration",), "Fade-out duration is hidden while fading is off"),
    ("Capture", "Hide private info", ("Find private info by itself", "Words to hide"), "Words to hide is hidden while Hide private info is off"),
    ("Capture", "Add a background to screenshots", ("Choose look",), "Look: \"Choose look\" button, hidden while"),
    ("Recording", "Show keys", ("Which keys to show",), "Which keys is hidden while Show keys is off"),
    ("Recording", "Trim automatically", ("Cut from the start", "Cut from the end"), "Amount to cut is hidden while trimming is off"),
)


@check("rows that belong to a switch", *(line for *_, line in HIDDEN_WHILE_OFF))
def _(t):
    t.app.open_settings("Previews")
    there_now = lambda names: [bool(t.app.find(name)) for name in names]
    for page, switch, names, _ in HIDDEN_WHILE_OFF:
        t.app.go_to(page)
        t.app.control(switch, kind="AXCheckBox")
        same(f"without {switch}", there_now(names), [False] * len(names))
        t.app.switch(switch)
        wait(f"with {switch}", lambda: all(there_now(names)), 4)
        t.app.switch(switch)
        wait(f"without {switch} again", lambda: not any(there_now(names)), 4)


@check("rows that belong to a choice", "JPG quality is hidden unless the format is JPG", "Audio section is hidden for GIF", "remove.bg API key shows only for Remove.bg", "Photoroom API key shows only for Photoroom",
       "Local model settings show only for Local model", "Run on is hidden on Mac")
def _(t):
    t.app.open_settings("Capture")
    for page, name, names, wanted in (
        ("Capture", "Default format", ("JPG quality",), {"PNG": [False], "JPG": [True], "WebP": [False]}),
        ("Recording", "Recording format", ("Record desktop audio",), {"MP4": [True], "GIF": [False], "MKV": [True]}),
        ("Stickers", "Sticker provider", ("remove.bg API key", "Photoroom API key", "Sticker CPU model"),
         {"Remove.bg": [True, False, False], "Photoroom": [False, True, False], "None": [False] * 3, "Local model": [False, False, True]}),
    ):
        t.app.go_to(page)
        for choice, is_there in wanted.items():
            t.app.pick(name, choice)
            wait(f"{names} with {choice}: {is_there}", lambda: [bool(t.app.find(one)) for one in names] == is_there, 4)
    true("the page can be read", "Add drop shadow" in t.app.text())
    same("what a Mac does not have", t.app.find("Run on", "Sticker execution mode"), None)


@check("GIFs have frames of their own", "GIF remembers its own FPS, default 15")
def _(t):
    t.app.open_settings("Recording")
    t.app.pick("Recording format", "GIF")
    same("at first", shown_in(t, "Recording FPS"), "15")
    t.app.pick("Recording FPS", "24")
    t.app.pick("Recording format", "MP4")
    video = shown_in(t, "Recording FPS")
    true(f"that of a video is another: {video}", video != "24")
    t.app.pick("Recording FPS", "60")
    t.app.calm()
    t.app.restart()
    t.app.open_settings("Recording")
    same("a video after a restart", shown_in(t, "Recording FPS"), "60")
    t.app.pick("Recording format", "GIF")
    same("a GIF after a restart", shown_in(t, "Recording FPS"), "24")


@check("the languages of a translation", "Default source language: default Auto detect", "Typing in a language list filters it", "Default target language: default is the interface language")
def _(t):
    t.app.open_settings("OCR")
    for name, key, at_first, typed, code in (("Default source language", "OcrDefaultTranslateFrom", "Auto-detect", "Japan", "ja"), ("Default target language", "OcrDefaultTranslateTo", "Interface language", "zzzz", None),
                                             ("Default target language", "OcrDefaultTranslateTo", "Interface language", "Dutch", "nl")):
        true(f"{name} at first: {shown_in(t, name)}", shown_in(t, name).startswith(at_first))
        t.app.control(name, kind="AXPopUpButton").click()
        time.sleep(0.8)
        write(typed)
        time.sleep(0.6)
        keys("enter")
        if code:
            saved(t, key, code)
        else:
            # Nothing is like that, so Enter chooses nothing.
            keys("esc")
            time.sleep(0.5)
            true("nothing was chosen", value_of(t, key, "auto") == "auto")
    t.app.calm()
    t.app.restart()
    t.app.open_settings("OCR")
    same("after a restart", [shown_in(t, name) for name in ("Default source language", "Default target language")], ["Japanese", "Dutch"])


@check("the words to hide", "Turning it on with no words puts the cursor in the words box", "Words to hide: comma list", "Scrambled: Words to hide", "Scrambled values start with dpapi:v1:")
def _(t):
    t.app.open_settings("Capture")
    t.app.switch("Hide private info")
    time.sleep(0.5)
    # Without a click: the keyboard is there by itself.
    write("Example Person, *@example.test")
    keys("tab")
    wait("they are in the file", lambda: value_of(t, "PrivateInfoKeywords"), 4)
    raw = (DATA / "settings.json").read_text(encoding="utf-8")
    true("they cannot be read in the file", "Example Person" not in raw and "example.test" not in raw)
    true(f"scrambled: {value_of(t, 'PrivateInfoKeywords')!r}"[:80], value_of(t, "PrivateInfoKeywords").startswith("dpapi:v1:"))
    t.app.calm()
    t.app.restart()
    t.app.open_settings("Capture")
    same("after a restart", str(t.app.control("Words to hide", kind="AXTextField").now()), "Example Person, *@example.test")


@check("a key of a service is a secret", "Google Translate API key: hidden box", "Scrambled: Google Translate key", "On Mac and Linux they are scrambled with a key in secrets.key", "Only the user can read secrets.key",
       "Old plain-text keys are read and scrambled at the next save", settings={"StickerUploadSettings": {"Provider": 1, "RemoveBgApiKey": "an-old-plain-one"}})
def _(t):
    t.app.open_settings("OCR")
    field = t.app.control("Google Translate API key", kind="AXTextField")
    field.click()
    write("made-up-key-123")
    keys("tab")
    wait("it is in the file", lambda: str(value_of(t, "GoogleTranslateApiKey", "")).startswith("dpapi:v1:"), 5)
    raw = (DATA / "settings.json").read_text(encoding="utf-8")
    true("nothing can be read in the file", "made-up-key-123" not in raw and "an-old-plain-one" not in raw)
    true("the old one is scrambled now", value_of(t, "StickerUploadSettings.RemoveBgApiKey").startswith("dpapi:v1:"))
    true("a screen reader does not get it", "made-up-key-123" not in "\n".join(f"{part.name} {part.value}" for part in t.app.parts()))
    same("who can read secrets.key", oct((DATA / "secrets.key").stat().st_mode & 0o777), oct(0o600))
    true("not in the log", "made-up-key-123" not in t.app.log())


@check("settings are exported and imported", "Export settings saves a file", "A successful export shows \"Settings exported\"", "Export leaves out all keys, tokens and passwords", "Export leaves out the private words list",
       "Import settings opens a JSON file", "Import works right away, no restart", "Import keeps your current keys and passwords", "Import refuses a file that is not a settings file", "Import refuses files over 2 MB",
       settings={"GoogleTranslateApiKey": "made-up-key-123", "PrivateInfoKeywords": "Example Person", "ToastPosition": 2}, errors=True)
def _(t):
    file = WORK / "exported.json"
    file.unlink(missing_ok=True)
    t.app.open_settings("General")
    t.app.control("Export settings", kind="AXButton").click()
    shared.the_panel()
    copy()
    keys("cmd+a", "cmd+c")
    true(f"the suggested name: {copied_text()!r}", (copied_text() or "").startswith("oddsnap-settings"))
    keys("esc")
    shared.no_panel()
    true("nothing was written", not file.exists())
    t.app.control("Export settings", kind="AXButton").click()
    shared.save_as(file)
    text = t.app.message("Settings exported")
    true(f"it says where: {text!r}", "exported.json" in text)
    out = file.read_text(encoding="utf-8-sig")
    same("a setting is in it", json.loads(out).get("ToastPosition"), 2)
    true("no secrets in it", "made-up-key-123" not in out and "Example Person" not in out and "dpapi:" not in out)

    def give(content):
        t.app.calm()
        true("the page", t.app.open_settings("General"))
        (WORK / "given.json").write_text(content, encoding="utf-8")
        t.app.control("Import settings", kind="AXButton").click()
        shared.file_window(t, WORK / "given.json")

    for what, content in (("no settings", json.dumps({"Fish": 1})), ("no JSON", "This is a letter."), ("too large", json.dumps({"ToastPosition": 1, "Fish": "x" * 2_200_000}))):
        give(content)
        t.app.message("Import failed")
        same(f"{what} changes nothing", value_of(t, "ToastPosition"), 2)
    give(json.dumps(json.loads(out) | {"ToastPosition": 3, "CaptureImageFormat": 2}))
    t.app.message("Settings imported")
    saved(t, "ToastPosition", 3)
    true("the key is still there", str(value_of(t, "GoogleTranslateApiKey", "")).startswith(("dpapi:v1:", "made-up")))
    t.app.calm()
    t.page.to_front()
    t.app.capture()
    t.app.take()
    same("the next capture is a BMP already", t.file().suffix, ".bmp")


@check("a tool moves to the More menu and back", "Right-click on a row opens the same menu", "Row menu: Move to More menu, or Pin to toolbar", "Row menu: Move up and Move down, off at the ends", "Reset toolbar layout brings back default order",
       "Reset toolbar layout does not touch shortcuts or switches")
def _(t):
    t.app.open_settings("Tools")

    def menu_of(name):
        part = t.app.control(f"Enable tool: {name}", kind="AXCheckBox")
        # Beside the switch, on the row itself.
        left, _, right, _ = part.around
        click(right - (right - left) // 3, part.middle[1], "right")
        return wait(f"the menu of {name}", t.app.rows)

    def on_the_bar(name):
        t.app.calm()
        t.page.to_front()
        t.app.capture()
        found = bool(t.app.find(name))
        t.app.press("More tools")
        in_menu = bool(t.app.find(name)) and not found
        keys("esc", "esc")
        t.app.no_overlay()
        return found, in_menu

    rows = menu_of("Arrow")
    true(f"the rows: {[row.name for row in rows]}", {"Move up", "Move down", "Move to More menu"} <= {row.name for row in rows})
    t.app.choose("Move to More menu", rows)
    wait("it is saved", lambda: "arrow" not in (value_of(t, "ToolbarPinnedToolIds") or ["arrow"]))
    same("on the bar, in the menu", on_the_bar("Arrow"), (False, True))
    t.app.restart()
    same("after a restart", on_the_bar("Arrow"), (False, True))
    t.app.open_settings("Tools")
    rows = menu_of("Arrow")
    true("it can go back", any(row.name == "Pin to toolbar" for row in rows))
    keys("esc")
    t.app.control("Enable tool: Blur", kind="AXCheckBox").click()
    wait("Blur is off", lambda: "blur" not in (value_of(t, "EnabledTools") or ["blur"]))
    t.app.control("Reset toolbar layout", kind="AXButton").click()
    wait("the usual order", lambda: "arrow" in (value_of(t, "ToolbarPinnedToolIds") or ["arrow"]))
    true("Blur is still off", "blur" not in value_of(t, "EnabledTools"))
    same("on the bar again", on_the_bar("Arrow"), (True, False))


@check("the last tool that captures stays", "Turning off the last capture tool is refused", settings={"EnabledTools": ["rect", "arrow"]})
def _(t):
    t.app.open_settings("Tools")
    part = t.app.control("Enable tool: Rectangle select", kind="AXCheckBox")
    same("at first", part.is_on, True)
    part.click()
    wait("it says why not", lambda: "Keep at least one capture tool enabled." in t.app.text(), 5)
    same("it stays on", t.app.control("Enable tool: Rectangle select", kind="AXCheckBox").is_on, True)
    true("in the file too", "rect" in value_of(t, "EnabledTools"))


@check("the log can be turned off", "Diagnostic logs: on or off", "On by default; off writes nothing and makes no folder")
def _(t):
    forget(t, "WriteDiagnosticLogs")
    size = lambda: sum(file.stat().st_size for file in DATA.glob("logs/*")) if (DATA / "logs").exists() else 0
    t.app.open_settings("About")
    true("something is written at first", size() > 0)
    t.app.switch("Diagnostic logs")
    saved(t, "WriteDiagnosticLogs", False)
    t.app.calm()
    time.sleep(0.5)
    before = size()
    t.app.capture()
    t.app.take()
    t.file()
    time.sleep(0.8)
    same("nothing more after that", size(), before)
    t.app.quit()
    shutil.rmtree(DATA / "logs", ignore_errors=True)
    t.app.launch()
    time.sleep(1.5)
    true("and no folder after a start", not (DATA / "logs").exists())


@check("the tools for AI", "AI tools are in a closed section", "AI tool: None, ChatGPT, Claude, Gemini, Google Lens", "Test AI redirect is hidden while the tool is None", "Synced with Images uploads: on or off", "Lens upload service can't be changed while synced")
def _(t):
    t.app.open_settings("Uploads")
    true("the section is closed", t.app.find("Capture straight into an AI tool with a shortcut") and not t.app.find("AI tool", kind="AXPopUpButton"))
    t.app.control("Capture straight into an AI tool with a shortcut").click()
    same("the tool at first", shown_in(t, "AI tool"), "Google Lens")
    same("synced at first", t.app.control("Synced with Images uploads", kind="AXCheckBox").is_on, False)
    true("the service can be chosen", t.app.control("Lens upload service", kind="AXPopUpButton").is_enabled)
    t.app.switch("Synced with Images uploads")
    saved(t, "ImageUploadSettings.AiChatUploadDestinationSynced", True)
    true("now it can't", not t.app.control("Lens upload service", kind="AXPopUpButton").is_enabled)
    t.app.control("AI tool", kind="AXPopUpButton").click()
    rows = wait("the tools", t.app.rows)
    same("the tools", [row.name for row in rows], ["None", "ChatGPT", "Claude", "Gemini", "Google Lens"])
    t.app.choose("Claude", rows)
    saved(t, "ImageUploadSettings.AiChatProvider", 1)
    wait("only Google Lens needs a service", lambda: not t.app.find("Synced with Images uploads", "Lens upload service"))
    true("there is a test", t.app.find("Test AI redirect"))
    t.app.pick("AI tool", "None")
    saved(t, "ImageUploadSettings.AiChatProvider", -1)
    wait("no test any more", lambda: not t.app.find("Test AI redirect"))


# Languages, light and dark

def words_of(code):
    return json.loads((HERE.parents[2] / f"src/OddSnap/Localization/{code}.json").read_text(encoding="utf-8-sig"))


@check("a window from right to left", "Arabic and Hebrew turn the whole window around (Services/LocalizationService.cs", "Arabic (ar), right to left", "Hebrew (he), right to left")
def _(t):
    for code in ("ar", "he"):
        t.app.start({"InterfaceLanguage": code})
        words = words_of(code)
        name = words["Disable animations"]
        true("it is translated", name != "Disable animations")
        t.app.run("settings")
        switch = t.app.part(name, kind="AXCheckBox", seconds=12)
        label = t.app.part(name, kind="AXStaticText")
        true(f"{code}: the switch is left of its name: {switch.area}, {label.area}", switch.area[2] <= label.area[0])
        switch.into_view().click()
        saved(t, "DisableAnimations", False)
        t.app.calm()


@contextmanager
def look_of_macos(dark):
    """As the switch in the settings of macOS does it, and back again. Writing AppleInterfaceStyle is not enough: Apple's own
    controls and the menu bar stay as they were."""
    macos = ctypes.CDLL("/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight")
    is_dark, set_dark = macos.SLSGetAppearanceThemeLegacy, macos.SLSSetAppearanceThemeLegacy
    is_dark.restype, is_dark.argtypes, set_dark.restype, set_dark.argtypes = ctypes.c_bool, [], None, [ctypes.c_bool]
    read = lambda: subprocess.run(["defaults", "read", "-g", "AppleInterfaceStyle"], capture_output=True, text=True).stdout.strip() == "Dark"

    def to(wanted):
        set_dark(wanted)
        wait(f"{NOT_OURS}macOS is dark: {wanted}", lambda: is_dark() == read() == wanted, 6)
        time.sleep(0.5)

    before = is_dark()
    try:
        to(dark)
        yield
    finally:
        to(before)


@check("light and dark", "Follows light and dark of the system (OddSnap.Desktop/Presentation/Theme.cs", "Mac: light and dark follow macOS", "Follows a change of light, dark or accent while running")
def _(t):
    def bar(e):
        # The bar at the bottom, beside its buttons.
        x, y, w, h = e.client
        return float(numpy.median(pixels(screen((x + 4, y + h - 12, x + w - 4, y + h - 4)))))

    with look_of_macos(False):
        t.app.start(first.DEFAULTS)
        e = opened_here(like(t))
        light = bar(e)
        true(f"light: {light}", light > 180)
        with look_of_macos(True):
            wait("the open editor is dark", lambda: bar(e) < 90, 6)
        wait("and light again", lambda: abs(bar(e) - light) < 8, 6)
        e.close()
        with look_of_macos(True):
            t.app.start({})
            window = t.app.open_settings("General")
            left, top, right, bottom = window.area
            seen = float(numpy.median(pixels(screen((right - 200, top + 60, right - 10, bottom - 20)))))
            true(f"the settings are dark after a start: {seen}", seen < 90)
            t.app.calm()


# Uploads

_context = None


def certificate():
    """Macs trust it until this program ends. Only on a machine that is thrown away afterwards."""
    global _context
    if _context:
        return _context
    if not os.environ.get("CI"):
        raise Fail("a certificate is only trusted on a machine of GitHub")
    key, file = WORK / "server.key", WORK / "server.crt"
    made_it = subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-subj", "/CN=localhost", "-addext", "subjectAltName=DNS:localhost",
                              "-addext", "extendedKeyUsage=serverAuth", "-keyout", str(key), "-out", str(file)], capture_output=True, text=True)
    true(f"a certificate: {made_it.stderr[-300:]}", file.exists() and key.exists())
    security = lambda *what: subprocess.run(["sudo", "-n", "security", *what], capture_output=True, text=True, timeout=60)
    atexit.register(lambda: (security("remove-trusted-cert", "-d", str(file)), security("delete-certificate", "-c", "localhost", "/Library/Keychains/System.keychain")))
    trusted = security("add-trusted-cert", "-d", "-r", "trustRoot", "-k", "/Library/Keychains/System.keychain", str(file))
    same(f"macOS trusts it: {trusted.stderr[-300:]}", trusted.returncode, 0)
    _context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    _context.load_cert_chain(file, key)
    return _context


def link_of(t, file, seconds=15):
    row = lambda: uploads.row_of(t, file)
    try:
        found = wait("history knows the link", lambda: row() and (row()["upload_url"] or row()["upload_error"]), seconds)
    except Fail as why:
        server = uploads.web_now()
        raise Fail(f"{why}; asked: {[(one.method, one.path) for one in server.asked] if server else None}; {t.new_log()[-600:]}") from None
    true(f"it went well: {found}", str(found).startswith(("https:", "ftp:")))
    return found


def row_of(t, file):
    # macOS says the same folder in two ways: /private/var and /var.
    return next((row for row in t.app.history() if os.path.realpath(row["file_path"]).lower() == os.path.realpath(str(file)).lower()), None)


def open_uploads(t):
    window = t.app.open_settings("Uploads")
    resize(window.handle, 60, 40, min(1200, monitor()[0] - 80), monitor()[1] - 100)
    return t.app.window("Uploads")


def service(t, number):
    name = next(name for one, name, *_ in uploads.SERVICES if one == number)
    if value_of(t, "ImageUploadDestination", 0) != number:
        t.app.control("Upload service", kind="AXPopUpButton").click()
        wait("the services", t.app.rows)
        # The list is longer than the screen, so it is found by typing.
        write(name)
        time.sleep(0.4)
        keys("enter")
        saved(t, "ImageUploadDestination", number)
        time.sleep(0.4)


def fill_in(t, name, text):
    t.app.control(name, kind="AXTextField").click()
    keys("cmd+a", "delete")
    write(text)
    keys("tab")
    time.sleep(0.7)


class Files:
    """`os` for the checks of uploads: what Windows calls the time of making is another one here."""

    environ = {**os.environ, "TEMP": tempfile.gettempdir()}
    path = SimpleNamespace(**{name: getattr(os.path, name) for name in ("exists", "join", "basename", "dirname")}, getctime=lambda file: os.stat(file).st_birthtime)

    def __getattr__(self, name):
        return getattr(os, name)


class Hole:
    """A file with nothing in it, as `win32file` makes them."""

    def __init__(self, path):
        self.file = open(path, "wb")

    def Close(self):
        self.file.close()


HOLES = SimpleNamespace(
    GENERIC_WRITE=0, CREATE_ALWAYS=0, FILE_BEGIN=0, CreateFile=lambda path, *_: Hole(path), DeviceIoControl=lambda *_: None,
    SetFilePointer=lambda one, at, _: one.file.seek(at), SetEndOfFile=lambda one: one.file.truncate(),
)
KIND = {"button": "AXButton", "combo box": "AXPopUpButton", None: None}
uploads = borrow("uploads", [
    "a capture goes to the own server", "answers of other shapes", "headers that would break the request", "addresses without https are refused", "what a server says is wrong", "the own words of a server",
    "a server that is not there", "nothing is chosen", "a host that is not set up", "a capture that is deleted while it uploads",
    "a large file asks first", "S3 and those like it", "Immich", "Azure Blob", "FTP", "files over the limit", "uploading from history",
    "an upload from history that fails", "no host for an upload from history", "the test", "a test without an answer", "the window is closed during a test", "a port that is no number",
], certificate=certificate, link_of=link_of, row_of=row_of, open_uploads=open_uploads, service=service, page_tab=lambda t, name: t.app.go_to(name), fill_in=fill_in, os=Files(), win32file=HOLES,
    into_view=lambda t, name, kind=None: shared.PartLike(t.app.control(name, kind=KIND[kind])), test_upload=lambda t: t.app.control("Test upload", kind="AXButton").click())


def listen_for_ftp(self, tls=True):
    self.tls, self.files, self.folders, self.said, self.open = tls, {}, {"/"}, [], []
    self.context = certificate()
    for family in (socket.AF_INET, socket.AF_INET6):
        listening = socket.socket(family)
        listening.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        if family == socket.AF_INET6:
            listening.setsockopt(socket.IPPROTO_IPV6, socket.IPV6_V6ONLY, 1)
        # macOS gives such a low port to everybody, but only for all addresses at once.
        listening.bind(("", 21))
        listening.listen()
        self.open.append(listening)
        threading.Thread(target=self.wait_for, args=(listening,), daemon=True).start()


uploads.Ftp.__init__ = listen_for_ftp


# Backgrounds of the editor

borrow("editor2", [
    "a background and drawings", "frames", "shape and placement", "space, corners and shadow",
])


@check("an own picture as background", "Background: Choose a picture (png, jpg, jpeg, bmp, webp), fills the space", "Cancelling that file window keeps the old background",
       "A picture that is gone is replaced by the first blend", settings=first.DEFAULTS)
def _(t):
    u = like(t)
    look = second.LOOK
    e = opened_here(u, look=look)
    file = second.stored(flat(300, 300, first.GREEN), "back.png")
    sunset = second.look_of(e, "Sunset")
    second.choose_look(e, "White")

    def choose():
        e.press("Background")
        u.app.window("Background")
        u.app.press("Choose a picture...", kind="button")

    def apply():
        u.app.press("Apply", kind="button")
        u.app.no_window("Background")
        time.sleep(0.4)
        return second.whole(e)

    choose()
    shared.the_panel()
    keys("esc")
    shared.no_panel()
    same("still white", tuple(apply()[5, 5]), (255, 255, 255))
    choose()
    second.file_window(t, file)
    found = apply()
    true("the picture is all around", (abs(found[:40] - first.GREEN) <= 2).all() and (abs(found[:, :40] - first.GREEN) <= 2).all())
    e.close()
    file.unlink()
    e = opened_here(u, look=look | {"Background": "image", "ImagePath": str(file)})
    second.choose_look(e)
    found = second.whole(e)
    same("size", found.shape, sunset.shape)
    true("the first blend instead", (abs(found[:40] - sunset[:40]) <= 6).mean() > 0.99)
