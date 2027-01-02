"""More of recordings: other ways to start them, the bar and the countdown, formats, sound, what goes wrong, the window that edits
them, and fitting into a size.

Many checks are those of Windows. The window for editing is drawn here and cannot be read, so `Films` knows it: its buttons are
in two rows of a fixed order, and what is written on them and beside them is read from the screen.
"""
import contextlib
import importlib.util
import tempfile

from base import *


@contextlib.contextmanager
def apart():
    """Parts of Windows and of here have the same names. What comes in is forgotten again, so each part finds its own."""
    before = {name: one for name, one in sys.modules.items() if name.startswith("part_")}
    groups = [(one, one.group) for one in CHECKS if hasattr(one, "group")]
    try:
        yield
    finally:
        for one, group in groups:
            one.group = group
        for name in [name for name in sys.modules if name.startswith("part_")]:
            del sys.modules[name]
        sys.modules.update(before)


def private(name):
    """Another part of here, for what it knows and without its checks."""
    count = len(CHECKS)
    with apart():
        about = importlib.util.spec_from_file_location(f"own_{name}", HERE / f"part_{name}.py")
        module = importlib.util.module_from_spec(about)
        about.loader.exec_module(module)
    del CHECKS[count:]
    return module


own, over, past = private("recording"), private("more_overlay"), private("more_history")
Spot, is_blue, Clock = over.Spot, over.is_blue, own.Clock

EDITING, SMALLER = "Edit recording", "Make smaller"
SPEEDS = ["0.5×", "Normal", "1.25×", "1.5×", "2×", "4×", "8×"]
SIZES = ["Any size", *(f"Up to {n} MB" for n in (1, 5, 10, 25, 50, 100, 500))]
UNCHANGED = "Saving failed. The recording is unchanged."


# Reading

def read(area, how=7, letters=None):
    """One line of words there, or several with 6."""
    picture = ImageOps.autocontrast(screen(area).convert("L"))
    if numpy.asarray(picture).mean() < 128:
        picture = ImageOps.invert(picture)
    picture = ImageOps.expand(picture.resize((picture.width * 4, picture.height * 4), Image.LANCZOS), 40, 255)
    file = io.BytesIO()
    picture.save(file, "PNG")
    only = ["-c", f"tessedit_char_whitelist={letters}"] if letters else []
    done = subprocess.run(["tesseract", "stdin", "stdout", "--psm", str(how), "-l", "eng", *only], input=file.getvalue(), capture_output=True, timeout=60, env=os.environ | {"OMP_THREAD_LIMIT": "2"})
    return " ".join(done.stdout.decode("utf-8", "replace").split())


def likeness(one, other):
    return difflib.SequenceMatcher(None, bare(one), bare(other), autojunk=False).ratio()


def is_said(text, wanted):
    """Whether these words have that sentence in them. In a long one a letter can be wrong."""
    text, wanted = bare(text), bare(wanted)
    same_ones = difflib.SequenceMatcher(None, wanted, text, autojunk=False).get_matching_blocks()
    return sum(block.size for block in same_ones if block.size > 1) >= 0.94 * len(wanted)


class Label(str):
    """What is on a button or a row, where a sign like × is read as something else, and an icon before it as a letter."""

    def __eq__(self, other):
        mine, wanted = (str.lower(one).replace("×", "").replace("x", "").translate(str.maketrans("oil|", "0111")) for one in (self, other))
        mine, wanted = bare(mine), bare(wanted)
        return mine == wanted or len(wanted) > 2 and mine.endswith(wanted) and len(mine) - len(wanted) <= 2

    def __ne__(self, other):
        return not self == other

    __hash__ = str.__hash__

    def split(self, *_):
        return [self]


# The window for editing

class Films:
    """`App`, which also knows the window for editing recordings and its two menus."""

    def __init__(self, app):
        object.__setattr__(self, "app", app)

    def __getattr__(self, name):
        return getattr(self.app, name)

    def __setattr__(self, name, value):
        setattr(self.app, name, value)

    def row(self, area, y, count):
        """The buttons of a row, from the left. Their faces are another gray than the window, also when they are off."""
        left, _, right, _ = area
        seen = pixels(screen((left, y + 4, right, y + 5)))[0]
        is_face = numpy.concatenate([[0], (abs(seen - seen[6]).max(axis=-1) > 2).astype(int), [0]])
        ends = numpy.flatnonzero(numpy.diff(is_face))
        found = [(left + int(a), y, left + int(b), y + 32) for a, b in zip(ends[::2], ends[1::2]) if b - a >= 34]
        return found if len(found) == count else None

    def places(self):
        """The buttons of the window for editing, by what they are for. None when it is not drawn completely."""
        there = self.app.windows(EDITING)
        if not there:
            return None
        left, top, right, bottom = area = there[-1].area
        above, below = self.row(area, bottom - 176, 7), self.row(area, bottom - 52, 5)
        if not above or not below:
            return None
        return dict(zip(("play", "split", "remove", "speed", "captions", "undo", "redo", "delete", "size", "close", "new", "save"), above + below))

    def drawn_button(self, name):
        there = self.app.windows(EDITING)
        if name == "Timeline":
            left, _, right, bottom = there[-1].area
            return Spot((left + 24, bottom - 136, right - 24, bottom - 72))
        places = self.places()
        if places is None:
            return None
        which = {"Play": "play", "Pause": "play", "Split": "split", "Remove part": "remove", "Put part back": "remove", "Speed": "speed", "Captions": "captions", "Undo": "undo", "Redo": "redo",
                 "Delete": "delete", "Keep as is": "close", "Cancel": "close", "Save as new": "new", "Save": "save"}.get(name, "size" if name in SIZES else None)
        if which is None:
            # Something beside the captions.
            left, top, right, bottom = there[-1].area
            place = find_words(name, words((right - 330, top + 10, right - 10, bottom - 60)))
            return Spot(place) if place else None
        left, top, right, bottom = area = places[which]
        seen = pixels(screen((left + 6, top + 8, right - 6, bottom - 6)))
        if which == "play":
            # Two bars have nothing between them.
            middle, back = seen.shape[1] // 2, seen[0, 0]
            is_pause = bool((abs(seen[:, middle - 1:middle + 1] - back).max(axis=-1) < 60).all())
            if is_pause != (name == "Pause"):
                return None
        if which == "remove" and ("back" in read((left + 6, top, right - 4, bottom)).lower()) != (name == "Put part back"):
            return None
        if which == "close" and ("keep" in read((left + 4, top, right - 4, bottom)).lower()) != (name == "Keep as is"):
            return None
        if which == "size" and Label(read((left + 30, top, right - 4, bottom))) != name:
            return None
        # What cannot be pressed is only a little darker, or lighter, than its face.
        is_off = (seen.max(axis=(0, 1)) - seen.min(axis=(0, 1))).max() < 160
        return Spot(area, is_off=not is_blue(left + 6, top + 16) if which == "save" else is_off)

    def find(self, *names, window=None, kind=None):
        if window == EDITING:
            return next(filter(None, map(self.drawn_button, names)), None) if self.app.windows(EDITING) else None
        return self.app.find(*names, window=window, kind=kind)

    def part(self, *names, window=None, kind=None, seconds=8.0):
        if window == EDITING:
            return wait(f"a part {' or '.join(names)}", lambda: self.find(*names, window=window), seconds, 0.12)
        return self.app.part(*names, window=window, kind=kind, seconds=seconds)

    def press(self, *names, window=None, kind=None, seconds=8.0):
        if window != EDITING:
            return self.app.press(*names, window=window, kind=kind, seconds=seconds)
        part = self.part(*names, window=window, seconds=seconds)
        part.click()
        time.sleep(0.3)
        return part

    def menu(self):
        """The menu with the speeds or the sizes, and what is in it."""
        cards = {one.handle for one in self.app.corner()}
        for one in reversed(self.app.windows("OddSnap")):
            names = {len(names) * 32 + 8: names for names in (SPEEDS, SIZES)}.get(one.size[1])
            if one.kind == "free" and one.handle not in cards and names and 60 <= one.size[0] <= 400:
                return one.area, names
        return None

    def rows(self):
        found = self.menu() if self.app.windows(EDITING) else None
        if not found:
            return self.app.rows()
        (left, top, right, _), names = found
        # Without the tick at the left. In the speeds a 4 alone is easily taken for a letter.
        letters = "0123456789.xNormal" if names is SPEEDS else None
        return [SimpleNamespace(name=Label(read((left + 34, top + 6 + 32 * n, right - 6, top + 34 + 32 * n), letters=letters))) for n in range(len(names))]

    def choose(self, name):
        (left, top, right, _), names = wait("the menu", self.menu, 5)
        click((left + right) // 2, top + 4 + 32 * names.index(name) + 16)
        time.sleep(0.4)


def with_films(act):
    return lambda t: act(Tools(**vars(t) | {"app": Films(getattr(t.app, "app", t.app))}))


def mine(name, *covers, **how):
    """`check`, with `Films` in place of the app."""
    add = check(name, *covers, **how)

    def dressed(act):
        add(with_films(act))
        return act
    return dressed


def seconds_of(text):
    """Such as 0:04.0, also when a dot was not seen. As it should be written, or None."""
    digits = re.sub(r"\D", "", text)
    if re.fullmatch(r"\d+:\d\d:\d\d", text):
        return text
    # A minute has two digits for its seconds, and one after the dot.
    return f"{int(digits[:-3])}:{digits[-3:-1]}.{digits[-1]}" if len(digits) >= 4 and int(digits[-3]) < 6 else None


def status(t):
    """What the window for editing says beside its buttons, such as "0:04.0 of 0:06.0 · 28 KB"."""
    places = t.app.places()
    if places is None:
        return ""
    area = places["size"][2] + 4, places["size"][1] - 6, places["close"][0] - 4, places["size"][3] + 6
    text = ""
    for letters in (None, "0123456789:.ofKMB "):
        text = text or read(area, 6)
        now = read(area, 7, letters) if letters else text
        found = re.search(r"([\dOo:.,]{4,})\s*of\s*([\dOo:.,]{4,})(.*)", now)
        if found:
            new, old = (seconds_of(part.replace("O", "0").replace("o", "0").replace(",", ".")) for part in found.groups()[:2])
            size = re.search(r"([\d.]+)\s*([KM]B)", found[3])
            if new and old:
                return f"{new} of {old} · {size[1]} {size[2]}" if size else f"{new} of {old} · ?"
    done = re.search(r"saving\D{0,3}(\d{1,3})", text.lower())
    if done:
        return f"Saving, {done[1]}%"
    return UNCHANGED if likeness(text, UNCHANGED) > 0.85 else text


def card_of(t):
    """The preview of a recording."""
    return wait("the preview", lambda: next((one for one in reversed(t.app.corner()) if one.size[1] >= 100), None), 9)


def press_on_preview(t, name):
    left, _, right, bottom = card_of(t).area
    move((left + right) // 2, bottom - 130)
    time.sleep(0.4)
    click({"Edit": (left + right) // 2, SMALLER: left + 64}[name], bottom - 90)


def edited(t, clip=None, press="Edit"):
    """Opens the window with this film: a recording is made, and its file gets it. Returns the file."""
    film.show_buttons(t)
    film.record(t)
    film.stop(t)
    file = film.saved(t)
    if clip:
        shutil.copyfile(clip, file)
    press_on_preview(t, press)
    if press == "Edit":
        t.app.window(EDITING, 15)
        t.app.part("Play", window=EDITING, seconds=12)
        time.sleep(0.5)
    return file


def of_ffmpeg(t):
    """What the FFmpeg that OddSnap started was asked for, by its number."""
    found = subprocess.run(["pgrep", "-P", str(t.app.process.pid), "ffmpeg"], capture_output=True, text=True).stdout.split()
    asked = {}
    for number in found:
        with contextlib.suppress(OSError):
            asked[int(number)] = Path(f"/proc/{number}/cmdline").read_bytes().replace(b"\0", b" ").decode(errors="replace")
    return asked


def kill_ffmpeg(t):
    found = wait("FFmpeg runs", lambda: of_ffmpeg(t), 5)
    for number in found:
        with contextlib.suppress(ProcessLookupError):
            os.kill(number, signal.SIGKILL)


def program(folder, text):
    """A made-up FFmpeg."""
    folder.mkdir(parents=True, exist_ok=True)
    file = folder / "ffmpeg"
    file.write_text(f"#!/bin/sh\n{text}\n", encoding="utf-8")
    file.chmod(0o755)
    return file


def start_with(t, path):
    """These folders come first. The next check gets the usual ones again."""
    t.app.stop()
    t.app.launch(PATH=f"{path}:{t.app.environment()['PATH']}")
    t.app.wanted = None


def with_little_ffmpeg(t):
    """The first one in the PATH cannot make H.264."""
    program(WORK / "little", 'case "$*" in *-encoders*) echo " V..... mpeg4  MPEG-4 part 2";; *) exit 1;; esac')
    start_with(t, WORK / "little")


def without_ffmpeg(t):
    """Only that one is there."""
    t.app.stop()
    take_away("ffmpeg")
    with_little_ffmpeg(t)


@contextlib.contextmanager
def own_ffmpeg(t, before=""):
    """One in the folder of OddSnap, as after its own download. It writes down what it is asked for, and does it, except for `before`."""
    asked = WORK / "asked.txt"
    asked.unlink(missing_ok=True)
    real = true("FFmpeg", shutil.which("ffmpeg"))
    file = program(DATA, f'echo "$*" >> {asked}\n{before}\nexec {real} "$@"')
    try:
        t.app.stop()
        t.app.launch()
        t.app.wanted = None
        yield lambda: asked.read_text(encoding="utf-8", errors="replace") if asked.exists() else ""
    finally:
        file.unlink()


def on_preview(t, title, seconds=8):
    return t.app.message(title, seconds)


NAMES = [
    "the shortcut for GIF", "the window under the mouse is light", "the number of the countdown", "things can be got ready during the countdown", "clicks and keys in a GIF, and large ones",
    "a part in the middle is removed", "something is always left", "handles and splits are dragged", "speeds", "undo and redo", "steps of one picture", "playing",
    "playing skips what is removed, at its speed", "a largest size", "Esc while it saves", "the sound of a film", "the accurate model", "Make smaller", "closing Make smaller",
    "a new recording is cut, and that is what is copied", "the editor is closed halfway", "a new one over the limit gets smaller",
]
_first = len(CHECKS)
with apart():
    film = borrow("recording", NAMES, Clock=Clock, edited=edited, status=status, without_ffmpeg=without_ffmpeg, kill_ffmpeg=kill_ffmpeg, on_preview=on_preview)
for _one in CHECKS[_first:]:
    _one.act = with_films(_one.act)
    if _one.name == "undo and redo":
        _one.name = "undo and redo in a recording"
    if _one.name == "clicks and keys in a GIF, and large ones":
        _one.covers.append("Same on Mac and Linux (OddSnap.Desktop/Capture/Recording.cs:48")

PLAIN, ADJUST, COUNT, EDITOR, CLICKS, AREA, CLOCK, WIDE, SIX = (getattr(film, name) for name in "PLAIN ADJUST COUNT EDITOR CLICKS AREA CLOCK WIDE SIX".split())
bar, record, stop, saved, short, chooser, about, videos, pictures, moments, clocks, made, first, sum_of, is_long, is_on, new_one, counting, number = (
    getattr(film, name) for name in "bar record stop saved short chooser about videos pictures moments clocks made first sum_of is_long is_on new_one counting number".split())
GIF = PLAIN | {"RecordingFormat": 0, "GifFps": 15}
LARGE = lambda: made("large noise.mp4", 12, (1280, 720), noise=True, codec=("-c:v", "libx264", "-preset", "ultrafast", "-crf", "34"))
without = lambda settings, *names: {name: value for name, value in settings.items() if name not in names}


def row_of(file):
    """What history has of this file."""
    return [row for row in App.now.history() if row["file_path"] == str(file)]


def film_of(name, frames, fps, *how):
    """A film of these pictures. Made only once."""
    file = WORK / name
    if file.exists():
        return file
    h, w = frames[0].shape[:2]
    part = file.with_name(f"making-{name}")
    codec = how or ("-c:v", "libx264", "-crf", "12", "-pix_fmt", "yuv420p")
    process = subprocess.Popen(["ffmpeg", "-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{w}x{h}", "-r", str(fps), "-i", "-", *codec, str(part)], stdin=subprocess.PIPE)
    for frame in frames:
        process.stdin.write(frame.astype(numpy.uint8).tobytes())
    process.stdin.close()
    same("ffmpeg", process.wait(), 0)
    part.rename(file)
    return file


def one_color(w, h, color):
    return numpy.full((h, w, 3), color, numpy.uint8)


def noises(w, h, count):
    dice = numpy.random.default_rng(3)
    some = [dice.integers(0, 256, (h, w, 3), numpy.uint8) for _ in range(12)]
    return [some[n % 12] for n in range(count)]


# Other ways to start and stop

@mine("Record on the bar, in the quick toolbar and in the menu", "Record button in the capture bar starts, or stops a running recording", "Record in the quick toolbar and tray menu does the same",
      "Tray menu has \"Stop recording\" while recording", "Tray menu has \"Pause\" or \"Resume\" while recording", "Pressing Record stops a running recording, else starts one", settings=PLAIN)
def _(t):
    def on_bar():
        t.app.capture()
        tool("Record")

    def in_toolbar():
        quick = over.Quick(t, way=lambda: t.app.run("toolbar"))
        quick.click(over.USUAL_ACTIONS.index("Record"))

    for n, press in enumerate((on_bar, in_toolbar, lambda: t.app.tray("Record"))):
        press()
        wait("the formats of a recording", lambda: format_places().get("WebM"), 6)
        drag(*AREA)
        wait("the bar of the recording", lambda: bar(t.app), 10)
        time.sleep(1)
        if n < 2:
            press()
        else:
            same("the first rows", [row.name for row in t.app.app.rows()][:2], ["Stop recording", "Pause"])
            t.app.tray("Pause")
            t.app.part("Resume", window="OddSnap")
            t.app.tray("Resume")
            t.app.part("Pause", window="OddSnap")
            t.app.tray("Stop recording")
        wait("the bar is gone", lambda: not bar(t.app), 5)
        film.is_from(first(saved(t)), 400, 300)
        t.app.calm()
    same("the menu when nothing runs", [row.name for row in t.app.app.rows() if "Stop" in row.name or "Pause" in row.name], [])


@mine("the icon in the panel while recording", "Tray icon is drawn as recording while recording", settings=PLAIN)
def _(t):
    def red():
        found = numpy.asarray(t.app.icon_picture()).astype(int)
        return int(((abs(found[..., :3] - (239, 68, 68)).max(axis=-1) < 30) & (found[..., 3] > 200)).sum())

    same("red before", red(), 0)
    record(t)
    wait("a red dot", lambda: red() > 5, 4)
    t.app.tray_click()
    wait("the bar is gone", lambda: not bar(t.app), 5)
    saved(t)
    wait("no red dot", lambda: red() == 0, 4)
    same("a capture screen", t.app.overlay(), None)


@mine("a recording as it is at first", "MP4 is the default", "Video frame rate is 60 by default", "Record shortcut is Alt+Shift+R by default", "Default record shortcut key is R with the usual capture keys", "The record shortcut stops a running recording",
      "Same shortcut stops a running recording and saves it", "With none, recording starts at once", fresh=True, settings=without(PLAIN, "RecordingFormat", "RecordingFps", "RecordingQuality", "ToolHotkeys"))
def _(t):
    chooser(t)
    drag(300, 200, 1700, 1000)
    began = time.time()
    wait("the bar", lambda: bar(t.app), 5)
    true("it records", t.app.find_drawn("Stop", window="OddSnap"))
    true(f"after {time.time() - began:.1f} seconds", time.time() - began < 2.5)
    time.sleep(1)
    keys("alt+shift+r")
    wait("the bar is gone", lambda: not bar(t.app), 5)
    file = saved(t)
    found = about(file)
    same("the file, its pictures a second and its size", (file.name, round(found["fps"]), found["size"]), ("shot.mp4", 60, (1400, 800)))
    nothing = t.app.overlay()
    same("a new screen to choose", nothing, None)


# Choosing

def format_places():
    """The buttons for the formats at the top of the screen to choose an area, by what is read on them."""
    said = words((W // 2 - 360, 12, W // 2 + 360, 64))
    return {name: place for name in ("GIF", "MP4", "WebM", "MKV") for place in [find_words(name, said)] if place}


@mine("only one screen to choose at a time", "Only one capture or recording choice at a time", settings=PLAIN)
def _(t):
    chooser(t)
    keys("alt+shift+s")
    keys("alt+shift+t")
    time.sleep(0.6)
    same("capture screens", len([one for one in t.app.windows("OddSnap") if one.size == (W, H)]), 1)
    true("it is still for a recording", format_places().get("WebM"))
    keys("esc")
    t.app.no_overlay()
    film.nothing_was_made(t)


@mine("the screen to choose an area", "Full screen picture opens to choose the area", settings=PLAIN)
def _(t):
    with Page("plain", "Behind", "#c83214", "400x300+500+250"):
        chooser(t)
        same("the whole screen", t.app.overlay().area, (0, 0, W, H))
        before = screen((540, 300, 860, 520))
    # That window is closed now, and the picture still has it.
    time.sleep(0.5)
    same("it is a picture", differs(before, screen((540, 300, 860, 520))), 0)
    keys("esc")
    t.app.no_overlay()
    true("the window is gone in truth", differs(before, screen((540, 300, 860, 520))) > 0.9)


@mine("the words and the place of the formats", "Bar sits top middle of the monitor with the mouse", "With window finding off the hint is \"Drag to select recording area\"", "Bar shows format buttons in the order GIF, MP4, WebM, MKV", settings=PLAIN | {"WindowDetection": 0})
def _(t):
    before = screen()
    chooser(t)
    move(300, 800)
    time.sleep(0.3)
    left, top, right, bottom = over.box(before, (W // 2 - 500, 0, W // 2 + 500, 90), 40) or true("the bar", False)
    said = words((W // 2 - 360, 12, W // 2 + 360, 64))
    places = format_places()
    keys("esc")
    t.app.no_overlay()
    true(f"it is in the middle: {left} to {right}", abs((left + right) / 2 - W / 2) <= 6)
    true(f"at the top: {top} to {bottom}", 10 <= top <= 20 and 50 <= bottom <= 70)
    text = " ".join(word for word, _ in said)
    true(f"it says {text!r}", find_words("Drag to select recording area", said) and "click a window" not in text.lower())
    same("the formats", sorted(places, key=lambda name: places[name][0]), ["GIF", "MP4", "WebM", "MKV"])


@mine("a click on a format", "Click a format button to switch format", "Switching format counts for this recording only; the setting stays", "Switching format also switches frame rate, file, sounds and camera to that format", settings=PLAIN | {"GifFps": 10})
def _(t):
    for name in ("WebM", "GIF"):
        with Clock(t):
            chooser(t)
            left, top, right, bottom = wait("the formats", lambda: format_places().get(name), 5)
            click((left + right) // 2, (top + bottom) // 2)
            time.sleep(0.3)
            true("it is still open", t.app.overlay())
            drag(300, 200, 1100, 700)
            wait("the bar", lambda: bar(t.app), 10)
            time.sleep(2)
            stop(t)
            file = saved(t)
        if name == "WebM":
            same("the file", (file.suffix, about(file)["codec_name"]), (".webm", "vp9"))
        else:
            step = float(numpy.median(numpy.diff(moments(file))))
            true(f"{file.name}, {step:.3f} seconds for a picture", file == CAPTURES / "shot.gif" and 0.09 <= step <= 0.12)
        same("the setting", t.app.settings()["RecordingFormat"], 1)
        t.app.calm()
    same("the next one", short(t).suffix, ".mp4")


@mine("the pointer over the formats", "Mouse becomes a hand over the format buttons", settings=PLAIN)
def _(t):
    true("this screen can say how the pointer looks", x().has_extension("XFIXES"))
    from Xlib.ext import xfixes
    xfixes.query_version(x())

    def shape():
        now = xfixes.get_cursor_image(x(), root())
        return now.width, now.height, tuple(now.cursor_image)

    chooser(t)
    places = format_places()
    move(900, 700)
    time.sleep(0.3)
    beside = shape()
    found = []
    for name in ("GIF", "WebM"):
        left, top, right, bottom = true(name, places.get(name))
        move((left + right) // 2, (top + bottom) // 2)
        time.sleep(0.3)
        found.append(shape())
    move(900, 700)
    time.sleep(0.3)
    same("beside them it is as before", shape(), beside)
    true("another one over them, the same for both", found[0] != beside and found[0] == found[1])
    keys("esc")


@mine("the formats are gone while dragging", "Format bar hides while dragging", settings=PLAIN)
def _(t):
    chooser(t)
    move(300, 900)
    time.sleep(0.2)
    # Below the title bar of the page.
    place = W // 2 - 360, 24, W // 2 + 360, 60
    page = pixels(page_picture(place))
    true("the formats are there", format_places().get("MP4"))
    drag(*AREA, release=False)
    time.sleep(0.2)
    during = pixels(screen(place))
    keys("esc")
    mouse_up()
    t.app.no_overlay()
    # What is there without the bar is all of one darkness.
    share = float((during * page).sum() / (page * page).sum())
    off = abs(during - page * share).mean()
    true(f"only what is below, {share:.2f} as light: {off:.1f} away", off < 4)


@mine("a click records a window, also when the hand shakes", "Click chooses the window under the mouse", "A move under 3 pixels counts as a click, not a drag", settings=PLAIN)
def _(t):
    with Page("plain", "To record", "#c83214", "400x300+500+250"):
        for by in (0, 2):
            t.page.to_front()
            page = next(one for one in windows_of() if one.title == "To record")
            to_front(page.handle)
            chooser(t)
            move(704, 400)
            time.sleep(0.5)
            move(700, 400), mouse_down(), move(700 + by, 400), mouse_up()
            wait("the bar", lambda: bar(t.app), 10)
            time.sleep(0.8)
            stop(t)
            picture = first(saved(t))
            h, w = picture.shape[:2]
            true(f"{w} x {h} is that window with its title", 398 <= w < 440 and 310 <= h < 360)
            true("it is all there", (abs(picture[-280:-20, 20:380].astype(int) - (200, 50, 20)).max(axis=-1) < 14).mean() > 0.99)
            t.app.calm()


@mine("the lens for choosing", "Magnifier follows the mouse when that setting is on")
def _(t):
    for on in (True, False):
        t.app.start(PLAIN | {"WindowDetection": 0, "ShowCrosshairGuides": False, "ShowCaptureMagnifier": on})
        t.page.to_front()
        before = screen()
        chooser(t)
        # There the lines of the page have colors that no lens beside them has by chance.
        for at in ((700, 500), (1100, 700)):
            over.point_at(*at)
            same(f"a lens at {at} with {on}", over.has_lens(before, *at), on)
        same("one at the first place still", over.has_lens(before, 700, 500), False)
        keys("esc")
        t.app.no_overlay()


@mine("another window comes above the screen to choose", "Area screen is put back above other windows every 100 ms", settings=PLAIN)
def _(t):
    chooser(t)
    move(300, 900)
    # One that the window manager does not have can be above everything, and nothing can be done about it.
    with Page("plain", "Above", "#c83214", "300x200+1200+700", "managed", "free") as page:
        other = next(one for one in windows_of() if one.title == "Above")
        for _ in range(3):
            object_of(other.handle).configure(stack_mode=X.Above)
            x().sync()
            wait("the screen to choose is above it", lambda: not is_near(color_at(1300, 800), (200, 50, 20)), 1.5, 0.03)
            time.sleep(0.2)
    to_front(t.app.overlay().handle)
    keys("esc")
    t.app.no_overlay()


# Changing the area first

@mine("handles of a recording's area", "Handles on 4 corners and 4 sides", "Side handles are hidden on small areas", settings=ADJUST | {"WindowDetection": 0, "ShowCaptureMagnifier": False})
def _(t):
    for area, middles in ((AREA, True), ((900, 600, 965, 665), False), ((900, 600, 966, 666), True)):
        chooser(t)
        drag(*area)
        t.app.part("Record", seconds=5)
        move(300, 900)
        time.sleep(0.3)
        seen = pixels(screen())
        left, top, right, bottom = area
        middle = left + (right - left) // 2, top + (bottom - top) // 2
        has = lambda spots: [bool((seen[y - 1:y + 2, at - 1:at + 2].min(axis=-1) > 235).all()) for at, y in spots]
        same("handles at the corners", has([(left + 1, top + 1), (right - 2, top + 1), (left + 1, bottom - 2), (right - 2, bottom - 2)]), [True] * 4)
        same(f"in the middle of the sides of {right - left} x {bottom - top}", has([(middle[0], top + 1), (middle[0], bottom - 2), (left + 1, middle[1]), (right - 2, middle[1])]), [middles] * 4)
        same("a quarter along the side", has([(left + (right - left) // 4 + 2, top + 1)]), [False])
        keys("esc")
        t.app.no_overlay()


@mine("the size on the bar, and its button Record", "Bar shows width × height live", "Record button starts recording", settings=ADJUST)
def _(t):
    def says():
        # The size is left of the blue button.
        _, (left, top, _, bottom), button, _ = wait("the bar beside the area", t.app.area_bar, 5)
        return re.findall(r"\d+", read((left + 6, top + 4, button[0] - 6, bottom - 4)))

    chooser(t)
    drag(*AREA)
    wait("240 x 160", lambda: says() == ["240", "160"], 4)
    drag(640, 460, 700, 520, release=False)
    try:
        wait("300 x 220 while the mouse is down", lambda: says() == ["300", "220"], 4)
    finally:
        mouse_up()
    t.app.press("Record")
    wait("the bar of the recording", lambda: bar(t.app), 10)
    time.sleep(1)
    stop(t)
    same("the size of the film", about(saved(t))["size"], (300, 220))


# The bar and the countdown

def words_on_bar(t, right):
    """The bar left of its buttons, which begin this far from its right end."""
    area = wait("the bar", lambda: bar(t.app), 5).area
    return read((area[0] + 6, area[1] + 5, area[2] - right, area[3] - 5))


@mine("what the bar says", "Bar says \"Get ready\" with a \"Start now\" button", "Bar with a red dot and Stop, Pause and Discard buttons", "Bar shows elapsed time as mm:ss", "While paused the bar says \"Paused mm:ss\"", settings=COUNT)
def _(t):
    button = counting(t)
    said = " ".join(word for word, _ in words(bar(t.app).area))
    true(f"before: {said!r}", find_words("Get ready", [(word, (0, 0, 1, 1)) for word in said.split()]))
    button.click()
    t.app.part("Stop", window="OddSnap", seconds=6)
    began = time.time()
    red = pixels(screen(bar(t.app).area))
    true("a red dot", ((red[..., 0] > 200) & (red[..., 1] < 90) & (red[..., 2] < 90)).sum() > 20)
    for at, name in ((92, "Stop"), (56, "Pause"), (20, "Discard")):
        area = bar(t.app).area
        before = {one.handle for one in t.app.windows()}
        move(area[2] - at - 1, area[3] - 20), move(area[2] - at, area[3] - 20)
        tip = wait(f"the tip of {name}", lambda: next((one for one in t.app.windows() if one.handle not in before), None), 4)
        time.sleep(0.2)
        said = read(tip.area, 6)
        true(f"the tip of {name} is {said!r}", name.lower() in said.lower())
        move(900, 900)
        wait("the tip is gone", lambda: tip.handle not in [one.handle for one in t.app.windows()], 4)

    def is_now(text, seconds):
        found = re.search(r"(\d\d)\D?(\d\d)\D*$", text.replace("O", "0").replace("o", "0"))
        return found and found[1] == "00" and abs(int(found[2]) - seconds) < 2

    text, now = words_on_bar(t, 112), time.time() - began
    true(f"it says {text!r} after {now:.1f} seconds", is_now(text, now))
    t.app.press("Pause", window="OddSnap")
    ended = time.time() - began
    move(900, 900)
    time.sleep(0.4)
    text = words_on_bar(t, 112)
    true(f"while paused: {text!r} after {ended:.1f} seconds", "paused" in text.lower() and is_now(text, ended))
    time.sleep(1.5)
    true("the clock stands still", is_now(words_on_bar(t, 112), ended))
    t.app.press("Discard", window="OddSnap")
    wait("the bar is gone", lambda: not bar(t.app), 5)


@mine("how long it counts down", "Countdown choices: none, 3, 5 or 10 seconds")
def _(t):
    for seconds in (0, 3, 5, 10):
        t.app.start(PLAIN | {"RecordingCountdownSeconds": seconds})
        t.page.to_front()
        starts = lambda: t.app.log().count("perf.recording.start")
        before = starts()
        chooser(t)
        drag(*AREA)
        began = time.time()
        wait("it records", lambda: starts() > before, seconds + 5, 0.05)
        took = time.time() - began
        true(f"{took:.1f} seconds with {seconds}", seconds - 0.3 <= took < seconds + 1.8)
        t.app.press("Discard", window="OddSnap")
        wait("the bar is gone", lambda: not bar(t.app), 5)


@mine("the circle with the number", "Number circle is always dark", settings=COUNT)
def _(t):
    for is_dark in (False, True):
        t.desktop.set_dark(is_dark)
        counting(t)
        left, top, right, bottom = true("the number", number(t, AREA)).area
        face = pixels(screen((left + 8, top + 34, left + 14, top + 46)))
        true(f"dark with a {'dark' if is_dark else 'light'} desktop: {face.mean():.0f}", face.max() < 90)
        digits = pixels(screen((left + 16, top + 16, right - 16, bottom - 16)))
        true("a light number on it", (digits.min(axis=-1) > 180).sum() > 60)
        keys("esc")
        wait("the bar is gone", lambda: not bar(t.app), 3)


@mine("the number is not in the film", "Number is never in the recording", settings=PLAIN | {"RecordingCountdownSeconds": 3})
def _(t):
    counting(t)
    true("the number is there", number(t, AREA))
    wait("it records", lambda: not number(t, AREA), 8, 0.03)
    time.sleep(1.2)
    stop(t)
    for picture in pictures(saved(t)):
        true("only the page is in it", abs(picture[4:-4, 4:-4].astype(int) - pattern(AREA)[4:-4, 4:-4]).mean() < 6)


@mine("around a recording", "Border lies outside the area, so it is not in the recording", "Clicks go through the darkness", "Other captures do not show the darkness", settings=PLAIN)
def _(t):
    began = record(t)
    click(1300, 800)
    heard = wait("the page hears the click", lambda: t.page.heard(began, "press"))
    same("where", (heard[0]["x"], heard[0]["y"]), (1300, 800))
    edge = pixels(screen((394, 296, 646, 466)))
    is_red = (edge[..., 0] > 200) & (edge[..., 1] < 90) & (edge[..., 2] < 90)
    # There is one pixel between the line and the area.
    true("a red line around it", is_red[1:3, 10:-10].all() and is_red[-5:-3, 10:-10].all())
    # With the line, the bar and what is dark in it.
    place = 350, 250, 900, 700
    t.app.capture()
    t.take(place)
    same("another capture", place_of(t.picture()), place)
    true("it still records", bar(t.app))
    stop(t)
    file = Path(wait("the video", lambda: [name for name in copied_files() if name.endswith(".mp4")], 40)[0])
    for picture in pictures(file)[::8]:
        true("the outermost pixels are the page", max(abs(part.astype(int) - there).mean() for part, there in ((picture[0], pattern(AREA)[0]), (picture[-1], pattern(AREA)[-1]), (picture[:, 0], pattern(AREA)[:, 0]))) < 25)


# Formats

@mine("the colors of a recording", "Colours are marked as HD colours, so white, black and red look right in players", settings=PLAIN)
def _(t):
    wanted = [(255, 255, 255), (0, 0, 0), (230, 20, 20), (20, 200, 40), (30, 60, 220)]
    painted = WORK / "five.png"
    Image.fromarray(numpy.repeat(numpy.array(wanted, numpy.uint8), 100, axis=0)[None].repeat(100, axis=0)).save(painted)
    with Page("picture", "Colors", painted, "managed"):
        true("the colors are there", [color_at(350 + n * 100, 350) for n in range(5)] == wanted)
        file = short(t, (300, 300, 800, 400))
    found = about(file)
    same("how they are marked", [found.get(name) for name in ("color_space", "color_primaries", "color_transfer")], ["bt709"] * 3)
    picture = first(file)
    for n, color in enumerate(wanted):
        got = picture[40:60, n * 100 + 40:n * 100 + 60].reshape(-1, 3).mean(axis=0)
        true(f"{color} is {got.round()}", abs(got - color).max() < 8)


@mine("codecs and their quality", "MP4 and MKV use H.264, quality 15", "WebM uses VP9, quality 22", "Video is always made by the processor; there is no graphics card encoder or choice",
      "Record shortcut starts choosing an area in the format from settings")
def _(t):
    for number_, ending, codec, encoder, quality in ((1, "mp4", "h264", "libx264", 15), (3, "mkv", "h264", "libx264", 15), (2, "webm", "vp9", "libvpx-vp9", 22)):
        t.app.start(PLAIN | {"RecordingFormat": number_})
        t.page.to_front()
        record(t)
        line = " ".join(wait("FFmpeg", lambda: of_ffmpeg(t), 5).values())
        time.sleep(0.5)
        stop(t)
        file = saved(t)
        same("the kind of file", file.suffix, f".{ending}")
        same(f"what is in the {ending}", about(file)["codec_name"], codec)
        found = re.search(r"-c:v (\S+) .*?-crf (\d+)", line)
        same(f"what makes the {ending}", found and (found[1], int(found[2])), (encoder, quality))
        if encoder == "libx264":
            inside = re.search(rb"x264 - core.*?crf=([\d.]+)", file.read_bytes(), re.S)
            same("the quality that is written in the file", inside and float(inside[1]), 15.0)


@mine("which FFmpeg is used", "Own download is used first; the one of the system only if it can make H.264", settings=PLAIN)
def _(t):
    without_ffmpeg(t)
    keys("alt+shift+r")
    t.app.message("Video recording needs FFmpeg")
    same("the screen to choose", t.app.overlay(), None)
    t.app.calm()
    with own_ffmpeg(t) as asked:
        same("the kind of file", short(t).suffix, ".mp4")
        true("it is the one of OddSnap", "libx264" in asked())
    # One that is not good enough does not hide a good one behind it.
    t.app.stop()
    put_back()
    with_little_ffmpeg(t)
    same("the kind of file again", short(t).suffix, ".mp4")


# GIF

@mine("the colors of a GIF", "Colours are chosen for this recording, up to 256", "Has no sound", settings=GIF | {"RecordDesktopAudio": True})
def _(t):
    # The page has many thousands of colors, in every area others.
    area = (520, 260, 680, 380)
    file = short(t, area)
    same("the kind of file", file.suffix, ".gif")
    same("sound", about(file)["sound"], None)
    colors = {tuple(color) for picture in pictures(file)[:3] for color in picture.reshape(-1, 3).tolist()}
    true(f"{len(colors)} colors", 64 < len(colors) <= 256)
    page = pattern(area)
    # With the usual 6 x 6 x 6 colors of the web nearly everything would be 15 away.
    all_of_them = numpy.array(sorted(colors))
    away = numpy.sqrt(((page[::4, ::4].reshape(-1, 1, 3) - all_of_them[None]) ** 2).sum(axis=-1)).min(axis=1)
    off = page.reshape(-1, 3) // 51 * 51 + 25
    usual = numpy.sqrt(((page.reshape(-1, 3) - off) ** 2).sum(axis=-1))
    true(f"they fit this area: {away.mean():.1f} away, and {usual.mean():.1f} with the same ones for all", away.mean() < 0.75 * usual.mean())


@mine("a GIF without FFmpeg", "Built-in GIF maker is used without FFmpeg", "Built-in GIF maker on Mac and Linux", "GIF made with the built-in maker repeats forever", "Without FFmpeg, the format buttons cannot switch format", settings=PLAIN)
def _(t):
    without_ffmpeg(t)
    with Clock(t):
        chooser(t, "gif")
        same("other formats", [name for name in format_places() if name != "GIF"], [])
        keys("tab")
        drag(*CLOCK)
        wait("the bar", lambda: bar(t.app), 10)
        time.sleep(2.5)
        same("an FFmpeg", of_ffmpeg(t), {})
        stop(t)
        file = saved(t)
    same("the file", file.name, "shot.gif")
    data = file.read_bytes()
    where_ = data.find(b"NETSCAPE2.0")
    true("it repeats", where_ > 0)
    same("how often", data[where_ + 13:where_ + 15], b"\0\0")
    late = [film.when(n) - at for at, n in clocks(file)]
    true(f"{len(late)} pictures at the right time", len(late) > 10 and max(late) - min(late) < 0.4)


GIF_FOLDERS = lambda: [one for one in Path(tempfile.gettempdir()).glob("oddsnap_gif_*") if one.is_dir()]


@mine("where a GIF waits", "Pictures wait in a lossless file on disk, so long GIFs do not fill the memory", settings=GIF)
def _(t):
    before = set(GIF_FOLDERS())
    with Clock(t):
        record(t, CLOCK)
        began = time.time()
        folder = wait("a folder for it", lambda: [one for one in GIF_FOLDERS() if one not in before])[0]
        size = lambda: sum(file.stat().st_size for file in folder.iterdir())
        # FFmpeg writes a larger piece at a time, and this small picture makes little.
        wait("something is on the disk", lambda: size() > 1000, 40)
        early = size()
        wait("it grows", lambda: size() > early, 40)
        line = " ".join(of_ffmpeg(t).values())
        true(f"nothing is lost in it: {line[-300:]}", "-qp 0" in line and "rgb" in line)
        # There have to be enough pictures to count.
        time.sleep(max(0, began + 7 - time.time()))
        stop(t)
        file = saved(t)
    true("a GIF", file.suffix == ".gif" and len(pictures(file)) > 60)
    wait("the folder is gone", lambda: not folder.exists(), 5)


@mine("what a crash left", "Temporary folders left by a crash are removed after 1 day", settings=GIF)
def _(t):
    t.app.stop()
    place = Path(tempfile.gettempdir())
    old, new, other = place / "oddsnap_gif_old-one", place / "oddsnap_gif_new-one", place / "another_gif_old-one"
    try:
        for folder, hours in ((old, 25), (new, 23), (other, 25)):
            folder.mkdir(exist_ok=True)
            (folder / "frames.mkv").write_bytes(b"1")
            for one in (folder / "frames.mkv", folder):
                os.utime(one, (time.time() - hours * 3600,) * 2)
        t.app.start(GIF)
        wait("the old one is gone", lambda: not old.exists(), 10)
        same("the others", (new.exists(), other.exists()), (True, True))
    finally:
        for folder in (old, new, other):
            shutil.rmtree(folder, ignore_errors=True)


# Sound

def tone_of(file):
    """The loudest tone in the middle of its sound."""
    raw = numpy.frombuffer(film.tell("ffmpeg", "-v", "error", "-i", file, "-ac", "1", "-ar", "48000", "-f", "s16le", "-"), numpy.int16).astype(float)
    true(f"{len(raw) / 48000:.1f} seconds of sound", len(raw) > 60000)
    part = raw[len(raw) // 2 - 24000:len(raw) // 2 + 24000]
    true(f"it can be heard: {abs(part).mean():.0f}", abs(part).mean() > 300)
    return int(abs(numpy.fft.rfft(part * numpy.hanning(len(part)))).argmax())


@contextlib.contextmanager
def tone():
    """A tone goes to the output of this computer, which leads nowhere."""
    file = WORK / "tone.wav"
    if not file.exists():
        film.tell("ffmpeg", "-y", "-v", "error", "-f", "lavfi", "-i", "sine=frequency=1000:sample_rate=48000:duration=60", "-ac", "2", file)
    player = subprocess.Popen(["paplay", str(file)])
    try:
        time.sleep(0.5)
        same("it plays", player.poll(), None)
        yield
    finally:
        player.kill()
        player.wait()


@mine("the sound of the desktop", "Desktop sound is recorded by default", "Desktop sound is 48 kHz stereo", "MP4 and MKV sound is AAC", "WebM sound is Opus", "Sound is added to the video after Stop")
def _(t):
    for number_, codec in ((1, "aac"), (3, "aac"), (2, "opus")):
        t.app.start(without(PLAIN, "RecordDesktopAudio") | {"RecordingFormat": number_})
        t.page.to_front()
        with tone():
            record(t)
            time.sleep(2)
            true("FFmpeg only makes the picture meanwhile", not re.search(r"-c:a|\.wav|\.pcm", " ".join(of_ffmpeg(t).values())))
            stop(t)
            file = saved(t)
        found = about(file)["sound"]
        true(f"{file.name} has sound", found)
        same(f"the sound of {file.name}", (found["codec_name"], found["sample_rate"], found["channels"]), (codec, "48000", 2))
        tone_ = tone_of(file)
        true(f"the tone has {tone_} Hz", abs(tone_ - 1000) < 20)
        t.app.calm()


@mine("captions are left out without the model", "Automatic captions are skipped when the speech model is not there", settings=without(PLAIN, "RecordDesktopAudio") | {"CaptionRecordings": True})
def _(t):
    with tone():
        record(t)
        time.sleep(1.5)
        stop(t)
        file = saved(t)
    true("it has sound", about(file)["sound"])
    t.app.message("Video recorded")
    same("a model", [one for one in DATA.rglob("*.bin")], [])
    true(f"nothing went wrong: {t.new_log()[-300:]}", "without changes" not in t.new_log())


# Clicks and keys

@mine("keys fade away", "Keys fade in the last 0.25 seconds", settings=CLICKS | {"RecordingFps": 60})
def _(t):
    record(t, WIDE)
    keys("enter")
    time.sleep(2.4)
    t.app.press("Stop", window="OddSnap")
    wait("the bar is gone", lambda: not bar(t.app), 5)
    file = saved(t)
    frames, times = pictures(file), moments(file)
    plain_ = frames[-1][250:].astype(int)
    # The last picture has to be like those just before it.
    before = next(frame for frame, at in zip(frames[::-1], times[::-1]) if at < times[-1] - 0.2)
    other = numpy.argwhere(abs(before.astype(int) - frames[-1].astype(int)).max(axis=2) > 24)
    if len(other):
        for name, frame in (("before", before), ("last", frames[-1])):
            Image.fromarray(frame.astype(numpy.uint8)).save(t.out / f"keys-fade-{name}.png")
        raise Fail(f"the last picture, at {times[-1]:.2f} s, is another in {len(other)} pixels from {other.min(axis=0)[::-1]} to {other.max(axis=0)[::-1]}")
    strong = numpy.array([abs(frame[250:].astype(int) - plain_).mean() for frame in frames])
    most = float(numpy.median(strong[strong > strong.max() * 0.8]))
    whole = [at for at, value in zip(times, strong) if value > most * 0.95]
    some = [at for at, value in zip(times, strong) if value > most * 0.08]
    true(f"all of it for {whole[-1] - whole[0]:.2f} seconds", 1.0 < whole[-1] - whole[0] < 1.45)
    if not 0.1 < some[-1] - whole[-1] < 0.36:
        late = frames[times.index(some[-1])]
        for name, frame in (("late", late), ("last", frames[-1])):
            Image.fromarray(frame.astype(numpy.uint8)).save(t.out / f"keys-fade-{name}.png")
        where = numpy.argwhere(abs(late.astype(int) - frames[-1].astype(int)).max(axis=2) > 24)
        steps = [(round(at, 2), round(float(value / most), 2)) for at, value in zip(times, strong)][::6]
        raise Fail(f"it takes {some[-1] - whole[-1]:.2f} seconds to go; at {some[-1]:.2f} s {len(where)} pixels differ from {where.min(axis=0)[::-1] if len(where) else None} to {where.max(axis=0)[::-1] if len(where) else None}; {steps}")
    between = [value for at, value in zip(times, strong) if whole[-1] < at < some[-1]]
    true(f"weaker and weaker: {[round(value / most, 2) for value in between]}", len(between) >= 2 and all(b <= a + most * 0.05 for a, b in zip(between, between[1:])))


@mine("keys in a narrow recording", "Key text shrinks in narrow recordings", settings=CLICKS)
def _(t):
    act = lambda: keys("ctrl+shift+f")
    wide = film.keys_in(t, act)[0].place
    shutil.rmtree(CAPTURES, ignore_errors=True)
    # As high as the other one, so only the width is another.
    narrow = film.keys_in(t, act, area=(400, 300, 520, 700))[0].place
    size = lambda place: (place[2] - place[0], place[3] - place[1])
    true(f"it was {size(wide)} and is {size(narrow)}", size(wide)[0] > 120 and size(narrow)[0] <= 120 and size(narrow)[1] < size(wide)[1] - 3)
    true(f"both ends are there: {narrow}", narrow[0] > 0 and narrow[2] < 120)


# When it fails

@mine("a recording that cannot start", "If it cannot start: \"OddSnap could not start recording. Try again, or check Settings -> Recording.\"", errors=True, settings=PLAIN | {"SaveDirectory": "/proc/nowhere"})
def _(t):
    chooser(t)
    drag(*AREA)
    said = t.app.message("Recording error", 12)
    true(f"what it says: {said}", is_said(said, "OddSnap could not start recording. Try again, or check Settings -> Recording."))
    wait("the bar is gone", lambda: not bar(t.app), 5)


@mine("a recording without anything in it", "Failed recording: \"OddSnap could not finish the recording. Try again, or check Settings -> Recording.\"", "Empty file of a failed recording is deleted", errors=True, settings=PLAIN)
def _(t):
    # A page that stands still makes so little that nothing is written yet.
    record(t)
    kill_ffmpeg(t)
    wait("it stops by itself", lambda: not bar(t.app), 12)
    said = t.app.message("Recording error", 20)
    true(f"what it says: {said}", is_said(said, "OddSnap could not finish the recording. Try again, or check Settings -> Recording."))
    same("files", videos(), [])
    same("the clipboard", clipboard_kinds(), [])


@mine("what was recorded until FFmpeg died", "Full disk or a dead FFmpeg stops the recording and keeps the playable part",
      "Then: \"The recording stopped early, for example because the disk is full. What was recorded until then is saved.\"", errors=True, settings=PLAIN)
def _(t):
    with Clock(t):
        record(t, CLOCK)
        time.sleep(15)
        kill_ffmpeg(t)
        wait("it stops by itself", lambda: not bar(t.app), 10)
        file = saved(t)
    said = t.app.message("Recording error")
    true(f"what it says: {said}", is_said(said, "The recording stopped early, for example because the disk is full. What was recorded until then is saved."))
    shown = clocks(file)
    true(f"{shown[-1][0]:.1f} of 15 seconds can be played", shown[-1][0] > 5)
    late = [n / 100 - at for at, n in shown]
    true("in the right order", all(a <= b for (_, a), (_, b) in zip(shown, shown[1:])))
    film.is_in_time(late)


# The window for editing

@mine("a saved recording opens once", "Opens for saved recordings too", "Opening the same recording twice shows the open window", "Window is 1000×700", "Status shows new length, old length and size", "Times are shown as m:ss.t, or with hours past 1 hour",
      "Save is only on when something changed or the file is over the limit", settings=PLAIN)
def _(t):
    file = edited(t, SIX())
    window = t.app.window(EDITING)
    same("the inside", window.size, (1000, 700))
    same("Save", [is_on(t, name) for name in ("Save", "Save as new", "Undo", "Remove part")], [False] * 4)
    is_long(t, 6)
    now, bytes_ = status(t), file.stat().st_size
    true(f"it says {now!r} for {bytes_} bytes", now == f"0:06.0 of 0:06.0 · {bytes_ // 1000} KB")
    before = sum_of(file)
    # The preview went away with its button Edit.
    past.open_page(t)
    past.choose(t, "History category", "Video and GIF history")
    past.card(t, file.name, "video").click()
    wait("it is in front again", lambda: front() == window.handle)
    same("windows", len(t.app.windows(EDITING)), 1)
    keys("end", "shift+left", "o")
    is_long(t, 5)
    true(f"the old length is there too: {status(t)}", " of 0:06.0" in status(t))
    true("Save is on now", is_on(t, "Save"))
    keys("ctrl+z")
    is_long(t, 6)
    same("Save when it is undone", is_on(t, "Save"), False)
    keys("ctrl+s")
    time.sleep(0.5)
    true("Ctrl+S does nothing then", t.app.windows(EDITING))
    keys("esc")
    t.app.no_window(EDITING)
    same("the file", sum_of(file), before)
    t.app.calm()
    hour = made("hour.mp4", 3725, (64, 32), 1, codec=("-c:v", "libx264", "-preset", "ultrafast", "-g", "60"))
    edited(t, hour)
    true(f"with hours: {status(t)!r}", status(t).startswith("1:02:05 of 1:02:05 · "))


@mine("Delete in the window for editing", "Delete moves the recording to the Recycle Bin", "Deleting also removes it from History", "A recording deleted in its editor goes to the bin or Trash", settings=PLAIN)
def _(t):
    file = edited(t, SIX())
    wait("history has it", lambda: row_of(file))
    before = sum_of(file)
    t.app.press("Delete", window=EDITING)
    t.app.no_window(EDITING)
    true("the message", file.name in t.app.message("Deleted"))
    same("the file is there", file.exists(), False)
    same("it is whole in the trash", sum_of(TRASH / "files" / file.name), before)
    true("the trash knows where it was", str(file) in (TRASH / "info" / f"{file.name}.trashinfo").read_text(encoding="utf-8"))
    wait("history lost it", lambda: not row_of(file))


@mine("editing and making smaller without FFmpeg", "No FFmpeg: \"Editing recordings needs FFmpeg\" with an Install button", "Recordings need FFmpeg; it offers to install it", "Recordings need FFmpeg; a message offers to install it", settings=PLAIN)
def _(t):
    without_ffmpeg(t)
    film.show_buttons(t)
    for name in ("Edit", SMALLER):
        record(t, how="gif")
        stop(t)
        saved(t)
        press_on_preview(t, name)
        t.app.message("Editing recordings needs FFmpeg")
        t.app.part("Install FFmpeg", window="OddSnap")
        same("windows", [one.title for one in t.app.windows() if one.kind == "managed"], [])
        t.app.calm()


@mine("the size of the window for editing", "Window is at least 480 high, and wide enough for its buttons", settings=PLAIN)
def _(t):
    edited(t, SIX())
    handle = t.app.window(EDITING).handle
    resize(handle, 200, 100, 200, 150)
    time.sleep(0.6)
    left, top, right, bottom = t.app.window(EDITING).area
    true(f"it is {bottom - top} high", 470 <= bottom - top <= 490)
    places = true("all of its buttons, one beside the other", t.app.places())
    ends = [(a[2], b[0]) for row in (list(places.values())[:7], list(places.values())[7:]) for a, b in zip(row, row[1:])]
    true(f"space between them: {ends}", all(b - a >= 6 for a, b in ends))
    true("all are inside", all(left + 8 <= place[0] and place[2] <= right - 8 for place in places.values()))
    is_long(t, 6)


@mine("the picture has no bars", "Picture has no black bars around it", settings=PLAIN)
def _(t):
    pink = (230, 40, 200)
    for name, w, h in (("pink wide.mp4", 640, 240), ("pink tall.mp4", 240, 640)):
        edited(t, film_of(name, [one_color(w, h, pink)] * 60, 30))
        area = t.app.window(EDITING).area
        move(area[0] + 5, area[1] + 5)
        time.sleep(0.4)
        seen = pixels(screen((area[0], area[1], area[2], area[3] - 180)))
        ys, xs = numpy.nonzero(abs(seen - pink).max(axis=-1) < 30)
        true("the film is seen", len(xs) > 10000)
        left, top, right, bottom = int(xs.min()), int(ys.min()), int(xs.max()) + 1, int(ys.max()) + 1
        true(f"its shape: {right - left} x {bottom - top}", abs((right - left) / (bottom - top) / (w / h) - 1) < 0.03)
        middle = (left + right) // 2, (top + bottom) // 2
        beside = [seen[middle[1], spot] for spot in (left - 6, right + 5) if 0 <= spot < seen.shape[1]] + [seen[spot, middle[0]] for spot in (top - 6, bottom + 5) if 0 <= spot < seen.shape[0]]
        true(f"what is beside it: {[tuple(map(int, one)) for one in beside]}", all(one.max() > 12 for one in beside))
        t.app.window(EDITING).close()
        t.app.no_window(EDITING)
        t.app.calm()


STRIP = [(250, 30, 30), (30, 220, 30), (40, 40, 250), (240, 240, 30), (240, 30, 240), (30, 240, 240), (250, 250, 250), (10, 10, 10), (250, 140, 20), (130, 20, 220), (120, 250, 140), (140, 140, 140)]


@mine("the pictures along the line", "Strip of 12 pictures along the timeline", settings=PLAIN)
def _(t):
    edited(t, film_of("twelve.mp4", [one_color(320, 160, STRIP[n // 15]) for n in range(180)], 30))
    line = t.app.part("Timeline", window=EDITING)
    move(line.left + 40, line.top - 60)

    def look():
        seen = pixels(screen(line.area))
        wide = line.right - line.left - 28
        return [tuple(map(int, numpy.median(seen[16:28, 14 + round((n + 0.35) * wide / 12):14 + round((n + 0.65) * wide / 12)].reshape(-1, 3), axis=0))) for n in range(12)]

    are_right = lambda found: [max(abs(a - b) for a, b in zip(one, color)) < 40 for one, color in zip(found, STRIP)]
    end = time.time() + 10
    while not all(are_right(look())) and time.time() < end:
        time.sleep(0.3)
    same(f"the twelve colors, one after the other: {look()}", are_right(look()), [True] * 12)


@mine("a speed on the line", "Changed speed is shown on the part", settings=PLAIN)
def _(t):
    edited(t, film_of("gray.mp4", [one_color(320, 160, (90, 90, 90))] * 180, 30))
    line = t.app.part("Timeline", window=EDITING)
    away = lambda: (move(line.left + 40, line.top - 100), time.sleep(0.6))
    keys("home", "shift+right", "shift+right", "shift+right", "s")
    away()
    middle = (line.left + line.right) // 2
    halves = (line.left + 20, line.top, middle - 6, line.top + 46), (middle + 6, line.top, line.right - 20, line.top + 46)
    before = [screen(half) for half in halves]
    t.app.press("Speed", window=EDITING)
    t.app.choose("4×")
    # Three seconds as they are and three that are four times as fast.
    is_long(t, 3.75)
    away()
    after = [screen(half) for half in halves]
    marks = [abs(pixels(a) - pixels(b)).max(axis=-1) > 40 for a, b in zip(before, after)]
    same("which half got a mark", [int(mark.sum()) > 60 for mark in marks], [False, True])
    ys, xs = numpy.nonzero(marks[1])
    left, top = halves[1][0], halves[1][1]
    text = read((left + int(xs.min()) - 2, top + int(ys.min()) - 2, left + int(xs.max()) + 3, top + int(ys.max()) + 3))
    # A 4 that is this small is read as an A as well.
    true(f"it says {text!r}", text.replace(" ", "")[:1] in ("4", "A"))


@mine("editing when its small pictures fail", "If the preview pictures fail, editing still works", settings=PLAIN)
def _(t):
    film.show_buttons(t)
    with own_ffmpeg(t, 'case "$*" in *oddsnap_edit*) exit 1;; esac') as asked:
        record(t)
        stop(t)
        file = saved(t)
        shutil.copyfile(SIX(), file)
        press_on_preview(t, "Edit")
        t.app.window(EDITING, 15)
        t.app.part("Speed", window=EDITING, seconds=12)
        wait("it asked for the pictures", lambda: "oddsnap_edit" in asked(), 8)
        time.sleep(0.5)
        keys("end", "shift+left", "o")
        is_long(t, 5)
        film.save(t)
        true(f"{about(file)['length']} seconds", abs(about(file)["length"] - 5) < 0.12)


@mine("saving that fails", "Failure: \"Saving failed. The recording is unchanged.\"", "Original is only replaced when the new file is complete", errors=True, settings=PLAIN)
def _(t):
    file = edited(t, LARGE())
    before = sum_of(file)
    t.app.press("Speed", window=EDITING)
    t.app.choose("0.5×")
    is_long(t, 24)
    keys("ctrl+s")
    wait("how far it is", lambda: re.fullmatch(r"Saving, ([1-9]|\d\d)%", status(t)), 60)
    same("the file while it is saved", sum_of(file), before)
    kill_ffmpeg(t)
    wait("what it says", lambda: status(t) == UNCHANGED, 15)
    same("the file afterwards", sum_of(file), before)
    same("files", videos(), ["shot.mp4"])
    # It can be tried again.
    film.save(t, seconds=180)
    true(f"{about(file)['length']} seconds", abs(about(file)["length"] - 24) < 0.4)


# Captions

@mine("captions without sound", "Captions button is off without sound: \"This recording has no sound\"", settings=PLAIN)
def _(t):
    edited(t, SIX())
    button = t.app.part("Captions", window=EDITING)
    true("it is off", button.has("disabled"))
    before = {one.handle for one in t.app.windows()}
    move(button.middle[0] - 1, button.middle[1]), move(*button.middle)
    left, top, right, bottom = button.area

    def tip():
        there = next((one for one in t.app.windows() if one.handle not in before), None)
        return find_words("This recording has no sound", words(there.area if there else (left - 160, top - 60, right + 160, top)) + ([] if there else words((left - 160, bottom, right + 160, bottom + 60))))

    wait("the tip says why", tip, 6, 0.3)
    button.click()
    time.sleep(0.4)
    same("nothing opens", t.app.find("Download, 60 MB", window=EDITING), None)


@mine("captions ask for the model at first", "Button \"Download, N MB\" before the first use", "Fast model, 60 MB", "Fast model is the default", fresh=True, settings=without(PLAIN, "CaptionModel"))
def _(t):
    edited(t, made("tone.mp4", 6, sound=True))
    t.app.press("Captions", window=EDITING)
    t.app.part("Download, 60 MB", window=EDITING)
    keys("esc")
    t.app.no_window(EDITING)
    same("a download", [file for file in DATA.rglob("*.bin")], [])


# After a new recording

@mine("a new recording is edited before anything else", "Editor comes before copying, uploading and History", "Rest of OddSnap keeps working while it is open", "\"Keep as is\" closes a new recording unchanged", settings=EDITOR)
def _(t):
    file = CAPTURES / "Videos" / "shot.mp4"
    rows = lambda: [row["captured_at_ticks"] for row in row_of(file)]
    old = rows()
    same("where it is", new_one(t), file)
    before = sum_of(file)
    same("the clipboard", clipboard_kinds(), [])
    same("history", rows(), old)
    same("a preview", t.app.corner(), [])
    t.page.to_front()
    t.app.capture()
    drag(1500, 900, 1600, 960)
    same("a capture meanwhile", t.picture().size, (100, 60))
    t.app.no_overlay()
    copy()
    to_front(t.app.window(EDITING).handle)
    time.sleep(0.3)
    t.app.press("Keep as is", window=EDITING)
    same("what is copied", saved(t), file)
    same("the file", sum_of(file), before)
    wait("history has it", lambda: rows() != old)
    t.app.message("Video recorded")


@mine("a new recording is deleted in the editor", "Deleting in the editor ends it: nothing is copied or uploaded", settings=EDITOR)
def _(t):
    file = new_one(t)
    t.app.press("Delete", window=EDITING)
    t.app.no_window(EDITING)
    true("the message", file.name in t.app.message("Deleted"))
    time.sleep(1)
    same("the clipboard", clipboard_kinds(), [])
    same("files", videos(), [])
    same("a preview", [one for one in t.app.corner() if one.size[1] >= 100], [])


@mine("a new recording that cannot get smaller", "Other failure: \"The recording was saved without changes\"", errors=True, settings=EDITOR | {"MaxRecordingMegabytes": 1})
def _(t):
    with own_ffmpeg(t, 'case "$*" in *oddsnap_export*|*-passlogfile*) exit 1;; esac'):
        file = new_one(t)
        shutil.copyfile(LARGE(), file)
        before = sum_of(file)
        t.app.press("Keep as is", window=EDITING)
        same("the file", saved(t, 60), file)
        t.app.message("The recording was saved without changes")
        same("it is kept as it was", sum_of(file), before)


@mine("a new recording that is too long for the limit", "Too long to fit: \"The recording is larger than you wanted\", and it is kept", errors=True, settings=EDITOR | {"MaxRecordingMegabytes": 1})
def _(t):
    # With fewer than 24000 bits for a second nothing can be seen any more, and a megabyte has 7.7 million of them.
    long = film_of("seven minutes.mp4", noises(128, 96, 420 * 5), 5, "-c:v", "libx264", "-preset", "ultrafast", "-crf", "40", "-pix_fmt", "yuv420p")
    true(f"it has {long.stat().st_size} bytes", long.stat().st_size > 1_000_000)
    file = new_one(t)
    shutil.copyfile(long, file)
    before = sum_of(file)
    t.app.press("Keep as is", window=EDITING)
    same("the file", saved(t, 120), file)
    t.app.message("The recording is larger than you wanted", 10)
    same("it is kept as it was", sum_of(file), before)


# Fitting into a size

def limit(t, megabytes):
    t.app.part("Megabytes", window=SMALLER, kind="edit").click()
    keys("ctrl+a")
    write(str(megabytes))
    time.sleep(0.2)
    t.app.press("Save as new", window=SMALLER)


def smaller(t, clip, megabytes, seconds=240):
    """Asks for a smaller copy of this film. Its file, or what the window says when that is not possible."""
    edited(t, clip, SMALLER)
    t.app.window(SMALLER)
    before = set(CAPTURES.rglob("*-small*"))
    limit(t, megabytes)
    new = lambda: [file for file in CAPTURES.rglob("*-small*") if file not in before and not file.name.startswith(".")]
    failed = lambda: next((line for line in t.app.text(SMALLER).split("\n") if "too long" in line), None) if t.app.windows(SMALLER) else None
    found = wait("the smaller one", lambda: failed() or not t.app.windows(SMALLER) and new(), seconds, 0.4)
    return found if isinstance(found, str) else found[0]


@mine("a video that has to be smaller", "Video gets a lower quality first, then fewer pictures a second and fewer pixels", settings=PLAIN)
def _(t):
    clip = made("noise.mp4", 6, (640, 360), noise=True)
    found = about(smaller(t, clip, 1))
    same("a little smaller: size and pictures a second", (found["size"], round(found["fps"])), ((640, 360), 30))
    t.app.calm()
    clip = made("noise of twelve seconds.mp4", 12, (1600, 900), noise=True, codec=("-c:v", "libx264", "-preset", "ultrafast", "-crf", "36"))
    file = smaller(t, clip, 1)
    found = about(file)
    true(f"{file.stat().st_size} bytes", file.stat().st_size <= 1_000_000)
    true(f"much smaller: {found['size']}, {found['fps']:.0f} pictures a second", found["fps"] <= 24.5 and 240 <= min(found["size"]) < 860)


@mine("how far making smaller is", "Recordings lose quality first, then size, and show a percentage", settings=PLAIN)
def _(t):
    edited(t, made("noise.mp4", 6, (640, 360), noise=True), SMALLER)
    t.app.window(SMALLER)
    limit(t, 1)
    seen = []

    def is_over():
        if not t.app.windows(SMALLER):
            return True
        seen.extend(int(part) for part in re.findall(r"(\d+)\s?%", t.app.text(SMALLER)))
        return False
    wait("the window is closed", is_over, 120, 0.02)
    true(f"the percentages: {seen}", len(set(seen)) >= 2 and all(0 <= one <= 100 for one in seen))
    file = CAPTURES / "Videos" / "shot-small.mp4"
    same("only its quality is lower", (about(file)["size"], round(about(file)["fps"])), ((640, 360), 30))


@mine("the sound of a video that has to be smaller", "Sound goes down to 128, 64 or 32 kbit/s", settings=PLAIN)
def _(t):
    for seconds, wanted in ((6, 128), (20, 64), (60, 32)):
        clip = WORK / f"hiss {seconds}.mp4"
        if not clip.exists():
            film.tell("ffmpeg", "-y", "-v", "error", "-f", "lavfi", "-i", f"testsrc2=size=320x240:rate=15:duration={seconds}", "-f", "lavfi", "-i", f"anoisesrc=r=48000:d={seconds}:a=0.4:seed=4",
                      "-vf", "noise=alls=60:allf=t", "-c:v", "libx264", "-preset", "veryfast", "-b:v", "2500k", "-pix_fmt", "yuv420p", "-c:a", "aac", "-ac", "2", "-b:a", "256k", clip)
        file = smaller(t, clip, 1)
        rate = int(about(file)["sound"]["bit_rate"]) / 1000
        true(f"{rate:.0f} kbit/s of sound in {seconds} seconds, and {wanted} were to be there", abs(rate - wanted) < wanted * 0.2)
        true(f"{file.stat().st_size} bytes", file.stat().st_size <= 1_000_000)
        t.app.calm()


@mine("a GIF that has to be smaller", "GIF gets fewer pictures first, down to 10 a second", "GIF then gets smaller, not under 60 pixels", "Not possible: \"This recording is too long to fit. Cut it, or allow a larger file.\"",
      "An error shows in the window and it can be tried again", settings=GIF)
def _(t):
    clip = film_of("noise.gif", noises(320, 180, 40), 20, "-loop", "0")
    size = clip.stat().st_size
    true(f"it has {size} bytes", size > 1_000_000)
    rate = lambda file: 1 / float(numpy.median(numpy.diff(moments(file))))
    file = smaller(t, clip, round(size * 0.8 / 1e6, 2))
    found = about(file)
    true(f"a little: {found['size']} and {rate(file):.1f} pictures a second", 9.8 <= rate(file) < 17.5 and rate(file) / 20 < min(found["size"]) / 180)
    t.app.calm()
    before = set(CAPTURES.rglob("*-small*"))
    same("too small", smaller(t, clip, 0.01), "This recording is too long to fit. Cut it, or allow a larger file.")
    same("new files", set(CAPTURES.rglob("*-small*")) - before, set())
    # The same window takes another limit.
    limit(t, round(size * 0.2 / 1e6, 2))
    t.app.no_window(SMALLER, 180)
    file = wait("a new file", lambda: [one for one in CAPTURES.rglob("*-small*") if one not in before])[0]
    found = about(file)
    true(f"much: {found['size']} and {rate(file):.1f} pictures a second", 60 <= min(found["size"]) < 150 and 9.5 <= rate(file) < 12.8)
    true(f"{file.stat().st_size} bytes", file.stat().st_size <= round(size * 0.2 / 1e6, 2) * 1e6)


# Settings of recordings

@check("what can be chosen for recordings", "Frame rate choices are 15, 24, 30 and 60", "Largest height: original, 1080, 720 or 480; original by default", "Cut choices: nothing, 0.5, 1, 2, 3, 5 or 10 seconds; 1 by default",
       "Size limit setting: any size, 1, 5, 10, 25, 50, 100 or 500 MB; any size by default")
def _(t):
    pages.begin(t, {"TrimRecordings": True})
    pane = pages.Pane(t, "Recording")
    placed = lambda choices: [(label, value, n) for n, (label, value) in enumerate(choices)]
    pane.choose("Recording resolution", "RecordingQuality", placed([("Original (sharpest)", 0), ("1080p max", 1), ("720p max", 2), ("480p max", 3)]), "Original (sharpest)")
    pane.choose("Recording FPS", "RecordingFps", placed([(str(n), n) for n in (15, 24, 30, 60)]))
    pane.choose("Cut from the start", "TrimRecordingStartSeconds", placed(pages.first.SECONDS), "1 second")
    pane.choose("Cut from the end", "TrimRecordingEndSeconds", placed(pages.first.SECONDS), "1 second")
    pane.choose("Max recording size", "MaxRecordingMegabytes", placed(pages.first.MEGABYTES), "Any size")


pages = private("more_settings")
