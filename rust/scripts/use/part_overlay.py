"""Finding windows and their parts, round corners, the size, the magnifier, the crosshair, tooltips and the More menu, the
quick toolbar, the active window, and OddSnap's own windows in captures.

Started by itself it opens the windows that a check asks for: part_overlay.py '<list as JSON>'
"""
import json
import sys

STYLES = {"popup": 0x82000000, "normal": 0x00CF0000}
MENU = 0x8001


def open_windows(asked):
    """`asked`: a list of windows, each with title, area, color and more."""
    import ctypes

    import numpy
    import win32api
    import win32con
    import win32gui

    user32, gdi32 = ctypes.windll.user32, ctypes.windll.gdi32
    user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    instance, colors, classes = win32api.GetModuleHandle(None), {}, set()

    def hears(window, message, w, l):
        if message == win32con.WM_PAINT:
            canvas, paint = win32gui.BeginPaint(window)
            brush = win32gui.CreateSolidBrush(win32api.RGB(*colors.get(window, (200, 200, 200))))
            win32gui.FillRect(canvas, win32gui.GetClientRect(window), brush)
            win32gui.DeleteObject(brush)
            win32gui.EndPaint(window, paint)
            return 0
        if message == MENU:
            menu = win32gui.CreatePopupMenu()
            for n in range(12):
                win32gui.AppendMenu(menu, win32con.MF_STRING, n + 1, f"A row of a menu, number {n}")
            win32gui.TrackPopupMenu(menu, 0, w, l, 0, window, None)
            return 0
        return win32gui.DefWindowProc(window, message, w, l)

    def make(name, title, style, more, area, color, parent=0):
        if name not in classes and not name.startswith(("tooltips", "Button")):
            kind = win32gui.WNDCLASS()
            kind.lpszClassName, kind.hInstance, kind.lpfnWndProc = name, instance, hears
            kind.hCursor = win32gui.LoadCursor(0, win32con.IDC_ARROW)
            win32gui.RegisterClass(kind)
            classes.add(name)
        left, top, right, bottom = area
        window = win32gui.CreateWindowEx(more, name, title, style, left, top, right - left, bottom - top, parent, 0, instance, None)
        colors[window] = color
        return window

    class Header(ctypes.Structure):
        _fields_ = [("size", ctypes.c_uint32), ("w", ctypes.c_int32), ("h", ctypes.c_int32), ("planes", ctypes.c_uint16), ("bits", ctypes.c_uint16), ("rest", ctypes.c_uint32 * 6)]

    def round_window(window, area, color, radius, margin):
        """Draws it with corners that are see-through, and smooth edges."""
        w, h = area[2] - area[0], area[3] - area[1]
        y, x = numpy.mgrid[0:h, 0:w] + 0.5
        dx = numpy.maximum(numpy.maximum(margin + radius - x, x - (w - margin - radius)), 0)
        dy = numpy.maximum(numpy.maximum(margin + radius - y, y - (h - margin - radius)), 0)
        alpha = numpy.clip(radius - numpy.hypot(dx, dy) + 0.5, 0, 1)
        r, g, b = color
        image = (numpy.stack([b * alpha, g * alpha, r * alpha, 255 * alpha], axis=-1)).round().astype(numpy.uint8)
        canvas, bits = gdi32.CreateCompatibleDC(0), ctypes.c_void_p()
        head = Header(40, w, -h, 1, 32)
        picture = gdi32.CreateDIBSection(canvas, ctypes.byref(head), 0, ctypes.byref(bits), None, 0)
        ctypes.memmove(bits, image.tobytes(), image.nbytes)
        gdi32.SelectObject(canvas, picture)
        size, start, at = (ctypes.c_int32 * 2)(w, h), (ctypes.c_int32 * 2)(0, 0), (ctypes.c_int32 * 2)(area[0], area[1])
        blend = (ctypes.c_ubyte * 4)(0, 0, 255, 1)
        user32.UpdateLayeredWindow(window, None, at, size, canvas, start, 0, blend, 2)

    for function in (gdi32.CreateCompatibleDC, gdi32.CreateDIBSection):
        function.restype = ctypes.c_void_p
    gdi32.CreateDIBSection.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_uint, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_uint]
    gdi32.SelectObject.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
    user32.UpdateLayeredWindow.argtypes = [ctypes.c_void_p] * 5 + [ctypes.c_void_p, ctypes.c_uint, ctypes.c_void_p, ctypes.c_uint]
    gdi32.CreateCompatibleDC.argtypes = [ctypes.c_void_p]

    for one in asked:
        color, area = tuple(one.get("color", (200, 60, 20))), one["area"]
        more = one.get("more", 0) | (0 if one.get("below") else win32con.WS_EX_TOPMOST) | (win32con.WS_EX_LAYERED if "radius" in one else 0)
        window = make(one.get("kind", "OddSnapUse"), one["title"], STYLES[one.get("style", "popup")] | one.get("and", 0), more, area, color)

        def add(parts, parent):
            for part in parts:
                child = make(part.get("kind", "OddSnapUsePart"), part.get("title", ""), win32con.WS_CHILD | win32con.WS_VISIBLE | win32con.WS_CLIPCHILDREN, 0, part["area"], tuple(part.get("color", (20, 90, 160))), parent)
                add(part.get("parts", []), child)

        add(one.get("parts", []), window)
        if "radius" in one:
            round_window(window, area, color, one["radius"], one.get("margin", 0))
        if one.get("cloaked"):
            ctypes.windll.dwmapi.DwmSetWindowAttribute(ctypes.c_void_p(window), 13, ctypes.byref(ctypes.c_int(1)), 4)
        win32gui.ShowWindow(window, one.get("show", win32con.SW_SHOWNOACTIVATE))
        if one.get("kind", "").startswith("tooltips"):
            left, top, right, bottom = area
            win32gui.SetWindowPos(window, win32con.HWND_TOPMOST, left, top, right - left, bottom - top, win32con.SWP_NOACTIVATE | win32con.SWP_SHOWWINDOW)
        print(window, flush=True)
    win32gui.PumpMessages()


if __name__ == "__main__":
    open_windows(json.loads(sys.argv[1]))
    sys.exit()

import winreg

from base import *

FREE = (300, 300, 620, 480)
PLAIN = {"ShowCaptureMagnifier": False, "ShowCrosshairGuides": False}
AREA = (600, 300, 1000, 600)
TOOL, NO_ACTIVATE, APP, THROUGH, ROUND = 0x80, 0x08000000, 0x40000, 0x20, 12


class Windows:
    """Windows of another program, closed again at the end. They are above the page and do not take the keyboard."""
    def __init__(self, *asked):
        self.asked = [{"title": f"Window {n}", "area": AREA} | one for n, one in enumerate(asked)]

    def __enter__(self):
        self.process = subprocess.Popen([sys.executable, __file__, json.dumps(self.asked)], stdout=subprocess.PIPE, text=True)
        self.handles = [int(self.process.stdout.readline()) for _ in self.asked]
        time.sleep(0.5)
        return self

    def __exit__(self, *_):
        self.process.kill()
        self.process.wait()
        time.sleep(0.2)


def bring(handle):
    """To the front, as Page.to_front does it."""
    for _ in range(3):
        user32.keybd_event(0x87, 0, 0, 0)
        user32.keybd_event(0x87, 0, 2, 0)
        user32.SetForegroundWindow(handle)
        time.sleep(0.4)
        # Windows can say no while the one before is still going away.
        if front() == handle:
            break
    same("the window in front", front(), handle)


def around(area, by=30):
    left, top, right, bottom = area
    x, y = (left + right) // 2, (top + bottom) // 2
    return (left - by, y), (right + by, y), (x, top - by), (x, bottom + by)


def is_lit(before, area):
    """Whether only this place is as bright as before. It is dark around it, right behind a frame of 3 px."""
    now, old = pixels(screen()), pixels(before)
    is_same = lambda x, y: int(abs(now[y, x] - old[y, x]).max()) <= 2
    left, top, right, bottom = area
    x, y = (left + right) // 2, (top + bottom) // 2
    inside = [(left + 1, y), (right - 2, y), (x, top + 1), (x, bottom - 2)]
    # Black stays black, so a place that was bright is needed.
    outside = [(x, y) for x, y in around(area, 8) if 0 <= x < now.shape[1] and 0 <= y < now.shape[0] and old[y, x].max() > 40]
    return all(is_same(*spot) for spot in inside) and len(outside) >= 2 and not any(is_same(*spot) for spot in outside)


def is_untouched(before):
    """Nothing is dark, so a click takes everything."""
    now = screen()
    return all(differs(before.crop(area), now.crop(area), 3) < 0.002 for area in ((100, 200, 500, 900), (1300, 200, 1800, 900)))


def point_at(x, y, seconds=0.35):
    move(x - 3, y - 3), move(x, y)
    time.sleep(seconds)


def clicked(t, x, y):
    """The picture that a click there gives."""
    count = len(t.files())
    t.app.capture()
    point_at(x, y)
    click(x, y)
    t.app.no_overlay()
    return t.picture(count=count + 1)


def tool(t, name):
    """Of the bar, or else of the menu behind More tools."""
    part = t.app.find(name)
    if part is None:
        t.app.press("More tools")
        part = t.app.part(name)
    part.click()
    time.sleep(0.3)


# Finding windows

@check("which windows are outlined", "The invisible Windows border is left out of the outline", settings=PLAIN)
def _(t):
    # The usual one, with a title and a border that nobody sees.
    with Windows({"style": "normal"}) as windows:
        whole, seen = win32gui.GetWindowRect(windows.handles[0]), wintypes.RECT()
        ctypes.windll.dwmapi.DwmGetWindowAttribute(wintypes.HWND(windows.handles[0]), 9, ctypes.byref(seen), 16)
        seen = (seen.left, seen.top, seen.right, seen.bottom)
        true(f"Windows has such a border: {whole}, {seen}", whole[0] < seen[0] and whole[2] > seen[2])
        before = screen()
        t.app.capture()
        point_at(800, 450)
        true("its outline is what one sees", is_lit(before, seen))
        click(800, 450)
        t.app.no_overlay()
        same("the size", t.picture().size, (seen[2] - seen[0], seen[3] - seen[1]))
        # The one on top counts, also where another one is below it.
    with Windows({"area": (500, 250, 1100, 700), "color": (10, 180, 30)}, {"color": (200, 60, 20)}):
        picture = clicked(t, 800, 450)
        same("the one on top", (picture.size, picture.convert("RGB").getpixel((5, 5))), ((400, 300), (200, 60, 20)))
        picture = clicked(t, 550, 280)
        same("the one below", (picture.size, picture.convert("RGB").getpixel((5, 5))), ((600, 450), (10, 180, 30)))


def takes_nothing(t, **window):
    """It covers what is below it, and is not outlined itself."""
    with Windows(window):
        before, count = screen(), len(t.files())
        t.app.capture()
        point_at(800, 450)
        true(f"nothing is outlined for {window}", is_untouched(before))
        click(800, 450)
        t.app.no_overlay()
        same("a click takes everything", t.picture(count=count + 1).size, monitor())


@check("windows that are not outlined", "Disabled windows are not outlined", "Small tool windows without a taskbar button are not outlined", "Windows without a title or taskbar button are not outlined", settings=PLAIN)
def _(t):
    takes_nothing(t, **{"and": 0x08000000})
    takes_nothing(t, more=TOOL)
    takes_nothing(t, more=NO_ACTIVATE)
    takes_nothing(t, title="")
    takes_nothing(t, title="   ")
    # With a button in the taskbar both count.
    for n, window in enumerate(({"more": TOOL | APP}, {"title": "", "more": APP})):
        with Windows(window):
            same(f"the size of {window}", clicked(t, 800, 450).size, (400, 300))


@check("windows that let clicks through", "Windows that let clicks through are not outlined", settings=PLAIN)
def _(t):
    # What is below is what one clicks.
    with Windows({"area": (500, 250, 1100, 700), "color": (10, 180, 30)}, {"more": THROUGH, "color": (200, 60, 20)}):
        same("the size of the one below", clicked(t, 800, 450).size, (600, 450))


@check("the desktop, the taskbar, tooltips and menus", "Desktop, taskbar, tooltips and menus are not outlined", settings=PLAIN)
def _(t):
    w, h = monitor()
    bar = win32gui.GetWindowRect(win32gui.FindWindow("Shell_TrayWnd", None))
    same("the taskbar", clicked(t, w // 2 + 500, (bar[1] + bar[3]) // 2).size, monitor())
    with Windows({"area": (500, 250, 1100, 700), "color": (10, 180, 30)}, {"kind": "tooltips_class32", "title": "A tip"}) as windows:
        same("where the tooltip is", (win32gui.IsWindowVisible(windows.handles[1]), win32gui.GetWindowRect(windows.handles[1])), (1, AREA))
        same("the size of the one below the tooltip", clicked(t, 800, 450).size, (600, 450))
    with Windows({"area": (500, 250, 1100, 700), "color": (10, 180, 30)}) as windows:
        bring(windows.handles[0])
        win32gui.PostMessage(windows.handles[0], MENU, 700, 350)
        menu = wait("the menu", lambda: [window for window in windows_of(windows.process.pid) if window.kind == "#32768"])[0]
        time.sleep(0.4)
        before = screen(menu.area)
        count = len(t.files())
        t.app.capture("capture")
        point_at(*menu.middle)
        # It is open in the frozen picture, so it was open when the windows were looked at.
        true("the menu is on the capture screen", differs(before, screen(menu.area)) < 0.2)
        click(*menu.middle)
        t.app.no_overlay()
        same("the size of the one below the menu", t.picture(count=count + 1).size, (600, 450))
        keys("esc")
    user32.ShowWindow(t.page.window, 7)
    try:
        time.sleep(0.5)
        # GitHub's machine has a window of its own open, so this looks for a place with only the desktop. Icons are on the left.
        is_desktop = lambda x, y: win32gui.GetClassName(win32gui.GetAncestor(win32gui.WindowFromPoint((x, y)), 2)) in ("Progman", "WorkerW")
        free = [(x, y) for x in range(w - 100, 200, -100) for y in range(150, h - 150, 100) if is_desktop(x, y)]
        true(f"a place with only the desktop, with {[window for window in windows_of() if window.title]}", free)
        same(f"the desktop at {free[0]}", clicked(t, *free[0]).size, monitor())
    finally:
        user32.ShowWindow(t.page.window, 3)
        time.sleep(0.5)


@check("the outline and the bar", "OddSnap's bar and magnifier are never outlined", "The outline stays as it is while the pointer is over the bar", settings={"ShowCaptureMagnifier": True, "ShowCrosshairGuides": False})
def _(t):
    with Windows({"area": (500, 250, 1100, 700)}):
        before = screen()
        move(960, 38)
        t.app.capture()
        time.sleep(0.5)
        true("nothing is outlined from the bar", is_untouched(before))
        # The magnifier is right below the pointer here.
        point_at(1060, 640)
        true("the window is outlined", is_lit(before, (500, 250, 1100, 700)))
        point_at(960, 38)
        true("and still is with the pointer on the bar", is_lit(before, (500, 250, 1100, 700)))
        point_at(200, 800)
        true("and is not over the page", not is_lit(before, (500, 250, 1100, 700)))


# Parts of a window

LEFT, RIGHT = (640, 340, 780, 560), (820, 340, 960, 560)
BUTTON = (660, 380, 760, 440)
# The places of parts are inside of what they belong to.
PARTS = {"parts": [
    {"title": "Left", "area": (40, 40, 180, 260), "parts": [{"title": "A button", "kind": "Button", "area": (20, 40, 120, 100)}, {"title": "Tiny", "area": (60, 150, 72, 162), "color": (250, 250, 0)}]},
    {"title": "Right", "area": (220, 40, 360, 260), "parts": [{"title": "Another", "kind": "Button", "area": (20, 40, 120, 100)}]},
]}


def step(clicks):
    wheel(clicks)
    time.sleep(0.9)


@check("the wheel goes into the parts of a window", "Wheel away from you steps into the part under the pointer", "Wheel toward you steps back out", "It goes no further in than there are parts",
       "It stays stepped in when the pointer moves to another part", settings=PLAIN)
def _(t):
    with Windows(PARTS):
        before = screen()
        t.app.capture()
        point_at(700, 410)
        true("first the window", is_lit(before, AREA))
        step(1)
        # Another program is asked for its parts, which can take longer.
        true("then the left half", wait_or_not(lambda: is_lit(before, LEFT), 6))
        point_at(900, 520, 0.9)
        true("the right half when the pointer goes there", is_lit(before, RIGHT))
        point_at(700, 410, 0.9)
        step(1)
        true("then the button", is_lit(before, BUTTON))
        step(3)
        true("no further than the button", is_lit(before, BUTTON))
        step(-1)
        true("back to the left half", is_lit(before, LEFT))
        click(700, 410)
        t.app.no_overlay()
        same("what a click takes", t.picture().size, (140, 220))
        t.app.capture()
        point_at(700, 410)
        step(2)
        step(-3)
        true("all the way back to the window", is_lit(before, AREA))
        keys("esc")


@check("parts that are too small or the same", "Parts smaller than 16 px are left out", "Parts within 4 px of the bigger one are left out", "Parts are cut to the window", settings=PLAIN)
def _(t):
    with Windows(PARTS):
        before = screen()
        t.app.capture()
        # On the part of 12 px.
        point_at(706, 496)
        step(1)
        step(1)
        true("the left half, not the tiny part", is_lit(before, LEFT))
        keys("esc")
        t.app.no_overlay()
    # A part as large as the window but for 3 px, with one in it that also goes out of the window.
    with Windows({"parts": [{"title": "Nearly all", "area": (3, 3, 397, 297), "parts": [{"title": "Too wide", "area": (197, 97, 697, 197)}]}]}):
        before = screen()
        t.app.capture()
        point_at(900, 450)
        step(1)
        click(900, 450)
        t.app.no_overlay()
        width, height = t.picture(count=1).size
        same("the part in the one that is nearly all", height, 100)
        true(f"it ends where the window does ({width})", 197 <= width <= 200)


@check("tools that go into parts", "Works in Rectangle, Text, Scan and Sticker only", settings=PLAIN)
def _(t):
    with Windows(PARTS):
        before = screen()
        for name in ("Rectangle select", "OCR", "QR/Barcode", "Sticker", "Freeform select", "Center select"):
            t.app.capture()
            tool(t, name)
            point_at(700, 410)
            step(1)
            same(f"the left half is outlined with {name}", is_lit(before, LEFT), name not in ("Freeform select", "Center select"))
            keys("esc")
            t.app.no_overlay()


# Round corners

def see_through(picture):
    """The alpha of every pixel."""
    return numpy.asarray(picture.convert("RGBA"))[..., 3].astype(int)


def corners(alpha):
    return alpha[0, 0], alpha[0, -1], alpha[-1, 0], alpha[-1, -1]


def no_trouble(t):
    line = next((line for line in t.new_log().splitlines() if "window-shape" in line), None)
    same("why this machine cannot give the shape of a window", line, None)


@check("a round window that is clicked", "A clicked window gets see-through corners in its picture", "Corners up to 28 px are handled", "Edges show the window's own color, not what was behind it", settings=PLAIN)
def _(t):
    for n, radius in enumerate((ROUND, 28)):
        with Windows({"radius": radius, "color": (200, 60, 20)}):
            picture = clicked(t, 800, 450)
            no_trouble(t)
            same("the size", picture.size, (400, 300))
            alpha, colors = see_through(picture), pixels(picture.convert("RGBA").convert("RGB"))
            same(f"the corners with a radius of {radius}", corners(alpha), (0, 0, 0, 0))
            same("the middle of the sides", (alpha[0, 200], alpha[-1, 200], alpha[150, 0], alpha[150, -1]), (255, 255, 255, 255))
            # The whole curve: every pixel whose middle is well outside or inside.
            y, x = numpy.mgrid[0:radius, 0:radius] + 0.5
            away = numpy.hypot(radius - x, radius - y)
            corner = alpha[:radius, :radius]
            true("all outside of the curve is see-through", (corner[away > radius + 1.5] == 0).all())
            true("nothing inside of it is", (corner[away < radius - 1.5] == 255).all())
            edge = (alpha > 0) & (alpha < 255)
            true("the edge is smooth", edge.sum() > 8)
            strong = edge & (alpha > 60)
            true(f"its color is that of the window, not {colors[strong][:3].tolist()}", (abs(colors[strong] - (200, 60, 20)) <= 12).all())


@check("a round window that is active", "An active window capture gets them too", "Only when the whole window is on the screen (active window)", settings=PLAIN)
def _(t):
    with Windows({"radius": ROUND}) as windows:
        bring(windows.handles[0])
        t.app.run("window")
        picture = t.picture()
        no_trouble(t)
        same("the size and the corners", (picture.size, corners(see_through(picture))), ((400, 300), (0, 0, 0, 0)))
    with Windows({"radius": ROUND, "area": (-100, 300, 300, 600)}) as windows:
        bring(windows.handles[0])
        t.app.run("window")
        picture = t.picture(count=2)
        same("the size of the part on the screen", picture.size, (300, 300))
        same("the least that is seen of a pixel", see_through(picture).min(), 255)


for _number, _ending in ((1, "jpg"), (2, "bmp"), (3, "webp")):
    @check(f"a round window as {_ending}", "Only for PNG and WebP, not JPEG and BMP", settings=PLAIN | {"CaptureImageFormat": _number})
    def _(t, ending=_ending):
        with Windows({"radius": ROUND, "color": (200, 60, 20)}):
            picture = clicked_as(t, ending)
            alpha = see_through(picture)
            if ending == "webp":
                no_trouble(t)
                same("the corners", corners(alpha), (0, 0, 0, 0))
                return
            same("the least that is seen of a pixel", alpha.min(), 255)
            # It has what was behind the corner, not black or white.
            behind = pattern((600, 300, 601, 301))[0, 0]
            true(f"the corner is {pixels(picture)[0, 0]}, behind it was {behind}", (abs(pixels(picture)[0, 0] - behind) <= 40).all())


def clicked_as(t, ending):
    t.app.capture()
    point_at(800, 450)
    click(800, 450)
    t.app.no_overlay()
    return t.picture(ending)


@check("windows that keep square corners", "Windows under 56 px keep square corners", "If the shape can't be read or its size differs, corners stay square", settings=PLAIN)
def _(t):
    # Without this one all of them could be square for another reason.
    with Windows({"radius": 6, "area": (600, 300, 660, 360)}):
        same("the corners of one with 60 px", corners(see_through(clicked(t, 630, 330))), (0, 0, 0, 0))
        no_trouble(t)
    with Windows({"radius": 6, "area": (600, 300, 650, 350)}):
        picture = clicked(t, 625, 325)
        same("one with 50 px", (picture.size, see_through(picture).min()), ((50, 50), 255))
    # What is drawn is smaller than the window.
    with Windows({"radius": ROUND, "margin": 10}):
        picture = clicked(t, 800, 450)
        same("one with an empty edge", (picture.size, see_through(picture).min()), ((400, 300), 255))


# The size beside the pointer

def label(before, pointer, dark=None):
    """The place of what is drawn near the pointer: not the picture, and not the picture made darker. None for nothing."""
    x, y = pointer
    left, top, right, bottom = max(0, x - 200), max(0, y - 120), min(before.width, x + 200), min(before.height, y + 120)
    now, old = pixels(screen((left, top, right, bottom))), pixels(before.crop((left, top, right, bottom)))
    other = numpy.minimum(abs(now - old).max(axis=-1), abs(now - old * dark).max(axis=-1)) > 24
    # The frame of the area is not it: only what is as large as letters on a plate.
    found = None
    before_x, after_x = slice(0, max(0, x - left - 5)), slice(x - left + 5, None)
    before_y, after_y = slice(0, max(0, y - top - 5)), slice(y - top + 5, None)
    for part in ((before_y, before_x), (before_y, after_x), (after_y, before_x), (after_y, after_x)):
        ys, xs = numpy.nonzero(other[part])
        if len(xs) > 250:
            from_x, from_y = left + (part[1].start or 0), top + (part[0].start or 0)
            box = (from_x + int(xs.min()), from_y + int(ys.min()), from_x + int(xs.max()) + 1, from_y + int(ys.max()) + 1)
            found = box if found is None else (min(found[0], box[0]), min(found[1], box[1]), max(found[2], box[2]), max(found[3], box[3]))
    return found


def darkness(before):
    """How much is left of a pixel outside of the area."""
    now, old = pixels(screen((100, 700, 250, 1000))), pixels(before.crop((100, 700, 250, 1000)))
    bright = old > 120
    return float(numpy.median(now[bright] / old[bright]))


@check("where the size is shown", "Shown from more than 2×2 px", "It changes side with the direction of the drag", "At the screen edge it slides along and never covers the pointer", settings=PLAIN | {"WindowDetection": 0})
def _(t):
    before = screen()
    t.app.capture()
    # Its other corner is never near the pointer, or its frame would count as the size.
    drag(600, 420, 900, 600, release=False)
    time.sleep(0.3)
    dark = darkness(before)
    true(f"it is darker outside ({dark:.2f})", dark < 0.9)
    box = label(before, (900, 600), dark)
    true(f"right and below for a drag to there: {box}", box and box[0] >= 905 and box[1] >= 605)
    move(300, 250), time.sleep(0.3)
    box = label(before, (300, 250), dark)
    true(f"left and above for a drag to there: {box}", box and box[2] <= 295 and box[3] <= 245)
    w, h = monitor()
    for x, y in ((w - 2, 600), (900, h - 2), (w - 2, h - 2), (1, 1), (1, 600)):
        move(x, y), time.sleep(0.3)
        box = label(before, (x, y), dark)
        true(f"it is on the screen at {x}, {y}: {box}", box and box[0] >= 1 and box[1] >= 1 and box[2] <= w - 1 and box[3] <= h - 1)
        true(f"it does not cover the pointer at {x}, {y}: {box}", not (box[0] <= x < box[2] and box[1] <= y < box[3]))
    # Back to nearly nothing. The drag goes on, so only the size decides.
    move(602, 422), time.sleep(0.3)
    same("the size at 2×2", label(before, (602, 422), dark), None)
    move(606, 426), time.sleep(0.3)
    true("the size at 6×6", label(before, (606, 426), dark))
    keys("esc")


# The magnifier

def lens_is_right(now, x, y, w, h):
    """Whether the 11×11 cells beside this pointer are the pixels around it."""
    left, top = x + 14, y + 14
    right = 0
    for row in range(11):
        for column in range(11):
            # The mark in the middle covers some.
            if row == 5 or column == 5:
                continue
            at_x, at_y = x - 5 + column, y - 5 + row
            inside = 0 <= at_x < w and 0 <= at_y < h
            wanted = pattern((at_x, at_y, at_x + 1, at_y + 1))[0, 0] if inside else numpy.zeros(3)
            cell = now[top + int((row * 10 + 5) * 112 / 110), left + int((column * 10 + 5) * 112 / 110)]
            right += abs(cell - wanted).max() <= 2
    return right


MAGNIFIER = {"ShowCaptureMagnifier": True, "ShowCrosshairGuides": False, "WindowDetection": 0}


@check("what the magnifier shows", "Outside the screen counts as black", "Shows 11×11 pixels", "Beyond the edge of the screen it shows black", settings=MAGNIFIER)
def _(t):
    w, h = monitor()
    before = screen()
    t.app.capture()
    # The colors of the page jump at 768 and 512, so one pixel beside it is seen.
    point_at(768, 512)
    now = pixels(screen())
    same("cells that are right in the middle of the page", lens_is_right(now, 768, 512, w, h), 100)
    point_at(1, 500)
    same("cells that are right at the edge", lens_is_right(pixels(screen()), 1, 500, w, h), 100)
    point_at(768, 512)
    changed = abs(pixels(screen((740, 490, 940, 690))) - pixels(before.crop((740, 490, 940, 690)))).max(axis=-1) > 20
    ys, xs = numpy.nonzero(changed)
    size = int(xs.max() - xs.min()) + 1, int(ys.max() - ys.min()) + 1
    true(f"its size {size}", 110 <= size[0] <= 116 and 110 <= size[1] <= 116)
    keys("esc")


def has_lens(before, x, y):
    area = (x + 16, y + 16, x + 122, y + 122)
    return differs(before.crop(area), screen(area), 20) > 0.5


@check("when the magnifier is shown", "Shown only in tools that need exact places", "Hidden over the bar and its menus", settings=MAGNIFIER)
def _(t):
    before = screen()
    t.app.capture()
    point_at(700, 600)
    true("with Rectangle", has_lens(before, 700, 600))
    # Below the bar and its tooltip.
    point_at(500, 38)
    true("beside the bar", has_lens(before, 500, 38))
    point_at(720, 40, 0.6)
    area = (740, 112, 836, 150)
    true("not over the bar", differs(before.crop(area), screen(area)) < 0.002)
    t.app.press("More tools")
    row = t.app.part("Ruler")
    x, y = row.right - 6, row.middle[1]
    point_at(x, y)
    area = (max(row.right, x + 14) + 12, y + 20, x + 120, y + 118)
    true("not over the menu", differs(before.crop(area), screen(area)) < 0.002)
    for name, shows in (("Line", True), ("Circle", True), ("Blur", True), ("Ruler", True), ("Draw", False), ("Step number", False), ("Text", False)):
        tool(t, name)
        point_at(500, 700)
        same(f"the magnifier with {name}", has_lens(before, 500, 700), shows)
    keys("esc"), keys("esc")


@check("the magnifier at the end of a straight line", "With Shift on a line, it shows where the line ends, not the pointer", settings=MAGNIFIER)
def _(t):
    t.app.capture()
    tool(t, "Line")
    # A line that is nearly level becomes level, so it ends 12 px above the pointer.
    drag(500, 500, 740, 512, held=("shift",), release=False)
    time.sleep(0.4)
    now = pixels(screen())
    w, h = monitor()

    def rows(at_x, at_y):
        """Cells left out of the line that show the pixels around this place, wherever the magnifier is."""
        best = 0
        for x in (740, at_x):
            for y in (512, at_y):
                left, top, right = x + 14, y + 14, 0
                for row in (0, 1, 9, 10):
                    for column in range(11):
                        wanted = pattern((at_x - 5 + column, at_y - 5 + row, at_x - 4 + column, at_y - 4 + row))[0, 0]
                        right += abs(now[top + int((row * 10 + 5) * 112 / 110), left + int((column * 10 + 5) * 112 / 110)] - wanted).max() <= 2
                best = max(best, right)
        return best

    ends = max(rows(x, 500) for x in range(738, 743))
    mouse_up(), key_up("shift")
    true(f"cells that show the end of the line: {ends} of 44", ends >= 38)
    same("cells that show the pointer", rows(740, 512) >= 38, False)
    keys("esc"), keys("esc")


# The crosshair

GUIDES = {"ShowCaptureMagnifier": False, "ShowCrosshairGuides": True, "WindowDetection": 0}
ALPHA = 150 / 255


def accents():
    """The accent of Windows, as dark and as light windows have it."""
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent") as key:
            colors = winreg.QueryValueEx(key, "AccentPalette")[0]
    except OSError:
        # Nobody chose one, so it is the blue of Windows.
        return [(76, 194, 255), (0, 95, 184), (0, 120, 212)]
    return [tuple(colors[n * 4:n * 4 + 3]) for n in range(7)]


def is_line(now, x, y, is_upright):
    """This pixel is not like those on both sides of it."""
    sides = (now[y, x - 1], now[y, x + 1]) if is_upright else (now[y - 1, x], now[y + 1, x])
    return all(abs(now[y, x] - side).max() > 24 for side in sides) and abs(sides[0] - sides[1]).max() < 24


@check("the crosshair", "1 px lines in the accent color across the whole capture screen", "A 5 px gap stays free around the pointer", "Not in the color picker", "Not over the bar", "Stays while dragging an area", settings=GUIDES)
def _(t):
    w, h = monitor()
    before = screen()
    old = pixels(before)
    t.app.capture()
    x, y = 420, 640
    point_at(x, y)
    now = pixels(screen())
    for at in (3, 130, 300, 630, 650, 900):
        true(f"the upright line at {at}", is_line(now, x, at, True))
    for at in (3, 200, 410, 430, 1000, w - 4):
        true(f"the level line at {at}", is_line(now, at, y, False))
    near = numpy.concatenate([now[y - 4:y + 5, x] - old[y - 4:y + 5, x], now[y, x - 4:x + 5] - old[y, x - 4:x + 5]])
    true("nothing at the pointer", abs(near).max() <= 2)
    true("a line right behind the gap", all((abs(now[at_y, at_x] - old[at_y, at_x]).max() > 10) for at_x, at_y in ((x, y - 7), (x, y + 7), (x - 7, y), (x + 7, y))))
    places = [(x, at) for at in range(200, 600, 40)]
    color = numpy.median([(now[at_y, at_x] - old[at_y, at_x] * (1 - ALPHA)) / ALPHA for at_x, at_y in places], axis=0)
    true(f"its color {color.round()} is one of {accents()}", any(abs(color - accent).max() <= 6 for accent in accents()))
    # On the bar there are none.
    point_at(960, 38)
    now = pixels(screen())
    true("no lines with the pointer on the bar", not is_line(now, 960, 700, True) and not is_line(now, 200, 38, False))
    drag(500, 400, 800, 700, release=False)
    time.sleep(0.3)
    now = pixels(screen())
    true("the lines during a drag", is_line(now, 800, 200, True) and is_line(now, 1300, 700, False))
    keys("esc")
    t.app.no_overlay()
    t.app.capture("color")
    point_at(x, y)
    now = pixels(screen())
    true("no lines in the color picker", not is_line(now, x, 200, True) and not is_line(now, 1000, y, False))
    keys("esc")


# Tooltips and the menu

SIDES = {0: "top", 1: "bottom", 2: "left", 3: "right"}


def bar_area(t):
    parts = [t.app.part(name) for name in ("Rectangle select", "Close")]
    return min(part.left for part in parts), min(part.top for part in parts), max(part.right for part in parts), max(part.bottom for part in parts)


for _side, _where in SIDES.items():
    @check(f"the menu and a tooltip with the bar at the {_where}", *(["Tooltips are below the bar, or above a bottom bar"] if _side < 2 else []), "The menu opens away from the bar, for each side it can be on", settings=PLAIN | {"CaptureDockSide": _side, "WindowDetection": 0})
    def _(t, side=_where):
        w, h = monitor()
        before = screen()
        t.app.capture()
        bar = bar_area(t)
        if side in ("top", "bottom"):
            part = t.app.part("OCR")
            point_at(*part.middle, 0.6)
            middle = part.middle[0]
            # On the side of the screen there is no place for one, so it has to be on the other.
            y = bar[3] + 12 if side == "top" else bar[1] - 40
            tip = (middle - 40, y, middle + 40, y + 28)
            true("the tooltip is beside the bar", differs(before.crop(tip), screen(tip)) > 0.3)
        t.app.press("More tools")
        rows = [t.app.part("Center select"), t.app.part("Ruler")]
        menu = min(row.left for row in rows), min(row.top for row in rows), max(row.right for row in rows), max(row.bottom for row in rows)
        away = {"top": menu[1] >= bar[3], "bottom": menu[3] <= bar[1], "left": menu[0] >= bar[2], "right": menu[2] <= bar[0]}[side]
        true(f"the menu {menu} is away from the bar {bar}", away)
        true(f"the menu {menu} is on the screen", menu[0] >= 8 and menu[1] >= 8 and menu[2] <= w - 8 and menu[3] <= h - 8)


@check("the More menu", "No tooltips while the More menu is open", "The chosen tool is marked in the menu", "Escape in the menu cancels the whole capture", settings=PLAIN | {"WindowDetection": 0})
def _(t):
    before = screen()
    t.app.capture()
    part = t.app.part("Rectangle select")
    tip = (part.middle[0] - 40, 72, part.middle[0] + 40, 96)
    point_at(*part.middle, 0.6)
    true("a tooltip without the menu", differs(before.crop(tip), screen(tip)) > 0.3)
    t.app.press("More tools")
    point_at(*part.middle, 0.8)
    true("no tooltip with the menu", differs(before.crop(tip), screen(tip)) < 0.002)

    def marks():
        """The rows with a mark in color at their left end."""
        found = []
        for name in ("Center select", "Curved arrow", "Line", "Blur", "Spotlight", "Ruler"):
            row = t.app.part(name)
            square = pixels(screen((row.left, row.middle[1] - 5, row.left + 12, row.middle[1] + 5)))
            if ((square.max(axis=-1) - square.min(axis=-1)) > 60).sum() >= 15:
                found.append(name)
        return found

    same("marked before one is chosen", marks(), [])
    t.app.press("Blur")
    t.app.press("More tools")
    move(300, 800), time.sleep(0.3)
    same("marked afterwards", marks(), ["Blur"])
    keys("esc")
    t.app.no_overlay(1.5)
    same("files", t.files(), [])


# The quick toolbar

BAR = "Capture"
QUICK = {"ToolHotkeys": {"_toolbar": [7, 0x39]}}
SHORTCUT = "ctrl+alt+shift+9"


def quick(t):
    keys(SHORTCUT)
    window = t.app.window(BAR)
    time.sleep(0.35)
    return window


def buttons(t):
    return [part for part in t.app.parts(BAR) if part.kind == "button" and part.is_shown]


def with_keyboard(t):
    return [part.name.split(" (")[0] for part in buttons(t) if part.has("keyboard")]


@check("the quick toolbar opens and closes", "The same shortcut closes it", "It does not open during a capture", "Escape closes it (UI/CaptureToolbarWindow.cs:62", "A click elsewhere closes it", settings=QUICK)
def _(t):
    for how in ("the shortcut", "Esc", "a click"):
        quick(t)
        if how == "the shortcut":
            keys(SHORTCUT)
        elif how == "Esc":
            keys("esc")
        else:
            click(400, 700)
        t.app.no_window(BAR, 2)
        time.sleep(0.4)
        same(f"windows after {how}", t.app.windows(), [])
    t.app.capture()
    keys(SHORTCUT)
    time.sleep(1)
    same("the toolbar during a capture", t.app.windows(BAR), [])
    true("the capture goes on", t.app.overlay())
    drag(*FREE)
    same("what was captured", place_of(t.picture()), FREE)


@check("the quick toolbar has no shortcut at first", "A shortcut shows a small window with the capture actions; no shortcut by default", fresh=True)
def _(t):
    keys(SHORTCUT)
    time.sleep(0.8)
    same("windows", t.app.windows(), [])
    # Any change writes all settings down.
    t.app.capture()
    drag(*FREE)
    time.sleep(1)
    same("its shortcut", (t.app.settings().get("ToolHotkeys") or {}).get("_toolbar", [0, 0])[1], 0)
    t.app.calm()
    t.app.start(QUICK)
    t.page.to_front()
    window = quick(t)
    true(f"a small window {window.size}", window.size[0] <= 780 and window.size[1] < 300)
    names = [part.name.split(" (")[0] for part in buttons(t)]
    for name in ("Rectangle select", "Freeform select", "Center select", "Fullscreen capture", "Active window", "Scroll capture", "Record", "OCR", "Color picker", "QR/Barcode", "Sticker"):
        true(f"{name} is in {names}", name in names)
    same("actions for drawing", [name for name in names if name in ("Arrow", "Text", "Blur")], [])


@check("the keyboard in the quick toolbar", "The first button has the keyboard", "Arrows and Tab go round the buttons", settings=QUICK)
def _(t):
    quick(t)
    names = [part.name.split(" (")[0] for part in sorted(buttons(t), key=lambda part: (part.top, part.left))]
    same("where the keyboard is first", with_keyboard(t), names[:1])
    for key, wanted in (("right", names[1]), ("tab", names[2]), ("left", names[1]), ("shift+tab", names[0]), ("left", names[-1]), ("right", names[0]), ("shift+tab", names[-1]), ("tab", names[0])):
        keys(key)
        time.sleep(0.15)
        same(f"after {key}", with_keyboard(t), [wanted])
    columns = len({part.left for part in buttons(t)})
    keys("down")
    time.sleep(0.15)
    same("after down", with_keyboard(t), [names[columns]])
    keys("up")
    time.sleep(0.15)
    same("after up", with_keyboard(t), [names[0]])
    keys("enter")
    wait("the first one starts", t.app.overlay)


@check("the order of the quick toolbar", "Actions follow the user's order", settings=QUICK | {"ToolbarToolOrderIds": ["sticker", "_record", "rect", "scan", "center"]})
def _(t):
    quick(t)
    names = [part.name.split(" (")[0] for part in sorted(buttons(t), key=lambda part: (part.top, part.left))]
    same("the first five", names[:5], ["Sticker", "Record", "Rectangle select", "QR/Barcode", "Center select"])


for _tools, _rows in ((["rect"], [3, 2]), (["rect", "free", "center", "ocr", "picker"], [3, 3, 3])):
    @check(f"rows of the quick toolbar with {len(_tools) + 4} buttons", "The last row is as full as it can be", settings=QUICK | {"EnabledTools": _tools})
    def _(t, rows=_rows):
        quick(t)
        found = {}
        for part in buttons(t):
            found.setdefault(part.top, []).append(part)
        same("buttons in each row", [len(found[top]) for top in sorted(found)], rows)


@check("Fullscreen in the quick toolbar", "Its Fullscreen uses the screen as it was before it opened, when there is no delay", settings=QUICK)
def _(t):
    window = quick(t)
    left, top, right, bottom = window.area
    true("the toolbar covers the page", differs(screen(window.area), Image.fromarray(pattern(window.area).astype(numpy.uint8))) > 0.5)
    t.app.press("Fullscreen capture", window=BAR)
    picture = t.picture()
    same("the size", picture.size, monitor())
    # The page has a title at the top, the rest of it is the pattern.
    below = (left, max(top, 60), right, bottom)
    same("the page where the toolbar was", place_of(picture.crop(below)), below)


# The active window

ERROR = "Capture error"


def takes_active(t, *windows, count=1):
    with Windows(*windows) as opened:
        bring(opened.handles[0])
        t.app.run("window")
        return t.picture(count=count)


@check("the active window at the edge of the screen", "Only the part on the screen is taken", "Games without a title work", settings=PLAIN)
def _(t):
    w, h = monitor()
    picture = takes_active(t, {"area": (w - 250, h - 180, w + 150, h + 120)})
    same("the part on the screen", (picture.size, picture.convert("RGB").getpixel((100, 50))), ((250, 180), (200, 60, 20)))
    picture = takes_active(t, {"area": (-150, 300, 250, 600)}, count=2)
    same("the part at the left", picture.size, (250, 300))
    picture = takes_active(t, {"title": "", "color": (10, 180, 30)}, count=3)
    same("one without a title", (picture.size, picture.convert("RGB").getpixel((100, 50))), ((400, 300), (10, 180, 30)))


@check("an active window with only blanks as its title", settings=PLAIN)
def _(t):
    same("its size", takes_active(t, {"title": "   "}).size, (400, 300))


@check("active windows that cannot be taken", "A window outside the screen gives an \"out of bounds\" error", "A minimized window gives an error", "A hidden window or one on another desktop gives an error", "A window that is not a normal one gives an error", settings=PLAIN, errors=True)
def _(t):
    for window, why in (({"area": (-3000, 300, -2600, 600)}, "out of bounds"), ({"style": "normal", "show": 7}, "minimized"), ({"show": 0}, "hidden or on another desktop"),
                        ({"cloaked": True}, "hidden or on another desktop"), ({"more": TOOL}, "not a regular capturable window")):
        with Windows(window) as windows:
            bring(windows.handles[0])
            t.app.run("window")
            text = t.app.message(ERROR)
            true(f"{why!r} is in {text!r}", why in text)
            same("files", t.files(), [])
            true("the message goes away", t.app.calm())
        t.page.to_front()
    # And a usual one still works afterwards.
    same("a usual one", takes_active(t, {}).size, (400, 300))


# OddSnap's own windows

def start_as_usual(t, settings):
    """base.py starts it so that pictures of the screen have the capture screen. Here it is as people have it."""
    t.app.start(settings)
    t.app.stop()
    t.app.process = subprocess.Popen([t.app.program], env={name: value for name, value in os.environ.items() if name != "ODDSNAP_IN_PICTURES"})
    wait("it answers", lambda: t.app.tray_window() and t.app.answers(), 20)
    time.sleep(0.7)
    t.page.to_front()


def keeps_out(window):
    how = wintypes.DWORD()
    user32.GetWindowDisplayAffinity(wintypes.HWND(window.handle), ctypes.byref(how))
    return how.value == 0x11


@check("the capture screen in captures of others", "The capture screen is left out of other captures", "The bar is left out of captures")
def _(t):
    try:
        start_as_usual(t, {})
        with Windows({"area": (500, 250, 1100, 700)}):
            before = screen()
            t.app.capture()
            point_at(700, 500, 0.6)
            overlay = t.app.overlay()
            same("it is on top", win32gui.GetAncestor(win32gui.WindowFromPoint((960, 38)), 2), overlay.handle)
            true("Windows leaves it out", keeps_out(overlay))
            now = screen()
            # The clock is not in these.
            same("what is new around the bar", differs(before.crop((500, 0, 1400, 240)), now.crop((500, 0, 1400, 240)), 3), 0.0)
            same("what is new on the page", differs(before.crop((0, 240, 1900, 1000)), now.crop((0, 240, 1900, 1000)), 3), 0.0)
            keys("esc")
    finally:
        t.app.stop()


@check("OddSnap's windows in captures, with the setting off", "With that setting off, they are left out")
def _(t):
    try:
        for shows in (True, False):
            start_as_usual(t, {"ShowOddSnapUiInScreenshots": shows})
            shutil.rmtree(CAPTURES, ignore_errors=True)
            before = screen()
            # A preview of a capture, and the quick toolbar, are open at the same time.
            t.app.capture()
            drag(*FREE)
            t.app.no_overlay()
            t.file()
            preview = wait("the preview", lambda: [window for window in t.app.windows() if window.size[0] > 100], 8)[0]
            t.app.run("toolbar")
            bar = t.app.window(BAR)
            time.sleep(0.6)
            now = screen()
            for name, window in (("the preview", preview), ("the toolbar", bar)):
                share = differs(before.crop(window.area), now.crop(window.area), 3)
                true(f"{name} is {'in' if shows else 'not in'} a picture of the screen ({share:.3f})", share > 0.3 if shows else share == 0)
            t.app.calm()
    finally:
        t.app.stop()
