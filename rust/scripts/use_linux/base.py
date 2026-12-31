"""Uses OddSnap on Linux like a person: with the mouse and the keys, on the screen of an X server. Only for GitHub's machines.

A check does something and looks at what came of it: a picture, a file, the clipboard, a setting. It names the lines of
FEATURES.md that it saw working. `use/base.py` is the same for Windows.

What OddSnap draws itself has nothing to read for a screen reader on Linux, as in the C# app. So buttons there are clicked
where they are, and words are read from the picture of the screen by Tesseract. The settings are GTK and can be read.
"""
import difflib
import functools
import io
import itertools
import json
import os
import re
import contextlib
import shutil
import signal
import sqlite3
import subprocess
import sys
import threading
import time
import traceback
import types
from pathlib import Path
from types import SimpleNamespace

# To count the checks nothing of the desktop is needed.
IS_HERE = sys.platform.startswith("linux") and not {"--look", "--shares"} & set(sys.argv)
if IS_HERE:
    import gi
    import numpy
    from gi.repository import Gio, GLib
    from PIL import Image, ImageDraw, ImageFont, ImageOps
    from Xlib import X, XK, display
    from Xlib.ext import shape, xtest
    from Xlib.protocol import event as xevent
    from Xlib.protocol import request as xrequest

HERE = Path(__file__).parent
WORK = Path("/tmp/use")
HOME = WORK / "home"
CAPTURES = WORK / "captures"
CONFIG = HOME / ".config"
DATA = CONFIG / "OddSnap"
SHARE = HOME / ".local/share"
HISTORY = HOME / "Pictures" / "OddSnap History"
TRASH = SHARE / "Trash"
OPENED = WORK / "opened.txt"
SETTINGS, EDITOR, RECENT = "OddSnap Settings", "Edit picture", "Recent captures"
W, H = 1920, 1080
FREE = (300, 300, 620, 480)
# What the desktop says its color is.
ACCENT = (51, 102, 230)
# The buttons of questions that take something away.
RED_BUTTON = (204, 41, 36)
# What every check starts with, unless it asks for something else.
USUAL = {
    "HasCompletedSetup": True, "MuteSounds": True, "WriteDiagnosticLogs": True, "InterfaceLanguage": "en", "ShowNewsAfterUpdate": False,
    "AutoCheckForUpdates": False, "SaveDirectory": str(CAPTURES), "SaveInMonthlyFolders": False, "DisableAnimations": True,
    "FileNameTemplate": "shot", "AutoUploadScreenshots": False, "StartWithWindows": False, "CreateStartMenuShortcut": False, "ToastDurationSeconds": 20,
}
CHECKS = []


class Fail(AssertionError):
    """`seen` and `windows`: how it was then. Checks close their windows on the way out."""
    seen, windows = None, ()

    def __init__(self, *all):
        super().__init__(*all)
        try:
            self.seen = screen()
            self.windows = [f"{one.title!r} {one.kind} {one.area}" for one in App.now.windows()] + [f"it said: {said}" for said in App.now.told]
        except Exception:
            pass


def check(name, *covers, settings=None, errors=False, fresh=False):
    """`covers`: how lines of FEATURES.md begin. `errors`: OddSnap may write errors down. `fresh`: starts it again, without
    history and settings of the check before."""
    def add(act):
        CHECKS.append(SimpleNamespace(name=name, covers=covers, settings=settings or {}, errors=errors, fresh=fresh, act=act))
        return act
    return add


def same(what, is_so, wanted):
    if is_so != wanted:
        raise Fail(f"{what}: {is_so!r}, not {wanted!r}")


def true(what, is_so):
    if not is_so:
        raise Fail(f"{what}: {is_so!r}")
    return is_so


def wait(what, find, seconds=6.0, every=0.1):
    """What `find` gives once it is something."""
    end = time.time() + seconds
    while True:
        found = find()
        if found:
            return found
        if time.time() > end:
            raise Fail(f"after {seconds:g} seconds still not: {what}")
        time.sleep(every)


def wait_or_not(find, seconds=6.0):
    try:
        return wait("it", find, seconds)
    except Fail:
        return None


# The connection to X

_x = None


def x():
    global _x
    if _x is None:
        _x = display.Display()
        # A window can be gone before it is asked about.
        _x.set_error_handler(lambda *_: None)
    return _x


def root():
    return x().screen().root


def atom(name):
    return x().intern_atom(name)


def numbers(window, name):
    try:
        found = window.get_full_property(atom(name), X.AnyPropertyType)
        return list(found.value) if found else []
    except Exception:
        return []


def text_of(window, name):
    try:
        found = window.get_full_property(atom(name), X.AnyPropertyType)
        value = found.value if found else ""
        return value.decode("utf-8", "replace") if isinstance(value, bytes) else str(value)
    except Exception:
        return ""


# The mouse and the keys

KEYS = {
    "ctrl": "Control_L", "alt": "Alt_L", "shift": "Shift_L", "win": "Super_L", "esc": "Escape", "enter": "Return", "tab": "Tab", "space": "space",
    "delete": "Delete", "back": "BackSpace", "left": "Left", "up": "Up", "right": "Right", "down": "Down", "home": "Home", "end": "End",
    "pageup": "Page_Up", "pagedown": "Page_Down", "insert": "Insert", "print": "Print", "pause": "Pause", "caps": "Caps_Lock", "num": "Num_Lock",
    "+": "plus", "-": "minus", ",": "comma", ".": "period", "[": "bracketleft", "]": "bracketright", "=": "equal", "/": "slash",
    **{f"f{n}": f"F{n}" for n in range(1, 13)},
}


def code_of(key):
    code = x().keysym_to_keycode(XK.string_to_keysym(KEYS.get(key, key)))
    if not code:
        raise Fail(f"this keyboard has no key {key}")
    return code


def key_down(key):
    xtest.fake_input(x(), X.KeyPress, code_of(key))
    x().sync()


def key_up(key):
    xtest.fake_input(x(), X.KeyRelease, code_of(key))
    x().sync()


def keys(*presses, pause=0.08):
    """keys("ctrl+z", "enter")"""
    for press in presses:
        parts = press.split("+") if not press.endswith("+") else [*[part for part in press[:-1].split("+") if part], "+"]
        for part in parts:
            key_down(part)
            time.sleep(0.01)
        for part in reversed(parts):
            key_up(part)
            time.sleep(0.01)
        time.sleep(pause)


def write(text, pause=0.015):
    """Letters of any language."""
    for large, letters in itertools.groupby(text, is_large):
        if large:
            for letter in letters:
                write_large(letter)
        else:
            subprocess.run(["xdotool", "type", "--delay", str(int(pause * 1000)), "--", "".join(letters)], check=True, timeout=60)
    time.sleep(0.05)


def is_large(letter):
    """A capital that this keyboard has not. xdotool gives it a key of its own but no Shift, and a program gets the small one.
    Letters of Thai did not arrive that way."""
    return ord(letter) > 127 and letter != letter.lower() or "\u0e00" <= letter <= "\u0e7f"


def write_large(letter, symbol=None):
    """Puts the letter on a key that has nothing, with and without Shift. `symbol`: another number for it."""
    low, high = x().display.info.min_keycode, x().display.info.max_keycode
    free = next(low + n for n, all_ in reversed(list(enumerate(x().get_keyboard_mapping(low, high - low + 1)))) if not any(all_))
    symbol = symbol or (ord(letter) if ord(letter) < 256 else 0x1000000 + ord(letter))
    x().change_keyboard_mapping(free, [(symbol,) * 4])
    x().sync()
    # Programs hear about the new key first.
    time.sleep(0.2)
    for kind in (X.KeyPress, X.KeyRelease):
        xtest.fake_input(x(), kind, free)
        x().sync()
        time.sleep(0.02)
    time.sleep(0.2)
    x().change_keyboard_mapping(free, [(0,) * 4])
    x().sync()
    time.sleep(0.1)


def where():
    at = root().query_pointer()
    return at.root_x, at.root_y


def move(to_x, to_y):
    xtest.fake_input(x(), X.MotionNotify, x=int(to_x), y=int(to_y))
    x().sync()
    time.sleep(0.012)


BUTTONS = {"left": 1, "middle": 2, "right": 3}


def mouse_down(button="left"):
    xtest.fake_input(x(), X.ButtonPress, BUTTONS[button])
    x().sync()
    time.sleep(0.04)


def mouse_up(button="left"):
    xtest.fake_input(x(), X.ButtonRelease, BUTTONS[button])
    x().sync()
    time.sleep(0.04)


def click(to_x, to_y, button="left", times=1):
    # Buttons light up first.
    move(to_x - 1, to_y)
    move(to_x, to_y)
    time.sleep(0.04)
    for n in range(times):
        if n:
            # As fast as most people are, and GTK gives a new page its places in between, also on a slow computer.
            time.sleep(0.15)
        mouse_down(button)
        mouse_up(button)


def drag(left, top, right, bottom, held=(), release=True, steps=12, button="left"):
    move(left, top)
    mouse_down(button)
    for key in held:
        key_down(key)
    for n in range(1, steps + 1):
        move(round(left + (right - left) * n / steps), round(top + (bottom - top) * n / steps))
    time.sleep(0.03)
    if release:
        mouse_up(button)
        for key in held:
            key_up(key)


def wheel(clicks, pause=0.05):
    """Up is more than 0."""
    for _ in range(abs(clicks)):
        for kind in (X.ButtonPress, X.ButtonRelease):
            xtest.fake_input(x(), kind, 4 if clicks > 0 else 5)
        x().sync()
        time.sleep(pause)


def let_go():
    """So that a check that failed leaves nothing held down."""
    for i, held in enumerate(x().query_keymap()):
        for bit in range(8):
            if held >> bit & 1:
                xtest.fake_input(x(), X.KeyRelease, i * 8 + bit)
    mask = root().query_pointer().mask
    for button, bit in (("left", X.Button1Mask), ("middle", X.Button2Mask), ("right", X.Button3Mask)):
        if mask & bit:
            mouse_up(button)
    if mask & X.LockMask:
        keys("caps")
    if mask & X.Mod2Mask:
        keys("num")
    x().sync()


# The screen

def screen(area=None):
    """`area`: left, top, right, bottom."""
    left, top, right, bottom = area or (0, 0, W, H)
    left, top, right, bottom = max(0, int(left)), max(0, int(top)), min(W, int(right)), min(H, int(bottom))
    if right <= left or bottom <= top:
        return Image.new("RGB", (1, 1))  # all of it is beside the screen
    found = root().get_image(left, top, right - left, bottom - top, X.ZPixmap, 0xFFFFFFFF)
    data = found.data if isinstance(found.data, bytes) else found.data.encode("latin-1")
    return Image.frombytes("RGB", (right - left, bottom - top), data, "raw", "BGRX")


def pixels(picture):
    if isinstance(picture, numpy.ndarray):
        return picture.astype(int)
    return numpy.asarray(picture.convert("RGB")).astype(int)


def color_at(at_x, at_y):
    return screen((at_x, at_y, at_x + 1, at_y + 1)).getpixel((0, 0))


def is_near(color, wanted, by=12):
    return all(abs(a - b) <= by for a, b in zip(color, wanted))


@contextlib.contextmanager
def see_through():
    """With a compositor. Without one nothing can be see-through, and then nothing gets dark around an area."""
    true("picom is here", shutil.which("picom"))
    owner = lambda: x().get_selection_owner(atom("_NET_WM_CM_S0"))
    process = subprocess.Popen(["picom", "--config", "/dev/null", "--backend", "xrender"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        wait("the compositor", owner, 10)
        time.sleep(1)
        yield
    finally:
        process.terminate()
        process.wait(10)
        wait("no compositor", lambda: not owner(), 5)
        time.sleep(0.5)


def differs(one, other, by=8):
    """The part of the pixels that is not the same, from 0 to 1."""
    one, other = pixels(one), pixels(other)
    if one.shape != other.shape:
        return 1.0
    return float((abs(one - other).max(axis=-1) > by).mean())


def is_like(one, other, by=2):
    one, other = pixels(one), pixels(other)
    return one.shape == other.shape and bool((abs(one - other) <= by).all())


def monitor():
    return W, H


def pattern(area):
    """What the page has at a place of the screen."""
    left, top, right, bottom = area
    y, x_ = numpy.mgrid[top:bottom, left:right]
    return numpy.stack([x_ & 255, y & 255, (x_ >> 8) | (y >> 8) << 3], axis=-1)


def page_picture(area):
    return Image.fromarray(pattern(area).astype("uint8"))


def place_of(picture, by=0):
    """Where on the page a capture was taken: left, top, right, bottom. Every pixel has to be right."""
    found = pixels(picture)
    r, g, b = (int(part) for part in found[0, 0])
    left, top = r | (b & 7) << 8, g | (b >> 3) << 8
    area = (left, top, left + picture.width, top + picture.height)
    wrong = (abs(found - pattern(area)) > by).any(axis=-1)
    if wrong.any():
        y, x_ = numpy.argwhere(wrong)[0]
        raise Fail(f"{int(wrong.sum())} of {wrong.size} pixels are not from the page at {area}; the first at {x_}, {y}: {found[y, x_]}")
    return area


def box_of(picture, color, by=6):
    """Around everything that has this color, or None."""
    hits = numpy.argwhere((abs(pixels(picture) - color) <= by).all(axis=-1))
    if not len(hits):
        return None
    (top, left), (bottom, right) = hits.min(axis=0), hits.max(axis=0) + 1
    return int(left), int(top), int(right), int(bottom)


def plain(size, color, file=None):
    made = Image.new("RGB", size, color)
    if file:
        made.save(file)
    return made


def lettering(text, size=(620, 180), height=60, file=None):
    """A white picture with black words."""
    made = Image.new("RGB", size, "white")
    ImageDraw.Draw(made).text((40, 50), text, fill="black", font=ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", height))
    if file:
        made.save(file)
    return made


# Reading words from the screen

def runs(there, gap, least):
    """Where a row of true and false is true: start and end of each. A gap that is as small does not end it."""
    at = numpy.flatnonzero(there)
    if not len(at):
        return []
    cuts = numpy.flatnonzero(numpy.diff(at) > gap + 1)
    return [(int(a), int(b) + 1) for a, b in zip(at[[0, *(cuts + 1)]], at[[*cuts, -1]]) if b + 1 - a >= least]


def blue_buttons(picture):
    """The boxes of buttons in the accent color in this picture, and of red ones."""
    seen = pixels(picture)
    return colored_buttons((abs(seen - ACCENT) <= 12).all(axis=-1)) + colored_buttons((abs(seen - RED_BUTTON) <= 12).all(axis=-1))


def colored_buttons(blue):
    """`blue`: which pixels have the color."""
    found = []
    for top, bottom in runs(blue.sum(axis=1) >= 12, 0, 20):
        for left, right in runs(blue[top:bottom].sum(axis=0) >= 6, 6, 44):
            part = runs(blue[top:bottom, left:right].sum(axis=1) >= 12, 0, 20)
            if len(part) == 1 and 20 <= part[0][1] - part[0][0] <= 48 and blue[top + part[0][0]:top + part[0][1], left:right].mean() > 0.5:
                found.append((left, top + part[0][0], right, top + part[0][1]))
    return found


def words(area):
    """Every word there with its place. White on blue is not seen between dark words on white, so buttons are read alone."""
    whole = screen(area)
    found = read_words(whole, area)
    for left, top, right, bottom in blue_buttons(whole):
        if (left, top, right, bottom) != (0, 0, *whole.size):
            box = left + 2, top + 2, right - 2, bottom - 2
            place = tuple(int(n) for n in (area[0] + box[0], area[1] + box[1], area[0] + box[2], area[1] + box[3]))
            # Words that touch the edge of a picture are often not read.
            around = ImageOps.expand(whole.crop(box).convert("RGB"), 12, whole.convert("RGB").getpixel((left + 6, (top + bottom) // 2)))
            alone = read_words(around, (place[0] - 12, place[1] - 12, place[2] + 12, place[3] + 12))
            if alone:
                inside = lambda one: place[0] <= (one[0] + one[2]) / 2 <= place[2] and place[1] <= (one[1] + one[3]) / 2 <= place[3]
                found = [one for one in found if not inside(one[1])] + alone
    return found


def read_words(picture, area):
    large, best = 3, []
    gray = ImageOps.autocontrast(picture.convert("L"))
    gray = gray.resize((gray.width * large, gray.height * large), Image.LANCZOS)
    for picture in (gray, ImageOps.invert(gray)):
        file = io.BytesIO()
        picture.save(file, "PNG")
        said = subprocess.run(["tesseract", "stdin", "stdout", "--psm", "11", "-l", "eng", "tsv"], input=file.getvalue(), capture_output=True, timeout=60,
                              env=os.environ | {"OMP_THREAD_LIMIT": "2"}).stdout.decode("utf-8", "replace")
        found = []
        for line in said.splitlines()[1:]:
            parts = line.split("\t")
            if len(parts) == 12 and parts[11].strip() and float(parts[10]) > 20:
                left, top, w, h = (int(part) // large for part in parts[6:10])
                found.append((parts[11].strip(), (area[0] + left, area[1] + top, area[0] + left + w, area[1] + top + h)))
        if sum(len(word) for word, _ in found) > sum(len(word) for word, _ in best):
            best = found
    return best


def bare(text):
    return re.sub(r"[^a-z0-9]", "", text.lower())


class Said(str):
    """Words that were read from the screen, where a dot or a space can be lost, and one letter of a long text can be wrong.
    It is the same as what it has."""

    # Letters that look the same: "QR" is often read as "OR".
    ALIKE = str.maketrans("0q1i5", "oolls")

    def __contains__(self, text):
        wanted, own = bare(text), str(self)
        if wanted in bare(own):
            return True
        alike = lambda text: bare(text).translate(self.ALIKE)
        if len(wanted) >= 14 and alike(text) in alike(own):
            return True
        return len(wanted) >= 14 and find_words(text, [(word, (0, 0, 0, 0)) for word in own.split()], 0.92) is not None

    def __eq__(self, text):
        return text in self

    def __ne__(self, text):
        return text not in self

    __hash__ = str.__hash__


def find_words(text, found, least=0.82):
    """The place of these words, even when a letter was read wrong. None when they are not there. The lowest place, as a
    button can have a word of the title above it."""
    wanted, count, found = bare(text), len(text.split()), [one for one in found if bare(one[0])]
    best, place = 0.0, None
    for i in range(len(found)):
        for n in range(max(1, count - 1), count + 2):
            some = found[i:i + n]
            likeness = difflib.SequenceMatcher(None, wanted, bare("".join(word for word, _ in some)), autojunk=False).ratio()
            if likeness >= best:
                boxes = [box for _, box in some]
                best, place = likeness, (min(b[0] for b in boxes), min(b[1] for b in boxes), max(b[2] for b in boxes), max(b[3] for b in boxes))
    return place if best >= least else None


# The clipboard

def _from_clipboard(kind):
    try:
        done = subprocess.run(["xclip", "-selection", "clipboard", "-o", "-t", kind], capture_output=True, timeout=8)
    except subprocess.TimeoutExpired:
        raise Fail(f"the clipboard gives no answer for {kind}") from None
    return done.stdout if done.returncode == 0 else None


def clipboard_kinds():
    return [kind for kind in (_from_clipboard("TARGETS") or b"").decode().split() if kind not in ("TARGETS", "TIMESTAMP", "MULTIPLE", "SAVE_TARGETS", "DELETE")]


def copied_text():
    found = _from_clipboard("UTF8_STRING") if "UTF8_STRING" in clipboard_kinds() else None
    return None if found is None else found.decode("utf-8", "replace")


def copied_picture():
    found = _from_clipboard("image/png") if "image/png" in clipboard_kinds() else None
    if not found:
        return None
    picture = Image.open(io.BytesIO(found))
    picture.load()
    return picture


def copied_files():
    from urllib.parse import unquote, urlparse
    found = _from_clipboard("text/uri-list") if "text/uri-list" in clipboard_kinds() else None
    return [unquote(urlparse(line.strip()).path) for line in (found or b"").decode().splitlines() if line.startswith("file:")]


def copy(what=None):
    """Text, a picture, or nothing."""
    if what is None:
        xrequest.SetSelectionOwner(display=x().display, window=0, selection=atom("CLIPBOARD"), time=X.CurrentTime)
        x().sync()
        return
    kind, data = "UTF8_STRING", what
    if isinstance(what, str):
        data = what.encode()
    else:
        file = io.BytesIO()
        what.save(file, "PNG")
        kind, data = "image/png", file.getvalue()
    given = subprocess.Popen(["xclip", "-selection", "clipboard", "-i", "-t", kind], stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    given.communicate(data, timeout=10)
    wait("the clipboard has it", lambda: kind in clipboard_kinds(), 5)


# Windows

class Window(SimpleNamespace):
    """`area`: what is seen of it. `start`: where its picture begins, which is further out when GTK draws a shadow."""

    @property
    def size(self):
        return self.area[2] - self.area[0], self.area[3] - self.area[1]

    @property
    def middle(self):
        return (self.area[0] + self.area[2]) // 2, (self.area[1] + self.area[3]) // 2

    def close(self):
        ask_window(self.handle, "WM_PROTOCOLS", atom("WM_DELETE_WINDOW"), X.CurrentTime, to_itself=True)


def object_of(handle):
    return x().create_resource_object("window", handle)


def ask_window(handle, what, *values, to_itself=False):
    window = object_of(handle)
    message = xevent.ClientMessage(window=window, client_type=atom(what), data=(32, [*values, *[0] * (5 - len(values))]))
    if to_itself:
        window.send_event(message)
    else:
        root().send_event(message, event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask)
    x().sync()


def _look_at(window, is_free):
    try:
        about, size = window.get_attributes(), window.get_geometry()
        if about.map_state != X.IsViewable or about.win_class != X.InputOutput:
            return None
        at = root().translate_coords(window, 0, 0)
        left, top = at.x, at.y
    except Exception:
        return None
    area = (left, top, left + size.width, top + size.height)
    try:
        cut = window.shape_query_extents()
        if cut.bounding_shaped:
            area = (left + cut.bounding_shape_extents_x, top + cut.bounding_shape_extents_y,
                    left + cut.bounding_shape_extents_x + cut.bounding_shape_extents_width, top + cut.bounding_shape_extents_y + cut.bounding_shape_extents_height)
    except Exception:
        pass
    extents = numbers(window, "_GTK_FRAME_EXTENTS")
    if len(extents) == 4:
        area = (left + extents[0], top + extents[2], left + size.width - extents[1], top + size.height - extents[3])
    if area[2] - area[0] < 3 or area[3] - area[1] < 3:
        return None
    return Window(handle=window.id, title=text_of(window, "_NET_WM_NAME") or text_of(window, "WM_NAME"), kind="free" if is_free else "managed", area=area,
                  start=(left, top), inner=(extents[0], extents[2]) if len(extents) == 4 else (0, 0))


def windows_of(process=None):
    """The windows that are shown, the lowest first."""
    found, one_client = [], ~x().display.info.resource_id_mask
    clients = set(numbers(root(), "_NET_CLIENT_LIST_STACKING"))
    try:
        above_all = root().query_tree().children
    except Exception:
        return []
    everything = [(window, True) for window in above_all if window.id not in clients] + [(object_of(handle), False) for handle in clients]
    belongs = set()
    if process is not None:
        belongs = {window.id & one_client for window, _ in everything if process in numbers(window, "_NET_WM_PID")}
    order = {}
    for n, window in enumerate(above_all):
        order[window.id] = n
    for window, is_free in everything:
        if process is not None and window.id & one_client not in belongs:
            continue
        about = _look_at(window, is_free)
        if about is None or is_free and process is None and not about.title:
            continue
        # The window manager puts a frame around it, which is what the tree has.
        outer = window
        for _ in range(4):
            if outer.id in order:
                break
            try:
                parent = outer.query_tree().parent
            except Exception:
                break
            # 0 above the root.
            if not hasattr(parent, "id"):
                break
            outer = parent
        about.order = order.get(getattr(outer, "id", 0), 0)
        found.append(about)
    return sorted(found, key=lambda window: window.order)


def front():
    return next(iter(numbers(root(), "_NET_ACTIVE_WINDOW")), 0)


def to_front(handle):
    for tries_left in (3, 2, 1, 0):
        ask_window(handle, "_NET_ACTIVE_WINDOW", 2, X.CurrentTime, 0)
        try:
            wait("it is in front", lambda: front() == handle, 1.2)
            break
        except Fail:
            # Another window can have asked for the keyboard at the same time.
            if not tries_left:
                raise
    time.sleep(0.15)


def resize(handle, left, top, w, h):
    object_of(handle).configure(x=left, y=top, width=w, height=h)
    x().sync()
    time.sleep(0.5)


# The page behind

# With this a window of `page.py` belongs to the window manager, still without a title bar. One that does not is above the
# capture screen for good and takes its clicks, and OddSnap does not find it as a window, as the C# app does not either.
MANAGED = """import runpy, sys, tkinter
def managed(window, _):
    window.attributes("-type", "splash")
    window.attributes("-topmost", True)
tkinter.Tk.overrideredirect = managed
sys.argv = sys.argv[1:]
runpy.run_path(sys.argv[0], run_name="__main__")"""


class Page:
    def __init__(self, kind, *more):
        WORK.mkdir(exist_ok=True)
        self.log = WORK / f"{kind}-{time.time_ns()}.jsonl"
        how = ["-c", MANAGED] if "managed" in more else []
        self.process = subprocess.Popen([sys.executable, *how, str(HERE / "page.py"), kind, str(self.log), *map(str, more)])
        self.title = {"pattern": "Page", "long": "Long page", "notes": "Notes"}.get(kind) or str(more[0])
        wait(f"the {kind} page", lambda: any(event["what"] == "ready" for event in self.heard()), 30)
        time.sleep(0.4)

    @property
    def about(self):
        return next((window for window in windows_of() if window.title == self.title), None)

    @property
    def window(self):
        return wait(f"the window {self.title}", lambda: self.about, 5).handle

    def heard(self, since=0.0, what=None):
        if not self.log.exists():
            return []
        events = [json.loads(line) for line in self.log.read_text(encoding="utf-8").splitlines() if line.endswith("}")]
        return [event for event in events if event["time"] >= since and what in (None, event["what"])]

    def text(self):
        return Path(f"{self.log}.txt").read_text(encoding="utf-8")

    def to_front(self):
        if front() != self.window:
            to_front(self.window)

    def close(self):
        self.process.kill()
        self.process.wait()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()


# The desktop around it: the panel with the icon, notifications, the file manager and what keeps the screen on

DESKTOP = """<node>
<interface name="org.kde.StatusNotifierWatcher">
  <method name="RegisterStatusNotifierItem"><arg type="s" direction="in"/></method>
  <method name="RegisterStatusNotifierHost"><arg type="s" direction="in"/></method>
  <property name="RegisteredStatusNotifierItems" type="as" access="read"/>
  <property name="IsStatusNotifierHostRegistered" type="b" access="read"/>
  <property name="ProtocolVersion" type="i" access="read"/>
  <signal name="StatusNotifierItemRegistered"><arg type="s"/></signal>
  <signal name="StatusNotifierHostRegistered"/>
</interface>
<interface name="org.freedesktop.Notifications">
  <method name="Notify"><arg type="s" direction="in"/><arg type="u" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="as" direction="in"/><arg type="a{sv}" direction="in"/><arg type="i" direction="in"/><arg type="u" direction="out"/></method>
  <method name="CloseNotification"><arg type="u" direction="in"/></method>
  <method name="GetCapabilities"><arg type="as" direction="out"/></method>
  <method name="GetServerInformation"><arg type="s" direction="out"/><arg type="s" direction="out"/><arg type="s" direction="out"/><arg type="s" direction="out"/></method>
</interface>
<interface name="org.freedesktop.FileManager1">
  <method name="ShowItems"><arg type="as" direction="in"/><arg type="s" direction="in"/></method>
  <method name="ShowFolders"><arg type="as" direction="in"/><arg type="s" direction="in"/></method>
  <method name="ShowItemProperties"><arg type="as" direction="in"/><arg type="s" direction="in"/></method>
</interface>
<interface name="org.freedesktop.ScreenSaver">
  <method name="Inhibit"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="u" direction="out"/></method>
  <method name="UnInhibit"><arg type="u" direction="in"/></method>
</interface>
<interface name="org.freedesktop.portal.Settings">
  <method name="Read"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="v" direction="out"/></method>
  <method name="ReadOne"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="v" direction="out"/></method>
  <method name="ReadAll"><arg type="as" direction="in"/><arg type="a{sa{sv}}" direction="out"/></method>
  <property name="version" type="u" access="read"/>
  <signal name="SettingChanged"><arg type="s"/><arg type="s"/><arg type="v"/></signal>
</interface>
</node>"""
WATCHER, PORTAL = "org.kde.StatusNotifierWatcher", "org.freedesktop.portal.Desktop"
PLACES = {
    WATCHER: "/StatusNotifierWatcher", "org.freedesktop.Notifications": "/org/freedesktop/Notifications",
    "org.freedesktop.FileManager1": "/org/freedesktop/FileManager1", "org.freedesktop.ScreenSaver": "/org/freedesktop/ScreenSaver",
    "org.freedesktop.portal.Settings": "/org/freedesktop/portal/desktop",
}


class Desktop:
    """Owns these names before OddSnap starts, and remembers everything that it was asked."""

    def __init__(self):
        self.bus = Gio.bus_get_sync(Gio.BusType.SESSION)
        self.items, self.told, self.awake, self.lock = [], [], {}, threading.Lock()
        self.look = {
            "org.freedesktop.appearance": {"color-scheme": GLib.Variant("u", 0), "contrast": GLib.Variant("u", 0), "accent-color": GLib.Variant("(ddd)", (0.2, 0.4, 0.9))},
            "org.gnome.desktop.interface": {"enable-animations": GLib.Variant("b", True)},
        }
        self.names = {}
        for one in Gio.DBusNodeInfo.new_for_xml(DESKTOP).interfaces:
            self.bus.register_object(PLACES[one.name], one, self.asked, self.read, None)
            name = PORTAL if "portal" in one.name else one.name
            # A real one may be there already.
            self.names[name] = Gio.bus_own_name_on_connection(self.bus, name, Gio.BusNameOwnerFlags.REPLACE | Gio.BusNameOwnerFlags.ALLOW_REPLACEMENT, None, None)
        loop = GLib.MainLoop()
        threading.Thread(target=loop.run, daemon=True).start()
        for name in self.names:
            wait(f"the name {name}", lambda: self.owns(name), 10)

    def owns(self, name):
        try:
            return ask(self.bus, "org.freedesktop.DBus", "/", "org.freedesktop.DBus", "GetNameOwner", GLib.Variant("(s)", (name,)))[0] == self.bus.get_unique_name()
        except GLib.Error:
            return False

    def asked(self, _bus, sender, _path, _interface, method, given, answer):
        what, reply = given.unpack(), None
        with self.lock:
            if method == "RegisterStatusNotifierItem":
                self.items.append(what[0] if not what[0].startswith("/") else sender)
            elif method in ("GetCapabilities",):
                reply = GLib.Variant("(as)", (["body", "actions"],))
            elif method == "GetServerInformation":
                reply = GLib.Variant("(ssss)", ("use", "OddSnap", "1", "1.2"))
            elif method == "Notify":
                self.told.append(SimpleNamespace(what="notice", time=time.time(), title=what[3], body=what[4], icon=what[2], hints=what[6]))
                reply = GLib.Variant("(u)", (len(self.told),))
            elif method in ("ShowItems", "ShowFolders", "ShowItemProperties"):
                self.told.append(SimpleNamespace(what=method, time=time.time(), files=what[0]))
            elif method == "Inhibit":
                number = len(self.told) + 1
                self.awake[number] = what
                self.told.append(SimpleNamespace(what="awake", time=time.time(), why=what))
                reply = GLib.Variant("(u)", (number,))
            elif method == "UnInhibit":
                self.awake.pop(what[0], None)
            elif method in ("Read", "ReadOne"):
                value = self.look.get(what[0], {}).get(what[1])
                if value is None:
                    return answer.return_dbus_error("org.freedesktop.portal.Error.NotFound", "Requested setting not found")
                # The older one has it in one more.
                reply = GLib.Variant("(v)", (GLib.Variant("v", value) if method == "Read" else value,))
            elif method == "ReadAll":
                wanted = [name.rstrip("*") for name in what[0]] or [""]
                reply = GLib.Variant("(a{sa{sv}})", ({name: values for name, values in self.look.items() if any(name.startswith(start) for start in wanted)},))
        answer.return_value(reply)

    def read(self, _bus, _sender, _path, _interface, name):
        return {
            "RegisteredStatusNotifierItems": lambda: GLib.Variant("as", self.items), "IsStatusNotifierHostRegistered": lambda: GLib.Variant("b", True),
            "ProtocolVersion": lambda: GLib.Variant("i", 0), "version": lambda: GLib.Variant("u", 2),
        }[name]()

    def set_look(self, space, key, value):
        """The user changes the look of the desktop."""
        self.look[space][key] = value
        self.bus.emit_signal(None, PLACES["org.freedesktop.portal.Settings"], "org.freedesktop.portal.Settings", "SettingChanged", GLib.Variant("(ssv)", (space, key, value)))
        time.sleep(0.7)

    def set_dark(self, is_dark):
        self.set_look("org.freedesktop.appearance", "color-scheme", GLib.Variant("u", 1 if is_dark else 2))

    def heard(self, what, since=0.0):
        with self.lock:
            return [one for one in self.told if one.what == what and one.time >= since]


def ask(bus, name, path, interface, method, given=None, seconds=4):
    return bus.call_sync(name, path, interface, method, given, None, Gio.DBusCallFlags.NONE, int(seconds * 1000), None).unpack()


# What can be read in the windows of GTK

STATES = {1: "active", 4: "on", 8: "enabled", 9: "expandable", 10: "open", 12: "keyboard", 20: "on", 23: "chosen", 24: "sensitive", 25: "showing"}
READS = "org.a11y.atspi."


# Names of `use`, which has those of Windows, and what GTK calls the same.
ALSO = {"edit": ("text", "entry", "text box"), "check box": ("check box", "switch", "toggle button"), "radio button": ("radio button", "check box"), "text": ("label",)}


class Part:
    """One part of a window, as a screen reader finds it."""

    def __init__(self, reader, name, path, window, depth):
        self.reader, self.bus_name, self.path, self.window, self.depth = reader, name, path, window, depth
        self.name = self.get("Accessible", "Name") or ""

    # Asked for when it is needed: there can be hundreds of parts.

    @functools.cached_property
    def kind(self):
        return (self.ask("Accessible", "GetRoleName") or ("",))[0].replace("push button", "button")

    @functools.cached_property
    def state(self):
        low, high = [*(self.ask("Accessible", "GetState") or ([0, 0],))[0], 0, 0][:2]
        return {word for bit, word in STATES.items() if (low | high << 32) >> bit & 1}

    @functools.cached_property
    def area(self):
        return self.measure()

    def ask(self, interface, method, given=None):
        try:
            return ask(self.reader, self.bus_name, self.path, READS + interface, method, given, 2)
        except GLib.Error:
            return None

    def get(self, interface, name):
        try:
            return ask(self.reader, self.bus_name, self.path, "org.freedesktop.DBus.Properties", "Get", GLib.Variant("(ss)", (READS + interface, name)), 2)[0]
        except GLib.Error:
            return None

    def measure(self):
        # GTK only knows where it is in its window.
        found = self.ask("Component", "GetExtents", GLib.Variant("(u)", (1,))) if self.window else None
        if not found:
            return 0, 0, 0, 0
        left, top, w, h = found[0]
        left, top = left + self.window.start[0] + self.window.inner[0], top + self.window.start[1] + self.window.inner[1]
        return left, top, left + w, top + h

    def children(self):
        return (self.ask("Accessible", "GetChildren") or ([],))[0]

    @property
    def middle(self):
        return (self.area[0] + self.area[2]) // 2, (self.area[1] + self.area[3]) // 2

    @property
    def is_shown(self):
        return "showing" in self.state and (self.is_row or self.area[2] > self.area[0] and self.area[3] > self.area[1])

    @property
    def is_row(self):
        return self.kind.endswith("menu item")

    def has(self, word):
        """on, off, chosen, sensitive, disabled, keyboard, open"""
        if word == "off":
            return self.kind in ("switch", "check box", "toggle button") and "on" not in self.state
        return "sensitive" not in self.state if word == "disabled" else word in self.state

    @property
    def value(self):
        """A number of a slider, or what is typed in a field."""
        found = self.get("Value", "CurrentValue")
        return self.text if found is None else found

    left = property(lambda self: self.area[0])
    top = property(lambda self: self.area[1])
    right = property(lambda self: self.area[2])
    bottom = property(lambda self: self.area[3])

    @property
    def text(self):
        return self.written(2)

    def written(self, depth):
        """GTK gives the text of a field to a part inside of it."""
        found = self.ask("Text", "GetText", GLib.Variant("(ii)", (0, -1)))
        if found and not found[0] and self.kind != "label":
            # The end -1 is the whole text for most parts, but nothing at all for the fields of GTK. Those know how much it is.
            found = self.ask("Text", "GetText", GLib.Variant("(ii)", (0, self.get("Text", "CharacterCount") or 0)))
        if found and found[0] or not depth or self.kind == "label":
            return found[0] if found else ""
        inside = (Part(self.reader, *child, self.window, self.depth + 1) for child in self.children())
        return next((text for text in (part.written(depth - 1) for part in inside if part.kind in ALSO["edit"]) if text), "")

    @property
    def is_in_view(self):
        area, (at_x, at_y) = self.window.area, self.middle
        # The title bar and what is rolled below it.
        return area[0] < at_x < area[2] and area[1] + 50 < at_y < area[3] - 8

    def act(self):
        """Without the mouse, as a screen reader does it."""
        true(f"{self!r} can be used", (self.ask("Action", "DoAction", GLib.Variant("(i)", (0,))) or (False,))[0])

    def show(self):
        """Rolls the page until it is seen."""
        # The bar at the top does not roll, and its controls are higher than what `is_in_view` counts as the page.
        left, top, right, _ = self.window.area
        if self.window.kind == "managed" and top <= self.top and self.bottom <= top + 50 and left <= self.left and self.right <= right:
            return
        for _ in range(60):
            if self.is_in_view:
                return
            move(self.window.area[2] - 120, self.window.middle[1])
            wheel(-1 if self.middle[1] > self.window.middle[1] else 1)
            time.sleep(0.03)
            before, self.area = self.area, self.measure()
            if self.area == before:
                time.sleep(0.15)
                self.area = self.measure()
        raise Fail(f"{self!r} does not come into view")

    def click(self, button="left", times=1):
        if self.is_row:
            # Menus are windows of their own, and GTK does not say where.
            return self.act()
        self.show()
        # In the middle of a field for a number can be its button for one less.
        click(self.left + 20 if self.kind == "spin button" else self.middle[0], self.middle[1], button, times)

    def __repr__(self):
        return f"{self.kind} {self.name!r} {self.area} {' '.join(sorted(self.state - {'showing', 'enabled'}))}"


class MenuRow(Part):
    """A row of a menu of GTK. Those are not among the parts of a window, so they are read from the screen."""

    def __init__(self, name, area, window, state):
        self.name, self.path, self.window, self.depth, self.kind, self.area, self.state = name, f"menu/{name}", window, 1, "menu item", area, state

    def ask(self, *_):
        return None

    get = ask

    def click(self, button="left", times=1):
        click(*self.middle, button, times)

    act = click


# What the menus of the settings say.
MENU_NAMES = (
    "Copy image", "Copy GIF", "Copy video", "Copy link", "Copy previous link", "Upload now", "Upload again", "Uploading...", "Open in", "Edit", "Pin on top", "Print",
    "Make smaller", "Open in default app", "Show in folder", "Delete", "ChatGPT", "Claude", "Gemini", "Google Lens", "Move up", "Move down", "Move to More menu",
    "Pin to toolbar", "Add shortcut", "Change shortcut", "Clear shortcut", "File name", "OCR text", "Exact match", "Re-upload", "Retry upload",
    # Those that GTK has for every field.
    "Cut", "Copy", "Paste", "Select All", "Insert Emoji",
)
_menus = {}


def menu_name(said):
    """The name of a row with these words. A tick or an arrow beside it can be read as a letter."""
    said = [word for word in said if not re.match(r"(alt|ctrl|shift)\W", word, re.I)]
    best = (0.0, 0, "")
    for some in (said, said[1:] if said and len(bare(said[0])) < 3 else said, said[:-1] if said and len(bare(said[-1])) < 2 else said):
        for name in MENU_NAMES:
            likeness = difflib.SequenceMatcher(None, bare(name), bare("".join(some)), autojunk=False).ratio()
            best = max(best, (likeness, len(name), name))
    return best[2] if best[0] >= 0.82 else ""


def menu_rows(menu, window):
    """The rows of a menu of GTK, from the top. Nothing for a list or a hint, which are such windows too."""
    seen = screen(menu.area)
    key = menu.area, seen.tobytes()
    if key not in _menus:
        lines = []
        for word, box in sorted(words(menu.area), key=lambda one: one[1][1] + one[1][3]):
            middle = (box[1] + box[3]) / 2
            line = next((line for line in lines if abs(line[0] - middle) < 9), None)
            if line is None:
                lines.append(line := (middle, []))
            line[1].append((word, box))
        found, light = [], numpy.asarray(seen.convert("L")).astype(int)
        for _, line in lines:
            line.sort(key=lambda one: one[1][0])
            name = menu_name([word for word, _ in line])
            if not name:
                continue
            # Those of the name, without a tick before it.
            boxes = [box for word, box in line if len(bare(word)) > 1] or [box for _, box in line]
            left, top, right, bottom = (pick(box[n] for box in boxes) for n, pick in enumerate((min, min, max, max)))
            near = lambda x0, x1: light[max(top - menu.area[1], 0):bottom - menu.area[1], max(x0 - menu.area[0], 0):max(x1 - menu.area[0], 1)]
            behind = int(numpy.median(near(left, right)))
            state = {"showing"}
            if abs(near(left, right) - behind).max() > 150:
                state.add("sensitive")
            if abs(near(left - 26, left - 5) - behind).max() > 120:
                state.add("on")
            found.append(MenuRow(name, (left, top - 6, right, bottom + 6), window, state))
        _menus.clear()
        _menus[key] = found if len(lines) >= 3 and len(found) >= 2 else []
    return _menus[key]


def drawn(area, window):
    """What `Part` has, for something that was found on the screen."""
    middle = (area[0] + area[2]) // 2, (area[1] + area[3]) // 2
    return SimpleNamespace(left=area[0], top=area[1], right=area[2], bottom=area[3], area=area, middle=middle, window=window, has=lambda _: False,
                           click=lambda button="left", times=1: click(*middle, button, times))


# Programs that are not there

# Where these checks still find them.
KEPT = WORK / "kept"
_taken = []


def take_away(name):
    """OddSnap finds no program with this name until the check ends. It also looks where the system has its own, so another
    PATH is not enough."""
    if not os.environ.get("CI"):
        raise Fail("programs are only taken away on a machine of GitHub")
    folders = dict.fromkeys(os.path.realpath(folder) for folder in (*os.environ["PATH"].split(":"), "/usr/local/bin", "/usr/bin", "/bin", "/snap/bin") if folder != str(KEPT))
    for file in [Path(folder) / name for folder in folders]:
        if not file.is_file():
            continue
        away = f"{file}.away"
        subprocess.run(["sudo", "mv", str(file), away], check=True, timeout=20)
        _taken.append((away, file))
        KEPT.mkdir(parents=True, exist_ok=True)
        if not (KEPT / name).is_symlink():
            (KEPT / name).symlink_to(away)
    if not os.environ["PATH"].startswith(f"{KEPT}:"):
        os.environ["PATH"] = f"{KEPT}:{os.environ['PATH']}"


def put_back():
    while _taken:
        away, file = _taken[-1]
        subprocess.run(["sudo", "mv", away, str(file)], check=True, timeout=20)
        _taken.pop()
    shutil.rmtree(KEPT, ignore_errors=True)
    os.environ["PATH"] = os.environ["PATH"].removeprefix(f"{KEPT}:")


# The app

class Row(SimpleNamespace):
    """One in the menu of the icon."""


class App:
    # The one of this run.
    now = None
    # The last messages that were read, for a check that waits for another one.
    told = []

    def __init__(self, program, desktop):
        App.now = self
        self.program, self.desktop, self.process, self.wanted, self.reader, self.item = str(program), desktop, None, None, None, None
        self.output = WORK / "output.txt"

    # Starting and ending

    def environment(self):
        return os.environ | {"HOME": str(HOME), "GTK_A11Y": "atspi", "PATH": f"{WORK / 'bin'}:{os.environ['PATH'].removeprefix(f'{KEPT}:')}", "NO_AT_BRIDGE": "0", "XDG_CURRENT_DESKTOP": "Openbox"}

    def start(self, settings=None, arguments=(), is_new=False):
        self.stop()
        if is_new:
            for folder in (DATA, HISTORY, TRASH):
                shutil.rmtree(folder, ignore_errors=True)
        DATA.mkdir(parents=True, exist_ok=True)
        # Nothing stays of the check before this one.
        self.wanted = settings or {}
        # None is one that the file does not have.
        there = {key: value for key, value in (USUAL | self.wanted).items() if value is not None}
        (DATA / "settings.json").write_text(json.dumps(there), encoding="utf-8")
        self.launch(*arguments)

    def launch(self, *arguments, **more):
        with self.desktop.lock:
            self.desktop.items.clear()
        self.item = None
        with open(self.output, "ab") as output:
            self.process = subprocess.Popen([self.program, *arguments], env=self.environment() | more, stdout=output, stderr=output, cwd=WORK)
        try:
            began = time.time()
            wait("the icon in the panel", lambda: not self.is_running() or self.tray_item() or time.time() - began > 4 and self.setup(), 25)
        except Fail as why:
            # The setup comes before the icon, as in the C# app: with settings that say nothing it is a new account.
            if self.setup():
                return time.sleep(0.5)
            # Where it hangs.
            subprocess.run(["sudo", "gdb", "-p", str(self.process.pid), "-batch", "-ex", "thread apply all bt 40"], timeout=120)
            raise Fail(f"{why}; process {self.process.pid}, icons {self.desktop.items}, asked for {self.desktop.told}\n{self.log()[-3000:]}\n{self.output.read_text(errors='replace')[-2000:]}") from None
        if not self.is_running():
            raise Fail(f"it ended with {self.process.returncode}: {self.output.read_text(errors='replace')[-800:]}")
        wait("it answers", self.answers, 20)
        time.sleep(0.5)

    def restart(self):
        """As it is after signing in again. Its own way out, so that everything is written."""
        self.quit()
        self.launch()

    def quit(self):
        if self.is_running():
            self.tray("Quit")
            self.wait_end()

    def wait_end(self, seconds=15):
        try:
            return self.process.wait(seconds)
        except subprocess.TimeoutExpired:
            raise Fail(f"it still runs after {seconds} seconds") from None

    def stop(self):
        if self.is_running():
            self.process.kill()
            self.process.wait()
            time.sleep(0.2)

    def process_name(self):
        return Path(f"/proc/{self.process.pid}/comm").read_text().strip()

    def is_running(self):
        return self.process is not None and self.process.poll() is None

    def how_it_ended(self):
        """The code, what it wrote, and where it was when the system ended it."""
        code = self.process.poll()
        said = f"it ended with {code}: {self.output.read_text(errors='replace')[-1500:]}"
        core = Path(f"/tmp/use/core.{self.process.pid}")
        if code and code < 0 and core.exists():
            done = subprocess.run(["sudo", "-n", "gdb", str(self.program), str(core), "-batch", "-ex", "bt 40", "-ex", "info threads"], capture_output=True, text=True, timeout=180)
            said += "\n" + done.stdout[-7000:]
        return said

    def run(self, *arguments, wait_for=True, cwd=WORK):
        """A command, as from a terminal."""
        started = subprocess.Popen([self.program, *map(str, arguments)], env=self.environment(), cwd=cwd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        if wait_for:
            started.wait(15)
        time.sleep(0.3)
        return started

    def setup(self):
        """The window of the first start, once its buttons can be read."""
        try:
            return next((window for window in self.windows("OddSnap") if window.kind == "managed"), None) if self.find("Next", "Skip setup", "Get started") else None
        except GLib.Error:
            return None

    def answers(self):
        """Its main thread does something: it fills the menu. There is none during the setup."""
        if not self.tray_item():
            return bool(self.setup())
        try:
            self.about_menu("AboutToShow", GLib.Variant("(i)", (0,)))
            return bool(self.about_menu("GetLayout", GLib.Variant("(iias)", (0, -1, [])))[1][2])
        except GLib.Error:
            return False

    # What it wrote

    def settings(self):
        return json.loads((DATA / "settings.json").read_text(encoding="utf-8-sig"))

    def log(self):
        return "".join(file.read_text(encoding="utf-8", errors="replace") for file in sorted((DATA / "logs").glob("*.log")))

    def history(self, table="history_entries"):
        file = HISTORY / "history.db"
        if not file.exists():
            return []
        base = sqlite3.connect(f"file:{file}?mode=ro", uri=True, timeout=5)
        try:
            base.row_factory = sqlite3.Row
            return [dict(row) for row in base.execute(f"select * from {table}")]
        finally:
            base.close()

    def memory(self):
        """Bytes of its own, and open files."""
        if not self.is_running():
            raise Fail(self.how_it_ended())
        about = Path(f"/proc/{self.process.pid}/smaps_rollup").read_text()
        own = sum(int(found) for found in re.findall(r"^Private_\w+:\s+(\d+) kB", about, re.M))
        return own * 1024, len(os.listdir(f"/proc/{self.process.pid}/fd"))

    # Its windows

    def windows(self, title=None):
        found = windows_of(self.process.pid) if self.process else []
        return [window for window in found if title is None or window.title == title]

    def window(self, title, seconds=8.0):
        found = wait(f"a window {title!r}", lambda: self.windows(title), seconds)[0]
        # GTK shows a window a moment before its parts are there. Those that OddSnap draws have none.
        if found.kind == "managed" and not text_of(object_of(found.handle), "WM_CLASS").startswith("OddSnap"):
            end = time.time() + 2
            while time.time() < end and not self.parts(title):
                time.sleep(0.05)
            # The app moves it to the middle once the window manager has it. A click before that is one on the page behind it.
            end, since = time.time() + 2, time.time()
            while time.time() < end and time.time() - since < 0.25:
                time.sleep(0.05)
                now = next(iter(self.windows(title)), found)
                if now.area != found.area:
                    since = time.time()
                found = now
        return found

    def no_window(self, title, seconds=6.0):
        wait(f"no window {title!r}", lambda: not self.windows(title), seconds)

    def small_ones(self):
        """Messages, previews, pins and bars: everything without a title bar, the newest last."""
        return [window for window in self.windows() if window.kind == "free" and window.size[0] < W]

    # The windows of GTK

    def parts(self, window=None):
        """`window`: only of windows with this title."""
        if self.reader is None:
            address = ask(self.desktop.bus, "org.a11y.Bus", "/org/a11y/bus", "org.a11y.Bus", "GetAddress")[0]
            flags = Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION
            self.reader = Gio.DBusConnection.new_for_address_sync(address, flags, None, None)
        registry = "/org/a11y/atspi/accessible/root"
        programs = ask(self.reader, READS + "Registry", registry, READS + "Accessible", "GetChildren")[0]
        shown, found = self.windows(), []

        def below(name, path, inside, depth):
            part = Part(self.reader, name, path, inside, depth)
            found.append(part)
            if depth < 45:
                for child in part.children():
                    below(*child, inside, depth + 1)

        for name, path in programs:
            try:
                number = ask(self.reader, "org.freedesktop.DBus", "/", "org.freedesktop.DBus", "GetConnectionUnixProcessID", GLib.Variant("(s)", (name,)))[0]
            except GLib.Error:
                continue
            if not self.process or number != self.process.pid:
                continue
            for child in Part(self.reader, name, path, None, 0).children():
                title = Part(self.reader, *child, None, 0).name
                if window not in (None, title):
                    continue
                # Messages have the same title as the setup, and one to choose a folder too. Those have another size.
                own = [one for one in reversed(shown) if one.kind == "managed" and one.title == title and not text_of(object_of(one.handle), "WM_CLASS").startswith("OddSnap")]
                if len(own) > 1:
                    size = ((Part(self.reader, *child, None, 0).ask("Component", "GetExtents", GLib.Variant("(u)", (1,))) or ((0, 0, 0, 0),))[0])[2:]
                    own.sort(key=lambda one: abs(one.size[0] - size[0]) + abs(one.size[1] - size[1]))
                place = next(iter(own), None) or next((one for one in reversed(shown) if one.title == title), None) or next((one for one in reversed(shown) if one.kind == "managed"), None)
                if place:
                    below(*child, place, 0)
        settings = next((one for one in shown if one.title == SETTINGS), None)
        # A menu that is closed can still have its rows here, and those of an open one can be without names.
        found = [part for part in found if not part.is_row or part.name and part.is_shown]
        if settings and window in (None, SETTINGS) and not any(part.is_row for part in found):
            for one in shown:
                # The windows that OddSnap draws have its name as their class.
                if one.kind == "free" and not text_of(object_of(one.handle), "WM_CLASS").startswith("OddSnap") and one.size[0] < 600:
                    found += menu_rows(one, settings)
        return found

    def find(self, *names, window=None, kind=None):
        """The first part that has one of these names. What can be used goes before what is only text."""
        hits = [part for part in self.parts(window) if part.name in names and (kind in (None, part.kind) or part.kind in ALSO.get(kind, ())) and part.is_shown]
        return next((part for part in hits if part.kind != "label"), hits[0] if hits else None)

    def area_bar(self):
        """The bar beside an area that is changed before the capture. It is drawn into the capture screen, so it is found by
        its blue button, which the page has nowhere. Gives its window, itself, that button and the place of the X."""
        large = self.overlay()
        button = box_of(screen(), ACCENT, 12) if large else None
        # What is chosen on the other bars is as blue, but not as wide. Two at once are neither.
        if button is None or not 28 <= button[3] - button[1] <= 34 or not 60 <= button[2] - button[0] <= 300:
            return None
        left, top, right, bottom = button
        return large, (left - 110, top - 4, right + 40, bottom + 4), button, (right + 6, top + 2, right + 34, bottom - 2)

    def find_drawn(self, *names, window=None):
        """A button or a word in the small windows that OddSnap draws."""
        beside = self.area_bar() if window in (None, "OddSnap") else None
        if beside:
            large, whole, button, cancel = beside
            # White on blue is read better alone.
            said = words(whole) + words(button)
            if "Cancel" in names:
                return drawn(cancel, large)
            return next((drawn(button, large) for name in names if find_words(name, said)), None)
        # The bar of a recording first: its countdown does not wait until everything else is read.
        for one in sorted(reversed(self.windows()), key=lambda one: one.size[1] != 40):
            # GTK has its own way, and reading a whole window of the editor would take too long.
            if window not in (None, one.title) or one.title in (SETTINGS, EDITOR) or one.inner != (0, 0) or one.size[0] * one.size[1] > 700_000:
                continue
            # The dark panes around a recording. Reading them takes longer than a countdown.
            if one.title == "OddSnap" and one.kind == "free" and (one.size[0] >= 1000 or one.size[0] * one.size[1] > 200_000 or one.area[0] == 0):
                continue
            for name in names:
                # A question has the word of its red button in the title too, and white on red is not always read.
                if one.kind == "managed" and bare(one.title).startswith(bare(name)) and one.title.endswith("?"):
                    left, top, right, bottom = one.area[2] - 120, one.area[3] - 52, one.area[2] - 24, one.area[3] - 20
                    if is_near(color_at(left + 8, top + 8), (196, 43, 28), 24):
                        return drawn((left, top, right, bottom), one)
            said = self.said(one)
            # The bar of a countdown is as high, and has words on it.
            if one.title == "OddSnap" and one.kind == "free" and one.size[1] == 40 and find_words("Start now", said):
                # Here Cancel can be only an X.
                if "Cancel" in names:
                    return drawn((one.area[2] - 34, one.area[1] + 6, one.area[2] - 6, one.area[3] - 6), one)
            elif one.title == "OddSnap" and one.kind == "free" and one.size[1] == 40 and not find_words("Cancel", said):
                # The bar of a recording has only pictures. Its dot is red, but not while it is paused.
                # The page is in its round corners, and can be red too.
                red = pixels(screen((one.area[0] + 6, one.area[1] + 6, one.area[2] - 6, one.area[3] - 6)))
                is_paused = not ((red[..., 0] > 200) & (red[..., 1] < 90) & (red[..., 2] < 90)).any()
                for name, at in (("Discard", 20), ("Resume" if is_paused else "Pause", 56), ("Stop", 92)):
                    if name in names:
                        return drawn((one.area[2] - at - 14, one.area[1] + 6, one.area[2] - at + 14, one.area[3] - 6), one)
            for name in names:
                place = find_words(name, said)
                if place:
                    return drawn(place, one)
        return None

    def part(self, *names, window=None, kind=None, seconds=8.0):
        """What GTK has with this name, or else what is drawn with it."""
        began = time.time()

        def look():
            found = self.find(*names, window=window, kind=kind)
            return found or (self.find_drawn(*names, window=window) if time.time() - began > 0.6 else None)
        return wait(f"a part {' or '.join(names)}", look, seconds, 0.15)

    def press(self, *names, window=None, kind=None, seconds=8.0):
        """Clicks it with the mouse."""
        part = self.part(*names, window=window, kind=kind, seconds=seconds)
        try:
            part.click()
        except Fail:
            if not getattr(part, "is_row", False):
                raise
            self.press_words(part.name)
        time.sleep(0.3)
        return part

    def text(self, window=None):
        """Everything that windows of GTK say."""
        return "\n".join(part.name for part in self.parts(window) if part.name and part.is_shown)

    # Windows that OddSnap draws

    def said(self, window):
        """The words that are seen in it. Those below the picture of a preview are read better alone."""
        left, _, right, bottom = window.area
        # One with a longer text is higher.
        below = words((left, bottom - max(70, min(window.size[1] - 176, 120)), right, bottom)) if window.size[0] <= 360 and window.size[1] > 130 else []
        return words(window.area) + below

    def says(self, text, window=None, seconds=8.0):
        """The window that has these words, and where they are."""
        def look():
            beside = self.area_bar() if window in (None, "OddSnap") else None
            if beside:
                place = find_words(text, words(beside[1])) or find_words(text, words(beside[2]))
                return (Window(**vars(beside[0]) | {"area": beside[1]}), place) if place else None
            for one in reversed(self.windows()):
                if window in (None, one.title) and one.size[0] < W:
                    place = find_words(text, self.said(one))
                    if place:
                        return one, place
            return None
        return wait(f"the words {text!r}", look, seconds)

    def press_words(self, text, window=None, seconds=8.0):
        """Clicks a button that is drawn, by what is on it."""
        _, (left, top, right, bottom) = self.says(text, window, seconds)
        click((left + right) // 2, (top + bottom) // 2)
        time.sleep(0.3)

    # The capture screen

    def overlay(self):
        return next((window for window in self.windows("OddSnap") if window.size[0] >= W and window.size[1] >= H), None)

    def capture(self, *how):
        """Opens the capture screen. Without `how` with the shortcut."""
        if how:
            self.run(*how)
        else:
            keys("alt+shift+s")
        try:
            wait("the capture screen", self.overlay)
        except Fail as why:
            raise Fail(f"{why}; OddSnap {'runs' if self.is_running() else 'ended'} and {'answers' if self.is_running() and self.answers() else 'does not answer'}") from None
        time.sleep(0.25)

    def no_overlay(self, seconds=5.0):
        wait("the capture screen is gone", lambda: not self.overlay(), seconds)

    # Messages and previews

    def corner(self):
        """What stands in the corner at the bottom right, the newest last."""
        return [window for window in self.small_ones() if W - 16 <= window.area[2] <= W and 130 <= window.size[0] <= 360 and window.size[1] >= 40]

    def choose(self, name):
        """A row of the menu that is open."""
        self.press(name, seconds=5)

    def messages(self):
        """All words of each message, as title and as text."""
        def is_plain(window):
            """A message with a long text is as high as a preview, but its left edge has one color."""
            left, top, _, bottom = window.area
            edge = pixels(screen((left + 6, top + 16, left + 9, bottom - 16)))
            return bool((abs(edge - edge[0, 0]) <= 2).all())
        said = [(window.size[1], Said(" ".join(word for word, _ in self.said(window)))) for window in self.corner() if window.size[1] < 130 or is_plain(window)]
        for _, one in said:
            if str(one) not in map(str, App.told):
                App.told[:] = [*App.told[-7:], one]
        # A long one is as high as the preview of a low picture, which says nothing.
        return [(one, one) for height, one in said if height < 100 or len(one) > 20]

    def message(self, title, seconds=9.0):
        """All words of the message with this title."""
        def look():
            for window in reversed(self.corner()):
                said = self.said(window)
                if find_words(title, said):
                    return Said(" ".join(word for word, _ in said))
            return None
        return wait(f"the message {title!r}", look, seconds)

    def preview(self, seconds=9.0):
        """The newest preview of a capture."""
        return wait("a preview", lambda: (self.corner() or [None])[-1], seconds)

    # The icon in the panel

    def tray_item(self):
        with self.desktop.lock:
            names = list(self.desktop.items)
        for name in reversed(names):
            try:
                if ask(self.desktop.bus, "org.freedesktop.DBus", "/", "org.freedesktop.DBus", "GetConnectionUnixProcessID", GLib.Variant("(s)", (name,)))[0] == self.process.pid:
                    self.item = name
                    return name
            except GLib.Error:
                continue
        return None

    def icon(self, name):
        """A property: IconPixmap, ToolTip, Title..."""
        return ask(self.desktop.bus, self.item, "/StatusNotifierItem", "org.freedesktop.DBus.Properties", "Get", GLib.Variant("(ss)", ("org.kde.StatusNotifierItem", name)))[0]

    def icon_picture(self):
        w, h, data = max(self.icon("IconPixmap"))
        return Image.frombytes("RGBA", (w, h), bytes(data), "raw", "ARGB")

    def tray_click(self, button="left"):
        method = {"left": "Activate", "middle": "SecondaryActivate", "right": "ContextMenu"}[button]
        ask(self.desktop.bus, self.item, "/StatusNotifierItem", "org.kde.StatusNotifierItem", method, GLib.Variant("(ii)", (W - 200, 10)))
        time.sleep(0.4)

    def about_menu(self, method, given):
        return ask(self.desktop.bus, self.item or self.tray_item(), "/MenuBar", "com.canonical.dbusmenu", method, given)

    def rows(self):
        """The menu as the panel shows it now."""
        self.about_menu("AboutToShow", GLib.Variant("(i)", (0,)))
        _, (_, _, children) = self.about_menu("GetLayout", GLib.Variant("(iias)", (0, -1, [])))
        found = []
        for number, about, _ in children:
            if about.get("type") != "separator" and about.get("visible", True):
                label = about.get("label", "").replace("__", "_")
                found.append(Row(number=number, name=label.split("  (")[0], label=label, is_on=about.get("enabled", True)))
        return found

    def tray(self, name):
        """Chooses a row of the menu of the icon."""
        rows = self.rows()
        # In another language it is still the last one.
        row = next((row for row in rows if row.name == name), rows[-1] if rows and name == "Quit" else None)
        if row is None:
            raise Fail(f"the menu has no {name!r}: {[row.name for row in rows]}")
        self.about_menu("Event", GLib.Variant("(isvu)", (row.number, "clicked", GLib.Variant("i", 0), 0)))
        time.sleep(0.4)

    # Back to nothing

    def calm(self):
        """Closes everything that is open. False when it does not go away."""
        for _ in range(3):
            if self.overlay():
                keys("esc")
                time.sleep(0.2)
        for _ in range(4):
            open_now = self.windows()
            if not open_now:
                return True
            for window in open_now:
                if window in self.corner():
                    click(window.area[2] - 24, window.area[1] + 24)
                elif window.title == "Pinned capture":
                    click(*window.middle)
                    keys("esc")
                elif window.title == "Discard changes?":
                    # It can be behind the page after a random click.
                    if front() != window.handle:
                        ask_window(window.handle, "_NET_ACTIVE_WINDOW", 2, X.CurrentTime, 0)
                        time.sleep(0.3)
                    keys("enter")
                elif window.kind == "managed":
                    window.close()
                else:
                    keys("esc")  # the small bar of a scrolling picture
            time.sleep(0.35)
        return not self.windows()


class Tools(SimpleNamespace):
    """What a check gets: `app`, `page`, `desktop`, and what happened since it began."""

    def files(self, ending="*"):
        """New files in the folder for captures, from the oldest."""
        found = [file for file in CAPTURES.rglob(f"*.{ending}") if file.is_file()] if CAPTURES.exists() else []
        return sorted(found, key=lambda file: file.stat().st_mtime_ns)

    def file(self, ending="*", count=1, seconds=8.0):
        """The newest of this many new files, once it is complete."""
        def complete():
            files = self.files(ending)
            if len(files) < count:
                return None
            size = files[-1].stat().st_size
            time.sleep(0.15)
            return files[-1] if size and files[-1].exists() and files[-1].stat().st_size == size else None

        return wait(f"{count} files *.{ending} in the folder for captures", complete, seconds)

    def picture(self, ending="png", count=1, seconds=8.0):
        with Image.open(self.file(ending, count, seconds)) as picture:
            picture.load()
            # Older versions of PIL can't end `with` twice for the same one.
            found = picture.copy()
            found.format = picture.format
            return found

    def snap(self, name):
        """The screen as it is now, beside the pictures of the checks."""
        screen().save(self.out / f"{name}-{time.time_ns() // 10**9}.jpg", quality=80)

    def new_log(self):
        return self.app.log()[self.log_start:]

    def take(self, area=FREE, **how):
        """Chooses this on the capture screen that is open."""
        drag(*area, **how)
        self.app.no_overlay()

    def opened(self):
        """What was given to other programs."""
        return OPENED.read_text(encoding="utf-8").splitlines() if OPENED.exists() else []


def file_dialog(t, seconds=10):
    """The window of GTK for a file or a folder."""
    known = {SETTINGS, EDITOR, RECENT}
    # Windows that OddSnap draws, like that for backgrounds, have its name as their class.
    # One for a folder is called OddSnap, as the setup is, but it belongs to another window and is wider.
    is_folder = lambda w: w.size[0] > 600 and numbers(object_of(w.handle), "WM_TRANSIENT_FOR")
    is_it = lambda w: w.kind == "managed" and w.title not in known and w.size[0] > 350 and (w.title != "OddSnap" or is_folder(w)) and not text_of(object_of(w.handle), "WM_CLASS").startswith("OddSnap")
    found = wait("a window to choose a file", lambda: next((w for w in reversed(t.app.windows()) if is_it(w)), None), seconds)
    time.sleep(0.8)
    return found


def answer_file(t, name, dialog=None):
    """Gives a path or a name and says yes. The window is one of GTK, so what its keys do is not a check of OddSnap, and the
    name is put in its field as a screen reader does it: GTK adds the rest of other names to what is typed."""
    dialog = dialog or file_dialog(t)
    name, seen = str(name), []
    is_gone = lambda: dialog.handle not in [window.handle for window in t.app.windows()]
    parts = lambda: [part for part in t.app.parts(dialog.title) if part.window.handle == dialog.handle]

    def field():
        found = [part for part in parts() if part.kind in ALSO["edit"] and "showing" in part.state]
        # In a window to save the name is the first one. One for a new folder is not shown.
        return next((part for part in found if part.area[2] > part.area[0]), None) or next(iter(found), None)

    def show_field(step):
        """To open a file there is none at first."""
        if step:
            # GTK begins with the recent files, which are in no folder.
            place = next((part for part in parts() if part.name == ("Home", "use")[step % 2] and part.kind == "label" and part.is_shown), None)
            if place:
                click(*place.middle)
                time.sleep(0.6)
        keys("ctrl+l")
        try:
            return wait("the field for a name", field, 2.5)
        except Fail:
            return None

    def type_it():
        """For a window that a screen reader does not find. Its field is there after ctrl+l all the same."""
        to_front(dialog.handle)
        keys("ctrl+l")
        time.sleep(0.5)
        keys("ctrl+a")
        write(name)
        time.sleep(0.6)
        # What GTK added is chosen, and goes away with this.
        keys("delete")
        for _ in range(2):
            keys("enter")
            try:
                return wait("the window to choose a file is gone", is_gone, 2)
            except Fail:
                pass
        return False

    for step in range(5):
        if is_gone():
            return True
        one = field() or show_field(step)
        if one is None:
            if type_it():
                return True
            seen.append("no field")
            continue
        for _ in range(3):
            one.ask("EditableText", "SetTextContents", GLib.Variant("(s)", (name,)))
            time.sleep(0.4)
            one = field()
            if one is None or one.text == name:
                break
        if one is None:
            seen.append("the field went away")
            continue
        seen.append(one.text)
        if "keyboard" not in one.state and one.area[2] > one.area[0]:
            click(one.area[2] - 12, one.middle[1])
            keys("end")
        # The first can be for the list of names below the field.
        for _ in range(2):
            keys("enter")
            try:
                return wait("the window to choose a file is gone", is_gone, 2)
            except Fail:
                pass
    raise Fail(f"the window to choose a file stays open. In its field was, each time: {seen}")


# Places on the capture screen and in the editor. They are the same on Windows, where a screen reader finds them.

BAR = {
    "Select": 636, "Rectangle select": 688, "Freeform select": 728, "Scroll capture": 768, "Record": 808, "OCR": 860, "Color picker": 900, "QR/Barcode": 940,
    "Sticker": 980, "Arrow": 1032, "Rectangle": 1072, "Text": 1112, "Black out": 1152, "More tools": 1192, "Color": 1244, "Close": 1284,
}
MORE = ("Center select", "Fullscreen capture", "Active window", "Curved arrow", "Line", "Circle", "Draw", "Step number", "Emoji", "Highlight", "Blur", "Spotlight",
        "Magnifier", "Eraser", "Cut out", "Ruler")


def tool(name):
    """Of the bar of the capture screen, or else of the menu behind More tools."""
    if name in BAR:
        click(BAR[name], 38)
    else:
        click(BAR["More tools"], 38)
        time.sleep(0.3)
        click(1080, 88 + 32 * MORE.index(name))
    time.sleep(0.25)


def preview_button(window, name):
    """Where it is. Those in between are 40 further in."""
    left, top, right, bottom = window.area
    middle = (left + right) // 2
    return {
        "Close": (right - 24, top + 24), "Keep open": (left + 24, top + 24), "Save": (right - 24, bottom - 24), "Open in AI": (left + 24, bottom - 24),
        "Pin on top": (middle, top + 24), "Edit": (middle, bottom - 24), "Office": (left + 64, top + 24), "Delete": (right - 64, top + 24),
        "Copy": (left + 64, bottom - 24), "Share": (right - 64, bottom - 24),
    }[name]


EDITOR_TOOLS = {
    "Select": -416, "Crop": -364, "Arrow": -312, "Curved arrow": -272, "Line": -232, "Rectangle": -192, "Circle": -152, "Draw": -112, "Text": -60,
    "Step number": -20, "Emoji": 20, "Highlight": 60, "Black out": 112, "Blur": 152, "Spotlight": 192, "Magnifier": 232, "Eraser": 284, "Cut out": 324,
    "Ruler": 364, "Color": 416,
}


class Editor:
    """The window with one picture. `color`: what the picture has at its corners, to find it."""

    def __init__(self, t, file=None, color=None, seconds=10):
        self.t = t
        if file:
            t.app.run("open", file)
        self.window = t.app.window(EDITOR, seconds)
        time.sleep(0.5)
        self.window = t.app.window(EDITOR)
        self.picture = None
        if color:
            place = wait("the picture in the editor", lambda: box_of(screen(self.window.area), color, 3))
            left, top = self.window.area[:2]
            self.picture = (left + place[0], top + place[1], left + place[2], top + place[3])

    def tool(self, name):
        click(self.window.middle[0] + EDITOR_TOOLS[name], self.window.area[1] + 38)
        time.sleep(0.2)

    def drag(self, left, top, right, bottom, **how):
        """In dots of the picture, which has to be shown at its own size."""
        x_, y = self.picture[:2]
        drag(x_ + left, y + top, x_ + right, y + bottom, **how)
        time.sleep(0.15)

    def click(self, left, top, **how):
        click(self.picture[0] + left, self.picture[1] + top, **how)
        time.sleep(0.15)

    def below(self, name):
        """The buttons with a picture at the bottom left."""
        click(self.window.area[0] + {"Undo": 36, "Redo": 80, "Rotate or flip": 136, "Resize": 180, "Add a picture": 224}[name], self.window.area[3] - 32)
        time.sleep(0.3)

    def save(self, file, press="ctrl+s"):
        """What is in the file afterwards."""
        before = file.stat().st_mtime_ns if file.exists() else 0
        keys(press)
        wait(f"{file.name} is written", lambda: file.exists() and file.stat().st_mtime_ns != before and file.stat().st_size, 8)
        time.sleep(0.4)
        with Image.open(file) as picture:
            picture.load()
            return picture.convert("RGBA")


# Checks of `use`, for Windows, that are the same here

def look_now(handle):
    """The window as it is now. An error when it is gone, as on Windows."""
    found = _look_at(object_of(handle), False)
    if found is None:
        raise Fail("this window is gone")
    return found


def is_open(handle):
    try:
        return object_of(handle).get_attributes().map_state == X.IsViewable
    except Exception:
        return False


def turn_wheel(what, *more):
    true("only the wheel", what == 0x800)
    by = more[2] - (1 << 32) if more[2] >> 31 else more[2]
    # There a large turn is one event.
    turns = round(by / 120)
    wheel(turns, pause=0.05 if abs(turns) < 100 else 0.002)


# The few parts of Windows that those checks use, done with X.
WIN32GUI = SimpleNamespace(
    IsWindow=is_open, IsWindowVisible=is_open, IsIconic=lambda handle: not is_open(handle), GetWindowRect=lambda handle: look_now(handle).area,
    ClientToScreen=lambda handle, at: (look_now(handle).area[0] + at[0], look_now(handle).area[1] + at[1]),
    GetClientRect=lambda handle: (0, 0, *look_now(handle).size), PostMessage=lambda handle, *_: look_now(handle).close(),
    MoveWindow=lambda handle, left, top, w, h, _=True: resize(handle, left, top, w, h), ShowWindow=lambda handle, _: ask_window(handle, "WM_CHANGE_STATE", 3),
)
WIN32CON = SimpleNamespace(WM_CLOSE=16, SW_MINIMIZE=6)
USER32 = SimpleNamespace(SetForegroundWindow=lambda handle: to_front(handle), keybd_event=lambda *_: None, mouse_event=turn_wheel)


def borrow(part, names, **other):
    """Takes these checks from `use/part_<part>.py`, so that they are written once. `other` stands for what is another thing
    here: functions of that file, by name. Lines that are only for Windows are left out. Gives the module."""
    file = HERE.parent / "use" / f"part_{part}.py"
    before, own = len(CHECKS), sys.path[:]
    module = types.ModuleType(f"part_{part}")
    module.__file__ = str(file)
    module.__dict__.update(win32gui=WIN32GUI, win32con=WIN32CON, user32=USER32)
    # Only imported there; what needs them is not taken.
    for name in ("winreg", "win32file", "win32print", "win32com", "win32com.client", "win32com.server", "win32com.server.util", "pythoncom", "win32api", "win32process", "win32clipboard"):
        if name not in sys.modules:
            sys.modules[name] = types.ModuleType(name)
            sys.modules[name].__getattr__ = lambda _: None
    os.environ.setdefault("APPDATA", str(WORK / "appdata"))
    sys.modules[module.__name__] = module
    try:
        exec(compile(file.read_text(encoding="utf-8"), str(file), "exec"), module.__dict__)
    finally:
        sys.path[:] = own
    new, CHECKS[before:] = CHECKS[before:], []
    if module.__dict__.get("SETTINGS") == "Settings":
        module.SETTINGS = SETTINGS
    module.__dict__.update(other)
    if IS_HERE:
        module.ImageFont = SimpleNamespace(truetype=lambda _, size: ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", size))
    lines, by_name = features(), {one.name: one for one in new}
    for name in names:
        if name not in by_name:
            raise SystemExit(f"{file.name} has no check {name!r}")
        one = by_name[name]
        one.covers = [begins for begins in one.covers if all(is_for_linux(line) for line in lines if line.startswith(begins))]
        if str(one.settings.get("SaveDirectory", "")).startswith("Q:"):
            one.settings = one.settings | {"SaveDirectory": "/proc/nowhere"}
        CHECKS.append(one)
    return module


def covered(covers, lines):
    """The lines of FEATURES.md that begin like this. An error when that is not exactly one, or when it is not for Linux."""
    found = []
    for begins in covers:
        hits = [line for line in lines if line.startswith(begins)]
        if len(hits) != 1:
            raise SystemExit(f"{len(hits)} lines of FEATURES.md begin with {begins!r}")
        if not is_for_linux(hits[0]):
            raise SystemExit(f"not for Linux: {hits[0]!r}")
        found += hits
    return found


def is_for_linux(line):
    systems = re.findall(r"; ([WML/]+)\)", line)
    return bool(systems) and "L" in systems[-1]


def features():
    text = (HERE.parents[1] / "FEATURES.md").read_text(encoding="utf-8")
    return [line[6:] for line in text.splitlines() if re.match(r"- \[.\] ", line)]


def helpers():
    """A program that stands for the viewer and the browser of the user, and only writes down what it should open."""
    folder = WORK / "bin"
    folder.mkdir(parents=True, exist_ok=True)
    for name in ("xdg-open", "gio-open"):
        file = folder / name
        file.write_text(f'#!/bin/sh\nprintf "%s\\n" "$@" >> {OPENED}\n', encoding="utf-8")
        file.chmod(0o755)


def free_keys():
    """Openbox takes Print Screen for a program that is not here, and dragging with Alt to move a window. Desktops where
    OddSnap can have them do not."""
    text = Path("/etc/xdg/openbox/rc.xml").read_text(encoding="utf-8")
    text = re.sub(r'<keybind key="(?:[A-Z]-)*Print">.*?</keybind>', "", text, flags=re.S)
    text = re.sub(r'<mousebind button="A-(?:Left|Middle|Right)".*?</mousebind>', "", text, flags=re.S)
    file = CONFIG / "openbox" / "rc.xml"
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_text(text, encoding="utf-8")
    subprocess.run(["openbox", "--reconfigure"], check=True, timeout=20)
    time.sleep(1)


def run_all(program, out, only=None):
    out.mkdir(parents=True, exist_ok=True)
    lines = features()
    for one in CHECKS:
        one.lines = covered(one.covers, lines)
    for folder in (HOME, WORK / "bin"):
        folder.mkdir(parents=True, exist_ok=True)
    helpers()
    free_keys()
    same("the screen", (root().get_geometry().width, root().get_geometry().height), (W, H))
    desktop = Desktop()
    ask(desktop.bus, "org.a11y.Bus", "/org/a11y/bus", "org.freedesktop.DBus.Properties", "Set", GLib.Variant("(ssv)", ("org.a11y.Status", "IsEnabled", GLib.Variant("b", True))), 20)
    app = App(program, desktop)
    page = Page("pattern")
    app.start(is_new=True)
    results = []
    for n, one in enumerate(CHECKS):
        if only and only.lower() not in one.name.lower():
            continue
        began, why, seen, then = time.time(), None, None, ()
        App.told.clear()
        tools = Tools(app=app, page=page, desktop=desktop, log_start=0, began=began, out=out)
        try:
            if one.fresh or one.settings != app.wanted or not app.is_running():
                app.start(one.settings, is_new=one.fresh)
            shutil.rmtree(CAPTURES, ignore_errors=True)
            OPENED.unlink(missing_ok=True)
            copy()
            page.to_front()
            # Away from what the check before had there.
            move(W // 2, H - 12)
            tools.log_start = len(app.log())
            tools.began = time.time()
            one.act(tools)
            time.sleep(0.2)
            if app.is_running() and not app.answers():
                raise Fail("OddSnap hangs")
            bad = [line for line in tools.new_log().splitlines() if "unexpected:" in line or "[ERROR]" in line and not one.errors]
            if bad:
                raise Fail("OddSnap wrote down: " + " | ".join(bad))
            if app.process.poll() not in (None, 0, -signal.SIGKILL, -signal.SIGTERM):
                raise Fail(app.how_it_ended())
        except Exception as error:
            why = f"{error}" if isinstance(error, Fail) else traceback.format_exc()
            seen, then = getattr(error, "seen", None), getattr(error, "windows", ())
        name = f"{n:03}-{re.sub(r'[^a-z0-9]+', '-', one.name.lower())[:60]}"
        try:
            (seen or screen()).save(out / f"{name}.jpg", quality=80)
            if why:
                about = ["When it failed:", *then, "", "After it:"] + [f"{w.title!r} {w.kind} {w.area}" for w in app.windows()] + [repr(part) for part in app.parts() if part.name]
                (out / f"{name}.txt").write_text(f"{why}\n\n" + "\n".join(about) + "\n\n" + tools.new_log()[-6000:], encoding="utf-8")
        except Exception as error:
            print("no picture:", error)
        # Nothing of this check may be in the way of the next one.
        try:
            put_back()
            let_go()
            is_calm = not app.is_running() or not why and app.calm()
        except Exception:
            is_calm = False
        if not is_calm:
            app.stop()
        desktop.look["org.freedesktop.appearance"]["color-scheme"] = GLib.Variant("u", 0)
        results.append({"name": one.name, "why": why, "lines": one.lines, "seconds": round(time.time() - began, 1)})
        print(f"{'ok  ' if not why else 'FAIL'} {one.name} ({time.time() - began:.1f} s)" + (f"\n     {why}" if why else ""), flush=True)
        if why:
            print(f"::error::{one.name}: {why.strip().splitlines()[-1]}", flush=True)
    app.stop()
    page.close()
    (out / "results.json").write_text(json.dumps(results, indent=1), encoding="utf-8")
    failed = [one for one in results if one["why"]]
    print(f"{len(results) - len(failed)} of {len(results)} checks are right, with {len({line for one in results if not one['why'] for line in one['lines']})} lines of FEATURES.md.")
    return not failed
