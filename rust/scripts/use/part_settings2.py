"""More of the settings: services for uploads, the file with the settings, export and import, languages, light and dark, sizes."""
import sys
import threading
import winreg

import base
from base import *

_before, _known = len(CHECKS), set(sys.modules)
from part_settings import *
from part_uploads import web

# Those belong to the other files, which are read once more for their own when all files are counted.
del CHECKS[_before:]
for _name in set(sys.modules) - _known:
    if _name.startswith("part_"):
        del sys.modules[_name]

TEXTS = HERE.parents[2] / "src/OddSnap/Localization"
PAGE_NAMES = ["General", "Previews", "Tools", "Capture", "Recording", "OCR", "Stickers", "History", "Uploads", "About"]


def touch(t):
    """Changes one small thing, so that the whole file is written."""
    pane = Pane(t, "Previews")
    part = pane.see("Close preview after copying", SWITCH)
    on = part.has("on")
    part.click()
    is_saved(t, "ClosePreviewAfterCopy", not on)
    return pane


def has_all(t, wanted):
    wrong = {key: (found, value) for key, value in wanted.items() if not equal(found := saved(t, key), value)}
    if wrong:
        raise Fail("in settings.json: " + "; ".join(f"{key} is {found!r}, not {value!r}" for key, (found, value) in wrong.items()))


def usual_folder(t):
    return beside(t.app).parent / "Screenshots" if data() == beside(t.app) else Path.home() / "Pictures" / "OddSnap"


# Services for uploads

# Name, number, the fields: name for a screen reader, name in the file, what is there at first, whether it is secret.
SERVICES = [
    ("None", 0, []), ("Recommended: free, no setup", 21, []), ("Litterbox (temp)", 4, []), ("tmpfiles.org (temp)", 22, []), ("Uguu (temp)", 7, []), ("Gofile (free)", 23, []), ("Catbox (free)", 3, []), ("file.io (temp)", 6, []),
    ("Imgur", 1, [("Imgur client ID", "ImgurClientId", "", True), ("Imgur access token", "ImgurAccessToken", "", True)]),
    ("ImgBB (API key)", 2, [("ImgBB API key", "ImgBBApiKey", "", True)]),
    ("imgpile (API token)", 24, [("imgpile API token", "ImgPileApiToken", "", True)]),
    ("Gyazo (API token)", 5, [("Gyazo access token", "GyazoAccessToken", "", True)]),
    ("Dropbox", 9, [("Dropbox access token", "DropboxAccessToken", "", True), ("Dropbox path prefix", "DropboxPathPrefix", "OddSnap", False)]),
    ("Google Drive", 10, [("Google Drive access token", "GoogleDriveAccessToken", "", True), ("Google Drive folder ID", "GoogleDriveFolderId", "", False)]),
    ("OneDrive", 11, [("OneDrive access token", "OneDriveAccessToken", "", True), ("OneDrive folder", "OneDriveFolder", "OddSnap", False)]),
    ("Azure Blob", 12, [("Azure Blob SAS URL", "AzureBlobSasUrl", "", True)]),
    ("GitHub", 13, [("GitHub token", "GitHubToken", "", True), ("GitHub repository", "GitHubRepo", "", False), ("GitHub branch", "GitHubBranch", "main", False)]),
    ("Immich", 14, [("Immich base URL", "ImmichBaseUrl", "", False), ("Immich API key", "ImmichApiKey", "", True)]),
    ("FTP", 15, [("FTP URL", "FtpUrl", "", False), ("FTP username", "FtpUsername", "", False), ("FTP password", "FtpPassword", "", True), ("FTP public URL base", "FtpPublicUrl", "", False)]),
    ("SFTP", 16, [("SFTP host", "SftpHost", "", False), ("SFTP port", "SftpPort", "22", False), ("SFTP username", "SftpUsername", "", False), ("SFTP password", "SftpPassword", "", True), ("SFTP remote path", "SftpRemotePath", "/", False),
                  ("SFTP public URL base", "SftpPublicUrl", "", False), ("SFTP host key fingerprint", "SftpHostKeyFingerprint", "", False)]),
    ("WebDAV", 17, [("WebDAV URL", "WebDavUrl", "", False), ("WebDAV username", "WebDavUsername", "", False), ("WebDAV password", "WebDavPassword", "", True), ("WebDAV public URL base", "WebDavPublicUrl", "", False)]),
    ("S3 / R2 / B2", 18, [("S3 endpoint URL", "S3Endpoint", "", False), ("S3 bucket", "S3Bucket", "", False), ("S3 region", "S3Region", "auto", False), ("S3 access key", "S3AccessKey", "", True), ("S3 secret key", "S3SecretKey", "", True),
                          ("S3 public URL", "S3PublicUrl", "", False)]),
    ("Custom HTTP", 19, [("Custom upload URL", "CustomUploadUrl", "", False), ("Custom file form field", "CustomFileFormName", "file", False), ("Custom response URL JSON path", "CustomResponseUrlPath", "url", False),
                         ("Custom upload headers", "CustomHeaders", "", True)]),
]
FIELDS = {field[0] for _, _, fields in SERVICES for field in fields}
SAID = {
    "Catbox (free)": ["No setup required."], "Litterbox (temp)": ["No setup required", "72h"], "file.io (temp)": ["No setup required", "1 download then deleted"], "Uguu (temp)": ["No setup required", "48h"],
    "tmpfiles.org (temp)": ["No setup required"], "Gofile (free)": ["No setup required"],
}


@mine("the services for uploads and their fields", "Services in order: None, Recommended: free, no setup", "Then: Dropbox, Google Drive, OneDrive", "Only the chosen service's fields are shown",
      "Imgur: Client ID and access token", "ImgBB: API key", "imgpile: API token", "Catbox: no setup (UI/SettingsWindow.xaml:4375", "Litterbox: no setup, says files expire after 72 hours", "Gyazo: access token (", "file.io: no setup, says files go after 1 download", "Uguu: no setup, says files expire after 48 hours", "tmpfiles.org: no setup (UI/SettingsWindow.xaml:4459", "Gofile: no setup (UI/SettingsWindow.xaml:4474",
      "S3 / R2 / B2: endpoint", "Dropbox: access token and folder", "Google Drive: access token and optional", "OneDrive: access token and folder", "Azure Blob: container SAS address", "GitHub: token, repo, branch",
      "Immich: server address and API key", "FTP: address, user name", "SFTP: host, port", "WebDAV: address, user name", "Custom HTTP: upload address", "Custom HTTP: name of the file field", "Custom HTTP: where the link is",
      "Custom HTTP: extra headers", "Scrambled values start with dpapi:v1:", "Scrambled: Imgur client ID and token", "Scrambled: Dropbox, Google Drive", "Scrambled: FTP, SFTP and WebDAV", "Scrambled: S3 access key",
      "Scrambled: custom HTTP headers", "Keys and passwords are scrambled in the file with the Windows account")
def _(t):
    begin(t)
    pane = Pane(t, "Uploads")
    typed = {}
    for n, (label, number, fields) in enumerate(SERVICES):
        box = pane.see("Upload service", LIST)
        if n == 0:
            pane.shows(box, "None")
        else:
            box.click()
            time.sleep(0.35)
            # Each is one below the one before, so this proves the order.
            keys("down", "enter", pause=0.05)
            is_saved(t, "ImageUploadDestination", number)
            time.sleep(0.4)
            pane.shows(pane.see("Upload service", LIST), label)
        found = {part.name for part in pane.all if part.name in FIELDS and EDIT(part)}
        same(f"the fields of {label}", sorted(found), sorted(field[0] for field in fields))
        words = "\n".join(part.name for part in pane.all)
        for word in SAID.get(label, []):
            true(f"{label} says {word!r}", word in words)
        for name, key, first, is_secret in fields:
            part = pane.visible(name, EDIT) or pane.see(name, EDIT)
            if not is_secret:
                same(f"{name} at first", part.value or "", first)
            text = "2222" if key == "SftpPort" else f"{key} é/1"
            part.click()
            keys("ctrl+a", pause=0.03)
            write(text, 0.004)
            typed[key] = (2222 if key == "SftpPort" else text, is_secret)
            # On Linux the port only tells its number when the keyboard leaves it. What is saved is compared below.
            if not is_secret and key != "SftpPort":
                has = lambda: next((one for one in pane.read() if one.name == name and EDIT(one)), None)
                if not wait_or_not(lambda: (has() or part).value == text, 3):
                    raise Fail(f"{name} is {has()!r} with {(has() or part).value!r}, clicked at {part.area}; the keyboard is in {[one for one in pane.all if one.has('keyboard')]}")
        time.sleep(0.6 if fields else 0)
    pane.close()

    def compare():
        file = (data() / "settings.json").read_text(encoding="utf-8")
        for key, (text, is_secret) in typed.items():
            kept = saved(t, f"ImageUploadSettings.{key}")
            same(key, plain(kept) if is_secret else kept, text)
            true(f"{key} cannot be read in the file", not is_secret or text not in file)

    compare()
    t.app.restart()
    compare()
    pane = Pane(t, "Uploads")
    pane.shows(pane.see("Upload service", LIST), "Custom HTTP")
    same("a field after a restart", pane.see("Custom upload URL", EDIT).value, "CustomUploadUrl é/1")


@mine("looking at a page changes nothing that is hidden on it", "Only the chosen service's fields are shown", "Words to hide is hidden while Hide private info is off")
def _(t):
    # Every field of every service has something, and only one service is chosen.
    kept = {f"ImageUploadSettings.{key}": 2222 if key == "SftpPort" else f"{key} é/1" for _, _, fields in SERVICES for _, key, _, _ in fields}
    kept |= {"PrivateInfoKeywords": "my words", "GoogleTranslateApiKey": "g-key", "StickerUploadSettings.RemoveBgApiKey": "r-key", "StickerUploadSettings.PhotoroomApiKey": "p-key"}
    settings = {"ImageUploadDestination": 19, "HidePrivateInfo": False, "TranslationModel": 0}
    for key, value in kept.items():
        group, _, name = key.rpartition(".")
        (settings.setdefault(group, {}) if group else settings)[name] = value

    def compare(when):
        time.sleep(1)
        lost = []
        for key, value in kept.items():
            found = saved(t, key)
            if isinstance(found, str) and found.startswith("dpapi:v1:"):
                found = plain(found)
            if found != value:
                lost.append(f"{key} is {found!r}")
        true(f"{when} these changed: {lost}", not lost)

    begin(t, settings)
    touch(t)
    compare("after another setting was changed")
    pane = Pane(t, "Uploads")
    for page in ("Capture", "OCR", "Stickers", "Uploads"):
        pane.go(page)
    compare("after looking at the pages")
    pane.close()
    compare("after the window was closed on Uploads")
    # What is typed in one field is kept, and nothing else.
    pane = Pane(t, "Uploads")
    pane.see("Custom upload URL", EDIT).click()
    keys("ctrl+a")
    write("https://here")
    kept["ImageUploadSettings.CustomUploadUrl"] = "https://here"
    compare("after something was typed in one field")


@mine("a port that is no number", "A port that is not a number is ignored")
def _(t):
    begin(t, {"ImageUploadDestination": 16})
    pane = Pane(t, "Uploads")
    for text, wanted in (("abc", 22), ("2022", 2022), ("", 2022), ("20x", 2022)):
        pane.see("SFTP port", EDIT).click()
        keys("ctrl+a", "delete")
        write(text)
        # A number counts when the keyboard leaves its box: half of one is another number.
        keys("tab")
        time.sleep(0.7)
        same(f"the port after {text!r}", 22 if (found := saved(t, "ImageUploadSettings.SftpPort")) is None else found, wanted)


@mine("other keys are scrambled too", "Scrambled: Google Translate key", "Scrambled: remove.bg and Photoroom keys", "remove.bg API key shows only for Remove.bg", "Photoroom API key shows only for Photoroom",
      "Local model settings show only for Local model", "Google Translate API key: hidden box, default empty")
def _(t):
    begin(t)
    pane = Pane(t, "OCR")
    part = pane.see("Google Translate API key", EDIT)
    true("the box is empty", not part.value)
    part.click()
    write("google é")
    wait("the key is saved", lambda: saved(t, "GoogleTranslateApiKey"))
    time.sleep(0.6)
    same("the key", plain(saved(t, "GoogleTranslateApiKey")), "google é")
    pane.read()
    true("nobody can read it on the page", not any("google é" in f"{part.name}{part.value}" for part in pane.all))
    pane.go("Stickers")
    names = {"remove.bg API key": "RemoveBgApiKey", "Photoroom API key": "PhotoroomApiKey"}
    for place, (value, wanted) in enumerate(((0, None), (1, "remove.bg API key"), (2, "Photoroom API key"), (3, None))):
        pane.choose("Sticker provider", "StickerUploadSettings.Provider", [("", value, place)], is_long=True)
        pane.read()
        same("the keys on the page", [name for name in names if pane.is_there(name, EDIT)], [wanted] if wanted else [])
        same("the lists for the local model", pane.is_there("Sticker CPU model", LIST) and pane.is_there("Sticker execution mode", LIST), value == 3)
        if wanted:
            pane.see(wanted, EDIT).click()
            write(f"{value} key")
            time.sleep(0.8)
            same(wanted, plain(saved(t, f"StickerUploadSettings.{names[wanted]}")), f"{value} key")


@mine("the settings for AI tools", "AI tool: None, ChatGPT, Claude, Gemini, Google Lens", "Test AI redirect is hidden while the tool is None", "Synced with Images uploads: on or off", "Lens upload service: same list without None",
      "Lens upload service can't be changed while synced")
def _(t):
    begin(t)
    pane = Pane(t, "Uploads")
    pane.see("Capture straight into an AI tool with a shortcut").click()
    time.sleep(0.6)
    pane.see("AI tool", LIST)
    true("Google Lens has a service", pane.is_there("Lens upload service", LIST))
    pane.choose("AI tool", "ImageUploadSettings.AiChatProvider", [("ChatGPT", 0, 1), ("Claude", 1, 2), ("Gemini", 3, 3), ("Google Lens", 4, 4), ("None", -1, 0)], "Google Lens")
    pane.read()
    true("no test without a tool", not pane.is_there("Test AI redirect", BUTTON))
    pane.choose("AI tool", "ImageUploadSettings.AiChatProvider", [("Claude", 1, 2)], "None", is_long=True)
    pane.read()
    true("a test with a tool", pane.is_there("Test AI redirect", BUTTON))
    true("nothing about Google Lens for Claude", not pane.is_there("Synced with Images uploads", SWITCH) and not pane.is_there("Lens upload service", LIST))
    pane.choose("AI tool", "ImageUploadSettings.AiChatProvider", [("Google Lens", 4, 4)], "Claude", is_long=True)
    without_none = [(label, number, n) for n, (label, number, _) in enumerate(SERVICES[1:])]
    pane.choose("Lens upload service", "ImageUploadSettings.AiChatUploadDestination", without_none, "Recommended: free, no setup", is_long=True)
    pane.flip("Synced with Images uploads", "ImageUploadSettings.AiChatUploadDestinationSynced", True)
    time.sleep(0.4)
    true("the list is gray", pane.see("Lens upload service", LIST).has("disabled"))
    pane.flip("Synced with Images uploads", "ImageUploadSettings.AiChatUploadDestinationSynced", False)
    time.sleep(0.4)
    true("the list is not gray", not pane.see("Lens upload service", LIST).has("disabled"))


@mine("a test upload to a server on this computer", "Test upload sends a tiny picture to the chosen service", "A good test shows \"Upload works\" with the link", "A bad test shows the service name and the reason", errors=True)
def _(t):
    # Only https is allowed, in C# too.
    server = web()
    link = server.url("/tiny.png")
    server.answer = 200, json.dumps({"data": {"link": link}})
    begin(t, {"ImageUploadDestination": 19, "ImageUploadSettings": {"CustomUploadUrl": server.url("/up"), "CustomFileFormName": "photo", "CustomResponseUrlPath": "data.link", "CustomHeaders": "X-Test: yes"}})
    pane = Pane(t, "Uploads")
    pane.see("Test upload", BUTTON).click()
    began, says = time.time(), []
    while time.time() - began < 60 and not says:
        time.sleep(0.3)
        says = t.app.messages()
    took = f"after {time.time() - began:.0f} seconds it says {says}, and {len(server.asked)} came to the server; {t.app.log()[-500:]}"
    true(f"the link is in the message; {took}", any(title == "Upload works" and link in text for title, text in says))
    true(f"it does not take long; {took}", time.time() - began < 20)
    one = server.asked[0]
    same("the header", one.headers.get("X-Test"), "yes")
    true("the name of the field", b'name="photo"' in one.body or b"name=photo" in one.body)
    with Image.open(io.BytesIO(one.body[one.body.index(b"\x89PNG"):])) as picture:
        true(f"a tiny picture: {picture.size}", max(picture.size) <= 64)
    server.answer = 500, "the disk is full"
    pane.see("Test upload", BUTTON).click()
    text = t.app.message("Upload failed", 20)
    # C# calls it that in messages, and "Custom HTTP" in the list.
    true(f"the service is in {text!r}", text.startswith("Custom: "))
    true(f"the reason is in {text!r}", "500" in text or "the disk is full" in text)


# The file

class held:
    """Another program has the file open. `lets`: what others may do meanwhile, 1 reads, 2 writes, 4 deletes."""

    def __init__(self, path, lets):
        self.path, self.lets = str(path), lets

    def __enter__(self):
        open_file = kernel32.CreateFileW
        open_file.restype = ctypes.c_void_p
        for _ in range(40):
            self.handle = open_file(self.path, 0x80000000, self.lets, None, 3, 0, None)
            if self.handle not in (None, ctypes.c_void_p(-1).value):
                return self
            time.sleep(0.05)
        raise Fail(f"{self.path} cannot be held")

    def __exit__(self, *_):
        kernel32.CloseHandle(ctypes.c_void_p(self.handle))


@mine("what is not in the file is as usual", "Settings missing in the file get their default", "Saved colors, default red only", "Favorite fonts, default none", "Last used capture tool, default Rectangle", "Last captured area, default empty",
      "Old switch for window detection, default on", "Compress history, default off", "Program to open each file type with, default empty", "Folder inside the GitHub repo, default uploads",
      "Folder inside the S3 bucket, default empty", "Number badge switch exists but is never shown, default on", "Default look: blue background", "Default look sizes: space 7%")
def _(t):
    begin(t)
    pane = touch(t)
    has_all(t, {
        "Annotation.SavedColors": [-65536], "Annotation.FavoriteFonts": [], "LastCaptureMode": 0, "LastCaptureRegionX": 0, "LastCaptureRegionY": 0, "LastCaptureRegionWidth": 0, "LastCaptureRegionHeight": 0,
        "DetectWindows": True, "CompressHistory": False, "OpenWithApps": {}, "ImageUploadSettings.GitHubPathPrefix": "uploads", "ImageUploadSettings.S3PathPrefix": "", "ShowToolNumberBadges": True,
        "Backdrop.Background": "hills", "Backdrop.Frame": 0, "Backdrop.Shape": 0, "Backdrop.Placement": 0, "Backdrop.Padding": 7, "Backdrop.Corners": 10, "Backdrop.Shadow": 50,
        "HotkeyModifiers": 5, "HotkeyKey": 0x53, "ToastDurationSeconds": 4, "UiScale": 1, "SoundVolume": 100, "JpegQuality": 85, "RecordingFps": 60, "GifFps": 15, "SaveInMonthlyFolders": True, "SaveHistory": True,
        "ImageUploadSettings.AiChatProvider": 4, "ImageUploadSettings.AiChatUploadDestination": 21, "StickerUploadSettings.Provider": 3, "ImageSearchSources": 3, "ToastButtons": USUAL_LAYOUT,
    })
    for page in PAGE_NAMES:
        pane.go(page)
        true(f"{page} says nothing about badges", not any("badge" in part.name.lower() for part in pane.all))


@mine("every good read makes a copy", "Every good read makes a copy named settings.json.bak")
def _(t):
    text = json.dumps(FEW | {"SoundVolume": 40})
    begin(t, text=text)
    same("the copy", (data() / "settings.json.bak").read_text(encoding="utf-8"), text)


BROKEN = '{"SoundVolume": 70, "MuteSou'


def after_broken(t, copy_of_it, volume):
    t.app.stop()
    for old in data().glob("settings.json*"):
        old.unlink()
    (data() / "settings.json").write_text(BROKEN, encoding="utf-8")
    if copy_of_it:
        (data() / "settings.json.bak").write_text(copy_of_it, encoding="utf-8")
    t.app.launch()
    time.sleep(1)
    # Without settings it asks how to begin.
    t.app.calm()
    touch(t)
    has_all(t, {"SoundVolume": volume})
    kept = list(data().glob("settings.json.unused-*"))
    same("files that were kept", len(kept), 1)
    same("what is in it", kept[0].read_text(encoding="utf-8"), BROKEN)
    true(f"the date and the time are in {kept[0].name}", re.fullmatch(r"settings\.json\.unused-\d{8}-?\d{6}.*", kept[0].name))


@mine("a broken file with a good copy", "A broken file is replaced by that copy", "The broken file is kept as settings.json.unused-date-time")
def _(t):
    after_broken(t, json.dumps(FEW | {"SoundVolume": 35}), 35)
    t.app.restart()
    has_all(t, {"SoundVolume": 35})
    same("files that were kept after another start", len(list(data().glob("settings.json.unused-*"))), 1)


@mine("a broken file without a good copy", "Without a good copy, defaults are used")
def _(t):
    after_broken(t, None, 100)
    after_broken(t, "also broken", 100)


@mine("another program has the file at the start", "A file in use by another program is tried 30 times, 0.1 seconds apart")
def _(t):
    t.app.stop()
    (data() / "settings.json").write_text(json.dumps(FEW | {"SoundVolume": 45}), encoding="utf-8")
    for old in data().glob("settings.json.bak"):
        old.unlink()
    lock = held(data() / "settings.json", 0)
    lock.__enter__()
    threading.Timer(2.2, lambda: lock.__exit__()).start()
    t.app.launch()
    time.sleep(2)
    touch(t)
    has_all(t, {"SoundVolume": 45})
    same("files that were kept", list(data().glob("settings.json.unused-*")), [])


@mine("a file that nobody may replace is written directly", "If swapping fails, it is written directly")
def _(t):
    begin(t, {"SoundVolume": 45})
    pane = Pane(t, "Capture")
    with held(data() / "settings.json", 3):
        pane.flip("Fast capture", "FastCapture", True)
        same("the rest of the file", saved(t, "SoundVolume"), 45)
        same("files on the way", list(data().glob("settings.json.tmp")), [])


@mine("a change that cannot be saved", "A change that fails to save is put back", "A failed save shows \"... was not saved. Previous setting restored.\"", "A failed save also shows an error message with the reason", "A failed write tells the app",
      errors=True)
def _(t):
    begin(t, {"FastCapture": False, "CaptureImageFormat": 0})
    pane = Pane(t, "Capture")
    part = pane.see("Fast capture", SWITCH)
    with held(data() / "settings.json", 1):
        part.click()
        text = t.app.message("Settings save failed")
        true(f"a reason in {text!r}", len(text.splitlines()) > 1 and text.splitlines()[-1].strip())
        pane.look(lambda: any(part.name == "Fast capture change was not saved. Previous setting restored." for part in pane.all))
        true("the page says so", any(part.name == "Fast capture change was not saved. Previous setting restored." for part in pane.all))
        same("the switch", pane.see("Fast capture", SWITCH).has("on"), False)
        same("the file", saved(t, "FastCapture"), False)
        pane.see("Default format", LIST).click()
        time.sleep(0.4)
        keys("home", "down", "enter")
        time.sleep(0.8)
        pane.shows(pane.see("Default format", LIST), "PNG")
        same("the format in the file", saved(t, "CaptureImageFormat"), 0)
    pane.flip("Fast capture", "FastCapture", True)
    time.sleep(0.4)
    pane.scroll(40)
    pane.read()
    true("the page does not say it any more", not any("was not saved" in part.name and part.is_shown for part in pane.all))


@mine("a layout and a shortcut that cannot be saved", "A failed layout save puts the old layout back", "A failed save puts both shortcuts back", errors=True)
def _(t):
    begin(t, {"FastCapture": False})
    rows = Keys(t)
    rows.menu("Arrow")
    keys("esc")
    time.sleep(0.3)
    with held(data() / "settings.json", 1):
        keys("alt+down")
        t.app.message("Settings save failed")
        rows.are(PINNED, MORE)
        same("the file", saved(t, "ToolbarToolOrderIds"), None)
        rows.press("Fullscreen capture", "alt+shift+c")
        wait("the question", lambda: any("already used by" in part.name for part in t.app.parts()))
        t.app.press("Replace")
        time.sleep(1)
        true("the new one is not there", "Add shortcut" in rows.keys_of("Fullscreen capture"))
        true("the old one is", "Alt+Shift+C" in rows.keys_of("Color picker"))
    rows.pane.close()
    t.page.to_front()
    keys("alt+shift+c")
    wait("the old one still works", t.app.overlay)


# What is wrong in the file, and old files

INTRODUCED = {"CutOutToolIntroduced": True, "BlackoutToolIntroduced": True, "SpotlightToolIntroduced": True}


@mine("values that are too low or unknown", "Unknown choices go back to the default", "UI scale is kept between 80 and 140%", "Preview time is kept between 0.75", "Fade time is kept between 0.25", "JPG quality is kept between 1 and 100",
      "Sound volume is kept between 0 and 100", "Max image size is 0 or between 128", "Max file sizes are kept between 0", "GIF FPS is kept between 5 and 30", "Video FPS is kept between 5 and 60", "Capture delay other than 3, 5 or 10",
      "Countdown other than 0, 5 or 10", "A save folder that is not valid becomes the default", "Unknown language becomes Auto", "Unsafe shortcuts without Ctrl, Alt, Shift or Win are cleared",
      "Two preview buttons on one place", "Unknown tool names are dropped", "A tool list without any capture tool gets Rectangle select", "New tools are added at the end of your own toolbar order", "An empty toolbar pin list is kept")
def _(t):
    begin(t, INTRODUCED | {
        "UiScale": 0.1, "ToastDurationSeconds": 0.1, "ToastFadeOutSeconds": 0.01, "JpegQuality": 0, "SoundVolume": -5, "CaptureMaxLongEdge": 50, "MaxScreenshotMegabytes": -3, "MaxRecordingMegabytes": -1, "GifFps": 0, "RecordingFps": -2,
        "CaptureDelaySeconds": 4, "RecordingCountdownSeconds": 7, "SaveDirectory": "C:\\a\0b", "InterfaceLanguage": "xx", "FullscreenHotkeyModifiers": 0, "FullscreenHotkeyKey": 0x51, "ToolHotkeys": {"_lastRegion": [0, 0x4C], "arrow": [0, 0x47]},
        "TrayLeftClickAction": 99, "AfterCapture": 9, "CaptureImageFormat": 9, "WindowDetection": 7, "CaptureDockSide": -1, "ScrollingCaptureMode": 5, "ToastPosition": 44, "HistoryRetention": 9, "SoundPack": 50, "RecordingFormat": 9,
        "RecordingQuality": 9, "ImageUploadDestination": 77, "CenterSelectionAspectRatio": 12,
        "EnabledTools": ["arrow", "bananas"], "ToolbarPinnedToolIds": [], "ToolbarToolOrderIds": ["ruler", "bananas", "blur"], "ToastButtons": {"PinSlot": 3, "Extra": {"Upload": 99, "Print": 7}},
    })
    touch(t)
    has_all(t, {
        "UiScale": 0.8, "ToastDurationSeconds": 0.75, "ToastFadeOutSeconds": 0.25, "JpegQuality": 1, "SoundVolume": 0, "CaptureMaxLongEdge": 128, "MaxScreenshotMegabytes": 0, "MaxRecordingMegabytes": 0, "GifFps": 15, "RecordingFps": 60,
        "CaptureDelaySeconds": 0, "RecordingCountdownSeconds": 3, "SaveDirectory": str(usual_folder(t)), "InterfaceLanguage": "auto", "FullscreenHotkeyKey": 0, "ToolHotkeys._lastRegion": [0, 0], "ToolHotkeys.arrow": [0, 0x47],
        "TrayLeftClickAction": 0, "AfterCapture": 1, "CaptureImageFormat": 0, "WindowDetection": 1, "CaptureDockSide": 0, "ScrollingCaptureMode": 0, "ToastPosition": 0, "HistoryRetention": 0, "SoundPack": 0, "RecordingFormat": 1,
        "RecordingQuality": 0, "ImageUploadDestination": 0, "CenterSelectionAspectRatio": 0, "EnabledTools": ["rect", "arrow"], "ToolbarPinnedToolIds": [],
    })
    order = saved(t, "ToolbarToolOrderIds")
    same("the start of the order", order[:2], ["ruler", "blur"])
    same("every tool is in it once", sorted(order), sorted(TOOLS))
    slots = {name: saved(t, f"ToastButtons.{name}Slot") for _, name, _, _ in BUTTONS_OF}
    same("the first one keeps its place", slots["Close"], 3)
    same("different places", len(set(slots.values())), len(slots))
    same("extra buttons on no place or a taken one", saved(t, "ToastButtons.Extra"), {})
    # Only Select stays on the toolbar.
    same("the toolbar", Rows(t).lists()[0], ["Select"])


@mine("values that are too high", "Save folder may use names like %USERPROFILE%", "An empty tool list means all tools", "Broken or doubled extra buttons in the settings file are dropped")
def _(t):
    begin(t, INTRODUCED | {
        "UiScale": 5, "ToastDurationSeconds": 99, "ToastFadeOutSeconds": 99, "JpegQuality": 400, "SoundVolume": 400, "CaptureMaxLongEdge": 99999, "MaxScreenshotMegabytes": 99999, "MaxRecordingMegabytes": 99999, "GifFps": 99, "RecordingFps": 500,
        "SaveDirectory": "%USERPROFILE%\\shots é", "EnabledTools": [], "ToastButtons": {"Extra": {"Upload": 99, "Print": 7, "Folder": 9}},
    })
    touch(t)
    has_all(t, {
        "UiScale": 1.4, "ToastDurationSeconds": 30, "ToastFadeOutSeconds": 10, "JpegQuality": 100, "SoundVolume": 100, "CaptureMaxLongEdge": 16384, "MaxScreenshotMegabytes": 10000, "MaxRecordingMegabytes": 10000, "GifFps": 30,
        "RecordingFps": 60, "SaveDirectory": str(Path.home() / "shots é"), "EnabledTools": None, "ToastButtons.Extra": {"Folder": 9},
    })


@mine("values that are not in a list", "A duration that is not in the list shows as 2.5 seconds", "A fade time that is not in the list shows as 3 seconds", "An FPS that is not in the list shows as 30",
      "JPG quality from a hand-edited file shows as the nearest lower choice")
def _(t):
    odd = {"ToastDurationSeconds": 7, "ToastFadeOutEnabled": True, "ToastFadeOutSeconds": 4, "RecordingFps": 50, "CaptureImageFormat": 1, "JpegQuality": 88}
    begin(t, odd)
    pane = Pane(t, "Previews")
    pane.shows(pane.see("Preview duration", LIST), "2.5 seconds")
    pane.shows(pane.see("Fade-out duration", LIST), "3 seconds")
    pane.go("Recording")
    pane.shows(pane.see("Recording FPS", LIST), "30")
    pane.go("Capture")
    pane.shows(pane.see("JPG quality", LIST), "85 - Balanced")
    # Looking at them changes nothing.
    pane.flip("Fast capture", "FastCapture", True)
    has_all(t, odd)


@mine("a file from an older version", "Cut out, Black out and Spotlight are switched on once", "The old default file name pattern becomes the new one", "Old \"compress history\" with PNG becomes JPG", "Old single sticker model is used for the CPU model",
      "Old sticker provider 0 becomes Local model", "The closed service transfer.sh becomes Recommended free", "The same for the Lens upload service", "\"Claude Opus\" becomes Claude", "The old startup notification choice is ignored",
      "Which new tools were already introduced")
def _(t):
    begin(t, {
        "EnabledTools": ["rect", "arrow"], "FileNameTemplate": "oddsnap_{year}-{month}-{day}_{hour}-{min}-{sec}_{rand}", "CompressHistory": True, "CaptureImageFormat": 0, "StickerUploadSettings": {"LocalEngine": 3, "Provider": 0},
        "ImageUploadDestination": 8, "ImageUploadSettings": {"AiChatUploadDestination": 8, "AiChatProvider": 2}, "ShowStartupNotification": True,
    })
    pane = touch(t)
    has_all(t, INTRODUCED | {
        "FileNameTemplate": "{year}-{month}-{day}-{hour}-{min}-{sec}-{rand}", "CaptureImageFormat": 1, "StickerUploadSettings.LocalCpuEngine": 1, "StickerUploadSettings.Provider": 3, "ImageUploadDestination": 21,
        "ImageUploadSettings.AiChatUploadDestination": 21, "ImageUploadSettings.AiChatProvider": 1, "ShowReadyNotification": False,
    })
    same("the tools", sorted(saved(t, "EnabledTools")), ["arrow", "blackout", "cutout", "rect", "spotlight"])
    pane.go("Tools")
    pane.see("Enable tool: Spotlight", SWITCH).click()
    wait("Spotlight is off", lambda: "spotlight" not in saved(t, "EnabledTools"))
    t.app.restart()
    same("Spotlight stays off", Pane(t, "Tools").see("Enable tool: Spotlight", SWITCH).has("on"), False)


@mine("old keys", "Old plain-text keys are read and scrambled at the next save", "A value that can't be read back stays as it is")
def _(t):
    begin(t, {"ImageUploadSettings": {"ImgBBApiKey": "plain key", "GyazoAccessToken": "dpapi:v1:AAAA"}})
    touch(t)
    same("the plain one", plain(saved(t, "ImageUploadSettings.ImgBBApiKey")), "plain key")
    same("the one from another computer", saved(t, "ImageUploadSettings.GyazoAccessToken"), "dpapi:v1:AAAA")


@mine("another program changes the file")
def _(t):
    begin(t, {"CaptureImageFormat": 0})

    def change(**values):
        time.sleep(0.1)
        file = data() / "settings.json"
        file.write_text(json.dumps(json.loads(file.read_text(encoding="utf-8-sig")) | values), encoding="utf-8")

    change(CaptureImageFormat=1)
    t.app.capture()
    drag(300, 300, 420, 380)
    t.file("jpg")
    pane = Pane(t, "Capture")
    pane.shows(pane.see("Default format", LIST), "JPG")
    change(CaptureImageFormat=2, FastCapture=True)
    # Asked for again while it is open.
    pane = Pane(t, "Capture")
    pane.shows(pane.see("Default format", LIST), "BMP")
    pane.flip("Fast capture", "FastCapture", False)
    same("the other change is still there", saved(t, "CaptureImageFormat"), 2)


# Export, import and reset

@mine("export", "Export settings saves a file, suggested name oddsnap-settings.json", "A successful export shows \"Settings exported\" with the file path", "Export leaves out all keys, tokens and passwords",
      "Export leaves out the private words list", "A failed export keeps the old export file whole", errors=True)
def _(t):
    begin(t, {"SoundVolume": 40, "GoogleTranslateApiKey": "g-key", "PrivateInfoKeywords": "my secret", "ImageUploadSettings": {"ImgBBApiKey": "i-key", "FtpPassword": "f-key", "FtpUrl": "ftp://here"}, "StickerUploadSettings": {"RemoveBgApiKey": "r-key"}})
    pane = Pane(t, "General")
    file = WORK / "exported é.json"
    file.unlink(missing_ok=True)
    ask = lambda: any(window.kind == "#32770" for window in t.app.windows())
    pane.see("Export settings", BUTTON).click()
    wait("a window to choose a file", ask)
    time.sleep(1)
    true("the suggested name", any((part.value or part.name or "").startswith("oddsnap-settings") for part in t.app.parts() if part.kind in ("edit", "combo box")))
    keys("esc")
    wait("it is gone", lambda: not ask())
    pane.see("Export settings", BUTTON).click()
    choose_file(t, file)
    true("the path is in the message", str(file) in t.app.message("Settings exported"))
    text = file.read_text(encoding="utf-8")
    found = json.loads(text)
    same("a setting in it", found["SoundVolume"], 40)
    same("an address in it", found["ImageUploadSettings"]["FtpUrl"], "ftp://here")
    for key in ("GoogleTranslateApiKey", "PrivateInfoKeywords"):
        true(f"{key} is empty", not found.get(key))
    for group, key in (("ImageUploadSettings", "ImgBBApiKey"), ("ImageUploadSettings", "FtpPassword"), ("StickerUploadSettings", "RemoveBgApiKey")):
        true(f"{key} is empty", not found[group].get(key))
    true("nothing scrambled is in it", "dpapi" not in text and "-key" not in text and "my secret" not in text)
    with held(file, 1):
        pane.see("Export settings", BUTTON).click()
        wait("a window to choose a file", ask)
        time.sleep(1)
        write(str(file))
        keys("enter")
        time.sleep(1)
        # Windows asks whether to replace it.
        keys("alt+y")
        wait("it is gone", lambda: not ask())
        true("a reason", t.app.message("Export failed").strip())
    same("the old file", file.read_text(encoding="utf-8"), text)


@mine("import", "Import settings opens a JSON file", "Import refuses files over 2 MB", "Import refuses a file that is not a settings file", "Import needs at least one known setting name in the file",
      "Import keeps your current keys and passwords when the file has none", "Import uses keys from the file when it has them", "Import works right away, no restart", errors=True)
def _(t):
    begin(t, {"SoundVolume": 40, "ImageUploadSettings": {"ImgBBApiKey": "my key", "GyazoAccessToken": "old"}})

    def take(content):
        file = WORK / "to import.json"
        file.write_text(content if isinstance(content, str) else json.dumps(content), encoding="utf-8")
        pane.see("Import settings", BUTTON).click()
        choose_file(t, file)

    pane = touch(t)
    pane.go("General")
    before = (data() / "settings.json").read_text(encoding="utf-8")
    for content, said in (("hello", "Invalid settings file."), ('{"SoundVolume": 10} ' + " " * 2 * 1024 * 1024, "too large"), ({"bananas": 1}, "Invalid settings file."), ("[1]", "Invalid settings file.")):
        take(content)
        wait(f"a message with {said!r}", lambda: any(title == "Import failed" and said in text for title, text in t.app.messages()), 8)
        same("the settings after that", (data() / "settings.json").read_text(encoding="utf-8"), before)
        for window in t.app.windows("OddSnap"):
            win32gui.PostMessage(window.handle, win32con.WM_CLOSE, 0, 0)
        time.sleep(0.5)
    take({"SoundVolume": 20, "CaptureImageFormat": 1, "MuteSounds": True, "HasCompletedSetup": True, "DisableAnimations": True, "SaveDirectory": str(CAPTURES), "AutoCheckForUpdates": False,
          "ImageUploadSettings": {"GyazoAccessToken": "new", "FtpUrl": "ftp://there"}})
    true("it says so", "Settings have been applied." in t.app.message("Settings imported"))
    has_all(t, {"SoundVolume": 20, "CaptureImageFormat": 1, "ImageUploadSettings.FtpUrl": "ftp://there"})
    same("a key that is not in the file", plain(saved(t, "ImageUploadSettings.ImgBBApiKey")), "my key")
    same("a key that is in the file", plain(saved(t, "ImageUploadSettings.GyazoAccessToken")), "new")
    same("the page", pane.see("Sound volume", lambda part: part.number is not None).number, 20)
    user32.ShowWindow(pane.handle, 6)
    t.page.to_front()
    t.app.capture()
    drag(300, 300, 420, 380)
    t.file("jpg")


@mine("reset", "Reset puts every setting back to default", "Reset asks three times", "A failed reset puts the old settings back", "A failed import puts the old settings back", errors=True)
def _(t):
    begin(t, {"SoundVolume": 40, "CaptureImageFormat": 1, "HotkeyKey": 0x58, "ToolbarPinnedToolIds": ["ruler"], "ImageUploadSettings": {"ImgBBApiKey": "my key"}, "ToastButtons": {"ShowClose": False}})
    pane = touch(t)
    pane.go("General")
    titles = ("Reset Settings", "Confirm Reset", "Final Confirmation")
    before = lambda: [saved(t, key) for key in ("SoundVolume", "CaptureImageFormat", "HotkeyKey", "ToolbarPinnedToolIds", "ImageUploadSettings.ImgBBApiKey")]
    old = before()

    def ask(answers):
        pane.see("Reset settings", BUTTON).click()
        for title, answer in zip(titles, answers):
            wait(f"the question {title}", lambda: any(part.name == title and part.is_shown for part in t.app.parts()))
            same("the settings meanwhile", before(), old)
            t.app.press(answer, kind="button")
            time.sleep(0.4)

    for answers in (["Cancel"], ["Reset", "Cancel"], ["Reset", "Reset", "Cancel"]):
        ask(answers)
        time.sleep(0.6)
        same(f"the settings after {answers}", before(), old)
        true("no other question", not any(part.name in titles and part.is_shown for part in t.app.parts()))
    with held(data() / "settings.json", 1):
        ask(["Reset"] * 3)
        time.sleep(1)
        same("the settings when it could not be saved", before(), old)
        same("the page", pane.see("Sound volume", lambda part: part.number is not None).number, 40)
        file = WORK / "to import too.json"
        file.write_text('{"SoundVolume": 10}')
        pane.see("Import settings", BUTTON).click()
        choose_file(t, file)
        time.sleep(1)
        same("the settings when an import could not be saved", before(), old)
        same("the page after that", pane.see("Sound volume", lambda part: part.number is not None).number, 40)
    ask(["Reset"] * 3)
    t.app.message("Settings reset")
    has_all(t, {
        "SoundVolume": 100, "CaptureImageFormat": 0, "HotkeyKey": 0x53, "HotkeyModifiers": 5, "ToolbarPinnedToolIds": None, "ImageUploadSettings.ImgBBApiKey": "", "MuteSounds": False, "DisableAnimations": False,
        "ClosePreviewAfterCopy": False, "SaveDirectory": str(usual_folder(t)), "ToastButtons": USUAL_LAYOUT,
    })
    same("the page after it", pane.see("Sound volume", lambda part: part.number is not None).number, 100)


# Starting with Windows, and a copy that is not installed

RUN = r"Software\Microsoft\Windows\CurrentVersion\Run"


def entry(value=0):
    """The entry in the list of what starts with Windows. Text writes it, None takes it away."""
    with winreg.CreateKeyEx(winreg.HKEY_CURRENT_USER, RUN, 0, winreg.KEY_ALL_ACCESS) as key:
        if isinstance(value, str):
            return winreg.SetValueEx(key, "OddSnap", 0, winreg.REG_SZ, value)
        try:
            if value is None:
                return winreg.DeleteValue(key, "OddSnap")
            return winreg.QueryValueEx(key, "OddSnap")[0]
        except FileNotFoundError:
            return None


@mine("starting with Windows and the Start menu", "Starts with Windows through the user's own startup list", "The path there is corrected at every start", "Turning it off leaves the entry of another copy that still exists",
      "Launch on startup: on or off", "Create Start Menu shortcut: on or off")
def _(t):
    link = Path(os.environ["APPDATA"]) / r"Microsoft\Windows\Start Menu\Programs\OddSnap.lnk"
    program = f'"{Path(t.app.program)}"'.lower()
    try:
        entry(None)
        begin(t, {"StartWithWindows": False, "CreateStartMenuShortcut": False})
        pane = Pane(t, "General")
        pane.flip("Launch on startup", "StartWithWindows", True)
        wait("the entry", lambda: (entry() or "").lower() == program)
        pane.flip("Create Start Menu shortcut", "CreateStartMenuShortcut", True)
        wait("the shortcut", link.exists)
        t.app.quit()
        entry('"C:\\gone\\OddSnap.exe"')
        t.app.launch()
        wait("the entry has the right path again", lambda: (entry() or "").lower() == program)
        pane = Pane(t, "General")
        pane.flip("Launch on startup", "StartWithWindows", False)
        wait("the entry is gone", lambda: entry() is None)
        pane.flip("Create Start Menu shortcut", "CreateStartMenuShortcut", False)
        wait("the shortcut is gone", lambda: not link.exists())
        other = r'"C:\Windows\System32\notepad.exe"'
        pane.flip("Launch on startup", "StartWithWindows", True)
        wait("the entry again", lambda: (entry() or "").lower() == program)
        entry(other)
        pane.flip("Launch on startup", "StartWithWindows", False)
        time.sleep(1)
        same("the entry of another copy", entry(), other)
    finally:
        entry(None)


@mine("a copy that is not installed", "Portable copy keeps it in an \"OddSnap\" folder next to the app", "A portable copy never takes the settings of an installed one", "Portable save folder default is \"Screenshots\" next to the app")
def _(t):
    t.app.stop()
    folder, usual, was = WORK / "portable é", Path(os.environ["APPDATA"]) / "OddSnap", (base.DATA, base.HISTORY)
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    shutil.copy(t.app.program, folder / "OddSnap.exe")
    is_new = not usual.exists()
    usual.mkdir(parents=True, exist_ok=True)
    installed = usual / "settings.json"
    old = installed.read_text(encoding="utf-8") if installed.exists() else None
    app = App(folder / "OddSnap.exe", t.app.names)
    here = SimpleNamespace(app=app)
    try:
        installed.write_text(json.dumps(FEW | {"SoundVolume": 15}), encoding="utf-8")
        app.launch()
        time.sleep(1.5)
        app.calm()
        base.DATA = folder / "OddSnap"
        touch(here)
        has_all(here, {"SoundVolume": 100, "SaveDirectory": str(folder / "Screenshots"), "StartWithWindows": False, "CreateStartMenuShortcut": False})
        same("the settings of the installed one", json.loads(installed.read_text(encoding="utf-8"))["SoundVolume"], 15)
        app.calm()
        t.page.to_front()
        app.capture()
        drag(300, 300, 420, 380)
        wait("a capture next to it", lambda: list((folder / "Screenshots").rglob("*.png")))
    finally:
        app.stop()
        base.DATA, base.HISTORY = was
        installed.unlink() if old is None else installed.write_text(old, encoding="utf-8")
        if is_new:
            shutil.rmtree(usual, ignore_errors=True)


# Languages

LANGUAGES = [
    ("en", "English", "English"), ("ar", "Arabic", "العربية"), ("bg", "Bulgarian", "Български"), ("ca", "Catalan", "Català"), ("zh-Hans", "Chinese (Simplified)", "简体中文"), ("zh-Hant", "Chinese (Traditional)", "繁體中文"),
    ("hr", "Croatian", "Hrvatski"), ("cs", "Czech", "Čeština"), ("da", "Danish", "Dansk"), ("nl", "Dutch", "Nederlands"), ("et", "Estonian", "Eesti"), ("fi", "Finnish", "Suomi"), ("fr", "French", "Français"), ("de", "German", "Deutsch"),
    ("el", "Greek", "Ελληνικά"), ("he", "Hebrew", "עברית"), ("hi", "Hindi", "हिन्दी"), ("hu", "Hungarian", "Magyar"), ("id", "Indonesian", "Indonesia"), ("it", "Italian", "Italiano"), ("ja", "Japanese", "日本語"), ("ko", "Korean", "한국어"),
    ("lv", "Latvian", "Latviešu"), ("lt", "Lithuanian", "Lietuvių"), ("ms", "Malay", "Melayu"), ("nb", "Norwegian Bokmål", "Norsk bokmål"), ("pl", "Polish", "Polski"), ("pt-BR", "Portuguese (Brazil)", "Português (Brasil)"),
    ("pt-PT", "Portuguese (Portugal)", "Português (Portugal)"), ("ro", "Romanian", "Română"), ("ru", "Russian", "Русский"), ("sr-Latn", "Serbian (Latin)", "Srpski (latinica)"), ("sk", "Slovak", "Slovenčina"), ("sl", "Slovenian", "Slovenščina"),
    ("es", "Spanish", "Español"), ("sv", "Swedish", "Svenska"), ("th", "Thai", "ไทย"), ("tr", "Turkish", "Türkçe"), ("uk", "Ukrainian", "Українська"), ("vi", "Vietnamese", "Tiếng Việt"),
]
FROM_RIGHT = ("ar", "he")
_texts = {}


def translated(code, text):
    if code not in _texts:
        _texts[code] = json.loads((TEXTS / f"{code}.json").read_text(encoding="utf-8-sig"))
    return _texts[code].get(text) or text


def scale_of(t):
    size = saved(t, "UiScale")
    return min(max(size, 0.8), 1.4) if isinstance(size, (int, float)) else 1


def pages_in(t):
    """The names in the menu, and the side it is on."""
    window = the_window(t)
    left, _, right, _ = client(window.handle)
    parts, by = t.app.parts(), scale_of(t)
    items = [part for part in parts if part.kind == "list item" and part.is_shown and 150 * by < part.right - part.left < 230 * by]
    from_left = [part for part in items if part.left < left + 30 * by]
    from_right = [part for part in items if part.right > right - 30 * by]
    side, found = ("left", from_left) if len(from_left) >= len(from_right) else ("right", from_right)
    return [part.name for part in sorted(found, key=lambda part: part.top)], side, parts


def is_in_language(t, code):
    """The whole menu is in this language, and on the right side."""
    names = [translated(code, name) for name in PAGE_NAMES]
    side = "right" if code in FROM_RIGHT else "left"
    end = time.time() + 6
    while True:
        found, where, parts = pages_in(t)
        if found == names and where == side:
            return parts
        if time.time() > end:
            raise Fail(f"the menu in {code}: {found} on the {where}, not {names} on the {side}")


def pick_language(t, parts, now, text):
    """Opens the list of languages, types this and takes the first."""
    name = translated(now, "Interface language")
    button = next((part for part in parts if part.name == name and BUTTON(part) and part.is_shown), None)
    true(f"{name} is on the page", button)
    button.click()
    # The field above the list. On a busy computer it takes a while until it has the keyboard, and then until the list is short.
    field = lambda: next((part for part in t.app.parts() if part.kind == "edit" and part.is_shown and part.has("keyboard")), None)
    wait_or_not(field, 5)
    time.sleep(0.2)
    write(text, 0.004)
    wait_or_not(lambda: (now := field()) and now.value == text, 3)
    time.sleep(0.4)
    keys("enter")


@mine("every language", "Interface language: Auto or one of 40 languages, default Auto", "A new language shows at once in all open windows", "Choosing English on an English system is saved as Auto", "Going back to Auto brings back the system language",
      "Bulgarian (bg)", "Catalan (ca)", "Czech (cs)", "Danish (da)", "Greek (el)", "Spanish (es)", "Estonian (et)", "Finnish (fi)", "French (fr)", "Hebrew (he), right to left", "Hindi (hi)", "Croatian (hr)", "Hungarian (hu)", "Indonesian (id)",
      "Italian (it)", "Japanese (ja)", "Korean (ko)", "Lithuanian (lt)", "Latvian (lv)", "Malay (ms)", "Norwegian Bokmal (nb)", "Dutch (nl)", "Polish (pl)", "Portuguese, Brazil (pt-BR)", "Portuguese, Portugal (pt-PT)", "Romanian (ro)",
      "Russian (ru)", "Slovak (sk)", "Slovenian (sl)", "Serbian, Latin letters (sr-Latn)", "Swedish (sv)", "Thai (th)", "Turkish (tr)", "Ukrainian (uk)", "Vietnamese (vi)", "Chinese, simplified (zh-Hans)", "Chinese, traditional (zh-Hant)")
def _(t):
    begin(t, {"InterfaceLanguage": "auto"})
    pane = Pane(t, "About", large=False)
    pane.see("How it works", BUTTON).click()
    small = wait("the window of how it works", lambda: next((window for window in t.app.windows() if window.kind == "OddSnapSmall"), None))
    same("its title", small.title, "How it works")
    # It stays above the settings, so not where the list of languages is, on either side.
    area, free = win32gui.GetWindowRect(small.handle), free_area()
    user32.SetWindowPos(small.handle, 0, free[2] - (area[2] - area[0]), free[3] - (area[3] - area[1]), 0, 0, 0x15)
    pane = Pane(t, "General")
    pane.shows(pane.see("Interface language", BUTTON), "Auto (system language)")
    parts, now = pane.all, "en"
    for code, english, _ in LANGUAGES[1:]:
        pick_language(t, parts, now, english)
        is_saved(t, "InterfaceLanguage", code)
        parts, now = is_in_language(t, code), code
        wait("the title of the other window", lambda: win32gui.GetWindowText(small.handle) == translated(code, "How it works"), 3)
    t.app.stop()
    t.app.launch()
    t.app.run("settings")
    user32.ShowWindow(the_window(t).handle, 3)
    to_front(the_window(t).handle)
    time.sleep(1)
    parts = is_in_language(t, now)
    pick_language(t, parts, now, "English")
    is_saved(t, "InterfaceLanguage", "auto")
    parts = is_in_language(t, "en")
    pick_language(t, parts, "en", "German")
    is_saved(t, "InterfaceLanguage", "de")
    parts = is_in_language(t, "de")
    pick_language(t, parts, "de", "Auto")
    is_saved(t, "InterfaceLanguage", "auto")
    is_in_language(t, "en")


@mine("the list of languages", "English is first in the list, the rest by English name", "Each language is shown in English and in its own words", "Typing in a language list filters it")
def _(t):
    begin(t)
    pane = Pane(t, "General")
    button = pane.see("Interface language", BUTTON)
    pane.read()
    wanted = ["Auto (system language)", "English", *(f"{english} - {own}" for _, english, own in LANGUAGES[1:])]
    # The lists on the page tell their own choice as an item too.
    others = {(part.name, part.area) for part in pane.all if part.kind == "list item"}
    is_it = lambda part: part.kind == "list item" and part.is_shown and part.left > pane.area[0] + 240 and (part.name, part.area) not in others
    button.click()
    time.sleep(0.5)
    found, still = [], 0
    for _ in range(40):
        items = [part for part in t.app.parts() if is_it(part)]
        new = [part.name for part in items if part.name not in found]
        # One turn of the wheel can be too little for a new row.
        still = 0 if new else still + 1
        if still == 4:
            break
        found += new
        move(*items[len(items) // 2].middle)
        wheel(-1)
        time.sleep(0.2)
    # Whether English has its own name twice does not matter.
    same("the list", [name.replace("English - English", "English") for name in found], wanted)
    for text, names in (("portu", ["Portuguese (Brazil) - Português (Brasil)", "Portuguese (Portugal) - Português (Portugal)"]), ("עבר", ["Hebrew - עברית"]), ("qqq", [])):
        keys("esc")
        time.sleep(0.3)
        pane.see("Interface language", BUTTON).click()
        time.sleep(0.4)
        write(text)
        time.sleep(0.5)
        parts = t.app.parts()
        same(f"what is left for {text!r}", [part.name for part in parts if is_it(part)], names)
        if not names:
            true("it says so", any(part.name == "No languages match that filter." and part.is_shown for part in parts))
    keys("enter")
    time.sleep(0.5)
    true("Enter without a match changes nothing", saved(t, "InterfaceLanguage") in ("en", "auto"))


@mine("the lists of languages for text", "Default target language: default is the interface language", "Default source language: default Auto detect")
def _(t):
    begin(t)
    pane = Pane(t, "OCR")
    for name, key, code in (("Default source language", "OcrDefaultTranslateFrom", "de"), ("Default target language", "OcrDefaultTranslateTo", "fr")):
        pane.see(name, BUTTON).click()
        time.sleep(0.4)
        write("german" if code == "de" else "french")
        time.sleep(0.4)
        keys("enter")
        is_saved(t, key, code)
    t.app.restart()
    pane = Pane(t, "OCR")
    true("German after a restart", any("German" in name for name in pane.inner(pane.see("Default source language", BUTTON))))
    true("French after a restart", any("French" in name for name in pane.inner(pane.see("Default target language", BUTTON))))


@mine("other codes of languages in the file", "pt becomes Brazilian Portuguese", "no becomes Norwegian Bokmal", "zh-TW, zh-HK, zh-MO and zh-Hant become traditional Chinese", "en_US style codes with a \"_\" work too",
      "Regional codes fall back to the main language, like de-AT to de")
def _(t):
    for code, wanted in (("pt", "pt-BR"), ("no", "nb"), ("zh-TW", "zh-Hant"), ("zh-HK", "zh-Hant"), ("zh-MO", "zh-Hant"), ("zh-CN", "zh-Hans"), ("zh", "zh-Hans"), ("pt_PT", "pt-PT"), ("de_CH", "de"), ("de-AT", "de")):
        begin(t, {"InterfaceLanguage": code})
        t.app.run("settings")
        the_window(t)
        is_in_language(t, wanted)


@mine("a window from right to left", "Arabic and Hebrew turn the whole window around (Services/LocalizationService.cs", settings={"InterfaceLanguage": "ar"})
def _(t):
    for code in ("ar", "he"):
        if code == "he":
            begin(t, {"InterfaceLanguage": "he"})
        t.app.run("settings")
        window = the_window(t)
        to_front(window.handle)
        parts = is_in_language(t, code)
        left, top, right, bottom = client(window.handle)
        title = next(part for part in parts if TEXT(part) and part.name == translated(code, "General") and part.is_shown and part.right < right - 220 and part.top < top + 110)
        true(f"the title ends beside the menu: {right - title.right}", 236 <= right - title.right <= 252)
        name = translated(code, "Disable animations")
        switch = next(part for part in parts if part.name == name and SWITCH(part) and part.is_shown)
        label = next(part for part in parts if part.name == name and TEXT(part) and part.is_shown)
        true(f"{code}: the switch is left of its name", switch.right < label.left)
        same("the switch", switch.has("on"), True)
        switch.click()
        is_saved(t, "DisableAnimations", False)


# Long words

def crowded(t, window):
    """Controls that lie over each other or stick out of the window."""
    left, top, right, _ = client(window.handle)
    # What is scrolled away can lie under the title. The bar for scrolling lies over the page.
    parts = [part for part in t.app.parts() if ANY(part) and part.is_shown and part.top > top + 150 and not part.name.startswith(("Vertical", "Horizontal")) and part.kind not in ("pane", "window", "scroll bar", "title bar", "document", "list", "menu bar") and part.right - part.left < right - left - 60]
    wrong = [f"{part} sticks out" for part in parts if part.left < left - 1 or part.right > right + 1]
    for n, one in enumerate(parts):
        for other in parts[n + 1:]:
            w, h = min(one.right, other.right) - max(one.left, other.left), min(one.bottom, other.bottom) - max(one.top, other.top)
            inside = any(a.left >= b.left - 1 and a.right <= b.right + 1 and a.top >= b.top - 1 and a.bottom <= b.bottom + 1 for a, b in ((one, other), (other, one)))
            if w > 4 and h > 4 and not inside:
                wrong.append(f"{one} is over {other}")
    return wrong


for _code, _scale in (("de", 1.0), ("ar", 1.0), ("de", 1.4)):
    @mine(f"nothing overlaps in a small window: {_code} at {_scale:.0%}", settings={"InterfaceLanguage": _code, "UiScale": _scale})
    def _(t, code=_code, scale=_scale):
        t.app.run("settings")
        window = the_window(t)
        to_front(window.handle)
        is_in_language(t, code)
        for page in ("Capture", "Previews", "Uploads", "General"):
            # Big enough again for the whole menu.
            user32.SetWindowPos(window.handle, 0, 0, 0, round(800 * scale), round(634 * scale), 0x16)
            time.sleep(0.6)
            names, _, parts = pages_in(t)
            if not names:
                next(part for part in parts if part.name == translated(code, "Open menu") and part.is_shown).click()
                time.sleep(0.6)
                parts = t.app.parts()
            item = next((part for part in parts if part.name == translated(code, page) and part.kind == "list item" and part.is_shown), None)
            true(f"{translated(code, page)} is in the menu: {names}", item)
            item.click()
            time.sleep(0.6)
            user32.SetWindowPos(window.handle, 0, 0, 0, 500, 440, 0x16)
            time.sleep(0.6)
            left, top, right, bottom = client(window.handle)
            for _ in range(6):
                wrong = crowded(t, window)
                true(f"{page} in {code}: {wrong[:4]}", not wrong)
                move((left + right) // 2 if code != "ar" else left + 8, bottom - 6)
                wheel(-4)
                time.sleep(0.3)


# Light and dark

PERSONAL = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"


def set_light(light, tells=True):
    """None takes the setting away."""
    with winreg.CreateKeyEx(winreg.HKEY_CURRENT_USER, PERSONAL, 0, winreg.KEY_ALL_ACCESS) as key:
        for name in ("AppsUseLightTheme", "SystemUsesLightTheme"):
            if light is not None:
                winreg.SetValueEx(key, name, 0, winreg.REG_DWORD, light)
            else:
                try:
                    winreg.DeleteValue(key, name)
                except FileNotFoundError:
                    pass
    if tells:
        answer = ctypes.c_size_t()
        user32.SendMessageTimeoutW(0xFFFF, 0x1A, 0, "ImmersiveColorSet", 2, 500, ctypes.byref(answer))


def is_light_now():
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, PERSONAL) as key:
            return winreg.QueryValueEx(key, "AppsUseLightTheme")[0]
    except OSError:
        return None


def back_of(handle):
    """The color behind the menu, where nothing is."""
    left, _, _, bottom = client(handle)
    return tuple(int(n) for n in pixels(screen((left + 8, bottom - 8, left + 9, bottom - 7)))[0, 0])


def is_near(one, other, by=6):
    return all(abs(a - b) <= by for a, b in zip(one, other))


DARK, LIGHT = (31, 31, 31), (243, 243, 243)


@mine("light and dark change while windows are open", "Changes while the app runs, without a restart (UI/TrayIcon.Windows.cs", "If the Windows mode can't be read, dark is used")
def _(t):
    was = is_light_now()
    try:
        set_light(1)
        begin(t)
        pane = Pane(t, "About", large=False)
        pane.see("How it works", BUTTON).click()
        small = wait("the window of how it works", lambda: next((window for window in t.app.windows() if window.kind == "OddSnapSmall"), None))
        user32.SetWindowPos(small.handle, 0, 0, 0, 0, 0, 0x15)
        user32.SetWindowPos(pane.handle, 0, 1100, 100, 0, 0, 0x15)
        user32.SetForegroundWindow(pane.handle)
        time.sleep(0.6)

        def bright(handle):
            left, top, right, bottom = client(handle)
            return float(numpy.median(pixels(screen((left + 4, top + 4, right - 4, bottom - 4)))))

        for light, wanted in ((1, LIGHT), (0, DARK), (1, LIGHT), (None, DARK)):
            set_light(light)
            wait(f"the settings are {wanted}, not {back_of(pane.handle)}", lambda: is_near(back_of(pane.handle), wanted), 5)
            wait("the page and the other window too", lambda: all((bright(handle) > 128) == (wanted == LIGHT) for handle in (pane.handle, small.handle)), 5)
        t.app.restart()
        pane = Pane(t, large=False)
        true(f"dark after a restart: {back_of(pane.handle)}", is_near(back_of(pane.handle), DARK))
    finally:
        set_light(was)


@mine("the colors are looked at again when the window is used again", "Colors are checked again when the window becomes active")
def _(t):
    was = is_light_now()
    try:
        set_light(1)
        begin(t)
        pane = Pane(t, large=False)
        wait("light", lambda: is_near(back_of(pane.handle), LIGHT))
        # Nobody tells the programs about it.
        set_light(0, tells=False)
        t.page.to_front()
        time.sleep(0.4)
        user32.ShowWindow(pane.handle, 6)
        t.app.run("settings")
        wait("the window is in front", lambda: front() == pane.handle)
        wait(f"dark, not {back_of(pane.handle)}", lambda: is_near(back_of(pane.handle), DARK), 3)
    finally:
        set_light(was)


class Contrast(ctypes.Structure):
    _fields_ = [("size", wintypes.UINT), ("flags", wintypes.DWORD), ("theme", ctypes.c_void_p)]


def set_contrast(on):
    now = Contrast(size=ctypes.sizeof(Contrast))
    user32.SystemParametersInfoW(0x42, now.size, ctypes.byref(now), 0)
    now.flags = now.flags | 1 if on else now.flags & ~1
    user32.SystemParametersInfoW(0x43, now.size, ctypes.byref(now), 2)


@mine("a contrast theme while the window is open", "Turning a contrast theme on or off works at once")
def _(t):
    was = is_light_now()
    try:
        set_light(1)
        begin(t)
        pane = Pane(t, large=False)
        wait("light", lambda: is_near(back_of(pane.handle), LIGHT))

        def of_windows():
            number = user32.GetSysColor(5)
            return number & 255, number >> 8 & 255, number >> 16 & 255

        set_contrast(True)
        wait("Windows has other colors", lambda: not is_near(of_windows(), (255, 255, 255)), 20)
        wait(f"the window has the color of the theme, not {back_of(pane.handle)}", lambda: is_near(back_of(pane.handle), of_windows(), 2), 10)
        set_contrast(False)
        wait("Windows has its own colors", lambda: is_near(of_windows(), (255, 255, 255)), 20)
        wait("the window is light again", lambda: is_near(back_of(pane.handle), LIGHT), 10)
    finally:
        set_contrast(False)
        time.sleep(3)
        set_light(was)


# Sizes

@mine("everything bigger and smaller", "UI scale: 80, 90, 100, 110, 120, 130, 140%, default 100%", "UI scale changes all open windows right away", "UI scale also changes the size and smallest size of windows",
      "Below 760 wide (times the UI scale) the sidebar goes away")
def _(t):
    begin(t)
    pane = Pane(t, "About", large=False)
    pane.see("How it works", BUTTON).click()
    small = wait("the window of how it works", lambda: next((window for window in t.app.windows() if window.kind == "OddSnapSmall"), None))
    time.sleep(0.5)
    # The edge and the title of Windows belong to the size of the settings. The other window is as big as what is in it.
    first, first_small = size_of(win32gui.GetWindowRect(pane.handle)), size_of(client(small.handle))
    pane = Pane(t, "General", large=False)
    shown = "100%"
    how_big = lambda handle: size_of(win32gui.GetWindowRect(handle) if handle == pane.handle else client(handle))
    for place, percent in ((6, 140), (0, 80), (1, 90), (3, 110), (4, 120), (5, 130), (2, 100), (6, 140)):
        scale = percent / 100
        box = pane.see("UI scale", LIST)
        pane.shows(box, shown)
        box.click()
        time.sleep(0.4)
        keys("home", *["down"] * place, "enter", pause=0.03)
        is_saved(t, "UiScale", percent / 100)
        shown = f"{percent}%"
        for handle, begins, name in ((pane.handle, first, "the settings"), (small.handle, first_small, "the other window")):
            wanted = [n * scale for n in begins]
            end = time.time() + 4
            while not all(abs(n - w) <= 12 for n, w in zip(how_big(handle), wanted)):
                if time.time() > end:
                    raise Fail(f"{name} at {shown} is {how_big(handle)}, not {wanted}, from {begins}")
                time.sleep(0.1)
    # The menu goes away at another width now.
    for width, wanted in ((1090, 10), (1040, 0)):
        user32.SetWindowPos(pane.handle, 0, 0, 0, width, 800, 0x16)
        time.sleep(0.6)
        items = [part for part in pane.read() if part.kind == "list item" and part.is_shown and part.name in PAGE_NAMES and part.left < pane.area[0] + 40]
        same(f"pages in the menu at {width}", len(items), wanted)
    user32.SetWindowPos(pane.handle, 0, 0, 0, 200, 200, 0x16)
    time.sleep(0.4)
    w, h = size_of(win32gui.GetWindowRect(pane.handle))
    true(f"{w} x {h} is 700 x 616", abs(w - 700) <= 3 and abs(h - 616) <= 3)


@mine("a window that gets bigger stays on the screen", "A scaled window is kept 12 inside the screen", "Window stays 12 inside the edges of the free screen area")
def _(t):
    begin(t)
    pane = Pane(t, "General", large=False)
    left, top, right, bottom = free_area()
    for x, y in ((right - 830, bottom - 660), (left, top)):
        begin(t)
        pane = Pane(t, "General", large=False)
        user32.SetWindowPos(pane.handle, 0, x, y, 0, 0, 0x15)
        time.sleep(0.4)
        pane.choose("UI scale", "UiScale", [("140%", 1.4, 6)], "100%", is_long=True)
        time.sleep(0.6)
        area = frame(pane.handle)
        room = area[0] - left, area[1] - top, right - area[2], bottom - area[3]
        true(f"the room beside it: {room}", all(n >= 10 for n in room))
        true("it did get bigger", size_of(area)[0] > 1100)


@mine("diagnostic logs stop at once", "Diagnostic logs: on or off, default on, works at once")
def _(t):
    begin(t)
    pane = Pane(t, "About")
    pane.flip("Diagnostic logs", "WriteDiagnosticLogs", False)
    size = lambda: sum(file.stat().st_size for file in (data() / "logs").glob("*.log"))
    time.sleep(0.5)

    def capture(count):
        t.page.to_front()
        t.app.capture()
        drag(300, 300, 420, 380)
        t.file(count=count)
        time.sleep(1)

    capture(1)
    before = size()
    capture(2)
    same("what was written while it is off", size() - before, 0)
    pane = Pane(t, "About")
    pane.flip("Diagnostic logs", "WriteDiagnosticLogs", True)
    before = size()
    capture(3)
    true("something is written again", size() > before)
