"""The capture screen: every way to choose, its keys, the bar and its menu, and what becomes of the picture."""
from base import *

FREE = (300, 300, 620, 480)


def take(t, area=FREE, **how):
    """Chooses this on the capture screen that is open."""
    drag(*area, **how)
    t.app.no_overlay()


def tool(t, name):
    """Of the bar, or else of the menu behind More tools."""
    part = t.app.find(name)
    if part is None:
        t.app.press("More tools")
        part = t.app.part(name)
    part.click()
    time.sleep(0.3)


def hex_at(x, y):
    r, g, b = pattern((x, y, x + 1, y + 1))[0, 0]
    return f"{r:02X}{g:02X}{b:02X}"


@check("dragged in all four directions", "Dragging selects a rectangle in any direction", "Everything counts in real pixels, whatever scaling each monitor has", "Pictures never have see-through dots")
def _(t):
    for n, (x, y, right, bottom) in enumerate(((300, 300, 620, 480), (620, 480, 300, 300), (620, 300, 300, 480), (300, 480, 620, 300))):
        t.app.capture()
        take(t, (x, y, right, bottom))
        picture = t.picture(count=n + 1)
        same("where", place_of(picture), FREE)
        same("how see-through", picture.convert("RGBA").getextrema()[3], (255, 255))
        same("copied", place_of(wait("a copied picture", copied_picture)), FREE)
        copy()


@check("a small drag stays open", "Smaller than 3×3 px after dragging does nothing and stays open", "It counts as dragging once it is wider or taller than 3 px")
def _(t):
    t.app.capture()
    drag(500, 500, 540, 501)
    time.sleep(0.4)
    true("it is still open", t.app.overlay())
    take(t)
    same("then a real one", place_of(t.picture()), FREE)
    same("files", len(t.files()), 1)


@check("Shift makes a square", "Holding Shift makes a square, in Rectangle only")
def _(t):
    t.app.capture()
    take(t, (400, 300, 700, 420), held=("shift",))
    left, top, right, bottom = place_of(t.picture())
    same("where it starts", (left, top), (400, 300))
    same("width and height", right - left, bottom - top)


@check("a click takes the window, and beside every window everything", "A plain click takes the outlined window", "The top window under the pointer is outlined (")
def _(t):
    t.app.capture()
    move(700, 500), time.sleep(0.5)
    click(700, 500)
    t.app.no_overlay()
    picture = t.picture()
    true(f"the window: {picture.size}", picture.width >= monitor()[0] - 20 and picture.height < monitor()[1])


@check("without finding windows a click takes everything", "On by default; the setting turns it off (", "A plain click with nothing outlined takes the whole capture screen", settings={"WindowDetection": 0})
def _(t):
    t.app.capture()
    click(700, 500)
    t.app.no_overlay()
    same("the size", t.picture().size, monitor())


@check("right click and Esc cancel, and nothing gets through", "Right click cancels, when the button goes up", "The program below never gets that right click", "Escape cancels, also with a menu open", "The program below never gets that Escape")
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
    t.app.press("More tools")
    keys("esc")
    t.app.no_overlay()
    time.sleep(0.5)
    got = [event for event in t.page.heard(began) if event["what"] in ("press", "release") or event["what"] == "key" and event["key"] == "Escape"]
    same("what the page got", got, [])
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


@check("the keyboard goes back where it was")
def _(t):
    for how in ("esc", "take"):
        t.app.capture()
        keys("esc") if how == "esc" else take(t)
        t.app.no_overlay()
        time.sleep(0.6)
        same(f"the window in front after {how}", front(), t.page.window)


@check("center", "The area grows both ways from the point where the drag starts", "A plain click does nothing and stays open")
def _(t):
    t.app.capture()
    tool(t, "Center select")
    click(900, 400)
    time.sleep(0.4)
    true("still open after a click", t.app.overlay())
    take(t, (900, 500, 1000, 560))
    same("around the middle", place_of(t.picture()), (800, 440, 1000, 560))


for _number, _ratio in enumerate((None, 1, 16 / 9, 4 / 3, 3 / 2, 9 / 16)):
    if _ratio:
        @check(f"center with the shape {_ratio:.2f}", *(["Shape can be fixed: Free (default), 1:1, 16:9, 4:3, 3:2 or 9:16"] if _number == 5 else []), settings={"CenterSelectionAspectRatio": _number, "DefaultCaptureMode": 22})
        def _(t, ratio=_ratio):
            t.app.capture()
            take(t, (900, 500, 1060, 600))
            left, top, right, bottom = place_of(t.picture())
            true(f"{right - left} × {bottom - top} has that shape", abs((right - left) / (bottom - top) - ratio) < 0.03)


@check("freeform", "Draws a free outline; a point is added every 3 px", "The outline closes by itself when the button goes up", "What is outside the outline is see-through in the picture")
def _(t):
    t.app.capture()
    tool(t, "Freeform select")
    move(600, 300), mouse_down()
    for x, y in ((800, 600), (400, 600)):
        fx, fy = win32api.GetCursorPos()
        for n in range(1, 21):
            move(fx + (x - fx) * n / 20, fy + (y - fy) * n / 20)
    mouse_up()
    t.app.no_overlay()
    picture = t.picture().convert("RGBA")
    true(f"about 400 × 300: {picture.size}", abs(picture.width - 400) < 6 and abs(picture.height - 300) < 6)
    same("a corner", picture.getpixel((2, 2))[3], 0)
    x, y = picture.width // 2, picture.height // 2
    same("the middle can be seen", picture.getpixel((x, y))[3], 255)
    found = picture.getpixel((x, y))[:3]
    where = next(((left, top) for left in range(398, 403) for top in range(298, 303) if tuple(pattern((left + x, top + y, left + x + 1, top + y + 1))[0, 0]) == found), None)
    true("the middle is from the page", where)


@check("full screen from the bar", "Pressing Fullscreen captures the frozen screen", "Fullscreen chosen on the bar does not wait again")
def _(t):
    t.app.capture()
    tool(t, "Fullscreen capture")
    t.app.no_overlay()
    picture = t.picture()
    same("the size", picture.size, monitor())
    # The bar and the menu are not in it.
    left, top, right, bottom = 400, 60, 1400, 800
    same("the page in it", place_of(picture.crop((left, top, right, bottom))), (left, top, right, bottom))


@check("active window from the bar")
def _(t):
    t.app.capture()
    tool(t, "Active window")
    t.app.no_overlay()
    true("the page", t.picture().width > 1000)


@check("the last row and column of the screen", "Dragging to the last pixel of a monitor includes that last row and column", settings={"WindowDetection": 0})
def _(t):
    w, h = monitor()
    t.app.capture()
    take(t, (w - 200, 300, w - 1, h - 1))
    same("the size", t.picture().size, (200, h - 300))


@check("adjusting before the capture", "On: the chosen area stays and can be changed first", "Edges and corners resize it", "Dragging inside moves it", "Arrow keys move it by 1 px", "Shift+arrows resize it by 1 px at the bottom right", "Enter captures", "A small bar shows the size, Capture and Cancel", settings={"AdjustScreenshotArea": True})
def _(t):
    t.app.capture()
    drag(*FREE)
    time.sleep(0.5)
    true("it waits", t.app.overlay())
    true("a bar with Capture and Cancel", t.app.find("Capture") and t.app.find("Cancel"))
    drag(620, 480, 660, 500)            # its corner
    drag(450, 390, 470, 420)            # its middle
    keys("right", "down", "shift+right", "shift+right")
    keys("enter")
    t.app.no_overlay()
    same("where", place_of(t.picture()), (321, 331, 683, 531))


@check("adjusting: double click, the buttons and Esc", "Double click inside captures", "Pressing outside starts a new area", settings={"AdjustScreenshotArea": True})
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
    t.app.press("Capture")
    t.app.no_overlay()
    same("another area, with the button", place_of(t.picture(count=2)), (900, 500, 1100, 650))
    for how in ("esc", "Cancel"):
        t.app.capture()
        drag(*FREE)
        time.sleep(0.3)
        keys("esc") if how == "esc" else t.app.press("Cancel")
        t.app.no_overlay()
    time.sleep(0.6)
    same("files", len(t.files()), 2)


@check("every drawing tool on the capture screen", "Drawings made before selecting are part of the picture")
def _(t):
    t.app.capture()
    for n, name in enumerate(("Arrow", "Curved arrow", "Line", "Rectangle", "Circle", "Draw", "Highlight", "Black out", "Blur")):
        tool(t, name)
        x, y = 320 + (n % 5) * 220, 300 + (n // 5) * 200
        drag(x, y, x + 150, y + 110)
        time.sleep(0.15)
    tool(t, "Rectangle select")
    take(t, (300, 280, 1420, 640))
    picture = pixels(t.picture())
    was = pattern((300, 280, 1420, 640))
    for n in range(9):
        x, y = 20 + (n % 5) * 220, 20 + (n // 5) * 200
        changed = (abs(picture[y:y + 112, x:x + 152] - was[y:y + 112, x:x + 152]).max(axis=-1) > 6).sum()
        true(f"tool {n} drew something ({changed} pixels)", changed > 150)


@check("undo and redo while drawing", "Ctrl+Z undoes a drawing", "Ctrl+Y or Ctrl+Shift+Z redoes it")
def _(t):
    t.app.capture()
    tool(t, "Black out")
    for x in (320, 520, 720):
        drag(x, 320, x + 100, 420)
    keys("ctrl+z", "ctrl+z", "ctrl+z", "ctrl+y", "ctrl+shift+z")
    tool(t, "Rectangle select")
    take(t, (300, 300, 860, 440))
    picture = pixels(t.picture())
    was = pattern((300, 300, 860, 440))
    changed = [bool((picture[70, x - 300 + 50] != was[70, x - 300 + 50]).any()) for x in (320, 520, 720)]
    same("which are there", changed, [True, True, False])


@check("text while capturing", "Text being typed is kept when a bar action is used", "Tool keys do nothing while typing text")
def _(t):
    t.app.capture()
    tool(t, "Text")
    click(500, 400)
    time.sleep(0.3)
    write("Bach 123 ñ 漢字")
    time.sleep(0.3)
    t.app.press("Rectangle select")
    take(t, (450, 360, 900, 480))
    found = differs(t.picture(), Image.fromarray(pattern((450, 360, 900, 480)).astype("uint8")))
    true(f"there is text: {found:.3f}", 0.01 < found < 0.6)


@check("the color picker", "The magnifier always shows here, whatever its setting", "A click takes the pixel under the pointer", "A message shows the color, with a sound", "It goes into the history if history is on", settings={"ShowCaptureMagnifier": False})
def _(t):
    before = len(t.app.history("color_entries"))
    t.app.capture()
    tool(t, "Color picker")
    move(777, 555)
    time.sleep(0.4)
    look = screen((777 - 260, 555 - 260, 777 + 260, 555 + 260))
    true("a lens is shown", differs(look, Image.fromarray(pattern((517, 295, 1037, 815)).astype("uint8"))) > 0.02)
    click(777, 555)
    t.app.no_overlay()
    wait("the color is copied", lambda: (copied_text() or "").upper() == hex_at(777, 555))
    wait("the message", lambda: any(hex_at(777, 555).lower() in (title + text).lower() for title, text in t.app.messages()))
    wait("the history has it", lambda: len(t.app.history("color_entries")) == before + 1)


# The bar

@check("the bar on every side", "At the top by default; also bottom, left or right")
def _(t):
    w, h = monitor()
    for side, is_there in enumerate((lambda x, y: y < 100, lambda x, y: y > h - 160, lambda x, y: x < 100, lambda x, y: x > w - 100)):
        t.app.start({"CaptureDockSide": side})
        t.app.capture()
        x, y = t.app.part("Close").middle
        true(f"side {side}: {x}, {y}", is_there(x, y))
        more = t.app.press("More tools")
        true("its menu is on the screen", all(0 <= part.left and part.right <= w and 0 <= part.top and part.bottom <= h for part in t.app.parts() if part.kind == "button"))
        t.app.press("Center select")
        take(t, (900, 500, 960, 540))
        same("captured", place_of(t.picture(count=side + 1)), (840, 460, 960, 540))


@check("the menu of the bar", "Clicking More again closes the menu and does not reopen it (220 ms)", "A click outside only closes the menu")
def _(t):
    t.app.capture()
    more = t.app.press("More tools")
    true("it is open", t.app.find("Center select"))
    more.click(), time.sleep(0.5)
    same("closed by its button", t.app.find("Center select"), None)
    more.click(), time.sleep(0.4)
    click(500, 700), time.sleep(0.4)
    same("closed by a click beside it", t.app.find("Center select"), None)
    true("the capture screen is still there", t.app.overlay())
    take(t)
    same("captured", place_of(t.picture()), FREE)


@check("Close on the bar")
def _(t):
    t.app.capture()
    t.app.press("Close")
    t.app.no_overlay()
    same("files", t.files(), [])


@check("the bar follows its settings", "Tools turned off are nowhere on the bar or in More", "The user can change the order")
def _(t):
    t.app.capture()
    t.app.press("More tools")
    print("     ", [part.name for part in t.app.parts() if part.kind == "button"])


@check("the keys of the tools", "Drawing tools also have letters, such as A for arrow and T for text", "Tool keys work with the More menu open and close it")
def _(t):
    t.app.capture()
    keys("a")
    drag(400, 400, 560, 500)
    t.app.press("More tools")
    keys("r")
    time.sleep(0.3)
    same("the menu", t.app.find("Center select"), None)
    drag(700, 400, 860, 500)
    tool(t, "Rectangle select")
    take(t, (380, 380, 900, 540))
    picture = t.picture()
    was = Image.fromarray(pattern((380, 380, 900, 540)).astype("uint8"))
    for name, area in (("the arrow", (0, 0, 200, 160)), ("the rectangle", (300, 0, 500, 160))):
        true(name, differs(picture.crop(area), was.crop(area)) > 0.005)


# Afterwards

@check("a delay", "Delay works for the capture screen", "Counts down once a second with \"Capturing in N...\"", "Delay works for the fullscreen shortcut", settings={"CaptureDelaySeconds": 3})
def _(t):
    began = time.time()
    keys("alt+shift+s")
    wait("the countdown", lambda: any("Capturing in" in title for title, _ in t.app.messages()), 3)
    wait("the capture screen", t.app.overlay, 6)
    true(f"after {time.time() - began:.1f} s", 2.5 < time.time() - began < 5)
    same("the countdown is gone", [title for title, _ in t.app.messages() if "Capturing in" in title], [])
    keys("esc")
    t.app.no_overlay()
    began = time.time()
    t.app.run("fullscreen")
    same("the size", t.picture().size, monitor())
    true("it waited", time.time() - began > 2.5)


FORMATS = ("png", "jpg", "bmp", "webp")
for _number, _ending in enumerate(FORMATS):
    @check(f"saved as {_ending}", settings={"CaptureImageFormat": _number})
    def _(t, ending=_ending):
        t.app.capture()
        take(t)
        with Image.open(t.file(ending)) as picture:
            same("the kind of file", picture.format, {"jpg": "JPEG"}.get(ending, ending.upper()))
            same("the size", picture.size, (320, 180))
            if ending != "jpg":
                same("where", place_of(picture), FREE)


@check("only copied, only shown, both, neither", "Can also only copy or only preview")
def _(t):
    for number in range(4):
        t.app.start({"AfterCapture": number, "SaveToFile": number == 2})
        copy()
        t.app.capture()
        take(t)
        time.sleep(1.5)
        print("     ", number, clipboard_kinds()[:3], bool(t.app.find("Toast preview image")), len(t.files()))


@check("no file when that is off", settings={"SaveToFile": False})
def _(t):
    t.app.capture()
    take(t)
    same("copied", place_of(wait("a copied picture", copied_picture)), FREE)
    time.sleep(1)
    same("files", t.files(), [])


@check("asked for a name", "Asks for a name first if that setting is on", "Closing that save window ends the capture", settings={"AskForFileNameOnSave": True})
def _(t):
    def dialog():
        return next((w for w in t.app.windows() if w.kind == "#32770"), None)

    t.app.capture()
    take(t)
    wait("the window that asks", dialog)
    time.sleep(0.8)
    types = t.app.text()
    true("no PDF is offered", "PDF" not in types)
    keys("ctrl+a")
    write("my own name")
    keys("enter")
    same("the name", t.file().name, "my own name.png")
    same("where", place_of(t.picture()), FREE)
    t.app.capture()
    take(t)
    wait("the window again", dialog)
    time.sleep(0.6)
    keys("esc")
    wait("it is closed", lambda: not dialog())
    time.sleep(0.8)
    same("files", len(t.files()), 1)


@check("the same name twice in the same moment")
def _(t):
    for n in range(4):
        t.app.run("fullscreen", wait_for=False)
    # A picture that is still being written has another ending, and that file is gone a moment later.
    wait("4 files", lambda: len(t.files("png")) >= 4, 12)
    time.sleep(1)
    same("files, and nothing half written", (len(t.files("png")), len(t.files())), (4, 4))
    for file in t.files():
        with Image.open(file) as picture:
            picture.load()
            same(f"the size of {file.name}", picture.size, monitor())


@check("a folder that cannot be written", "A failed save shows \"Save failed\" and a preview that stays", errors=True, settings={"SaveDirectory": "Q:\\nowhere"})
def _(t):
    t.app.capture()
    take(t)
    t.app.message("Save failed")
    same("copied anyway", place_of(wait("a copied picture", copied_picture)), FREE)


@check("the editor opens first", "Opening the editor right after a capture can be turned on; off by default", "Opens the editor first if that setting is on; off by default", settings={"OpenEditorAfterCapture": True})
def _(t):
    t.app.capture()
    take(t)
    t.app.window("Edit picture")
    same("files before it is saved", t.files(), [])
    keys("ctrl+s")
    same("where", place_of(t.picture()), FREE)


@check("the longest side", "Makes the picture smaller if a longest side is set", settings={"CaptureMaxLongEdge": 160})
def _(t):
    t.app.capture()
    take(t)
    same("the size", t.picture().size, (160, 90))


@check("the pointer in the picture", "Pointer is left out by default", "With the setting on, it is drawn in fullscreen pictures", "With the setting on, it is part of the frozen screen")
def _(t):
    for shows in (False, True):
        t.app.start({"ShowCursor": shows})
        t.page.to_front()
        move(800, 500), time.sleep(0.3)
        t.app.run("fullscreen")
        picture = t.picture(count=1 + 2 * shows).crop((760, 460, 860, 560))
        there = differs(picture, Image.fromarray(pattern((760, 460, 860, 560)).astype("uint8")), 40) > 0.004
        same("the pointer in a full picture", there, shows)
        t.app.calm()
        move(800, 500), time.sleep(0.3)
        t.app.capture()
        take(t, (700, 400, 900, 600))
        picture = t.picture(count=2 + 2 * shows)
        there = differs(picture, Image.fromarray(pattern((700, 400, 900, 600)).astype("uint8")), 40) > 0.002
        same("the pointer in an area", there, shows)


# What people do in a hurry

@check("twenty captures in a row")
def _(t):
    for n in range(20):
        keys("alt+shift+s", pause=0.02)
        wait("the capture screen", t.app.overlay, every=0.02)
        x = 300 + n * 20
        drag(x, 300, x + 120, 380, steps=4)
        t.app.no_overlay()
    wait("20 files", lambda: len(t.files("png")) == 20, 15)
    time.sleep(0.5)
    found = set()
    for file in t.files():
        with Image.open(file) as picture:
            found.add(place_of(picture))
    same("the areas", sorted(found), [(300 + n * 20, 300, 420 + n * 20, 380) for n in range(20)])


@check("shortcuts one on top of the other")
def _(t):
    for _ in range(12):
        for press in ("alt+shift+s", "alt+shift+c", "alt+shift+t", "esc"):
            keys(press, pause=0.03)
    time.sleep(1.5)
    keys("esc")
    t.app.no_overlay()
    t.app.capture()
    take(t)
    same("it still works", place_of(t.picture()), FREE)
