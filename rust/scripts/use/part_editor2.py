"""The editor, second half: opening, its window, buttons, saving, zoom, turning, sizes, added pictures, backgrounds, kept drawings.

Uses the helpers of the first half, without its checks.
"""
import threading

from base import *

BEFORE = len(CHECKS)
from part_editor import *  # noqa: E402

# Its checks came with it, unless it was there already.
del CHECKS[BEFORE:]

PINK = (255, 0, 255)
PURPLE, LIGHT = (90, 30, 120), (230, 200, 245)
LOOK = {
    "Background": "gray", "ImagePath": None, "OwnColorList": None, "Frame": 0, "Shape": 0, "Placement": 0, "EvenMargins": False, "Padding": 7.0,
    "Corners": 0.0, "Shadow": 0.0,
}
BACK_GRAY, BACK_BLUE = (0xB4, 0xBA, 0xC4), (0x1D, 0x55, 0xC9)
FILES = WORK / "more"


def file_window(t, path, seconds=10):
    """Types a name in the window for a file and presses Enter."""
    wait("the window for a file", lambda: any(window.kind == "#32770" for window in t.app.windows()), seconds)
    time.sleep(0.9)
    if path is not None:
        write(str(path))
        time.sleep(0.2)
    keys("enter")
    wait("that window is gone", lambda: not any(window.kind == "#32770" for window in t.app.windows()), seconds)
    time.sleep(0.4)


def stored(picture, name="own.png"):
    """As a file somewhere else than the captures."""
    FILES.mkdir(parents=True, exist_ok=True)
    picture.save(FILES / name)
    return FILES / name


def first_file(t, picture=None, draw=None):
    """A capture with this picture. Its file."""
    e = opened(t, picture)
    if draw:
        draw(e)
        keys("esc")
    e.save()
    return e.file


def whole(e):
    """The finished picture, as Ctrl+C gives it."""
    copy()
    to_front(e.handle)
    keys("ctrl+c")
    return pixels(wait("a copied picture", copied_picture))


def add(e, name):
    e.press("Add a picture")
    e.t.app.choose(name)
    time.sleep(0.3)


def patch(e, color=PINK):
    """Where this color is on the screen, inside the editor: left, top, right, bottom."""
    x, y, w, h = e.client
    seen = pixels(screen((x, y + 70, x + w, y + h - 64)))
    left, top, right, bottom = box(abs(seen - color).max(axis=-1) < 60)
    return left + x, top + y + 70, right + x, bottom + y + 70


def marked():
    """Gray, with ten by ten pixels of pink in the middle."""
    picture = flat()
    picture.paste(PINK, (295, 195, 305, 205))
    return picture


# Opening

@check("the editor after each capture", "A setting opens the editor right after each capture", settings={"OpenEditorAfterCapture": True})
def _(t):
    ready(t)
    t.app.capture()
    drag(400, 500, 800, 700)
    t.app.no_overlay()
    handle = t.app.window("Edit picture", 10).handle
    time.sleep(0.5)
    to_front(handle)
    copy()
    keys("ctrl+c")
    same("what is in it", place_of(wait("a copied picture", copied_picture)), (400, 500, 800, 700))


@check("the same picture again", "Opening the same picture again brings its window to the front, also when minimised", "Several editors can be open at once")
def _(t):
    file = first_file(t)
    e = opened_file(t, file)
    other = opened(t, flat(500, 300))
    same("two windows", len(editors(t)), 2)
    same("the new one is in front", front(), other.handle)
    t.app.run("open", str(file))
    wait("the first is in front", lambda: front() == e.handle)
    same("no third window", len(editors(t)), 2)
    win32gui.ShowWindow(e.handle, win32con.SW_MINIMIZE)
    wait("it is minimised", lambda: win32gui.IsIconic(e.handle))
    t.app.run("open", str(file))
    wait("it is back", lambda: not win32gui.IsIconic(e.handle) and front() == e.handle)
    same("still two windows", len(editors(t)), 2)


@check("a picture from a file window", "Any picture file can be opened, asked for with a file window")
def _(t):
    ready(t)
    picture = field(400, 300)
    file = stored(picture)
    was = file.read_bytes()
    e = Editor(t, picture, lambda: (t.app.run("open", wait_for=False), file_window(t, file)))
    keys("l")
    e.draw(60, 60, 200, 60)
    result = e.save()
    same("size", result.size, (400, 300))
    true("the rest is the same", (pixels(result)[80:] == pixels(picture)[80:]).all())
    same("the file itself was not changed", file.read_bytes(), was)


@check("a copied picture", "A picture copied in another app can be opened in the editor", 'With nothing copied it says "No image copied"')
def _(t):
    ready(t)
    copy()
    t.app.run("paste")
    true("it says what to do", "Copy" in t.app.message("No image copied"))
    same("no editor", editors(t), [])
    picture = field(420, 300)
    copy(picture)
    e = Editor(t, picture, lambda: t.app.run("paste"))
    true("the copied picture", (whole(e) == pixels(picture)).all())


@check("a picture that is none", "A picture that can't be opened shows", errors=True)
def _(t):
    FILES.mkdir(parents=True, exist_ok=True)
    (FILES / "broken.png").write_text("This is no picture.")
    t.app.run("open", str(FILES / "broken.png"))
    true("a reason", len(t.app.message("Edit failed").strip()) > 5)
    same("no editor", editors(t), [])


# The window

@check("where the window opens", "Opens on the screen with the mouse, in the middle", "Opens at most 92% wide and 94% high of the free screen")
def _(t):
    left, top, right, bottom = work_area()
    for size in ((600, 400), (4000, 3000), (6000, 2000)):
        e = opened(t, flat(*size))
        area = win32gui.GetWindowRect(e.handle)
        close(f"the middle for {size}", ((area[0] + area[2]) / 2, (area[1] + area[3]) / 2), ((left + right) / 2, (top + bottom) / 2), 24)
        _, _, w, h = e.client
        true(f"not larger than allowed: {w}, {h}", w <= (right - left) * 0.92 + 2 and h <= (bottom - top) * 0.94 + 2)
        # As large as the picture needs: a high one fills the height, a wide one the width.
        if size[0] == 4000:
            true(f"but high: {w}, {h}", h > (bottom - top) * 0.8)
            true(f"and as wide as the picture: {w}, {h}, shown at {e.zoom:.3f}", w <= 942 or abs(w - 48 - 4000 * e.zoom) < 6)
        if size[0] == 6000:
            true(f"but wide: {w}, {h}", w > (right - left) * 0.8)
        e.close()


@check("a large picture", "Large pictures are shown smaller but saved at full size", "Drawing works at any zoom, at the right place")
def _(t):
    e = opened(t, flat(3200, 2000))
    true(f"shown smaller: {e.zoom}", e.zoom < 0.6)
    keys("l")
    e.draw(400, 400, 1600, 400)
    keys("esc")
    done = e.drawings()
    same("size", e.result.size, (3200, 2000))
    close("from there", box(changed(e.result, flat(3200, 2000), 60)), (400, 397, 1600, 403), 6)
    same("drawn", kinds(done), ["line"])
    e = opened(t, flat())
    keys("ctrl++", "ctrl++", "ctrl++", "l")
    zoom, middle = 1.25 ** 3, e.at(300, 200)
    place = lambda x, y: (round(middle[0] + (x - 300) * zoom), round(middle[1] + (y - 200) * zoom))
    drag(*place(200, 150), *place(360, 170))
    keys("esc", "ctrl+0")
    line = e.drawings(count=2)[0]
    close("where it is", (*line["From"], *line["To"]), (200, 150, 360, 170), 1)


@check("a picture with drawings", "Starts with Select when the picture has drawings from before")
def _(t):
    e = opened(t)
    true("a new picture starts with Arrow", e.is_on("Arrow"))
    e.close()
    file = first_file(t, draw=lambda e: (keys("l"), e.draw(60, 60, 200, 60)))
    e = opened_file(t, file)
    true("Select", e.is_on("Select"))
    e.close()
    # Another program has the capture or its drawings for itself for a moment, which only Windows knows.
    import sys
    if sys.platform != "win32":
        return
    kernel32 = ctypes.WinDLL("kernel32")
    kernel32.CreateFileW.restype = ctypes.c_void_p
    drawing = DATA / "drawings" / f"{hashlib.sha256(file.read_bytes()).hexdigest().upper()}.drawing"
    with Image.open(file) as picture:
        seen = picture.convert("RGB")
    for held in (file, drawing):
        handle = kernel32.CreateFileW(str(held), 0x80000000, 0, None, 3, 0, None)
        true(f"{held.suffix} is held", handle not in (None, ctypes.c_void_p(-1).value))
        released = threading.Timer(0.35, kernel32.CloseHandle, [ctypes.c_void_p(handle)])
        released.start()
        e = Editor(t, seen, lambda: t.app.run("open", str(file)))
        released.join()
        true(f"the drawings are there though its {held.suffix} was held", e.is_on("Select"))
        e.close()


@check("sizes of the window", "Window can be resized, minimised and maximised", "Window can't be made so small that buttons are lost; the picture keeps 240 pixels",
       "Picture fits again when the window changes size, unless zoomed in")
def _(t):
    e = opened(t, flat(3000, 1800))
    before = e.zoom
    e.press("Maximize")
    time.sleep(0.4)
    true("maximised", win32gui.GetWindowPlacement(e.handle)[1] == win32con.SW_SHOWMAXIMIZED)
    e.find_picture()
    true(f"the picture grew with it: {before} to {e.zoom}", e.zoom > before)
    e.press("Restore", "Maximize")
    time.sleep(0.4)
    left, top, right, bottom = win32gui.GetWindowRect(e.handle)
    drag(right - 3, bottom - 3, left + 60, top + 60)
    time.sleep(0.5)
    x, y, w, h = e.client
    true(f"smaller than before: {w}, {h}", w < right - left - 100 and h < bottom - top - 100)
    true(f"room for the picture: {h - 84 - 24 - 64}", h - 84 - 24 - 64 >= 238)
    buttons = [part for part in t.app.parts("Edit picture") if part.kind == "button" and part.name.split(" (")[0] in ("Select", "Color", "Undo", "Copy", "Save", "Background", "More tools")]
    same("buttons that are there", sorted(part.name.split(" (")[0] for part in buttons), ["Background", "Color", "Copy", "More tools", "Save", "Select", "Undo"])
    true("all of them are inside", all(x <= part.left and part.right <= x + w and y <= part.top and part.bottom <= y + h for part in buttons))
    # Tools without room on the bar are behind More tools.
    e.press("More tools")
    rows = [row.name.split("\t")[0] for row in wait("the menu", t.app.rows)]
    true(f"the last tool is in the menu: {rows}", any(row.startswith("Ruler") for row in rows))
    for name in ("Eraser", "Cut out", "Ruler"):
        same(f"{name} is in one of the two places", [any(row.startswith(name) for row in rows), bool(t.app.find(name, window="Edit picture", kind="button"))].count(True), 1)
    keys("esc")
    wait("the menu is gone", lambda: not t.app.menu())
    e.find_picture()
    e.press("Minimize")
    wait("minimised", lambda: win32gui.IsIconic(e.handle))


@check("Esc in the editor", "Esc backs out of what is open or picked, but never closes the editor")
def _(t):
    e = opened(t)
    keys("r")
    e.draw(60, 60, 140, 120)
    keys("esc", "delete")
    e.colors()
    before = differs(screen((e.popup[0] + 20, e.popup[1] + 20, e.popup[0] + 200, e.popup[1] + 150)), flat(180, 130))
    true("the colors are open", before > 0.5)
    keys("esc")
    move(*e.at(20, 390))
    time.sleep(0.2)
    now = differs(screen((e.popup[0] + 20, e.popup[1] + 20, e.popup[0] + 200, e.popup[1] + 150)), flat(180, 130))
    true(f"the colors are closed: {before}, {now}", now < before)
    keys(*["esc"] * 5)
    time.sleep(0.3)
    true("the editor is still there", not e.is_gone())
    same("nothing asks", t.app.windows("Discard changes?"), [])
    same("the drawing too", kinds(e.drawings()), ["rectshape"])


@check("what counts as a change", "Changes also count drawings, crop, turn and background")
def _(t):
    file = first_file(t)

    def asks(e):
        win32gui.PostMessage(e.handle, win32con.WM_CLOSE, 0, 0)
        time.sleep(0.5)
        if e.is_gone():
            return False
        true("a question", t.app.part("Discard", kind="button"))
        t.app.press("Cancel", kind="button")
        true("Cancel keeps it open", not e.is_gone())
        to_front(e.handle)
        return True

    e = opened_file(t, file)
    same("without a change it just closes", asks(e), False)
    e = opened_file(t, file)
    keys("l")
    e.draw(60, 60, 200, 60)
    same("a drawing", asks(e), True)
    e.close()
    e = opened_file(t, file)
    keys("ctrl+r")
    same("a turn", asks(e), True)
    e.close()
    e = opened_file(t, file)
    keys("c")
    e.draw(60, 60, 300, 200)
    keys("enter")
    time.sleep(0.3)
    same("a crop", asks(e), True)
    e.close()
    e = opened_file(t, file)
    e.press("Background")
    t.app.press("Apply", kind="button")
    time.sleep(0.3)
    same("a background", asks(e), True)


# The buttons along the bottom

@check("Copy", "Copy (Ctrl+C) (Capture/EditorBar", 'Copy puts the finished picture on the clipboard and says "Copied"')
def _(t):
    picture = field()
    e = opened(t, picture)
    keys("x")
    e.draw(60, 60, 200, 160)
    keys("esc")
    copy()
    e.press("Copy")
    found = pixels(wait("a copied picture", copied_picture))
    true("it says so", t.app.message("Copied"))
    wanted = pixels(picture)
    wanted[60:160, 60:200] = 0
    true("the finished picture", (found == wanted).all())
    true("the editor stays", not e.is_gone())
    keys("ctrl+z")
    true("Ctrl+C too", (whole(e) == pixels(picture)).all())


@check("Pin", "Pin on top (Capture/EditorBar")
def _(t):
    e = opened(t, flat(420, 310))
    before = {window.handle for window in t.app.windows()}
    e.press("Pin on top")
    pin = wait("the pinned picture", lambda: next((window for window in t.app.windows() if window.handle not in before and abs(window.size[0] - 420) < 60 and abs(window.size[1] - 310) < 60), None))
    true("on top of all", win32gui.GetWindowLong(pin.handle, win32con.GWL_EXSTYLE) & win32con.WS_EX_TOPMOST)
    true("the editor stays", not e.is_gone())


@check("PDF", "Save as PDF (Capture/EditorBar", "Save as PDF asks where, with the capture's name and folder")
def _(t):
    file = first_file(t)
    e = opened_file(t, file)
    e.press("Save as PDF")
    file_window(t, None)
    pdf = t.file("pdf")
    same("its name", pdf, file.with_suffix(".pdf"))
    data = pdf.read_bytes()
    true("a PDF", data.startswith(b"%PDF") and b"%%EOF" in data[-1024:])
    true("the editor stays", not e.is_gone())


@check("the keyboard on the buttons", "Buttons show a ring for keyboard focus")
def _(t):
    e = opened(t)
    keys("l")
    e.draw(60, 60, 200, 60)
    keys("esc")
    x, y, w, h = e.client
    bar = x, y + h - 60, x + w, y + h - 4
    move(*e.at(300, 300))
    time.sleep(0.3)
    before = screen(bar)
    keys("tab")
    time.sleep(0.2)
    part = wait("a button has the keyboard", lambda: next((part for part in t.app.parts("Edit picture") if part.kind == "button" and part.has("keyboard")), None))
    left, top, right, bottom = box(changed(screen(bar), before, 20))
    close("the ring is around it", (left + bar[0], top + bar[1], right + bar[0], bottom + bar[1]), part.area, 5)
    same("the first one", part.name.split(" (")[0], "Undo")
    keys("enter")
    time.sleep(0.2)
    true("Enter presses it", e.button("Undo").has("disabled"))


# Saving

@check("Save and Save as new", "Save writes over the capture it came from", "Save as new keeps the old file and makes a new one", "Save (Ctrl+S) (Capture/EditorBar")
def _(t):
    file = first_file(t)
    e = opened_file(t, file)
    keys("l")
    e.draw(60, 60, 200, 60)
    keys("esc")
    e.press("Save")
    wait("the editor closes", e.is_gone, 12)
    same("files", t.files(), [file])
    first = file.read_bytes()
    with Image.open(file) as picture:
        close("the line is in it", at(picture, 130, 60), RED, 0)
    e = opened_file(t, file)
    keys("l")
    e.draw(60, 160, 200, 160)
    keys("esc", "ctrl+shift+s")
    wait("the editor closes", e.is_gone, 12)
    with t.picture(count=2) as picture:
        close("both lines", [*at(picture, 130, 60), *at(picture, 130, 160)], [*RED, *RED], 0)
    same("the old file", file.read_bytes(), first)
    same("files", len(t.files()), 2)


@check("saving fails", "When saving fails the window stays usable with all changes", settings={"SaveDirectory": "Q:\\nowhere"}, errors=True)
def _(t):
    e = opened(t)
    keys("l")
    e.draw(60, 60, 200, 60)
    keys("esc", "ctrl+s")
    t.app.message("Save failed")
    true("the editor is still there", not e.is_gone())
    to_front(e.handle)
    e.draw(60, 160, 200, 160)
    keys("esc")
    time.sleep(0.2)
    found = whole(e)
    same("both lines", [tuple(found[y, 130]) for y in (60, 160)], [RED, RED])


@check("the original with something blacked out", "After saving as new with something blacked out it asks", "Deleting a capture deletes its drawings")
def _(t):
    file = first_file(t, draw=lambda e: (keys("l"), e.draw(60, 300, 200, 300)))
    drawing = DATA / "drawings" / f"{hashlib.sha256(file.read_bytes()).hexdigest().upper()}.drawing"
    true("its drawings are kept", drawing.exists())
    for answer in ("Keep", "Delete"):
        e = opened_file(t, file)
        keys("x")
        e.draw(60, 60, 200, 160)
        keys("esc", "ctrl+shift+s")
        wait("the editor closes", e.is_gone, 12)
        t.app.press(answer, window="Delete the original too?", kind="button", seconds=10)
        t.app.no_window("Delete the original too?")
        if answer == "Keep":
            true("still there", file.exists() and drawing.exists())
    wait("the original is gone", lambda: not file.exists())
    wait("its drawings too", lambda: not drawing.exists())
    same("the new ones stay", len(t.files()), 2)


@check("back to the first file", "The first file is kept, so an edit can be taken back later", '"Go back to original" puts the first file back and removes the drawings', 'A finished restore says "Original restored"',
       'Right click also has "Go back to original" when that is kept', "Drawings, background, next step number and first file come back on reopening")
def _(t):
    file = first_file(t, field())
    first = file.read_bytes()
    e = opened_file(t, file)
    rows = e.menu(500, 300)
    true(f"nothing to go back to yet: {rows}", "Copy" in rows and "Go back to original" not in rows)
    keys("esc")
    keys("n")
    e.click(100, 100), e.click(200, 100)
    e.save()
    true("changed", file.read_bytes() != first)
    e = opened_file(t, file)
    e.press("Background")
    t.app.press("Blue", kind="button")
    t.app.press("Apply", kind="button")
    time.sleep(0.4)
    e.save()
    all_of_it = kept(file)
    same("drawings", [one["Number"] for one in all_of_it["Drawings"]], [1, 2])
    same("the next number", all_of_it["NextStepNumber"], 3)
    same("the background", all_of_it["Look"]["Background"], "blue")
    e = opened_file(t, file)
    e.press("Background")
    true("it can still be removed", t.app.part("Remove background", kind="button"))
    t.app.press("Cancel", kind="button")
    to_front(e.handle)
    keys("v")
    e.choose(5, 5, "Go back to original")
    t.app.message("Original restored")
    same("the first file, byte for byte", file.read_bytes(), first)
    e = opened_file(t, file)
    true("without drawings", e.is_on("Arrow"))


@check("no way back after black out", "The first file is not kept once something was blacked out")
def _(t):
    file = first_file(t, field())
    e = opened_file(t, file)
    keys("x")
    e.draw(60, 60, 200, 160)
    keys("esc", "l")
    e.draw(60, 300, 200, 300)
    keys("esc")
    e.save()
    e = opened_file(t, file)
    keys("v")
    rows = e.menu(500, 200)
    true(f"the menu: {rows}", "Copy" in rows and "Go back to original" not in rows)
    keys("esc")
    place = DATA / "drawings" / f"{hashlib.sha256(file.read_bytes()).hexdigest().upper()}.drawing"
    with zipfile.ZipFile(place) as parts:
        true("nor in the kept drawings", "original" not in parts.namelist())


@check("the automatic background", "A look used for one screenshot does not replace the automatic look", "A new capture that has no background yet gets the automatic one on saving", "A look put on one screenshot does not replace the automatic look", settings={"AddBackdrop": True})
def _(t):
    e = opened(t, look=LOOK)
    keys("l")
    e.draw(60, 60, 200, 60)
    keys("esc")
    result = e.save().convert("RGB")
    same("size", result.size, (684, 484))
    same("its color", at(result, 5, 5), BACK_GRAY)
    same("the line moved along", at(result, 130 + 42, 60 + 42), RED)
    e = opened(t, look=LOOK)
    e.press("Background")
    t.app.press("Blue", kind="button")
    t.app.press("Apply", kind="button")
    time.sleep(0.4)
    result = e.save(count=2).convert("RGB")
    same("one background, not two", result.size, (684, 484))
    same("the chosen one", at(result, 5, 5), BACK_BLUE)
    # "For every screenshot" was on in that window and stayed on, so blue is for all of them now.
    automatic = lambda: (lambda now: (now["AddBackdrop"], now["Backdrop"]["Background"]))(t.app.settings())
    same("the automatic one", automatic(), (True, "blue"))
    # The look is kept a moment after the picture is saved, and `ready` ends OddSnap at once.
    same("the look that is kept", kept(e.file)["Look"]["Background"], "blue")
    # A picture with another look than the automatic one: there it is off, and the new look is only for this one.
    ready(t, look=LOOK)
    same("the automatic one is gray again", automatic(), (True, "gray"))
    e = opened_file(t, e.file)
    e.press("Background")
    t.app.press("White", kind="button")
    t.app.press("Apply", kind="button")
    time.sleep(0.4)
    result = e.save(count=2).convert("RGB")
    same("the new one", at(result, 5, 5), (255, 255, 255))
    same("the automatic one stays", automatic(), (True, "gray"))


# Zoom

@check("steps of zoom", "Each zoom step is 1.25 times", "Zooms in up to 16 times", "Can't zoom out further than the whole picture", "Zoom out (Ctrl+-)", "Small pictures are never shown larger than real by fitting",
       "Ctrl and + \u2212 0 zoom, also on the number pad")
def _(t):
    e = opened(t, marked())
    wide = lambda: patch(e)[2] - patch(e)[0]
    move(*e.at(20, 390))
    same("real size to start", wide(), 10)
    keys("ctrl++")
    time.sleep(0.2)
    close("one step", wide(), 12.5, 1.1)
    keys("ctrl++", "ctrl++", "ctrl++")
    time.sleep(0.2)
    close("four steps", wide(), 10 * 1.25 ** 4, 1.1)
    keys("ctrl+-", "ctrl+-")
    time.sleep(0.2)
    close("two back", wide(), 10 * 1.25 ** 2, 1.1)
    for _ in range(16):
        keys("ctrl++", pause=0.03)
    time.sleep(0.2)
    close("at most", wide(), 160, 1.1)
    keys("ctrl+0")
    time.sleep(0.2)
    same("fits again", wide(), 10)
    keys("ctrl+-", "ctrl+-")
    time.sleep(0.2)
    same("not smaller than the whole picture", wide(), 10)
    key_down("ctrl")
    for code in (0x6B, 0x6B, 0x6B, 0x6D):
        user32.keybd_event(code, user32.MapVirtualKeyW(code, 0), 0, 0)
        user32.keybd_event(code, user32.MapVirtualKeyW(code, 0), 2, 0)
        time.sleep(0.05)
    key_up("ctrl")
    time.sleep(0.2)
    close("with the number pad", wide(), 10 * 1.25 ** 2, 1.1)
    key_down("ctrl")
    user32.keybd_event(0x60, user32.MapVirtualKeyW(0x60, 0), 0, 0)
    user32.keybd_event(0x60, user32.MapVirtualKeyW(0x60, 0), 2, 0)
    key_up("ctrl")
    time.sleep(0.2)
    same("and 0 of it", wide(), 10)
    e.press("Zoom in"), e.press("Zoom in"), e.press("Zoom out")
    close("with the buttons", wide(), 12.5, 1.1)


@check("the wheel", "Wheel zooms at the pointer", "From 200% single pixels show with hard edges")
def _(t):
    picture = marked()
    e = opened(t, picture)
    x, y = e.at(298, 200)
    left, top, right, bottom = patch(e)
    before = (x - left) / (right - left), (y - top) / (bottom - top)
    move(x, y)
    wheel(5)
    time.sleep(0.3)
    left, top, right, bottom = patch(e)
    close("larger", right - left, 10 * 1.25 ** 5, 1.5)
    close("the same place is under the pointer", ((x - left) / (right - left), (y - top) / (bottom - top)), before, 0.05)
    row = pixels(screen((left - 12, (top + bottom) // 2, right + 12, (top + bottom) // 2 + 1)))[0]
    same("only two colors, so the edges are hard", {tuple(color) for color in row.tolist()}, {GRAY, PINK})
    wheel(-30)
    time.sleep(0.2)
    left, top, right, bottom = patch(e)
    same("back to all of it", (right - left, left), (10, e.at(295, 0)[0]))


@check("moving the picture", "Middle button drag moves the picture when zoomed in", "Space and drag moves the picture when zoomed in", "Part of the picture always stays in view")
def _(t):
    e = opened(t, marked())
    start = patch(e)
    x, y = e.at(300, 200)
    drag(x - 50, y - 50, x + 10, y - 10, button="middle")
    time.sleep(0.2)
    same("not when all of it is seen", patch(e), start)
    keys(*["ctrl++"] * 5)
    time.sleep(0.2)
    start = patch(e)
    drag(x - 80, y - 80, x - 20, y - 40, button="middle")
    time.sleep(0.2)
    close("with the middle button", patch(e), (start[0] + 60, start[1] + 40, start[2] + 60, start[3] + 40), 2)
    key_down("space")
    drag(x + 80, y + 80, x + 20, y + 40)
    key_up("space")
    time.sleep(0.2)
    close("back with Space", patch(e), start, 2)
    for _ in range(4):
        drag(x - 380, y - 100, x + 380, y + 100, steps=4, button="middle")
    time.sleep(0.2)
    left, top, w, h = e.room
    seen = pixels(screen((left + w // 2 + 20, top + h // 2 + 30, left + w - 10, top + h - 10)))
    true("the picture is still there", (abs(seen - 200).max(axis=-1) < 4).mean() > 0.4)
    keys("esc")
    true("nothing was drawn", e.button("Undo").has("disabled"))


# Turning and sizes

@check("turning and flipping", "Rotate right (Ctrl+R) (Capture/RegionOverlayForm.EditorImage", "Rotate left (Ctrl+Shift+R)", "Flip sideways", "Flip upside down",
       "Undo also takes back crop, turn, flip, resize, added pictures beside and backgrounds", "The view fits again when undo changes the picture size")
def _(t):
    picture = field()
    was = pixels(picture)
    e = opened(t, picture)

    def flip(name):
        e.press("Rotate or flip")
        t.app.choose(name)

    for what, act, wanted in (
        ("right", lambda: keys("ctrl+r"), numpy.rot90(was, -1)), ("left", lambda: keys("ctrl+shift+r"), numpy.rot90(was, 1)),
        ("right from the menu", lambda: flip("Rotate right"), numpy.rot90(was, -1)), ("left from the menu", lambda: flip("Rotate left"), numpy.rot90(was, 1)),
        ("sideways", lambda: flip("Flip sideways"), was[:, ::-1]), ("upside down", lambda: flip("Flip upside down"), was[::-1]),
    ):
        act()
        time.sleep(0.2)
        found = whole(e)
        true(what, found.shape == wanted.shape and (found == wanted).all())
        keys("ctrl+z")
        time.sleep(0.2)
    keys("c")
    e.draw(100, 100, 300, 250)
    keys("enter")
    time.sleep(0.2)
    close("cropped", whole(e).shape[:2], (150, 200), 2)
    keys("ctrl+z")
    time.sleep(0.2)
    e.press("Resize")
    t.app.press("50%", kind="button")
    keys("enter")
    time.sleep(0.4)
    same("half the size", whole(e).shape[:2], (200, 300))
    to_front(e.handle)
    keys("ctrl+z")
    copy(flat(100, 100, BLUE))
    add(e, "Paste beside")
    keys("ctrl+z")
    e.press("Background")
    t.app.press("Apply", kind="button")
    time.sleep(0.3)
    to_front(e.handle)
    keys("ctrl+z")
    time.sleep(0.3)
    true("everything is taken back", (whole(e) == was).all())
    true("and shown as before", is_like(e.seen(), picture, 3))
    true("nothing more to undo", e.button("Undo").has("disabled"))


@check("drawings when the picture is turned", "Text stays readable when the picture is turned or flipped, and stays inside", "Added pictures turn along with the picture")
def _(t):
    e = opened(t)
    keys("t")
    e.click(60, 340)
    write("HHH")
    keys("enter", "esc")
    halves = flat(100, 60, BLUE)
    halves.paste(GREEN, (50, 0, 100, 60))
    copy(halves)
    keys("v", "ctrl+v")
    time.sleep(0.4)
    keys("esc", "ctrl+r")
    time.sleep(0.2)
    done = e.drawings()
    same("size", e.result.size, (400, 600))
    same("above", at(e.result, 200, 262), BLUE)
    same("below", at(e.result, 200, 338), GREEN)
    text = next(one for one in done if one["$type"] == "text")
    same("the text is upright", text["Rotation"] % 360, 0)
    mask = (abs(pixels(e.result) - RED).max(axis=-1) < 60)
    left, top, right, bottom = box(mask)
    true(f"wider than high: {left, top, right, bottom}", right - left > 1.5 * (bottom - top))
    true("inside", left > 0 and top > 0 and right < 400 and bottom < 600)


@check("another size", "Resize asks for width or height; the other follows in proportion", "Resize allows 1 to 16000 pixels a side", "Resize button is grey for sizes that are not allowed",
       "Drawings grow or shrink along with the picture", "The editor waits while Resize, Background or another question is open")
def _(t):
    e = opened(t, flat(600, 300))
    keys("l")
    e.draw(100, 100, 300, 100)
    keys("esc")
    e.press("Resize")
    t.app.window("Resize")
    field_of = lambda name: t.app.part(name, kind="edit")
    accept = lambda: min((part for part in t.app.parts() if part.kind == "button" and part.name == "Resize" and part.is_shown), key=lambda part: part.top)
    true("the editor waits", not win32gui.IsWindowEnabled(e.handle))
    true("the width has the keyboard", field_of("Width").has("keyboard"))
    for width, height, is_allowed in (("0", None, False), ("16001", None, False), ("16000", "8000", True), ("300", "150", True)):
        keys("ctrl+a")
        write(width)
        time.sleep(0.2)
        same(f"{width} is allowed", not accept().has("disabled"), is_allowed)
        if height:
            same(f"height for {width}", field_of("Height").value, height)
    field_of("Height").click()
    keys("ctrl+a")
    write("600")
    time.sleep(0.2)
    same("the width follows", field_of("Width").value, "1200")
    accept().click()
    t.app.no_window("Resize")
    true("the editor goes on", win32gui.IsWindowEnabled(e.handle))
    to_front(e.handle)
    line = e.drawings()[0]
    same("size", e.result.size, (1200, 600))
    # Drawings are kept as they were on the picture in the window, which is smaller when there is no room for all of it.
    scale = 1200 / e.all["Shown"][2]
    close("the line", [part * scale for part in (*line["From"], *line["To"])], (200, 200, 600, 200), 2)
    left, top, right, bottom = box(changed(e.result, flat(1200, 600), 60))
    close("the line in the picture", (left, (top + bottom) / 2, right), (200, 200, 600), 4)
    close("twice as thick", thick(e.result, 400, 180, 220), 6.4, 0.5)


# Adding a picture

@check("a picture on top", "Paste on top (Ctrl+V) (Capture/RegionOverlayForm.EditorImage", "On top: real size, but at most 60% of the picture, in the middle", "A picture put on top is picked and Select is chosen",
       "See-through makes the picked added picture 50% solid, and back", "Menu: See-through, for added pictures")
def _(t):
    e = opened(t)
    keys("l")
    copy(flat(200, 100, BLUE))
    keys("ctrl+v")
    time.sleep(0.4)
    true("Select is chosen", e.is_on("Select"))
    keys("right", "down")
    add(e, "See-through")
    keys("esc")
    time.sleep(0.2)
    close("half see-through", at(e.seen(), 300, 200), (100, 100, 228), 3)
    rows = e.menu(300, 200)
    true(f"also in its own menu: {rows}", "See-through" in rows)
    t.app.choose("See-through")
    copy(flat(900, 300, GREEN))
    add(e, "Paste on top")
    keys("esc")
    done = e.drawings()
    same("where", [one["Rect"] for one in done], [[201, 151, 200, 100], [120, 140, 360, 120]])
    same("solid again", done[0]["Opacity"], 1)
    same("in the file", at(e.result, 300, 200), GREEN)


@check("a file on top", "File on top, asks for a file", "Takes png, jpg, jpeg, bmp, webp and gif", "A file that can't be read is skipped", errors=True)
def _(t):
    e = opened(t)
    for ending in ("png", "jpg", "jpeg", "bmp", "webp", "gif"):
        file = stored(flat(40, 30, BLUE), f"small.{ending}")
        add(e, "File on top...")
        file_window(t, file)
        keys("esc")
    (FILES / "no-picture.png").write_text("This is no picture.")
    add(e, "File on top...")
    file_window(t, FILES / "no-picture.png")
    # The C# app says nothing here, and then nobody knows why there is no picture.
    t.app.message("Edit failed")
    to_front(e.handle)
    done = e.drawings()
    same("six pictures", [(one["$type"], one["Rect"][2:]) for one in done], [("image", [40, 30])] * 6)
    close("in the file", at(e.result, 300, 200), BLUE, 4)


@check("a picture beside", "Paste beside", "File beside, asks for a file", "Beside: made as high as the picture, on the right", "Beside: a white gap of a 60th of the width, at least 8 pixels")
def _(t):
    e = opened(t)
    copy(flat(100, 200, BLUE))
    add(e, "Paste beside")
    found = whole(e)
    same("size", found.shape[:2], (400, 600 + 10 + 200))
    true("the picture", (found[:, :600] == 200).all())
    true("the gap", (found[:, 600:610] == 255).all())
    close("the other one", found[200, 700], BLUE, 0)
    keys("ctrl+z")
    add(e, "File beside...")
    file_window(t, stored(flat(50, 100, GREEN)))
    to_front(e.handle)
    found = whole(e)
    same("size with the file", found.shape[:2], (400, 810))
    close("the file", found[200, 700], GREEN, 0)
    keys("ctrl+z")
    e.close()
    e = opened(t, flat(300, 200))
    copy(flat(100, 200, BLUE))
    add(e, "Paste beside")
    found = whole(e)
    same("8 pixels at least", found.shape[:2], (200, 300 + 8 + 100))
    true("they are white", (found[:, 300:308] == 255).all())


@check("beside a very wide picture", "Beside: the result is cut at 16000 pixels wide")
def _(t):
    e = opened(t, flat(15000, 300))
    copy(flat(2000, 300, BLUE))
    add(e, "Paste beside")
    result = e.save()
    same("size", result.size, (16000, 300))
    same("at the end", at(result, 15999, 100), BLUE)


# Backgrounds

def choose_look(e, *names):
    """Opens the window for backgrounds, clicks these and applies."""
    app = e.t.app
    to_front(e.handle)
    e.press("Background")
    app.window("Background")
    for name in names:
        app.press(name, kind="button")
    app.press("Apply", kind="button")
    app.no_window("Background")
    time.sleep(0.3)


def look_of(e, *names):
    """The picture with it. Takes it back after that."""
    choose_look(e, *names)
    found = whole(e)
    keys("ctrl+z")
    time.sleep(0.15)
    return found


def inside(found, color, by=0):
    return box(abs(found - color).max(axis=-1) <= by)


@check("a background and drawings", '"Remove background" shows when the picture has one', "A new background replaces the old one", "Drawings stay in place and can still be changed after adding a background",
       "Removing a background keeps the drawings", "Black outs become part of the picture before the background is added", "The last look is remembered for next time", "Spotlight does not darken an added background")
def _(t):
    e = opened(t, look=LOOK)
    e.press("Background")
    t.app.window("Background")
    same("nothing to remove yet", t.app.find("Remove background"), None)
    t.app.press("Cancel", kind="button")
    to_front(e.handle)
    keys("l")
    e.draw(60, 60, 260, 60)
    keys("esc", "x")
    e.draw(60, 300, 160, 340)
    keys("esc", "s")
    e.draw(40, 40, 220, 120)
    keys("esc")
    choose_look(e, "White")
    first = whole(e)
    same("size", first.shape[:2], (484, 684))
    same("the background is not darker", tuple(first[5, 5]), (255, 255, 255))
    close("the picture is", first[42 + 200, 42 + 400], (DARK,) * 3, 2)
    same("the line", tuple(first[42 + 60, 42 + 130]), RED)
    same("black", int(first[42 + 300:42 + 340, 42 + 60:42 + 160].sum()), 0)
    choose_look(e, "Blue")
    second = whole(e)
    same("only one background", second.shape[:2], (484, 684))
    same("the new one", tuple(second[5, 5]), BACK_BLUE)
    same("remembered", t.app.settings()["Backdrop"]["Background"], "blue")
    e.press("Background")
    t.app.press("Remove background", kind="button")
    time.sleep(0.4)
    to_front(e.handle)
    third = whole(e)
    same("removed", third.shape[:2], (400, 600))
    same("the line is still there", tuple(third[60, 130]), RED)
    keys("v")
    # Beside the spotlight, which is above the line and would be picked instead.
    e.click(240, 60)
    keys("delete")
    time.sleep(0.2)
    last = whole(e)
    true("the line could be deleted", tuple(last[60, 130]) != RED)
    same("black stays", int(last[300:340, 60:160].sum()), 0)
    choose_look(e)
    same("the last look is there the next time", tuple(whole(e)[5, 5]), BACK_BLUE)


@check("colors of the background", "Background: Match the screenshot, colours taken from the picture", "Match uses a quiet blue grey for a picture without colour", "Match is deep behind dark pictures and light behind light ones",
       "Background: 14 soft colour blends, sunset to graphite", "Background: Blurred screenshot", "Background: OddSnap sunset", "Background: OddSnap night")
def _(t):
    margin = lambda found: numpy.concatenate([found[4:38].reshape(-1, 3), found[-38:-4].reshape(-1, 3)])
    seen = {}
    for name, color in (("dark", (30, 30, 30)), ("light", (240, 240, 240)), ("green", (20, 150, 40))):
        e = opened(t, flat(color=color), look=LOOK)
        seen[name] = margin(look_of(e, "Match the screenshot")).mean(axis=0)
        if name == "green":
            blends = ["Sunset", "Peach", "Candy", "Lavender", "Aurora", "Ocean", "Mint", "Meadow", "Ember", "Rose", "Forest", "Midnight", "Ice", "Graphite"]
            found = {blend: look_of(e, blend) for blend in blends}
            for own, dark, bright in (("OddSnap sunset", (0xB5, 0x43, 0x2F), (0xEC, 0x6C, 0x45)), ("OddSnap night", (0x06, 0x0A, 0x20), (0x10, 0x18, 0x3F))):
                picture = look_of(e, own)
                close(f"the edge of {own}", picture[3, 3], dark, 4)
                close(f"further inside {own}", picture[242, 34], bright, 4)
            for blend, picture in found.items():
                part = margin(picture)
                true(f"{blend} is no flat color", part.std(axis=0).max() > 2)
                steps = abs(numpy.diff(picture[10, :], axis=0)).max()
                true(f"{blend} is soft: {steps}", steps <= 12)
            same("all are different", len({tuple(margin(picture).mean(axis=0).round().astype(int)) for picture in found.values()}), 14)
        e.close()
    true(f"dark behind dark, light behind light: {seen}", seen["dark"].mean() < 110 < 150 < seen["light"].mean())
    true(f"blue gray: {seen}", all(seen[name][2] > seen[name][0] and numpy.ptp(seen[name]) < 70 for name in ("dark", "light")))
    true(f"green from a green picture: {seen}", seen["green"].argmax() == 1)
    text = flat(color=(255, 255, 255))
    for x in range(0, 600, 6):
        text.paste((0, 0, 0), (x, 0, x + 3, 400))
    e = opened(t, text, look=LOOK)
    found = look_of(e, "Blurred screenshot")
    steps = abs(numpy.diff(found[10, 10:-10].astype(int), axis=0)).max()
    true(f"nothing of the stripes is left: {steps}", steps < 10)


@check("no background", "Background: No background, see-through")
def _(t):
    e = opened(t, look=LOOK)
    choose_look(e, "No background")
    result = e.save()
    same("size", result.size, (684, 484))
    result = result.convert("RGBA")
    same("see-through around it", result.getpixel((5, 5))[3], 0)
    same("the picture is not", result.getpixel((342, 242)), (*GRAY, 255))


@check("own colors", "Background: Your own colours, one to five codes with commas", "Own colours start as #FF8A5C, #7A5CFF", "Parts that are not a colour code are skipped")
def _(t):
    e = opened(t, look=LOOK)

    def with_codes(text):
        to_front(e.handle)
        e.press("Background")
        t.app.press("Your own colors", kind="button")
        part = t.app.part("Your own colors", kind="edit")
        was = part.value
        part.click()
        keys("ctrl+a")
        write(text)
        time.sleep(0.2)
        t.app.press("Apply", kind="button")
        t.app.no_window("Background")
        time.sleep(0.3)
        found = whole(e)
        keys("ctrl+z")
        return was, found

    was, found = with_codes("#00FF00, blue, #12")
    same("to start", was, "#FF8A5C, #7A5CFF")
    same("one color that is right", tuple(found[5, 5]), (0, 255, 0))
    true("flat", (found[:40] == (0, 255, 0)).all())
    _, found = with_codes("#FF0000, #0000FF")
    part = numpy.concatenate([found[:40].reshape(-1, 3), found[-40:].reshape(-1, 3)])
    true(f"both colors are in it, up to {part.max(axis=0)}", part[:, 0].max() > 190 and part[:, 2].max() > 190)
    # The first color is strongest at the top left, the second one at the top right.
    close("the first color", found[5, 5], (253, 10, 13), 6)
    close("the second color", found[5, -5], (7, 14, 253), 6)


@check("an own picture as background", "Background: Choose a picture (png, jpg, jpeg, bmp, webp), fills the space", "Cancelling that file window keeps the old background", "A picture that is gone is replaced by the first blend")
def _(t):
    e = opened(t, look=LOOK)
    file = stored(flat(300, 300, GREEN), "back.png")
    sunset = look_of(e, "Sunset")
    choose_look(e, "White")
    e.press("Background")
    t.app.press("Choose a picture...", kind="button")
    wait("the window for a file", lambda: any(window.kind == "#32770" for window in t.app.windows()))
    time.sleep(0.9)
    keys("esc")
    wait("it is gone", lambda: not any(window.kind == "#32770" for window in t.app.windows()))
    t.app.press("Apply", kind="button")
    time.sleep(0.4)
    same("still white", tuple(whole(e)[5, 5]), (255, 255, 255))
    e.press("Background")
    t.app.press("Choose a picture...", kind="button")
    file_window(t, file)
    t.app.press("Apply", kind="button")
    time.sleep(0.4)
    found = whole(e)
    true("the picture is all around", (abs(found[:40] - GREEN) <= 2).all() and (abs(found[:, :40] - GREEN) <= 2).all())
    e.close()
    file.unlink()
    e = opened(t, look=LOOK | {"Background": "image", "ImagePath": str(file)})
    choose_look(e)
    found = whole(e)
    same("size", found.shape, sunset.shape)
    true("the first blend instead", (abs(found[:40] - sunset[:40]) <= 6).mean() > 0.99)


@check("frames", "Frame: White edge", "Frame: Stack, two more cards peek out above", "Frame: Windows window, a title bar with three buttons", "Frame: Window with dots, red, yellow and green",
       "Frame: Instant photo, with a wide edge below", "Window frames are dark on a dark picture and light on a light one", "A narrow picture only gets the close button")
def _(t):
    def buttons(found, area, bar):
        """How many separate things are at the right end of the bar above the picture."""
        left, top, right, _ = area
        part = (abs(found[top - 26:top - 3, max(left, right - 140):right] - bar).max(axis=-1) > 60).any(axis=0)
        gaps, count = 99, 0
        for is_there in part:
            count += is_there and gaps > 8
            gaps = 0 if is_there else gaps + 1
        return count

    for color, bar in ((PURPLE, (0x20,) * 3), (LIGHT, (0xF3,) * 3)):
        e = opened(t, flat(color=color), look=LOOK)
        heights = {}
        for name in ("Windows window", "Window with dots", "Browser"):
            found = look_of(e, name)
            area = inside(found, color)
            # The bar of a browser is 68.4 pixels high here, so it covers a part of the first row.
            same(f"the picture in {name}", (area[2] - area[0], area[3] - area[1]), (600, 399 if name == "Browser" else 400))
            above = (abs(found[:area[1], area[0] + 260] - BACK_GRAY).max(axis=-1) > 8).sum()
            heights[name] = int(above)
            if name != "Browser":
                same(f"the bar of {name}", tuple(found[area[1] - 14, area[0] + 260]), bar)
            if name == "Windows window":
                same("three buttons", buttons(found, area, bar), 3)
            if name == "Window with dots":
                for dot in ((0xFF, 0x5F, 0x57), (0xFE, 0xBC, 0x2E), (0x28, 0xC8, 0x40)):
                    true(f"a dot {dot}", (abs(found[:area[1]] - dot).max(axis=-1) <= 3).sum() > 20)
        close("how high the bars are", [heights["Windows window"], heights["Window with dots"], heights["Browser"]], [29, 29, 69], 2)
        e.close()
    e = opened(t, flat(color=PURPLE), look=LOOK)
    found = look_of(e, "White edge")
    left, top, right, bottom = inside(found, PURPLE)
    white = [(found[(top + bottom) // 2, :left] == 255).all(axis=-1).sum(), (found[:top, 300] == 255).all(axis=-1).sum(), (found[bottom:, 300] == 255).all(axis=-1).sum()]
    # 12 pixels on a picture that is 1000 wide.
    close("the white edge", white, [7, 7, 7], 1)
    found = look_of(e, "Instant photo")
    left, top, right, bottom = inside(found, PURPLE)
    paper = (abs(found - (0xFA, 0xF9, 0xF6)).max(axis=-1) <= 3)
    above, below, beside = paper[:top, 340].sum(), paper[bottom:, 340].sum(), paper[(top + bottom) // 2, :left].sum()
    true(f"paper: {above} above, {below} below, {beside} beside", 9 <= above <= 40 and abs(above - beside) <= 2 and below >= 2.5 * above)
    found = look_of(e, "Stack")
    left, top, right, bottom = inside(found, PURPLE)
    column = abs(found[:top, (left + right) // 2] - BACK_GRAY).max(axis=-1)
    first = int(numpy.flatnonzero(column > 8)[0])
    close("two cards above", top - first, 2 * 17 * 0.6, 1.5)
    steps = (abs(numpy.diff(found[first - 2:top + 2, (left + right) // 2], axis=0)).max(axis=-1) > 6).sum()
    true(f"two cards, so three edges: {steps}", steps >= 3)
    same("none below", int((abs(found[bottom + 1:, (left + right) // 2] - BACK_GRAY).max(axis=-1) > 8).sum()), 0)
    e.close()
    e = opened(t, flat(100, 160, LIGHT), look=LOOK)
    found = look_of(e, "Windows window")
    same("one button for a narrow picture", buttons(found, inside(found, LIGHT), (0xF3,) * 3), 1)


@check("shape and placement", "Shape: same as the screenshot (default), square, 16:9, 4:3, 4:5, 9:16", "The background grows to the shape; the screenshot never shrinks", "Placement: Center (default), Top, Bottom, Left, Right",
       "Against an edge, the picture runs off that edge without round corners there")
def _(t):
    e = opened(t, flat(color=PURPLE), look=LOOK | {"Corners": 40.0})

    def with_choice(menu, row):
        to_front(e.handle)
        e.press("Background")
        t.app.window("Background")
        t.app.press(menu, kind="menu item")
        t.app.choose(row)
        t.app.press("Apply", kind="button")
        t.app.no_window("Background")
        time.sleep(0.3)
        found = whole(e)
        keys("ctrl+z")
        return found

    for row, ratio in (("Square", 1), ("Wide, 16:9", 16 / 9), ("Wide, 4:3", 4 / 3), ("Tall, 4:5", 4 / 5), ("Tall, 9:16", 9 / 16), ("Same as the screenshot", 684 / 484)):
        found = with_choice("Shape", row)
        close(f"shape {row}", found.shape[1] / found.shape[0], ratio, 0.01)
        area = inside(found, PURPLE)
        same("the picture has its size", (area[2] - area[0], area[3] - area[1]), (600, 400))
    # At least the space of every side, and none at the side where it is put.
    for row, wanted in (("Top", (42, 0)), ("Bottom", (42, 84)), ("Left", (0, 42)), ("Right", (84, 42)), ("Center", (42, 42))):
        found = with_choice("Placement", row)
        area = inside(found, PURPLE)
        same(f"the size for {row}", (area[2] - area[0], area[3] - area[1]), (600, 400))
        close(f"placement {row}", area[:2], wanted, 1)
        left, top, right, bottom = area
        is_square = [tuple(found[y, x]) == PURPLE for x, y in ((left, top), (right - 1, top), (left, bottom - 1), (right - 1, bottom - 1))]
        same(f"corners that are not round for {row}", is_square,
             {"Top": [True, True, False, False], "Bottom": [False, False, True, True], "Left": [True, False, True, False], "Right": [False, True, False, True], "Center": [False] * 4}[row])


@check("even margins", "Even margins: the same empty space on all sides; off by default", "Even margins only works when the edge has one colour", "Even margins leaves 2.5 to 6% of the longer side")
def _(t):
    def margins(picture):
        e = opened(t, picture, look=LOOK)
        e.press("Background")
        part = t.app.part("Even margins", kind="check box")
        true("off to start", not part.has("on"))
        part.click()
        time.sleep(0.2)
        t.app.press("Apply", kind="button")
        t.app.no_window("Background")
        time.sleep(0.3)
        found = whole(e)
        e.close()
        return found

    picture = flat(color=LIGHT)
    picture.paste(PURPLE, (60, 40, 400, 200))
    found = margins(picture)
    mask = (abs(found - LIGHT).max(axis=-1) <= 2) | (abs(found - PURPLE).max(axis=-1) <= 2)
    left, top, right, bottom = box(mask)
    a, b, c, d = inside(found, PURPLE)
    sides = [a - left, b - top, right - c, bottom - d]
    true(f"the same on all sides: {sides}", max(sides) - min(sides) <= 1)
    true(f"2.5 to 6%: {sides}", 0.025 * 340 - 1 <= sides[0] <= 0.06 * 600 + 1)
    same("the block is whole", (c - a, d - b), (340, 160))
    same("another edge stays as it is", margins(field()).shape[:2], (484, 684))


@check("space, corners and shadow", "Space around it: 0 to 20%, default 7", "Round corners: 0 to 40, default 10", "Shadow: 0 to 100, default 50")
def _(t):
    e = opened(t, flat(color=PURPLE), look={"Background": "gray"})
    t.app.wanted = None
    for key, wanted in (("end", (20, 40, 100)), ("home", (0, 0, 0))):
        to_front(e.handle)
        e.press("Background")
        window = t.app.window("Background")
        move(window.area[2] - 120, window.middle[1])
        wheel(-20)
        time.sleep(0.3)
        for n, name in enumerate(("Space around it", "Round corners", "Shadow")):
            part = t.app.part(name, kind="slider")
            if key == "end":
                same(f"{name} to start", part.number if part.number is not None else float(part.value), (7, 10, 50)[n])
            part.click()
            keys(key)
            time.sleep(0.1)
            part = t.app.part(name, kind="slider")
            same(f"{name} at the {key}", part.number if part.number is not None else float(part.value), wanted[n])
        t.app.press("Apply", kind="button")
        t.app.no_window("Background")
        time.sleep(0.3)
        found = whole(e)
        same("size", found.shape[:2], (640, 840) if key == "end" else (400, 600))
        if key == "end":
            true("round corners", tuple(found[122, 122]) != PURPLE)
            true("a shadow", (abs(found[525:560, 300:500] - BACK_GRAY).max(axis=-1) > 8).mean() > 0.5)
        keys("ctrl+z")
        time.sleep(0.2)


@check("for every screenshot", '"Use for every screenshot" turns the automatic background on or off')
def _(t):
    e = opened(t, look=LOOK)
    for wanted in (True, False):
        to_front(e.handle)
        e.press("Background")
        part = t.app.part("Use for every screenshot", kind="check box")
        same("before", part.has("on"), not wanted)
        part.click()
        time.sleep(0.2)
        t.app.press("Apply", kind="button")
        t.app.no_window("Background")
        wait("it is in the settings", lambda: t.app.settings().get("AddBackdrop") == wanted)


# Kept drawings

@check("drawings are not kept", "Drawings stay changeable after saving; on by default, can be turned off", settings={"KeepDrawingsChangeable": False})
def _(t):
    file = first_file(t, draw=lambda e: (keys("l"), e.draw(60, 60, 200, 60)))
    time.sleep(0.5)
    place = DATA / "drawings" / f"{hashlib.sha256(file.read_bytes()).hexdigest().upper()}.drawing"
    same("kept drawings", place.exists(), False)
    e = opened_file(t, file)
    true("the line is part of the picture", e.is_on("Arrow") and at(e.picture, 130, 60) == RED)
    e.close()
    own = t.app.wanted
    t.app.start(own | {"KeepDrawingsChangeable": True})
    t.app.wanted = own
    copy(flat())
    e = Editor(t, flat(), lambda: t.app.run("paste"))
    keys("l")
    e.draw(60, 60, 200, 60)
    keys("esc")
    e.save(count=2)
    same("with the setting they are", kinds(kept(e.file)["Drawings"]), ["line"])


@check("a picture on top after opening again", "Pictures that were put on top can still be moved after reopening", "Added pictures, emoji, text, steps and magnifiers always keep their proportions")
def _(t):
    e = opened(t)
    copy(flat(100, 60, BLUE))
    keys("ctrl+v")
    time.sleep(0.4)
    keys("esc")
    same("where", e.drawings()[0]["Rect"], [250, 170, 100, 60])
    e = opened_file(t, e.file)
    keys("v")
    e.draw(300, 200, 120, 80)
    keys("esc")
    moved = e.seen()
    e.pick(120, 80)
    e.draw(173, 113, 233, 113)
    keys("esc")
    same("moved", box(changed(moved, flat())), (70, 50, 170, 110))
    x, y, w, h = e.drawings()[0]["Rect"]
    true(f"larger, from the same corner: {x, y, w, h}", (x, y) == (70, 50) and w > 110)
    close("in proportion", w / h, 100 / 60, 0.05)
    same("nothing is left behind", at(e.result, 300, 200), GRAY)
    same("it is there now", at(e.result, 120, 80), BLUE)


@check("files that others changed", "Drawings are not found when another app changed the file", "Broken kept drawings are skipped; the finished picture still opens", errors=True)
def _(t):
    file = first_file(t, draw=lambda e: (keys("l"), e.draw(60, 60, 200, 60)))
    place = DATA / "drawings" / f"{hashlib.sha256(file.read_bytes()).hexdigest().upper()}.drawing"
    good = place.read_bytes()
    place.write_bytes(b"This is no drawing.")
    e = opened_file(t, file)
    true("it opens as a plain picture", e.is_on("Arrow"))
    e.close()
    place.write_bytes(good)
    with Image.open(file) as picture:
        picture.load()
    picture = picture.convert("RGB")
    picture.paste(GREEN, (400, 300, 450, 350))
    picture.save(file)
    e = opened_file(t, file)
    true("what the other app did is there, without drawings", e.is_on("Arrow"))
    keys("v")
    e.click(130, 60)
    keys("delete")
    true("the line can't be deleted", at(e.seen(), 130, 60) == RED and at(e.seen(), 425, 325) == GREEN)


@check("drawings from the capture screen", "Drawings made while capturing can be changed in the editor later")
def _(t):
    ready(t)
    t.app.capture()
    keys("l")
    drag(500, 600, 640, 600)
    keys("enter")
    drag(400, 500, 900, 850)
    picture = t.picture()
    same("the line", at(picture, 170, 100), RED)
    e = opened_file(t, t.file())
    e.pick(170, 100)
    keys("delete", "l")
    e.draw(60, 300, 200, 300)
    keys("esc")
    done = e.drawings()
    same("one line is left", [one["From"] for one in done], [[60, 300]])
    true("below the first one is the page", (pixels(e.result)[50:200] == pattern((400, 550, 900, 700))).all())


@check("a glass that looks outside", "A magnifier that looks outside the kept part becomes a fixed picture")
def _(t):
    ready(t)
    t.app.capture()
    keys("g")
    click(500, 600)
    keys("enter")
    # The glass is at 520, 620. What it looks at ends at 521, 621.
    drag(515, 610, 900, 850)
    done = kept(t.file())["Drawings"]
    same("kept as", kinds(done), ["image"])
    glass = pixels(t.picture())[30:110, 25:105]
    true("it is seen", (glass != pattern((540, 640, 620, 720))).any(axis=-1).mean() > 0.9)
