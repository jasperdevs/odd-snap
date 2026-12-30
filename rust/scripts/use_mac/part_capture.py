"""The capture screen: every way to choose, its keys, the bar and its menu, what becomes of the picture, and what goes wrong."""
import random

from base import *

FROM_PAGE = lambda t, count=1: place_of(t.picture(count=count))


@check("dragged in all four directions", "Dragging selects a rectangle in any direction")
def _(t):
    for n, (x, y, right, bottom) in enumerate(((300, 300, 620, 480), (620, 480, 300, 300), (620, 300, 300, 480), (300, 480, 620, 300))):
        t.app.capture()
        t.app.take(x, y, right, bottom)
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
    t.app.take()
    same("then a real one", FROM_PAGE(t), FREE)
    same("files", len(t.files()), 1)


@check("Shift makes a square", "Holding Shift makes a square, in Rectangle only")
def _(t):
    t.app.capture()
    t.app.take(400, 300, 700, 420, held=("shift",))
    left, top, right, bottom = FROM_PAGE(t)
    same("where it starts", (left, top), (400, 300))
    same("width and height", right - left, bottom - top)


@check("a click takes the window under it, and only that", "A plain click takes the outlined window", "Window detection takes the topmost window under the mouse")
def _(t):
    with Page("small") as small:
        # It came last, so it is in front. A click on the page would cover it.
        area = small.window.area
        t.app.capture()
        x, y = small.window.middle
        move(x, y), time.sleep(0.5)
        # Beside the window it is dark, and in it as bright as before. Not at the pointer: the magnifier is right below it.
        inside, beside = (x - 110, y - 110, x - 30, y - 30), (area[0] - 120, y - 40, area[0] - 40, y + 40)
        off = differs(screen(inside), page_at(inside)), differs(screen(beside), page_at(beside))
        true(f"the window stands out: {off[0]:.3f} of it is another color, and {off[1]:.3f} beside it", off[0] < 0.05 < off[1])
        click(x, y)
        t.app.no_overlay()
        same("the window", FROM_PAGE(t), area)


@check("without finding windows a click takes everything", "On by default; the setting turns it off (", "A plain click with nothing outlined takes the whole capture screen", settings={"WindowDetection": 0})
def _(t):
    with Page("small") as small:
        t.app.capture()
        click(*small.window.middle)
        t.app.no_overlay()
        same("the size", t.picture().size, monitor())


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
    t.app.press("More tools")
    keys("esc")
    t.app.no_overlay()
    time.sleep(0.5)
    got = [event for event in t.page.heard(began) if event["what"] in ("press", "release") or event["what"] == "key" and event["key"] == "Escape"]
    same("what the page got", got, [])
    same("files", t.files(), [])
    same("the clipboard", clipboard_kinds(), [])


@check("Esc and right click with every tool, and while dragging")
def _(t):
    for name in ("Rectangle select", "Freeform select", "Center select", "OCR", "Color picker", "QR/Barcode", "Arrow", "Text", "Blur"):
        for how in ("esc", "right"):
            t.app.capture()
            t.app.tool(name)
            if how == "esc":
                keys("esc")
            else:
                click(500, 600, "right")
            wait(f"{name} is cancelled with {how}", lambda: not t.app.overlay(), 5)
    t.app.capture()
    drag(*FREE, release=False)
    keys("esc")
    t.app.no_overlay()
    mouse_up()
    time.sleep(0.8)
    same("files", t.files(), [])


@check("the keyboard goes back where it was", "The keyboard goes back to the program used before")
def _(t):
    for how in ("esc", "take"):
        t.app.capture()
        keys("esc") if how == "esc" else t.app.take()
        t.app.no_overlay()
        time.sleep(0.6)
        same(f"the program with the keyboard after {how}", front(), t.page.process.pid)
        since = time.time()
        keys("k")
        wait("the page hears a key", lambda: t.page.heard(since, "key"), 3)


@check("center and its shapes", "The area grows both ways from the point where the drag starts", "A plain click does nothing and stays open",
       "Shape can be fixed: Free (default), 1:1, 16:9, 4:3, 3:2 or 9:16")
def _(t):
    t.app.capture()
    t.app.tool("Center select")
    click(700, 400)
    time.sleep(0.4)
    true("still open after a click", t.app.overlay())
    t.app.take(700, 420, 800, 480)
    same("around the middle", FROM_PAGE(t), (600, 360, 800, 480))
    for number, ratio in enumerate((1, 16 / 9, 4 / 3, 3 / 2, 9 / 16), 1):
        t.app.start({"CenterSelectionAspectRatio": number, "DefaultCaptureMode": 22})
        t.app.capture()
        t.app.take(600, 420, 760, 520)
        left, top, right, bottom = FROM_PAGE(t, number + 1)
        true(f"{right - left} × {bottom - top} has the shape {ratio:.2f}", abs((right - left) / (bottom - top) - ratio) < 0.04)


@check("freeform", "Draws a free outline; a point is added every 3 px", "The outline closes by itself when the button goes up", "What is outside the outline is see-through in the picture")
def _(t):
    t.app.capture()
    t.app.tool("Freeform select")
    points = [(600, 300), (800, 600), (400, 600)]
    move(*points[0]), mouse_down()
    for (fx, fy), (x, y) in zip(points, points[1:]):
        for n in range(1, 21):
            move(fx + (x - fx) * n / 20, fy + (y - fy) * n / 20)
    mouse_up()
    t.app.no_overlay()
    picture = t.picture().convert("RGBA")
    true(f"about 400 × 300: {picture.size}", abs(picture.width - 400) < 6 and abs(picture.height - 300) < 6)
    same("a corner", picture.getpixel((2, 2))[3], 0)
    x, y = picture.width // 2, picture.height // 2
    same("the middle can be seen", picture.getpixel((x, y))[3], 255)
    left, top, _, _ = place_of(picture.crop((x - 20, y - 20, x + 20, y + 20)))
    true(f"the middle is from there on the page: {left}, {top}", abs(left + 20 - x - 400) < 6 and abs(top + 20 - y - 300) < 6)


@check("full screen and active window from the bar", "Pressing Fullscreen captures the frozen screen")
def _(t):
    with Page("small") as small:
        small.to_front()
        t.app.capture()
        small.close()
        time.sleep(0.5)
        t.app.tool("Fullscreen capture")
        t.app.no_overlay()
        picture = t.picture()
        same("the size", picture.size, monitor())
        same("the page in it, without the bar and its menu", place_of(picture.crop((60, 140, 900, 640))), (60, 140, 900, 640))


@check("the last row and column of the screen", "Dragging to the last pixel of a monitor includes that last row and column", settings={"WindowDetection": 0})
def _(t):
    w, h = monitor()
    t.app.capture()
    t.app.take(w - 200, 300, w - 1, h - 1)
    same("the size", t.picture().size, (200, h - 300))


@check("adjusting before the capture", "On: the chosen area stays and can be changed first", "Edges and corners resize it", "Dragging inside moves it", "Arrow keys move it by 1 px", "Shift+arrows resize it by 1 px at the bottom right",
       "Enter captures", "A small bar shows the size, Capture and Cancel", settings={"AdjustScreenshotArea": True})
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
    same("where", FROM_PAGE(t), (321, 331, 683, 531))


@check("adjusting: double click, the buttons and Esc", "Double click inside captures", "Pressing outside starts a new area", "Escape cancels (Capture/RegionOverlayForm.Input.Keyboard", settings={"AdjustScreenshotArea": True})
def _(t):
    t.app.capture()
    drag(*FREE)
    click(450, 390, times=2)
    t.app.no_overlay()
    same("with a double click", FROM_PAGE(t), FREE)
    t.app.capture()
    drag(*FREE)
    drag(700, 400, 900, 520)
    time.sleep(0.3)
    t.app.press("Capture")
    t.app.no_overlay()
    same("another area, with the button", FROM_PAGE(t, 2), (700, 400, 900, 520))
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
    names = ("Arrow", "Curved arrow", "Line", "Rectangle", "Circle", "Draw", "Highlight", "Black out", "Blur")
    t.app.capture()
    # Blur is over an edge of the page, for it leaves smooth colors as they are. It is moved a little, or the edge would be right
    # between two of its blocks.
    places = [*range(len(names) - 1), 9]
    for n, name in zip(places, names):
        t.app.tool(name)
        x, y = 200 + n % 5 * 140, 260 + n // 5 * 160
        if name == "Blur":
            x += 4
        drag(x, y, x + 110, y + 90)
        time.sleep(0.15)
    t.app.tool("Rectangle select")
    area = (180, 240, 900, 540)
    t.app.take(*area)
    off = changed(t.picture(), area, 8)
    for n, name in zip(places, names):
        x, y = 20 + n % 5 * 140, 20 + n // 5 * 160
        count = int(off[y:y + 90, x:x + 110].sum())
        true(f"{name} drew something ({count} pixels)", count > 120)


@check("undo and redo while drawing", "Ctrl+Z undoes a drawing", "Ctrl+Y or Ctrl+Shift+Z redoes it")
def _(t):
    t.app.capture()
    t.app.tool("Black out")
    for x in (320, 480, 640):
        drag(x, 320, x + 100, 420)
    keys("cmd+z", "cmd+z", "cmd+z", "cmd+y", "cmd+shift+z")
    t.app.tool("Rectangle select")
    area = (300, 300, 760, 440)
    t.app.take(*area)
    off = changed(t.picture(), area)
    same("which are there", [bool(off[70, x - 300 + 50]) for x in (320, 480, 640)], [True, True, False])


@check("text while capturing", "Text being typed is kept when a bar action is used", "Tool keys do nothing while typing text")
def _(t):
    area = (450, 360, 850, 480)
    t.app.capture()
    t.app.tool("Text")
    click(500, 400)
    time.sleep(0.3)
    write("Bach 123 ñ 漢字")
    time.sleep(0.3)
    true("Text is still chosen", t.app.part("Text").is_on)
    t.app.press("Rectangle select")
    t.app.take(*area)
    found = float(changed(t.picture(), area).mean())
    true(f"there is text: {found:.3f}", 0.01 < found < 0.6)


@check("the color picker", "The magnifier always shows here, whatever its setting", "A click takes the pixel under the pointer", "A message shows the color, with a sound", "It goes into the history if history is on", settings={"ShowCaptureMagnifier": False})
def _(t):
    wanted, around = hex_at(600, 455), (440, 295, 760, 615)
    before = len(t.app.history("color_entries"))
    t.app.capture()
    t.app.tool("Color picker")
    move(600, 455)
    time.sleep(0.5)
    true("a lens is shown", differs(screen(around), page_at(around)) > 0.03)
    click(600, 455)
    t.app.no_overlay()
    wait(f"{wanted} is copied", lambda: (copied_text() or "").upper() == wanted)
    wait("the message", lambda: any(wanted.lower() in text.lower() for text in t.app.messages()))
    wait("the history has it", lambda: len(t.app.history("color_entries")) == before + 1)


@check("OCR reads what is on the screen", settings={"OcrAutoCopyToClipboard": True})
def _(t):
    with Page("notes") as notes:
        notes.to_front()
        write("Seven brown horses")
        time.sleep(0.4)
        left, top, right, _ = notes.window.area
        t.app.capture("text")
        t.app.take(left + 2, top + 32, right - 100, top + 110)
        wait("the text is copied", lambda: "seven brown horses" in (copied_text() or "").lower(), 20)


# The bar

@check("the bar on every side", "At the top by default; also bottom, left or right")
def _(t):
    w, h = monitor()
    for side, is_there in enumerate((lambda x, y: y < 160, lambda x, y: y > h - 200, lambda x, y: x < 120, lambda x, y: x > w - 120)):
        t.app.start({"CaptureDockSide": side})
        t.app.capture()
        x, y = t.app.part("Close").middle
        true(f"side {side}: {x}, {y}", is_there(x, y))
        t.app.press("More tools")
        t.app.part("Center select")
        true("its menu is on the screen", all(0 <= part.area[0] and part.area[2] <= w and 0 <= part.area[1] and part.area[3] <= h for part in t.app.parts() if part.names))
        t.app.press("Center select")
        t.app.take(700, 440, 760, 480)
        same("captured", FROM_PAGE(t, side + 1), (640, 400, 760, 480))


@check("the buttons can be read and pressed by a screen reader", "Screen readers can read and press every button", "Screen readers can read and press the tool and text buttons")
def _(t):
    t.app.capture()
    names = [part.name.split(" (")[0] for part in t.app.parts() if part.kind == "AXButton"]
    print("     ", names)
    for name in ("Select", "Rectangle select", "Freeform select", "Scroll capture", "Record", "OCR", "Color picker", "QR/Barcode", "Sticker", "Arrow", "Text", "More tools", "Color", "Close"):
        true(f"{name} is in {names}", name in names)
    for name in ("Arrow", "Text", "Rectangle select"):
        same(f"pressing {name}", AX.AXUIElementPerformAction(t.app.part(name).element, "AXPress"), 0)
        wait(f"{name} is chosen", lambda: t.app.part(name).is_on)
    AX.AXUIElementPerformAction(t.app.part("Close").element, "AXPress")
    t.app.no_overlay()


@check("the menu of the bar", "Clicking More again closes the menu and does not reopen it (220 ms)", "A click outside only closes the menu")
def _(t):
    t.app.capture()
    more = t.app.press("More tools")
    true("it is open", t.app.find("Center select"))
    more.click(), time.sleep(0.5)
    same("closed by its button", t.app.find("Center select"), None)
    more.click(), time.sleep(0.4)
    click(300, 640), time.sleep(0.4)
    same("closed by a click beside it", t.app.find("Center select"), None)
    true("the capture screen is still there", t.app.overlay())
    t.app.take()
    same("captured", FROM_PAGE(t), FREE)


@check("the keys of the tools", "Drawing tools also have letters, such as A for arrow and T for text", "Tool keys work with the More menu open and close it", "Enter in a drawing tool goes back to Rectangle")
def _(t):
    t.app.capture()
    keys("a")
    drag(400, 400, 560, 500)
    t.app.press("More tools")
    keys("r")
    time.sleep(0.3)
    same("the menu", t.app.find("Center select"), None)
    drag(650, 400, 810, 500)
    keys("enter")
    area = (380, 380, 850, 540)
    t.app.take(*area)
    off = changed(t.picture(), area)
    true("the arrow", off[:, :200].mean() > 0.005)
    true("the rectangle", off[:, 250:].mean() > 0.005)


@check("tools that are turned off", "Tools turned off are nowhere on the bar or in More", settings={"EnabledTools": ["rect", "select", "arrow", "text"]})
def _(t):
    t.app.capture()
    if t.app.find("More tools"):
        t.app.press("More tools")
    names = [part.name.split(" (")[0] for part in t.app.parts() if part.kind == "AXButton"]
    true(f"Arrow and Text are there: {names}", "Arrow" in names and "Text" in names)
    same("others", [name for name in names if name in ("Blur", "Circle", "Emoji", "OCR", "Freeform select", "Rectangle")], [])


# Afterwards

@check("a delay", "Delay works for the capture screen", "Counts down once a second with \"Capturing in N...\"", "Delay works for the fullscreen shortcut", settings={"CaptureDelaySeconds": 3})
def _(t):
    began = time.time()
    keys("option+shift+s")
    wait("the countdown", lambda: any("Capturing in" in text for text in t.app.messages()), 3)
    wait("the capture screen", t.app.overlay, 6)
    true(f"after {time.time() - began:.1f} s", 2.5 < time.time() - began < 6)
    same("the countdown is still there", [text for text in t.app.messages() if "Capturing in" in text], [])
    keys("esc")
    t.app.no_overlay()
    began = time.time()
    t.app.run("fullscreen")
    same("the size", t.picture().size, monitor())
    true("it waited", time.time() - began > 2.5)


@check("every kind of file", "JPG, BMP and WebP can be chosen", "WebP is saved without loss")
def _(t):
    for number, ending in enumerate(("png", "jpg", "bmp", "webp")):
        t.app.start({"CaptureImageFormat": number})
        t.app.capture()
        t.app.take()
        picture = t.picture(ending)
        same("the kind of file", picture.format, {"jpg": "JPEG"}.get(ending, ending.upper()))
        same("the size", picture.size, (320, 180))
        if ending == "jpg":
            true("it looks right", abs(pixels(picture) - pattern(FREE)).mean() < 12)
        else:
            same("where", place_of(picture), FREE)


@check("copied and shown, only one, or neither", "Can also only copy or only preview", "Shows a preview and copies by default")
def _(t):
    for number, (copies, shows) in enumerate(((True, False), (True, True), (False, True), (False, False))):
        t.app.start({"AfterCapture": number})
        copy()
        t.app.capture()
        t.app.take()
        t.file(count=number + 1)
        time.sleep(1)
        same(f"copied and shown with {number}", (copied_picture() is not None, t.app.find("Toast preview image") is not None), (copies, shows))
    t.app.start({"AfterCapture": None})
    copy()
    t.app.capture()
    t.app.take()
    t.app.preview()
    true("copied by default", wait("a copied picture", copied_picture))


@check("no file when that is off", settings={"SaveToFile": False})
def _(t):
    t.app.capture()
    t.app.take()
    same("copied", place_of(wait("a copied picture", copied_picture)), FREE)
    time.sleep(1)
    same("files", t.files(), [])


@check("asked for a name", "Asks for a name first if that setting is on", "Closing that save window ends the capture", settings={"AskForFileNameOnSave": True})
def _(t):
    before = windows_of()
    t.app.capture()
    t.app.take()
    panel_for_files(t, before)
    keys("cmd+a")
    write("my own name")
    time.sleep(0.3)
    keys("enter")
    same("the name", t.file().name, "my own name.png")
    same("where", FROM_PAGE(t), FREE)
    t.app.calm()
    before = windows_of()
    t.app.capture()
    t.app.take()
    panel = panel_for_files(t, before)
    keys("esc")
    wait("it is closed", lambda: panel.handle not in [window.handle for window in windows_of()])
    time.sleep(0.8)
    same("files", len(t.files()), 1)


@check("the editor opens first", "Opens the editor first if that setting is on; off by default", settings={"OpenEditorAfterCapture": True})
def _(t):
    t.app.capture()
    t.app.take()
    t.app.window(EDITOR)
    time.sleep(0.6)
    same("files before it is saved", t.files(), [])
    keys("cmd+s")
    same("where", FROM_PAGE(t), FREE)


@check("the longest side", "Makes the picture smaller if a longest side is set", settings={"CaptureMaxLongEdge": 160})
def _(t):
    t.app.capture()
    t.app.take()
    same("the size", t.picture().size, (160, 90))


@check("the pointer in the picture", "Pointer is left out by default", "With the setting on, it is drawn in fullscreen pictures", "With the setting on, it is part of the frozen screen", "The mouse pointer is in the picture when that is on")
def _(t):
    count = 0
    for settings, shows in (({}, False), ({"ShowCursor": True}, True)):
        t.app.start(settings)
        for area, how in (((560, 360, 660, 460), "fullscreen"), ((500, 300, 700, 500), None)):
            t.page.to_front()
            move(600, 400), time.sleep(0.4)
            count += 1
            if how:
                t.app.run(how)
                picture = t.picture(count=count).crop(area)
            else:
                t.app.capture()
                t.app.take(*area)
                picture = t.picture(count=count)
            same(f"the pointer in {how or 'an area'}", bool(changed(picture, area, 40).sum() > 25), shows)
            t.app.calm()


@check("a page that scrolls becomes one picture", "Enter or Finish ends it", "The result is saved or opened in the editor like other captures")
def _(t):
    with Page("long") as page:
        left, top, right, bottom = page.window.area
        t.app.run("scroll")
        wait("the screen to choose on", t.app.windows)
        time.sleep(0.6)
        drag(left + 10, top + 10, right - 10, bottom - 10)
        t.app.part("Finish", seconds=10)
        time.sleep(0.6)
        move((left + right) // 2, (top + bottom) // 2)
        for _ in range(12):
            wheel(-60)
            time.sleep(0.3)
        keys("enter")
        picture = t.picture(seconds=15)
        w, h = right - left - 20, bottom - top - 20
        same("the width", picture.width, w)
        true(f"{picture.height} is higher than {h}, by about {round(720 * scale())}", abs(picture.height - h - 720 * scale()) < 80)


# What people do in a hurry, and what goes wrong

@check("the folder is missing, a file, or cannot be written", "Makes the folder if it is missing", "A failed save shows \"Save failed\" and a preview that stays", errors=True)
def _(t):
    true("there is no folder", not CAPTURES.exists())
    t.app.capture()
    t.app.take()
    same("it was made", FROM_PAGE(t), FREE)
    t.app.calm()

    def fails():
        copy()
        t.app.capture()
        t.app.take()
        t.app.message("Save failed")
        same("copied anyway", place_of(wait("a copied picture", copied_picture)), FREE)
        t.app.calm()

    CAPTURES.chmod(0o500)
    try:
        fails()
        same("files", len(t.files()), 1)
    finally:
        CAPTURES.chmod(0o700)
    shutil.rmtree(CAPTURES)
    CAPTURES.write_text("a file")
    try:
        fails()
    finally:
        CAPTURES.unlink()


@check("very long names and strange letters", settings={"FileNameTemplate": "ä漢 " + "long " * 60 + ": * ? < > | \" / \\"})
def _(t):
    t.app.capture()
    t.app.take()
    file = t.file()
    print("     ", len(file.name.encode()), file.name[:60])
    same("the folder", file.parent, CAPTURES)
    same("where", FROM_PAGE(t), FREE)
    t.app.run("open", str(file))
    t.app.window(EDITOR)


@check("the same name many times in the same moment")
def _(t):
    for _ in range(4):
        t.app.run("fullscreen", wait_for=False)
    wait("4 files", lambda: len(t.files()) >= 4, 15)
    time.sleep(1)
    same("files", len(t.files()), 4)
    same("half written files", list(CAPTURES.rglob("*.tmp")), [])
    for file in t.files():
        same(f"the size of {file.name}", opened(file).size, monitor())


@check("shortcuts one on top of the other")
def _(t):
    dice = random.Random(7)
    for _ in range(50):
        keys(dice.choice(("option+shift+s", "option+shift+c", "option+shift+t", "esc")), pause=0.03)
    time.sleep(1.5)
    keys("esc")
    t.app.no_overlay()
    t.app.calm()
    t.app.capture()
    t.app.take()
    same("it still works", FROM_PAGE(t), FREE)


@check("another program takes the keyboard during a capture", "Escape works even when another program has the keyboard", "Escape cancels while another program has the keyboard")
def _(t):
    t.app.capture()
    # macOS gives the keyboard to a program that the user opens, and not to one that only starts.
    subprocess.run(["open", "-a", "Calculator"], check=True)
    pid = lambda: subprocess.run(["pgrep", "-x", "Calculator"], capture_output=True, text=True).stdout.split()
    try:
        wait("the other program has the keyboard", lambda: str(front()) in pid(), 10)
        keys("esc")
        t.app.no_overlay()
    finally:
        for one in pid():
            subprocess.run(["kill", one])


@check("100 quick captures: speed, memory and files", settings={"ToastDurationSeconds": 1})
def _(t):
    seen, waits = [], []
    for n in range(100):
        began = time.time()
        keys("option+shift+s", pause=0)
        wait("the capture screen", t.app.overlay, every=0.01)
        waits.append(time.time() - began)
        time.sleep(0.05)
        x = 300 + n % 20 * 10
        drag(x, 300, x + 120, 380, steps=4)
        t.app.no_overlay()
        if n % 25 == 24:
            wait("the files", lambda: len(t.files()) == n + 1, 20)
            time.sleep(2)
            seen.append(t.app.memory())
            print("     ", n + 1, "memory %d MB, %d open files" % seen[-1], "| capture screen after %.0f ms" % (1000 * sorted(waits[-25:])[12]), flush=True)
    files = t.files()
    same("different names", len({file.name for file in files}), 100)
    for n, file in enumerate(files):
        x = 300 + n % 20 * 10
        same(f"picture {n + 1}", place_of(opened(file)), (x, 300, x + 120, 380))
    true(f"memory {seen[0][0]} to {seen[-1][0]} MB", seen[-1][0] < seen[0][0] * 1.3 + 60)
    true(f"open files {seen[0][1]} to {seen[-1][1]}", seen[-1][1] <= seen[0][1] + 20)
