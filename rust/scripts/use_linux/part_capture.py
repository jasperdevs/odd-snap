"""The capture screen: every way to choose, its keys, the bar and its menu, and what becomes of the picture."""
from base import *

ADJUST = {"AdjustScreenshotArea": True}
QUIET = {"WindowDetection": 0, "ShowCaptureMagnifier": False}


def hex_at(at_x, at_y):
    r, g, b = pattern((at_x, at_y, at_x + 1, at_y + 1))[0, 0]
    return f"{r:02X}{g:02X}{b:02X}"


def drawn(picture, area, by=8):
    """The part of the picture that is not from the page. `area`: where on the screen it was taken."""
    return differs(picture, page_picture(area), by)


# Rectangle

@check("dragged in all four directions", "Dragging selects a rectangle in any direction", "X11: the screen is read directly, with no question",
       "A copied capture has the picture, and the file too when saved")
def _(t):
    for n, area in enumerate(((300, 300, 620, 480), (620, 480, 300, 300), (620, 300, 300, 480), (300, 480, 620, 300))):
        t.app.capture()
        t.take(area)
        picture = t.picture(count=n + 1)
        same("where", place_of(picture), FREE)
        same("how see-through", picture.convert("RGBA").getextrema()[3], (255, 255))
        same("copied", place_of(wait("a copied picture", copied_picture)), FREE)
        same("the file is copied too", copied_files(), [str(t.file(count=n + 1))])
        copy()


@check("a small drag stays open", "Smaller than 3×3 px after dragging does nothing and stays open", "It counts as dragging once it is wider or taller than 3 px")
def _(t):
    t.app.capture()
    drag(500, 500, 540, 501)
    time.sleep(0.4)
    true("it is still open", t.app.overlay())
    t.take()
    same("then a real one", place_of(t.picture()), FREE)
    same("files", len(t.files()), 1)


@check("Shift makes a square", "Holding Shift makes a square, in Rectangle only")
def _(t):
    t.app.capture()
    t.take((400, 300, 700, 420), held=("shift",))
    left, top, right, bottom = place_of(t.picture())
    same("where it starts", (left, top), (400, 300))
    same("width and height", right - left, bottom - top)


@check("a click takes the window", "A plain click takes the outlined window", "Window detection takes the topmost window under the mouse")
def _(t):
    with Page("plain", "Below", "#c83214", "400x300+500+250", "managed", "free"), Page("plain", "Above", "#1432c8", "300x200+700+400", "managed", "free") as above:
        above.to_front()
        for n, (at_x, at_y, size, color) in enumerate(((560, 300, (400, 300), (200, 50, 20)), (800, 500, (300, 200), (20, 50, 200)))):
            t.app.capture()
            move(at_x + 4, at_y)
            time.sleep(0.4)
            click(at_x, at_y)
            t.app.no_overlay()
            picture = t.picture(count=n + 1)
            same("the size", picture.size, size)
            same("its color", picture.getpixel((20, 20))[:3], color)


@check("a click takes the title bar too", "Window detection includes the title bar")
def _(t):
    with Page("plain", "With a title", "#c83214", "400x300+500+250") as page:
        inside = page.about.area
        t.app.capture()
        move(704, 400)
        time.sleep(0.4)
        click(700, 400)
        t.app.no_overlay()
        picture = t.picture()
        true(f"higher than its inside: {picture.size}", picture.height >= inside[3] - inside[1] + 12 and picture.width < 440)
        found = box_of(picture, (200, 50, 20), 0)
        same("all of its inside is there", (found[2] - found[0], found[3] - found[1]), (400, 300))
        true(f"the title bar is above it: {found}", found[1] >= 12)


@check("without finding windows a click takes everything", "On by default; the setting turns it off (", "A plain click with nothing outlined takes the whole capture screen", settings=QUIET)
def _(t):
    with Page("plain", "Not found", "#c83214", "400x300+500+250", "managed", "free"):
        t.app.capture()
        click(700, 400)
        t.app.no_overlay()
        same("the size", t.picture().size, (W, H))


@check("right click and Esc cancel, and nothing gets through", "Right click cancels, when the button goes up", "The program below never gets that right click", "Escape cancels, also with a menu open")
def _(t):
    began = time.time()
    t.app.capture()
    move(500, 500), mouse_down("right"), time.sleep(0.4)
    true("still open while the button is down", t.app.overlay())
    mouse_up("right")
    t.app.no_overlay()
    t.app.capture()
    keys("esc")
    t.app.no_overlay()
    t.app.capture()
    click(BAR["More tools"], 38)
    time.sleep(0.3)
    keys("esc")
    t.app.no_overlay()
    time.sleep(0.5)
    same("clicks that the page got", [event for event in t.page.heard(began) if event["what"] in ("press", "release")], [])
    same("Esc that the page got", [event for event in t.page.heard(began, "key") if event["key"] == "Escape"], [])
    same("files", t.files(), [])
    same("the clipboard", clipboard_kinds(), [])


@check("Esc while dragging")
def _(t):
    t.app.capture()
    drag(*FREE, release=False)
    keys("esc")
    t.app.no_overlay()
    mouse_up()
    time.sleep(0.8)
    same("files", t.files(), [])


@check("right click while dragging")
def _(t):
    t.app.capture()
    drag(*FREE, release=False)
    mouse_down("right"), mouse_up("right")
    mouse_up()
    time.sleep(0.8)
    if t.app.overlay():
        keys("esc")
        t.app.no_overlay()
    same("files", t.files(), [])


@check("the keyboard goes back where it was", "The keyboard goes back to the program used before")
def _(t):
    for how in ("esc", "take"):
        t.app.capture()
        keys("esc") if how == "esc" else t.take()
        t.app.no_overlay()
        wait(f"the page is in front after {how}", lambda: front() == t.page.window, 3)
        since = time.time()
        keys("k")
        wait("it gets the keys", lambda: [event for event in t.page.heard(since, "key") if event["key"] == "k"], 3)


@check("Esc while another program has the keyboard", "Escape cancels while another program has the keyboard")
def _(t):
    with Page("notes") as notes:
        t.app.capture()
        object_of(notes.window).set_input_focus(X.RevertToParent, X.CurrentTime)
        x().sync()
        time.sleep(0.3)
        keys("esc")
        t.app.no_overlay()


# Center, freeform, full screen, active window

@check("center", "The area grows both ways from the point where the drag starts", "A plain click does nothing and stays open")
def _(t):
    t.app.capture()
    tool("Center select")
    click(900, 400)
    time.sleep(0.4)
    true("still open after a click", t.app.overlay())
    t.take((900, 500, 1000, 560))
    same("around the middle", place_of(t.picture()), (800, 440, 1000, 560))


for _number, _ratio in enumerate((None, 1, 16 / 9, 4 / 3, 3 / 2, 9 / 16)):
    if _ratio:
        @check(f"center with the shape {_ratio:.2f}", settings={"CenterSelectionAspectRatio": _number, "DefaultCaptureMode": 22})
        def _(t, ratio=_ratio):
            t.app.capture()
            t.take((900, 500, 1060, 600))
            left, top, right, bottom = place_of(t.picture())
            true(f"{right - left} × {bottom - top} has that shape", abs((right - left) / (bottom - top) - ratio) < 0.03)


@check("freeform", "Draws a free outline; a point is added every 3 px", "The outline closes by itself when the button goes up", "What is outside the outline is see-through in the picture")
def _(t):
    t.app.capture()
    tool("Freeform select")
    move(600, 300), mouse_down()
    for to_x, to_y in ((800, 600), (400, 600)):
        from_x, from_y = where()
        for n in range(1, 21):
            move(from_x + (to_x - from_x) * n / 20, from_y + (to_y - from_y) * n / 20)
    mouse_up()
    t.app.no_overlay()
    picture = t.picture().convert("RGBA")
    true(f"about 400 × 300: {picture.size}", abs(picture.width - 400) < 6 and abs(picture.height - 300) < 6)
    same("a corner", picture.getpixel((2, 2))[3], 0)
    at_x, at_y = picture.width // 2, picture.height // 2
    same("the middle can be seen", picture.getpixel((at_x, at_y))[3], 255)
    found = picture.getpixel((at_x, at_y))[:3]
    places = [(left, top) for left in range(396, 405) for top in range(296, 305)]
    true("the middle is from the page", any(tuple(pattern((left + at_x, top + at_y, left + at_x + 1, top + at_y + 1))[0, 0]) == found for left, top in places))


@check("full screen from the bar", "Pressing Fullscreen captures the frozen screen")
def _(t):
    t.app.capture()
    # A window that comes after the screen was frozen.
    with Page("plain", "Later", "#ff0000", "400x300+600+300", "free"):
        tool("Fullscreen capture")
        t.app.no_overlay()
        picture = t.picture()
    same("the size", picture.size, (W, H))
    # Neither the bar, its menu nor that window is in it.
    same("the page in it", place_of(picture.crop((400, 40, 1400, 800))), (400, 40, 1400, 800))


@check("active window from the bar")
def _(t):
    with Page("plain", "Active", "#c83214", "400x300+500+250") as page:
        page.to_front()
        t.app.capture()
        tool("Active window")
        t.app.no_overlay()
        picture = t.picture()
        true(f"about its size: {picture.size}", 400 <= picture.width < 440 and 300 <= picture.height < 360)
        found = box_of(picture, (200, 50, 20), 0)
        same("its inside", (found[2] - found[0], found[3] - found[1]), (400, 300))


@check("the last row and column of the screen", "Dragging to the last pixel of a monitor includes that last row and column", settings=QUIET)
def _(t):
    t.app.capture()
    t.take((W - 200, 300, W - 1, H - 1))
    same("the size", t.picture().size, (200, H - 300))


# Adjusting

@check("adjusting before the capture", "On: the chosen area stays and can be changed first", "Edges and corners resize it", "Dragging inside moves it", "Arrow keys move it by 1 px",
       "Shift+arrows resize it by 1 px at the bottom right", "Enter captures", settings=ADJUST)
def _(t):
    t.app.capture()
    drag(*FREE)
    time.sleep(0.5)
    true("it waits", t.app.overlay())
    same("no file yet", t.files(), [])
    drag(620, 480, 660, 500)            # its corner
    drag(450, 390, 470, 420)            # its middle
    keys("right", "down", "shift+right", "shift+right", "enter")
    t.app.no_overlay()
    same("where", place_of(t.picture()), (321, 331, 683, 531))


@check("adjusting: the small bar", "A small bar shows the size, Capture and Cancel", settings=ADJUST)
def _(t):
    t.app.capture()
    drag(*FREE)
    bar, _ = t.app.says("Capture")
    said = " ".join(word for word, _ in t.app.said(bar))
    true(f"the size is there: {said}", "320" in said and "180" in said)
    # Cancel is only an X, as in the C# app: dark lines on the light bar.
    cancel = t.app.part("Cancel")
    drawn_there = pixels(screen(cancel.area).convert("L"))
    true(f"an X for Cancel: {int(drawn_there.min())} to {int(drawn_there.max())}", int(drawn_there.max()) - int(drawn_there.min()) > 100)
    t.app.press_words("Capture")
    t.app.no_overlay()
    same("where", place_of(t.picture()), FREE)
    t.app.capture()
    drag(*FREE)
    t.app.press("Cancel")
    t.app.no_overlay()
    time.sleep(0.5)
    same("files", len(t.files()), 1)


@check("adjusting: double click, another area and Esc", "Double click inside captures", "Pressing outside starts a new area", settings=ADJUST)
def _(t):
    t.app.capture()
    drag(*FREE)
    click(450, 390, times=2)
    t.app.no_overlay()
    same("with a double click", place_of(t.picture()), FREE)
    t.app.capture()
    drag(*FREE)
    drag(900, 500, 1100, 650)
    time.sleep(0.3)
    keys("enter")
    t.app.no_overlay()
    same("another area", place_of(t.picture(count=2)), (900, 500, 1100, 650))
    t.app.capture()
    drag(*FREE)
    keys("esc")
    t.app.no_overlay()
    time.sleep(0.5)
    same("files", len(t.files()), 2)


# Drawing on the capture screen

@check("every drawing tool on the capture screen", "Drawings made before selecting are part of the picture", settings=QUIET)
def _(t):
    t.app.capture()
    names = ("Arrow", "Curved arrow", "Line", "Rectangle", "Circle", "Draw", "Highlight", "Black out", "Blur")
    for n, name in enumerate(names):
        tool(name)
        left, top = 320 + (n % 5) * 220, 300 + (n // 5) * 200
        drag(left, top, left + 150, top + 110)
        time.sleep(0.15)
    tool("Rectangle select")
    area = (300, 280, 1420, 640)
    t.take(area)
    changed = abs(pixels(t.picture()) - pattern(area)).max(axis=-1) > 6
    for n, name in enumerate(names):
        left, top = 20 + (n % 5) * 220, 20 + (n // 5) * 200
        count = int(changed[top:top + 112, left:left + 152].sum())
        true(f"{name} drew something ({count} pixels)", count > 150)
        changed[max(0, top - 16):top + 128, max(0, left - 16):left + 168] = False
    true(f"nothing is beside them ({int(changed.sum())} pixels)", changed.sum() < 40)


@check("undo and redo while drawing", "Ctrl+Z undoes a drawing", "Ctrl+Y or Ctrl+Shift+Z redoes it", settings=QUIET)
def _(t):
    t.app.capture()
    tool("Black out")
    for left in (320, 520, 720):
        drag(left, 320, left + 100, 420)
    keys("ctrl+z", "ctrl+z", "ctrl+z", "ctrl+y", "ctrl+shift+z")
    tool("Rectangle select")
    t.take((300, 300, 860, 440))
    picture = t.picture()
    same("which are black", [picture.getpixel((left - 250, 70))[:3] == (0, 0, 0) for left in (320, 520, 720)], [True, True, False])


@check("text while capturing", "Text being typed is kept when a bar action is used", "Tool keys do nothing while typing text", settings=QUIET)
def _(t):
    t.app.capture()
    tool("Text")
    click(500, 400)
    time.sleep(0.3)
    # Every letter of it is the key of a tool.
    write("Bach ovals")
    time.sleep(0.3)
    tool("Rectangle select")
    t.take((450, 360, 900, 480))
    changed = abs(pixels(t.picture()) - pattern((450, 360, 900, 480))).max(axis=-1) > 40
    wide = numpy.flatnonzero(changed.any(axis=0))
    true("there is text", len(wide))
    true(f"all of its letters: {wide[-1] - wide[0]} wide", wide[-1] - wide[0] > 90)


@check("the keys of the tools", "Drawing tools also have letters, such as A for arrow and T for text", "Tool keys work with the More menu open and close it", settings=QUIET)
def _(t):
    t.app.capture()
    keys("a")
    drag(400, 400, 560, 500)
    before = screen((900, 90, 1260, 600))
    click(BAR["More tools"], 38)
    time.sleep(0.4)
    true("the menu is open", differs(screen((900, 90, 1260, 600)), before) > 0.2)
    keys("r")
    time.sleep(0.4)
    true("the menu is closed", differs(screen((900, 90, 1260, 600)), before) < 0.02)
    drag(700, 400, 860, 500)
    tool("Rectangle select")
    area = (380, 380, 900, 540)
    t.take(area)
    picture, was = t.picture(), page_picture(area)
    for name, part in (("the arrow", (0, 0, 200, 160)), ("the rectangle", (300, 0, 500, 160))):
        true(name, differs(picture.crop(part), was.crop(part)) > 0.005)
    # A box has nothing in its middle, an arrow has.
    true("the second is a box", differs(picture.crop((360, 50, 440, 90)), was.crop((360, 50, 440, 90))) < 0.01)


@check("the color picker", "The magnifier always shows here, whatever its setting", "A click takes the pixel under the pointer", "It goes into the history if history is on", settings={"ShowCaptureMagnifier": False})
def _(t):
    before = len(t.app.history("color_entries"))
    t.app.capture()
    tool("Color picker")
    move(777, 555)
    time.sleep(0.4)
    around = (517, 295, 1037, 815)
    true("a lens is shown", differs(screen(around), page_picture(around)) > 0.02)
    click(777, 555)
    t.app.no_overlay()
    wait("the color is copied", lambda: (copied_text() or "").upper() == hex_at(777, 555))
    wait("the history has it", lambda: len(t.app.history("color_entries")) == before + 1)


@check("the lens shows pixels of the page", "Shows 11×11 pixels", settings={"ShowCaptureMagnifier": True, "WindowDetection": 0})
def _(t):
    t.app.capture()
    tool("Color picker")
    with Page("plain", "Not seen", "#ff0000", "20x20+10+300", "free"):
        move(800, 500)
        time.sleep(0.4)
        # Only the colors of 11 by 11 pixels around the pointer, each much larger.
        around = pixels(screen((560, 260, 1060, 760)))
        changed = abs(around - pattern((560, 260, 1060, 760))).max(axis=-1) > 0
        near = {tuple(color) for color in pattern((795, 495, 806, 506)).reshape(-1, 3).tolist()}
        far = {tuple(color) for color in pattern((788, 488, 813, 513)).reshape(-1, 3).tolist()} - near
        colors, counts = numpy.unique(around[changed].reshape(-1, 3), axis=0, return_counts=True)
        large = {tuple(color) for color, count in zip(colors.tolist(), counts.tolist()) if count >= 16}
        true(f"pixels in the lens: {len(large & near)}", len(large & near) >= 100)
        same("pixels further away", large & far, set())
    keys("esc")


@check("the crosshair", "1 px lines in the accent color across the whole capture screen", "A 5 px gap stays free around the pointer", settings=QUIET | {"ShowCrosshairGuides": True})
def _(t):
    t.app.capture()
    move(900, 600)
    time.sleep(0.4)
    seen = pixels(screen())
    changed = abs(seen - pattern((0, 0, W, H))).max(axis=-1) > 20
    for name, line, beside in (("across", changed[600, 40:880], changed[590, 40:880]), ("across on the right", changed[600, 920:1880], changed[610, 920:1880]),
                               ("down", changed[640:1040, 900], changed[640:1040, 890]), ("down above", changed[120:580, 900], changed[120:580, 910])):
        true(f"a line {name}: {line.mean():.2f}", line.mean() > 0.97)
        true(f"nothing beside it {name}: {beside.mean():.2f}", beside.mean() < 0.03)
    true("it is one pixel wide", changed[598:603, 300].sum() == 1 and changed[800, 898:903].sum() == 1)
    # As in the C# app the page is seen through it: 150 of 255 are the accent color, and the rest is the page.
    for name, line, page in (("across", seen[600, 40:880], pattern((40, 600, 880, 601))[0]), ("across on the right", seen[600, 920:1880], pattern((920, 600, 1880, 601))[0]),
                             ("down", seen[640:1040, 900], pattern((900, 640, 901, 1040))[:, 0]), ("down above", seen[120:580, 900], pattern((900, 120, 901, 580))[:, 0])):
        off = abs(line - (page * 105 + numpy.array(ACCENT) * 150) / 255).max()
        true(f"the accent color {name}: {off:.1f} off", off <= 2.5)
    same("the gap", int(changed[600, 896:905].sum()), 0)
    keys("esc")


# The bar

@check("the bar on every side", "At the top by default; also bottom, left or right")
def _(t):
    for side, (name, close) in enumerate((("top", (BAR["Close"], 38)), ("bottom", (BAR["Close"], H - 40)), ("left", (30, BAR["Close"] - 420)), ("right", (W - 30, BAR["Close"] - 420)))):
        t.app.start({"CaptureDockSide": side})
        t.app.capture()
        seen, was = screen(), page_picture((0, 0, W, H))
        for n, area in enumerate(((640, 20, 1280, 56), (640, H - 58, 1280, H - 22), (12, 220, 48, 860), (W - 48, 220, W - 12, 860))):
            same(f"{name}: a bar at place {n}", differs(seen.crop(area), was.crop(area)) > 0.3, n == side)
        click(*close)
        t.app.no_overlay()
        same("files", t.files(), [])


@check("the menu of the bar", "Clicking More again closes the menu and does not reopen it (220 ms)", "A click outside only closes the menu")
def _(t):
    area = (900, 90, 1260, 600)
    t.app.capture()
    before = screen(area)
    is_open = lambda: differs(screen(area), before) > 0.2
    more = (BAR["More tools"], 38)
    click(*more), time.sleep(0.4)
    true("it is open", is_open())
    click(*more), time.sleep(0.5)
    true("closed by its button", not is_open())
    click(*more), time.sleep(0.4)
    click(500, 700), time.sleep(0.4)
    true("closed by a click beside it", not is_open())
    true("the capture screen is still there", t.app.overlay())
    t.take()
    same("captured", place_of(t.picture()), FREE)


@check("the quick toolbar opens and closes", "The same shortcut closes it", "It does not open during a capture", "Escape closes it (UI/CaptureToolbarWindow.cs:62", "A click elsewhere closes it")
def _(t):
    def bar():
        return next((one for one in t.app.small_ones() if one.size[0] > 150), None)

    t.app.run("toolbar")
    wait("the quick toolbar", bar)
    t.app.run("toolbar")
    wait("the same again closes it", lambda: not bar())
    t.app.run("toolbar")
    wait("the quick toolbar", bar)
    keys("esc")
    wait("Esc closes it", lambda: not bar())
    t.app.run("toolbar")
    wait("the quick toolbar", bar)
    click(300, 800)
    wait("a click elsewhere closes it", lambda: not bar())
    t.app.capture()
    before = [one.handle for one in t.app.windows()]
    t.app.run("toolbar")
    time.sleep(0.6)
    same("windows during a capture", [one.handle for one in t.app.windows()], before)
    keys("esc")


# Afterwards

@check("a delay", "Delay works for the capture screen", "Counts down once a second with \"Capturing in N...\"", "Delay works for the fullscreen shortcut", settings={"CaptureDelaySeconds": 5})
def _(t):
    began = time.time()
    keys("alt+shift+s")
    seen = []
    while not t.app.overlay() and time.time() < began + 7:
        try:
            seen += re.findall(r"\d", t.app.message("Capturing in", 0.5))
        except Fail:
            pass
    true(f"numbers that get smaller: {seen}", len(set(seen)) > 1 and seen == sorted(seen, reverse=True))
    wait("the capture screen", t.app.overlay, 7)
    true(f"after {time.time() - began:.1f} s", 4.5 < time.time() - began < 7)
    keys("esc")
    t.app.no_overlay()
    began = time.time()
    t.app.run("fullscreen", wait_for=False)
    same("the size", t.picture(seconds=12).size, (W, H))
    true("it waited", time.time() - began > 4.5)


@check("no second wait for Fullscreen on the bar", "Fullscreen chosen on the bar does not wait again", settings={"CaptureDelaySeconds": 3})
def _(t):
    keys("alt+shift+s")
    wait("the capture screen", t.app.overlay, 6)
    began = time.time()
    tool("Fullscreen capture")
    same("the size", t.picture().size, (W, H))
    true(f"at once: {time.time() - began:.1f} s", time.time() - began < 2.8)


for _number, _ending in enumerate(("png", "jpg", "bmp", "webp")):
    @check(f"saved as {_ending}", settings={"CaptureImageFormat": _number})
    def _(t, ending=_ending):
        t.app.capture()
        t.take()
        with Image.open(t.file(ending)) as picture:
            same("the kind of file", picture.format, {"jpg": "JPEG"}.get(ending, ending.upper()))
            same("the size", picture.size, (320, 180))
            if ending != "jpg":
                same("where", place_of(picture), FREE)
            else:
                true("much like the page", abs(pixels(picture) - pattern(FREE)).mean() < 12)


@check("only copied, only shown, both, neither", "Can also only copy or only preview")
def _(t):
    # The order is that of the C# app: copy, both, preview, neither.
    found = []
    for number in range(4):
        t.app.start({"AfterCapture": number})
        copy()
        t.app.capture()
        t.take()
        time.sleep(1.5)
        found.append((bool(clipboard_kinds()), bool(t.app.corner())))
    same("copied and shown", found[:3], [(True, False), (True, True), (False, True)])


@check("no file when that is off", settings={"SaveToFile": False})
def _(t):
    t.app.capture()
    t.take()
    same("copied", place_of(wait("a copied picture", copied_picture)), FREE)
    time.sleep(0.8)
    same("files", t.files(), [])


@check("asked for a name", "Asks for a name first if that setting is on", "Closing that save window ends the capture", settings={"AskForFileNameOnSave": True})
def _(t):
    t.app.capture()
    t.take()
    dialog = file_dialog(t)
    same("no file before it is answered", t.files(), [])
    keys("ctrl+a")
    answer_file(t, "my own name", dialog)
    same("the name", t.file().name, "my own name.png")
    same("where", place_of(t.picture()), FREE)
    t.app.calm()
    t.app.capture()
    t.take()
    dialog = file_dialog(t)
    keys("esc")
    wait("it is closed", lambda: dialog.handle not in [one.handle for one in t.app.windows()])
    time.sleep(0.8)
    same("files", len(t.files()), 1)
    same("previews", t.app.corner(), [])


@check("the same name in the same moment")
def _(t):
    for _ in range(4):
        t.app.run("fullscreen", wait_for=False)
    wait("4 files", lambda: len(t.files()) >= 4, 15)
    time.sleep(1)
    for file in t.files():
        with Image.open(file) as picture:
            picture.load()
            same(f"the size of {file.name}", picture.size, (W, H))


@check("the editor opens first", "Opens the editor first if that setting is on; off by default", settings={"OpenEditorAfterCapture": True})
def _(t):
    t.app.capture()
    t.take()
    t.app.window(EDITOR)
    same("files before it is saved", t.files(), [])
    time.sleep(0.6)
    keys("ctrl+s")
    same("where", place_of(t.picture()), FREE)


@check("the longest side", "Makes the picture smaller if a longest side is set", settings={"CaptureMaxLongEdge": 160})
def _(t):
    t.app.capture()
    t.take()
    same("the size", t.picture().size, (160, 90))


@check("the pointer in the picture", "Pointer is left out by default", "With the setting on, it is drawn in fullscreen pictures", "With the setting on, it is part of the frozen screen",
       "X11: the pointer is in pictures", "The mouse pointer is in the picture when that is on")
def _(t):
    for shows in (None, True):
        t.app.start({} if shows is None else {"ShowCursor": True})
        t.page.to_front()
        move(800, 500), time.sleep(0.3)
        t.app.run("fullscreen")
        picture = t.picture(count=2 if shows else 1).crop((760, 460, 860, 560))
        same("the pointer in a full picture", drawn(picture, (760, 460, 860, 560), 40) > 0.003, bool(shows))
        t.app.calm()
        shutil.rmtree(CAPTURES)
        move(800, 500), time.sleep(0.3)
        t.app.capture()
        t.take((700, 400, 900, 600))
        same("the pointer in an area", drawn(t.picture(), (700, 400, 900, 600), 40) > 0.001, bool(shows))


@check("OddSnap is left out of its own pictures", settings={"ShowOddSnapUiInScreenshots": False})
def _(t):
    # The capture screen cannot be tried: while it is open nothing else is captured, and other programs do see it here.
    t.app.run("fullscreen")
    file = t.file()
    window = t.app.preview()
    t.app.run("fullscreen")
    picture = t.picture(count=2)
    same("the page where the preview is", place_of(picture.crop(window.area)), window.area)
    true("the first one is still there", file.exists())


@check("twenty captures in a row")
def _(t):
    for n in range(20):
        keys("alt+shift+s", pause=0.02)
        wait("the capture screen", t.app.overlay, every=0.02)
        left = 300 + n * 20
        drag(left, 300, left + 120, 380, steps=4)
        t.app.no_overlay()
    wait("20 files", lambda: len(t.files()) == 20, 15)
    time.sleep(0.4)
    found = []
    for file in t.files():
        with Image.open(file) as picture:
            found.append(place_of(picture))
    same("the areas", sorted(found), [(300 + n * 20, 300, 420 + n * 20, 380) for n in range(20)])


@check("shortcuts one on top of the other")
def _(t):
    for _ in range(12):
        for press in ("alt+shift+s", "alt+shift+c", "alt+shift+t", "esc"):
            keys(press, pause=0.03)
    time.sleep(1.5)
    if t.app.overlay():
        keys("esc")
    t.app.no_overlay()
    t.app.capture()
    t.take()
    same("it still works", place_of(t.picture()), FREE)
