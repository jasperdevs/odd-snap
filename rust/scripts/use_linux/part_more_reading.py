"""Text that is read from the screen, its window and translating there, codes, colors, and private info that is hidden.

Most checks are those of Windows, with the real Tesseract. How it is asked, and what is made of its answers, is seen with a
made-up one that comes first in the PATH of OddSnap. These checks themselves always read with the real one.
"""
import importlib.util

from base import *

# Its helpers, without its checks.
_count = len(CHECKS)
_about = importlib.util.spec_from_file_location("own_more_uploads", HERE / "part_more_uploads.py")
U = importlib.util.module_from_spec(_about)
_about.loader.exec_module(U)
del CHECKS[_count:]
H, S, World, says = U.H, U.S, U.World, U.says

WINDOW = "Text capture"
PYTHON = f"lib/python{sys.version_info[0]}.{sys.version_info[1]}"
AUTO = "Auto (system language)"


# What is on the screen

class Shown:
    """A picture over the page. `place` is where it is."""

    def __init__(self, t, picture, at=(300, 200)):
        self.page, self.picture = t.page, picture.convert("RGB")
        self.place = (*at, at[0] + picture.width, at[1] + picture.height)

    def __enter__(self):
        file = WORK / f"shown-{time.time_ns()}.png"
        self.picture.save(file)
        self.over = Page("picture", "To read", file, "managed")
        try:
            resize(self.over.window, *self.place[:2], *self.picture.size)
            wait("the picture is on the screen", lambda: is_like(screen(self.place), self.picture, 0), 10)
            self.page.to_front()
            true("it stays above the page", is_like(screen(self.place), self.picture, 0))
        except Exception:
            self.__exit__()
            raise
        return self

    def __exit__(self, *_):
        self.over.close()


def alike(what, is_so, wanted):
    """`same`, and what a message says is read from the screen."""
    if isinstance(is_so, Said) and isinstance(wanted, str):
        return true(f"{what}: {str(is_so)!r}, not {wanted!r}", U.is_in(wanted, is_so) >= 0.5)
    same(what, is_so, wanted)


# The window with the text

def choose_language(t, which, typed, name):
    t.app.part(which, window=WINDOW).click()
    time.sleep(0.5)
    S.write(typed)
    time.sleep(0.4)
    wait(f"{name} in the list", lambda: any(part.name == name for part in t.app.parts(WINDOW) if part.kind == "label" and part.is_shown))
    keys("enter")
    time.sleep(0.4)


ENGINES = ["Local model", "Argos (offline)", "Google Translate"]


def choose_engine(t, name):
    t.app.part("Translation model", window=WINDOW, kind="combo box").click()
    time.sleep(0.5)
    keys("home", *["down"] * ENGINES.index(name), "enter")
    time.sleep(0.4)


def have_engine(which):
    """It looks as after installing, whatever other checks left there."""
    root = DATA / which
    if (root / "of these checks").exists():
        return root
    shutil.rmtree(root, ignore_errors=True)
    source = (HERE.parents[1] / "extras/src/translators.rs").read_text(encoding="utf-8")
    quoted = lambda name: re.findall(r'"([^"]+)"', re.search(rf"const {name}: [^=]+= ([^;]+);", source)[1])
    packages = quoted("LOCAL_PACKAGES" if which == "translate-local" else "ARGOS_PACKAGE")
    subprocess.run([sys.executable, "-m", "venv", "--without-pip", str(root / "env")], check=True, timeout=60)
    for name, text in there.FAKES[which].items():
        file = root / "env" / PYTHON / "site-packages" / name
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text, encoding="utf-8")
    (root / "env/.oddsnap-packages").write_text("\n".join(packages), encoding="utf-8")
    if which == "argos":
        (root / "runtime.marker").write_text(packages[0])
    else:
        (root / "m2m100_ct2").mkdir()
        (root / "m2m100_ct2/model.bin").write_bytes(bytes(1024 * 1024))
        (root / "tokenizer").mkdir()
        (root / "tokenizer/tokenizer_config.json").write_text("{}")
        (root / "runtime.version").write_text(quoted("LOCAL_VERSION")[0])
    (root / "of these checks").touch()
    return root


def runs(process):
    try:
        return Path(f"/proc/{process}/stat").read_text().rpartition(")")[2].split()[0] != "Z"
    except OSError:
        return False


# The checks of Windows that are the same here

CODES = ("QR", "Aztec", "Data Matrix", "PDF417", "Code 128", "Code 39", "Code 93", "Codabar", "ITF", "EAN-13", "EAN-8", "UPC-A", "UPC-E")
NAMES = [
    "text of several sizes and colors", "a window by default, or copied at once", "paragraphs and indents", "nothing to read", "texts in history, or not", "a text that was made empty", "a click elsewhere",
    "another text while the window is open", "engines that are not there", "a translation and its copy", "a translation is stopped", "the engine stays, and goes again", "the engine crashes",
    "the engine goes with OddSnap", "Argos gets what it needs", *(f"a code: {name}" for name in CODES), "codes that are turned", "light codes on dark", "a long text in a code", "no code",
    "the color under the mouse", "the lens", "private info stays by default", "private info is painted over", "keys and what follows a password", "passwords in four languages",
    "numbers that are not private", "the cover", "names have to be typed in", "own words", "own words with mistakes", "own words after the settings were saved",
]
_first = len(CHECKS)
there = H.lend("reading", NAMES, Shown=Shown, same=alike, write=S.write, choose_language=choose_language, choose_engine=choose_engine, have_engine=have_engine, runs=runs)
READ, COPIES, HIDES, FOX, QR, QR_TEXT = there.READ, there.COPIES, there.HIDES, there.FOX, there.QR, there.QR_TEXT
take, read, field, open_text, window_says, text_picture, code_picture, private_page, is_black = (
    there.take, there.read, there.field, there.open_text, there.says, there.text_picture, there.code_picture, there.private_page, there.is_black)


def with_own_lines(one):
    """Lines end with one character here."""
    def again(part):
        if isinstance(part, types.CodeType):
            return part.replace(co_consts=tuple(again(inner) for inner in part.co_consts))
        return part.replace("\r\n", "\n") if isinstance(part, str) else part

    act = one.act
    one.act = types.FunctionType(again(act.__code__), act.__globals__, act.__name__, act.__defaults__, act.__closure__)


# What the same checks also show.
ALSO_SHOWN = {
    "a window by default, or copied at once": ["Text: copies it at once or opens the result window, by setting"],
    "nothing to read": ["Text: says so when no text is found"],
    "a code: QR": ["Scan: copies what a QR code or barcode says", "Scan: goes into the history if history is on"],
    "no code": ["Scan: \"No QR/barcode found\" when there is none"],
    "the color under the mouse": ["A click gives the colour under the pointer as RRGGBB"],
}
for _one in CHECKS[_first:]:
    with_own_lines(_one)
    _one.covers = [*_one.covers, *ALSO_SHOWN.get(_one.name, [])]
H.change("Argos gets what it needs", {"Lib": PYTHON})
# It wants an engine that is not installed, and other checks install one.
next(one for one in CHECKS if one.name == "a click elsewhere").fresh = True


# The window

@check("the text is changed and copied", "Titled \"Text capture\", 520×440, at least 420×400", "Opens in the middle of the screen, above other windows", "Text can be edited", "Shows the number of characters", "Esc closes it (UI/OcrResultWindow", settings=READ)
def _(t):
    open_text(t)
    window = t.app.window(WINDOW)
    same("its size", window.size, (520, 440))
    true(f"it is in the middle: {window.area}", abs(window.middle[0] - W // 2) <= 2 and abs(window.middle[1] - 540) <= 30)
    window_says(t, f"{len(FOX)} characters")
    field(t).click()
    keys("ctrl+end")
    # The last one counts as two, as in C#.
    S.write(" and 😀")
    window_says(t, f"{len(FOX) + 7} characters")
    t.app.press("Copy text", window=WINDOW)
    same("what is copied", wait("a text", copied_text), FOX + " and 😀")
    alike("the message", t.app.message("Copied"), FOX + " and")
    # Another window has the keyboard, and this one is still seen.
    click(120, 950)
    wait("the page is in front", lambda: front() == t.page.window)
    order = [one.handle for one in windows_of()]
    true("it is above the page", order.index(window.handle) > order.index(t.page.window))
    x_, y = window.middle
    true("nothing of the page is seen there", not is_near(color_at(x_, y), pattern((x_, y, x_ + 1, y + 1))[0, 0], 4))
    # The window manager keeps to what the window says is its smallest size.
    ask_window(window.handle, "_NET_MOVERESIZE_WINDOW", 1 << 10 | 1 << 11 | 2 << 12, 0, 0, 100, 100)
    time.sleep(0.6)
    w, h = t.app.window(WINDOW).size
    true(f"the smallest is {w} × {h}", 420 <= w <= 440 and 400 <= h <= 440)
    field(t).click()
    keys("esc")
    t.app.no_window(WINDOW)


@check("languages and engines", "Language lists can be filtered by typing (UI/OcrResultWindow", "No match: \"No languages match that filter.\"", "Languages and engine chosen here are remembered", "Local model, Argos, or Google",
       "List of languages plus Auto-detect", settings=READ)
def _(t):
    open_text(t)
    before = {part.path for part in t.app.parts(WINDOW) if part.is_shown}
    labels = lambda: [part.name for part in t.app.parts(WINDOW) if part.kind == "label" and part.path not in before and part.is_shown and part.name and part.name not in ("Translate to", "Translate from")]
    t.app.part("Translate to", window=WINDOW).click()
    wait("a list", lambda: len(labels()) > 20)
    true(f"the first one: {labels()[:3]}", labels()[0] == "Interface language")
    S.write("ger")
    wait("only German", lambda: labels() == ["German"])
    keys("ctrl+a")
    S.write("zzz")
    wait("no match", lambda: labels() == ["No languages match that filter."])
    keys("ctrl+a")
    S.write("ger")
    wait("German again", lambda: labels() == ["German"])
    keys("enter")
    wait("German is the language", lambda: t.app.settings().get("OcrDefaultTranslateTo") == "de")
    t.app.part("Translate from", window=WINDOW).click()
    wait("the other list", lambda: len(labels()) > 20)
    true(f"the first one there: {labels()[:3]}", "Auto-detect" in labels()[:1] and {"English", "French", "Japanese"} <= set(labels()))
    keys("esc")
    time.sleep(0.4)
    true("Esc only closes the list", t.app.windows(WINDOW))
    choose_language(t, "Translate from", "fren", "French")
    wait("French is the other one", lambda: t.app.settings().get("OcrDefaultTranslateFrom") == "fr")
    for name, number in (("Google Translate", 1), ("Argos (offline)", 0), ("Local model", 2), ("Argos (offline)", 0)):
        choose_engine(t, name)
        wait(f"{name} is the engine", lambda: t.app.settings().get("TranslationModel") == number)
    keys("esc")
    t.app.no_window(WINDOW)
    open_text(t)
    text = t.app.text(WINDOW)
    true(f"the next window has them: {text}", "French" in text and "German" in text and "Argos (offline)" in text)


@check("a choice that cannot be saved", "A choice that cannot be saved is put back, with a message", errors=True, settings=READ)
def _(t):
    open_text(t)
    with S.held(DATA / "settings.json", 1):
        choose_language(t, "Translate to", "ger", "German")
        window_says(t, "Target language failed. Previous option restored.")
        t.app.message("Settings save failed")
    text = t.app.text(WINDOW)
    true(f"the old one is back: {text}", "Interface language" in text and "German" not in text.splitlines())
    same("the file", t.app.settings()["OcrDefaultTranslateTo"], "auto")


# Codes

@check("the message has a clean code", "Message shows a clean new picture of the code", "Scan: shows a picture of the code and the first 100 letters", settings=READ)
def _(t):
    # Red on yellow and turned. The new one is black on white.
    picture = code_picture(*QR, dark=(150, 20, 20), light=(250, 220, 60)).rotate(15, Image.Resampling.BICUBIC, True, fillcolor=(250, 220, 60))
    same("what is copied", there.scan(t, picture), QR_TEXT)
    t.app.message("QR Code copied")
    time.sleep(0.5)
    left, top, _, bottom = t.app.corner()[-1].area
    # 44 pixels, without its edge. It is small, so thin lines are gray.
    middle = (top + bottom) // 2
    seen = pixels(screen((left + 20, middle - 18, left + 56, middle + 18)))
    colorful = int((seen.max(axis=-1).astype(int) - seen.min(axis=-1)).max())
    true(f"only black, white and gray, not the colors of the old one: {colorful}", colorful < 12)
    light = seen.mean(axis=-1)
    shares = (light < 100).mean(), (light > 180).mean()
    true(f"dark and light shares: {shares[0]:.2f} {shares[1]:.2f}", min(shares) > 0.15)
    # Straight, it has a large dark square in three corners, and not in the last one.
    y, x_ = numpy.nonzero(light < 100)
    code = light[y.min():y.max() + 1, x_.min():x_.max() + 1]
    n = max(4, code.shape[0] // 4)
    corners = [float(corner.mean()) for corner in (code[:n, :n], code[:n, -n:], code[-n:, :n])]
    true(f"three corners are dark: {[round(one) for one in corners]}, all of it is {code.mean():.0f}", max(corners) < 150)
    t.app.calm()
    same("a long one", there.scan(t, code_picture(*there.LONG_QR, size=5)), there.LONG_TEXT)
    said = t.app.message("QR Code copied")
    true(f"100 letters of it: {said}", U.is_in(there.LONG_TEXT[:100], said) >= 0.5 and not U.is_in(there.LONG_TEXT[104:124], said))


# Colors

def lens_at(seen, x, y):
    """The middle of the square that this pixel of the page is in the lens."""
    down, across = numpy.nonzero((seen == pattern((x, y, x + 1, y + 1))[0, 0]).all(axis=-1))
    true(f"{x}, {y} is large in the lens", len(down) >= 9)
    return float(numpy.median(across)), float(numpy.median(down))


def digits(text):
    return text.upper().replace("O", "0").replace(" ", "")


@check("what the lens says", "Magnifier shows the colour as #RRGGBB", "Magnifier also shows red, green, blue numbers", "The magnifier shows the color as #hex and as red, green, blue", "The lens shows the colour as a code and as red, green, blue", "A round lens of 112 pixels follows the pointer",
       "Message \"Color copied\" with the code and the colour", settings=READ)
def _(t):
    # Places whose codes have only digits, which are read well.
    first, second = (0x274, 0x247), (0x377, 0x244)
    places = []
    t.app.capture("color")
    for x_, y in (first, second):
        move(x_ - 30, y)
        move(x_, y)
        time.sleep(0.5)
        r, g, b = (int(one) for one in pattern((x_, y, x_ + 1, y + 1))[0, 0])
        seen = pixels(screen())
        # Beside the cross in the middle, which hides parts of some.
        ends = [lens_at(seen, x_ + n, y + 3)[0] for n in (-5, 5)]
        across = lens_at(seen, x_, y + 3)[0]
        down = [lens_at(seen, x_ + 3, y + n)[1] for n in (-5, 5)]
        for name, (low, high) in (("wide", ends), ("high", down)):
            # From the middle of the first of 11 to the middle of the last.
            true(f"the lens is {(high - low) * 1.1:.0f} {name}", abs((high - low) * 1.1 - 112) <= 3)
        middle = round(across), round(sum(down) / 2)
        places.append((middle[0] - x_, middle[1] - y))
        below = digits("".join(word for word, _ in words((middle[0] - 54, middle[1] + 60, middle[0] + 54, middle[1] + 114))))
        true(f"#{r:02X}{g:02X}{b:02X} is written below it: {below}", f"{r:02X}{g:02X}{b:02X}" in below)
        true(f"{r}, {g}, {b} too: {below}", re.search(rf"{r}\D?{g}\D?{b}", below))
    true(f"it goes with the pointer: {places}", max(abs(one - other) for one, other in zip(*places)) <= 1)
    click(*second)
    t.app.no_overlay()
    r, g, b = (int(one) for one in pattern((*second, second[0] + 1, second[1] + 1))[0, 0])
    true("the message has the code", f"{r:02X}{g:02X}{b:02X}" in digits(str(t.app.message("Color copied"))))
    left, top, _, bottom = t.app.corner()[-1].area
    middle = (top + bottom) // 2
    same("the color in the message", [tuple(int(part) for part in color_at(left + 16 + at, middle)) for at in (6, 14, 22)], [(r, g, b)] * 3)


@check("the lens at the edge of the screen", "Outside the screen counts as black", settings=READ)
def _(t):
    t.app.capture("color")
    for x_, y, side in ((0, 500, -1), (W - 1, 500, 1)):
        move(x_ - side * 30, y)
        move(x_, y)
        time.sleep(0.5)
        seen = pixels(screen())
        across, down = lens_at(seen, x_, y + 3)
        cells = [seen[round(down), round(across + side * n * 112 / 11)].tolist() for n in range(1, 6)]
        true(f"what is beside the screen: {cells}", max(max(cell) for cell in cells) <= 2)
        lens_at(seen, x_ - side * 5, y + 3)
    keys("esc")
    t.app.no_overlay()


# A made-up Tesseract

READER = WORK / "reader"
STAND = f'''#!{sys.executable}
import json, pathlib, struct, sys, time
began, root = time.time(), pathlib.Path({str(READER)!r})
how = json.loads((root / "how.json").read_text(encoding="utf-8"))
if "--list-langs" in sys.argv:
    print(f"List of available languages in \\"/usr/share\\" ({{len(how['languages'])}}):", *how["languages"], sep="\\n")
    sys.exit()
with open(sys.argv[1], "rb") as file:
    size = list(struct.unpack(">II", file.read(24)[16:]))
asked = root / "asked.txt"
number = len(asked.read_text().splitlines()) + 1 if asked.exists() else 1
time.sleep(how["slow"])
with open(asked, "a") as file:
    file.write(json.dumps({{"with": sys.argv[1:], "size": size, "began": began, "ended": time.time()}}) + "\\n")
if how["fails"]:
    print("Error in pixReadStream: made up", file=sys.stderr)
    sys.exit(1)
rows = ["level page_num block_num par_num line_num word_num left top width height conf text".replace(" ", "\\t"), f"1\\t1\\t0\\t0\\t0\\t0\\t0\\t0\\t{{size[0]}}\\t{{size[1]}}\\t-1\\t"]
for line, words in enumerate(how["lines"], 1):
    for place, (text, left, top, w, h, *wide) in enumerate(words, 1):
        if not wide or wide[0] == size[0]:
            rows.append("\\t".join(map(str, (5, 1, 1, 1, line, place, left, top, w, h, 96, text.replace("NUMBER", str(number))))))
sys.stdout.buffer.write(("\\n".join(rows) + "\\n").encode())
'''


class Tesseract:
    """What OddSnap finds with this name. `lines`: of words, each a text and its left, top, width and height, and at the end
    how wide the picture has to be for it. NUMBER in a text is how many pictures there were."""

    def __init__(self, t, languages=("eng", "osd"), **how):
        self.t, self.how = t, {"languages": list(languages), "slow": 0, "fails": False, "lines": []} | how

    def set(self, **how):
        self.how |= how
        (READER / "how.json").write_text(json.dumps(self.how), encoding="utf-8")

    def __enter__(self):
        self.t.app.stop()
        shutil.rmtree(READER, ignore_errors=True)
        READER.mkdir(parents=True)
        self.set()
        file = WORK / "bin/tesseract"
        file.write_text(STAND, encoding="utf-8")
        file.chmod(0o755)
        return self

    def __exit__(self, *_):
        self.t.app.stop()
        (WORK / "bin/tesseract").unlink()
        # It keeps in mind which languages there are, so the next check starts it again.
        self.t.app.wanted = None

    @property
    def asked(self):
        file = READER / "asked.txt"
        return [json.loads(line) for line in file.read_text().splitlines() if line.endswith("}")] if file.exists() else []

    def wait(self, count, seconds=15):
        return wait(f"{count} pictures to read", lambda: len(self.asked) >= count and self.asked, seconds)


AREA = (300, 300, 700, 500)
HELLO = [[("Hello", 10, 10, 80, 20), ("there", 100, 10, 80, 20)]]


@check("which language is read", "Linux uses Tesseract (", "Auto takes the app language, then English, then the first", "Language order: the chosen one, the app's, English, then the first there is")
def _(t):
    with Tesseract(t, lines=HELLO) as reader:
        for there_are, chosen, own, wanted in (
            (["deu", "eng", "fra", "osd"], "fr", "de", "fra"), (["eng", "fra", "deu", "osd"], "auto", "de", "deu"), (["deu", "eng", "osd"], "it", "fr", "eng"),
            (["deu", "eng", "osd"], "auto", "fr", "eng"), (["osd", "pol", "ces"], "auto", "fr", "pol"),
        ):
            reader.set(languages=there_are)
            t.app.start(COPIES | {"OcrLanguageTag": chosen, "InterfaceLanguage": own})
            before = len(reader.asked)
            copy()
            take(t, "text", AREA)
            same("what is copied", wait("the text", copied_text, 10), "Hello there")
            one = reader.asked[before]
            file, *how = one["with"]
            same(f"how it is asked with {there_are}, {chosen} and {own}", how, ["stdout", "-l", wanted, "--psm", "3", "tsv"])
            same("the size of the picture", one["size"], [400, 200])
            true("the picture is gone afterwards", not Path(file).exists())
            t.app.calm()


KNOWN = {
    "eng": ("en", "English"), "deu": ("de", "German"), "fra": ("fr", "French"), "spa": ("es", "Spanish"), "ita": ("it", "Italian"), "por": ("pt", "Portuguese"), "nld": ("nl", "Dutch"), "pol": ("pl", "Polish"),
    "rus": ("ru", "Russian"), "ukr": ("uk", "Ukrainian"), "tur": ("tr", "Turkish"), "ara": ("ar", "Arabic"), "heb": ("he", "Hebrew"), "fas": ("fa", "Persian"), "hin": ("hi", "Hindi"), "jpn": ("ja", "Japanese"),
    "kor": ("ko", "Korean"), "chi_sim": ("zh-Hans", "Chinese (Simplified)"), "chi_tra": ("zh-Hant", "Chinese (Traditional)"), "ces": ("cs", "Czech"), "dan": ("da", "Danish"), "fin": ("fi", "Finnish"), "ell": ("el", "Greek"),
    "hun": ("hu", "Hungarian"), "nor": ("nb", "Norwegian Bokm\u00e5l"), "ron": ("ro", "Romanian"), "slk": ("sk", "Slovak"), "slv": ("sl", "Slovenian"), "swe": ("sv", "Swedish"), "vie": ("vi", "Vietnamese"), "tha": ("th", "Thai"),
    "ind": ("id", "Indonesian"), "bul": ("bg", "Bulgarian"), "hrv": ("hr", "Croatian"), "srp": ("sr", "Serbian"), "cat": ("ca", "Catalan"), "est": ("et", "Estonian"), "lav": ("lv", "Latvian"), "lit": ("lt", "Lithuanian"),
}


@check("the languages of the system", "Names of 39 Tesseract languages are known", "Linux: knows 39 languages", "Linux: lists only languages that are installed", "Language list shows the languages the system has, and \"Auto (system language)\" first",
       "Settings say how many languages there are", "Language lists can be filtered by typing (UI/Settings")
def _(t):
    same("languages", len(KNOWN), 39)
    named = lambda names: [f"{KNOWN[name][1]} ({KNOWN[name][0]})" for name in names]
    # The last two are no languages that anyone reads.
    with Tesseract(t, lines=HELLO) as reader:
        for names in (["deu", "eng"], list(KNOWN)):
            reader.set(languages=[*names, "osd", "own_letters"])
            t.app.start(READ)
            pane = S.Pane(t, "OCR")
            wait("how many there are", lambda: bare(f"{len(names)} languages available from the system") in bare(t.app.text(SETTINGS)), 10)
            button = pane.see("OCR language", S.BUTTON)
            pane.shows(button, AUTO)
            before = {part.path for part in pane.read() if part.is_shown}
            labels = lambda: [part.name for part in t.app.parts(SETTINGS) if part.kind == "label" and part.path not in before and part.is_shown and part.name and part.name != "OCR language"]
            button.click()
            wait("the list", lambda: len(labels()) > 2)
            time.sleep(0.4)
            same("the first one", labels()[0], AUTO)
            same("the others", sorted(labels()[1:]), sorted(named(names)))
        # By a part of its name, and by its code.
        for typed, wanted in (("norw", "nor"), ("simpl", "chi_sim"), ("japa", "jpn")):
            keys("ctrl+a")
            S.write(typed)
            wait(f"only one for {typed}", lambda: labels() == named([wanted]))
        keys("enter")
        wait("Japanese is saved", lambda: t.app.settings().get("OcrLanguageTag") == "ja")
        t.app.calm()
        take(t, "text", AREA)
        same("what is read", reader.wait(1)[0]["with"][3], "jpn")


@check("a system without Tesseract", "Without Tesseract: \"Text recognition needs Tesseract.\" with the package to install", "Linux uses Tesseract, and says which package to install when missing", errors=True, settings=COPIES)
def _(t):
    t.app.stop()
    take_away("tesseract")
    t.app.launch()
    t.app.wanted = None
    copy()
    take(t, "text", AREA)
    says(t, "OCR error", "OddSnap could not read text from this capture", "Text recognition needs Tesseract", "Install the package tesseract-ocr")
    same("what is copied", copied_text(), None)
    same("windows", t.app.windows(WINDOW), [])
    # It looks again each time, so it needs no new start once there is one.
    put_back()
    t.app.calm()
    same("with one", read(t, text_picture([FOX])), FOX)


@check("text that cannot be read", "Failure: \"OddSnap could not read text from this capture. Try a clearer region, or check Settings -> OCR.\"", errors=True)
def _(t):
    with Tesseract(t, fails=True) as reader:
        t.app.start(COPIES)
        copy()
        take(t, "text", AREA)
        says(t, "OCR error", "OddSnap could not read text from this capture. Try a clearer region, or check Settings -> OCR.")
        true("the log says why", "Error in pixReadStream: made up" in t.new_log())
        same("what is copied", copied_text(), None)
        same("it was asked", len(reader.asked), 1)


@check("small pictures with many strokes are doubled", "Small Chinese, Japanese and Korean pictures, up to 1600 pixels, are doubled")
def _(t):
    with Tesseract(t, ["eng", "jpn", "kor", "chi_sim", "osd"], lines=HELLO) as reader:
        count = 0
        for tag, areas in (("ja", {AREA: [800, 400], (100, 300, 1700, 400): [3200, 200], (100, 300, 1701, 400): [1601, 100]}), ("ko", {AREA: [800, 400]}), ("zh-Hans", {AREA: [800, 400]}), ("en", {AREA: [400, 200]})):
            t.app.start(COPIES | {"OcrLanguageTag": tag})
            for area, wanted in areas.items():
                take(t, "text", area)
                count += 1
                same(f"{tag} and {area}", reader.wait(count)[-1]["size"], wanted)
                wait("the message", lambda: t.app.corner())
                t.app.calm()


def in_a_row(*texts, top=10):
    """Words of one line, from the left."""
    return [(text, 10 + 100 * n, top, 80, 20) for n, text in enumerate(texts)]


@check("the spaces and the order of words", "Extra spaces between Chinese and Japanese characters are removed", "Korean word spaces are kept", "Right-to-left text gets the right word order")
def _(t):
    with Tesseract(t, ["eng", "jpn", "kor", "chi_tra", "ara", "heb", "osd"]) as reader:
        for tag, lines, wanted in (
            ("ja", [in_a_row("\u65e5", "\u672c", "\u8a9e", "OddSnap", "\u3067\u3059", "\u3002")], "\u65e5\u672c\u8a9e OddSnap \u3067\u3059\u3002"),
            ("zh-Hant", [in_a_row("\u622a", "\u5716", "2026", "\u5e74")], "\u622a\u5716 2026 \u5e74"),
            ("ko", [in_a_row("\uc548\ub155", "\uc138\uacc4", "\ub9cc\uc138")], "\uc548\ub155 \uc138\uacc4 \ub9cc\uc138"),
            # From the right: this, Odd Snap, good. Words of other letters keep their own order.
            ("ar", [in_a_row("\u062c\u064a\u062f", "Odd", "Snap", "\u0647\u0630\u0627"), in_a_row("\u062b\u0627\u0644\u062b", "\u062b\u0627\u0646", "\u0623\u0648\u0644", "\u0633\u0637\u0631", top=36)],
             "\u0647\u0630\u0627 Odd Snap \u062c\u064a\u062f\n\u0633\u0637\u0631 \u0623\u0648\u0644 \u062b\u0627\u0646 \u062b\u0627\u0644\u062b"),
            ("he", [in_a_row("\u05e2\u05d5\u05dc\u05dd", "\u05e9\u05dc\u05d5\u05dd")], "\u05e9\u05dc\u05d5\u05dd \u05e2\u05d5\u05dc\u05dd"),
        ):
            reader.set(lines=lines)
            t.app.start(COPIES | {"OcrLanguageTag": tag})
            copy()
            take(t, "text", AREA)
            same(f"what is copied for {tag}", wait("the text", copied_text, 10), wanted)
            t.app.calm()


@check("two texts at once", "One picture is read at a time")
def _(t):
    with Tesseract(t, slow=6, lines=HELLO) as reader:
        t.app.start(COPIES)
        take(t, "text", AREA)
        take(t, "text", (300, 300, 800, 500))
        second = time.time()
        one, other = reader.wait(2, 25)[:2]
        same("both", [one["size"], other["size"]], [[400, 200], [500, 200]])
        true("the second was asked for while the first was read", second < one["ended"] - 0.5)
        true(f"it began {other['began'] - one['ended']:.2f} s after the first ended", other["began"] >= one["ended"])


@check("a long capture is read in pieces", "Long captures are read in strips for searching History")
def _(t):
    with Tesseract(t, lines=[[("partNUMBER", 60, 60, 200, 30)]]) as reader:
        long, small = H.shot("long.png", 60, size=(1000, 6500)), H.shot("small.png", 120, size=(800, 600))
        H.begin(t, long, small, more=READ | {"AutoIndexImages": True})
        H.open_page(t)
        wait("both are read", lambda: all(H.past.readings(t).get(name, {"ocrText": ""})["ocrText"] for name in ("long.png", "small.png")), 40)
        sizes = [one["size"] for one in reader.asked]
        # 700 high and 80 of the next one, with 40 around it.
        same("the pieces", [size for size in sizes if size[0] == 1080], [[1080, min(780, 6500 - top) + 80] for top in range(0, 6500, 700)])
        same("the other pictures", [size for size in sizes if size[0] != 1080], [[800, 600]])
        numbered = [n for n, size in enumerate(sizes, 1) if size[0] == 1080]
        same("the text of all pieces", H.past.readings(t)["long.png"]["ocrText"].split(), [f"part{n}" for n in numbered])


# Private info

def capture(t, place, draws=None):
    """A capture of this place. `draws`: a line on it before."""
    count = len(t.files("png")) + 1
    t.app.capture("capture")
    if draws:
        keys("l")
        drag(*draws)
        keys("enter")
    drag(*place)
    t.app.no_overlay()
    return t.file("png", count=count, seconds=40)


def sent_picture(body):
    start = body.find(b"\x89PNG")
    true("a PNG was sent", start >= 0)
    with Image.open(io.BytesIO(body[start:])) as sent:
        return sent.convert("RGB")


def imgur(got):
    def answer(asked):
        got.append(bytes(asked.body or b""))
        return 200, U.more.said(success=True, data={"link": "https://i.imgur.com/hidden.png", "deletehash": "h"})
    return {"api.imgur.com": answer}


@check("private info is gone before anything gets the picture", "Works before the picture is saved, copied, uploaded or added to History", "Private info is hidden before the file, history, copy or upload", fresh=True)
def _(t):
    got = []
    picture, places = private_page([["Mail", "jane.doe@example.com", "today"]])
    with World(t, imgur(got)) as world:
        U.more.ready(t, U.more.IMGUR, top=HIDES | {"AutoUploadScreenshots": True, "AutoIndexImages": False}, ImgurClientId="my id")
        copy()
        with Shown(t, picture, (300, 60)) as shown:
            with Image.open(capture(t, shown.place)) as file:
                true("it is covered in the file", is_black(file.convert("RGB"), places[0][1]))
            body = wait("the upload", lambda: next((one for one in got if one), None), 20)
        true("it is covered in what was sent", is_black(sent_picture(body), places[0][1]))
        same("other servers", world.elsewhere, [])
        row = wait("history has it", lambda: t.app.history())[0]
        with Image.open(row["file_path"]) as kept:
            true("it is covered in history", is_black(kept.convert("RGB"), places[0][1]))
        # The link takes the place of the copied picture, so once more without an upload.
        t.app.start(HIDES)
        copy()
        with Shown(t, picture, (300, 60)) as shown:
            capture(t, shown.place)
            true("it is covered in what is copied", is_black(wait("it is copied", copied_picture, 10).convert("RGB"), places[0][1]))


@check("private info in a sticker stays", "Not used for stickers", fresh=True)
def _(t):
    got = []

    def answer(asked):
        got.append(bytes(asked.body or b""))
        return U.more.ONLINE["api.remove.bg"]

    picture, _ = private_page([["Mail", "jane.doe@example.com", "today"]])
    with World(t, {"api.remove.bg": answer}):
        U.more.stickers(t, U.more.REMOVE_BG, **HIDES)
        with Shown(t, picture, (300, 60)) as shown:
            t.app.capture("sticker")
            drag(*shown.place)
            t.app.no_overlay()
            body = wait("it is sent", lambda: next((one for one in got if one), None), 30)
    true("nothing is covered", is_like(sent_picture(body), picture, 2))


@check("private text that could not be looked for", "If it fails: \"Private info was not hidden\", and the picture is not uploaded", "If private words could not be checked, the capture is not uploaded and a message says so",
       "Drawings are not kept when the check for private text failed", errors=True, fresh=True)
def _(t):
    got, drawings = [], lambda: list((DATA / "drawings").glob("*.drawing"))
    with World(t, imgur(got)), Tesseract(t, fails=True) as reader:
        U.more.ready(t, U.more.IMGUR, top=HIDES | {"AutoUploadScreenshots": True, "AutoIndexImages": False, "ShowCaptureMagnifier": False}, ImgurClientId="my id")
        capture(t, AREA, draws=(330, 340, 600, 340))
        says(t, "Private info was not hidden", "OddSnap could not read the text in this screenshot, so it was not uploaded. Check it before you share it.")
        time.sleep(4)
        same("uploads", len(got), 0)
        same("drawings that are kept", drawings(), [])
        true("it was asked", reader.asked)
        # The same with a reader that works.
        reader.set(fails=False)
        t.app.calm()
        page_now = page_picture(AREA)
        capture(t, AREA, draws=(330, 340, 600, 340))
        body = wait("an upload", lambda: next((one for one in got if one), None), 20)
        true("with the line", not is_like(sent_picture(body), page_now, 40))
        wait("the drawings are kept", drawings)


@check("private text is read at two sizes", "Text is read twice, enlarged 2 and 2.5 times, to miss less")
def _(t):
    picture, places = private_page([["Name", "Margaret", "today"]])
    w, h = picture.size
    sizes = [[round((side + 80) * scale) for side in (w, h)] for scale in (2, 2.5)]
    left, top, right, bottom = places[0][1]
    with Tesseract(t) as reader, Shown(t, picture, (300, 60)) as shown:
        t.app.start(READ | {"HidePrivateInfo": True, "PrivateInfoKeywords": "Margaret"})
        for scale, (wide, _) in zip((2, 2.5), sizes):
            # Only at this size it finds the word.
            place = [round(side * scale) for side in (left + 40, top + 40, right - left, bottom - top)]
            reader.set(lines=[[("Margaret", *place, wide)]])
            before = len(reader.asked)
            with Image.open(capture(t, shown.place)) as found:
                found = found.convert("RGB")
            asked = [one["size"] for one in reader.asked[before:before + 2]]
            true(f"the sizes it is read at: {asked}, not {sizes}", len(asked) == 2 and all(abs(a - b) <= 1 for one, other in zip(asked, sizes) for a, b in zip(one, other)))
            true(f"found at {scale} times is enough", is_black(found, places[0][1]))
            true("the word before it stays", is_like(found.crop(places[0][0]), picture.crop(places[0][0]), 0))
            t.app.calm()


@check("private info under a drawing that is deleted", "Changeable drawings kept for later are covered too", "Private text hidden by OddSnap is also hidden in the kept drawings", fresh=True, settings=HIDES | {"ShowCaptureMagnifier": False})
def _(t):
    picture, places = private_page([["Mail", "jane.doe@example.com", "today"], ["Nothing to see in this row"]])
    left, top, right, bottom = places[0][1]
    middle = 60 + (top + bottom) // 2
    with Shown(t, picture, (300, 60)) as shown:
        # Over the address, so that the drawing covers it at first.
        # Longer than the address: what covers that is above the line, and without an end of it nothing would change later.
        file = capture(t, shown.place, draws=(300 + left, middle, 300 + right + 60, middle))
    wait("the drawings are kept", lambda: list((DATA / "drawings").glob("*.drawing")), 10)
    e = Editor(t, file)
    to_front(e.window.handle)
    before = file.read_bytes()
    # Its end is not covered. No key picks all drawings, so the line is clicked there.
    with Image.open(file) as saved_:
        color = saved_.convert("RGB").getpixel((right + 40, middle - 60))
    keys("v")
    # Between the bars of the editor, which have this color too.
    left_, top_, right_, bottom_ = e.window.area
    place = left_, top_ + 100, right_, bottom_ - 80
    line = wait("the line in the editor", lambda: box_of(screen(place), color, 6))
    click(place[0] + line[2] - 12, place[1] + (line[1] + line[3]) // 2)
    time.sleep(0.2)
    keys("delete")
    time.sleep(0.3)
    keys("ctrl+s")
    wait("it is saved without the line", lambda: file.read_bytes() != before, 12)
    time.sleep(0.3)
    with Image.open(file) as after:
        true("the address is still covered", is_black(after.convert("RGB"), places[0][1]))
