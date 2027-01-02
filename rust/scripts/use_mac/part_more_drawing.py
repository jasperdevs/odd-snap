"""The editor in full: every tool, colors, widths, text, changing and turning, opening, saving, zoom, sizes and
added pictures. More about backgrounds is in part_more_pages.py. Most checks are those of Windows, see part_more_capture.py."""

import base
from base import *

_before = len(CHECKS)
from part_more_capture import WIN32GUI, LikeWindows as like, borrow, element_of, look_now, resize, there, work_area  # noqa: E402

# Its checks belong to the other part. They are there already when that one was asked for too.
del CHECKS[_before:]

base.KEYS |= {"pad+": 69, "pad-": 78, "pad0": 82}


def no_previews(t):
    """On this small screen the preview of what was saved lies over the editor."""
    for _ in range(4):
        cross = t.app.panels() and t.app.find("Close preview")
        if not cross:
            return
        cross.click()
        time.sleep(0.3)


def find_picture(e):
    """Where the picture is on the screen, by its edges. The monitor may change its colors a little."""
    w, h = e.picture.size
    x, y, room_w, room_h = e.room
    e.zoom = min(1.0, room_w / w, room_h / h)
    known = pixels(e.picture)
    wide, high = round(w * e.zoom), round(h * e.zoom)
    left, top = x + (room_w - wide) // 2, y + (room_h - high) // 2

    def scaled():
        # Only for pictures with one color along the edge.
        seen = (abs(pixels(screen((left - 20, top - 20, left + wide + 20, top + high + 60))) - known[0, 0]) <= 6).all(axis=-1)
        xs, ys = numpy.flatnonzero(seen[20 + high // 2]), numpy.flatnonzero(seen[:, 20 + wide // 2])
        if len(xs) and len(ys) and abs(xs[-1] - xs[0] - wide) < 8 and abs(ys[-1] - ys[0] - high) < 8:
            return left - 20 + int(xs[0]), top - 20 + int(ys[0])

    def real():
        seen, best = pixels(screen((left - 6, top - 8, left + w + 7, top + h + 61))), (99, None)
        for down in range(68):
            for right in range(13):
                part = seen[down:down + h, right:right + w]
                if part.shape == known.shape and abs(part[0] - known[0]).max() <= 12:
                    off = max(float(abs(part[side] - known[side]).mean()) for side in (numpy.s_[0], numpy.s_[-1], numpy.s_[:, 0], numpy.s_[:, -1]))
                    best = min(best, (off, (left - 6 + right, top - 8 + down)))
        return best[1] if best[0] <= 4 else None

    def look():
        no_previews(e.t)
        return (scaled if e.zoom < 1 else real)()

    e.left, e.top = wait("the picture in the editor", look, 8)


first = borrow("editor", [
    "the letters of the tools", "the order of the tools", "another tool ends typing", "what stays picked with another tool", "Enter while drawing", "right click while capturing",
    "right click beside the picture", "the lens for drawing", "no lens for drawing", "dragging through the colors", "saved colors", "using and removing a saved color", "another color for a drawing",
    "the color of what is picked", "the color of text", "four widths", "fill and hand-drawn", "the shadow button", "changing width, fill and hand-drawn later", "choices are remembered",
    "broken choices", "while drawing and after", "too short to keep", "steps of 45 degrees", "the arrow", "the curved arrow", "shapes", "hand-drawn", "the same wobble", "free lines", "smooth lines",
    "highlights", "two blurs", "black out", "nothing shows what is blacked out", "spotlights", "the eraser", "cut out a level band", "cut out an upright band", "drawings and a cut", "the ruler",
    "the magnifier", "the color of a step number", "step numbers", "higher and lower numbers", "the list of emojis", "the size of emojis", "empty text", "ending a text",
    "the caret and the mouse", "changing a text", "the frame around a text", "the bar for text", "the outline of text", "a box and the outline", "boxes behind text", "the shadow of text",
    "the list of fonts", "how near is near enough", "which tools pick what", "what does not stay picked", "moving", "the ends of a line", "corners",
    "corners of steps, emojis and glasses", "what can't be turned", "copies, order and delete", "the menu of a text", "undo and redo",
])
first.Editor.find_picture = find_picture
first.Editor.is_gone = lambda e: look_now(e.handle) is None


def beside(*names):
    """These look at the whole picture, and the pointer is in pictures of the screen too. So it goes beside it first."""
    seen = first.Editor.seen

    def without_pointer(e):
        move(e.left - 40, e.top + 20)
        time.sleep(0.2)
        return seen(e)

    for one in CHECKS:
        if one.name in names:
            def act(t, act=one.act):
                first.Editor.seen = without_pointer
                try:
                    act(t)
                finally:
                    first.Editor.seen = seen
            one.act = act


beside("the same wobble", "undo and redo")
second = borrow("editor2", [
    "the editor after each capture", "the same picture again", "a picture from a file window", "a copied picture",
    "a picture with drawings", "Copy", "PDF", "the keyboard on the buttons", "Save and Save as new",
    "the original with something blacked out", "back to the first file", "no way back after black out", "the wheel", "moving the picture",
    "drawings when the picture is turned", "a picture on top", "a file on top", "a picture beside", "drawings are not kept", "a picture on top after opening again", "files that others changed",
    "the automatic background", "colors of the background", "no background", "own colors", "even margins", "for every screenshot",
])


def smaller(*names):
    """The pictures of these are a bit too high for this screen, with nothing in the part that is too much."""
    whole = first.flat
    for one in CHECKS:
        if one.name in names:
            def act(t, act=one.act):
                first.flat = lambda w=600, h=400, color=first.GRAY: whole(min(w, 880), min(h, 480), color)
                try:
                    act(t)
                finally:
                    first.flat = whole
            one.act = act


def nothing_kept(*names):
    """Drawings are kept by the bytes of their file. An earlier check can have made the same picture, and then they are there."""
    for one in CHECKS:
        if one.name in names:
            def act(t, act=one.act):
                for file in (DATA / "drawings").glob("*.drawing"):
                    file.unlink()
                act(t)
            one.act = act


nothing_kept("drawings are not kept")
smaller("the frame around a text", "corners", "corners of steps, emojis and glasses", "what can't be turned")
opened_here, opened_file, close, box, changed, flat, kinds, kept = first.opened, first.opened_file, first.close, first.box, first.changed, first.flat, first.kinds, first.kept


@check("where the window opens", "Opens on the screen with the mouse, in the middle", "Opens at most 92% wide and 94% high of the free screen", settings=first.DEFAULTS)
def _(t):
    left, top, right, bottom = work_area()
    for size in ((600, 400), (4000, 3000), (6000, 2000)):
        e = opened_here(like(t), flat(*size))
        area = there(e.handle).area
        close(f"the middle for {size}", ((area[0] + area[2]) / 2, (area[1] + area[3]) / 2), ((left + right) / 2, (top + bottom) / 2), 24)
        _, _, w, h = e.client
        # On this small screen the buttons need a little more. Beside the room for Save as new, which is not there, none is left over.
        spare = e.button("Copy").left - e.button("Zoom in").right
        is_least = spare <= 140 * scale()
        true(f"not wider than allowed for {size}: {w}, with {spare} beside the buttons", w <= (right - left) * 0.92 + 2 or is_least)
        true(f"not higher than allowed for {size}: {h}", area[3] - area[1] <= (bottom - top) * 0.94 + 2)
        if size[0] == 4000:
            true(f"but high: {h}", h > (bottom - top) * 0.8)
            true(f"and as wide as the picture: {w}, shown at {e.zoom:.3f}", is_least or abs(w - 48 - 4000 * e.zoom) < 6)
        if size[0] == 6000:
            true(f"but wide: {w}", w > (right - left) * 0.8)
        e.close()


# Not Command and B: that opens the background, whatever the tools have.
@check("own shortcuts for tools", "Shortcuts the user set for a tool work before the letters", settings=first.DEFAULTS | {"ToolHotkeys": {"line": [0, 0x41], "rectShape": [2, 0x55]}})
def _(t):
    e = opened_here(like(t))
    keys("v", "a")
    true("A is Line now", e.is_on("Line"))
    keys("cmd+u")
    true("Command U is Rectangle", e.is_on("Rectangle"))
    e.draw(100, 100, 200, 160)
    keys("a")
    e.draw(100, 220, 260, 250)
    same("drawn", kinds(e.drawings()), ["rectshape", "line"])


@check("turning text, pictures and shapes", "A handle 24 pixels above turns text, emoji, pictures, shapes, highlights and free lines", "Turning snaps within 3 degrees of straight",
       "Shift turns in steps of 15 degrees", settings=first.DEFAULTS)
def _(t):
    e = opened_here(like(t), flat(800, 470))
    areas = [[80, 90, 100, 60], [300, 90, 100, 60], [520, 90, 100, 60], [80, 250, 100, 60]]
    for key, (x, y, w, h) in zip("rohr", areas):
        keys(key)
        e.draw(x, y, x + w, y + h)
        keys("esc")
    for area, degrees, held in zip(areas, (40, 92, 50, 2), ((), (), ("shift",), ())):
        e.pick(area[0] + 40, area[1] + 30)
        first.turned(e, area, degrees, held)
        keys("esc")
    keys("d")
    e.path((640, 260), (690, 280), (740, 320), steps=5)
    keys("esc")
    first.typing(e, "abc", 80, 380)
    keys("enter", "esc")
    # Not where the letters are: the pointer is in pictures of the screen too.
    move(e.left - 40, e.top + 20)
    time.sleep(0.2)
    left, top, right, bottom = first.ink(e, 80, 380)
    first.emojis(e)
    e.in_popup(24, 64)
    e.click(560, 370)
    copy(flat(100, 60, first.BLUE))
    keys("v", "cmd+v")
    time.sleep(0.4)
    keys("esc")
    others = [636, 256, 108, 68], [left - 4, top - 4, right - left + 8, bottom - top + 8], [544, 354, 32, 32], [350, 205, 100, 60]
    for area in others:
        # The free line is only there where it was drawn.
        e.pick(*((690, 280) if area[0] == 636 else (area[0] + area[2] // 2, area[1] + area[3] // 2)))
        first.turned(e, area, 90, ("shift",))
        keys("esc")
    done = e.drawings()
    close("turned", [one["Rotation"] % 360 for one in done[:4]], [40, 90, 45, 0], 1.2)
    same("snapped", [done[1]["Rotation"] % 360, done[3]["Rotation"] % 360], [90, 0])
    same("the others", [one["$type"] for one in done[4:]], ["drawstroke", "text", "emoji", "image"])
    same(f"they are turned (the text was taken to be at {others[1]}, and is {done[5]})", [one["Rotation"] for one in done[5:]], [90, 90, 90])
    xs, ys = zip(*done[4]["Points"])
    true(f"the free line is higher than wide: {max(xs) - min(xs)}, {max(ys) - min(ys)}", max(ys) - min(ys) > max(xs) - min(xs) + 15 or done[4]["Rotation"] == 90)


@check("a cut while capturing", "While capturing, the part freed by a cut turns black", settings=first.DEFAULTS)
def _(t):
    before = pixels(screen())
    t.app.capture()
    keys("k")
    drag(700, 400, 706, 500)
    time.sleep(0.3)
    keys("enter")
    drag(300, 300, 900, monitor()[1] - 1)
    found = pixels(t.picture())
    high, w = found.shape[:2]
    gone = int((found.max(axis=(1, 2)) == 0).sum())
    close("black rows", gone + monitor()[1] - (300 + high), 100, 2)
    true("they are at the bottom", (found[-1] == 0).all())
    near = lambda part, at: int(abs(part - before[at:at + len(part), 300:300 + w]).max())
    true("above the cut", near(found[:98], 300) <= 4)
    true("below the cut", min(near(found[102:300], at) for at in (501, 502, 503)) <= 4)


@check("drawings from the capture screen", "Drawings made while capturing can be changed in the editor later", settings=first.DEFAULTS)
def _(t):
    first.ready(like(t))
    before = pixels(screen())
    t.app.capture()
    keys("l")
    drag(500, 500, 640, 500)
    keys("enter")
    drag(400, 400, 900, 700)
    same("the line", first.at(t.picture(), 170, 100), first.RED)
    e = opened_file(like(t), t.file())
    e.pick(170, 100)
    keys("delete", "l")
    e.draw(60, 250, 200, 250)
    keys("esc")
    done = e.drawings()
    same("one line is left", [one["From"] for one in done], [[60, 250]])
    true("below the first one is the page", abs(pixels(e.result)[50:200] - before[450:600, 400:900]).max() <= 4)


@check("a glass that looks outside", "A magnifier that looks outside the kept part becomes a fixed picture", settings=first.DEFAULTS)
def _(t):
    first.ready(like(t))
    before = pixels(screen())
    t.app.capture()
    keys("g")
    click(500, 480)
    keys("enter")
    # The glass is at 520, 500. What it looks at ends at 521, 501.
    drag(515, 490, 900, 720)
    same("kept as", kinds(kept(t.file())["Drawings"]), ["image"])
    glass = pixels(t.picture())[30:110, 25:105]
    true("it is seen", (abs(glass - before[520:600, 540:620]) > 4).any(axis=-1).mean() > 0.9)


@check("steps of zoom", "Each zoom step is 1.25 times", "Zooms in up to 16 times", "Can't zoom out further than the whole picture", "Zoom out (Ctrl+-)", "Small pictures are never shown larger than real by fitting",
       "Ctrl and + \u2212 0 zoom, also on the number pad", settings=first.DEFAULTS)
def _(t):
    e = opened_here(like(t), second.marked())
    move(*e.at(20, 390))

    def is_wide(what, wanted, by=1.1):
        time.sleep(0.25)
        left, _, right, _ = second.patch(e)
        close(what, right - left, wanted, by)

    def pad(*names):
        key_down("cmd")
        for name in names:
            key_down(name), key_up(name)
            time.sleep(0.06)
        key_up("cmd")

    is_wide("real size to start", 10, 0)
    keys("cmd++")
    is_wide("one step", 12.5)
    keys("cmd++", "cmd++", "cmd++")
    is_wide("four steps", 10 * 1.25 ** 4)
    keys("cmd+-", "cmd+-")
    is_wide("two back", 10 * 1.25 ** 2)
    for _ in range(16):
        keys("cmd++", pause=0.03)
    is_wide("at most", 160)
    keys("cmd+0")
    is_wide("fits again", 10, 0)
    keys("cmd+-", "cmd+-")
    is_wide("not smaller than the whole picture", 10, 0)
    pad("pad+", "pad+", "pad+", "pad-")
    is_wide("with the number pad", 10 * 1.25 ** 2)
    pad("pad0")
    is_wide("and 0 of it", 10, 0)
    e.press("Zoom in"), e.press("Zoom in"), e.press("Zoom out")
    is_wide("with the buttons", 12.5)


@check("another size", "Resize asks for width or height; the other follows in proportion", "Resize allows 1 to 16000 pixels a side", "Resize button is grey for sizes that are not allowed",
       "Drawings grow or shrink along with the picture", "The editor waits while Resize, Background or another question is open", settings=first.DEFAULTS)
def _(t):
    u = like(t)
    e = opened_here(u, flat(600, 300))
    keys("l")
    e.draw(100, 100, 300, 100)
    keys("esc")
    e.press("Background")
    u.app.window("Background")
    # Its question lies over the middle. The corner of the editor is free, and does nothing.
    x, y, w, h = e.client
    click(x + w - 60, y + h - 32)
    time.sleep(0.5)
    true("the editor waits: Save does nothing", u.app.windows("Background") and not e.is_gone() and not t.files())
    u.app.press("Cancel", kind="button")
    u.app.no_window("Background")
    e.press("Resize")
    u.app.window("Resize")
    field = lambda name: u.app.part(name, window="Resize", kind="edit")
    accept = lambda: u.app.part("Resize", window="Resize", kind="button")
    click(x + w - 60, y + h - 32)
    time.sleep(0.5)
    true("it waits here too", u.app.windows("Resize") and not e.is_gone() and not t.files())
    field("Width").click()
    for width, height, is_allowed in (("0", None, False), ("16001", None, False), ("16000", "8000", True), ("300", "150", True)):
        keys("cmd+a")
        write(width)
        time.sleep(0.3)
        same(f"{width} is allowed", not accept().has("disabled"), is_allowed)
        if height:
            same(f"height for {width}", field("Height").value, height)
    field("Height").click()
    keys("cmd+a")
    write("600")
    time.sleep(0.3)
    same("the width follows", field("Width").value, "1200")
    accept().click()
    u.app.no_window("Resize")
    first.to_front(e.handle)
    line = e.drawings()[0]
    same("size", e.result.size, (1200, 600))
    by = 1200 / e.all["Shown"][2]
    close("the line", [part * by for part in (*line["From"], *line["To"])], (200, 200, 600, 200), 2)
    left, top, right, bottom = box(changed(e.result, flat(1200, 600), 60))
    close("the line in the picture", (left, (top + bottom) / 2, right), (200, 200, 600), 4)
    close("twice as thick", first.thick(e.result, 400, 180, 220), 6.4, 0.5)


@check("the ruler with the magnifier", "The ruler works at every angle, with the magnifier", settings={"ShowCaptureMagnifier": True, "ShowCrosshairGuides": False, "WindowDetection": 0})
def _(t):
    w, h = monitor()
    lines = (120, 150, 420, 150), (520, 150, 760, 260), (900, 200, 900, 430), (330, 330, 160, 520), (700, 560, 520, 420), (560, 640, 280, 640)
    t.app.capture()
    t.app.tool("Ruler")
    move(600, 330)
    time.sleep(0.3)
    before = screen()
    for line in lines:
        drag(*line, release=False)
        time.sleep(0.3)
        x, y = line[2:]
        near = max(0, x - 150), max(0, y - 150), min(w, x + 150), min(h, y + 150)
        true(f"the lens at the end of {line}", differs(before.crop(near), screen(near)) > 0.08)
        mouse_up()
        time.sleep(0.2)
    move(60, 700)
    time.sleep(0.3)
    now = screen()
    for left, top, right, bottom in lines:
        # A quarter of the way, where neither its label nor the end is.
        x, y = left + (right - left) // 4, top + (bottom - top) // 4
        spot = x - 4, y - 4, x + 5, y + 5
        true(f"the line at {x}, {y}", differs(before.crop(spot), now.crop(spot), 30) > 0.08)
    keys("esc", "esc")


@check("where the magnifier lands", "The magnifier lands where the button is let go", settings=first.DEFAULTS | {"ShowCaptureMagnifier": False})
def _(t):
    picture = flat()
    e = opened_here(like(t), picture)
    keys("g")
    move(*e.at(100, 100)), move(*e.at(250, 150))
    time.sleep(0.3)
    is_same = lambda one, other: differs(Image.fromarray(numpy.asarray(one, "uint8")), Image.fromarray(numpy.asarray(other, "uint8")), 6) < 0.001
    true("moving alone puts nothing down", is_same(second.whole(e), pixels(picture)))
    e.click(250, 150)
    clicked = second.whole(e)
    true("a click does", not is_same(clicked, pixels(picture)))
    keys("cmd+z")
    time.sleep(0.3)
    true("it is taken back", is_same(second.whole(e), pixels(picture)))
    e.draw(80, 60, 250, 150)
    time.sleep(0.3)
    true("after dragging it is where the button was let go, and only there", is_same(second.whole(e), clicked))


@check("the window of the editor", "Window can be resized, minimised and maximised", "Window can't be made so small that buttons are lost; the picture keeps 240 pixels",
       "Picture fits again when the window changes size, unless zoomed in", settings=first.DEFAULTS)
def _(t):
    u = like(t)
    e = opened_here(u, flat(3000, 1800))
    wide = e.zoom
    left, top, right, bottom = there(e.handle).area
    drag(right - 2, bottom - 2, left + 60, top + 60)
    time.sleep(0.6)
    e.find_picture()
    x, y, w, h = e.client
    true(f"smaller than before: {w}, {h}", w < right - left - 60 and h < bottom - top - 60)
    true(f"room for the picture: {h - 172}", h - 172 >= 238)
    true(f"the picture fits again: {e.zoom}", e.zoom < wide)
    names = ["Background", "Color", "Copy", "More tools", "Save", "Select", "Undo"]
    for name in names:
        part = e.button(name)
        true(f"{name} is inside", x <= part.left and part.right <= x + w and y <= part.top and part.bottom <= y + h)
    small = e.zoom
    resize(e.handle, 20, 40, right - left, bottom - top)
    time.sleep(0.5)
    e.find_picture()
    true(f"and larger again: {e.zoom}", e.zoom > small)
    # The green button fills the screen with it.
    before, handle = there(e.handle).size, e.handle
    a, b, c, d = frame(ask(element_of(handle), "AXFullScreenButton") or ask(element_of(handle), "AXZoomButton"))
    key_down("option")
    click((a + c) // 2, (b + d) // 2)
    key_up("option")
    time.sleep(1.2)
    now = there(handle).size
    true(f"maximised: {before} to {now}", now[0] > before[0] and now[0] >= monitor()[0] - 12)
    e.find_picture()
    WIN32GUI.ShowWindow(handle, 6)
    wait("minimised", lambda: look_now(handle) is None)
    true("it is still a window", any(ask(one, "AXMinimized") for one in ask(t.app.element, "AXWindows") or ()))


@check("the editor pins its picture", "Pin on top (Capture/EditorBar", settings=first.DEFAULTS)
def _(t):
    u = like(t)
    e = opened_here(u, flat(420, 310))
    e.press("Pin on top")
    pin = u.app.window("Pinned capture")
    close("its size", pin.size, (420, 310), 60)
    true(f"above other windows: {pin.level}", pin.level > 0)
    true("the editor stays", not e.is_gone())
