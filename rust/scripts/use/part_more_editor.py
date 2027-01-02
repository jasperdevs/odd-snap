"""More of the editor: what its popups say and show, tips, zoom, saving that fails, dropped files, backgrounds, kept drawings, printing,
pins, stickers and the color picker."""
from base import *

# Their tools, without their checks. They are forgotten again, so their own part still brings its checks.
BEFORE, THERE = len(CHECKS), set(sys.modules)
import part_preview as shown_there  # noqa: E402
from part_editor import (BLUE, GRAY, GREEN, RED, Editor, at, box, changed, check, close, flat, fonts, kept, number_of, opened,  # noqa: E402
                         opened_file, thick, to_front, typing)
from part_editor2 import BACK_BLUE, BACK_GRAY, LIGHT, LOOK, PINK, PURPLE, choose_look, first_file, inside, look_of, patch, stored, whole  # noqa: E402
from part_reading import COPIES, INK, HeldClipboard, Shown, private_page, read  # noqa: E402
from part_settings import Pane  # noqa: E402
del CHECKS[BEFORE:]
for _name in set(sys.modules) - THERE:
    if _name.startswith("part_"):
        del sys.modules[_name]

import difflib  # noqa: E402
import hashlib  # noqa: E402
import shutil  # noqa: E402
import zipfile  # noqa: E402

from PIL import ImageFont  # noqa: E402

# What is read is copied at once.
READS = {"OcrAutoCopyToClipboard": True, "OcrLanguageTag": "auto", "HidePrivateInfo": False}


def says(t, picture):
    """The letters in a small picture of the screen. OddSnap reads them itself, three times as large, with paper around."""
    picture = picture.convert("RGB")
    large = picture.resize((picture.width * 3, picture.height * 3), Image.Resampling.LANCZOS)
    paper = Image.new("RGB", (large.width + 80, large.height + 80), large.getpixel((2, 2)))
    paper.paste(large, (40, 40))
    return " ".join(read(t, paper, (200, 150)).split())


def rest(e):
    """The pointer goes where it touches nothing."""
    move(*e.at(580, 20))
    time.sleep(0.3)


def tip(e, x, y, reach=(260, 70)):
    """What shows near this place when the pointer rests there."""
    area = x - reach[0], y - reach[1], x + reach[0], y + reach[1]
    rest(e)
    before = screen(area)
    move(x, y), move(x + 1, y)
    time.sleep(1)
    now = screen(area)
    mask = changed(now, before, 3)
    # The button itself gets another color too.
    mask[reach[1] - 19:reach[1] + 20, reach[0] - 28:reach[0] + 29] = False
    true("something shows near it", mask.sum() > 300)
    left, top, right, bottom = box(mask)
    return now.crop((left + 3, top + 3, right - 3, bottom - 3))


# Colors

@check("the ring of the color dot", "The dot gets a ring when it looks like the bar", "The colour dot gets a ring only when it is nearly the bar's own colour")
def _(t):
    def dot(choices):
        e = opened(t, choices=choices)
        e.close()
        t.app.capture()
        move(300, 800)
        time.sleep(0.3)
        left, top, right, bottom = t.app.part("Color").area
        picture = pixels(screen((left, top, right, bottom)))
        keys("esc")
        t.app.no_overlay()
        return picture

    red = dot({})
    left, top, right, bottom = box(abs(red - RED).max(axis=-1) < 90)
    bar = tuple(int(v) for v in red[2, 18])
    true("no ring around red", (abs(red[top - 3:top - 1, 10:26] - bar).max(axis=-1) <= 4).all())
    same_color = dot({"ToolColorArgb": number_of(bar)})
    ring = abs(same_color - bar).max(axis=-1) > 25
    true("a ring around the color of the bar", ring.sum() > 20)
    close("where the ring is", box(ring), (left - 1, top - 1, right + 1, bottom + 1), 1)
    same("the color inside of it", tuple(same_color[18, 18]), bar)


@check("the code of a color", "The colour popup shows the code as #RRGGBB, which can't be typed in", settings=READS)
def _(t):
    e = opened(t)
    x, y = e.colors()
    # Right of the small patch of the color.
    place = x + 12 + 24 + 4, y + 200, x + 180, y + 224
    red = screen(place)
    e.hue(240)
    rest(e)
    blue = screen(place)
    true("another code for another color", differs(red, blue) > 0.01)
    click(place[0] + 30, place[1] + 12)
    write("00aa00")
    keys("enter")
    time.sleep(0.3)
    if t.app.find("Color"):
        # A click or a key can have closed it.
        now = e.choices()
        red_, green_, blue_ = (now["ToolColorArgb"] >> 16 & 255, now["ToolColorArgb"] >> 8 & 255, now["ToolColorArgb"] & 255)
        true(f"still blue after typing: {red_}, {green_}, {blue_}", red_ <= 4 and green_ <= 4 and blue_ == 255)
    codes = [says(t, one).replace(" ", "").upper().replace("O", "0") for one in (red, blue)]
    same("the codes", codes, ["#FF0000", codes[1] if re.fullmatch("#0[0-3]0[0-3]FF", codes[1]) else "#0000FF"])


@check("the names of the widths", "Width buttons are named Very thin, Thin, Normal and Thick lines", settings=READS)
def _(t):
    e = opened(t)
    e.colors()
    left, top = e.popup
    tips = [tip(e, left + 12 + 33 * n + 14, top + 288) for n in range(4)]
    e.close()
    same("their tips", [says(t, one).lower() for one in tips], ["very thin lines", "thin lines", "normal lines", "thick lines"])


# Drawing

def large_picture():
    """Much larger than the screen, with one color at its edge and stripes in the middle that get lighter to the right."""
    picture = flat(3600, 2400)
    light = numpy.arange(2400) / 2400 * 255
    picture.paste(Image.fromarray(numpy.repeat(light[None, :, None], 1400, axis=0).repeat(3, axis=2).astype(numpy.uint8)), (600, 500))
    return picture


@check("blur in a large picture", "Blur is just as strong in a large picture that is shown smaller")
def _(t):
    e = opened(t, large_picture())
    true(f"it is shown smaller: {e.zoom:.3f}", e.zoom < 0.5)
    keys("b")
    e.draw(700, 600, 2900, 1800)
    e.drawings()
    row = pixels(e.result)[1200, 760:2840, 0]
    edges = numpy.flatnonzero(numpy.diff(row))
    size = float(numpy.median(numpy.diff(edges)))
    # A block is 18 pixels at most, as it is seen.
    close("how wide a block is in the file", size, 18 / e.zoom, 4)


@check("the ruler in a large picture", "Ruler measures the real picture, also when it is shown smaller", "Ruler only marks every 50 pixels when marks would be too close", settings=READS)
def _(t):
    e = opened(t, flat(3600, 2400))
    keys("u")
    e.draw(600, 1200, 2600, 1200)
    one = e.drawings()[0]
    # Kept as it was shown, which is smaller.
    larger = 3600 / e.all["Shown"][2]
    (left, y), (right, other) = ([round(n * larger) for n in one[end]] for end in ("From", "To"))
    same("level", y, other)
    close("where it is", (left, right), (600, 2600), 3)
    found = pixels(e.result)
    # Marks go away from the label. In the row that has the most of them they are white, with dark edges.
    rows = {row: numpy.flatnonzero(numpy.diff((found[row, left + 20:right - 20].min(axis=-1) > 240).astype(int)) == 1) for row in range(y - 60, y + 61)}
    marks = [starts for starts in rows.values() if len(starts) > 5]
    true("there are marks", len(marks) > 3)
    most = max(marks, key=len)
    close("how far apart they are", (min(numpy.diff(most)), max(numpy.diff(most))), (50, 50), 1)
    close("the first one", int(most[0]) + 21, 50, 4)
    label = box(changed(e.result, flat(3600, 2400), 20)[y + 20:, :]) if changed(e.result, flat(3600, 2400), 20)[y + 70:, :].any() else None
    area = (label[0], label[1] + y + 20, label[2], label[3] + y + 20) if label else (left + 700, y - 200, right - 700, y - 30)
    part = e.result.crop(area)
    # Large already.
    text = says(t, part.resize((part.width // 2, part.height // 2), Image.Resampling.LANCZOS))
    same("what it says", re.sub(r"\D", "", text), str(right - left))


@check("the lens at the end of a line", "The lens shows while dragging the end of a line", settings={"ShowCaptureMagnifier": True})
def _(t):
    t.app.capture()
    keys("l")
    drag(500, 500, 700, 600)
    keys("v")
    if not t.app.part("Select").has("on"):
        raise Fail("V did not choose Select")
    click(600, 550)
    time.sleep(0.2)
    around = 560, 460, 1000, 900
    drag(700, 600, 780, 680, release=False)
    time.sleep(0.4)
    during = screen(around)
    mouse_up()
    time.sleep(0.4)
    after = screen(around)
    true(f"a lens while it is dragged ({differs(during, after):.3f})", differs(during, after) > 0.03)
    keys("enter")
    drag(450, 450, 850, 750)
    t.app.no_overlay()
    line = changed(t.picture(), Image.fromarray(pattern((450, 450, 850, 750)).astype("uint8")), 40)
    true("the end went along", line[210:235, 310:335].any() and not line[165:, :200].any())


# Text

@check("text snaps to the middle", "Moved text snaps to the middle of the window within 8 pixels, with guide lines")
def _(t):
    e = opened(t, choices={"TextStroke": False, "TextShadow": False})
    typing(e, "HHHH", 60, 60)
    e.click(560, 380)
    keys("esc", "v")
    time.sleep(0.2)
    rest(e)
    left, top, right, bottom = box(changed(e.seen(), e.picture, 60))
    x, y = (left + right) // 2, (top + bottom) // 2
    far = slice(330, 390), slice(280, 321)
    # On a letter, to 6 pixels left of the middle.
    e.draw(left + 2, y, left + 2 + 294 - x, y + 40, release=False, steps=12)
    time.sleep(0.2)
    during = changed(e.seen(), e.picture, 20)
    columns = numpy.flatnonzero(during[far].mean(axis=0) > 0.4) + 280
    true(f"a line down the middle: {columns}", len(columns) and abs(columns.mean() - 300) <= 1.5)
    mouse_up()
    time.sleep(0.2)
    true("no line afterwards", not changed(e.seen(), e.picture, 20)[330:390, 295:306].any())
    keys("esc")
    rest(e)
    now = box(changed(e.seen(), e.picture, 60))
    close("the middle of the text", (now[0] + now[2]) / 2, 300, 2)
    # 12 pixels away it stays where it is put.
    e.draw(now[0] + 2, (now[1] + now[3]) // 2, now[0] + 2 - 13, (now[1] + now[3]) // 2, steps=12)
    keys("esc")
    rest(e)
    then = box(changed(e.seen(), e.picture, 60))
    close("further away", (then[0] + then[2]) / 2, (now[0] + now[2]) / 2 - 13, 2)


def font_list(e, search=""):
    """Opens the list of fonts. A picture of all of it, with the pointer away."""
    typing(e, "abc")
    fonts(e)
    if search:
        write(search)
    rest(e)
    x, y = e.popup
    return screen((x, y, x + 260, y + 312))


def row_of(picture, n):
    return picture.crop((8, 48 + n * 32, 252, 80 + n * 32))


def letters_in(row):
    """How far the name in a row goes from left to right. None without one."""
    seen = pixels(row)[3:-3, 10:206]
    columns = numpy.flatnonzero((abs(seen - seen[0, -1]).max(axis=-1) > 50).any(axis=0))
    return int(columns[-1] - columns[0]) + 1 if len(columns) else None


@check("eight fonts, each as it is", "Font list shows 8 rows, each name in its own font")
def _(t):
    e = opened(t)
    picture = font_list(e)
    same("rows with a name", [letters_in(row_of(picture, n)) is not None for n in range(8)], [True] * 8)
    e.close()
    wrong = []
    for name, file in (("Courier New", "cour.ttf"), ("Impact", "impact.ttf"), ("Comic Sans MS", "comic.ttf"), ("Georgia", "georgia.ttf")):
        if not Path("C:/Windows/Fonts", file).exists():
            continue
        # The one in use too, or it would be behind others with that word.
        e = opened(t)
        found = letters_in(row_of(font_list(e, name.lower()), 0))
        own, usual = (ImageFont.truetype(f"C:/Windows/Fonts/{one}", 14).getlength(name) for one in (file, "segoeui.ttf"))
        if found is None or abs(found - own) > 4:
            wrong.append(f"{name} is {found} wide, not {own:.0f} (and {usual:.0f} in the usual font)")
        e.close()
    same("names in another font", wrong, [])


@check("the hint for finding fonts", "Font search box shows \"Search fonts...\" when empty", settings=READS)
def _(t):
    e = opened(t)
    empty = font_list(e).crop((18, 12, 240, 36))
    write("ari")
    time.sleep(0.2)
    x, y = e.popup
    typed = screen((x + 18, y + 12, x + 240, y + 36))
    e.close()
    true("something else when it is not empty", differs(empty, typed) > 0.01)
    text = says(t, empty)
    true(f"what it says: {text!r}", re.sub(r"[^a-z ]", "", text.lower()).strip().endswith("earch fonts"))
    text = says(t, typed)
    true(f"and with letters: {text!r}", "search" not in text.lower() and "ari" in text.lower())


def star(row):
    """How much ink is where the star is."""
    seen = pixels(row)[6:26, 210:230]
    return int((abs(seen - pixels(row)[4, 195]).max(axis=-1) > 40).sum())


@check("stars of fonts", "A star marks favourite fonts, which come first", "The star shows on hover, filled for favourites")
def _(t):
    e = opened(t, choices={"FavoriteFonts": ["Verdana", "Georgia"]})
    picture = font_list(e)
    stars = [star(row_of(picture, n)) for n in range(8)]
    true(f"only the first two have a star: {stars}", min(stars[:2]) > 60 and max(stars[2:]) == 0)
    x, y = e.popup
    move(x + 80, y + 48 + 3 * 32 + 16), move(x + 81, y + 48 + 3 * 32 + 16)
    time.sleep(0.3)
    pointed = star(row_of(screen((x, y, x + 260, y + 312)), 3))
    true(f"one with the pointer on it has a star that is not filled: {pointed}, filled ones have {stars[:2]}", 15 < pointed < 0.75 * min(stars[:2]))
    keys("esc")


@check("the font in use", "The font in use has a coloured mark")
def _(t):
    e = opened(t, choices={"TextFontFamily": "Verdana"})
    picture = font_list(e, "a")
    colorful = lambda row: int((numpy.ptp(pixels(row)[8:24, 0:3], axis=-1) > 60).sum())
    marks = [colorful(row_of(picture, n)) for n in range(8)]
    e.close()
    e = opened(t, choices={"TextFontFamily": "Verdana"})
    own = colorful(row_of(font_list(e, "verdana"), 0))
    true(f"Verdana has a mark: {own}", own >= 30)
    e.close()
    e = opened(t, choices={"TextFontFamily": "Arial"})
    same("with Arial in use Verdana has none", colorful(row_of(font_list(e, "verdana"), 0)), 0)
    true(f"at most one has it: {marks}", sum(mark > 0 for mark in marks) <= 1)


# Buttons, tips and zoom

@check("tips of the buttons", "Buttons have tool tips with their shortcut", settings=READS)
def _(t):
    e = opened(t)
    # So that there is something to undo.
    keys("l")
    e.draw(60, 60, 200, 120)
    tips = {name: tip(e, *e.button(name).middle) for name in ("Copy", "Undo", "Background")}
    e.close()
    found = {name: says(t, picture).lower().replace(" ", "") for name, picture in tips.items()}
    # It reads such small letters only about right.
    share = {name: difflib.SequenceMatcher(None, found[name], wanted).ratio() for name, wanted in (("Copy", "copy(ctrl+c)"), ("Undo", "undo(ctrl+z)"), ("Background", "background(ctrl+b)"))}
    true(f"what they say: {found}, {share}", all("(c" in found[name] and one >= 0.6 for name, one in share.items()))


@check("zoom that is almost the whole picture", "Zoom snaps to fit when within 2%")
def _(t):
    e = opened(t, flat(3000, 2000, PINK))
    _, _, wide, high = e.room
    e.close()
    # 16 divided by 1.25 thirteen times is this. The whole picture is to be shown 1.2 % smaller than that.
    near = 16 / 1.25 ** 13
    w = round(min(wide, high * 1.5) / near * 1.012 / 6) * 6
    e = opened(t, flat(w, w * 2 // 3, PINK))
    true(f"the whole picture has {e.zoom:.4f}, and a step would be {near:.4f}", 1.004 < near / e.zoom < 1.018)
    size = lambda: (lambda area: (area[2] - area[0], area[3] - area[1]))(patch(e))
    rest_at = lambda: (move(*e.client[:2]), time.sleep(0.4))
    rest_at()
    at_first = size()
    keys(*["ctrl++"] * 14, pause=0.05)
    keys(*["ctrl+-"] * 12, pause=0.05)
    rest_at()
    true("larger, one step before", size()[0] > at_first[0] + 20)
    keys("ctrl+-")
    rest_at()
    close("as at first", size(), at_first, 1)


@check("what the percent means", "Percent is of the picture's real pixels", settings=READS)
def _(t):
    e = opened(t, flat(3000, 2000))
    part = e.button("Fit to window")
    percent = screen((part.left + 2, part.top + 6, part.right - 2, part.bottom - 6))
    e.close()
    small = opened(t, flat(300, 200))
    part = small.button("Fit to window")
    real = screen((part.left + 2, part.top + 6, part.right - 2, part.bottom - 6))
    small.close()
    number = lambda picture: re.sub(r"\D", "", says(t, picture).replace("O", "0"))
    true(f"{e.zoom:.3f} is {number(percent)} %", abs(int(number(percent)) - e.zoom * 100) <= 1)
    same("a small one", number(real)[:3], "100")


# Opening and saving

@check("a double click on a recent capture", "Double click or Edit opens a saved picture in the editor", "Stickers open in the sticker editor")
def _(t):
    picture = shown_there.made("a picture.png", flat(400, 240, BLUE))
    sticker = shown_there.made("a sticker.png", Image.new("RGBA", (200, 200), (0, 0, 0, 0)))
    film = shown_there.MADE / "a film.mp4"
    shutil.copyfile(shown_there.made_video("for-the-editor.mp4", 2), film)
    recent = shown_there.recent(t, [(picture, 0), (film, 3), (sticker, 2)])
    for n, title in enumerate(("Edit picture", "Edit recording", "Edit sticker")):
        if n:
            recent = shown_there.recent(t)
        click(*recent.row(n), times=2)
        window = t.app.window(title, 15)
        time.sleep(0.6)
        same("windows of the other kinds", [one for one in ("Edit picture", "Edit recording", "Edit sticker") if one != title and t.app.windows(one)], [])
        win32gui.PostMessage(window.handle, win32con.WM_CLOSE, 0, 0)
        t.app.no_window(title, 8)
        if t.app.windows("Recent captures"):
            to_front(t.app.windows("Recent captures")[0].handle)
            keys("esc")
            t.app.no_window("Recent captures", 4)


@check("a copy that fails in the editor", "A failed copy says \"Copy failed\" (App/App.Editor.cs", errors=True)
def _(t):
    e = opened(t)
    keys("l")
    e.draw(60, 60, 200, 60)
    keys("esc")
    with HeldClipboard():
        keys("ctrl+c")
        t.app.message("Copy failed", 25)
    true("the editor is still there", not e.is_gone())
    to_front(e.handle)
    found = whole(e)
    same("and it works afterwards", tuple(found[60, 130]), RED)


class Kept:
    """A file that others can read, but not delete or change."""

    def __init__(self, file):
        import win32file
        self.handle = win32file.CreateFile(str(file), win32con.GENERIC_READ, win32con.FILE_SHARE_READ, None, win32con.OPEN_EXISTING, 0, None)

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.handle.Close()


@check("an original that cannot be deleted", "If the original can't be deleted it says \"Delete failed\"", errors=True)
def _(t):
    file = first_file(t)
    e = opened_file(t, file)
    keys("x")
    e.draw(60, 60, 200, 160)
    keys("esc", "ctrl+shift+s")
    wait("the editor closes", e.is_gone, 12)
    t.app.part("Delete", window="Delete the original too?", kind="button", seconds=10)
    with Kept(file):
        t.app.press("Delete", window="Delete the original too?", kind="button")
        same("what it says", t.app.message("Delete failed", 15), "The original could not be deleted. You can delete it in History.")
    true("it is still there", file.exists())


@check("an original that is gone", "A failed restore says \"Restore failed\"", errors=True)
def _(t):
    file = first_file(t)
    e = opened_file(t, file)
    keys("l")
    e.draw(60, 60, 200, 60)
    keys("esc")
    e.save()
    now = file.read_bytes()
    e = opened_file(t, file)
    for drawing in (DATA / "drawings").glob("*.drawing"):
        drawing.unlink()
    keys("v")
    e.choose(5, 5, "Go back to original")
    t.app.message("Restore failed")
    same("the file", file.read_bytes(), now)


def drop_files(window, files):
    """As Explorer gives files to a window that takes them."""
    content = numpy.array([20, 0, 0, 0, 1], numpy.int32).tobytes() + ("\0".join(map(str, files)) + "\0\0").encode("utf-16-le")
    kernel = ctypes.WinDLL("kernel32")
    kernel.GlobalAlloc.restype = kernel.GlobalLock.restype = ctypes.c_void_p
    kernel.GlobalAlloc.argtypes, kernel.GlobalLock.argtypes, kernel.GlobalUnlock.argtypes = [ctypes.c_uint, ctypes.c_size_t], [ctypes.c_void_p], [ctypes.c_void_p]
    memory = kernel.GlobalAlloc(0x42, len(content))
    ctypes.memmove(kernel.GlobalLock(memory), content, len(content))
    kernel.GlobalUnlock(memory)
    win32gui.PostMessage(window, win32con.WM_DROPFILES, memory, 0)


@check("files dropped on the editor", "Drop a file on the window to add it on top; only the first of several", settings={"AutoPinPreviews": True})
def _(t):
    e = opened(t)
    before = len(t.files())
    t.app.capture()
    drag(300, 300, 420, 380)
    t.app.no_overlay()
    t.file(count=before + 1)
    # By hand: the preview of the capture gives its file.
    card = wait("the preview", lambda: t.app.find("Toast preview image"))
    true("the preview is beside the editor", card.left > e.client[0] + e.client[2])
    to_front(e.handle)
    drag(*card.middle, *e.at(300, 200), release=False, steps=25)
    time.sleep(0.5)
    mouse_up()
    time.sleep(1)
    drop_files(e.handle, [stored(flat(40, 30, BLUE), "dropped 1.png"), stored(flat(50, 60, GREEN), "dropped 2.png")])
    time.sleep(1)
    to_front(e.handle)
    keys("esc")
    done = e.drawings(count=2)
    same("two pictures on top", [(one["$type"], one["Rect"][2:]) for one in done], [("image", [120, 80]), ("image", [40, 30])])
    close("the first of the two is seen", at(e.result, 300, 200), BLUE, 2)


# Backgrounds

@check("a background with a line, and a small one", "That white line is left out when the shorter side is under 200 pixels")
def _(t):
    def white(found):
        """Light pixels around the picture. The line is thin, so it is mixed with the blue."""
        light = found[..., 0] > 120
        left, top, right, bottom = inside(found, GRAY)
        light[top:bottom, left:right] = False
        return int(light.sum())

    e = opened(t, look=LOOK)
    true("a white line on a large one", white(look_of(e, "OddSnap blue")) > 500)
    e.close()
    e = opened(t, flat(200, 120), look=LOOK)
    found = look_of(e, "OddSnap blue")
    true(f"it is small: {found.shape}", 120 < found.shape[0] < 200)
    same("white on a small one", white(found), 0)
    true("and it is blue", found[1, 1][2] > found[1, 1][0] + 60)


@check("the picture of the desktop as background", "Background: Desktop wallpaper, when it can be read")
def _(t):
    before = ctypes.create_unicode_buffer(1024)
    user32.SystemParametersInfoW(0x73, 1024, before, 0)
    paper = stored(flat(800, 600, (30, 150, 90)), "wallpaper.bmp")
    try:
        true("Windows takes it", user32.SystemParametersInfoW(20, 0, str(paper), 0))
        time.sleep(1)
        e = opened(t, look=LOOK)
        found = look_of(e, "Desktop wallpaper")
        close("the background", found[4, 4], (30, 150, 90), 3)
        same("the picture in it", inside(found, GRAY)[2] - inside(found, GRAY)[0], 600)
        e.close()
        user32.SystemParametersInfoW(20, 0, "", 0)
        time.sleep(1)
        e = opened(t, look=LOOK)
        e.press("Background")
        t.app.window("Background")
        same("without one it is not offered", t.app.find("Desktop wallpaper"), None)
        t.app.press("Cancel", kind="button")
        t.app.no_window("Background")
    finally:
        user32.SystemParametersInfoW(20, 0, before.value, 0)


@check("a blend has no stripes", "Blends have a little noise, so no stripes show")
def _(t):
    e = opened(t, look=LOOK | {"Background": "colors", "OwnColorList": "#406080, #506878"})
    choose_look(e)
    found = whole(e)
    row = found[10, :, :].astype(int)
    steps = numpy.diff(row, axis=0)
    true(f"it is a blend, {row.min(axis=0)} to {row.max(axis=0)}", (row.max(axis=0) - row.min(axis=0)).max() >= 6)
    true("only one step from one pixel to the next", abs(steps).max() <= 2)
    # Stripes would go only one way, with a few long steps.
    ups, downs = int((steps > 0).sum()), int((steps < 0).sum())
    true(f"it goes up {ups} times and down {downs} times", min(ups, downs) > 50)


@check("a glass edge and a browser", "Frame: Glass edge", "Frame: Browser, with a tab, buttons and an address field")
def _(t):
    e = opened(t, flat(color=LIGHT), look=LOOK)
    found = look_of(e, "Glass edge")
    left, top, right, bottom = inside(found, LIGHT)
    same("the picture", (right - left, bottom - top), (600, 400))
    y, x = (top + bottom) // 2, (left + right) // 2
    for spot in (found[y, left - 3], found[y, right + 2], found[top - 3, x], found[bottom + 2, x]):
        close("beside it", spot, [v + (255 - v) * 80 / 255 for v in BACK_GRAY], 3)
    line = found[y, left - 6:left - 3].max(axis=0)
    true(f"with a lighter line at its end: {line}", line[0] > found[y, left - 3][0] + 5)
    same("nothing further out", tuple(found[y, left - 9]), BACK_GRAY)

    found = look_of(e, "Browser")
    left, top, right, _ = inside(found, LIGHT)
    # Everything is 0.9 times as large as on a picture of a thousand pixels, and 76 of those are above the picture.
    size = (top - 42) / 76
    spot = lambda x, y: found[round(42 + y * size), round(left + x * size)].astype(int)
    row, tab, beside, field_ = spot(108, 40), spot(150, 14), spot(330, 14), spot(400, 66)
    true(f"the tab {tab} has the color of the row {row}, and beside it there is another: {beside}", abs(tab - row).max() <= 2 and abs(beside - row).max() >= 4)
    true(f"the field for the address is another color: {field_}", abs(field_ - row).max() >= 4)
    ink = lambda a, b, c, d: (abs(found[round(42 + b * size):round(42 + d * size), round(left + a * size):round(left + c * size)] - row).max(axis=-1) > 60).any(axis=0)
    groups = lambda is_there: int((numpy.diff(numpy.concatenate([[0], is_there.astype(int)])) == 1).sum())
    true("buttons before the field", groups(ink(12, 44, 106, 68)) >= 2)
    wide = (right - left) / size
    true("buttons of the window", groups(ink(wide - 138, 8, wide - 4, 26)) >= 3)


@check("the light edge of a dark picture", "A dark screenshot gets a faint light edge")
def _(t):
    for color, light in ((PURPLE, True), (LIGHT, False)):
        e = opened(t, flat(color=color), look=LOOK)
        found = look_of(e)
        left, top, right, bottom = inside(found, color)
        y, x = (top + bottom) // 2, (left + right) // 2
        edge = [v + (255 - v) * 46 / 255 for v in BACK_GRAY] if light else BACK_GRAY
        for spot in (found[y, left - 1], found[y, right], found[top - 1, x], found[bottom, x]):
            close(f"right beside {color}", spot, edge, 3)
        same("and further out", tuple(found[y, left - 4]), BACK_GRAY)
        e.close()


# Kept drawings

def with_a_line(t):
    """A capture with a line that can be changed. Its file, and that with the drawing."""
    file = first_file(t, draw=lambda e: (keys("l"), e.draw(60, 60, 200, 60)))
    return file, one_of(file)


def one_of(file):
    return DATA / "drawings" / f"{hashlib_of(file)}.drawing"


def hashlib_of(file):
    return hashlib.sha256(Path(file).read_bytes()).hexdigest().upper()


@check("drawings are kept apart, until that is turned off", "Drawings are kept apart on this computer, never inside the picture", "Turning it off deletes all kept drawings")
def _(t):
    file, drawing = with_a_line(t)
    true("the drawing is kept", drawing.exists())
    data, parts, start = file.read_bytes(), [], 8
    while start < len(data):
        length = int.from_bytes(data[start:start + 4], "big")
        parts.append(data[start + 4:start + 8].decode())
        start += length + 12
    true(f"the picture only has what every PNG has: {sorted(set(parts))}", set(parts) <= {"IHDR", "PLTE", "tRNS", "sRGB", "gAMA", "pHYs", "IDAT", "IEND"})
    same("and nothing after its end", start, len(data))
    same("files beside it", [one.name for one in file.parent.iterdir() if one.is_file()], [file.name])
    Pane(t, "Capture").flip("Keep drawings changeable", "KeepDrawingsChangeable", False)
    # The folder goes too, also while it is looked at.
    wait("the drawings are gone", lambda: not list((DATA / "drawings").glob("*")))
    true("the picture stays", file.exists())
    same("with its line", at(Image.open(file).convert("RGB"), 130, 60), RED)


@check("a picture with another name and place", "Renaming or moving a picture does not lose its drawings")
def _(t):
    file, _ = with_a_line(t)
    new = shown_there.MADE / "somewhere else" / "another name.png"
    new.parent.mkdir(parents=True, exist_ok=True)
    new.unlink(missing_ok=True)
    t.app.stop()
    shutil.move(file, new)
    shown_there.fill_history(t, [(new, 0)])
    e = opened_file(t, new)
    e.pick(130, 60)
    keys("delete")
    before = new.read_bytes()
    keys("ctrl+s")
    wait("the editor closes", e.is_gone, 12)
    wait("the file changes", lambda: new.read_bytes() != before)
    time.sleep(0.5)
    same("the line could be taken away", at(Image.open(new).convert("RGB"), 130, 60), GRAY)


def looks_after_them(t):
    """It does that when history is used for the first time."""
    t.app.start(t.app.settings())
    before = len(t.files())
    t.app.capture()
    drag(300, 300, 420, 380)
    t.app.no_overlay()
    t.file(count=before + 1)


@check("drawings of pictures that are gone", "Drawings of missing pictures are deleted after 30 days")
def _(t):
    file, drawing = with_a_line(t)
    t.app.stop()
    days = lambda one, count: os.utime(one, (time.time() - count * 86400,) * 2)

    def another(name, saved_as):
        new = drawing.with_name(f"{name}.drawing")
        with zipfile.ZipFile(drawing) as old, zipfile.ZipFile(new, "w") as to:
            for part in old.namelist():
                data = old.read(part)
                if part == "drawing.json":
                    data = json.dumps(json.loads(data.decode("utf-8-sig")) | {"SavedAs": str(saved_as)}).encode()
                to.writestr(part, data)
        return new

    old, newer = another("A" * 64, CAPTURES / "gone.png"), another("B" * 64, CAPTURES / "gone.png")
    days(old, 31), days(newer, 29), days(drawing, 90)
    looks_after_them(t)
    wait("the old one is gone", lambda: not old.exists(), 15)
    time.sleep(1)
    same("the one that is newer, and one with its picture", (newer.exists(), drawing.exists()), (True, True))


@check("too many drawings", "Kept drawings take at most 1 GB; the oldest go first")
def _(t):
    t.app.stop()
    folder = DATA / "drawings"
    folder.mkdir(parents=True, exist_ok=True)
    names = [folder / f"{letter * 64}.drawing" for letter in "CDE"]
    try:
        for n, name in enumerate(names):
            with open(name, "wb") as file:
                # Windows does not write what is empty.
                file.truncate(400_000_000)
            os.utime(name, (time.time() - (3 - n) * 3600,) * 2)
        looks_after_them(t)
        wait("the oldest is gone", lambda: not names[0].exists(), 15)
        time.sleep(1)
        same("the other two", [name.exists() for name in names[1:]], [True, True])
    finally:
        for name in names:
            name.unlink(missing_ok=True)


@check("private text in kept drawings", "Private text hidden by OddSnap is also hidden in the kept drawings", settings=COPIES | {"HidePrivateInfo": True, "FindPrivateInfo": True, "ShowCaptureMagnifier": False})
def _(t):
    picture, places = private_page([["Mail", "jane.doe@example.com", "today"], ["Nothing to see in this row"]])
    with Shown(t, picture, (300, 60)) as shown:
        t.app.capture("capture")
        keys("l")
        drag(320, 60 + picture.height - 12, 900, 60 + picture.height - 12)
        keys("enter")
        drag(*shown.place)
        t.app.no_overlay()
        file = t.file(seconds=40)
    line = changed(Image.open(file).convert("RGB"), picture, 60)[picture.height - 20:, 20:600].sum()
    true(f"the line is in the picture: {line}; {t.app.settings().get('KeepDrawingsChangeable')}, {t.app.settings().get('Annotation')}", line > 400)
    kept(file, 10)
    left, top, right, bottom = places[0][1]
    pictures = {}
    with zipfile.ZipFile(one_of(file)) as parts:
        for name in parts.namelist():
            if name.endswith(".png"):
                pictures[name] = Image.open(io.BytesIO(parts.read(name))).convert("RGB")
    true(f"a picture is kept: {list(pictures)}", "picture.png" in pictures)
    for name, one in [*pictures.items(), ("the file", Image.open(file).convert("RGB"))]:
        x, y = (0, 0)
        if one.size != picture.size:
            # All of the screen is kept, so what was left out can come back.
            x, y = shown.place[:2]
        part = pixels(one)[y + top:y + bottom, x + left:x + right]
        true(f"the address is covered in {name}", not part.any())
        other = places[1][0]
        true(f"and the other row is not in {name}", (abs(pixels(one)[y + other[1]:y + other[3], x + other[0]:x + other[2]] - INK).max(axis=-1) < 20).any())


# Printing

@check("printing from the editor", "Print (Ctrl+P)", "Wide pictures print sideways", "Very long pictures go on several sheets")
def _(t):
    with shown_there.Printer() as printer:
        for size, name in (((900, 300), "wide"), ((300, 500), "narrow"), ((300, 3000), "tall")):
            e = opened(t, flat(*size, BLUE))
            keys("ctrl+p")
            sheets = printer.prints(f"from the editor {name}")
            w, h = sheets[0].size
            same(f"the sheet for {name} lies on its side", w > h, name == "wide")
            if name != "tall":
                same("sheets", len(sheets), 1)
            else:
                # A margin of 0.4 inch at both ends, 96 pixels to the inch.
                same("sheets", len(sheets), int(-(-3000 // (h - 76.8))))
                last = shown_there.ink(sheets[-1])
                shown_there.near("how much is on the last one", [last[3] - last[1]], [3000 - (len(sheets) - 1) * (h - 76.8)], 4)
            e.close()
            t.app.calm()


# Pins, stickers and the color picker

@check("where a pin opens", "Opens in the middle of the screen with the mouse")
def _(t):
    left, top, right, bottom = work_area()
    for size in ((400, 240), (300, 500)):
        pin = shown_there.pinned(t, shown_there.checks(*size), f"middle {size[0]}.png")
        same("its size", pin.size, size)
        # In the middle of the screen, or of what the taskbar leaves of it.
        x, y = pin.middle
        true(f"the middle is {x}, {y}", abs(x - (left + right) / 2) <= 2 and min(abs(y - (top + bottom) / 2), abs(y - monitor()[1] / 2)) <= 2)
        keys("esc")
        time.sleep(0.4)


@check("the outline comes back after the brush", "Outline and shadow show again after the brush is lifted")
def _(t):
    file, canvas = shown_there.sticker_file(t)
    t.app.press("Outline", window="Edit sticker")
    # Right of the edge of what is left, where the outline is, far from the brush.
    x, y = canvas.at(shown_there.W // 2, shown_there.H - 30)
    area = x + 1, y - 10, x + max(3, round(3 * canvas.scale)), y + 10
    is_white = lambda: float((pixels(screen(area)).min(axis=-1) > 245).mean()) > 0.6
    move(*canvas.at(20, 20))
    wait("an outline", is_white, 3)
    keys("e")
    mouse_down()
    move(*canvas.at(40, 30))
    wait("none while the brush is down", lambda: not is_white(), 3)
    mouse_up()
    wait("it is there again", is_white, 3)


@check("a color as it is copied", "A click gives the colour under the pointer as RRGGBB")
def _(t):
    for x, y in ((777, 555), (1200, 431)):
        copy()
        t.app.capture("color")
        click(x, y)
        t.app.no_overlay()
        r, g, b = pattern((x, y, x + 1, y + 1))[0, 0]
        same(f"the color at {x}, {y}", wait("a copied color", copied_text).upper(), f"{r:02X}{g:02X}{b:02X}")
