"""Text that is read from the screen and translated, codes, colors, and private info that is hidden.

Run by itself this file is a window that shows one picture. What is read or hidden is drawn here, so its place is known.
"""
import win32file
from PIL import ImageDraw, ImageFont

from base import *

READ = {
    "OcrAutoCopyToClipboard": False, "OcrLanguageTag": "auto", "OcrDefaultTranslateFrom": "auto", "OcrDefaultTranslateTo": "auto", "TranslationModel": 2, "GoogleTranslateApiKey": None,
    "SaveHistory": True, "HidePrivateInfo": False, "FindPrivateInfo": False, "PrivateInfoKeywords": None, "ShowCaptureMagnifier": True,
}
COPIES = READ | {"OcrAutoCopyToClipboard": True}
HIDES = READ | {"HidePrivateInfo": True, "FindPrivateInfo": True}
WINDOW = "Text capture"
FOX = "The quick brown fox jumps over 13 lazy dogs"


# What is on the screen

class Shown:
    """A picture over the page. `place` is where it is."""

    def __init__(self, t, picture, at=(300, 200)):
        self.page, self.picture = t.page, picture.convert("RGB")
        self.place = (*at, at[0] + picture.width, at[1] + picture.height)

    def __enter__(self):
        file = WORK / f"shown-{time.time_ns()}.png"
        self.picture.save(file)
        self.process = subprocess.Popen([sys.executable, __file__, str(file), *map(str, self.place[:2])])
        try:
            wait("the picture is on the screen", lambda: is_like(screen(self.place), self.picture, 0), 20)
            self.page.to_front()
        except Exception:
            self.__exit__()
            raise
        return self

    def __exit__(self, *_):
        self.process.kill()
        self.process.wait()


def font(size):
    return ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", size)


def text_picture(rows, size=28, ink=(20, 20, 20), paper=(255, 255, 255), step=1.45):
    """`rows`: a text, or how far it starts from the left and the text. An empty one is an empty line."""
    rows = [row if isinstance(row, tuple) else (0, row) for row in rows]
    letters = font(size)
    high = round(size * step)
    picture = Image.new("RGB", (round(max(left + letters.getlength(text) for left, text in rows)) + 80, len(rows) * high + 60), paper)
    draw = ImageDraw.Draw(picture)
    for n, (left, text) in enumerate(rows):
        draw.text((40 + left, 30 + n * high), text, font=letters, fill=ink)
    return picture


def take(t, how, place):
    t.app.run(how)
    wait("the capture screen", t.app.overlay)
    time.sleep(0.4)
    drag(*place)
    t.app.no_overlay()


def read(t, picture, at=(300, 200)):
    """For when it is copied at once."""
    copy()
    with Shown(t, picture, at) as shown:
        take(t, "text", shown.place)
        return wait("the text is copied", copied_text, 15)


class HeldClipboard:
    """Nobody else can copy meanwhile."""

    def __enter__(self):
        for _ in range(50):
            try:
                return win32clipboard.OpenClipboard()
            except Exception:
                time.sleep(0.05)
        raise Fail("another program keeps the clipboard")

    def __exit__(self, *_):
        win32clipboard.CloseClipboard()


# Reading text

@check("text of several sizes and colors", "Then: \"OCR copied\" with the start of the text", settings=COPIES)
def _(t):
    for size, ink, paper in ((40, (0, 0, 0), (255, 255, 255)), (24, (20, 20, 20), (255, 255, 255)), (28, (225, 230, 240), (25, 30, 60)), (26, (20, 40, 160), (255, 235, 120)), (18, (60, 60, 60), (240, 240, 240))):
        same(f"size {size}, {ink} on {paper}", read(t, text_picture([FOX], size, ink, paper)), FOX)
        same("the message", t.app.message("OCR copied"), FOX)
        same("a window", t.app.windows(WINDOW), [])
        t.app.calm()
    long = [FOX, "Pack my box with five dozen liquor jugs", "Bright vixens jump and dozy fowl quack"]
    same("three lines", read(t, text_picture(long)), "\r\n".join(long))
    same("the start of it", t.app.message("OCR copied"), " ".join(long)[:80].rstrip() + "...")


@check("a window by default, or copied at once", "Text opens in a window by default", "With automatic copy on, text is copied and no window opens; off by default", fresh=True)
def _(t):
    with Shown(t, text_picture([FOX])) as shown:
        take(t, "text", shown.place)
        t.app.window(WINDOW, 15)
        same("the text", t.app.part("Recognized text", window=WINDOW).value, FOX)
        same("the clipboard", clipboard_kinds(), [])
    t.app.calm()
    t.app.start(COPIES)
    same("copied", read(t, text_picture([FOX])), FOX)
    same("a window", t.app.windows(WINDOW), [])


@check("paragraphs and indents", "Blank lines between paragraphs are kept", "Indents are kept, 2 to 8 spaces", settings=COPIES)
def _(t):
    same("two paragraphs", read(t, text_picture(["Dear reader of this page", "this is the first part", "", "And here is the second part", "with one more line"])),
         "Dear reader of this page\r\nthis is the first part\r\n\r\nAnd here is the second part\r\nwith one more line")
    letter = font(28).getlength(FOX) / len(FOX)
    for letters, least, most in ((5, 4, 6), (20, 8, 8)):
        found = read(t, text_picture(["Dear reader of this page", "this is the first part", (letters * letter, "and here is an indented one")]))
        before, _, last = found.rpartition("\r\n")
        spaces = len(last) - len(last.lstrip())
        same("the first lines", before.rstrip(), "Dear reader of this page\r\nthis is the first part")
        same("the last line", last.strip(), "and here is an indented one")
        true(f"{spaces} spaces for {letters} letters", least <= spaces <= most)


@check("nothing to read", "Nothing found: \"No text found\"", settings=COPIES)
def _(t):
    before = len(t.app.history("ocr_entries"))
    with Shown(t, Image.new("RGB", (500, 300), (180, 200, 190))) as shown:
        take(t, "text", shown.place)
        same("the message", t.app.message("OCR", 15), "No text found")
    same("the clipboard", clipboard_kinds(), [])
    same("windows", t.app.windows(WINDOW), [])
    same("history", len(t.app.history("ocr_entries")), before)


@check("texts in history, or not", "Text is saved in History when History is on", settings=COPIES)
def _(t):
    texts = lambda: [row["text"] for row in t.app.history("ocr_entries")]
    read(t, text_picture(["This one is kept"]))
    wait("history has it", lambda: "This one is kept" in texts())
    t.app.start(COPIES | {"SaveHistory": False})
    same("copied", read(t, text_picture(["This one is not"])), "This one is not")
    time.sleep(1.5)
    same("history", "This one is not" in texts(), False)


@check("the clipboard is taken while text is read", "If that copy fails, the text window opens", errors=True, settings=COPIES)
def _(t):
    with Shown(t, text_picture([FOX])) as shown:
        t.app.run("text")
        wait("the capture screen", t.app.overlay)
        time.sleep(0.4)
        with HeldClipboard():
            drag(*shown.place)
            t.app.window(WINDOW, 20)
            same("the text", t.app.part("Recognized text", window=WINDOW).value, FOX)
        same("the clipboard", clipboard_kinds(), [])


# The window with the text

def field(t):
    return t.app.part("Recognized text", window=WINDOW)


def result(t):
    return t.app.part("Translated text", window=WINDOW).value or ""


def open_text(t, text=FOX):
    with Shown(t, text_picture([text])) as shown:
        take(t, "text", shown.place)
        t.app.window(WINDOW, 15)
        wait("the text", lambda: field(t).value == text)
    time.sleep(0.4)
    # The languages and the engine can be changed from here on, so the next check starts OddSnap again.
    t.app.wanted = None


def type_text(t, *lines):
    field(t).click()
    keys("ctrl+a")
    for n, line in enumerate(lines):
        if n:
            keys("enter")
        write(line)
    time.sleep(0.3)


def says(t, text, seconds=10):
    wait(f"the window says {text!r}", lambda: text in t.app.text(WINDOW), seconds)


@check("the text is changed and copied", "Titled \"Text capture\", 520×440, at least 420×400", "Text can be edited", "Shows the number of characters", "\"Copy text\" copies it, with a sound and a message", "Esc closes it (UI/OcrResultWindow", settings=READ)
def _(t):
    open_text(t)
    window = t.app.window(WINDOW)
    same("the inside", win32gui.GetClientRect(window.handle)[2:], (520, 440))
    says(t, f"{len(FOX)} characters")
    field(t).click()
    keys("ctrl+end")
    # Two characters, as in C#.
    write(" and 😀")
    says(t, f"{len(FOX) + 7} characters")
    t.app.press("Copy text", window=WINDOW)
    same("what is copied", wait("a text", copied_text), FOX + " and 😀")
    same("the message", t.app.message("Copied"), FOX + " and 😀")
    true("the window stays", t.app.windows(WINDOW))
    left, top, right, bottom = window.area
    # The edge that can be dragged is outside of what is seen, 8 pixels wide.
    drag(right - 4, bottom - 4, left + 150, top + 150)
    time.sleep(0.4)
    w, h = win32gui.GetClientRect(window.handle)[2:]
    true(f"the smallest is {w} × {h}", 420 <= w <= 440 and 400 <= h <= 440)
    field(t).click()
    keys("esc")
    t.app.no_window(WINDOW)


@check("a text that was made empty", "Empty text: \"Nothing to copy\"", "No text: \"No text to translate.\"", settings=READ)
def _(t):
    open_text(t)
    field(t).click()
    keys("ctrl+a", "delete")
    says(t, "0 characters")
    t.app.press("Copy text", window=WINDOW)
    same("the message", t.app.message("Nothing to copy"), "OCR text is empty.")
    same("the clipboard", clipboard_kinds(), [])
    t.app.press("Translate", window=WINDOW, kind="button")
    says(t, "No text to translate.")


@check("a click elsewhere", "Clicking elsewhere closes it, until text was edited or translated", settings=READ)
def _(t):
    open_text(t)
    click(1750, 950)
    t.app.no_window(WINDOW)
    open_text(t)
    field(t).click()
    keys("ctrl+end", "x")
    click(1750, 950)
    time.sleep(1)
    true("one that was changed stays", t.app.windows(WINDOW))
    t.app.calm()
    open_text(t)
    t.app.press("Translate", window=WINDOW, kind="button")
    says(t, "Error: ")
    click(1750, 950)
    time.sleep(1)
    true("one that was to be translated stays", t.app.windows(WINDOW))


@check("another text while the window is open", settings=READ)
def _(t):
    open_text(t)
    field(t).click()
    keys("ctrl+end", "x")
    with Shown(t, text_picture(["Another text of today"]), (300, 40)) as shown:
        take(t, "text", shown.place)
        wait("the other text", lambda: t.app.windows(WINDOW) and field(t).value == "Another text of today", 15)
    same("windows", len(t.app.windows(WINDOW)), 1)


@check("copying fails", "Failed copy keeps the window open", errors=True, settings=READ)
def _(t):
    open_text(t)
    with HeldClipboard():
        t.app.press("Copy text", window=WINDOW)
        t.app.message("Copy failed", 12)
    true("it is still open", t.app.windows(WINDOW))
    t.app.press("Copy text", window=WINDOW)
    same("and copies now", wait("a text", copied_text), FOX)


# Translating

def choose_language(t, which, typed, name):
    t.app.press(which, window=WINDOW, kind="button")
    wait("the list of languages", lambda: any(part.kind == "list item" and part.is_shown for part in t.app.parts()))
    time.sleep(0.4)
    write(typed)
    t.app.press(name, kind="list item")
    time.sleep(0.4)


def choose_engine(t, name):
    t.app.press("Translation model", window=WINDOW, kind="combo box")
    time.sleep(0.4)
    t.app.press(name, kind="list item")
    time.sleep(0.4)


@check("languages and engines", "Language lists can be filtered by typing (UI/OcrResultWindow", "No match: \"No languages match that filter.\"", "Languages and engine chosen here are remembered", "Local model, Argos, or Google", settings=READ)
def _(t):
    languages = lambda: [part.name for part in t.app.parts() if part.kind == "list item" and part.is_shown and part.name not in engines]
    engines = ["Local model", "Argos (offline)", "Google Translate"]
    open_text(t)
    t.app.press("Translate to", window=WINDOW, kind="button")
    # Only those that can be seen: the list is short.
    wait("a list", lambda: len(languages()) > 3)
    write("ger")
    wait("only German", lambda: languages() == ["German"])
    keys("ctrl+a")
    write("zzz")
    wait("no match", lambda: "No languages match that filter." in t.app.text())
    same("languages", languages(), [])
    keys("ctrl+a")
    write("ger")
    t.app.press("German", kind="list item")
    wait("German is the language", lambda: t.app.settings().get("OcrDefaultTranslateTo") == "de")
    choose_language(t, "Translate from", "fren", "French")
    wait("French is the other one", lambda: t.app.settings().get("OcrDefaultTranslateFrom") == "fr")
    t.app.press("Translation model", window=WINDOW, kind="combo box")
    wait("three engines", lambda: {part.name for part in t.app.parts() if part.kind == "list item"} >= set(engines))
    t.app.press("Argos (offline)", kind="list item")
    wait("Argos is the engine", lambda: t.app.settings().get("TranslationModel") == 0)
    keys("esc")
    t.app.no_window(WINDOW)
    open_text(t)
    text = t.app.text(WINDOW)
    true(f"the next window has them: {text}", "French" in text and "German" in text and "Argos (offline)" in text)


@check("a choice that cannot be saved", "A choice that cannot be saved is put back, with a message", errors=True, settings=READ)
def _(t):
    open_text(t)
    held = win32file.CreateFile(str(DATA / "settings.json"), win32con.GENERIC_READ, win32con.FILE_SHARE_READ, None, win32con.OPEN_EXISTING, 0, None)
    try:
        choose_language(t, "Translate to", "ger", "German")
        says(t, "Target language failed. Previous option restored.")
        t.app.message("Settings save failed")
    finally:
        held.Close()
    text = t.app.text(WINDOW)
    true("the old one is back", "Interface language" in text and "German" not in text)
    same("the file", t.app.settings()["OcrDefaultTranslateTo"], "auto")


@check("engines that are not there", "Errors are shown as \"Error: ...\" in the window", "Without it: \"Google Translate API key not set. Add it in Settings -> OCR.\"", "Not installed: a message says to install it in Settings -> OCR",
       "Argos cannot find the language: \"Pick a source language or use Google Translate.\"", "Google needs the user's own key", fresh=True, settings=READ)
def _(t):
    open_text(t)
    press = lambda: t.app.press("Translate", window=WINDOW, kind="button")
    press()
    says(t, "Error: Open-source local translation is not installed. Install it in Settings -> OCR.")
    choose_engine(t, "Google Translate")
    true("the error is gone with the engine", "Error: " not in t.app.text(WINDOW))
    press()
    says(t, "Error: Google Translate API key not set. Add it in Settings -> OCR.")
    choose_engine(t, "Argos (offline)")
    press()
    says(t, "Error: Argos Translate does not support auto-detect. Pick a source language or use Google Translate.")
    choose_language(t, "Translate from", "germ", "German")
    press()
    says(t, "Error: Argos Translate is not installed. Install it in Settings -> OCR.", 40)
    same("what was translated", result(t), "")


# In place of the packages that take gigabytes. The scripts of OddSnap that use them are the real ones.
FAKES = {
    "translate-local": {
        "ctranslate2.py": '''
import os, time
from types import SimpleNamespace

class Translator:
    def __init__(self, folder, **_):
        self.folder = folder
        with open(os.path.join(folder, "starts.txt"), "a") as file:
            file.write(f"{os.getpid()}\\n")

    def translate_batch(self, batch, target_prefix, **_):
        text = "".join(batch[0])
        once = os.path.join(self.folder, "crashed")
        if "slow" in text:
            time.sleep(60)
        if "always" in text:
            os._exit(3)
        if "once" in text and not os.path.exists(once):
            open(once, "w").close()
            os._exit(3)
        return [SimpleNamespace(hypotheses=[[target_prefix[0][0], *text.upper()]])]
''',
        "langid.py": '''
def classify(text):
    return ("de" if "Guten" in text else "en", 1.0)
''',
        "transformers.py": '''
class AutoTokenizer:
    lang_code_to_token = {code: f"__{code}__" for code in ("en", "de", "fr")}

    @classmethod
    def from_pretrained(cls, *_, **__):
        return cls()

    def encode(self, text):
        return [ord(letter) for letter in text]

    def convert_ids_to_tokens(self, ids):
        return [chr(one) for one in ids]

    def convert_tokens_to_ids(self, tokens):
        return [ord(token) for token in tokens]

    def decode(self, ids, **_):
        return f"{self.src_lang}: " + "".join(chr(one) for one in ids)
''',
    },
    "argos": {
        "argostranslate/__init__.py": "",
        "argostranslate/translate.py": '''
import os
from types import SimpleNamespace

FILE = os.path.join(os.path.dirname(__file__), "installed.txt")

def pairs():
    return [line.split() for line in open(FILE)] if os.path.exists(FILE) else []

def get_installed_languages():
    codes = {code for pair in pairs() for code in pair}
    return [SimpleNamespace(code=code, get_translation=lambda to, code=code: [code, to.code] in pairs()) for code in codes]

def translate(text, from_code, to_code):
    return f"{from_code} {to_code}: {text.upper()}"
''',
        "argostranslate/package.py": '''
import os
from types import SimpleNamespace
from argostranslate.translate import FILE

def update_package_index():
    pass

def get_available_packages():
    return [SimpleNamespace(from_code="de", to_code="fr", download=lambda: "de fr")]

def install_from_path(path):
    with open(FILE, "a") as file:
        file.write(path + "\\n")
''',
    },
}


def have_engine(which):
    """It looks as after installing."""
    root = DATA / which
    if root.exists():
        return root
    source = (HERE.parents[1] / "extras/src/translators.rs").read_text(encoding="utf-8")
    quoted = lambda name: re.findall(r'"([^"]+)"', re.search(rf"const {name}: [^=]+= ([^;]+);", source)[1])
    packages = quoted("LOCAL_PACKAGES" if which == "translate-local" else "ARGOS_PACKAGE")
    subprocess.run([sys.executable, "-m", "venv", "--without-pip", str(root / "env")], check=True, timeout=60)
    for name, text in FAKES[which].items():
        file = root / "env" / "Lib" / "site-packages" / name
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text, encoding="utf-8")
    (root / "env" / ".oddsnap-packages").write_bytes("\n".join(packages).encode())
    if which == "argos":
        (root / "runtime.marker").write_text(packages[0])
        return root
    (root / "m2m100_ct2").mkdir()
    (root / "m2m100_ct2" / "model.bin").write_bytes(bytes(1024 * 1024))
    (root / "tokenizer").mkdir()
    (root / "tokenizer" / "tokenizer_config.json").write_text("{}")
    (root / "runtime.version").write_text(quoted("LOCAL_VERSION")[0])
    return root


def starts():
    """The processes of the local engine, from the first."""
    file = DATA / "translate-local" / "m2m100_ct2" / "starts.txt"
    return [int(line) for line in file.read_text().split()] if file.exists() else []


def runs(process):
    handle = kernel32.OpenProcess(0x1000, False, process)
    if not handle:
        return False
    code = wintypes.DWORD()
    kernel32.GetExitCodeProcess(handle, ctypes.byref(code))
    kernel32.CloseHandle(handle)
    return code.value == 259


def translate(t, *lines, seconds=25):
    """Gives the translation."""
    type_text(t, *lines)
    t.app.press("Translate", window=WINDOW, kind="button")
    return wait("a translation", lambda: result(t), seconds)


@check("a translation and its copy", "Translation is read only and has its own \"Copy result\" button", "Copied translation: \"Copied translation\"", "Line breaks are kept in local translations", "Unknown language: \"Language '...' is not supported by the open-source local model.\"",
       settings=READ)
def _(t):
    have_engine("translate-local")
    open_text(t)
    same("Copy result before", t.app.find("Copy result", window=WINDOW), None)
    translate(t, "Guten Tag", "zweite Zeile")
    t.app.press("Copy result", window=WINDOW)
    text = wait("a text", copied_text)
    same("what is copied", text.replace("\r\n", "\n"), "de: GUTEN TAG\nZWEITE ZEILE")
    same("the message", t.app.message("Copied translation"), "de: GUTEN TAG ZWEITE ZEILE")
    before = result(t)
    t.app.part("Translated text", window=WINDOW).click()
    keys("x", "delete")
    same("it cannot be changed", result(t), before)
    t.app.press("Copy text", window=WINDOW)
    wait("the text itself", lambda: (copied_text() or "").startswith("Guten Tag"))
    choose_language(t, "Translate from", "esper", "Esperanto")
    same("the old translation", result(t), "")
    t.app.press("Translate", window=WINDOW, kind="button")
    says(t, "Error: Language 'eo' is not supported by the open-source local model.", 20)


@check("a translation is stopped", "Translate button becomes Cancel while working", "While translating, the seconds are shown", "Cancelled: \"Translation canceled.\"", "Cancel stops the local engine at once", "Editing the text or changing a language stops and clears the translation", settings=READ)
def _(t):
    have_engine("translate-local")
    open_text(t)

    def is_busy():
        before = len(starts())
        t.app.press("Translate", window=WINDOW, kind="button")
        t.app.part("Cancel", window=WINDOW, kind="button")
        wait("the engine has started", lambda: len(starts()) > before or before and runs(starts()[-1]), 20)
        time.sleep(1)
        return starts()[-1]

    seconds = lambda: [int(n) for n in re.findall(r"\((\d+)s\)", t.app.text(WINDOW))]
    type_text(t, "a slow one")
    process = is_busy()
    first = wait("the seconds", seconds)[0]
    wait("they go on", lambda: seconds() and seconds()[0] >= first + 2)
    t.app.press("Cancel", window=WINDOW, kind="button")
    says(t, "Translation canceled.")
    t.app.part("Translate", window=WINDOW, kind="button")
    wait("the engine has ended", lambda: not runs(process), 4)
    # And by typing.
    process = is_busy()
    field(t).click()
    keys("ctrl+end", "x")
    t.app.part("Translate", window=WINDOW, kind="button")
    same("seconds", seconds(), [])
    wait("the engine has ended again", lambda: not runs(process), 4)
    # Another language can only be chosen when it is done.
    is_busy()
    for name in ("Translate from", "Translate to"):
        true(f"{name} is off meanwhile", t.app.part(name, window=WINDOW, kind="button").has("disabled"))
    t.app.press("Cancel", window=WINDOW, kind="button")
    says(t, "Translation canceled.")
    # What is there already goes with another language, and with another text.
    translate(t, "quick")
    choose_language(t, "Translate to", "ger", "German")
    same("the translation after another language", result(t), "")
    translate(t, "quick")
    field(t).click()
    keys("ctrl+end", "x")
    same("the translation after typing", result(t), "")


@check("the engine stays, and goes again", "Local engine stays loaded for 1 minute, so the next translation is quick", settings=READ)
def _(t):
    have_engine("translate-local")
    open_text(t)
    translate(t, "one")
    process, count = starts()[-1], len(starts())
    time.sleep(20)
    translate(t, "two")
    ended = time.time()
    same("starts", len(starts()), count)
    wait("it ends", lambda: not runs(process), 80, 0.5)
    true(f"after {time.time() - ended:.0f} seconds", 50 < time.time() - ended < 75)


@check("the engine crashes", "A crashed local engine is started again once", errors=True, settings=READ)
def _(t):
    (have_engine("translate-local") / "m2m100_ct2" / "crashed").unlink(missing_ok=True)
    open_text(t)
    translate(t, "before")
    count = len(starts())
    same("one crash is not seen", translate(t, "only once"), "en: ONLY ONCE")
    same("starts", len(starts()), count + 1)
    type_text(t, "always")
    t.app.press("Translate", window=WINDOW, kind="button")
    says(t, "Error: ", 20)
    same("starts of one that always crashes", len(starts()), count + 2)


@check("the engine goes with OddSnap", "Closing or crashing OddSnap ends the local engine", settings=READ)
def _(t):
    have_engine("translate-local")
    for end in (t.app.quit, t.app.stop):
        if not t.app.is_running():
            t.app.start(READ)
        open_text(t)
        translate(t, "hello")
        process = starts()[-1]
        true("it runs", runs(process))
        end()
        wait("the engine has ended", lambda: not runs(process), 5)


@check("Argos gets what it needs", "Argos downloads a language pair the first time it is used", "No such pair: \"No Argos language pack is available for this language pair.\"", settings=READ | {"TranslationModel": 0, "OcrDefaultTranslateFrom": "de", "OcrDefaultTranslateTo": "fr"})
def _(t):
    installed = have_engine("argos") / "env" / "Lib" / "site-packages" / "argostranslate" / "installed.txt"
    installed.unlink(missing_ok=True)
    open_text(t)
    for text in ("eins", "zwei"):
        same("the translation", translate(t, text), f"de fr: {text.upper()}")
        same("what was fetched", installed.read_text().split("\n"), ["de fr", ""])
    choose_language(t, "Translate to", "ital", "Italian")
    t.app.press("Translate", window=WINDOW, kind="button")
    wait("the error", lambda: "Error: " in t.app.text(WINDOW) and "No Argos language pack is available for this language pair." in t.app.text(WINDOW), 20)


# Codes. Each row is a number, and its bits are the dark places.

QR = (29, "1fdc317f 10531241 175a325d 1744105d 1754765d 10403141 1fd5557f eb000 13ff8997 41e97b6 dd3b894 14069f49 1fd0b161 7aed57f 18549335 1e922455 1a765b28 1221db16 18fe2679 198a408c 1ec8f9fe 104d18 1fdd4358 105d6f10 175fd3f8 175b0422 174576b7 104e10bd 1fd933d0")
QR_TEXT = "https://example.com/?q=OddSnap"
LONG_QR = (57, """1fc6db51f9a467f 104bd7a427e2a41 175a359188b5e5d 175653a2b72425d 175a4cd7d89d25d 10556a5c754bc41 1fd55555555557f 1ddafc521d100 17cb094feb6a27c fa416bbda1f315 1051908e8ae26e4
    f3c6b1a7a1b21d df278b52daa4a8 17128c13f12c32c 196e28793f48e4a ca3f411d2357fe 15cdfe86904642 c4892799c3b9 f566a9aa7d056a 13b4333378b79bf 137d44a6e7e4c0a 1030dbd1489d317
    1f70a752c568dde 1d0e60f9ae9d314 1dffdc8e8baaa60 1901e1fbea1eb25 1df1498fcee17f4 7133c9c749bf1c f5cb2e56faab59 151478bc762c31f 1ff232effb485f8 bba7f6a92356cd b66d4dd6900490
    7a1c0e639bd2a8 1e61b70ee7e242b 710e26c38b7a4c dc7f8ecefccd38 16aee19a4897107 7718fd44560db2 1f1d0e329adf3ec 1d5421c34fe8890 1c827a728aacbc5 7555c4c4ec2414 5a87257885925c
    a63e2edbb6a932 f076076122c94f 14ee96adb748528 1f1ef62a5a352dd 440f8fe3009f0 103e3c79bdb1b 1fc6c86d61e0f58 105924f4789fb1c 175bfcffefc4dfa 1754951d4897254 175c2e720558fa0
    104fcf96d2f712c 1fd990080fc4942""")
LONG_TEXT = "A long text in a code: " + " ".join(f"word{n}" for n in range(20, 45))
CODES = [
    ("QR", "QR_CODE", QR_TEXT, *QR),
    ("Aztec", "AZTEC", "This is an example Aztec symbol for Wikipedia.", 23,
     "4c4c90 4265b1 6fb804 601a3f 1d4f0c 3bd29a 7cf52 45ffcb 5380f6 4dbed7 50a2f1 44aab4 ba29c 1fbefd 3580ef 28fff6 347718 202c9c 2ed7af 15d5e4 40402 65aa3 2b1439"),
    ("Data Matrix", "DATA_MATRIX", "Matrix 2026", 16, "aaaa b757 c594 ab35 d4ac bee3 8f58 933f a1bc c7e3 bfa4 ca87 dc2e 82c5 be5a ffff"),
    ("PDF417", "PDF_417", "Hello Google", 120, "ff547abc35061ec9cd0467d5f3fa29 ff547a842c9f9c162e8327eae3fa29 ff5454f02e2313678c7c9543c3fa29 ff54579e218c94f1e8c616bcfbfa29 ff546b8232391fb4cba7c75cc3fa29 ff547d7b20a3d143c83a37afb3fa29"),
    ("Code 128", "CODE_128", "OddSnap-128", 156, "d211da13426dd18525853c9b939b3974cec58eb"),
    ("Code 39", "CODE_39", "ODDSNAP26", 142, "25b5ad2acb565ad655a6d4b5b4acad66a96d"),
    ("Code 93", "CODE_93", "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789", 361, "15ed46934594c962ad164b14d23558a651a5916da6cb59a6cb66ad9669b4ea2948a250a512491542250a9d50abd"),
    ("Codabar", "CODABAR", "515-3/", 82, "24b6a5596a54d655b5a4b"),
    ("ITF", "ITF", "00123456789012", 135, "5571c5d15c77451d1c54571d747174571d"),
    ("EAN-13", "EAN_13", "5901234123457", 95, "5169d9937a7559b642b93a25"),
    ("EAN-8", "EAN_8", "96385074", 67, "516bdeb754ee512e5"),
    ("UPC-A", "UPC_A", "485963095124", 95, "546dd88b5ef55cba4ecdb2e5"),
    ("UPC-E", "UPC_E", "05096893", 51, "5729c5af6e5d5"),
]


def code_picture(wide, rows, dark=(16, 16, 32), light=(240, 240, 232), size=None):
    dots = numpy.array([[int(row, 16) >> wide - 1 - x & 1 for x in range(wide)] for row in rows.split()], bool)
    if len(dots) < 10:
        # Bars, or lines of bars.
        size = size or 2 if wide > 200 else size or 3
        dots = dots.repeat(100 if len(dots) == 1 else 12, axis=0).repeat(size, axis=1)
    else:
        size = size or 6
        dots = dots.repeat(size, axis=0).repeat(size, axis=1)
    return Image.fromarray(numpy.where(numpy.pad(dots, 40)[..., None], dark, light).astype(numpy.uint8))


def scan(t, picture):
    copy()
    with Shown(t, picture) as shown:
        take(t, "scan", shown.place)
        return wait("the text of the code is copied", copied_text, 25)


def reads(name, kind, text, wide, rows):
    @check(f"a code: {name}", f"Reads {name} (", settings=READ)
    def _(t):
        same("what is copied", scan(t, code_picture(wide, rows)), text)
        same("the message", t.app.message("QR Code copied" if kind == "QR_CODE" else "Barcode copied"), text)
        wait("history has it with its kind", lambda: any((row["text"], row["format"]) == (text, kind) for row in t.app.history("code_entries")))


for one in CODES:
    reads(*one)


@check("codes that are turned", "Reads turned codes", settings=READ)
def _(t):
    code_128 = next(one for one in CODES if one[1] == "CODE_128")
    for name, picture, text in (
        ("a QR code a quarter", code_picture(*QR).transpose(Image.Transpose.ROTATE_90), QR_TEXT),
        ("a QR code on its head", code_picture(*QR).transpose(Image.Transpose.ROTATE_180), QR_TEXT),
        ("a QR code a little", code_picture(*QR).rotate(15, Image.Resampling.BICUBIC, True, fillcolor=(240, 240, 232)), QR_TEXT),
        ("a barcode a quarter", code_picture(*code_128[3:]).transpose(Image.Transpose.ROTATE_90), code_128[2]),
        ("a barcode on its head", code_picture(*code_128[3:]).transpose(Image.Transpose.ROTATE_180), code_128[2]),
    ):
        same(name, scan(t, picture), text)
        t.app.calm()


@check("light codes on dark", "Reads light codes on dark", settings=READ)
def _(t):
    same("a QR code", scan(t, code_picture(*QR, dark=(235, 235, 245), light=(25, 25, 30))), QR_TEXT)
    t.app.calm()
    code_128 = next(one for one in CODES if one[1] == "CODE_128")
    same("a barcode", scan(t, code_picture(*code_128[3:], dark=(255, 255, 255), light=(10, 20, 60))), code_128[2])


@check("a long text in a code", "Message \"QR Code copied\" or \"Barcode copied\" with the first 100 letters", "Result is copied at once", "Result is saved in History with its kind", settings=READ)
def _(t):
    true("it is long", len(LONG_TEXT) > 150)
    same("all of it is copied", scan(t, code_picture(*LONG_QR, size=5)), LONG_TEXT)
    same("the message", t.app.message("QR Code copied"), LONG_TEXT[:100] + "...")
    t.app.calm()
    same("a barcode", scan(t, code_picture(*CODES[4][3:])), "OddSnap-128")
    same("its message", t.app.message("Barcode copied"), "OddSnap-128")
    wait("history has both with their kinds", lambda: {(LONG_TEXT, "QR_CODE"), ("OddSnap-128", "CODE_128")} <= {(row["text"], row["format"]) for row in t.app.history("code_entries")})


@check("the message has a clean code", "Message shows a clean new picture of the code", settings=READ)
def _(t):
    # Red on yellow and turned. The new one is black on white.
    picture = code_picture(*QR, dark=(150, 20, 20), light=(250, 220, 60)).rotate(15, Image.Resampling.BICUBIC, True, fillcolor=(250, 220, 60))
    scan(t, picture)
    t.app.message("QR Code copied")
    time.sleep(0.5)
    part = t.app.part("Inline toast preview", "Inline toast preview image", window="OddSnap")
    # Without its round corners. It is small, so thin lines are gray.
    seen = pixels(screen((part.left + 4, part.top + 4, part.right - 4, part.bottom - 4)))
    colorful = int((seen.max(axis=-1) - seen.min(axis=-1)).max())
    true(f"only black, white and gray, not the colors of the old one: {colorful}", colorful < 12)
    light = seen.mean(axis=-1)
    shares = (light < 100).mean(), (light > 180).mean()
    true(f"dark and light shares: {shares[0]:.2f} {shares[1]:.2f}", min(shares) > 0.15)
    # Straight, it has a large dark square in three corners, and not in the last one.
    y, x = numpy.nonzero(light < 100)
    code = light[y.min():y.max() + 1, x.min():x.max() + 1]
    n = max(4, code.shape[0] // 4)
    corners = [float(corner.mean()) for corner in (code[:n, :n], code[:n, -n:], code[-n:, :n])]
    true(f"three corners are dark: {[round(one) for one in corners]}, all of it is {code.mean():.0f}", max(corners) < 150)


@check("no code", "Message \"Reading code...\" while it works", "Nothing: \"No QR/barcode found\"", settings=READ)
def _(t):
    before = len(t.app.history("code_entries"))
    noise = numpy.random.default_rng(3).integers(0, 256, (70, 110, 3), numpy.uint8).repeat(12, axis=0).repeat(12, axis=1)
    # What people have: a text. Nobody waits long for that.
    with Shown(t, text_picture([FOX] * 14), (200, 100)) as shown:
        take(t, "scan", shown.place)
        began = time.time()
        wait("the message that there is no code in a text", lambda: ("Scan", "No QR/barcode found") in t.app.messages(), 20)
        print("     ", f"a text took {time.time() - began:.1f} seconds")
    same("the clipboard", clipboard_kinds(), [])
    same("history", len(t.app.history("code_entries")), before)
    t.app.calm()
    with Shown(t, Image.fromarray(noise), (200, 100)) as shown:
        take(t, "scan", shown.place)
        same("while it works", t.app.message("Scan"), "Reading code...")
        # Squares of noise look like parts of codes everywhere, so this is the slowest that there is. It gives up after 30 seconds.
        # Some of it can be a code by chance, and then that is what it says.
        began = time.time()
        true("OddSnap answers meanwhile", t.app.answers())
        ends = lambda: next((one for one in t.app.messages() if one != ("Scan", "Reading code...")), None)
        try:
            said = wait("an answer for noise", ends, 45)
        except Fail as why:
            raise Fail(f"{why}; it runs: {t.app.is_running()}, copied: {copied_text()!r}, codes: {t.app.history('code_entries')[before:]}")
        print("     ", f"noise took {time.time() - began:.1f} seconds: {said}")
        true(f"what it says: {said}", said == ("Scan", "No QR/barcode found") or said[0] in ("QR Code copied", "Barcode copied"))


@check("the clipboard is taken while a code is read", "If copying fails it says \"QR Code found\" or \"Barcode found\"", errors=True, settings=READ)
def _(t):
    for title, picture, text in (("QR Code found", code_picture(*QR), QR_TEXT), ("Barcode found", code_picture(*CODES[4][3:]), "OddSnap-128")):
        with Shown(t, picture) as shown:
            t.app.run("scan")
            wait("the capture screen", t.app.overlay)
            time.sleep(0.4)
            with HeldClipboard():
                drag(*shown.place)
                same("the message", t.app.message(title, 25), text)
        t.app.calm()


# Colors

def hex_at(x, y):
    r, g, b = pattern((x, y, x + 1, y + 1))[0, 0]
    return f"{r:02X}{g:02X}{b:02X}"


@check("the color under the mouse", "Click takes the colour exactly under the mouse", "Colour is copied as RRGGBB, without #", "Colour is saved in History when History is on", settings=READ)
def _(t):
    colors = lambda: [row["hex"].lstrip("#").upper() for row in t.app.history("color_entries")]
    for x, y in ((777, 555), (778, 555), (3, 700), (1915, 1000)):
        copy()
        t.app.capture("color")
        click(x, y)
        t.app.no_overlay()
        same(f"at {x}, {y}", wait("a color is copied", copied_text).upper(), hex_at(x, y))
        wait("history has it", lambda: hex_at(x, y) in colors())
    t.app.start(READ | {"SaveHistory": False})
    copy()
    t.app.capture("color")
    click(1234, 666)
    same("without history", wait("a color is copied", copied_text).upper(), hex_at(1234, 666))
    time.sleep(1.5)
    same("history", hex_at(1234, 666) in colors(), False)


@check("the lens", "Magnifier shows 11×11 pixels around the mouse", settings=READ)
def _(t):
    x, y = 777, 555
    t.app.capture("color")
    move(x - 30, y)
    move(x, y)
    time.sleep(0.5)
    seen = pixels(screen())
    # Every pixel of the page has its own color, so those that are there often are in the lens.
    often = lambda x, y: int((seen == pattern((x, y, x + 1, y + 1))[0, 0]).all(axis=-1).sum())
    for name, points in (("across", [(x + n, y + 2) for n in range(-7, 8)]), ("down", [(x + 2, y + n) for n in range(-7, 8)])):
        counts = [often(*point) for point in points]
        same(f"which pixels are large, {name} ({counts})", [n - 7 for n, count in enumerate(counts) if count >= 9], list(range(-5, 6)))
    keys("esc")
    t.app.no_overlay()


# Private info

INK, PAPER = (40, 40, 40), (250, 250, 250)


def private_page(rows, size=24):
    """`rows`: each a list of texts. After one that ends with a space the next is right behind it, else it is far away.
    Gives the picture, and for each row the places of its texts."""
    letters = font(size)
    picture = Image.new("RGB", (1100, len(rows) * 62 + 40), PAPER)
    draw = ImageDraw.Draw(picture)
    places = []
    for n, row in enumerate(rows):
        left, found = 40.0, []
        for text in row:
            draw.text((left, 24 + n * 62), text, font=letters, fill=INK)
            found.append(draw.textbbox((left, 24 + n * 62), text.strip(), font=letters))
            left += letters.getlength(text) + (0 if text.endswith(" ") else 60)
        places.append([tuple(round(side) for side in place) for place in found])
    return picture, places


def capture_page(t, picture):
    """What is in the file after a capture of it, and what is copied."""
    before = len(t.files("png"))
    copy()
    with Shown(t, picture, (300, 60)) as shown:
        t.app.capture("capture")
        drag(*shown.place)
        t.app.no_overlay()
        file = t.picture(count=before + 1, seconds=40)
        copied = wait("it is copied", copied_picture, 10)
    true("what is copied is what is saved", is_like(file, copied, 0))
    return file


def is_black(picture, place):
    """The text itself is dark gray, so only a cover is black."""
    left, top, right, bottom = place
    return not pixels(picture)[top:bottom, left:right].any()


def hides(t, rows, stay=()):
    """`rows`: texts before and after the second one, which has to be covered. `stay`: rows where nothing is."""
    picture, places = private_page([*rows, *stay])
    found = capture_page(t, picture)
    wrong, beside = [], []
    for n, (row, boxes) in enumerate(zip([*rows, *stay], places)):
        for i, (text, place) in enumerate(zip(row, boxes)):
            should = n < len(rows) and i == 1
            if should and not is_black(found, place):
                wrong.append(f"{text!r} can be seen")
            # What stands right before it can lose an edge.
            if not should and not text.endswith(" ") and not is_like(found.crop(place), picture.crop(place), 0):
                (beside if n < len(rows) else wrong).append(f"{text!r} is covered")
    same("mistakes", wrong + beside * (len(beside) > MOST_BESIDE), [])
    return found, places


@check("private info stays by default", "Paints over private text in screenshots; off by default", "Finding it by itself is a separate choice; off by default", fresh=True)
def _(t):
    row = ["Mail", "jane.doe@example.com", "today"]
    hides(t, [], [row])
    t.app.start({"HidePrivateInfo": True})
    hides(t, [], [row])
    t.app.start(HIDES)
    hides(t, [row])


@check("private info is painted over", "Finds email addresses", "Finds bank account numbers (IBAN)", "Finds card numbers that pass the check digit", "Finds US social security numbers", "Finds phone numbers", settings=HIDES)
def _(t):
    hides(t, [
        ["Mail", "jane.doe+home@example.co.uk", "today"],
        ["Bank", "DE89 3704 0044 0532 0130 00", "today"],
        ["Card", "4242 4242 4242 4242", "today"],
        ["Number", "078-05-1120", "today"],
        ["Call", "+44 20 7946 0958", "today"],
        ["Call", "(212) 555-0134", "today"],
    ], [["Card", "4242 4242 4242 4241", "today"]])


@check("keys and what follows a password", "Finds known secret keys, such as sk-, ghp_, AKIA", "Finds long random codes of 24 letters or more", settings=HIDES)
def _(t):
    rows = [
        ["Key", "sk-demo-9fK2mQx71LpZ", "today"],
        ["Key", "ghp_4mTz8RwQ2nVb7KxP3sLd", "today"],
        ["Key", "AKIAQX7EXAMPLE4TRNW2", "today"],
        ["Code", "x7Kp2QmZ91vTb4LrWs8NcY3d", "today"],
    ]
    try:
        hides(t, rows, [["Word", "x7Kp2Qm", "today"]])
    except Fail as why:
        t.app.start(COPIES)
        raise Fail(f"{why}; this is what it reads: {read(t, private_page(rows)[0], (300, 60))!r}")


@check("passwords in four languages", "Finds what follows words like password, PIN, token, in English, German, Spanish and French", settings=HIDES)
def _(t):
    rows = [[f"{word}: ", secret, "today"] for word, secret in (
        ("Password", "hunter2"), ("PIN", "4471"), ("Token", "bluebird"), ("Passwort", "geheim77"), ("Contraseña", "flores24"), ("Mot de passe", "soleil99"))]
    try:
        hides(t, rows, [["Passage", "hunter2", "today"]])
    except Fail as why:
        # Which letters it read tells whether the reading or the search is wrong.
        t.app.start(COPIES)
        raise Fail(f"{why}; this is what it reads: {read(t, private_page(rows)[0], (300, 60))!r}")


@check("numbers that are not private", "Leaves dates alone", "Finds public IP addresses; home network ones stay", settings=HIDES)
def _(t):
    hides(t, [["Server", "203.0.113.42", "today"]], [
        ["Made on", "2026-12-06", "today"], ["Made on", "2026-12-06 21:13:05", "today"], ["Made on", "06.12.2026", "today"], ["Router", "192.168.178.1", "today"], ["Router", "10.0.30.41", "today"],
    ])


# So many words next to a private one may be covered with it.
MOST_BESIDE = 0
# Of the height of a text.
MOST_AROUND = 0.6


@check("the cover", "Cover is solid black; the text is really gone", "Cover is a little larger than the text, 20 % of its height", settings=HIDES)
def _(t):
    found, places = hides(t, [["Mail", "jane.doe@example.com", "today"]])
    left, top, right, bottom = places[0][1]
    dark = ~pixels(found).any(axis=-1)
    y, x = numpy.nonzero(dark)
    cover = int(x.min()), int(y.min()), int(x.max()) + 1, int(y.max()) + 1
    true(f"all of {cover} is black", dark[cover[1]:cover[3], cover[0]:cover[2]].all())
    more = [left - cover[0], top - cover[1], cover[2] - right, cover[3] - bottom]
    high = bottom - top
    true(f"{more} pixels more than a text that is {high} high", all(1 <= one <= high * MOST_AROUND for one in more))


@check("names have to be typed in", "Names and street addresses are not found; they must be typed as own words", settings=HIDES)
def _(t):
    rows = [["Name", "Margaret", "today"], ["Street", "Rosewood", "today"]]
    hides(t, [], rows)
    t.app.start(HIDES | {"PrivateInfoKeywords": "Margaret, Rosewood"})
    hides(t, rows)


def own_words(t, words, rows, stay=()):
    # Started again, so that this shows how words are found, whatever was done with the settings before.
    t.app.start(READ | {"HidePrivateInfo": True, "PrivateInfoKeywords": words})
    return hides(t, rows, stay)


@check("own words", "Own words are split by comma, semicolon or new line", "A match covers the whole word", "* in an own word stands for any letters", "Words to hide: comma list, * stands for any characters, default empty", settings=READ)
def _(t):
    own_words(t, "Margaret, Rosewood; Falcon\nwinter", [["Name", "Margaret", "today"], ["Street", "Rosewood", "today"], ["Bird", "Falcon", "today"], ["Place", "midwinterland", "today"]], [["Season", "Summer", "today"]])
    own_words(t, "proj-*, *@corp.example", [["Plan", "proj-lighthouse", "today"], ["Mail", "someone@corp.example", "today"]], [["Plan", "project", "today"], ["Mail", "someone@garden.test", "today"]])


@check("own words with mistakes", "Own words allow 1 wrong letter from 6 letters, 2 from 9", "Own words of 1 or 2 letters only match alone", "Look-alikes such as 0 and o count as the same", settings=READ)
def _(t):
    own_words(t, "Falcon, Bellweather", [["Bird", "Falkon", "today"], ["Name", "Bellwaathor", "today"]], [["Bird", "Falkan", "today"], ["Name", "Bollwaathor", "today"]])
    own_words(t, "an, S0L1D", [["Word", "an", "today"], ["Word", "SOLID", "today"]], [["Word", "banana", "today"]])


@check("own words after the settings were saved", settings=READ)
def _(t):
    t.app.start(READ | {"HidePrivateInfo": True, "PrivateInfoKeywords": "Margaret"})
    row = ["Name", "Margaret", "today"]
    hides(t, [row])
    # Saving makes them unreadable for others in the file, and they still have to work.
    wait("the file has them as a secret", lambda: str(t.app.settings()["PrivateInfoKeywords"]).startswith("dpapi:"))
    hides(t, [row])
    t.app.restart()
    hides(t, [row])


if __name__ == "__main__":
    import tkinter

    from PIL import ImageTk

    user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    file, left, top = sys.argv[1:]
    root = tkinter.Tk()
    root.overrideredirect(True)
    root.attributes("-topmost", True)
    shown = ImageTk.PhotoImage(Image.open(file))
    root.geometry(f"{shown.width()}x{shown.height()}+{left}+{top}")
    tkinter.Label(root, image=shown, borderwidth=0, highlightthickness=0).pack()
    root.mainloop()
