"""More of captures: starting and waiting, the keys of the tools, what the bar has and where it is, center and freeform,
changing an area first, the last region, the pointer in pictures, the flash, codes, and what is done with a picture."""
import threading

from base import *

# Their tools, without their checks. They are forgotten again, so their own part still brings its checks.
BEFORE, THERE = len(CHECKS), set(sys.modules)
from part_capture import FREE, take, tool
from part_overlay import AREA, MENU, PLAIN, Windows, bring, clicked, darkness, is_lit, is_untouched, label, lens_is_right, point_at
from part_reading import CODES, LONG_QR, LONG_TEXT, QR, QR_TEXT, HeldClipboard, Shown, code_picture, scan
from part_recording import record, stop
del CHECKS[BEFORE:]
for _name in set(sys.modules) - THERE:
    if _name.startswith("part_"):
        del sys.modules[_name]

RED, GREEN = (200, 60, 20), (10, 180, 30)
# Of its own, because the others here use the same functions in another way.
look32, gdi32 = ctypes.WinDLL("user32"), ctypes.WinDLL("gdi32")
# These two have no letter of their own on every keyboard, so here are the numbers of the keys.
KEYS.setdefault("=", 0xBB)
KEYS.setdefault("\\", 0xDC)


def on_page(area):
    return Image.fromarray(pattern(area).astype("uint8"))


def plain(name):
    return name.split(" (")[0].strip()


def names(t):
    """The buttons of the bar and of its menu, along the bar."""
    found = [part for part in t.app.parts("OddSnap") if part.is_shown and part.kind == "button"]
    upright = len(found) > 3 and len({part.left for part in found}) == 1
    return [plain(part.name) for part in sorted(found, key=lambda part: part.top if upright else part.left)]


def bar_names(t):
    move(300, 800)
    return names(t)


def menu_names(t):
    """What More tools has, and nothing else."""
    there = names(t)
    t.app.press("More tools")
    everything = names(t)
    for name in there:
        everything.remove(name)
    return everything


def chosen(t):
    return [plain(part.name) for part in t.app.parts("OddSnap") if part.is_shown and part.has("on") and plain(part.name) in ALL_TOOLS]


def takes_all(t, count=1):
    same("everything is taken", t.picture(count=count).size, monitor())


def one_color(picture):
    """The only color in it, or None."""
    colors = picture.convert("RGB").getcolors(4)
    return colors[0][1] if colors and len(colors) == 1 else None


# Starting

@check("nothing else starts during a capture", "Only one capture runs at a time (App/App.Capture.cs:17")
def _(t):
    t.app.capture()
    for how in ("fullscreen", "window", "last", "capture"):
        t.app.run(how)
    time.sleep(1)
    w, h = monitor()
    same("capture screens", len([one for one in t.app.windows("OddSnap") if one.size[0] >= w and one.size[1] >= h]), 1)
    same("files", t.files(), [])
    take(t)
    same("the one that was open", place_of(t.picture()), FREE)
    time.sleep(1)
    same("files afterwards", len(t.files()), 1)


@check("nothing else starts while one waits", settings={"CaptureDelaySeconds": 3})
def _(t):
    t.app.run("fullscreen")
    t.app.run("window")
    keys("alt+shift+s")
    t.picture()
    time.sleep(4)
    same("capture screens", t.app.overlay(), None)
    same("files", len(t.files()), 1)


@check("the name of the program in front", "Remembers the name of the program in front, for file names", settings={"FileNameTemplate": "of {process} {w}x{h}"})
def _(t):
    t.app.capture()
    take(t)
    program = Path(win32process.GetModuleFileNameEx(win32api.OpenProcess(0x0410, False, win32process.GetWindowThreadProcessId(t.page.window)[1]), 0)).stem
    same("the name of the file", t.file().name.lower(), f"of {program} 320x180.png".lower())


@check("only some have a shortcut at first", "Fullscreen, active window, center, scan, sticker and scrolling have no shortcut by default", fresh=True)
def _(t):
    own = {"HotkeyKey": 0x53, "FullscreenHotkeyKey": 0, "ActiveWindowHotkeyKey": 0, "CenterHotkeyKey": 0, "ScanHotkeyKey": 0, "StickerHotkeyKey": 0, "ScrollCaptureHotkeyKey": 0}
    # Any change writes all settings down.
    t.app.capture()
    take(t)
    wait("they are written", lambda: "FullscreenHotkeyKey" in t.app.settings(), 5)
    now = t.app.settings()
    same("the keys", {name: now[name] for name in own}, own)


@check("Esc right before the shortcut", "Escape pressed before the shortcut does not cancel the new capture")
def _(t):
    for n in range(4):
        keys("esc", pause=0.02)
        keys("alt+shift+s", pause=0.02)
        wait("the capture screen", t.app.overlay)
        time.sleep(0.6)
        true("it stays open", t.app.overlay())
        take(t, (300 + n * 20, 300, 500, 400))
        same("where", place_of(t.picture(count=n + 1)), (300 + n * 20, 300, 500, 400))


@check("the last tool is remembered", "The last used mode (Rectangle, Center or Freeform) is remembered")
def _(t):
    for n, (name, number) in enumerate((("Center select", 22), ("Freeform select", 1), ("Rectangle select", 0))):
        t.app.capture("capture")
        tool(t, name)
        if number == 1:
            triangle()
            t.app.no_overlay()
        else:
            take(t, (900, 500, 1000, 560))
        t.file(count=n + 1)
        wait(f"the settings say {number} for {name}", lambda: t.app.settings().get("LastCaptureMode", 0) == number, 4)


# Waiting

def is_open_after(t, *how):
    """Seconds until the capture screen is there."""
    began = time.time()
    t.app.run(*how, wait_for=False)
    wait("the capture screen", t.app.overlay, 14, 0.05)
    return time.time() - began


@check("which delays there are", "Delay is off by default; only 3, 5 or 10 seconds are allowed, anything else means none", fresh=True)
def _(t):
    for delay in (None, 4, 60, 3, 5, 10):
        t.app.start({} if delay is None else {"CaptureDelaySeconds": delay})
        took = is_open_after(t, "capture")
        wanted = delay if delay in (3, 5, 10) else 0
        true(f"{took:.1f} seconds with a delay of {delay}", wanted - 0.2 <= took < wanted + 2.2)
        keys("esc")
        t.app.no_overlay()


@check("the countdown is not in the picture", "The countdown message closes just before the picture", settings={"CaptureDelaySeconds": 3})
def _(t):
    left, top, right, bottom = work_area()
    corner = (right - 700, 200, right - 5, bottom - 5)
    t.app.run("fullscreen")
    wait("the countdown", lambda: any("Capturing in" in title for title, _ in t.app.messages()), 3, 0.02)
    true("it covers the page there", differs(screen(corner), on_page(corner)) > 0.005)
    same("what is in the picture there", place_of(t.picture().crop(corner)), corner)


@check("the active window and the last region wait too", "Delay works for the active window shortcut", "Delay works for the last region shortcut",
       settings=PLAIN | {"CaptureDelaySeconds": 3, "LastCaptureRegionX": 300, "LastCaptureRegionY": 300, "LastCaptureRegionWidth": 320, "LastCaptureRegionHeight": 180})
def _(t):
    began = time.time()
    t.app.run("last")
    time.sleep(1.5)
    same("files after a moment", t.files(), [])
    same("the last region", place_of(t.picture()), FREE)
    true("it waited", time.time() - began > 2.8)
    t.app.calm()
    with Windows({}) as windows:
        t.page.to_front()
        began = time.time()
        t.app.run("window")
        # The one that is in front at the end counts.
        bring(windows.handles[0])
        same("files before the end", len(t.files()), 1)
        picture = t.picture(count=2)
        true("it waited", time.time() - began > 2.8)
    same("the window", (picture.size, one_color(picture)), ((400, 300), RED))


@check("scrolling does not wait", "Scrolling capture ignores the delay", settings={"CaptureDelaySeconds": 10})
def _(t):
    true("it is open at once", is_open_after(t, "scroll") < 3)
    keys("esc")
    t.app.no_overlay()


@check("Active window on the bar waits again", "Active window chosen on the bar waits the delay again", settings=PLAIN | {"CaptureDelaySeconds": 3})
def _(t):
    with Windows({}) as windows:
        bring(windows.handles[0])
        is_open_after(t, "capture")
        time.sleep(0.4)
        tool(t, "Active window")
        t.app.no_overlay()
        began = time.time()
        time.sleep(1.8)
        same("files after 1.8 seconds", t.files(), [])
        picture = t.picture()
        true(f"after {time.time() - began:.1f} seconds", time.time() - began > 2.3)
    same("the window", (picture.size, one_color(picture)), ((400, 300), RED))


# The capture screen as a window

@check("an open menu stays in the picture", "The screen is frozen before the capture screen shows, so open menus stay in the picture", settings=PLAIN | {"WindowDetection": 0})
def _(t):
    with Windows({"area": (500, 250, 1100, 700), "color": GREEN}) as windows:
        bring(windows.handles[0])
        win32gui.PostMessage(windows.handles[0], MENU, 700, 350)
        menu = wait("the menu", lambda: [window for window in windows_of(windows.process.pid) if window.kind == "#32768"])[0]
        time.sleep(0.5)
        left, top, right, bottom = menu.area
        inside = (left + 4, top + 4, right - 12, bottom - 12)
        before = screen(inside)
        true("the menu has something else than the window", one_color(before) is None)
        # Not with the keys: Alt closes a menu.
        t.app.capture("capture")
        move(300, 800)
        take(t, inside)
        true("the picture is the menu as it was", is_like(t.picture(), before, 2))
        keys("esc")


@check("the capture screen is no program to switch to", "It is not in the taskbar (Capture/RegionOverlayForm.cs:482", "It is not in Alt+Tab (Capture/RegionOverlayForm.Lifecycle.cs:737")
def _(t):
    t.app.capture()
    more = win32gui.GetWindowLong(t.app.overlay().handle, win32con.GWL_EXSTYLE)
    true(f"Windows leaves a tool window out of both ({more:#x})", more & win32con.WS_EX_TOOLWINDOW)
    same("and it does not ask to be there", more & win32con.WS_EX_APPWINDOW, 0)


class Above:
    """The window that was in front wants to be on top of the capture screen, again and again, as a game does it."""

    def __enter__(self):
        return self.window

    def __exit__(self, *_):
        win32gui.SetWindowPos(self.window, win32con.HWND_NOTOPMOST, 0, 0, 0, 0, win32con.SWP_NOMOVE | win32con.SWP_NOSIZE | win32con.SWP_NOACTIVATE)


def is_above_again(t):
    top = lambda: win32gui.GetAncestor(win32gui.WindowFromPoint((800, 450)), 2)
    overlay = t.app.overlay().handle
    same("what is on top", top(), overlay)
    above = Above()
    above.window = t.page.window
    try:
        for _ in range(3):
            win32gui.SetWindowPos(above.window, win32con.HWND_TOPMOST, 0, 0, 0, 0, win32con.SWP_NOMOVE | win32con.SWP_NOSIZE | win32con.SWP_NOACTIVATE)
            wait("the capture screen is above it", lambda: top() == overlay, 1, 0.03)
    except BaseException:
        above.__exit__()
        raise
    return above


@check("another window comes above the capture screen", "It stays above a game that puts itself on top, checked every 100 ms")
def _(t):
    t.app.capture()
    with is_above_again(t):
        take(t)
        same("what is captured", place_of(t.picture()), FREE)


@check("another window takes the keyboard", "It takes the keyboard back when another window grabs it")
def _(t):
    with Windows({}) as windows:
        t.app.capture()
        overlay = t.app.overlay().handle
        same("who has it first", front(), overlay)
        for _ in range(2):
            user32.keybd_event(0x87, 0, 0, 0)
            user32.keybd_event(0x87, 0, 2, 0)
            user32.SetForegroundWindow(windows.handles[0])
            wait("the capture screen has it again", lambda: front() == overlay, 2, 0.05)
            time.sleep(0.3)
        keys("a")
        wait("a key works", lambda: chosen(t) == ["Arrow"], 3)


def pointer_is(number):
    return win32gui.GetCursorInfo()[1] == user32.LoadCursorW(None, number)


CROSS, FALLING, RISING, SIDEWAYS, UP_AND_DOWN, ALL_WAYS = 32515, 32642, 32643, 32644, 32645, 32646


@check("the pointer is a cross", "Pointer is a cross (Capture/RegionOverlayForm.cs:491")
def _(t):
    move(700, 500)
    time.sleep(0.2)
    same("a cross before", pointer_is(CROSS), False)
    t.app.capture()
    move(720, 520)
    wait("a cross", lambda: pointer_is(CROSS), 2)


# Choosing

@check("a window that is pressed", "Pressing on a window and letting go outside it takes the whole screen", "The window stays lit while the button is down", settings=PLAIN)
def _(t):
    with Windows({}):
        before = screen()
        t.app.capture()
        point_at(998, 450)
        true("it is outlined", is_lit(before, AREA))
        mouse_down()
        time.sleep(0.4)
        true("it is still light while the button is down", is_lit(before, AREA))
        # 3 pixels are still a click.
        move(1001, 450)
        mouse_up()
        t.app.no_overlay()
        takes_all(t)


@check("center with Shift", "Shift makes it square (Capture/RegionOverlayForm.Input.Helpers.cs:57", "Shift squares and Center select do not get that extra pixel", settings=PLAIN)
def _(t):
    t.app.capture()
    tool(t, "Center select")
    take(t, (900, 500, 1000, 540), held=("shift",))
    same("where", place_of(t.picture()), (800, 400, 1000, 600))
    # To the last pixel of the screen, where a rectangle gets one more.
    w, h = monitor()
    t.app.capture()
    tool(t, "Center select")
    take(t, (w - 200, 500, w - 1, 600))
    same("from the middle to the edge", place_of(t.picture(count=2)), (w - 399, 400, w - 1, 600))
    t.app.capture()
    take(t, (w - 201, 400, w - 1, 450), held=("shift",))
    same("a square at the edge", place_of(t.picture(count=3)), (w - 201, 400, w - 1, 600))


@check("center at the edge of the screen", "It stays inside the screen and keeps its shape", settings=PLAIN | {"CenterSelectionAspectRatio": 2})
def _(t):
    # 16:9 around a point that is 80 pixels from the left edge.
    t.app.capture()
    tool(t, "Center select")
    take(t, (80, 500, 700, 520))
    left, top, right, bottom = place_of(t.picture())
    true(f"from {left} to {right}, so around 80", 0 <= left <= 1 and left + right == 160)
    true(f"{top} to {bottom} is 16:9 around 500", abs((bottom - top) - 90) <= 2 and abs((top + bottom) / 2 - 500) <= 1)


@check("center outlines no window", "No window is outlined (Capture/RegionOverlayForm.Input.Tools.cs:247", settings=PLAIN)
def _(t):
    with Windows({}):
        before = screen()
        t.app.capture()
        point_at(800, 450)
        true("with Rectangle it is", is_lit(before, AREA))
        tool(t, "Center select")
        point_at(800, 450)
        true("with Center nothing is", is_untouched(before))


@check("when freeform gets dark", "It gets dark around it from 4 points and 14×14 px", settings=PLAIN)
def _(t):
    before = screen()
    t.app.capture()
    tool(t, "Freeform select")
    move(700, 500), mouse_down()
    for x, y in ((708, 500), (708, 510), (700, 510), (705, 504)):
        move(x, y)
    time.sleep(0.3)
    share = darkness(before)
    true(f"many points that are 13 pixels wide at most ({share:.2f})", share > 0.98)
    move(730, 540)
    time.sleep(0.3)
    share = darkness(before)
    true(f"and larger ({share:.2f})", share < 0.9)
    keys("esc")
    mouse_up()
    t.app.no_overlay()
    t.app.capture()
    tool(t, "Freeform select")
    move(700, 500), mouse_down()
    move(730, 540)
    time.sleep(0.3)
    share = darkness(before)
    true(f"large, but with 3 points at most ({share:.2f})", share > 0.98)
    move(700, 560), move(690, 530)
    time.sleep(0.3)
    share = darkness(before)
    true(f"and with more ({share:.2f})", share < 0.9)
    keys("esc")
    mouse_up()


@check("a freeform line and a click", "Less than 3 px wide or tall does nothing (Capture/RegionOverlayForm.Tools.cs:17", "A plain click takes the whole capture screen")
def _(t):
    t.app.capture()
    tool(t, "Freeform select")
    drag(600, 500, 800, 500)
    time.sleep(0.6)
    true("still open after a flat line", t.app.overlay())
    same("files", t.files(), [])
    # A click where the mouse slips goes around nothing, so it is no picture of nothing.
    drag(600, 500, 606, 504)
    time.sleep(0.6)
    true("still open after a click that slipped", t.app.overlay())
    same("files", t.files(), [])
    click(700, 600)
    t.app.no_overlay()
    takes_all(t)


def triangle():
    move(600, 300), mouse_down()
    for x, y in ((800, 600), (400, 600)):
        fx, fy = win32api.GetCursorPos()
        for n in range(1, 13):
            move(fx + (x - fx) * n / 12, fy + (y - fy) * n / 12)
    mouse_up()


@check("freeform is no last region, and is not changed first", "A freeform capture is not remembered as the last region", "\"Adjust before capture\" does not apply to it", settings={"AdjustScreenshotArea": True})
def _(t):
    # Started again, because the last region of another check would still be there.
    t.app.start({"AdjustScreenshotArea": True, "LastCaptureRegionWidth": 0})
    t.app.capture()
    tool(t, "Freeform select")
    triangle()
    t.app.no_overlay(2)
    true("the picture is a triangle", t.picture().convert("RGBA").getpixel((2, 2))[3] == 0)
    t.app.calm()
    t.app.run("last")
    t.app.message("No previous region")
    same("files", len(t.files()), 1)


@check("the last region is cut to the screen", "It is cut to the monitors that are there now", "Parts of an area beyond the desktop are cut off", "Fully off-screen counts as none", settings=PLAIN)
def _(t):
    w, h = monitor()
    region = lambda x, y, wide, high: PLAIN | {"LastCaptureRegionX": x, "LastCaptureRegionY": y, "LastCaptureRegionWidth": wide, "LastCaptureRegionHeight": high}
    for n, (area, wanted) in enumerate((((w - 200, 300, 500, 180), (w - 200, 300, w, 480)), ((-100, 300, 400, 180), (0, 300, 300, 480)))):
        t.app.start(region(*area))
        t.page.to_front()
        t.app.run("last")
        same("where", place_of(t.picture(count=n + 1)), wanted)
    for area in ((w + 50, 300, 400, 180), (300, -900, 400, 180)):
        t.app.start(region(*area))
        t.app.run("last")
        t.app.message("No previous region")
        same("files", len(t.files()), 2)


# Changing the area first

ADJUST = PLAIN | {"AdjustScreenshotArea": True, "WindowDetection": 0}


def adjusting(t, area=FREE):
    t.app.capture()
    drag(*area)
    return t.app.part("Capture")


def result(t, count=1):
    keys("enter")
    t.app.no_overlay()
    return t.picture(count=count)


@check("which ways to choose can be changed", "Works for Rectangle and Center, a clicked window or the whole screen too", settings=PLAIN | {"AdjustScreenshotArea": True})
def _(t):
    t.app.capture()
    tool(t, "Center select")
    drag(900, 500, 1000, 560)
    t.app.part("Capture")
    keys("right")
    same("center", place_of(result(t)), (801, 440, 1001, 560))
    with Windows({}):
        t.app.capture()
        point_at(800, 450)
        click(800, 450)
        t.app.part("Capture")
        keys("shift+left")
        picture = result(t, 2)
        same("a window", (picture.size, one_color(picture)), ((399, 300), RED))
    t.app.start(ADJUST)
    t.page.to_front()
    t.app.capture()
    click(700, 500)
    t.app.part("Capture")
    keys("shift+up")
    same("the whole screen", result(t, 3).size, (monitor()[0], monitor()[1] - 1))


@check("what is read is not changed first", "Text, Scan and Sticker skip it", settings=ADJUST)
def _(t):
    for name, title in (("OCR", "OCR"), ("QR/Barcode", "Scan"), ("Sticker", "Sticker setup needed")):
        # Without anything that looks like a text.
        with Shown(t, Image.new("RGB", (500, 300), (180, 200, 190))) as shown:
            t.app.capture()
            tool(t, name)
            drag(*shown.place)
            t.app.no_overlay(2)
        t.app.message(title, 20)
        t.app.calm()


def handles_are(area, middles):
    """Handles at the four corners, and in the middle of the sides or not."""
    left, top, right, bottom = area
    move(300, 900)
    time.sleep(0.3)
    seen = pixels(screen())
    # The light color of a handle, right inside of the area.
    has = lambda spots: [bool((seen[y - 1:y + 2, x - 1:x + 2].min(axis=-1) > 235).all()) for x, y in spots]
    x, y = left + (right - left) // 2, top + (bottom - top) // 2
    same("handles at the corners", has([(left + 1, top + 1), (right - 2, top + 1), (left + 1, bottom - 2), (right - 2, bottom - 2)]), [True] * 4)
    same(f"in the middle of the sides of {right - left} × {bottom - top}", has([(x, top + 1), (x, bottom - 2), (left + 1, y), (right - 2, y)]), [middles] * 4)
    same("a quarter along the side", has([(left + (right - left) // 4 + 2, top + 1)]), [False])


@check("the handles", "Handles are at the corners, and in the middle of sides that are long enough", settings=ADJUST)
def _(t):
    for area, middles in ((FREE, True), ((900, 600, 965, 665), False), ((900, 600, 966, 666), True)):
        adjusting(t, area)
        handles_are(area, middles)
        keys("esc")
        t.app.no_overlay()


@check("where a handle can be grabbed", "Handles can be grabbed within 11 px of the edge", settings=ADJUST)
def _(t):
    left, top, right, bottom = FREE
    for n, (start, wanted) in enumerate((((right + 10, bottom + 10), (left, top, right + 40, bottom + 30)), ((right - 10, bottom - 10), (left, top, right + 40, bottom + 30)), ((left - 10, 390), (left + 40, top, right, bottom)),
                                         ((right - 12, bottom - 12), (left + 40, top + 30, right + 40, bottom + 30)), ((right + 12, bottom + 12), (right + 12, bottom + 12, right + 52, bottom + 42)))):
        adjusting(t)
        drag(*start, start[0] + 40, start[1] + 30)
        same(f"dragged from {start}", place_of(result(t, n + 1)), wanted)


@check("the pointer says what a drag does", "The pointer shows what a drag will do", settings=ADJUST)
def _(t):
    left, top, right, bottom = FREE
    adjusting(t)
    for (x, y), number in (((left, top), FALLING), ((right, bottom), FALLING), ((right, top), RISING), ((left, bottom), RISING), ((left, 390), SIDEWAYS), ((right, 390), SIDEWAYS),
                           ((460, top), UP_AND_DOWN), ((460, bottom), UP_AND_DOWN), ((460, 390), ALL_WAYS), ((900, 700), CROSS)):
        move(x, y)
        wait(f"the pointer {number} at {x}, {y}", lambda: pointer_is(number), 1.5, 0.05)


@check("the smallest area", "It can't get smaller than 16 px, unless it already was", settings=ADJUST)
def _(t):
    left, top, right, bottom = FREE
    adjusting(t)
    drag(right, bottom, left - 100, top - 100)
    same("from the right bottom", place_of(result(t)), (left, top, left + 16, top + 16))
    adjusting(t)
    drag(left, top, right + 100, bottom + 100)
    same("from the left top", place_of(result(t, 2)), (right - 16, bottom - 16, right, bottom))
    adjusting(t, (700, 500, 710, 508))
    drag(710, 508, 640, 440)
    same("one that was smaller", place_of(result(t, 3)), (700, 500, 710, 508))


@check("the area stays on the screen", "It stays inside the capture screen", settings=ADJUST)
def _(t):
    w, h = monitor()
    adjusting(t)
    drag(460, 390, 20, 390)
    same("to the left", place_of(result(t)), (0, 300, 320, 480))
    adjusting(t, (w - 400, 300, w - 80, 480))
    drag(w - 240, 390, w - 5, 390)
    same("to the right", place_of(result(t, 2)), (w - 320, 300, w, 480))
    adjusting(t, (w - 400, 300, w - 80, 480))
    keys(*["right"] * 85, pause=0.01)
    same("with the keys", place_of(result(t, 3)), (w - 320, 300, w, 480))


@check("keys that do nothing while the area is changed", "Other keys do nothing (Capture/RegionOverlayForm.Adjust.cs:115", settings=ADJUST)
def _(t):
    adjusting(t)
    move(460, 390)
    keys("a", "1", "t", "space", "tab", "delete", "back", "home", "ctrl+z", "f5")
    time.sleep(0.4)
    true("it still waits", t.app.overlay() and t.app.find("Capture"))
    same("where", place_of(result(t)), FREE)


@check("Esc while the area is changed", "Escape cancels (Capture/RegionOverlayForm.Input.Keyboard.cs:29", settings=ADJUST)
def _(t):
    adjusting(t)
    keys("esc")
    t.app.no_overlay(2)
    time.sleep(0.8)
    same("files", t.files(), [])
    same("the clipboard", clipboard_kinds(), [])


@check("the small bar while the area is changed", "The size on the bar updates while dragging", "The bar moves beside the area when the drag ends", settings=ADJUST)
def _(t):
    button = adjusting(t)
    left, top, right, bottom = FREE
    said = (button.left - 90, button.top, button.left - 6, button.bottom)
    before = screen(said)
    move(right, bottom), mouse_down()
    move(right + 7, bottom + 3)
    time.sleep(0.3)
    true("other numbers", differs(before, screen(said)) > 0.01)
    move(right, bottom)
    time.sleep(0.3)
    true("the same numbers again", is_like(before, screen(said), 2))
    mouse_up()
    move(460, 390), mouse_down()
    move(660, 590)
    time.sleep(0.3)
    same("where the bar is during the drag", t.app.part("Capture").area, button.area)
    mouse_up()
    time.sleep(0.3)
    there = t.app.part("Capture")
    same("how far it went at the end", (there.left - button.left, there.top - button.top), (200, 200))


@check("the lens goes when the area is chosen", "It closes when the area is chosen", settings=ADJUST | {"ShowCaptureMagnifier": True})
def _(t):
    w, h = monitor()
    t.app.capture()
    drag(*FREE, release=False)
    time.sleep(0.3)
    x, y = FREE[2:]
    # The size is below the pointer, so the lens can be anywhere beside it.
    beside = (x + 14, y + 14, x + 200, y + 200)
    old = pattern(beside)
    is_dark = lambda: float((abs(pixels(screen(beside)) - old * numpy.median(pixels(screen(beside))[old > 120] / old[old > 120])).max(axis=-1) > 12).mean())
    true("something is there while dragging", is_dark() > 0.2)
    mouse_up()
    t.app.part("Capture")
    time.sleep(0.3)
    same("what is there afterwards", round(is_dark(), 2), 0)


# The keys

LABELS = ("Select", "Arrow", "Curved arrow", "Text", "Highlight", "Blur", "Step number", "Draw", "Line", "Ruler", "Magnifier", "Rectangle", "Circle", "Emoji", "Eraser")
DRAWING = ["select", "arrow", "curvedArrow", "line", "rectShape", "circleShape", "draw", "text", "step", "emoji", "highlight", "blackout", "blur", "spotlight", "magnifier", "eraser", "cutout", "ruler"]


@check("the number keys choose tools", "Drawing tools have keys 1-9, 0, -, =, [, ] and \\ by default",
       "Order of those keys: select, arrow, curved arrow, text, highlight, blur, step, draw, line, ruler, magnifier, rectangle, circle, emoji, eraser", settings=PLAIN | {"ToolbarPinnedToolIds": DRAWING})
def _(t):
    wrong = []
    for key, name in zip("1234567890-=[]\\", LABELS):
        # Each on a new screen: the tool of the key before could open something.
        t.app.capture()
        keys(key)
        if not wait_or_not(lambda: chosen(t) == [name], 2):
            wrong.append((key, name, chosen(t)))
        t.app.calm()
        t.app.no_overlay()
    same("keys that choose something else", wrong, [])


@check("letters and other keys of tools", "Letters work only for drawing tools, not for capture tools", settings=PLAIN | {"ToolbarPinnedToolIds": DRAWING})
def _(t):
    t.app.capture()
    keys("o")
    wait("O is Circle", lambda: chosen(t) == ["Circle"], 3)
    # C chooses Rectangle select in the editor, and P, F and the like are nothing.
    for key in ("c", "p", "f", "q", "z"):
        keys(key)
    time.sleep(0.3)
    same("after letters that are none here", chosen(t), ["Circle"])
    keys("v")
    wait("V is Select", lambda: chosen(t) == ["Select"], 3)


OWN = PLAIN | {"ToolbarPinnedToolIds": DRAWING, "ToolHotkeys": {"line": [0, 0x41], "blur": [2, 0x42], "circleShape": [4, 0x51], "rectShape": [1, 0x51]}}


@check("own keys of tools", "A key the user set wins over a letter", "Keys can have Ctrl, Alt or Shift", settings=OWN)
def _(t):
    t.app.capture()
    for key, name in (("a", "Line"), ("ctrl+b", "Blur"), ("shift+q", "Circle"), ("alt+q", "Rectangle"), ("a", "Line"), ("q", "Line"), ("2", "Arrow")):
        keys(key)
        wait(f"{key} is {name}", lambda: chosen(t) == [name], 3)


@check("a tool that is off has no key", "A tool that is turned off has no key",
       settings=PLAIN | {"EnabledTools": ["select", "rect", "line"], "CutOutToolIntroduced": True, "BlackoutToolIntroduced": True, "SpotlightToolIntroduced": True})
def _(t):
    t.app.capture()
    keys("2", "a", "4", "t")
    time.sleep(0.3)
    same("after keys of tools that are off", chosen(t), ["Rectangle select"])
    keys("9")
    time.sleep(0.3)
    drag(400, 400, 600, 500)
    keys("enter")
    take(t, (380, 380, 620, 520))
    true("the one that is on draws", differs(t.picture(), on_page((380, 380, 620, 520))) > 0.005)


@check("Enter in a drawing tool", "Enter in a drawing tool goes back to Rectangle", settings=PLAIN | {"WindowDetection": 0})
def _(t):
    t.app.capture()
    keys("a")
    wait("Arrow", lambda: chosen(t) == ["Arrow"], 3)
    keys("enter")
    wait("Rectangle select", lambda: chosen(t) == ["Rectangle select"], 3)
    true("it is still open", t.app.overlay())
    take(t)
    same("captured", place_of(t.picture()), FREE)


@check("another tool in the middle of a drag", "Changing tool ends the current drag", settings=PLAIN | {"WindowDetection": 0})
def _(t):
    before = screen()
    t.app.capture()
    drag(*FREE, release=False)
    time.sleep(0.2)
    true("dark around it", darkness(before) < 0.9)
    keys("a")
    time.sleep(0.3)
    true("not dark any more", darkness(before) > 0.98)
    move(800, 600)
    mouse_up()
    time.sleep(0.5)
    true("it is still open", t.app.overlay())
    same("files", t.files(), [])
    keys("enter")
    take(t, (280, 280, 860, 660))
    same("nothing was drawn", place_of(t.picture()), (280, 280, 860, 660))


# Where the bar is

def ends(t):
    """The first and the last button."""
    move(300, 800)
    return t.app.part("Select"), t.app.part("Close")


def side(number):
    return PLAIN | {"CaptureDockSide": number}


@check("the bar at the bottom", "Bottom: centered, 18 px from the edge", "It keeps clear of the taskbar", settings=side(1))
def _(t):
    left, top, right, bottom = work_area()
    true("there is a taskbar at the bottom", bottom < monitor()[1])
    t.app.capture()
    first, last = ends(t)
    # A bar has 4 pixels around its buttons.
    same("from the bottom", bottom - last.bottom - 4, 18)
    true(f"in the middle: {first.left - left} and {right - last.right}", abs((first.left - left) - (right - last.right)) <= 1)


for _number, _name in ((2, "Left"), (3, "Right")):
    @check(f"the bar at the {_name.lower()}", f"{_name}: middle, 8 px from the edge", settings=side(_number))
    def _(t, name=_name):
        left, top, right, bottom = work_area()
        t.app.capture()
        first, last = ends(t)
        same("from the edge", first.left - 4 - left if name == "Left" else right - first.right - 4, 8)
        true(f"in the middle: {first.top - top} and {bottom - last.bottom}", abs((first.top - top) - (bottom - last.bottom)) <= 1)


@check("the size of the bar", "Size of the capture bar can be set from 80% to 140%, 100% by default")
def _(t):
    for scale, wanted in ((None, 36), (0.8, 29), (1.4, 50)):
        t.app.start({} if scale is None else {"UiScale": scale})
        t.app.capture()
        button = ends(t)[1]
        same(f"a button at {scale}", (button.right - button.left, button.bottom - button.top), (wanted, wanted))
        keys("esc")
        t.app.no_overlay()


@check("the bar comes back", "It comes back when nothing was captured", settings=PLAIN | {"WindowDetection": 0})
def _(t):
    t.app.capture()
    close = t.app.part("Close").area
    drag(500, 500, 560, 501, release=False)
    time.sleep(0.2)
    same("the bar while dragging", t.app.find("Close"), None)
    mouse_up()
    time.sleep(0.3)
    same("the bar afterwards", t.app.part("Close").area, close)


@check("right beside the bar", "An 8 px margin around it counts as the bar, so no window lights up there", settings=PLAIN)
def _(t):
    left, top, right, bottom = work_area()
    with Windows({"area": (500, top + 1, 1400, 420)}):
        t.app.capture()
        first, last = ends(t)
        move(960, 700)
        time.sleep(0.4)
        before = screen((520, 200, 1380, 400))
        page = screen((100, 500, 480, 900))
        # From the bar to 7 and then 4 pixels left of it.
        move(*first.middle)
        move(first.left - 4 - 4, first.middle[1])
        time.sleep(0.4)
        true("no window is light, so nothing is dark", differs(page, screen((100, 500, 480, 900)), 3) < 0.01)
        point_at(first.left - 4 - 12, first.middle[1])
        true("the window is", differs(page, screen((100, 500, 480, 900)), 3) > 0.5)
        true("the window itself stays as it is", is_like(before, screen((520, 200, 1380, 400)), 2))


# What the bar has

@check("what is on the bar is chosen", "The user chooses which are on the bar; the rest go into More tools", settings=PLAIN | {"ToolbarPinnedToolIds": ["blur", "center"]})
def _(t):
    t.app.capture()
    same("the bar", bar_names(t), ["Select", "Center select", "Blur", "More tools", "Color", "Close"])
    rest = menu_names(t)
    same("how many are in More tools", len(rest), 29 - 3)
    true(f"Rectangle select, Record and Arrow are: {rest}", {"Rectangle select", "Record", "Arrow"} <= set(rest))


@check("Select is always there and first", "Select is always first (Capture/RegionOverlayForm.cs:677", "Select is always on the bar", settings=PLAIN | {"ToolbarPinnedToolIds": ["blur", "center"], "ToolbarToolOrderIds": ["blur", "center", "select"]})
def _(t):
    t.app.capture()
    same("the bar", bar_names(t)[:3], ["Select", "Blur", "Center select"])


ALL_TOOLS = ["Select", "Rectangle select", "Center select", "Freeform select", "Fullscreen capture", "Active window", "Scroll capture", "Record", "OCR", "Color picker", "QR/Barcode", "Sticker", "Arrow", "Curved arrow", "Line",
             "Rectangle", "Circle", "Draw", "Text", "Step number", "Emoji", "Highlight", "Black out", "Blur", "Spotlight", "Magnifier", "Eraser", "Cut out", "Ruler"]


def all_names(t):
    there = bar_names(t)
    return sorted([name for name in there if name not in ("More tools", "Color", "Close")] + (menu_names(t) if "More tools" in there else []))


# FEATURES.md has this line twice, so no check can name it.
@check("all tools at first", fresh=True)
def _(t):
    t.app.capture()
    same("the tools", all_names(t), sorted(ALL_TOOLS))


KNOWN = {"CutOutToolIntroduced": True, "BlackoutToolIntroduced": True, "SpotlightToolIntroduced": True}
ACTIONS = ["Fullscreen capture", "Active window", "Scroll capture", "Record"]


@check("what cannot be turned off", "Fullscreen, Active window, Scrolling and Record can't be turned off, only moved",
       settings=PLAIN | KNOWN | {"EnabledTools": ["select", "rect"], "ToolbarToolOrderIds": ["_record", "_activeWindow", "rect"], "ToolbarPinnedToolIds": ["_record", "_activeWindow", "rect"]})
def _(t):
    t.app.capture()
    same("the bar", bar_names(t), ["Select", "Record", "Active window", "Rectangle select", "More tools", "Color", "Close"])
    same("the rest", sorted(menu_names(t)), ["Fullscreen capture", "Scroll capture"])


@check("a list without any way to capture", "A tool list without any capture tool gets the first one added", settings=PLAIN | KNOWN | {"EnabledTools": ["select", "arrow"]})
def _(t):
    t.app.capture()
    same("the tools", all_names(t), sorted(["Select", "Rectangle select", "Arrow", *ACTIONS]))
    same("the one that is chosen", chosen(t), ["Rectangle select"])


@check("tools that are not in the order", "Tools a new version adds go to the end of a changed order", settings=PLAIN | {"ToolbarToolOrderIds": ["text", "center", "rect"], "ToolbarPinnedToolIds": ["arrow", "rect", "center", "text", "blackout"]})
def _(t):
    t.app.capture()
    same("the bar", bar_names(t), ["Select", "Text", "Center select", "Rectangle select", "Arrow", "Black out", "More tools", "Color", "Close"])


@check("new tools in an old list", "New tools Cut out, Blackout and Spotlight are turned on once in an old tool list", settings=PLAIN | {"EnabledTools": ["select", "rect"]})
def _(t):
    t.app.start(PLAIN | {"EnabledTools": ["select", "rect"]})
    t.app.capture()
    same("the tools", all_names(t), sorted(["Select", "Rectangle select", "Cut out", "Black out", "Spotlight", *ACTIONS]))
    keys("esc")
    t.app.no_overlay()
    t.app.capture()
    take(t)
    wait("the settings remember that", lambda: all(t.app.settings().get(name) for name in KNOWN), 4)
    # Turned off by the user afterwards.
    t.app.start(t.app.settings() | {"EnabledTools": ["select", "rect"]})
    t.app.capture()
    same("the tools then", all_names(t), sorted(["Select", "Rectangle select", *ACTIONS]))


EVERYTHING = PLAIN | {"ToolbarPinnedToolIds": ["select", "rect", "center", "free", "_fullscreen", "_activeWindow", "_scrollCapture", "_record", "ocr", "picker", "scan", "sticker", *DRAWING[1:]]}


@check("a bar with everything", "More tools only shows when there is something in it", settings=EVERYTHING)
def _(t):
    t.app.capture()
    same("the bar", bar_names(t), [*ALL_TOOLS, "Color", "Close"])


@check("a bar that is too long", "If the bar is longer than the monitor minus 16 px, its last tools move to More", "Tools that do not fit the width move into More tools, last one first", settings=EVERYTHING | {"CaptureDockSide": 2})
def _(t):
    left, top, right, bottom = work_area()
    t.app.capture()
    there = bar_names(t)
    first, last = ends(t)
    true(f"it is {last.bottom + 4 - first.top + 4} high and has room", last.bottom + 4 - (first.top - 4) <= bottom - top - 16)
    fit = len(there) - 3
    same("the bar", there, [*ALL_TOOLS[:fit], "More tools", "Color", "Close"])
    true("one more would not fit", last.bottom + 4 - (first.top - 4) + 40 + 12 > bottom - top - 16)
    same("the rest", sorted(menu_names(t)), sorted(ALL_TOOLS[fit:]))


@check("a tool from More is chosen", "More is highlighted when the chosen tool is inside it", "More tools menu marks the tool in use and shows shortcuts", settings=PLAIN)
def _(t):
    t.app.capture()
    move(300, 800)
    more = t.app.part("More tools")
    before = screen(more.area)
    keys("a")
    time.sleep(0.3)
    true("not for a tool on the bar", is_like(before, screen(more.area), 2))
    keys("l")
    time.sleep(0.3)
    true("for one that is inside", differs(before, screen(more.area), 30) > 0.5)
    t.app.press("More tools")
    move(300, 800)
    time.sleep(0.3)
    same("the one that is marked", chosen(t), ["Line"])

    def ink(name):
        """How much the end of its row differs from the row itself."""
        row = t.app.part(name)
        seen = pixels(screen((row.right - 36, row.top + 6, row.right - 4, row.bottom - 6)))
        return int((abs(seen - seen[0, 0]).max(axis=-1) > 60).sum())

    true("Line has its key 9 at the end of its row", ink("Line") > 8)
    true("Ruler has its key 0", ink("Ruler") > 8)
    same("Cut out has no key there", ink("Cut out"), 0)


@check("number badges are not drawn", "Tool number badges: setting is stored but hidden and draws nothing")
def _(t):
    seen = []
    for shows in (True, False):
        t.app.start(PLAIN | {"ShowToolNumberBadges": shows})
        t.page.to_front()
        t.app.capture()
        first, last = ends(t)
        time.sleep(0.2)
        seen.append(screen((first.left - 4, first.top - 4, last.right + 4, last.bottom + 4)))
        keys("esc")
        t.app.no_overlay()
        t.app.capture()
        take(t)
        time.sleep(1)
        same("the setting is kept", t.app.settings().get("ShowToolNumberBadges"), shows)
    true("the bar looks the same", is_like(*seen, 0))


@check("a screen reader uses the bar", "Screen readers can read and press every button", settings=PLAIN)
def _(t):
    def press(name):
        done = subprocess.run([t.app.names, str(t.app.process.pid), "--press", name], capture_output=True, text=True, timeout=30)
        return "pressed" in done.stdout

    t.app.capture()
    there = bar_names(t)
    same("what it reads", there, ["Select", "Rectangle select", "Freeform select", "Scroll capture", "Record", "OCR", "Color picker", "QR/Barcode", "Sticker", "Arrow", "Rectangle", "Text", "Black out", "More tools", "Color", "Close"])
    for name in there[:-3]:
        if name not in ACTIONS:
            true(f"{name} can be pressed", press(name))
            wait(f"{name} is chosen", lambda: chosen(t) == [name], 3)
    true("More tools can be pressed", press("More tools"))
    t.app.part("Blur")
    true("Blur can be pressed", press("Blur"))
    wait("Blur is chosen", lambda: "Blur" not in names(t), 3)
    press("Close")
    t.app.no_overlay()
    same("files", t.files(), [])


@check("Fullscreen has what was drawn", "Fullscreen includes what was drawn", settings=PLAIN)
def _(t):
    t.app.capture()
    tool(t, "Black out")
    drag(500, 400, 700, 500)
    time.sleep(0.2)
    tool(t, "Fullscreen capture")
    t.app.no_overlay()
    picture = t.picture()
    same("the size", picture.size, monitor())
    same("what is covered", one_color(picture.crop((510, 410, 690, 490))), (0, 0, 0))
    same("the page beside it", place_of(picture.crop((800, 400, 1000, 500))), (800, 400, 1000, 500))


# Choosing what scrolls

ACTIVE_LENS = {"ShowCrosshairGuides": False, "WindowDetection": 0}

@check("choosing what scrolls looks like a capture", "Size and dark surroundings show like in a normal capture", "The magnifier setting works here too")
def _(t):
    w, h = monitor()
    for magnifier in (False, True):
        t.app.start({"ShowCaptureMagnifier": magnifier, "ShowCrosshairGuides": False})
        t.page.to_front()
        before = screen()
        t.app.run("scroll")
        wait("the screen to choose an area", t.app.overlay)
        time.sleep(0.4)
        point_at(700, 700)
        same("pixels of the lens that are right", lens_is_right(pixels(screen()), 700, 700, w, h) == 100, magnifier)
        drag(600, 400, 900, 600, release=False)
        time.sleep(0.3)
        true("the area is light, and dark around it", is_lit(before, (600, 400, 900, 600)))
        true("a size beside the pointer", label(before, (900, 600), darkness(before)))
        keys("esc")
        mouse_up()
        t.app.no_overlay()


# The pointer in pictures

POINTER = PLAIN | {"ShowCursor": True, "LastCaptureRegionX": 300, "LastCaptureRegionY": 300, "LastCaptureRegionWidth": 320, "LastCaptureRegionHeight": 180}


@check("the pointer in a window and in the last region", "With the setting on, it is drawn in active window pictures", "With the setting on, it is drawn in last region pictures", "It is only drawn when it is on the area", settings=POINTER)
def _(t):
    # Started again, because a check before this one could have another last region.
    t.app.start(POINTER)
    t.page.to_front()

    def drawn(picture, wanted, x, y):
        """Where it differs is right of and below the pointer."""
        ys, xs = numpy.nonzero(abs(pixels(picture) - wanted).max(axis=-1) > 40)
        return len(xs) > 40 and x - 2 <= xs.min() <= x + 3 and y - 2 <= ys.min() <= y + 3 and xs.max() < x + 34 and ys.max() < y + 34

    count = 0
    with Windows({}) as windows:
        bring(windows.handles[0])
        for at, is_in in (((800, 450), True), ((300, 900), False)):
            move(*at)
            time.sleep(0.3)
            t.app.run("window")
            count += 1
            picture = t.picture(count=count)
            same("the size", picture.size, (400, 300))
            same(f"a pointer in the window with {at}", drawn(picture, numpy.array(RED), at[0] - 600, at[1] - 300) if is_in else one_color(picture) != RED, is_in)
            t.app.calm()
            bring(windows.handles[0])
    t.page.to_front()
    for at, is_in in (((400, 380), True), ((900, 700), False)):
        move(*at)
        time.sleep(0.3)
        t.app.run("last")
        count += 1
        picture = t.picture(count=count)
        same(f"a pointer in the last region with {at}", drawn(picture, pattern(FREE), at[0] - 300, at[1] - 300) if is_in else not is_like(picture, on_page(FREE), 0), is_in)
        t.app.calm()


class OwnPointer:
    """A window with a pointer of its own over the page, or with none."""

    def __init__(self, t, pointer):
        self.page, self.pointer = t.page, pointer

    def __enter__(self):
        code = ("import ctypes, sys, tkinter\nctypes.windll.user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))\nroot = tkinter.Tk()\nroot.overrideredirect(True)\n"
                "root.attributes('-topmost', True)\nroot.geometry('400x300+600+300')\nroot.configure(background='#0ab41e', cursor=sys.argv[1])\nroot.mainloop()")
        self.process = subprocess.Popen([sys.executable, "-c", code, self.pointer])
        move(300, 900)
        try:
            wait("the window", lambda: one_color(screen((610, 310, 990, 590))) == GREEN, 20)
            move(780, 440)
            move(800, 450)
            time.sleep(0.5)
        except Exception:
            self.__exit__()
            raise
        return self

    def __exit__(self, *_):
        self.process.kill()
        self.process.wait()
        self.page.to_front()


@check("a hidden pointer, and one of another program", "A hidden pointer is not drawn", "An app's own pointer is drawn as it is", settings=POINTER)
def _(t):
    with OwnPointer(t, "none"):
        t.app.run("fullscreen")
        same("the window with a hidden pointer", one_color(t.picture().crop((610, 310, 990, 590))), GREEN)
    t.app.calm()
    # All of it is one color. What points is 5 to the right and 7 down.
    file = WORK / "own.cur"
    icon = io.BytesIO()
    Image.new("RGBA", (32, 32), (250, 0, 250, 255)).save(icon, "ICO", sizes=[(32, 32)], bitmap_format="bmp")
    data = bytearray(icon.getvalue())
    data[2], data[10:14] = 2, bytes((5, 0, 7, 0))
    file.write_bytes(data)
    with OwnPointer(t, f"@{file.as_posix()}"):
        t.app.run("fullscreen")
        found = pixels(t.picture(count=2).crop((610, 310, 990, 590)))
        y, x = numpy.nonzero((found == (250, 0, 250)).all(axis=-1))
        true("it is in the picture", len(x))
        same("where", (int(x.min()) + 610, int(y.min()) + 310, int(x.max()) + 611, int(y.max()) + 311), (795, 443, 827, 475))
        same("how many pixels it has", len(x), 32 * 32)


@check("a pointer that is made larger", "An enlarged Windows pointer is drawn at its real size, 32 to 256", settings=POINTER)
def _(t):
    import winreg
    KEY = r"Control Panel\Cursors"

    def set_size(size):
        with winreg.CreateKey(winreg.HKEY_CURRENT_USER, KEY) as key:
            winreg.SetValueEx(key, "CursorBaseSize", 0, winreg.REG_DWORD, size)
        # As the settings of Windows do it.
        user32.SystemParametersInfoW(0x2029, 0, ctypes.c_void_p(size), 1)
        time.sleep(1)

    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, KEY) as key:
            before = winreg.QueryValueEx(key, "CursorBaseSize")[0]
    except OSError:
        before = 32
    found = []
    try:
        for n, size in enumerate((32, 96)):
            set_size(size)
            t.page.to_front()
            move(700, 400)
            time.sleep(0.3)
            t.app.run("fullscreen")
            area = (650, 350, 850, 550)
            y, x = numpy.nonzero(abs(pixels(t.picture(count=n + 1).crop(area)) - pattern(area)).max(axis=-1) > 40)
            true(f"a pointer of {size}", len(x) > 40)
            true(f"its corner is where it points: {x.min()}, {y.min()}", abs(x.min() - 50) <= 4 and abs(y.min() - 50) <= 4)
            found.append(int(y.max() - y.min()))
            t.app.calm()
    finally:
        set_size(before)
    true(f"it is three times as high: {found}", 2.6 < found[1] / found[0] < 3.4)


# The flash

class Flashes:
    """Looks for the white window of a flash all the time, because it is gone after a tenth of a second."""

    def __enter__(self):
        self.seen, self.goes_on = [], True
        self.thread = threading.Thread(target=self.look, daemon=True)
        self.thread.start()
        return self

    def __exit__(self, *_):
        self.goes_on = False
        self.thread.join()

    def look(self):
        find, alpha, one = look32.FindWindowW, ctypes.c_ubyte(), None
        while self.goes_on:
            window = find("OddSnapFlash", None)
            if not window or not look32.IsWindowVisible(window):
                one = None
            elif look32.GetLayeredWindowAttributes(window, None, ctypes.byref(alpha), None):
                if one is None:
                    place, region = wintypes.RECT(), gdi32.CreateRectRgn(0, 0, 0, 0)
                    look32.GetWindowRect(window, ctypes.byref(place))
                    kind = look32.GetWindowRgn(window, region)
                    middle = (place.left + place.right) // 2, (place.top + place.bottom) // 2
                    one = SimpleNamespace(area=(place.left, place.top, place.right, place.bottom), region=region if kind else None, alphas=[],
                                          below=look32.GetAncestor(look32.WindowFromPoint(wintypes.POINT(*middle)), 2) != window,
                                          white=look32.GetClassLongPtrW(window, -10) & 0xFFFFFFFF == gdi32.GetStockObject(0) & 0xFFFFFFFF)
                    self.seen.append(one)
                one.alphas.append((time.perf_counter(), alpha.value))
            time.sleep(0.001)

    def only(self):
        time.sleep(0.5)
        same("flashes", len(self.seen), 1)
        return self.seen.pop()

    def none(self, what):
        time.sleep(0.5)
        same(f"flashes for {what}", [one.area for one in self.seen], [])


def has_point(flash, x, y):
    return bool(gdi32.PtInRegion(flash.region, x, y))


look32.FindWindowW.argtypes = [ctypes.c_wchar_p, ctypes.c_wchar_p]
look32.FindWindowW.restype = look32.GetAncestor.restype = look32.WindowFromPoint.restype = ctypes.c_size_t
look32.WindowFromPoint.argtypes = [wintypes.POINT]
look32.GetAncestor.argtypes = [ctypes.c_size_t, ctypes.c_uint]
look32.IsWindowVisible.argtypes = [ctypes.c_size_t]
look32.GetLayeredWindowAttributes.argtypes = [ctypes.c_size_t, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p]
look32.GetWindowRect.argtypes = [ctypes.c_size_t, ctypes.c_void_p]
look32.GetWindowRgn.argtypes = [ctypes.c_size_t, ctypes.c_void_p]
look32.GetClassLongPtrW.argtypes, look32.GetClassLongPtrW.restype = [ctypes.c_size_t, ctypes.c_int], ctypes.c_size_t
gdi32.CreateRectRgn.restype, gdi32.GetStockObject.restype = ctypes.c_void_p, ctypes.c_size_t
gdi32.PtInRegion.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_int]


class Moving:
    """Whether Windows wants windows to move. A server does not, and then there is no flash."""

    def __init__(self, moves):
        self.moves = moves

    def __enter__(self):
        now = ctypes.c_int()
        user32.SystemParametersInfoW(0x1042, 0, ctypes.byref(now), 0)
        self.before = now.value
        user32.SystemParametersInfoW(0x1043, 0, ctypes.c_void_p(int(self.moves)), 2)
        time.sleep(0.5)

    def __exit__(self, *_):
        user32.SystemParametersInfoW(0x1043, 0, ctypes.c_void_p(self.before), 2)


FLASH = PLAIN | {"DisableAnimations": False, "AfterCapture": 0, "OcrAutoCopyToClipboard": True}


@check("the flash", "A white flash shows over what was captured", "It is 18% white and fades in 110 ms", "Clicks go through it", settings=FLASH)
def _(t):
    with Moving(True), Flashes() as flashes:
        t.app.capture()
        take(t)
        flash = flashes.only()
    same("where", flash.area, FREE)
    true("it is white", flash.white)
    true("the page is what a click there meets", flash.below)
    same("its shape", flash.region, None)
    values = [value for _, value in flash.alphas]
    true(f"it only gets weaker: {values}", values == sorted(values, reverse=True) and len(set(values)) >= 3)
    # 18 % of 255. The first moment can be missed.
    true(f"it starts with {values[0]}", 30 <= values[0] <= 46)
    true(f"it ends with {values[-1]}", values[-1] <= 12)
    took = (flash.alphas[-1][0] - flash.alphas[0][0]) * 1000
    true(f"it took {took:.0f} ms", 60 < took < 200)


@check("the shape of the flash", "It has the shape of a freeform capture", "On a clicked window it has round corners (Capture", settings=FLASH)
def _(t):
    with Moving(True), Flashes() as flashes:
        t.app.capture()
        tool(t, "Freeform select")
        triangle()
        t.app.no_overlay()
        flash = flashes.only()
        w, h = flash.area[2] - flash.area[0], flash.area[3] - flash.area[1]
        true(f"where: {flash.area}", abs(flash.area[0] - 400) < 6 and abs(flash.area[1] - 300) < 6 and abs(w - 400) < 8 and abs(h - 300) < 8)
        same("the corners at the top, the middle and the bottom", [has_point(flash, *spot) for spot in ((10, 10), (w - 10, 10), (w // 2, h // 2), (30, h - 5), (w - 30, h - 5))], [False, False, True, True, True])
        with Windows({}):
            t.app.capture()
            point_at(800, 450)
            click(800, 450)
            t.app.no_overlay()
            flash = flashes.only()
        same("where", flash.area, AREA)
        same("its corners", [has_point(flash, *spot) for spot in ((0, 0), (399, 0), (0, 299), (399, 299))], [False] * 4)
        same("its sides", [has_point(flash, *spot) for spot in ((200, 0), (0, 150), (399, 150), (200, 299), (8, 8))], [True] * 5)


@check("no flash for a whole screen", "None for a whole monitor, or within 2 px of it", settings=FLASH | {"WindowDetection": 0})
def _(t):
    w, h = monitor()
    with Moving(True), Flashes() as flashes:
        t.app.capture()
        click(700, 500)
        t.app.no_overlay()
        flashes.none("a click that takes everything")
        # The bar is only in the way at the top.
        t.app.capture()
        take(t, (2, h - 2, w - 2, 2))
        flashes.none("all but 2 pixels at each side")
        t.app.capture()
        take(t, (4, h - 4, w - 4, 4))
        same("the area of one that is smaller", flashes.only().area, (4, 4, w - 4, h - 4))


@check("no flash without animations", "None with reduced motion")
def _(t):
    for moves, off in ((False, False), (True, True), (True, False)):
        t.app.start(FLASH | {"DisableAnimations": off})
        t.page.to_front()
        with Moving(moves), Flashes() as flashes:
            t.app.capture()
            take(t)
            if moves and not off:
                same("with both", flashes.only().area, FREE)
            else:
                flashes.none(f"Windows with animations {moves}, OddSnap without them {off}")


@check("no flash while recording", "None while recording (Capture/CaptureFlash.cs:11", settings=FLASH | {"RecordingFormat": 1, "RecordDesktopAudio": False, "RecordMicrophone": False, "AdjustRecordingArea": False, "RecordingCountdownSeconds": 0, "OpenEditorAfterRecording": False})
def _(t):
    with Moving(True), Flashes() as flashes:
        record(t, (900, 600, 1100, 700))
        t.app.capture()
        take(t)
        t.picture()
        flashes.none("a capture during a recording")
        stop(t)
        time.sleep(1.5)
        t.app.calm()
        t.app.capture()
        take(t)
        same("afterwards", flashes.only().area, FREE)


@check("ways to capture without a flash", "None for fullscreen, active window, last region, Text, Scan and Sticker", settings=FLASH)
def _(t):
    with Moving(True), Flashes() as flashes:
        t.app.capture()
        take(t)
        same("a usual one", flashes.only().area, FREE)
        for n, how in enumerate(("last", "fullscreen", "window")):
            t.app.run(how)
            t.file(count=n + 2)
            flashes.none(how)
        for how in ("text", "scan", "sticker"):
            t.app.capture(how)
            take(t)
            time.sleep(0.5)
            flashes.none(how)
            t.app.calm()


# Text, codes and stickers

CODE_128 = next(one for one in CODES if one[1] == "CODE_128")


@check("what is done with a code", "Scan: copies what a QR code or barcode says", "Scan: shows a picture of the code and the first 100 letters", "Scan: goes into the history if history is on")
def _(t):
    rows = lambda: [(row["text"], row["format"]) for row in t.app.history("code_entries")]
    for keeps in (True, False):
        t.app.start(PLAIN | {"SaveHistory": keeps}, is_new=keeps)
        before = sorted(rows())
        same("all of the QR code is copied", scan(t, code_picture(*LONG_QR, size=5)), LONG_TEXT)
        same("what the message says", t.app.message("QR Code copied"), LONG_TEXT[:100] + "...")
        true("with a picture", t.app.part("Inline toast preview", "Inline toast preview image", window="OddSnap"))
        t.app.calm()
        same("the barcode is copied", scan(t, code_picture(*CODE_128[3:])), CODE_128[2])
        time.sleep(1)
        same("in history", sorted(rows()), sorted([(LONG_TEXT, "QR_CODE"), (CODE_128[2], "CODE_128")]) if keeps else before)


@check("the title for a code", "Scan: the title says QR Code or Barcode, and copied or found", errors=True, settings=PLAIN)
def _(t):
    for name, picture, text in (("QR Code", code_picture(*QR), QR_TEXT), ("Barcode", code_picture(*CODE_128[3:]), CODE_128[2])):
        same("what is copied", scan(t, picture), text)
        same("when it was copied", t.app.message(f"{name} copied"), text)
        t.app.calm()
        with Shown(t, picture) as shown:
            t.app.capture("scan")
            with HeldClipboard():
                drag(*shown.place)
                same("when it could not be", t.app.message(f"{name} found", 25), text)
        t.app.calm()


@check("no text and no code", "Text: says so when no text is found", "Scan: \"No QR/barcode found\" when there is none", settings=PLAIN)
def _(t):
    with Shown(t, Image.new("RGB", (500, 300), (180, 200, 190))) as shown:
        t.app.capture("text")
        take(t, shown.place)
        wait("no text", lambda: ("OCR", "No text found") in t.app.messages(), 20)
        t.app.calm()
        t.app.capture("scan")
        take(t, shown.place)
        wait("no code", lambda: ("Scan", "No QR/barcode found") in t.app.messages(), 30)
    same("the clipboard", clipboard_kinds(), [])


@check("a sticker without a model, key or service", "Sticker: says what to set up if the model, key or provider is missing")
def _(t):
    # With engines, or 0 would be read as an old setting that means a model.
    engines = {"LocalCpuEngine": 1, "LocalGpuEngine": 3}
    for provider, text in ((3, "Go to Settings > Stickers and select Download model."), (1, "Add your Remove.bg API key in Settings > Stickers."),
                           (2, "Add your Photoroom API key in Settings > Stickers."), (0, "Choose a sticker provider in Settings > Stickers.")):
        t.app.start(PLAIN | {"StickerUploadSettings": engines | {"Provider": provider}})
        t.page.to_front()
        t.app.capture("sticker")
        take(t)
        same(f"with service {provider}", t.app.message("Sticker setup needed"), text)
        same("files", t.files(), [])


@check("a result that cannot be copied", "A failed copy gives \"Copy failed\"; the result still shows", errors=True, settings=PLAIN)
def _(t):
    t.app.capture("color")
    with HeldClipboard():
        click(777, 555)
        t.app.message("Copy failed")
        r, g, b = pattern((777, 555, 778, 556))[0, 0]
        same("the color is shown", t.app.message("Color picked").upper().lstrip("#"), f"{r:02X}{g:02X}{b:02X}")


# Afterwards

@check("a preview and a copy", "Shows a preview and copies by default", fresh=True)
def _(t):
    t.app.capture()
    take(t)
    same("copied", place_of(wait("a copied picture", copied_picture)), FREE)
    t.app.preview()


@check("neither saved nor copied", "A preview still shows if the picture was neither saved nor copied", settings=PLAIN | {"AfterCapture": 3, "SaveToFile": False, "SaveHistory": False})
def _(t):
    t.app.capture()
    take(t)
    t.app.preview()
    same("the clipboard", clipboard_kinds(), [])
    same("files", t.files(), [])
    # With a file nothing is shown.
    t.app.start(PLAIN | {"AfterCapture": 3, "SaveHistory": False})
    t.page.to_front()
    t.app.capture()
    take(t)
    t.file()
    time.sleep(1)
    same("a preview with a file", t.app.find("Toast preview image"), None)


@check("previews that stay", "Previews stay until closed if that setting is on")
def _(t):
    for stays in (False, True):
        t.app.start(PLAIN | {"AutoPinPreviews": stays, "ToastDurationSeconds": 3})
        t.page.to_front()
        move(300, 800)
        t.app.capture()
        take(t)
        move(300, 800)
        t.app.preview()
        time.sleep(8)
        same(f"after 8 seconds with the setting {stays}", bool(t.app.find("Toast preview image")), stays)
    move(*t.app.preview().middle)
    time.sleep(0.5)
    t.app.press("Close preview")
    wait("closed by its button", lambda: not t.app.find("Toast preview image"), 3)


@check("a folder that is not there", "Makes the folder if it is missing", settings={"SaveDirectory": str(CAPTURES / "new" / "and deeper")})
def _(t):
    true("it is not there", not (CAPTURES / "new").exists())
    t.app.capture()
    take(t)
    same("where the file is", t.file().parent, CAPTURES / "new" / "and deeper")
    same("what is in it", place_of(t.picture()), FREE)


@check("a picture that cannot be copied", "A failed copy shows \"Copy failed\" and goes on", errors=True, settings=PLAIN)
def _(t):
    t.app.capture()
    with HeldClipboard():
        take(t)
        t.app.message("Copy failed")
        same("it is saved", place_of(t.picture()), FREE)
        t.app.preview()


def folders():
    return [window for window in windows_of() if window.kind == "CabinetWClass"]


@check("the folder is opened", "Opens the folder if \"reveal after capture\" is on; off by default", fresh=True)
def _(t):
    before = {window.handle for window in folders()}
    new = lambda: [window for window in folders() if window.handle not in before]
    try:
        t.app.capture()
        take(t)
        t.file()
        time.sleep(3)
        same("folders by default", new(), [])
        t.app.start({"RevealAfterCapture": True})
        t.page.to_front()
        t.app.capture()
        take(t)
        window = wait("a folder", new, 20)[0]
        wait("it is that of the captures", lambda: CAPTURES.name in win32gui.GetWindowText(window.handle).lower(), 8)
    finally:
        for window in new():
            win32gui.PostMessage(window.handle, win32con.WM_CLOSE, 0, 0)
        time.sleep(0.5)


@check("recent captures are shown", "Shows recent captures if that setting is on; off by default", fresh=True)
def _(t):
    t.app.capture()
    take(t)
    t.file()
    time.sleep(2)
    same("by default", t.app.windows("Recent captures"), [])
    t.app.start({"ShowRecentCapturesAfterCapture": True})
    t.page.to_front()
    t.app.capture()
    take(t)
    t.app.window("Recent captures", 10)


@check("a largest size of the file", "Makes the file smaller, maybe of another type, if a largest size in MB is set", settings=PLAIN | {"MaxScreenshotMegabytes": 1})
def _(t):
    noise = Image.fromarray(numpy.random.default_rng(5).integers(0, 256, (700, 1100, 3), numpy.uint8))
    with Shown(t, noise, (300, 200)) as shown:
        t.app.capture()
        take(t, shown.place)
        file = t.file(seconds=30)
        size = file.stat().st_size
        true(f"{file.name} has {size} bytes, and as PNG it would have 2.3 million", 200_000 < size <= 1_000_000)
        with Image.open(file) as picture:
            picture.load()
            true(f"it can be opened, with {picture.size}", picture.width > 300)
    t.app.calm()
    t.app.capture()
    take(t)
    same("a small one stays as it is", place_of(t.picture()), FREE)


for _number, _ending in ((1, "jpg"), (2, "bmp")):
    @check(f"freeform as {_ending}", "See-through parts are filled for JPEG and BMP", settings=PLAIN | {"CaptureImageFormat": _number})
    def _(t, ending=_ending):
        t.app.capture()
        tool(t, "Freeform select")
        triangle()
        t.app.no_overlay()
        picture = t.picture(ending)
        corners = [picture.convert("RGB").getpixel(spot) for spot in ((3, 3), (picture.width - 4, 3))]
        true(f"white where nothing is: {corners}", all(min(color) >= 250 for color in corners))
        middle = picture.convert("RGB").getpixel((picture.width // 2, picture.height // 2))
        true(f"the page in the middle: {middle}", min(middle) < 200)


@check("a copy for history", "The history keeps its own copy when no file is saved", settings=PLAIN | {"SaveToFile": False, "SaveHistory": True})
def _(t):
    before = {row["file_path"] for row in t.app.history()}
    t.app.capture()
    take(t)
    new = wait("a new row", lambda: [row for row in t.app.history() if row["file_path"] not in before])
    file = Path(new[0]["file_path"])
    true(f"{file} is in the folder of the history", HISTORY in file.parents)
    with Image.open(file) as picture:
        same("what is in it", place_of(picture), FREE)
    same("files", t.files(), [])
