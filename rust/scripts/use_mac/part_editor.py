"""The editor from opening to saving and opening again, the preview after a capture with its buttons, and pinned pictures."""
import hashlib
import zipfile

from base import *

PAPER, SIZE = (240, 235, 120), (600, 400)
BUTTONS = {"ToastButtons": {"ShowCopy": True, "ShowDelete": True, "ShowEdit": True}}


def kept(file):
    """The drawings that can still be changed, as they lie beside the settings."""
    place = DATA / "drawings" / f"{hashlib.sha256(file.read_bytes()).hexdigest().upper()}.drawing"
    wait("the kept drawings", place.exists)
    time.sleep(0.1)
    with zipfile.ZipFile(place) as parts:
        return [one["$type"] for one in json.loads(parts.read("drawing.json").decode("utf-8-sig"))["Drawings"]]


class Editor:
    """The editor with a picture of one color. Places are pixels of the picture."""

    def __init__(self, t, file, *how):
        self.t, self.file = t, file
        t.app.run(*(how or ("open", str(file))))
        self.window = t.app.window(EDITOR)
        time.sleep(0.6)
        wait("the picture in the editor", self.free)

    def free(self):
        """The preview of what was saved before lies over the editor and has the same color, so it is closed."""
        close = self.t.app.find("Close preview")
        if close:
            close.click()
            time.sleep(0.4)
            return False
        return self.find()

    def find(self):
        """Its color is nowhere else in the window. The monitor may change it a little."""
        self.window = self.t.app.window(EDITOR)
        is_it = abs(pixels(screen(self.window.area)) - PAPER).max(axis=-1) < 45
        rows, columns = numpy.flatnonzero(is_it.sum(axis=1) > 100), numpy.flatnonzero(is_it.sum(axis=0) > 100)
        if not len(rows) or not len(columns):
            return False
        self.left, self.top = self.window.area[0] + int(columns[0]), self.window.area[1] + int(rows[0])
        self.zoom = (columns[-1] - columns[0] + 1) / SIZE[0]
        return abs((rows[-1] - rows[0] + 1) / SIZE[1] - self.zoom) < 0.03

    def at(self, x, y):
        return round(self.left + x * self.zoom), round(self.top + y * self.zoom)

    def draw(self, x, y, right, bottom, **how):
        drag(*self.at(x, y), *self.at(right, bottom), **how)
        time.sleep(0.12)

    def tool(self, name):
        self.t.app.tool(name)

    def save(self, press="cmd+s"):
        """Gives the file. A picture that is not in the history stays as it is, and becomes a new capture."""
        before = set(self.t.files())
        keys(press)
        self.t.app.no_window(EDITOR, 12)
        time.sleep(0.5)
        self.file = next(iter(set(self.t.files()) - before), self.file)
        return self.file


def paper(name="paper.png"):
    return made(name, SIZE, PAPER)


def drawn(file, left, top, right, bottom):
    """How many pixels there are not the paper any more."""
    return int((abs(pixels(opened(file).crop((left, top, right, bottom))) - PAPER).max(axis=-1) > 8).sum())


@check("draw, save, open again and change it", "Save writes over the capture it came from", "Drawings, background, next step number and first file come back on reopening")
def _(t):
    file = paper()
    e = Editor(t, file)
    e.tool("Rectangle")
    e.draw(100, 100, 260, 220)
    file = e.save()
    same("the size", opened(file).size, SIZE)
    true("the rectangle is in the file", drawn(file, 90, 90, 270, 230) > 300)
    same("nothing anywhere else", drawn(file, 300, 0, 600, 400), 0)
    same("kept", kept(file), ["rectshape"])
    e = Editor(t, file)
    # Its left edge.
    click(*e.at(100, 160))
    time.sleep(0.2)
    keys("delete")
    e.tool("Line")
    e.draw(350, 300, 520, 330)
    file = e.save()
    same("the rectangle is gone", drawn(file, 90, 90, 270, 230), 0)
    true("the line is there", drawn(file, 340, 290, 530, 340) > 200)
    same("kept then", kept(file), ["line"])


TOOLS = {
    "Arrow": "arrow", "Curved arrow": "curvedarrow", "Line": "line", "Rectangle": "rectshape", "Circle": "circleshape", "Draw": "drawstroke",
    "Highlight": "highlight", "Ruler": "ruler",
}


@check("every tool that draws with a drag", "A new arrow, line, shape, text or box stays picked, ready to change")
def _(t):
    file = paper()
    e = Editor(t, file)
    places = [(20 + n % 4 * 145, 30 + n // 4 * 190) for n in range(len(TOOLS))]
    for name, (x, y) in zip(TOOLS, places):
        e.tool(name)
        e.draw(x, y, x + 110, y + 120)
    file = e.save()
    same("kept", kept(file), list(TOOLS.values()))
    for name, (x, y) in zip(TOOLS, places):
        true(f"{name} is in the picture", drawn(file, x, y, x + 111, y + 121) > 150)
    e = Editor(t, file)
    e.tool("Arrow")
    e.draw(20, 370, 200, 388)
    keys("delete")
    file = e.save()
    same("the new arrow was picked, so it is deleted", kept(file), list(TOOLS.values()))


@check("black out for good, and blur", "Black out covers every pixel it touches, even partly", "Saving puts black out into the picture for good: it can't be moved or removed later")
def _(t):
    file = paper()
    e = Editor(t, file)
    e.tool("Arrow")
    e.draw(60, 60, 200, 60)
    e.tool("Black out")
    e.draw(300, 100, 420, 200)
    file = e.save()
    picture = opened(file)
    same("the box is one color", len(set(picture.convert("RGB").crop((304, 104, 416, 196)).getdata())), 1)
    true("another one than the paper", drawn(file, 304, 104, 416, 196) == 112 * 92)
    e = Editor(t, file)
    click(*e.at(360, 150))
    keys("delete")
    e.tool("Line")
    e.draw(60, 300, 200, 300)
    file = e.save()
    same("it is still there", drawn(file, 304, 104, 416, 196), 112 * 92)


@check("text, step numbers and an emoji", "Enter finishes the text; there is one line only", "Click stamps the emoji in the middle of the pointer, again and again")
def _(t):
    file = paper()
    e = Editor(t, file)
    e.tool("Text")
    click(*e.at(60, 80))
    time.sleep(0.3)
    write("Grüße 漢字")
    keys("enter")
    e.tool("Step number")
    click(*e.at(300, 80)), time.sleep(0.2)
    click(*e.at(400, 80)), time.sleep(0.2)
    e.tool("Emoji")
    time.sleep(0.4)
    # The first of the list, which opens in the middle, below the bar.
    button = t.app.part("Emoji")
    click(e.window.middle[0] - round(142 * scale()), button.area[3] + round(76 * scale()))
    time.sleep(0.3)
    click(*e.at(150, 300)), time.sleep(0.2)
    click(*e.at(350, 300)), time.sleep(0.2)
    file = e.save()
    same("kept", kept(file), ["text", "stepnumber", "stepnumber", "emoji", "emoji"])
    for name, area in {"the text": (50, 50, 280, 130), "the first number": (280, 60, 320, 100), "the second": (380, 60, 420, 100), "an emoji": (135, 285, 165, 315)}.items():
        true(f"{name} is in the picture", drawn(file, *area) > 150)


@check("undo and redo with the keys and the buttons", "A new change clears redo")
def _(t):
    file = paper()
    e = Editor(t, file)
    e.tool("Black out")
    for x in (60, 220, 380):
        e.draw(x, 100, x + 100, 200)
    keys("cmd+z", "cmd+z", "cmd+z", "cmd+shift+z")
    t.app.press("Redo")
    t.app.press("Undo")
    e.draw(380, 250, 480, 350)
    keys("cmd+shift+z")
    file = e.save()
    same("which are there", [drawn(file, x + 10, y + 10, x + 90, y + 90) > 0 for x, y in ((60, 100), (220, 100), (380, 100), (380, 250))], [True, False, False, True])


@check("save as new", "Save as new keeps the old file and makes a new one")
def _(t):
    t.app.capture()
    t.app.take()
    file = t.file()
    before = file.read_bytes()
    t.app.calm()
    t.app.run("open", str(file))
    window = t.app.window(EDITOR)
    time.sleep(0.6)
    t.app.tool("Black out")
    x, y = window.middle
    drag(x - 40, y - 60, x + 40, y)
    keys("cmd+shift+s")
    new = t.file(count=2)
    same("the old file", file.read_bytes(), before)
    same("the size of the new one", opened(new).size, (320, 180))
    true("it has the drawing", bool(changed(opened(new), FREE).sum() > 1000))


@check("copy from the editor", "Copy puts the finished picture on the clipboard and says \"Copied\"")
def _(t):
    e = Editor(t, paper())
    e.tool("Rectangle")
    e.draw(100, 100, 260, 220)
    keys("cmd+c")
    picture = wait("a copied picture", copied_picture)
    same("the size", picture.size, SIZE)
    true("with the drawing", bool((abs(pixels(picture) - PAPER).max(axis=-1) > 20).sum() > 300))
    t.app.message("Copied")


@check("Esc never closes the editor, and closing asks", "Esc backs out of what is open or picked, but never closes the editor", "Changes also count drawings, crop, turn and background", "Mac: Command+W closes the window")
def _(t):
    file = paper()
    before = file.read_bytes()
    e = Editor(t, file)
    e.tool("Rectangle")
    e.draw(100, 100, 260, 220)
    keys("esc", "esc", "esc")
    time.sleep(0.4)
    true("it is open", t.app.windows(EDITOR))
    keys("cmd+w")
    t.app.part("Discard", kind="AXButton")
    keys("esc")
    time.sleep(0.6)
    true("it is still open after no", t.app.windows(EDITOR))
    keys("cmd+w")
    t.app.press("Discard", kind="AXButton")
    t.app.no_window(EDITOR)
    same("the file", file.read_bytes(), before)
    Editor(t, file)
    keys("cmd+w")
    t.app.no_window(EDITOR)


@check("turning the picture", "Rotate right (Ctrl+R) (Capture/RegionOverlayForm.EditorImage", "Undo also takes back crop, turn, flip, resize, added pictures beside and backgrounds")
def _(t):
    file = paper()
    e = Editor(t, file)
    e.tool("Black out")
    e.draw(0, 0, 100, 60)
    keys("cmd+r")
    time.sleep(0.4)
    file = e.save()
    picture = opened(file).convert("RGB")
    same("the size", picture.size, (400, 600))
    corner = abs(pixels(picture.crop((345, 5, 395, 95))) - PAPER).max(axis=-1)
    true("what was at the left top is at the right top", bool((corner > 20).all()))
    file = paper("turned back.png")
    e = Editor(t, file)
    keys("cmd+r")
    time.sleep(0.3)
    keys("cmd+z")
    e.tool("Line")
    e.draw(60, 60, 200, 100)
    file = e.save()
    same("the size after undo", opened(file).size, SIZE)


@check("a picture is put on top", "Paste on top (Ctrl+V) (Capture/RegionOverlayForm.EditorImage", "On top: real size, but at most 60% of the picture, in the middle")
def _(t):
    file = paper()
    e = Editor(t, file)
    copy(Image.new("RGB", (120, 80), (20, 60, 200)))
    keys("cmd+v")
    time.sleep(0.6)
    file = e.save()
    same("kept", kept(file), ["image"])
    is_blue = abs(pixels(opened(file)) - (20, 60, 200)).max(axis=-1) < 12
    ys, xs = numpy.nonzero(is_blue)
    found = (int(xs.min()), int(ys.min()), int(xs.max()) + 1, int(ys.max()) + 1)
    true(f"in the middle in its real size: {found}", all(abs(a - b) <= 2 for a, b in zip(found, (240, 160, 360, 240))))


@check("a copied picture is edited and saved as a file", "A picture copied in another app can be opened in the editor")
def _(t):
    copy(Image.new("RGB", SIZE, PAPER))
    e = Editor(t, None, "paste")
    e.tool("Black out")
    e.draw(100, 100, 200, 200)
    file = e.save()
    true("the drawing is in the new file", drawn(t.file("png"), 110, 110, 190, 190) == 6400)


@check("a very large picture", "Large pictures are shown smaller but saved at full size", "Drawing works at any zoom, at the right place")
def _(t):
    file = made("large.png", (SIZE[0] * 10, SIZE[1] * 10), PAPER)
    e = Editor(t, file)
    e.tool("Black out")
    e.draw(150, 100, 300, 200)
    file = e.save()
    picture = opened(file)
    same("the size", picture.size, (6000, 4000))
    where = numpy.nonzero(abs(pixels(picture)[::4, ::4] - PAPER).max(axis=-1) > 20)
    found = [4 * int(value) for value in (where[1].min(), where[0].min(), where[1].max(), where[0].max())]
    true(f"at the right place: {found}", all(abs(a - b) < 60 for a, b in zip(found, (1500, 1000, 3000, 2000))))


@check("the file cannot be written", "When saving fails the window stays usable with all changes", errors=True)
def _(t):
    e = Editor(t, paper())
    e.tool("Line")
    e.draw(300, 300, 400, 300)
    file = e.save()
    before = file.read_bytes()
    e = Editor(t, file)
    e.tool("Black out")
    e.draw(100, 100, 200, 200)
    file.chmod(0o400), file.parent.chmod(0o500)
    try:
        keys("cmd+s")
        time.sleep(2)
        true("the editor is open", t.app.windows(EDITOR))
        same("the file", file.read_bytes(), before)
    finally:
        file.parent.chmod(0o700), file.chmod(0o600)
    file = e.save()
    same("it can be saved then", drawn(file, 110, 110, 190, 190), 6400)


# The preview

def shoot(t, count=1):
    t.app.capture()
    t.app.take()
    file = t.file(count=count)
    t.app.preview()
    move(500, 640)
    time.sleep(0.3)
    return file


def no_preview(t, seconds=5):
    wait("the preview is gone", lambda: not t.app.find("Toast preview image"), seconds)


@check("the preview does not disturb, and goes away", "Pointing at it pauses the clock", "Tray popups do not take the keyboard", settings={"ToastDurationSeconds": 2})
def _(t):
    shoot(t)
    same("the program with the keyboard", front(), t.page.process.pid)
    began = time.time()
    keys("j")
    wait("the page hears the keys", lambda: t.page.heard(began, "key"), 1.5)
    no_preview(t)
    t.app.capture()
    t.app.take()
    move(*t.app.preview().middle)
    stays("the preview while the mouse is on it", lambda: t.app.find("Toast preview image"), 4)
    move(500, 640)
    no_preview(t)


@check("the preview is where the setting says", "Preview position: Right, Left, Top Left, Top Right; default Right")
def _(t):
    w, h = monitor()
    for number, (is_left, is_top) in enumerate(((False, False), (True, False), (True, True), (False, True))):
        t.app.start({"ToastPosition": number})
        t.page.to_front()
        shoot(t, number + 1)
        x, y = t.app.preview().middle
        same(f"left and top with {number}", (x < w / 2, y < h / 2), (is_left, is_top))


@check("keep it open, and close it", "Keep open stops the clock; pressing it again starts the full time", "Close closes it, also when kept open", settings={"ToastDurationSeconds": 2})
def _(t):
    shoot(t)
    t.app.press("Keep open")
    move(500, 640)
    stays("the preview", lambda: t.app.find("Toast preview image"), 4)
    t.app.press("Close preview")
    no_preview(t, 3)
    shoot(t, 2)
    t.app.press("Keep open")
    t.app.press("Let it close")
    move(500, 640)
    no_preview(t)


@check("copy from the preview", "Copy copies the picture", settings=BUTTONS | {"AfterCapture": 2})
def _(t):
    shoot(t)
    same("not copied by itself", copied_picture(), None)
    t.app.press("Copy image")
    same("copied", place_of(wait("a copied picture", copied_picture)), FREE)


@check("edit and pin from the preview", "Edit opens the editor and closes the preview", "Pin on top keeps the capture as a window above others and closes the preview", settings=BUTTONS)
def _(t):
    shoot(t)
    t.app.press("Pin on top")
    no_preview(t)
    pin = wait("the pin", lambda: t.app.panel_of(320, 180))
    t.page.to_front()
    top = next(window for window in windows_of() if window.process in (t.app.process.pid, t.page.process.pid) and window.level not in (ICONS, MENUS))
    same("the top one of the pin and the page", top.handle, pin.handle)
    keys("esc")
    shoot(t, 2)
    t.app.press("Edit")
    t.app.window(EDITOR)
    no_preview(t)


@check("delete from the preview", "After Delete the preview closes, and a message says it was deleted", settings=BUTTONS)
def _(t):
    file = shoot(t)
    t.app.press("Delete file")
    wait("the file is gone", lambda: not file.exists())
    no_preview(t)
    t.app.message("Deleted")
    # Only the file is deleted. History forgets it when someone opens it.
    t.app.run("history")
    wait("it is out of the history", lambda: all(row["file_path"] != str(file) for row in t.app.history()))


@check("save from the preview", "Save asks where to save, and the preview stays open meanwhile", settings={"ToastDurationSeconds": 2})
def _(t):
    shoot(t)
    before = windows_of()
    t.app.press("Save preview")
    panel_for_files(t, before)
    keys("cmd+a")
    write("saved again")
    time.sleep(2.5)
    true("the preview waits", t.app.find("Toast preview image"))
    folder = WORK / "saved"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir()
    keys("cmd+shift+g")
    time.sleep(1)
    write(str(folder))
    time.sleep(0.5)
    keys("enter")
    time.sleep(1)
    keys("enter")
    file = wait("the saved file", lambda: next(folder.glob("saved again*"), None), 8)
    time.sleep(0.4)
    same("where", place_of(opened(file)), FREE)


@check("more buttons of the preview", "Copy file path copies it and shows \"Path copied\"", "Save as PDF puts a PDF next to the picture without asking",
       settings={"ToastButtons": {"ShowAiRedirect": False, "ShowShare": False, "ShowFloat": False, "Extra": {"Pdf": 1, "CopyPath": 4}}})
def _(t):
    file = shoot(t)
    t.app.press("Copy file path")
    wait("the path is copied", lambda: copied_text() == str(file))
    t.app.message("Path copied")
    t.app.calm()
    file = shoot(t, 2)
    t.app.press("Save as PDF")
    pdf = t.file("pdf")
    same("beside the picture", (pdf.parent, pdf.stem), (file.parent, file.stem))
    same("how it begins", pdf.read_bytes()[:5], b"%PDF-")


@check("the keys and the mouse on a pin", "Drag a pin to move it", "Mac: Command does what Ctrl does elsewhere", "Esc closes it (UI/PinnedCaptureWindow.cs", "Ctrl+C copies it", "+ and − resize it", "Arrow keys move it 1, with Shift 10")
def _(t):
    t.app.run("pin", str(made("pin.png", (400, 240), (30, 160, 90))))
    find = lambda: max(t.app.panels(), key=lambda window: window.size[0])
    wait("the pin", lambda: t.app.panel_of(400, 240))
    x, y = find().middle
    click(x, y)
    time.sleep(0.3)
    left, top, right, _ = find().area
    keys("left", "left", "up")
    same("after the arrows", find().area[:2], (round(left - 2 * scale()), round(top - scale())))
    keys("shift+left")
    same("with Shift", find().area[0], round(left - 12 * scale()))
    keys("cmd+c")
    same("copied", wait("a copied picture", copied_picture).size, (400, 240))
    before = find().area
    drag(*find().middle, 400, 400)
    time.sleep(0.3)
    true(f"it moved from {before} to {find().area}", abs(find().middle[0] - 400) < 12 and abs(find().middle[1] - 400) < 12)
    keys("+", "+")
    time.sleep(0.3)
    true("it is larger", find().size[0] > right - left)
    keys("esc")
    wait("it is closed", lambda: not t.app.panels())
