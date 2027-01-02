"""What no other check had seen: contrast themes on the capture screen and in the editor, the icon while recording, codes that are hard
to read, a full disk, folders without a Recycle Bin, an SFTP server, a busy computer, and quitting twice."""
import contextlib
import hashlib
import os
import shutil
import socket
import subprocess
import tempfile
import threading

import win32ui

from base import *

# The tools of the other files, without their checks. They are forgotten again, so their own part still brings its checks.
BEFORE, THERE = len(CHECKS), set(sys.modules)
import part_editor2 as editor  # noqa: E402
import part_history as past  # noqa: E402
import part_more_editor as words  # noqa: E402
import part_more_last as last  # noqa: E402
import part_more_uploads as web  # noqa: E402
import part_overlay as finding  # noqa: E402
import part_preview as shown  # noqa: E402
import part_reading as reading  # noqa: E402
import part_recording as films  # noqa: E402
import part_settings as page  # noqa: E402
import part_settings2 as page2  # noqa: E402
import part_uploads as uploads  # noqa: E402
del CHECKS[BEFORE:]
for _name in set(sys.modules) - THERE:
    if _name.startswith("part_"):
        del sys.modules[_name]

seen, mine, Pane, begin = shown.seen, page.mine, page.Pane, page.begin
PLAIN, CLOCK, EDITING = films.PLAIN, films.CLOCK, films.EDITING


def is_color(picture, color, by):
    """Which pixels have this color."""
    return abs(numpy.asarray(picture).astype(int) - color).max(axis=-1) <= by


def most_of(picture):
    """The color that most of it has, and how much of it."""
    colors, counts = numpy.unique(picture.reshape(-1, 3), axis=0, return_counts=True)
    n = int(counts.argmax())
    return tuple(int(part) for part in colors[n]), counts[n] / counts.sum()


def fast_frames(area, seconds):
    """The same place again and again, with windows that are partly see-through: when, and the picture."""
    left, top, right, bottom = (int(n) for n in area)
    size = right - left, bottom - top
    whole = win32gui.GetDC(0)
    source = win32ui.CreateDCFromHandle(whole)
    to, picture = source.CreateCompatibleDC(), win32ui.CreateBitmap()
    picture.CreateCompatibleBitmap(source, *size)
    to.SelectObject(picture)
    found, began = [], time.perf_counter()
    try:
        while (at := time.perf_counter() - began) < seconds:
            # 0x40000000: also those windows.
            to.BitBlt((0, 0), size, source, (left, top), win32con.SRCCOPY | 0x40000000)
            found.append((at, picture.GetBitmapBits(True)))
            time.sleep(0.004)
    finally:
        to.DeleteDC(), source.DeleteDC(), win32gui.ReleaseDC(0, whole), win32gui.DeleteObject(picture.GetHandle())
    return [(at, numpy.frombuffer(bits, numpy.uint8).reshape(size[1], size[0], 4)[:, :, 2::-1]) for at, bits in found]


# The icon by the clock

@check("the icon while recording", "While recording, a red dot with a white edge is on the icon", settings=PLAIN)
def _(t):
    look = lambda: pixels(screen(t.app.tray_place()))
    # It gets darker with everything around the recorded part.
    red = lambda picture: (picture[..., 0] > 90) & (picture[..., 0].astype(int) - picture[..., 1:].max(axis=-1) > 45)
    move(900, 700)
    same("red pixels before", int(red(look()).sum()), 0)
    films.record(t)
    end = time.time() + 5
    while time.time() < end:
        picture = look()
        if red(picture).sum() >= 6:
            break
        time.sleep(0.1)
    dot = red(picture)
    true(f"a red dot on the icon: {int(dot.sum())} pixels", dot.sum() >= 6)
    ys, xs = numpy.nonzero(dot)
    h, w = dot.shape
    true(f"at the bottom right of it: {xs.mean():.1f}, {ys.mean():.1f} of {w} x {h}", xs.mean() > w / 2 and ys.mean() > h / 2)
    # Two pixels around the red. The edge is soft on both sides, so its brightest pixels count.
    near = numpy.zeros_like(dot)
    for y, x in zip(ys, xs):
        near[max(0, y - 2):y + 3, max(0, x - 2):x + 3] = True
    white = int((picture[near & ~dot].min(axis=-1) > 95).sum())
    true(f"with a white edge: {white} light pixels around it", white >= 5)
    films.stop(t)
    wait("the dot is gone", lambda: red(look()).sum() == 0, 20)
    films.saved(t)


# The bar with the tools, and contrast themes

def bar_now(t):
    """Opens the capture screen. The bar with some of what is around it, and where the bar is in that picture."""
    t.page.to_front()
    t.app.capture()
    parts = [part for part in t.app.parts("OddSnap") if part.is_shown and part.kind == "button"]
    chosen = next(part for part in parts if part.has("on"))
    row = [part for part in parts if abs(part.middle[1] - chosen.middle[1]) <= 3]
    area = min(part.left for part in row), min(part.top for part in row), max(part.right for part in row), max(part.bottom for part in row)
    move(area[0] - 200, area[3] + 400)
    time.sleep(0.5)
    picture = pixels(screen((area[0] - 40, area[1], area[2] + 40, area[3])))
    keys("esc")
    t.app.no_overlay()
    return picture


def outside(picture, surface):
    """What is right beside the bar on its left, in the middle: from its last pixel outwards."""
    line = picture[picture.shape[0] // 2]
    x = 40
    while x > 3 and abs(line[x] - surface).max() <= 6:
        x -= 1
    return [tuple(int(n) for n in line[x - n]) for n in range(3)]


@mine("the bar in light and dark", "Light or dark like Windows, with the exact Windows accent (App/App.Look.Windows.cs:13")
def _(t):
    was = page2.is_light_now()
    try:
        for light, surface, wanted in ((0, (44, 44, 44), last.GREENS[1]), (1, (243, 243, 243), last.GREENS[4])):
            page2.set_light(light)
            with last.accent(*last.GREENS):
                begin(t)
                picture = bar_now(t)
            color, share = most_of(picture[:, 40:-40])
            same(f"the bar with light {light}, {share:.0%} of it", color, surface)
            count = int(is_color(picture, wanted, 1).sum())
            true(f"exactly {wanted} behind the chosen tool: {count} pixels", count > 100)
    finally:
        page2.set_light(was)


@mine("the bar in a contrast theme", "One flat color, with an outline only in contrast themes", "Contrast themes replace its colors (App/App.Look.Windows.cs:68")
def _(t):
    begin(t)
    picture = bar_now(t)
    middle = picture.shape[0] // 2
    halves = most_of(picture[:middle, 40:-40])[0], most_of(picture[middle:, 40:-40])[0]
    same("one color above and below", *halves)
    edge = outside(picture, halves[0])
    true(f"nothing around it but the page: {edge}", max(abs(a - b) for a, b in zip(edge[0], edge[2])) <= 40)
    try:
        page2.set_contrast(True)
        wait("the theme is on", lambda: user32.GetSysColor(5) != 0xFFFFFF, 20)
        time.sleep(3)
        begin(t)
        color_of = lambda number: tuple(user32.GetSysColor(number) >> by & 255 for by in (0, 8, 16))
        window, ink, chosen = color_of(5), color_of(8), color_of(13)
        picture = bar_now(t)
        color, share = most_of(picture[:, 40:-40])
        true(f"{share:.0%} of the bar is {color}, not the color {window} of windows", is_color([color], window, 2)[0])
        true(f"the chosen tool has the color {chosen} of the theme", is_color(picture, chosen, 2).sum() > 100)
        edge = outside(picture, window)
        true(f"a line in the color {ink} of the text around it: {edge}", is_color([edge[0]], ink, 60)[0])
        # The dot with the color for drawing is not of the theme.
        strange = last.strangers(picture[2:-2, 44:-44], last.of_theme())
        true(f"{strange:.3f} of it has other colors", strange < 0.03)
    finally:
        page2.set_contrast(False)
        time.sleep(3)


@editor.check("the picture in a contrast theme", "In a high contrast theme the picture has an outline")
def _(t):
    def beside():
        """Three pixels to the left of the picture and the first one of it."""
        e = editor.opened(t)
        move(*e.at(300, 200))
        time.sleep(0.3)
        y = e.top + 200
        found = pixels(screen((e.left - 3, y, e.left + 1, y + 1)))[0]
        e.close()
        return found

    usual = beside()
    true(f"no line in a usual theme: {usual.tolist()}", abs(usual[2] - usual[1]).max() <= 3)
    try:
        page2.set_contrast(True)
        wait("the theme is on", lambda: user32.GetSysColor(5) != 0xFFFFFF, 20)
        time.sleep(3)
        t.app.restart()
        found = beside()
        true(f"a black or white line of one pixel: {found.tolist()}", (found[2].min() >= 245 or found[2].max() <= 10) and abs(found[2] - found[1]).max() > 60)
    finally:
        page2.set_contrast(False)
        time.sleep(3)
        t.app.wanted = None


# What is captured

@check("a maximized window", "Maximized windows keep square corners", settings=finding.PLAIN)
def _(t):
    # The same window when it is not maximized, to know that Windows would give it round ones.
    with finding.Windows({"radius": finding.ROUND}):
        same("the corners of a round window", finding.corners(finding.see_through(finding.clicked(t, 800, 450))), (0, 0, 0, 0))
        finding.no_trouble(t)
    with finding.Windows({"style": "normal", "show": win32con.SW_SHOWMAXIMIZED, "color": (200, 60, 20)}) as opened:
        true("it is maximized", user32.IsZoomed(opened.handles[0]))
        before = len(t.files())
        t.app.capture()
        finding.point_at(800, 450)
        click(800, 450)
        t.app.no_overlay()
        picture = t.picture(count=before + 1)
    left, top, right, bottom = work_area()
    true(f"all of it: {picture.size}", abs(picture.width - (right - left)) <= 2 and abs(picture.height - (bottom - top)) <= 2)
    same("the least of its alpha", int(finding.see_through(picture).min()), 255)
    t.page.to_front()


@check("the shortcut that only copies", "\"Copy without saving\" shortcut only copies: no file, history or upload", settings=uploads.AUTO | {"ToolHotkeys": {"_copyOnly": [7, 0x39]}})
def _(t):
    server = uploads.web()
    server.answer = uploads.link(server)
    uploads.to_custom(t, server)
    # This one does upload, or nothing would be proven below.
    uploads.link_of(t, uploads.take(t))
    files, rows, asked = len(t.files()), len(t.app.history()), len(server.asked)
    t.app.calm()
    copy()
    keys("ctrl+alt+shift+9")
    wait("the capture screen", t.app.overlay)
    time.sleep(0.3)
    drag(*shown.FREE)
    t.app.no_overlay()
    same("what is copied", place_of(wait("a copied picture", copied_picture)), shown.FREE)
    time.sleep(3)
    same("new files, rows of history and uploads", (len(t.files()) - files, len(t.app.history()) - rows, len(server.asked) - asked), (0, 0, 0))


# Codes

def hard_code(name, cover, make, text):
    @check(f"a code that is {name}", cover, settings=reading.READ)
    def _(t):
        same("what is copied", reading.scan(t, make()), text)


_ITF = next(one for one in reading.CODES if one[0] == "ITF")
hard_code("turned a quarter", "Tries again turned a quarter", lambda: reading.code_picture(*_ITF[3:]).rotate(90, expand=True), _ITF[2])
# So little between the two that only the half between black and white tells them apart.
hard_code("nearly without contrast", "Tries again in pure black and white", lambda: reading.code_picture(*reading.QR, dark=(138, 138, 138), light=(156, 156, 156)), reading.QR_TEXT)
hard_code("very small", "Tries again at double size", lambda: reading.code_picture(*reading.QR, size=1), reading.QR_TEXT)


# Previews and messages

class Still:
    """Windows has its animation effects off."""

    def __enter__(self):
        self.before = wintypes.BOOL()
        user32.SystemParametersInfoW(0x1042, 0, ctypes.byref(self.before), 0)
        user32.SystemParametersInfoW(0x1043, 0, None, 2)

    def __exit__(self, *_):
        user32.SystemParametersInfoW(0x1043, 0, ctypes.c_void_p(self.before.value), 2)


@seen("a preview fades in, and not without animation effects", "It fades in: 140 ms, or 100 ms when only its text is swapped", "All movement is off when Windows has animation effects off")
def _(t):
    def come():
        """How long it was partly there, and in how many pictures of the screen."""
        shown.again(t, DisableAnimations=False)
        window = shown.shoot(t)
        x, y = window.middle
        area = x - 40, y - 20, x + 40, y + 20
        time.sleep(0.7)
        whole = pixels(shown.shot(area))
        shown.press(t, "Close preview")
        shown.gone(window)
        shown.away()
        behind = pixels(shown.shot(area))
        true("the preview looks different from what is behind it", abs(whole - behind).max(axis=-1).mean() > 20)
        # Without the capture screen, so only the preview changes that place.
        later = threading.Timer(0.2, lambda: t.app.run("last"))
        later.start()
        found = fast_frames(area, 3)
        later.join()
        strength = [(at, float(((picture.astype(int) - behind) * (whole - behind)).sum() / ((whole - behind) ** 2).sum())) for at, picture in found]
        true(f"it was not there at first and then it was: {strength[0][1]:.2f}, {strength[-1][1]:.2f}", strength[0][1] < 0.05 and strength[-1][1] > 0.95)
        partly = [at for at, share in strength if 0.06 < share < 0.94]
        print("     ", f"{len(partly)} of {len(found)} pictures show it partly")
        return len(partly), partly[-1] - partly[0] if partly else 0

    with shown.Motion():
        # A machine that is busy can miss most of 140 ms.
        for _ in range(3):
            count, seconds = come()
            if count >= 2:
                break
        true(f"it fades in: partly there in {count} pictures, for {seconds:.2f} seconds", count >= 2 and 0.03 < seconds < 0.35)
    with Still():
        count, seconds = come()
        true(f"it is there at once: partly there in {count} pictures, for {seconds:.2f} seconds", count <= 1)


@seen("each corner has its own previews", "Each screen and corner has its own stack")
def _(t):
    left, top, right, bottom = work_area()
    first = shown.shoot(t)
    shown.press(t, "Keep open")
    shown.away()
    home = shown.place_now(first)
    # The same corner: it goes above the other one.
    second = shown.shoot(t)
    time.sleep(0.5)
    places = shown.place_now(first), shown.place_now(second)
    true(f"two in one corner are not over each other: {places}", places[0][3] <= places[1][1] or places[1][3] <= places[0][1])
    pane = Pane(t, "Previews", large=False)
    pane.choose("Preview position", "ToastPosition", [("Left", 1, 1)])
    past.close_settings(t)
    t.page.to_front()
    other = shown.shoot(t)
    time.sleep(0.5)
    w, h = other.size
    same("the new one is in the corner alone", shown.place_now(other)[:2], (left + 8, bottom - 8 - h))
    same("the kept one is at home", shown.place_now(first), home)


@check("the text of a message changes", "A text message changes the text of the one that is open instead of opening a new one, if both have the same kind", settings=reading.READ)
def _(t):
    # Large and without anything like a code: noise is one by chance now and then.
    ys, xs = numpy.mgrid[0:840, 0:1320]
    dots = numpy.stack([127 + 120 * numpy.sin(xs / 37 + ys / a) for a in (29, 41, 53)], axis=-1).astype(numpy.uint8)
    with reading.Shown(t, Image.fromarray(dots), (200, 100)) as over:
        reading.take(t, "scan", over.place)
        same("the first text", t.app.message("Scan"), "Reading code...")
        first = shown.cards(t)
        same("messages", len(first), 1)
        said = wait("another text", lambda: next((one for one in t.app.messages() if one != ("Scan", "Reading code...")), None), 45)
    if said != ("Scan", "No QR/barcode found"):
        raise Fail(f"the noise was a code by chance: {said}")
    same("the window of the second text", [window.handle for window in shown.cards(t)], [first[0].handle])


@check("the small picture of a message", "A message can have a small picture beside the text: 44 x 44, or 72 to 112 x 40 for wide ones", settings=reading.READ)
def _(t):
    def size():
        part = t.app.part("Inline toast preview", window="OddSnap", kind="image")
        return part.right - part.left, part.bottom - part.top

    reading.scan(t, reading.code_picture(*reading.QR))
    t.app.message("QR Code copied")
    same("of a square code", size(), (44, 44))
    t.app.calm()
    reading.scan(t, reading.code_picture(*_ITF[3:]))
    t.app.message("Barcode copied")
    w, h = size()
    true(f"of a wide one: {w} x {h}", h == 40 and 72 <= w <= 112)


def card_of(t, title):
    """The parts of the message with this title, the message itself first."""
    t.app.message(title, 12)
    cards = []
    for part in t.app.parts("OddSnap"):
        if part.kind == "tool bar":
            cards.append([part])
        elif cards:
            cards[-1].append(part)
    move(300, 900)
    time.sleep(0.6)
    return next(card for card in cards if any(part.name == title for part in card))


@mine("the icons of errors and warnings", "Errors and warnings have their own icon", "A shortcut that another app uses gives a \"Hotkey conflict\" message with a button to the shortcut settings", errors=True)
def _(t):
    was = page2.is_light_now()

    def sign(card):
        left, top = card[0].left + 16, card[0].top + 14
        return pixels(screen((left, top, left + 16, top + 16)))

    try:
        for light, red in ((0, (255, 153, 164)), (1, (196, 43, 28))):
            page2.set_light(light)
            begin(t, {"SaveDirectory": "Q:\\nowhere", "ToastDurationSeconds": 10})
            count = int(is_color(sign(last.failed_message(t)), red, 12).sum())
            true(f"a round red sign on an error with light {light}: {count} pixels", count > 80)
            t.app.quit()
            try:
                true("this takes Alt+Shift+S", user32.RegisterHotKey(None, 1, 5, 0x53))
                t.app.launch()
                card = card_of(t, "Hotkey conflict")
            finally:
                user32.UnregisterHotKey(None, 1)
            # Thin lines with soft edges, so hardly a pixel has exactly that color.
            found = sign(card).astype(int)
            count = int(((found[..., 0] - found[..., 2] > 60) & (found[..., 1] - found[..., 2] > 25)).sum())
            true(f"a yellow sign on a warning with light {light}: {count} pixels", count > 15)
            names = [part.name for part in card]
            true(f"it names the shortcut and has the button: {names}", "Open Keyboard Shortcuts" in names and any("Alt+Shift+S" in name for name in names))
    finally:
        page2.set_light(was)
        t.app.stop()


LONG = "\\".join(f"a folder with a long name {n}" for n in range(1, 13))


@mine("a message with a long text", "A title shows 2 lines and a text 5 lines, then dots; the whole text is in the tooltip", errors=True)
def _(t):
    begin(t, {"SaveDirectory": f"Q:\\{LONG}", "ToastDurationSeconds": 10})
    card = last.failed_message(t)
    body = next(part for part in card if part.kind == "text" and "OddSnap could not save" in part.name)
    true(f"all of it is in the name: {body.name!r}", LONG in body.name)
    same("its height, 20 for each line", body.bottom - body.top, 100)
    picture = pixels(screen(body.area))
    back = most_of(picture)[0]
    inked = [bool((abs(picture[y:y + 20] - back).max(axis=-1) > 60).sum() > 15) for y in range(0, 100, 20)]
    same("lines with letters", inked, [True] * 5)
    before = {window.handle for window in t.app.windows()}
    move(*body.middle)
    move(body.middle[0] + 2, body.middle[1])
    tip = wait("the tip with all of the text", lambda: next((window for window in t.app.windows() if window.handle not in before), None), 4)
    true(f"it has room for more than five lines: {tip.size}", tip.size[0] * tip.size[1] > 1.2 * (body.right - body.left) * 100)


KEYED = {"ShowCopy": True, "ShowDelete": True, "ShowEdit": True, "ShowShare": False, "ShowAiRedirect": False}


def by_key(key):
    @seen(f"every button of a preview with {key}", "Every button works with Enter and Space", settings={"AfterCapture": 2}, buttons=KEYED)
    def _(t):
        def act(name):
            """On a new preview, or on the one that is open."""
            window = shown.cards(t)[0] if name == "Let it close" else shown.shoot(t)
            shown.away()
            finding.bring(window.handle)
            for _ in range(12):
                now = next((part.name for part in t.app.parts("OddSnap") if part.has("keyboard")), None)
                if now == name:
                    break
                keys("tab")
            same("the button with the keyboard", now, name)
            keys(key)
            return window

        act("Keep open")
        t.app.part("Let it close", window="OddSnap")
        window = act("Let it close")
        t.app.part("Keep open", window="OddSnap")
        copy()
        act("Copy image")
        same("copied", place_of(wait("a copied picture", copied_picture)), shown.FREE)
        shown.gone(act("Close preview"))
        act("Pin on top")
        t.app.window(shown.PINNED)
        count = len(t.files())
        act("Delete file")
        wait("its file is gone", lambda: len(t.files()) == count)
        act("Edit")
        t.app.window(shown.EDITOR, 10)
        t.page.to_front()
        act("Save preview")
        shown.dialog()
        keys("esc")


by_key("enter")
by_key("space")


@check("a click on a message with a page", "A click opens the linked page instead, if the message has one", "If the page can't be opened, the folder opens instead", settings=uploads.QUIET, errors=True)
def _(t):
    folder = lambda: [window for path, _, window in shown.shell_folders()]
    with web.World(t, sites=web.SITES) as world:
        web.ai(t, web.CLAUDE)
        file = web.for_ai(t)
        world.visited("claude.ai", "/new")
        uploads.says(t, "AI Redirect Ready")
        shown.warm_explorer(t)
        times = lambda: len([one for one in world.asked if (one.host, one.path) == ("claude.ai", "/new")])
        time.sleep(2)
        before, open_folders = times(), len(folder())
        click(*t.app.part("Toast preview image", window="OddSnap").middle)
        wait("the page is opened once more", lambda: times() > before, 25)
        same("windows of Explorer", len(folder()), open_folders)
        try:
            with web.NoBrowser():
                click(*t.app.part("Toast preview image", window="OddSnap").middle)
                shown.shown_in_folder(t, file)
        finally:
            for window in folder():
                window.Quit()


@seen("dragging a very large picture at once", "Pictures over 4 megapixels prepare that file in the background and may ask to try again in a moment", settings={"AfterCapture": 2, "SaveToFile": False, "SaveHistory": False, "AutoPinPreviews": True}, errors=True)
def _(t):
    big = shown.noise(6000, 4000)
    copy(big)
    t.app.run("paste")
    finding.bring(t.app.window(shown.EDITOR, 30).handle)
    time.sleep(0.5)
    copy()
    keys("ctrl+s")
    t.app.no_window(shown.EDITOR, 40)
    window = shown.of_picture(t)
    folder = Path(tempfile.gettempdir())
    # It has never been pointed at, so nothing was made ready yet.
    with shown.DropWindow() as drop:
        drag(*window.middle, *drop.middle, steps=8)
        time.sleep(0.5)
        if not drop.dropped:
            why = t.app.message("Drag failed")
            same("what it says", why, "Preparing the preview file. Try dragging again in a moment.")
            true("the preview is still there", shown.is_there(window))
            shown.away()

            def is_ready():
                files = list(folder.glob("oddsnap_toast_drag_*.png"))
                try:
                    with Image.open(max(files, key=os.path.getmtime)) as picture:
                        return picture.size == big.size and not time.sleep(2)
                except (OSError, ValueError):
                    return False

            wait("the file is made meanwhile", is_ready, 20)
            shown.drag_to(drop, *window.middle)
            mouse_up()
        else:
            print("      the file was ready at once")
        wait("the drop", lambda: drop.dropped, 10)
        with Image.open(io.BytesIO(drop.contents[0])) as picture:
            same("the size of what was dropped", picture.size, big.size)


# History and the recent captures

@check("dragging what is there and what is gone", "Files can be dragged out of history cards and the recent list after 5 px", "Dragging a file that is gone shows a message", "A failed drag shows an error message", fresh=True, errors=True,
       settings={"AutoIndexImages": False})
def _(t):
    one, other = past.shot("one.png", 60, folder=past.OUTSIDE), past.shot("other.png", 120, folder=past.OUTSIDE)
    past.begin(t, one, other)
    # The window for dropping is at the right of it.
    past.open_page(t, size=(900, 940))
    with shown.DropWindow() as drop:
        shown.drag_to(drop, *past.card(t, "one.png").middle)
        mouse_up()
        wait("the drop from a card", lambda: drop.dropped == 1)
        same("the file", [Path(name).name for name in drop.files], ["one.png"])
        true("it stays", Path(one.path).exists())
        x, y = past.card(t, "other.png").middle
        Path(other.path).unlink()
        drag(x, y, x + 50, y + 30)
        same("what it says about one that is gone", t.app.message("Drag failed"), "The saved file is no longer on disk.")
        past.close_settings(t)
        t.app.calm()
        t.app.run("recent")
        rows = shown.Recent(t)
        shown.drag_to(drop, *rows.row(0))
        mouse_up()
        wait("the drop from the recent list", lambda: drop.dropped == 2)
        same("the file", [Path(name).name for name in drop.files], ["one.png"])
        Path(one.path).unlink()
        before = rows.status
        x, y = rows.row(0)
        drag(x, y, x + 50, y + 20)
        time.sleep(0.5)
        true("the line at the bottom says something else for one that is gone", differs(before, rows.status) > 0.01)
        same("drops", drop.dropped, 2)


@check("a list of recent captures that cannot be read", "If the list can't be loaded it says so", settings=words.READS, errors=True)
def _(t):
    wanted, base = t.app.wanted, HISTORY / "history.db"
    t.app.stop()
    aside = WORK / "history aside"
    shutil.rmtree(aside, ignore_errors=True)
    if HISTORY.exists():
        HISTORY.rename(aside)
    try:
        # A folder is no database, whoever asks.
        base.mkdir(parents=True)
        t.app.start(wanted)
        t.app.run("recent")
        rows = shown.Recent(t)
        time.sleep(1.5)
        picture = rows.status
    finally:
        t.app.stop()
        shutil.rmtree(HISTORY, ignore_errors=True)
        if aside.exists():
            aside.rename(HISTORY)
    t.app.start(wanted)
    text = words.says(t, picture)
    true(f"the line at the bottom: {text!r}", "could not load" in text.lower())


# The settings

@mine("the button to maximize", "Hovering the maximize button shows the Windows snap layouts")
def _(t):
    begin(t)
    pane = Pane(t, large=False)
    # Where Windows has its three buttons, counted from the window.
    place = wintypes.RECT()
    same("asking for the buttons", ctypes.windll.dwmapi.DwmGetWindowAttribute(wintypes.HWND(pane.handle), 5, ctypes.byref(place), ctypes.sizeof(place)), 0)
    left, top, _, _ = win32gui.GetWindowRect(pane.handle)
    x, y = left + (place.left + place.right) // 2, top + (place.top + place.bottom) // 2
    # Windows shows its layouts over what answers this.
    answers = {at: win32gui.SendMessage(pane.handle, win32con.WM_NCHITTEST, 0, win32api.MAKELONG(at, y)) for at in range(left + place.left, left + place.right, 6)}
    true(f"a part of the buttons is the one to maximize: {answers}", win32con.HTMAXBUTTON in answers.values())


@mine("no white flash", "Window stays hidden until its picture is drawn, so there is no white flash")
def _(t):
    was = page2.is_light_now()
    try:
        page2.set_light(0)
        begin(t)
        left, top, right, bottom = Pane(t, large=False).area
        area = (left + right) // 2 - 100, (top + bottom) // 2 - 60, (left + right) // 2 + 100, (top + bottom) // 2 + 60
        # The first window after a start is the slowest one.
        begin(t)
        t.page.to_front()
        later = threading.Timer(0.2, lambda: t.app.run("settings"))
        later.start()
        found = fast_frames(area, 5)
        later.join()
        page.the_window(t)
        true(f"the window is there and dark: {numpy.median(found[-1][1]):.0f}", numpy.median(found[-1][1]) < 70)
        white = [round(at, 2) for at, picture in found if (picture.min(axis=-1) > 225).mean() > 0.8]
        same(f"when it was white, in {len(found)} pictures", white, [])
    finally:
        page2.set_light(was)


@mine("one export at a time", "Export and Import buttons are off while one is running")
def _(t):
    begin(t)
    pane = Pane(t, "General", large=False)
    asks = lambda: [window for window in t.app.windows() if window.kind == "#32770"]
    for name in ("Export settings", "Import settings"):
        part = pane.see(name, page.BUTTON)
        part.click()
        wait("a window to choose a file", asks)
        time.sleep(0.8)
        true(f"the settings take no click during {name}", not user32.IsWindowEnabled(pane.handle))
        same("windows to choose a file", len(asks()), 1)
        keys("esc")
        wait("it is gone", lambda: not asks())
        wait("the settings take clicks again", lambda: user32.IsWindowEnabled(pane.handle))


@mine("choosing the look of every screenshot", "Choose look tries the look on your newest screenshot", "Cancelling Choose look changes nothing")
def _(t):
    newest, older = (200, 40, 170), (30, 160, 90)
    past.begin(t, past.shot("new.png", 60, color=newest), past.shot("old.png", 600, color=older), more={"AddBackdrop": True, "Backdrop": editor.LOOK, "AutoIndexImages": False})
    pane = Pane(t, "Capture", large=False)
    look = lambda: t.app.settings()["Backdrop"]["Background"]

    def choose(tile, answer):
        pane.see("Choose look", page.BUTTON).click()
        window = t.app.window("Background", 10)
        time.sleep(0.8)
        picture = pixels(screen(window.area))
        t.app.press(tile, kind="button")
        t.app.press(answer, kind="button")
        t.app.no_window("Background")
        time.sleep(0.6)
        return picture

    picture = choose("Blue", "Cancel")
    count = [int(is_color(picture, color, 6).sum()) for color in (newest, older)]
    true(f"the newest one is in it and not the older one: {count} pixels", count[0] > 20000 and count[1] < 500)
    same("after Cancel", look(), "gray")
    choose("Blue", "Save")
    wait(f"it is kept, not {look()}", lambda: look() == "blue")


# The editor

@editor.check("saving a huge picture", "The window waits while saving")
def _(t):
    editor.ready(t)
    copy(shown.noise(6000, 4000))
    t.app.run("paste")
    window = t.app.window("Edit picture", 30)
    editor.to_front(window.handle)
    time.sleep(0.5)
    began = time.time()
    keys("ctrl+s", "ctrl+s", "l", pause=0.02)
    # When it goes, the file has its name already.
    while win32gui.IsWindow(window.handle) and win32gui.IsWindowVisible(window.handle):
        true("it closes", time.time() - began < 40)
        time.sleep(0.01)
    seconds, files = time.time() - began, t.files("png")
    print("     ", f"it was there for {seconds:.1f} seconds")
    same("files at the moment that it closed", len(files), 1)
    with Image.open(files[0]) as picture:
        same("its size", picture.size, (6000, 4000))
    time.sleep(2)
    same("files after a second Ctrl+S", len(t.files("png")), 1)


# Recording

@check("the small bar while the seconds count", "Its width does not jump with every number", "Elapsed time updates every 0.2 seconds", settings=PLAIN)
def _(t):
    films.record(t)
    move(900, 850)
    time.sleep(0.4)
    left, top, right, bottom = films.bar(t.app).area
    end = t.app.part("Stop").left - 2
    wide, changes, before, began = set(), [], None, time.perf_counter()
    while (at := time.perf_counter() - began) < 5.4:
        now = films.bar(t.app)
        wide.add((now.area[0], now.size[0]))
        picture = pixels(screen((left + 6, top + 5, end, bottom - 5)))
        if before is not None and (abs(picture - before).max(axis=-1) > 60).sum() > 4:
            changes.append(round(at, 2))
        before = picture
        time.sleep(0.02)
    films.stop(t)
    films.saved(t)
    same("places and widths", len(wide), 1)
    steps = [round(b - a, 2) for a, b in zip(changes, changes[1:])]
    true(f"another number every second, at most 0.2 late: {changes}", 5 <= len(changes) <= 6 and all(0.7 <= step <= 1.3 for step in steps))


@check("the tip of a button of the small bar", "Tooltips show the key (Capture/CaptureControlBar.cs:375", settings=films.COUNT | words.READS)
def _(t):
    films.counting(t)
    part = t.app.part("Cancel")
    before = {window.handle for window in t.app.windows()}
    move(*part.middle)
    move(part.middle[0] + 1, part.middle[1])
    tip = wait("the tip", lambda: next((window for window in t.app.windows() if window.handle not in before), None), 4, 0.05)
    time.sleep(0.3)
    picture = shown.shot(tip.area)
    part.click()
    wait("the bar is gone", lambda: not films.bar(t.app))
    text = words.says(t, picture).lower()
    true(f"what it says: {text!r}", "cancel" in text and "esc" in text)


def suspended(t):
    """Holds the FFmpeg of OddSnap still, as if it had very much to do. Its process."""
    ask = f"Get-CimInstance Win32_Process -Filter \"ParentProcessId={t.app.process.pid} and Name='ffmpeg.exe'\" | ForEach-Object {{ $_.ProcessId }}"
    numbers = [int(one) for one in films.tell("powershell", "-NoProfile", "-Command", ask).split()]
    true("FFmpeg runs", numbers)
    found = []
    for number in numbers:
        # Holding, going on and ending.
        handle = win32api.OpenProcess(0x0801, False, number)
        ctypes.windll.ntdll.NtSuspendProcess(ctypes.c_void_p(int(handle)))
        found.append(handle)
    return found


@check("Quit a second time", "Asking to close a second time does not wait for the recording", settings=PLAIN, errors=True)
def _(t):
    films.record(t)
    time.sleep(1)
    held = suspended(t)
    try:
        t.app.tray("Quit")
        time.sleep(3)
        true("it waits for the recording", t.app.is_running())
        began = time.time()
        t.app.tray("Quit")
        t.app.wait_end(8)
        print("     ", f"it ended after {time.time() - began:.1f} seconds")
    finally:
        for handle in held:
            with contextlib.suppress(Exception):
                win32api.TerminateProcess(handle, 1)
        t.app.stop()
        t.app.wanted = None


@check("recording on a busy computer", "A slow computer skips pictures but the time stays right", settings=PLAIN | {"RecordingFps": 60})
def _(t):
    busy = []
    try:
        with films.Clock(t) as clock:
            # The clock itself has to stay right.
            win32process.SetPriorityClass(int(clock.process._handle), win32process.HIGH_PRIORITY_CLASS)
            films.record(t, CLOCK)
            busy += [subprocess.Popen([sys.executable, "-c", "while True: pass"]) for _ in range(2 * os.cpu_count())]
            time.sleep(6)
            films.stop(t)
    finally:
        for one in busy:
            one.kill()
            one.wait()
    found = films.clocks(films.saved(t, 90))
    late = [films.when(n) - at for at, n in found]
    half = len(late) // 2
    drift = float(numpy.median(late[half:]) - numpy.median(late[:half]))
    spread = float(numpy.percentile(late, 95) - numpy.percentile(late, 5))
    print("     ", f"{len(found)} pictures in {found[-1][0]:.1f} seconds, {spread:.2f} s apart, {drift:+.2f} s from the first half to the second")
    true(f"at least 5 seconds of it: {found[-1][0]:.1f}", found[-1][0] > 5)
    true(f"the time in it is right: {spread:.2f} s apart, {drift:+.2f} s from the first half to the second", spread < 0.7 and abs(drift) < 0.25)


def packets(file):
    """A sum of each packet of the picture, as it is in the file."""
    found = json.loads(films.tell("ffprobe", "-v", "error", "-select_streams", "v:0", "-show_packets", "-show_data_hash", "md5", "-of", "json", file))
    return [one["data_hash"] for one in found["packets"]]


@check("cutting only the end", "Cutting only the ends is quick, without making everything again", settings=PLAIN)
def _(t):
    clip = films.SIX()
    file = films.edited(t, clip)
    keys("end", "shift+left", "o")
    began = time.time()
    films.save(t)
    seconds, before, now = time.time() - began, packets(clip), packets(file)
    true(f"it is shorter: {len(now)} of {len(before)} pictures", 0 < len(now) < len(before))
    same("pictures that were made again", len(set(now) - set(before)), 0)
    print("     ", f"saving took {seconds:.1f} seconds")


# A folder on a server, which has no Recycle Bin

class Share:
    """A folder of this computer that is reached as if it was on another one."""
    FOLDER, PLACE = WORK / "shared", "\\\\localhost\\oddsnapuse"

    def __init__(self, t):
        self.t = t

    def __enter__(self):
        self.FOLDER.mkdir(parents=True, exist_ok=True)
        made = subprocess.run(["net", "share", f"oddsnapuse={self.FOLDER}".replace("/", "\\"), "/grant:Everyone,FULL"], capture_output=True, text=True, errors="replace")
        try:
            wait(f"the folder can be reached: {made.stdout} {made.stderr}", lambda: Path(self.PLACE).exists(), 15)
        except Exception:
            self.__exit__()
            raise
        return self

    def __exit__(self, *_):
        self.t.app.stop()
        # The next check starts it with a folder that is there.
        self.t.app.wanted = None
        subprocess.run(["net", "share", "oddsnapuse", "/delete", "/y"], capture_output=True)
        shutil.rmtree(self.FOLDER, ignore_errors=True)


@seen("deleting where there is no bin", "On a drive without a Recycle Bin, Delete removes the file for good")
def _(t):
    with Share(t) as share:
        shown.again(t, shown.MORE, SaveDirectory=share.PLACE, FileNameTemplate="far from the bin")
        shown.shoot(t)
        file = share.FOLDER / "far from the bin.png"
        wait("the file is there", file.exists)
        shown.away()
        shown.press(t, "Delete file")
        same("the message", t.app.message("Deleted"), file.name)
        same("the file is there", file.exists(), False)
        same("it is in the Recycle Bin", past.in_bin(file.name), False)


@check("deleting a recording where there is no bin", "Windows asks first if it would delete for good", "On drives without a Recycle Bin, Windows asks before it deletes for good", settings=PLAIN)
def _(t):
    asks = lambda: next((window for window in t.app.windows() if window.kind == "#32770"), None)
    with Share(t) as share:
        for says_yes in (False, True):
            t.app.start(PLAIN | {"SaveDirectory": share.PLACE, "FileNameTemplate": f"film {says_yes}"})
            t.page.to_front()
            file = films.edited(t, films.SIX())
            true(f"it is on the share: {file}", str(file).lower().startswith(share.PLACE.lower()))
            t.app.press("Delete", window=EDITING)
            wait("the question of Windows", asks, 10)
            time.sleep(0.6)
            true("it is still there", file.exists())
            keys("alt+y" if says_yes else "esc")
            wait("the question is gone", lambda: not asks())
            t.app.no_window(EDITING, 10)
            if says_yes:
                same("the message", t.app.message("Deleted"), file.name)
            same(f"the file is there after {'yes' if says_yes else 'no'}", file.exists(), not says_yes)
            is_known = lambda: any(row["file_path"].lower() == str(file).lower() for row in t.app.history())
            if says_yes:
                wait("history lost it", lambda: not is_known())
            else:
                time.sleep(1)
                true("history still has it", is_known())


# A full disk

class SmallDisk:
    """A disk of 40 MB in a file."""
    FILE, LETTER = WORK / "small.vhd", "V"

    def __init__(self, t):
        self.t, self.root = t, Path(f"{self.LETTER}:/")
        self.much = self.root / "much.bin"

    def tell(self, *lines):
        script = WORK / "disk.txt"
        script.write_text("\n".join(lines) + "\n", encoding="ascii")
        done = subprocess.run(["diskpart", "/s", str(script)], capture_output=True, text=True, errors="replace", timeout=90)
        return done.returncode, done.stdout[-500:]

    def __enter__(self):
        WORK.mkdir(parents=True, exist_ok=True)
        file = str(self.FILE).replace("/", "\\")
        self.choose = f'select vdisk file="{file}"'
        self.FILE.unlink(missing_ok=True)
        try:
            code, text = self.tell(f'create vdisk file="{file}" maximum=40 type=fixed', self.choose, "attach vdisk", "create partition primary", "format fs=ntfs label=small quick", f"assign letter={self.LETTER}")
            true(f"a small disk: {code} {text}", code == 0)
            wait("the small disk can be used", self.root.exists, 10)
        except Exception:
            self.__exit__()
            raise
        return self

    def __exit__(self, *_):
        self.t.app.stop()
        self.t.app.wanted = None
        self.tell(self.choose, "detach vdisk")
        with contextlib.suppress(OSError):
            self.FILE.unlink()

    def fill(self, leave):
        """All but this many bytes."""
        with open(self.much, "wb", buffering=0) as file:
            while (free := shutil.disk_usage(self.root).free - leave) > 4096:
                file.write(bytes(min(free, 1 << 20)))
            os.fsync(file.fileno())
        print("     ", f"{shutil.disk_usage(self.root).free} bytes are free")

    def files(self):
        return sorted(str(file.relative_to(self.root)) for file in (self.root / "shots").rglob("*") if file.is_file())


def noisy(t):
    """Takes a picture that needs about half a megabyte."""
    picture = shown.noise(480, 320)
    with reading.Shown(t, picture) as over:
        t.app.capture()
        drag(*over.place)
        t.app.no_overlay()
    return picture


@check("a capture on a full disk", errors=True)
def _(t):
    """What is said, that the picture is not lost, and that all is well when there is room again."""
    with SmallDisk(t) as disk:
        t.app.start({"SaveDirectory": str(disk.root / "shots"), "AfterCapture": 0})
        disk.fill(120_000)
        noisy(t)
        text = t.app.message("Save failed", 15)
        true(f"what it says: {text!r}", "Choose another folder" in text)
        true("the picture is still there", t.app.find("Toast preview image"))
        disk.much.unlink()
        t.app.calm()
        before = disk.files()
        picture = noisy(t)
        wait("the next one is saved", lambda: len(disk.files()) > len(before))
        time.sleep(0.6)
        new = next(file for file in disk.files() if file not in before)
        true(f"{new} is whole", is_like(Image.open(disk.root / new), picture, 0))


@check("a full disk keeps no half picture", errors=True)
def _(t):
    with SmallDisk(t) as disk:
        t.app.start({"SaveDirectory": str(disk.root / "shots"), "AfterCapture": 0})
        disk.fill(120_000)
        noisy(t)
        t.app.message("Save failed", 15)
        time.sleep(1)
        same("files that are left of a picture that was not saved", disk.files(), [])


@check("a GIF on a full disk", "Full disk: it stops and keeps what was written", settings=PLAIN | {"RecordingFormat": 0, "GifFps": 30}, errors=True)
def _(t):
    before = {name: os.environ.get(name) for name in ("TEMP", "TMP")}
    with SmallDisk(t) as disk:
        try:
            # The pictures of a GIF wait in the folder for temporary files until it is made.
            (disk.root / "waiting").mkdir()
            os.environ.update({name: str(disk.root / "waiting") for name in before})
            t.app.start(PLAIN | {"RecordingFormat": 0, "GifFps": 30})
        finally:
            for name, value in before.items():
                os.environ.pop(name) if value is None else os.environ.update({name: value})
        t.page.to_front()
        with films.Clock(t):
            films.record(t, CLOCK)
            time.sleep(4)
            disk.fill(0)
            wait("it stops by itself", lambda: not films.bar(t.app), 30)
            text = t.app.message("Recording error", 40)
            true(f"what it says: {text!r}", "the disk is full" in text)
            file = films.saved(t, 40)
            same("its ending", file.suffix, ".gif")
            found = films.clocks(file)
            true(f"what was recorded until then can be seen: {len(found)} pictures", len(found) >= 5)
            disk.much.unlink()
            t.app.calm()
            again = films.short(t, CLOCK, 1.5)
            true(f"the next one is well: {again}", again != file and len(films.clocks(again)) >= 5)


@check("a video on a full disk", "Full disk or a dead FFmpeg stops the recording and keeps the playable part", settings=PLAIN, errors=True)
def _(t):
    with SmallDisk(t) as disk:
        t.app.start(PLAIN | {"SaveDirectory": str(disk.root / "shots")})
        t.page.to_front()
        with films.Clock(t):
            films.record(t, CLOCK)
            # What was written until then can be played in steps of up to four seconds.
            time.sleep(10)
            disk.fill(0)
            wait("it stops by itself", lambda: not films.bar(t.app), 30)
            text = t.app.message("Recording error", 20)
            true(f"what it says: {text!r}", "the disk is full" in text)
            kept = [disk.root / one for one in disk.files()]
            true(f"one file, and nothing beside it: {kept}", len(kept) == 1)
            found = films.clocks(kept[0])
            true(f"what was recorded until then can be played: {len(found)} pictures", len(found) >= 5)


@check("settings on a full disk", errors=True)
def _(t):
    """The file with the settings is never empty or half, and what was changed meanwhile is there when there is room again."""
    t.app.stop()
    aside = DATA.with_name("OddSnap aside")
    if DATA.exists():
        DATA.rename(aside)
    try:
        with SmallDisk(t) as disk:
            (disk.root / "data").mkdir()
            made = subprocess.run(["cmd", "/c", "mklink", "/J", str(DATA).replace("/", "\\"), str(disk.root / "data").replace("/", "\\")], capture_output=True, text=True)
            true(f"the settings are on the small disk: {made.stdout}{made.stderr}", made.returncode == 0)
            # Long, so that it needs room of its own. What OddSnap does not know stays in the file.
            t.app.start({"MuteSounds": True, "FromAnotherVersion": "x" * 60_000})
            pane = Pane(t, "Capture")
            before = t.app.settings()
            part = pane.see("Keep drawings changeable", page.SWITCH)
            was = part.has("on")
            disk.fill(0)
            part.click()
            for _ in range(20):
                now = t.app.settings()
                same("what is kept of another version", len(now.get("FromAnotherVersion", "")), 60_000)
                time.sleep(0.2)
            true("the switch is as it was, because that could not be saved", pane.see("Keep drawings changeable", page.SWITCH).has("on") == was)
            disk.much.unlink()
            pane.see("Keep drawings changeable", page.SWITCH).click()
            page.is_saved(t, "KeepDrawingsChangeable", not was)
            same("the other settings", {key for key in before if key not in t.app.settings()}, set())
    finally:
        # Only the way to the other disk, not what is there.
        with contextlib.suppress(OSError):
            os.rmdir(DATA)
        if aside.exists():
            aside.rename(DATA)


# A server for SFTP

def files_by_ssh(folder, port):
    """A server with one user, me, and the password secret. The sum of its key, and how to end it."""
    try:
        import paramiko
    except ImportError:
        done = subprocess.run([sys.executable, "-m", "pip", "install", "-q", "paramiko"], capture_output=True, text=True, timeout=150)
        try:
            import paramiko
        except ImportError:
            raise Fail(f"nothing was looked at: there is no SFTP server here, and paramiko cannot be installed: {done.stderr[-300:]}") from None

    class Door(paramiko.ServerInterface):
        def check_auth_password(self, name, password):
            return paramiko.AUTH_SUCCESSFUL if (name, password) == ("me", "secret") else paramiko.AUTH_FAILED

        def get_allowed_auths(self, name):
            return "password"

        def check_channel_request(self, kind, number):
            return paramiko.OPEN_SUCCEEDED if kind == "session" else paramiko.OPEN_FAILED_ADMINISTRATIVELY_PROHIBITED

    class Files(paramiko.SFTPServerInterface):
        def place(self, path):
            return folder / path.lstrip("/")

        def open(self, path, flags, attributes):
            try:
                file = os.fdopen(os.open(self.place(path), flags | os.O_BINARY, 0o666), "wb")
            except OSError as why:
                return paramiko.SFTPServer.convert_errno(why.errno)
            handle = paramiko.SFTPHandle(flags)
            handle.filename, handle.writefile = str(self.place(path)), file
            return handle

        def stat(self, path):
            try:
                return paramiko.SFTPAttributes.from_stat(os.stat(self.place(path)))
            except OSError as why:
                return paramiko.SFTPServer.convert_errno(why.errno)

        lstat = stat

    key = paramiko.RSAKey.generate(2048)
    try:
        door = socket.create_server(("127.0.0.1", port))
    except OSError as why:
        raise Fail(f"nothing was looked at: another program has port {port}: {why}") from None
    open_ones = []

    def live():
        while True:
            try:
                one = door.accept()[0]
            except OSError:
                return
            way = paramiko.Transport(one)
            way.add_server_key(key)
            way.set_subsystem_handler("sftp", paramiko.SFTPServer, Files)
            open_ones.append(way)
            with contextlib.suppress(Exception):
                way.start_server(server=Door())

    threading.Thread(target=live, daemon=True).start()

    def end():
        door.close()
        for way in open_ones:
            way.close()

    return hashlib.sha256(key.asbytes()).hexdigest(), door.getsockname()[1], end


@contextlib.contextmanager
def ssh(port=0):
    folder = WORK / "by ssh"
    shutil.rmtree(folder, ignore_errors=True)
    (folder / "in").mkdir(parents=True)
    if port == 22:
        # GitHub's machines have a server of their own there.
        subprocess.run(["net", "stop", "sshd"], capture_output=True)
    mark, port, end = files_by_ssh(folder, port)
    try:
        yield SimpleNamespace(folder=folder, mark=mark, port=port)
    finally:
        end()


ME = {"SftpHost": "127.0.0.1", "SftpUsername": "me", "SftpPassword": "secret"}


@check("SFTP with only what it needs", "SFTP: needs host, user and fingerprint; 5 GB; port 22 and folder / by default", settings=uploads.AUTO)
def _(t):
    with ssh(22) as server:
        uploads.ready(t, web.SFTP, **ME, SftpHostKeyFingerprint=server.mark)
        file = uploads.take(t)
        wait("history knows how it went", lambda: (row := uploads.row_of(t, file)) and (row["upload_url"] or row["upload_error"]), 40)
        same("what went wrong", uploads.row_of(t, file)["upload_error"], None)
        there = [one for one in server.folder.iterdir() if one.is_file()]
        same("files in the first folder of the server", len(there), 1)
        same("it is the capture", there[0].read_bytes() == file.read_bytes(), True)


@check("SFTP on a port and in a folder", "SFTP: refuses a server whose fingerprint does not match", "SFTP: replaces a file with the same name", "SFTP: without a public address the link is an sftp:// one", settings=uploads.AUTO)
def _(t):
    with ssh() as server:
        there = server.folder / "in" / "shot.png"
        there.write_bytes(b"older and longer " * 50000)
        old = there.read_bytes()
        fields = ME | {"SftpPort": server.port, "SftpRemotePath": "/in"}
        # Another server answers there than the one that is known.
        uploads.ready(t, web.SFTP, **fields, SftpHostKeyFingerprint="ab" * 32)
        why = uploads.error_of(t, uploads.take(t), 40)
        same("what it says", why, "The host key of the SFTP server doesn't match the fingerprint in Settings -> Uploads.")
        true("the file on the server is as it was", there.read_bytes() == old)
        uploads.ready(t, web.SFTP, **fields, SftpHostKeyFingerprint=server.mark)
        file = uploads.take(t)
        same("its name", file.name, there.name)
        row = wait("history knows how it went", lambda: (row := uploads.row_of(t, file)) and (row["upload_url"] or row["upload_error"]) and row, 40)
        same("the link", (row["upload_url"], row["upload_error"]), ("sftp://127.0.0.1/in/shot.png", None))
        same("files in that folder", [one.name for one in there.parent.iterdir()], ["shot.png"])
        true("the old one is replaced by the capture", there.read_bytes() == file.read_bytes())
