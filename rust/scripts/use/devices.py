"""A second monitor, other scaling, a sound card with a microphone and a camera. None of them exist: scripts/devices.ps1
makes them, so this is no part_ file and only runs where that ran.

Every check puts monitors, scaling, sound cards and the camera back as they were. Started by itself this file is a page
that covers a monitor, or it plays tones and writes down when each part of them is played.
"""
import json
import sys


# What runs beside the driver

def far(x, y):
    """The page of the second monitor. Unlike the pattern of base.py it also knows places left of the main monitor and far to
    the right: 4096 pixels in each direction are all different."""
    return x & 255, y & 255, (x >> 8 & 15) | (y >> 8 & 15) << 4


def show_pages(areas):
    import ctypes

    import numpy
    import win32con
    import win32gui
    from PIL import Image, ImageWin

    ctypes.windll.user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    pictures = {}

    def paint(window, *_):
        device, paper = win32gui.BeginPaint(window)
        if window in pictures:
            pictures[window].expose(device)
        win32gui.EndPaint(window, paper)
        return 0

    kind = win32gui.WNDCLASS()
    kind.lpszClassName = "FarPage"
    kind.hCursor = win32gui.LoadCursor(0, win32con.IDC_ARROW)
    kind.lpfnWndProc = {win32con.WM_PAINT: paint, win32con.WM_ERASEBKGND: lambda *_: 1}
    win32gui.RegisterClass(kind)
    for left, top, right, bottom in areas:
        window = win32gui.CreateWindowEx(win32con.WS_EX_TOOLWINDOW, "FarPage", "Far page", win32con.WS_POPUP, left, top, right - left, bottom - top, 0, 0, 0, None)
        y, x = numpy.mgrid[top:bottom, left:right]
        pictures[window] = ImageWin.Dib(Image.fromarray(numpy.stack(far(x, y), axis=-1).astype(numpy.uint8)))
        # On top of all but what always is there, without taking the keyboard.
        for place in (win32con.HWND_TOPMOST, win32con.HWND_NOTOPMOST):
            win32gui.SetWindowPos(window, place, 0, 0, 0, 0, win32con.SWP_NOMOVE | win32con.SWP_NOSIZE | win32con.SWP_NOACTIVATE | win32con.SWP_SHOWWINDOW)
        win32gui.UpdateWindow(window)
        print(window, flush=True)
    win32gui.PumpMessages()


RATE = 48000
STEP, LONG = 0.5, 0.12
BEEPS = (600, 900, 1200, 1500, 1800, 2100, 2400, 2700)


def sound_to_play(how):
    """tone: another one for each ear. beeps: one each half second, eight different ones in turn."""
    import numpy
    at = numpy.arange(round(how["seconds"] * RATE)) / RATE
    if how["kind"] == "tone":
        both = [numpy.sin(2 * numpy.pi * how[ear] * at) for ear in ("left", "right")]
    else:
        number = (at / STEP).astype(int)
        one = numpy.sin(2 * numpy.pi * numpy.array(BEEPS)[number % len(BEEPS)] * at) * (at - number * STEP < LONG)
        both = [one, one]
    return (numpy.stack(both, axis=-1) * how["loud"] * 32767).astype("<i2")


def play(how):
    """Says over and over how much was played, and when."""
    import ctypes
    import time
    from ctypes import wintypes

    winmm = ctypes.windll.winmm

    class Format(ctypes.Structure):
        _fields_ = [("tag", wintypes.WORD), ("channels", wintypes.WORD), ("rate", wintypes.DWORD), ("bytes", wintypes.DWORD), ("block", wintypes.WORD), ("bits", wintypes.WORD), ("more", wintypes.WORD)]

    class Head(ctypes.Structure):
        _fields_ = [("data", ctypes.c_void_p), ("length", wintypes.DWORD), ("recorded", wintypes.DWORD), ("user", ctypes.c_size_t), ("flags", wintypes.DWORD), ("loops", wintypes.DWORD), ("next", ctypes.c_void_p), ("kept", ctypes.c_size_t)]

    class Moment(ctypes.Structure):
        _pack_ = 1
        _fields_ = [("kind", wintypes.UINT), ("samples", wintypes.DWORD), ("rest", wintypes.DWORD)]

    winmm.waveOutMessage.argtypes = [ctypes.c_size_t, wintypes.UINT, ctypes.c_void_p, ctypes.c_size_t]
    winmm.waveOutOpen.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_void_p, ctypes.c_size_t, ctypes.c_size_t, wintypes.DWORD]
    for name in ("waveOutPrepareHeader", "waveOutWrite", "waveOutGetPosition"):
        getattr(winmm, name).argtypes = [ctypes.c_void_p, ctypes.c_void_p, wintypes.UINT]

    def device_of(wanted):
        for n in range(winmm.waveOutGetNumDevs()):
            size = wintypes.DWORD()
            if winmm.waveOutMessage(n, 0x812, ctypes.byref(size), 0):
                continue
            name = ctypes.create_unicode_buffer(size.value // 2 + 1)
            if winmm.waveOutMessage(n, 0x811, name, size.value) == 0 and name.value.lower() == wanted.lower():
                return n
        sys.exit(f"nothing plays on {wanted}")

    sound = sound_to_play(how).tobytes()
    to, format = ctypes.c_void_p(), Format(1, 2, RATE, RATE * 4, 4, 16, 0)
    # The usual one is 0xFFFFFFFF.
    failed = winmm.waveOutOpen(ctypes.byref(to), device_of(how["device"]) if how.get("device") else 0xFFFFFFFF, ctypes.byref(format), 0, 0, 0)
    if failed:
        sys.exit(f"Windows plays nothing: {failed}")
    data = ctypes.create_string_buffer(sound, len(sound))
    head = Head(ctypes.addressof(data), len(sound))
    for act in (winmm.waveOutPrepareHeader, winmm.waveOutWrite):
        failed = act(to, ctypes.byref(head), ctypes.sizeof(head))
        if failed:
            sys.exit(f"Windows plays nothing: {failed}")
    with open(how["log"], "a", encoding="utf-8") as log:
        while True:
            now = Moment(kind=2)
            began = time.time()
            winmm.waveOutGetPosition(to, ctypes.byref(now), ctypes.sizeof(now))
            log.write(f"{(began + time.time()) / 2} {now.samples if now.kind == 2 else -1}\n")
            log.flush()
            if now.samples >= len(sound) // 4:
                return
            time.sleep(0.01)


if __name__ == "__main__":
    {"pages": show_pages, "play": play}[sys.argv[1]](json.loads(sys.argv[2]))
    sys.exit()

import contextlib
import threading

from base import *

# The tools of other parts, without their checks.
BEFORE, THERE = len(CHECKS), set(sys.modules)
from part_recording import (AREA, CLOCK, PLAIN, VIEW, Clock, Scroller, about, bar, chooser, clocks, first, is_from, pictures, record, saved, scrolling, stop,  # noqa: E402
                            tell, told, turn, same_page, videos, when)
from part_capture import FREE, tool  # noqa: E402
from part_overlay import MAGNIFIER, Windows, bring, point_at  # noqa: E402
from part_preview import CLEAN, EDITOR, PINNED, RECENT, Motion, again, cards, checks as many_colors, near, pinned, place_now, shoot, shot  # noqa: E402
from part_settings import LIST, SWITCH, TEXT, Pane, begin, client, frame, is_saved, saved as setting, the_window  # noqa: E402
del CHECKS[BEFORE:]
for _name in set(sys.modules) - THERE:
    if _name.startswith("part_"):
        del sys.modules[_name]

NO_WINDOW = subprocess.CREATE_NO_WINDOW


def powershell(script, *, seconds=60):
    """The one that every Windows has. It knows the parts of Windows that apps from the Store use."""
    done = subprocess.run(["powershell", "-NoProfile", "-MTA", "-ExecutionPolicy", "Bypass", "-Command", script], capture_output=True, timeout=seconds, creationflags=NO_WINDOW)
    if done.returncode:
        raise Fail(f"PowerShell: {done.stderr.decode(errors='replace')[-600:]}")
    return done.stdout.decode(errors="replace")


# Monitors

W32 = win32con
SET = 0x20 | 0x80 | 0x40000 | 0x80000 | 0x100000 | 0x400000       # place, turned, colors, width, height, pictures a second
SCALES = (100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500)
# Smaller than the main one, so there is a part of the desktop that no monitor shows.
SMALL = ((1600, 900), (1366, 768), (1280, 720), (1440, 900), (1280, 800), (1024, 768))
# Windows only allows 150 % where enough room is left.
LARGE = ((1920, 1080), (2560, 1440), (1920, 1200))


def screens():
    """All monitors, the main one first, in real pixels."""
    found = []
    for handle, _, _ in win32api.EnumDisplayMonitors():
        about_it = win32api.GetMonitorInfo(handle)
        across, down = wintypes.UINT(), wintypes.UINT()
        ctypes.windll.shcore.GetDpiForMonitor(ctypes.c_void_p(int(handle)), 0, ctypes.byref(across), ctypes.byref(down))
        found.append(SimpleNamespace(name=about_it["Device"], area=tuple(about_it["Monitor"]), work=tuple(about_it["Work"]), is_main=bool(about_it["Flags"] & 1), percent=round(across.value * 100 / 96)))
    return sorted(found, key=lambda one: not one.is_main)


def around_all():
    areas = [one.area for one in screens()]
    return min(a[0] for a in areas), min(a[1] for a in areas), max(a[2] for a in areas), max(a[3] for a in areas)


class Id(ctypes.Structure):
    _fields_ = [("low", wintypes.DWORD), ("high", wintypes.LONG)]


class Source(ctypes.Structure):
    _fields_ = [("card", Id), ("id", wintypes.UINT), ("mode", wintypes.UINT), ("state", wintypes.UINT)]


class Target(ctypes.Structure):
    _fields_ = [("card", Id), ("id", wintypes.UINT), ("mode", wintypes.UINT), ("kind", wintypes.UINT), ("turned", wintypes.UINT), ("fit", wintypes.UINT), ("above", wintypes.UINT), ("below", wintypes.UINT),
                ("lines", wintypes.UINT), ("is_there", wintypes.BOOL), ("state", wintypes.UINT)]


class Way(ctypes.Structure):
    _fields_ = [("source", Source), ("target", Target), ("flags", wintypes.UINT)]


class Ask(ctypes.Structure):
    _fields_ = [("kind", ctypes.c_int), ("size", wintypes.UINT), ("card", Id), ("id", wintypes.UINT)]


class AskName(ctypes.Structure):
    _fields_ = [("ask", Ask), ("name", ctypes.c_wchar * 32)]


class AskScale(ctypes.Structure):
    """Kind -3. Steps of SCALES, counted from the one that Windows recommends."""
    _fields_ = [("ask", Ask), ("least", ctypes.c_int), ("now", ctypes.c_int), ("most", ctypes.c_int)]


class SetScale(ctypes.Structure):
    """Kind -4."""
    _fields_ = [("ask", Ask), ("wanted", ctypes.c_int)]


def source_of(name):
    ways, modes = wintypes.UINT(), wintypes.UINT()
    same("counting the monitors", user32.GetDisplayConfigBufferSizes(2, ctypes.byref(ways), ctypes.byref(modes)), 0)
    all_ways, all_modes = (Way * ways.value)(), (ctypes.c_ubyte * 64 * modes.value)()
    same("asking for the monitors", user32.QueryDisplayConfig(2, ctypes.byref(ways), all_ways, ctypes.byref(modes), all_modes, None), 0)
    for way in all_ways[:ways.value]:
        found = AskName(Ask(1, ctypes.sizeof(AskName), way.source.card, way.source.id))
        if user32.DisplayConfigGetDeviceInfo(ctypes.byref(found)) == 0 and found.name == name:
            return way.source
    raise Fail(f"Windows shows nothing on {name}")


def scale_facts(name):
    source = source_of(name)
    found = AskScale(Ask(-3, ctypes.sizeof(AskScale), source.card, source.id))
    same(f"asking for the scaling of {name}", user32.DisplayConfigGetDeviceInfo(ctypes.byref(found)), 0)
    return source, found


def set_scale(name, percent):
    """As the settings of Windows do it, at once and without signing out."""
    now = lambda: next((one.percent for one in screens() if one.name == name), None)
    if now() == percent:
        return
    source, found = scale_facts(name)
    wanted = SCALES.index(percent) + found.least
    true(f"{name} can have {percent} %, Windows offers {[SCALES[n - found.least] for n in range(found.least, found.most + 1)]}", found.least <= wanted <= found.most)
    asked = SetScale(Ask(-4, ctypes.sizeof(SetScale), source.card, source.id), wanted)
    same(f"setting {name} to {percent} %", user32.DisplayConfigSetDeviceInfo(ctypes.byref(asked)), 0)
    wait(f"Windows says that {name} has {percent} %", lambda: now() == percent, 10)


def cards_with_screens():
    """The name of each part of the graphics card that a monitor can be on, with whether it is used."""
    found = []
    for n in range(64):
        try:
            one = win32api.EnumDisplayDevices(None, n)
        except Exception:
            break
        # Not those that only copy the picture of another one.
        if one and not one.StateFlags & 8:
            found.append((one.DeviceName, bool(one.StateFlags & 1)))
    return found


def modes_of(name):
    found, n = [], 0
    while True:
        try:
            mode = win32api.EnumDisplaySettings(name, n)
        except Exception:
            return found
        found.append((mode.PelsWidth, mode.PelsHeight))
        n += 1


def how_it_is():
    """Everything that `put_back` needs."""
    percents = {one.name: one.percent for one in screens()}
    return {name: (win32api.EnumDisplaySettings(name, W32.ENUM_CURRENT_SETTINGS), percents.get(name)) for name, is_on in cards_with_screens() if is_on}


def set_mode(name, mode):
    code = win32api.ChangeDisplaySettingsEx(name, mode, 0x10000001)
    true(f"Windows takes {mode.PelsWidth}×{mode.PelsHeight} at {mode.Position_x}, {mode.Position_y} for {name} (it says {code})", code == 0)


def all_at_once():
    same("Windows changes the monitors", win32api.ChangeDisplaySettingsEx(None, None, 0), 0)


def take_away(name):
    mode = win32api.EnumDisplaySettings(name, W32.ENUM_CURRENT_SETTINGS)
    mode.Fields, mode.PelsWidth, mode.PelsHeight = 0x20 | 0x80000 | 0x100000, 0, 0
    set_mode(name, mode)
    all_at_once()
    wait(f"{name} is gone", lambda: name not in [one.name for one in screens()], 12)


def facts_of(name):
    mode = win32api.EnumDisplaySettings(name, W32.ENUM_CURRENT_SETTINGS)
    return mode.Position_x, mode.Position_y, mode.PelsWidth, mode.PelsHeight, mode.DisplayOrientation


def put_back(before):
    names = [name for name, is_on in cards_with_screens() if is_on]
    wanted = lambda mode: (mode.Position_x, mode.Position_y, mode.PelsWidth, mode.PelsHeight, mode.DisplayOrientation)
    if set(names) != set(before) or any(facts_of(name) != wanted(mode) for name, (mode, _) in before.items()):
        for name in names:
            if name not in before:
                take_away(name)
        for name, (mode, _) in before.items():
            mode.Fields = SET
            set_mode(name, mode)
        all_at_once()
        wait("the monitors are as before", lambda: {one.name for one in screens()} == set(before) and all(facts_of(name) == wanted(mode) for name, (mode, _) in before.items()), 12)
    for name, (_, percent) in before.items():
        if percent:
            set_scale(name, percent)


_other = None


def the_other():
    """The name of the second monitor, also when it is taken away."""
    global _other
    if _other:
        return _other
    main = next(one.name for one in screens() if one.is_main)
    others = [(is_on, name) for name, is_on in cards_with_screens() if name != main and modes_of(name)]
    true("there is a second monitor", others)
    # Windows also lists places where no monitor ever was, so it is remembered from when it was on.
    is_on, name = max(others)
    if is_on:
        _other = name
    return name


def set_other(at="right", sizes=SMALL, turned=False):
    """`at`: right or left of the main one, or a place."""
    name, there = the_other(), None
    has = modes_of(name)
    size = next((size for size in sizes if size in has), None)
    true(f"{name} can have one of {sizes}, it has {sorted(set(has))}", size)
    try:
        there = win32api.EnumDisplaySettings(name, W32.ENUM_CURRENT_SETTINGS)
    except Exception:
        pass
    if there is None or not there.PelsWidth:
        # One that is taken away only knows what it had.
        there = win32api.EnumDisplaySettings(name, W32.ENUM_REGISTRY_SETTINGS)
        there.BitsPerPel = 32
    rates = []
    for n in range(4000):
        try:
            mode = win32api.EnumDisplaySettings(name, n)
        except Exception:
            break
        if (mode.PelsWidth, mode.PelsHeight) == size:
            rates.append(mode.DisplayFrequency)
    # 60 where it has that.
    there.DisplayFrequency = min(rates, key=lambda rate: abs(rate - 60))
    there.DisplayOrientation = 1 if turned else 0
    w, h = there.PelsWidth, there.PelsHeight = size[::-1] if turned else size
    x, y = there.Position_x, there.Position_y = {"right": (monitor()[0], 120), "left": (-w, 60)}.get(at, at)
    there.Fields = SET
    set_mode(name, there)
    all_at_once()
    wait(f"{name} has {w}×{h} at {x}, {y}", lambda: next((one.area for one in screens() if one.name == name), None) == (x, y, x + w, y + h), 12)
    return name


def settle(t):
    """Windows and the taskbar need a moment, and the page is drawn again."""
    before = None
    for _ in range(20):
        now = [vars(one) for one in screens()], work_area()
        if now == before:
            break
        before = now
        time.sleep(0.6)
    t.page.to_front()
    wait("the page of the main monitor is as before", lambda: is_like(screen(FREE), Image.fromarray(pattern(FREE).astype(numpy.uint8)), 0), 12)


class Desk:
    """How the monitors are now. A page covers the second one."""

    def __init__(self):
        self.main, self.second = screens()
        self.all = around_all()

    def place(self, x, y, w=320, h=180):
        """On the second one, from its left top."""
        left, top = self.second.area[0] + x, self.second.area[1] + y
        return left, top, left + w, top + h

    @property
    def middle(self):
        left, top, right, bottom = self.second.area
        return (left + right) // 2, (top + bottom) // 2


class Pages:
    def __init__(self, *areas):
        self.areas = areas

    def __enter__(self):
        self.process = subprocess.Popen([sys.executable, __file__, "pages", json.dumps(self.areas)], stdout=subprocess.PIPE, text=True)
        self.handles = [int(self.process.stdout.readline()) for _ in self.areas]
        for area in self.areas:
            left, top, right, bottom = area
            middle = (left + right) // 2 - 40, (top + bottom) // 2 - 40, (left + right) // 2 + 40, (top + bottom) // 2 + 40
            wait("the page of the second monitor", lambda: not what_is_wrong(screen(middle), middle, self.areas), 15)
        return self

    def __exit__(self, *_):
        self.process.kill()
        self.process.wait()


@contextlib.contextmanager
def desk(t, at="right", sizes=SMALL, turned=False, main=100, second=100, page=True):
    before = how_it_is()
    try:
        name = set_other(at, sizes, turned)
        set_scale(name, second)
        set_scale(next(one.name for one in screens() if one.is_main), main)
        settle(t)
        now = Desk()
        same("the scaling of both", (now.main.percent, now.second.percent), (main, second))
        with Pages(now.second.area) if page else contextlib.nullcontext():
            yield now
    finally:
        let_go()
        # A capture screen that is still open would lie on other monitors.
        if [one for one in t.app.windows("OddSnap") if one.size[0] >= 1000 and one.size[1] >= 700]:
            keys("esc")
        put_back(before)
        settle(t)


def there(area, pages=None):
    """What the pages show at this place, and black where there is no monitor. `pages`: those of `Pages`, usually the second
    monitor."""
    left, top, right, bottom = area
    y, x = numpy.mgrid[top:bottom, left:right]
    found = numpy.zeros((bottom - top, right - left, 3), int)
    w, h = monitor()
    on_main = (x >= 0) & (x < w) & (y >= 0) & (y < h)
    found[on_main] = numpy.stack([x & 255, y & 255, (x >> 8) | (y >> 8) << 3], axis=-1)[on_main]
    for a, b, c, d in pages if pages is not None else [one.area for one in screens() if not one.is_main]:
        inside = (x >= a) & (x < c) & (y >= b) & (y < d)
        found[inside] = numpy.stack(far(x, y), axis=-1)[inside]
    return found


def what_is_wrong(picture, area, pages=None):
    """None when every pixel is right."""
    found, wanted = pixels(picture), there(area, pages)
    if found.shape != wanted.shape:
        return f"{picture.width}×{picture.height} pixels, not {area[2] - area[0]}×{area[3] - area[1]}"
    wrong = (found != wanted).any(axis=-1)
    if not wrong.any():
        return None
    y, x = numpy.argwhere(wrong)[0]
    return f"{int(wrong.sum())} of {wrong.size} pixels are not those at {area}; the first at {x}, {y}: {found[y, x].tolist()}, not {wanted[y, x].tolist()}"


def is_exact(what, picture, area, pages=None):
    wrong = what_is_wrong(picture, area, pages)
    if wrong:
        raise Fail(f"{what}: {wrong}")


def covers(t, area):
    return next((one for one in t.app.windows("OddSnap") if one.area == tuple(area)), None)


def open_over(t, area, how=None):
    """The capture screen, which has to lie exactly there."""
    t.app.run(how) if how else keys("alt+shift+s")
    try:
        window = wait(f"a capture screen at {area}", lambda: covers(t, area))
    except Fail:
        raise Fail(f"no capture screen at {area}, but {[one.area for one in t.app.windows('OddSnap')]}") from None
    time.sleep(0.3)
    return window


def is_away(t, area):
    wait("the capture screen is gone", lambda: not covers(t, area))


def taken(t, area, over, count, how=None):
    """The picture of what is dragged there."""
    open_over(t, over, how)
    drag(*area)
    is_away(t, over)
    return t.picture(count=count)


def darker(area, pages=None):
    """How much of its light this place still has."""
    return float(pixels(screen(area)).mean() / there(area, pages).mean())


def is_in(area, where):
    return where[0] <= area[0] and where[1] <= area[1] and area[2] <= where[2] and area[3] <= where[3]


def small_bar(t, scale=1.0):
    """Of a recording or a scrolling capture: 40 px high, times the scaling."""
    high = round(40 * scale)
    return next((one for one in t.app.windows("OddSnap") if abs(one.size[1] - high) <= 2 and 2 * high < one.size[0] < 1000 * scale), None)


def record_at(t, area, scale=1.0, seconds=1.2, meanwhile=None):
    """The file."""
    before = t.app.log().count("perf.recording.start")
    t.app.run("record")
    wait("the screen to choose an area", lambda: covers(t, around_all()))
    time.sleep(0.4)
    drag(*area)
    wait("the bar of the recording", lambda: small_bar(t, scale), 10)
    wait("it records", lambda: t.app.log().count("perf.recording.start") > before, 6)
    time.sleep(0.5)
    if meanwhile:
        meanwhile()
    time.sleep(seconds)
    keys("alt+shift+r")
    wait("the bar is gone", lambda: not small_bar(t, scale), 6)
    return saved(t)


# Sound cards

def guid(text):
    import uuid
    return ctypes.create_string_buffer(uuid.UUID(text).bytes_le, 16)


def call(thing, place, kinds, *values):
    """The function at this place of the table of a COM object."""
    table = ctypes.cast(thing, ctypes.POINTER(ctypes.POINTER(ctypes.c_void_p)))[0]
    return ctypes.WINFUNCTYPE(ctypes.c_long, ctypes.c_void_p, *kinds)(table[place])(thing, *values)


POINTER, NUMBER = ctypes.c_void_p, ctypes.c_uint
OUTPUTS, MICROPHONES = 0, 1


def made(what, kind):
    found = POINTER()
    ctypes.windll.ole32.CoInitializeEx(None, 0)
    same("asking Windows for the sound", ctypes.windll.ole32.CoCreateInstance(guid(what), None, 23, guid(kind), ctypes.byref(found)), 0)
    return found


def all_devices():
    return made("BCDE0395-E52F-467C-8E3D-C4579291692E", "A95664D2-9614-4F35-A746-DE8DB63617E6")


def id_of(device):
    text = POINTER()
    call(device, 5, (POINTER,), ctypes.byref(text))
    try:
        return ctypes.wstring_at(text)
    finally:
        ctypes.windll.ole32.CoTaskMemFree(text)


def sound_devices(flow):
    """Name and id of each that works, in the order of Windows."""
    found, everything, listed, count = [], all_devices(), POINTER(), NUMBER()
    if call(everything, 3, (NUMBER, NUMBER, POINTER), flow, 1, ctypes.byref(listed)):
        return []
    call(listed, 3, (POINTER,), ctypes.byref(count))
    key = ctypes.create_string_buffer(guid("a45c254e-df1c-4efd-8020-67d146a850e0").raw + (14).to_bytes(4, "little"), 20)
    for n in range(count.value):
        device, store, value = POINTER(), POINTER(), ctypes.create_string_buffer(24)
        call(listed, 4, (NUMBER, POINTER), n, ctypes.byref(device))
        call(device, 4, (NUMBER, POINTER), 0, ctypes.byref(store))
        call(store, 5, (POINTER, POINTER), key, value)
        text = POINTER.from_buffer(value, 8).value
        found.append((ctypes.wstring_at(text) if text else "", id_of(device)))
        ctypes.windll.ole32.PropVariantClear(value)
        for thing in (store, device):
            call(thing, 2, ())
    for thing in (listed, everything):
        call(thing, 2, ())
    return found


def usual_device(flow):
    everything, device = all_devices(), POINTER()
    try:
        return None if call(everything, 4, (NUMBER, NUMBER, POINTER), flow, 1, ctypes.byref(device)) else id_of(device)
    finally:
        call(everything, 2, ())


def make_usual(id):
    """As a click on "Set as default" in the settings of Windows."""
    rules = made("870af99c-171d-4f9e-af0d-e63df40c2bc9", "f8679f50-850a-41cf-9c72-430f290290c8")
    for role in range(3):
        # Windows does not know a device for a moment after another one was plugged in.
        answer = lambda: call(rules, 13, (ctypes.c_wchar_p, NUMBER), id, role)
        try:
            wait("it is the usual device", lambda: answer() == 0, 15, 0.5)
        except Fail:
            raise Fail(f"Windows does not take {id} for {role}: {answer():X}; there are {both_lists()}") from None
    call(rules, 2, ())


@contextlib.contextmanager
def usual(flow, id):
    before = usual_device(flow)
    try:
        make_usual(id)
        wait("Windows uses the other device", lambda: usual_device(flow) == id)
        yield
    finally:
        make_usual(before)


class Loudness:
    """What the usual sound card plays, asked for all the time, as the bar in the mixer of Windows shows it."""

    def __enter__(self):
        self.all, self.ends = [], threading.Event()
        self.thread = threading.Thread(target=self.look, daemon=True)
        self.thread.start()
        wait("the loudness", lambda: self.all)
        return self

    def look(self):
        everything, device, meter, now = all_devices(), POINTER(), POINTER(), ctypes.c_float()
        call(everything, 4, (NUMBER, NUMBER, POINTER), OUTPUTS, 1, ctypes.byref(device))
        call(device, 3, (POINTER, NUMBER, POINTER, POINTER), guid("C02216F6-8C67-4B5B-9D00-D008E73E0064"), 23, None, ctypes.byref(meter))
        while not self.ends.is_set():
            call(meter, 3, (POINTER,), ctypes.byref(now))
            self.all.append((time.time(), now.value))
            time.sleep(0.005)

    def most(self, since, until=None):
        return max((loud for at, loud in self.all if since <= at <= (until or time.time())), default=0.0)

    def __exit__(self, *_):
        self.ends.set()
        self.thread.join(3)


def listens(app, id):
    """Whether the app has this device open and running, as the mixer of Windows knows it."""
    everything, device, manager, listed, count = all_devices(), POINTER(), POINTER(), POINTER(), NUMBER()
    same("the device", call(everything, 5, (ctypes.c_wchar_p, POINTER), id, ctypes.byref(device)), 0)
    same("its mixer", call(device, 3, (POINTER, NUMBER, POINTER, POINTER), guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F"), 23, None, ctypes.byref(manager)), 0)
    same("who uses it", call(manager, 5, (POINTER,), ctypes.byref(listed)), 0)
    call(listed, 3, (POINTER,), ctypes.byref(count))
    found = False
    for n in range(count.value):
        one, more, state, process = POINTER(), POINTER(), NUMBER(), NUMBER()
        call(listed, 4, (NUMBER, POINTER), n, ctypes.byref(one))
        call(one, 3, (POINTER,), ctypes.byref(state))
        call(one, 0, (POINTER, POINTER), guid("BFB7FF88-7239-4FC9-8FA2-07C950BE9C6D"), ctypes.byref(more))
        call(more, 14, (POINTER,), ctypes.byref(process))
        found |= state.value == 1 and process.value == app
        for thing in (more, one):
            call(thing, 2, ())
    for thing in (listed, manager, device, everything):
        call(thing, 2, ())
    return found


def made_up_cards():
    """What Windows calls each made-up sound card."""
    script = "Get-PnpDevice -Class MEDIA -PresentOnly -ErrorAction Ignore | Where-Object InstanceId -like 'ROOT\\*' | ForEach-Object { $_.InstanceId }"
    return [line.strip() for line in powershell(script).splitlines() if line.strip()]


def pnp(what, card):
    done = subprocess.run(["pnputil", what, card], capture_output=True, text=True, errors="replace", timeout=60, creationflags=NO_WINDOW)
    # 3010: some of it only after starting the computer again.
    true(f"pnputil {what}: {done.returncode} {done.stdout[-300:]}", done.returncode in (0, 3010))


def both_lists():
    return sound_devices(OUTPUTS), sound_devices(MICROPHONES)


@contextlib.contextmanager
def two_cards():
    """One more sound card, plugged in as devices.ps1 does it with the first. Gives outputs and microphones."""
    before, known = both_lists(), made_up_cards()
    true(f"there is a sound card {before}", all(before))
    usually = [usual_device(flow) for flow in (OUTPUTS, MICROPHONES)]
    work = Path(os.environ["RUNNER_TEMP"]) / "devices"
    program = next((one for one in work.rglob("nefconc.exe") if "x64" in str(one)), None)
    driver = next((work / "sound").rglob("*.inf"), None)
    true(f"devices.ps1 left its installer and the sound driver in {work}", program and driver)
    try:
        # Only the card. Installing the driver again starts the first card again too, and then Windows takes it for a new one.
        done = subprocess.run([str(program), "--create-device-node", "--hardware-id", "ROOT\\VirtualAudioDriver", "--class-name", "MEDIA", "--class-guid", "4d36e96c-e325-11ce-bfc1-08002be10318"],
                              capture_output=True, text=True, errors="replace", timeout=90, creationflags=NO_WINDOW)
        print("     ", (done.stdout + done.stderr).strip()[-200:])
        subprocess.run(["pnputil", "/scan-devices"], capture_output=True, timeout=60, creationflags=NO_WINDOW)
        try:
            wait("Windows has two outputs and two microphones", lambda: all(len(one) > len(other) for one, other in zip(both_lists(), before)), 40, 0.5)
        except Fail as why:
            about = powershell("Get-PnpDevice -Class MEDIA, AudioEndpoint -ErrorAction Ignore | ForEach-Object { \"$($_.Status) $($_.Problem) $($_.InstanceId)\" }")
            raise Fail(f"nothing was looked at: {why}; before {before}, now {both_lists()}; {about}") from None
        # Windows may take the new one for everything. Here the first stays the usual one.
        for id in usually:
            make_usual(id)
        yield both_lists()
    finally:
        for card in made_up_cards():
            if card not in known:
                pnp("/remove-device", card)
        try:
            wait("the sound cards are as before", lambda: [sorted(one) for one in both_lists()] == [sorted(one) for one in before], 30, 0.5)
        except Fail:
            # That is about Windows, not about OddSnap.
            print("      the second sound card stays:", both_lists(), "before:", before)
        for id, there in zip(usually, both_lists()):
            if id in [one for _, one in there]:
                make_usual(id)


@contextlib.contextmanager
def comes_back():
    """Whatever happens to the sound card here, it works afterwards."""
    before, known = both_lists(), made_up_cards()
    try:
        yield known
    finally:
        for card in known:
            subprocess.run(["pnputil", "/enable-device", card], capture_output=True, timeout=60, creationflags=NO_WINDOW)
        for service in ("AudioEndpointBuilder", "Audiosrv"):
            subprocess.run(["net", "start", service], capture_output=True, timeout=60, creationflags=NO_WINDOW)
        wait("the sound card is there again", lambda: both_lists() == before, 40, 0.5)


class Playing:
    def __init__(self, kind="tone", left=440, right=660, loud=0.3, seconds=40, device=None):
        self.how = {"kind": kind, "left": left, "right": right, "loud": loud, "seconds": seconds, "device": device}

    def __enter__(self):
        WORK.mkdir(exist_ok=True)
        self.how["log"] = str(WORK / f"playing-{time.time_ns()}.txt")
        self.process = subprocess.Popen([sys.executable, __file__, "play", json.dumps(self.how)], stderr=subprocess.PIPE, text=True)
        try:
            wait("it plays", lambda: any(samples > 0 for _, samples in self.told()) or self.process.poll() is not None, 15)
            true("the player goes on", self.process.poll() is None)
        except Fail as why:
            self.__exit__()
            raise Fail(f"{why} {self.process.stderr.read()}") from None
        return self

    def told(self):
        file = Path(self.how["log"])
        lines = file.read_text(encoding="utf-8").split("\n")[:-1] if file.exists() else []
        return [(float(at), int(samples)) for at, samples in (line.split() for line in lines)]

    @property
    def began(self):
        """The time of day of its first sample. The counter goes on in steps, so it is late rather than early."""
        return float(numpy.percentile([at - samples / RATE for at, samples in self.told() if samples > 0], 10))

    def __exit__(self, *_):
        self.process.kill()
        self.process.wait()


def sound_of(file):
    """Samples from -1 to 1, one column for each channel."""
    channels = int(about(file)["sound"]["channels"])
    raw = tell("ffmpeg", "-v", "error", "-i", file, "-vn", "-ar", RATE, "-f", "f32le", "-c:a", "pcm_f32le", "-")
    return numpy.frombuffer(raw, "<f4").reshape(-1, channels)


def tones(samples):
    """The strongest frequency of one second, how loud it is, and its share of all that is heard."""
    strength = abs(numpy.fft.rfft(samples * numpy.hanning(len(samples)))) / len(samples) * 4
    at = int(strength[20:].argmax()) + 20
    near_it = (strength[max(0, at - 4):at + 5] ** 2).sum()
    return at * RATE / len(samples), float(strength[at]), float(near_it / max((strength ** 2).sum(), 1e-12))


def middle_second(sound):
    start = max(0, len(sound) // 2 - RATE // 2)
    true(f"{len(sound) / RATE:.1f} seconds of sound", len(sound) >= RATE)
    return sound[start:start + RATE]


def loud(sound):
    return float(abs(sound).max()) if len(sound) else 0.0


def beeps_in(sound):
    """When each beep starts, and which of the eight it is."""
    one = sound.mean(axis=1)
    long, hop = 960, 240
    count = (len(one) - long) // hop
    parts = numpy.lib.stride_tricks.sliding_window_view(one, long)[::hop][:count] * numpy.hanning(long)
    waves = numpy.exp(-2j * numpy.pi * numpy.outer(numpy.arange(long), BEEPS) / RATE)
    strength = abs(parts @ waves)
    which, level = strength.argmax(axis=1), strength.max(axis=1)
    if not len(level) or level.max() < 0.05:
        return []
    is_loud, found, n = level > level.max() / 2, [], 0
    while n < count:
        end = n
        while end < count and is_loud[end] and which[end] == which[n]:
            end += 1
        # Shorter is only the edge of another one.
        if (end - n) * hop / RATE > LONG / 2:
            found.append(((n * hop + long / 2) / RATE, int(which[n])))
        n = max(end, n + 1)
    return found


def is_in_step(file, playing, parts):
    """Compares the sound with the clock in the pictures. `parts`: from when to when it surely recorded, by the time of day."""
    shown = [(at, when(n)) for at, n in clocks(file)]
    at, real = numpy.array(shown).T
    jumps = [n for n in range(len(real) - 1) if real[n + 1] - real[n] - (at[n + 1] - at[n]) > 0.8]
    began, heard, late = playing.began, [], []
    for start, which in beeps_in(sound_of(file)):
        if any(at[n] - 0.1 < start < at[n + 1] + 0.1 for n in jumps) or not at[0] < start < at[-1]:
            continue
        by_picture = float(numpy.interp(start, at, real))
        # The one of this kind that was played nearest to that.
        turn_of_it = round(((by_picture - began) / STEP - which) / len(BEEPS))
        number = which + len(BEEPS) * turn_of_it
        heard.append(number)
        late.append(by_picture - began - number * STEP)
    true(f"{len(late)} beeps are heard", len(late) >= 4)
    facts = f"the sound is {numpy.median(late) * 1000:+.0f} ms from the picture, from {min(late) * 1000:+.0f} to {max(late) * 1000:+.0f}"
    print("     ", facts)
    true(facts, max(abs(one) for one in late) <= 0.15)
    wanted = {n for n in range(400) if any(start + 0.3 < began + n * STEP < end - 0.4 for start, end in parts)}
    # One can lie at the cut of a pause.
    missing = sorted(wanted - set(heard))
    true(f"beeps that are missing: {missing} of {len(wanted)}", len(missing) <= len(parts) - 1)
    same("beeps that are heard twice", len(heard) - len(set(heard)), 0)
    return set(heard)


def being_written(ending):
    """Channels and rate of a sound file while it is recorded."""
    def look():
        file = next(iter((CAPTURES / "Videos").glob(f"*{ending}.wav")), None)
        head = file.read_bytes()[:44] if file else b""
        return (int.from_bytes(head[22:24], "little"), int.from_bytes(head[24:28], "little"), int.from_bytes(head[34:36], "little")) if len(head) == 44 else None
    return wait(f"a file *{ending}.wav", look, 5)


# The camera

SAMPLE = Path("C:/OddSnapCamera/VCamSample.exe")
WINRT = r"""
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$all = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 }
$one = $all | Where-Object { $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' } | Select-Object -First 1
$none = $all | Where-Object { $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncAction' } | Select-Object -First 1
function Get-Answer($asked, $kind) { $task = $one.MakeGenericMethod($kind).Invoke($null, @($asked)); if (-not $task.Wait(20000)) { throw 'no answer' }; $task.Result }
function Wait-Done($asked) { $task = $none.Invoke($null, @($asked)); if (-not $task.Wait(20000)) { throw 'no answer' } }
[void][Windows.Devices.Enumeration.DeviceInformation, Windows.Devices.Enumeration, ContentType = WindowsRuntime]
[void][Windows.Devices.Enumeration.DeviceInformationCollection, Windows.Devices.Enumeration, ContentType = WindowsRuntime]
$cameras = Get-Answer ([Windows.Devices.Enumeration.DeviceInformation]::FindAllAsync([Windows.Devices.Enumeration.DeviceClass]::VideoCapture)) ([Windows.Devices.Enumeration.DeviceInformationCollection])
"""
LIST_THEM = WINRT + r"""
[Console]::OutputEncoding = [Text.Encoding]::UTF8
foreach ($camera in $cameras) { if ($camera.IsEnabled) { "camera`t$($camera.Id)`t$($camera.Name)" } }
"""
# Another program that has the camera for itself, and takes a photo over and over.
PHOTOS = WINRT + r"""
foreach ($name in 'Capture.MediaCapture, Windows.Media.Capture', 'Capture.MediaCaptureInitializationSettings, Windows.Media.Capture', 'MediaProperties.ImageEncodingProperties, Windows.Media.MediaProperties') {
    [void][Type]::GetType("Windows.Media.$name, ContentType=WindowsRuntime", $true)
}
[void][Windows.Storage.StorageFolder, Windows.Storage, ContentType = WindowsRuntime]
[void][Windows.Storage.StorageFile, Windows.Storage, ContentType = WindowsRuntime]
$settings = New-Object Windows.Media.Capture.MediaCaptureInitializationSettings
$settings.VideoDeviceId = $cameras[0].Id
$settings.StreamingCaptureMode = [Windows.Media.Capture.StreamingCaptureMode]::Video
$settings.SharingMode = [Windows.Media.Capture.MediaCaptureSharingMode]::ExclusiveControl
$capture = New-Object Windows.Media.Capture.MediaCapture
Wait-Done ($capture.InitializeAsync($settings))
$folder = Get-Answer ([Windows.Storage.StorageFolder]::GetFolderFromPathAsync($env:PHOTOS)) ([Windows.Storage.StorageFolder])
for ($n = 0; $n -lt [int]$env:COUNT; $n++) {
    $file = Get-Answer ($folder.CreateFileAsync("photo-$n.png")) ([Windows.Storage.StorageFile])
    Wait-Done ($capture.CapturePhotoToStorageFileAsync([Windows.Media.MediaProperties.ImageEncodingProperties]::CreatePng(), $file))
    [Console]::Out.WriteLine("photo $n")
    Start-Sleep -Milliseconds 400
}
$capture.Dispose()
"""


def cameras():
    """Id and name of each, as Windows tells every app."""
    return [tuple(line.rstrip("\r").split("\t")[1:3]) for line in powershell(LIST_THEM).splitlines() if line.startswith("camera\t")]


class OtherProgram:
    """Uses the camera too."""

    def __init__(self, count=200):
        self.count, self.told = count, []

    def __enter__(self):
        self.folder = WORK / f"photos-{time.time_ns()}"
        self.folder.mkdir(parents=True)
        self.process = subprocess.Popen(["powershell", "-NoProfile", "-MTA", "-ExecutionPolicy", "Bypass", "-Command", PHOTOS], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, creationflags=NO_WINDOW,
                                        env=os.environ | {"PHOTOS": str(self.folder.absolute()).replace("/", "\\"), "COUNT": str(self.count)})
        threading.Thread(target=lambda: [self.told.append(time.time()) for line in self.process.stdout if line.startswith("photo")], daemon=True).start()
        try:
            wait("a photo of another program", lambda: self.told or self.process.poll() is not None, 40)
            true("the other program goes on", self.told)
        except Fail as why:
            self.__exit__()
            raise Fail(f"{why} {self.process.stderr.read()[-600:]}") from None
        return self

    def photo(self):
        with Image.open(self.folder / "photo-0.png") as picture:
            return picture.convert("RGB")

    def __exit__(self, *_):
        self.process.kill()
        self.process.wait()


_photo = None


def photo():
    """What the camera sees, by another program. Only its numbers in the middle change."""
    global _photo
    if _photo is None:
        with OtherProgram(1) as other:
            _photo = other.photo()
    return _photo


def is_sample(name="VCamSample.exe"):
    return name.lower() in subprocess.run(["tasklist", "/FI", f"IMAGENAME eq {name}", "/NH"], capture_output=True, text=True, errors="replace", creationflags=NO_WINDOW).stdout.lower()


def unplug_camera():
    subprocess.run(["taskkill", "/F", "/IM", SAMPLE.name], capture_output=True, creationflags=NO_WINDOW)


@contextlib.contextmanager
def camera_comes_back():
    true("the made-up camera is there", SAMPLE.exists() and is_sample())
    before = cameras()
    try:
        yield
    finally:
        if not is_sample():
            # Minimized, or its window would be in the pictures.
            how = subprocess.STARTUPINFO(dwFlags=subprocess.STARTF_USESHOWWINDOW, wShowWindow=7)
            subprocess.Popen([str(SAMPLE)], startupinfo=how, cwd=SAMPLE.parent)
        wait("the camera is there again", lambda: len(cameras()) == len(before), 40, 0.5)


GRAY = {"area": (200, 150, 1300, 950), "color": (128, 128, 128)}
SEEN = (300, 200, 1100, 800)
SHARES = (0.20, 0.28, 0.36)
CORNERS = ("bottom right", "bottom left", "top right", "top left")
CAMERA = PLAIN | {"RecordWebcam": True, "WebcamDeviceId": None, "WebcamPosition": 0, "WebcamSize": 1}


def camera_in(picture):
    """Where it is on the gray: left, top, right, bottom. None when there is none. It has no gray itself."""
    other = abs(picture.astype(int) - 128).max(axis=-1) > 45
    ys, xs = numpy.flatnonzero(other.sum(axis=1) > 8), numpy.flatnonzero(other.sum(axis=0) > 8)
    return (int(xs[0]), int(ys[0]), int(xs[-1]) + 1, int(ys[-1]) + 1) if len(xs) and len(ys) else None


def camera_place(size, corner, share):
    """As FEATURES.md says it."""
    w, h = size
    shape = photo().width / photo().height
    margin = max(8, round(min(w, h) * 0.03))
    high = h * SHARES[share]
    wide = high * shape
    if wide > w / 2 - margin:
        wide = w / 2 - margin
        high = wide / shape
    left = margin if "left" in corner else w - margin - wide
    top = margin if "top" in corner else h - margin - high
    return tuple(round(n) for n in (left, top, left + wide, top + high))


def with_camera(t, area=SEEN, seconds=6.0, is_on=True):
    """The file and its last picture. The made-up camera sometimes gives nothing for many seconds, to any program."""
    for more in (0, 10, 14):
        shutil.rmtree(CAPTURES, ignore_errors=True)
        t.app.calm()
        record(t, area)
        time.sleep(seconds + more)
        stop(t)
        file = saved(t)
        picture = last_of(file)
        if not is_on or camera_in(picture):
            break
        print("      the made-up camera gave no picture, so once more")
    return file, picture


def last_of(file):
    return pictures(file, "-sseof", "-0.7")[-1]


def looks_like(picture, wanted):
    """From -1 to 1, without the numbers in the middle."""
    small = lambda one: numpy.asarray(one.convert("RGB").resize((40, 30), Image.BOX)).astype(float)
    one, other = small(picture), small(wanted)
    keep = numpy.ones((30, 40), bool)
    keep[8:22, 8:32] = False
    keep[:2], keep[-2:], keep[:, :2], keep[:, -2:] = False, False, False, False
    return float(numpy.corrcoef(one[keep].ravel(), other[keep].ravel())[0, 1])


# What there is

@check("the monitor, the sound card, the microphone and the camera are there", settings=PLAIN)
def _(t):
    found = screens()
    outputs, microphones = both_lists()
    seen = cameras()
    for what in ([(one.name, one.area, f"{one.percent} %") for one in found], outputs, microphones, seen, made_up_cards()):
        print("     ", what)
    print("     ", "the second monitor can have", sorted(set(modes_of(the_other()))))
    missing = [name for name, is_there in (("a second monitor", len(found) == 2), ("an output for sound", outputs), ("a microphone", microphones), ("a camera", seen)) if not is_there]
    same("missing", missing, [])
    for one in found:
        _, facts = scale_facts(one.name)
        same(f"the scaling of {one.name} in both ways Windows tells it", SCALES[facts.now - facts.least], one.percent)


# Choosing devices

AUDIO = (("Record microphone", "RecordMicrophone", "Microphone input device", "MicrophoneDeviceId"), ("Record desktop audio", "RecordDesktopAudio", "Desktop audio output device", "DesktopAudioDeviceId"))
GONE = {"MicrophoneDeviceId": "{0.0.1.00000000}.{11111111-2222-3333-4444-555555555555}", "DesktopAudioDeviceId": "{0.0.0.00000000}.{11111111-2222-3333-4444-555555555555}", "WebcamDeviceId": "\\\\?\\gone"}


def shows(pane, name, wanted):
    """What a closed list says. The names come a moment after the page."""
    box = pane.see(name, LIST)
    try:
        wait(f"{name} says {wanted}", lambda: pane.read() and wanted in pane.inner(pane.visible(name, LIST) or box), 4)
    except Fail:
        raise Fail(f"{name} says {pane.inner(pane.visible(name, LIST) or box)}, not {wanted!r}") from None


@check("the page lists what Windows has", settings=PLAIN)
def _(t):
    begin(t, PLAIN)
    pane = Pane(t, "Recording")
    for (_, _, name, _), devices in zip(AUDIO, (sound_devices(MICROPHONES), sound_devices(OUTPUTS))):
        shows(pane, name, devices[0][0])
    shows(pane, "Camera", cameras()[0][1])
    for text in ("No microphone found", "No audio output found", "No camera found."):
        same(f"{text!r}", pane.is_there(text, TEXT), False)


@check("the names of devices in German", "Device names are never translated", settings=PLAIN)
def _(t):
    names = [sound_devices(flow)[0][0] for flow in (MICROPHONES, OUTPUTS)] + [cameras()[0][1]]
    begin(t, PLAIN | {"InterfaceLanguage": "de"})
    pane = Pane(t)
    page = pane.menu(True)[4].name
    true(f"the page has a German name: {page}", page != "Recording")
    pane.go(page)

    def missing():
        shown = [text for part in pane.all if part.is_shown and LIST(part) for text in pane.inner(part)]
        return [name for name in names if name not in found and name not in shown] if not found.update(shown) else []
    found = set()
    pane.look(lambda: not missing())
    same("names that are not there as Windows says them", [name for name in names if name not in found], [])


@check("choosing a microphone and an output", settings=PLAIN)
def _(t):
    with two_cards() as (outputs, microphones):
        begin(t, PLAIN)
        pane = Pane(t, "Recording")
        for (switch, on, name, key), devices in zip(AUDIO, (microphones, outputs)):
            pane.flip(switch, on, True)
            first_two = [(devices[1][0], devices[1][1], 1), (devices[0][0], devices[0][1], 0)]
            true(f"two different names: {devices}", devices[0][0] != devices[1][0])
            pane.choose(name, key, first_two)
            pane.choose(name, key, first_two[:1])
            shows(pane, name, devices[1][0])
        pane.close()
        t.app.restart()
        pane = Pane(t, "Recording")
        for (switch, on, name, key), devices in zip(AUDIO, (microphones, outputs)):
            true(f"{switch} is still on", pane.see(switch, SWITCH).has("on"))
            shows(pane, name, devices[1][0])
            is_saved(t, key, devices[1][1])
        pane.close()
        # It counts: only what the chosen one plays is recorded.
        is_saved(t, "RecordMicrophone", True)
        t.page.to_front()
        with Playing(left=500, right=500, device=outputs[0][1]), Playing(left=900, right=900, device=outputs[1][1]):
            record(t)
            time.sleep(2.5)
            stop(t)
            file = saved(t)
        heard, level, share = tones(middle_second(sound_of(file))[:, 0])
        true(f"{heard:.0f} Hz are heard, with {share:.2f} of the sound", abs(heard - 900) <= 2 and share > 0.95)


@check("the lists begin with the usual device of Windows", "Microphone list, default is the system's microphone", "Desktop audio device list, default is the system's output", settings=PLAIN)
def _(t):
    with two_cards() as (outputs, microphones):
        for n in (1, 0):
            with usual(MICROPHONES, microphones[n][1]), usual(OUTPUTS, outputs[n][1]):
                begin(t, PLAIN)
                pane = Pane(t, "Recording")
                shows(pane, "Microphone input device", microphones[n][0])
                shows(pane, "Desktop audio output device", outputs[n][0])
                pane.close()


@check("devices that are gone in the settings", "A device that is gone falls back to the first in the list", "Camera list falls back to the first camera", settings=PLAIN)
def _(t):
    # The usual one of Windows is the first, and it is also the one that is recorded then.
    with two_cards() as (outputs, microphones), usual(OUTPUTS, outputs[1][1]), usual(MICROPHONES, microphones[1][1]):
        begin(t, PLAIN | GONE | {"RecordWebcam": True})
        pane = Pane(t, "Recording")
        shows(pane, "Microphone input device", microphones[1][0])
        shows(pane, "Desktop audio output device", outputs[1][0])
        shows(pane, "Camera", cameras()[0][1])
    # It is only shown. The one that was chosen can be plugged in again.
    same("what is saved", [setting(t, key) for key in GONE], list(GONE.values()))


@check("the camera in the settings", "Camera corner: Bottom right, Bottom left, Top right, Top left", "Camera size: Small, Medium, Large", "Camera placement is hidden while the camera is off",
       "Position and size are only shown when the camera is on", settings=PLAIN)
def _(t):
    begin(t, {key: value for key, value in PLAIN.items() if not key.startswith("RecordWebcam")})
    pane = Pane(t, "Recording")
    pane.see("Show camera in recordings", SWITCH)
    same("the placement while the camera is off", (pane.is_there("Camera position", LIST), pane.is_there("Camera size", LIST)), (False, False))
    pane.flip("Show camera in recordings", "RecordWebcam", True)
    pane.see("Camera position", LIST)
    pane.shows(pane.see("Camera size", LIST), "Medium")
    pane.choose("Camera position", "WebcamPosition", [(name, n, n) for n, name in ((1, "Bottom left"), (2, "Top right"), (3, "Top left"), (0, "Bottom right"))], "Bottom right")
    pane.choose("Camera size", "WebcamSize", [("Small", 0, 0), ("Large", 2, 2), ("Medium", 1, 1)], "Medium")
    pane.choose("Camera position", "WebcamPosition", [("Top left", 3, 3)])
    pane.choose("Camera size", "WebcamSize", [("Large", 2, 2)])
    pane.close()
    t.app.restart()
    pane = Pane(t, "Recording")
    pane.shows(pane.see("Camera position", LIST), "Top left")
    pane.shows(pane.see("Camera size", LIST), "Large")
    pane.flip("Show camera in recordings", "RecordWebcam", False)
    wait("the placement is gone", lambda: pane.read() and not pane.is_there("Camera position", LIST) and not pane.is_there("Camera size", LIST))


# Sound in recordings

DESKTOP = PLAIN | {"RecordDesktopAudio": True, "DesktopAudioDeviceId": None}
MICROPHONE = PLAIN | {"RecordMicrophone": True, "MicrophoneDeviceId": None}
BOTH = DESKTOP | MICROPHONE | {"RecordDesktopAudio": True}


def heard_in(t, seconds=2.5, meanwhile=None):
    record(t)
    if meanwhile:
        meanwhile()
    time.sleep(seconds)
    stop(t)
    return saved(t)


for _format, _ending, _codec, _lines in ((1, "mp4", "aac", ("Desktop sound is 48 kHz stereo", "Sound is added to the video after Stop", "MP4 and MKV sound is AAC")), (2, "webm", "opus", ("WebM sound is Opus",)),
                                         (3, "mkv", "aac", ("MP4 and MKV sound is AAC",))):
    @check(f"desktop sound in {_ending.upper()}", "Either can be recorded alone", *_lines, settings=DESKTOP | {"RecordingFormat": _format})
    def _(t, ending=_ending, codec=_codec):
        def meanwhile():
            same("channels, rate and bits while it is recorded", being_written("_desktop"), (2, 48000, 16))
            same("sound of a microphone", [name for name in videos() if "_mic" in name], [])

        with Playing(left=440, right=660):
            file = heard_in(t, meanwhile=meanwhile)
        same("the file", file, CAPTURES / "Videos" / f"shot.{ending}")
        same("files that are left", videos(), [file.name])
        found = about(file)
        same("the sound", (found["sound"]["codec_name"], found["sound"]["sample_rate"], found["sound"]["channels"]), (codec, "48000", 2))
        sound = middle_second(sound_of(file))
        for ear, wanted in enumerate((440, 660)):
            heard, level, share = tones(sound[:, ear])
            print(f"      {heard:.0f} Hz at {level:.3f}, {share:.3f} of the sound")
            true(f"{heard:.0f} Hz for ear {ear}, with {share:.2f} of the sound and {level:.3f} loud", abs(heard - wanted) <= 2 and share > 0.95 and level > 0.05)
        true(f"it is as long as the picture: {len(sound_of(file)) / RATE:.2f} and {found['length']:.2f}", abs(len(sound_of(file)) / RATE - found["length"]) < 0.3)


@check("the microphone alone", "Either can be recorded alone", "Microphone is 48 kHz mono", settings=MICROPHONE)
def _(t):
    def meanwhile():
        same("channels, rate and bits while it is recorded", being_written("_mic"), (1, 48000, 16))
        same("sound of the desktop", [name for name in videos() if "_desktop" in name], [])

    # What is played must not be in it, unless the made-up card leads it back to its microphone.
    with Playing(left=440, right=440):
        file = heard_in(t, meanwhile=meanwhile)
    same("files that are left", videos(), [file.name])
    found = about(file)
    same("the sound", (found["sound"]["codec_name"], found["sound"]["sample_rate"]), ("aac", "48000"))
    sound = sound_of(file)
    heard, level, share = tones(middle_second(sound)[:, 0])
    print(f"      the made-up microphone gives {heard:.0f} Hz at {level:.5f}, at most {loud(sound):.5f}")
    true(f"it is as long as the picture: {len(sound) / RATE:.2f} and {found['length']:.2f}", abs(len(sound) / RATE - found["length"]) < 0.3)


# The made-up microphone is silent, so this proves how loud the desktop stays, but not that a voice is in it.
@check("both together", settings=DESKTOP)
def _(t):
    alone = {}
    for wanted in (0.2, 1.0):
        with Playing(left=440, right=440, loud=wanted):
            alone[wanted] = loud(middle_second(sound_of(heard_in(t))))
    true(f"what is as loud as it can be is so in the file: {alone[1.0]:.3f}", alone[1.0] > 0.97)
    t.app.start(BOTH)
    t.page.to_front()
    both = {}
    for wanted in (0.2, 1.0):
        with Playing(left=440, right=440, loud=wanted):
            file = heard_in(t, meanwhile=lambda: (being_written("_desktop"), being_written("_mic")))
        same("tracks with sound", len([one for one in json.loads(tell("ffprobe", "-v", "error", "-show_streams", "-of", "json", file))["streams"] if one["codec_type"] == "audio"]), 1)
        both[wanted] = loud(middle_second(sound_of(file)))
    print("     ", alone, both)
    true(f"as loud as alone: {both[0.2]:.3f}, {alone[0.2]:.3f}", abs(both[0.2] / alone[0.2] - 1) < 0.1)
    # The peaks end at 0.95. The codec adds or takes a little.
    true(f"peaks are held back: {both[1.0]:.3f}", 0.85 < both[1.0] < 0.975)


@check("sound that starts later stays in step", "Silence is filled in, so later sound does not move forward", "Sound stays in step within 150 ms", settings=DESKTOP)
def _(t):
    with Clock(t):
        record(t, CLOCK)
        # Nothing plays, so Windows gives nothing to record.
        time.sleep(3)
        silent = time.time()
        with Playing("beeps") as playing:
            time.sleep(4)
            between = time.time()
        time.sleep(2)
        with Playing("beeps") as later:
            began = time.time()
            time.sleep(4)
            ended = time.time()
            stop(t)
            file = saved(t)
        sound = sound_of(file)
        shown = [(at, when(n)) for at, n in clocks(file)]
        # Both have the same beeps, so each is compared alone.
        whole = tell_apart(file, sound, shown, between + 1)
    is_in_step(whole[0], playing, [(silent + 0.6, between - 0.3)])
    is_in_step(whole[1], later, [(began, ended)])
    quiet = sound[round(0.3 * RATE):round((silent - shown[0][1] - 0.3) * RATE)]
    true(f"it is silent before: {loud(quiet):.4f} for {len(quiet) / RATE:.1f} s", len(quiet) > RATE and loud(quiet) < 0.01)


def tell_apart(file, sound, shown, cut):
    """Two copies of a recording, each with the sound of only one side of a time of day."""
    middle = round(float(numpy.interp(cut, [real for _, real in shown], [at for at, _ in shown])) * RATE)
    made_files = []
    for n, part in enumerate((slice(middle, None), slice(None, middle))):
        less = sound.copy()
        less[part] = 0
        raw, to = WORK / f"part-{n}.f32", WORK / f"part-{n}.mkv"
        raw.write_bytes(less.astype("<f4").tobytes())
        tell("ffmpeg", "-y", "-v", "error", "-i", file, "-f", "f32le", "-ar", RATE, "-ac", sound.shape[1], "-i", raw, "-map", "0:v", "-map", "1:a", "-c:v", "copy", "-c:a", "pcm_s16le", to)
        made_files.append(to)
    return made_files


@check("sound of a longer recording", "Sound stays in step within 150 ms", settings=DESKTOP)
def _(t):
    with Clock(t), Playing("beeps") as playing:
        began = record(t, CLOCK)
        time.sleep(20)
        ended = time.time()
        stop(t)
        file = saved(t)
        is_in_step(file, playing, [(began, ended)])


@check("Pause with sound", "Paused time is cut out, with no gap in picture or sound", settings=DESKTOP)
def _(t):
    with Clock(t), Playing("beeps") as playing:
        began = record(t, CLOCK)
        time.sleep(3)
        paused = time.time()
        t.app.press("Pause")
        t.app.part("Resume")
        off = time.time()
        time.sleep(3)
        resumed = time.time()
        t.app.press("Resume")
        t.app.part("Pause")
        on = time.time()
        time.sleep(3)
        ended = time.time()
        stop(t)
        file = saved(t)
        heard = is_in_step(file, playing, [(began, paused), (on, ended)])
        during = [n for n in heard if off + 0.1 < playing.began + n * STEP < resumed - LONG]
        same("beeps that were played during the pause", during, [])
        length = about(file)["length"]
        true(f"{length:.1f} seconds, it was recording for about {paused - began + ended - on:.1f}", abs(length - (paused - began + ended - on)) < 2.4)
        gap = numpy.diff([at for at, _ in beeps_in(sound_of(file))])
        true(f"no gap in the sound: {gap.max():.2f}", gap.max() < 2 * STEP + 0.1)


LOUD = {"MuteSounds": False, "SoundVolume": 100}


@check("OddSnap is not in its own recording", "Recording does not contain its own start sound", "OddSnap makes no sounds while desktop sound is recorded", settings=PLAIN | LOUD)
def _(t):
    with Loudness() as card:
        began = time.time()
        t.app.run("fullscreen")
        t.file("png")
        time.sleep(0.6)
        true(f"a capture is heard otherwise: {card.most(began):.3f}", card.most(began) > 0.01)
        began = time.time()
        record(t)
        true(f"the start of a recording is heard: {card.most(began):.3f}", card.most(began) > 0.01)
        stop(t)
        saved(t)
        t.app.start(DESKTOP | LOUD)
        t.page.to_front()
        time.sleep(0.5)
        began = time.time()
        record(t)
        time.sleep(0.5)
        true(f"with desktop sound it is not: {card.most(began):.4f}", card.most(began) < 0.001)
        time.sleep(1)
        silent = time.time()
        t.app.run("fullscreen")
        wait("a capture during the recording", lambda: len(t.files("png")) == 2)
        time.sleep(1.5)
        true(f"that is not heard: {card.most(silent):.4f}", card.most(silent) < 0.001)
        stop(t)
        file = saved(t)
    sound = sound_of(file)
    true(f"nothing is in the file: {loud(sound):.4f}", loud(sound) < 0.003)


@check("chosen devices that are gone, with one sound card", "A device that is gone falls back to the first in the list", "A chosen device that is gone is replaced by the default", settings=PLAIN)
def _(t):
    outputs, microphones = both_lists()
    true(f"there is a sound card: {outputs} {microphones}", outputs and microphones)
    begin(t, PLAIN | GONE)
    pane = Pane(t, "Recording")
    shows(pane, "Microphone input device", microphones[0][0])
    shows(pane, "Desktop audio output device", outputs[0][0])
    pane.close()
    same("what is saved", [setting(t, key) for key in GONE], list(GONE.values()))
    t.app.start(BOTH | GONE)
    t.page.to_front()

    def is_used():
        being_written("_mic")
        true("the microphone that is there is used", listens(t.app.process.pid, microphones[0][1]))

    with Playing(left=500, right=500):
        file = heard_in(t, 2, is_used)
    heard, _, share = tones(middle_second(sound_of(file))[:, 0])
    true(f"{heard:.0f} Hz are heard, with {share:.2f} of the sound", abs(heard - 500) <= 2 and share > 0.95)


@check("the usual output, and one that was chosen", "Microphone and output device can be chosen; the system default is used first", "A chosen device that is gone is replaced by the default", settings=DESKTOP)
def _(t):
    with two_cards() as (outputs, microphones):
        def microphone_is(wanted):
            being_written("_mic")
            same("which microphones are used", [listens(t.app.process.pid, id) for _, id in microphones], [n == wanted for n in range(len(microphones))])

        for what, chosen, now_usual, wanted in (("the usual one", None, 0, 500), ("another usual one", None, 1, 900), ("the chosen one", outputs[1][1], 0, 900), ("one that is gone", GONE["DesktopAudioDeviceId"], 0, 500)):
            with usual(OUTPUTS, outputs[now_usual][1]), usual(MICROPHONES, microphones[now_usual][1]), Playing(left=500, right=500, device=outputs[0][1]), Playing(left=900, right=900, device=outputs[1][1]):
                t.app.start(BOTH | {"DesktopAudioDeviceId": chosen, "MicrophoneDeviceId": GONE["MicrophoneDeviceId"] if chosen == GONE["DesktopAudioDeviceId"] else microphones[1][1] if chosen else None})
                t.page.to_front()
                log = len(t.app.log())
                file = heard_in(t, 2, lambda: microphone_is(int(wanted == 900)))
            heard, _, share = tones(middle_second(sound_of(file))[:, 0])
            true(f"{what}: {heard:.0f} Hz, not {wanted}, with {share:.2f} of the sound", abs(heard - wanted) <= 2 and share > 0.95)
            same(f"messages with {what}", [line for line in t.app.log()[log:].splitlines() if "recording.audio" in line], [])


LOST = {"desktop": "Desktop audio could not be written. The recording may not contain desktop audio.", "microphone": "Microphone audio could not be written. The recording may not contain microphone audio.",
        "camera": "The camera could not start. The recording goes on without it."}


def goes_on(file, since):
    """The clock in the pictures ran on for long after this."""
    last = when(clocks(file)[-1][1])
    true(f"it still recorded {last - since:.1f} seconds later", last - since > 2)


@check("the sound card is unplugged during a recording", "If desktop sound fails, the recording goes on", settings=DESKTOP)
def _(t):
    with comes_back() as cards_there, Clock(t):
        with Playing(left=440, right=660):
            record(t, CLOCK)
            time.sleep(2)
            for card in cards_there:
                pnp("/disable-device", card)
            lost = time.time()
            wait("Windows lets go of the sound card without starting again", lambda: not sound_devices(OUTPUTS), 8, 0.4)
        same("what is said", t.app.message("Recording", 12), LOST["desktop"])
        time.sleep(3)
        true("it still records", bar(t.app))
        stop(t)
        file = saved(t)
    goes_on(file, lost)
    heard, _, share = tones(sound_of(file)[RATE // 2:RATE * 3 // 2, 0])
    true(f"what was heard before is in it: {heard:.0f} Hz", abs(heard - 440) <= 2 and share > 0.9)


@check("the microphone fails during a recording", "If the microphone fails, the recording goes on", settings=MICROPHONE)
def _(t):
    with comes_back(), Clock(t):
        record(t, CLOCK)
        time.sleep(1.5)
        same("stopping the sound of Windows", subprocess.run(["net", "stop", "Audiosrv", "/y"], capture_output=True, timeout=60, creationflags=NO_WINDOW).returncode, 0)
        lost = time.time()
        same("what is said", t.app.message("Recording", 12), LOST["microphone"])
        time.sleep(3)
        true("it still records", bar(t.app))
        stop(t)
        file = saved(t)
    goes_on(file, lost)
    same("files that are left", videos(), [file.name])


@check("no sound card at the start", settings=BOTH)
def _(t):
    with comes_back() as cards_there, Clock(t):
        for card in cards_there:
            pnp("/disable-device", card)
        wait("there is none", lambda: not any(both_lists()), 15)
        began = record(t, CLOCK)
        said = wait("both are said", lambda: (lambda texts: texts if texts & {LOST["desktop"], LOST["microphone"]} else None)({text for title, text in t.app.messages() if title == "Recording"}), 8)
        print("     ", said)
        time.sleep(3)
        stop(t)
        file = saved(t)
    goes_on(file, began)
    same("the sound", about(file)["sound"], None)


@check("Discard with sound", "Discard also deletes temporary sound files", settings=BOTH)
def _(t):
    with Playing():
        record(t)
        same("files while it records", (being_written("_desktop"), being_written("_mic")), ((2, 48000, 16), (1, 48000, 16)))
        t.app.press("Discard")
        wait("all files are gone", lambda: not videos(), 10)
        time.sleep(1.5)
        same("files a moment later", videos(), [])


# The camera in recordings

for _corner, _size in ((0, 1), (1, 0), (2, 2), (3, 1)):
    @check(f"the camera at the {CORNERS[_corner]}, {('small', 'medium', 'large')[_size]}", "Four corners; bottom right by default", "Small, medium or large: 20, 28 or 36 %", "Keeps a margin of 3 % of the shorter side", "Rounded corners (Capture/WebcamCompositor",
           settings=CAMERA | {"WebcamPosition": _corner, "WebcamSize": _size})
    def _(t, corner=_corner, size=_size):
        wanted = camera_place((800, 600), CORNERS[corner], size)
        with Windows(GRAY):
            _, picture = with_camera(t)
        found = true("the camera is in the picture", camera_in(picture))
        near("its place", found, wanted, 2)
        left, top, right, bottom = wanted
        is_gray = lambda x, y: abs(picture[y, x].astype(int) - 128).max() < 40
        round_ones = [is_gray(x, y) for x, y in ((left + 1, top + 1), (right - 2, top + 1), (left + 1, bottom - 2), (right - 2, bottom - 2))]
        same("the page is seen in its four corners", round_ones, [True] * 4)
        # Round for 8 % of its shorter side.
        far_in = round((bottom - top) * 0.08) + 2
        true("and nowhere else at its edge", not any(is_gray(x, y) for x, y in ((left + far_in, top + 2), (left + 2, top + far_in), (right - 1 - far_in, bottom - 3), (right - 3, bottom - 1 - far_in))))


@check("the camera as it is by itself", "Camera picture in the video; off by default", "Medium by default", "Four corners; bottom right by default", "No camera chosen: the first one is used", settings=PLAIN)
def _(t):
    without = {key: value for key, value in PLAIN.items() if not key.startswith("RecordWebcam")}
    t.app.start(without)
    t.page.to_front()
    with Windows(GRAY):
        _, picture = with_camera(t, seconds=4, is_on=False)
        same("a camera without choosing one", camera_in(picture), None)
        t.app.start(without | {"RecordWebcam": True})
        t.page.to_front()
        with_it = with_camera(t)[1]
    near("its place", true("the camera is in the picture", camera_in(with_it)), camera_place((800, 600), "bottom right", 1), 2)


@check("the camera is a mirror, and other programs have it too", "Mirrored, like a mirror", "Other apps can use the camera at the same time", settings=CAMERA | {"WebcamSize": 2})
def _(t):
    with OtherProgram() as other, Windows(GRAY):
        # The made-up camera gives a picture only now and then.
        began = record(t, SEEN)
        time.sleep(14)
        ended = time.time()
        stop(t)
        picture = last_of(saved(t))
        during = [at for at in other.told if began < at < ended]
        seen = other.photo()
    true(f"{len(during)} photos of the other program, the last {ended - max(during, default=began):.1f} s before the end", any(at > began + 2 for at in during))
    left, top, right, bottom = true("the camera is in the picture", camera_in(picture))
    small = Image.fromarray(picture[top:bottom, left:right])
    turned, straight = looks_like(small, seen.transpose(Image.FLIP_LEFT_RIGHT)), looks_like(small, seen)
    true(f"it is like its mirror picture ({turned:.3f}) and not like itself ({straight:.3f})", turned > 0.95 and straight < 0.8)


@check("the camera in a narrow video", "Never wider than half the video", "Keeps a margin of 3 % of the shorter side", settings=CAMERA | {"WebcamSize": 2})
def _(t):
    with Windows(GRAY):
        _, picture = with_camera(t, (300, 200, 500, 800))
    found = true("the camera is in the picture", camera_in(picture))
    near("its place", found, camera_place((200, 600), "bottom right", 2), 2)
    true(f"at most half: {found}", found[2] - found[0] <= 100)
    near("8 pixels at least", (200 - found[2], 600 - found[3]), (8, 8), 1)


@check("the recording does not wait for the camera", "Recording does not wait for the camera; it appears when ready", settings=CAMERA)
def _(t):
    # The clock is above the gray window.
    with Windows(GRAY | {"area": (690, 390, 1300, 950)}), Clock(t):
        t.page.to_front()
        for seconds in (6, 16):
            shutil.rmtree(CAPTURES, ignore_errors=True)
            record(t, (700, 400, 1240, 900))
            time.sleep(seconds)
            stop(t)
            file = saved(t)
            if "webcam-ready" in t.new_log():
                break
            t.app.calm()
    found = pictures(file)
    has = [camera_in(picture[240:]) is not None for picture in found]
    if has[0]:
        # It can be so fast that there is nothing to wait for.
        for n in (0, 1, 2, 5, has.index(False) if False in has else -1):
            Image.fromarray(numpy.asarray(found[n]).astype(numpy.uint8)).save(t.out / f"{t.number:03}-no-wait-{n}.jpg")
        true(f"the first pictures are with it, and all others: {[n for n, one in enumerate(has) if not one]} of {len(has)} are not, {[camera_in(picture[240:]) for picture in found[:4]]}", all(has))
        return
    true(f"the first picture is without it: {has[:20]}", not has[0])
    true("the last one is with it", has[-1])
    start = has.index(True)
    print(f"      it is there after {moments_of(file)[start]:.2f} seconds")
    true("then it stays", all(has[start:]))
    seen = {told(picture[:160, :320]) for picture in found[:start]} - {None}
    true(f"{len(seen)} moments of the clock before it", len(seen) >= 2)


def moments_of(file):
    found = json.loads(tell("ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "frame=best_effort_timestamp_time", "-of", "json", file))
    return [float(frame["best_effort_timestamp_time"]) for frame in found["frames"]]


@check("no camera at the start", "Camera fails: ", settings=CAMERA)
def _(t):
    with camera_comes_back(), Clock(t):
        unplug_camera()
        wait("Windows has no camera", lambda: not cameras(), 30, 0.5)
        began = record(t, CLOCK)
        same("what is said", t.app.message("Recording", 15), LOST["camera"])
        time.sleep(3)
        true("it still records", bar(t.app))
        stop(t)
        goes_on(saved(t), began)


@check("the camera is unplugged during a recording", settings=CAMERA)
def _(t):
    with camera_comes_back(), Windows(GRAY | {"area": (690, 390, 1300, 950)}), Clock(t):
        t.page.to_front()
        record(t, (700, 400, 1240, 900))
        time.sleep(5)
        unplug_camera()
        lost = time.time()
        time.sleep(4)
        true("it still records", bar(t.app))
        said = t.app.messages()
        stop(t)
        file = saved(t)
    found = pictures(file)
    true("the camera was in it", any(camera_in(picture[240:]) for picture in found))
    seen = [when(n) for n in (told(picture[:160, :320]) for picture in found) if n is not None]
    true(f"it recorded {max(seen) - lost:.1f} seconds more", max(seen) - lost > 3)
    # The app of 0.11.4 says nothing either and keeps the last picture of the camera.
    print("     ", "said:", said, "| the camera is in the last picture:", camera_in(found[-1][240:]) is not None)


@check("a GIF has neither, a video has both", "Has no sound (App/App.Capture.cs", "Has no camera picture", "Switching format also switches frame rate, file, sounds and camera", settings=CAMERA | {"RecordDesktopAudio": True, "RecordingFps": 60, "GifFps": 15})
def _(t):
    def switched(to):
        chooser(t)
        t.app.press(to)
        drag(*SEEN)
        wait("the bar of the recording", lambda: bar(t.app), 10)
        time.sleep(6)
        sounds = [name for name in videos() if name.endswith(".wav")]
        stop(t)
        return saved(t), sounds

    with Windows(GRAY), Playing():
        file, sounds = switched("GIF")
        same("the file and its sounds", (file, sounds), (CAPTURES / "shot.gif", []))
        found = about(file)
        same("sound", found["sound"], None)
        same("the camera", camera_in(last_of_gif(file)), None)
        with Image.open(file) as gif:
            true(f"15 pictures a second at most: {gif.info['duration']} ms", gif.info["duration"] >= 60)
        t.app.start(CAMERA | {"RecordDesktopAudio": True, "RecordingFps": 60, "GifFps": 15, "RecordingFormat": 0})
        t.page.to_front()
        file, sounds = switched("MP4")
        same("the file and its sounds", (file, sounds), (CAPTURES / "Videos" / "shot.mp4", ["shot_desktop.wav"]))
        found = about(file)
        same("pictures a second", found["fps"], 60)
        true("sound", found["sound"])
        true("the camera", camera_in(last_of(file)))


def last_of_gif(file):
    with Image.open(file) as gif:
        gif.seek(gif.n_frames - 1)
        return numpy.asarray(gif.convert("RGB"))


# Two monitors

NOTHING = {"WindowDetection": 0, "ShowCaptureMagnifier": False, "ShowCrosshairGuides": False, "OverlayCaptureAllMonitors": True, "ScrollingCaptureMode": 0}
ONE = NOTHING | {"OverlayCaptureAllMonitors": False}


@check("the capture screen is on both monitors", "Covers all monitors by default", "Everything counts in real pixels, whatever scaling each monitor has", settings=NOTHING)
def _(t):
    # As it is by itself.
    t.app.start({key: value for key, value in NOTHING.items() if key != "OverlayCaptureAllMonitors"})
    with desk(t) as d:
        w, h = monitor()
        on_second, across = d.place(100, 150, 400, 260), (w - 300, 300, w + 250, 700)
        for n, area in enumerate((on_second, FREE, across, (across[2], across[3], across[0], across[1]))):
            picture = taken(t, area, d.all, n + 1)
            area = (min(area[0], area[2]), min(area[1], area[3]), max(area[0], area[2]), max(area[1], area[3]))
            is_exact("the capture", picture, area)
            is_exact("the copy", wait("a copied picture", copied_picture), area)
            copy()


@check("only the monitor with the pointer", "With that setting off, only the monitor with the pointer is covered", "Select across all monitors: on or off, default on", settings=NOTHING)
def _(t):
    begin(t, {key: value for key, value in NOTHING.items() if key != "OverlayCaptureAllMonitors"} | {"HasCompletedSetup": True, "FileNameTemplate": "shot"})
    pane = Pane(t, "Capture")
    pane.flip("Select across all monitors", "OverlayCaptureAllMonitors", False)
    pane.close()
    with desk(t) as d:
        for n, (one, area) in enumerate(((d.second, d.place(100, 150)), (d.main, FREE), (d.second, d.place(700, 400)))):
            other = d.main if one is d.second else d.second
            move((area[0] + area[2]) // 2, area[3] + 60)
            before = screen(other.area)
            open_over(t, one.area)
            same("what changed on the other monitor", differs(before, screen(other.area), 0) < 0.003, True)
            drag(*area)
            is_away(t, one.area)
            is_exact("the capture", t.picture(count=n + 1), area)


@check("to the last pixel of the second monitor", "Dragging to the last pixel of a monitor includes that last row and column", settings=NOTHING)
def _(t):
    with desk(t) as d:
        left, top, right, bottom = d.second.area
        picture = taken(t, (right - 300, bottom - 200, right - 1, bottom - 1), d.all, 1)
        same("the size", picture.size, (300, 200))
        # To the edge between the two, where the desktop goes on.
        w, h = monitor()
        picture = taken(t, (w - 200, 300, w - 1, 500), d.all, 2)
        same("the size at the edge between them", picture.size, (200, 200))
        is_exact("it", picture, (w - 200, 300, w, 500))


@check("a full screen of both", "Takes all monitors in one picture", settings=NOTHING)
def _(t):
    with desk(t) as d:
        for n, at in enumerate(((700, 700), d.middle)):
            move(*at)
            time.sleep(0.3)
            before = screen()
            t.app.run("fullscreen")
            picture = t.picture(count=n + 1)
            same("the size", picture.size, (d.all[2] - d.all[0], d.all[3] - d.all[1]))
            for area in ((200, 200, 1200, 800), d.place(20, 20, 600, 600)):
                is_exact("a part", picture.crop((area[0] - d.all[0], area[1] - d.all[1], area[2] - d.all[0], area[3] - d.all[1])), area)
            # Windows sees the taskbars the same, and black where there is no monitor.
            true("all of it is what Windows shows", differs(picture, before, 2) < 0.004)
            w = monitor()[0]
            true("black above the smaller monitor", not pixels(picture.crop((w + 5 - d.all[0], 0, w + 300 - d.all[0], d.second.area[1] - d.all[1]))).any())
            t.app.calm()


@check("a frozen monitor in a full screen", "A frozen single monitor is put into a new picture of the whole desktop", settings=ONE)
def _(t):
    with desk(t, page=False) as d:
        with Pages(d.second.area):
            move(*d.middle)
            open_over(t, d.second.area)
        # The page is closed now, but the capture screen still has it. On the main monitor something else came.
        with Windows({"area": (500, 300, 900, 600), "color": (250, 120, 10)}):
            tool(t, "Fullscreen capture")
            is_away(t, d.second.area)
            picture = t.picture()
        same("the size", picture.size, (d.all[2] - d.all[0], d.all[3] - d.all[1]))
        area = d.place(20, 100, 700, 500)
        is_exact("the frozen one", picture.crop((area[0] - d.all[0], area[1] - d.all[1], area[2] - d.all[0], area[3] - d.all[1])), area)
        same("the new one on the other", picture.convert("RGB").getpixel((700 - d.all[0], 450 - d.all[1])), (250, 120, 10))


@check("the active window on the second monitor", settings=NOTHING)
def _(t):
    with desk(t) as d:
        w = monitor()[0]
        for n, (area, cut) in enumerate(((d.place(200, 200, 400, 300), (400, 300)), ((w - 150, 300, w + 250, 600), (400, 300)), (d.place(d.second.area[2] - d.second.area[0] - 250, 300, 400, 300), (250, 300)))):
            with Windows({"area": area, "color": (10, 180, 30)}) as windows:
                bring(windows.handles[0])
                t.app.run("window")
                picture = t.picture(count=n + 1)
            same("its size", picture.size, cut)
            same("its color", (picture.convert("RGB").getpixel((20, 150)), picture.convert("RGB").getpixel((cut[0] - 20, 150))), ((10, 180, 30),) * 2)


def bar_of_tools(t):
    close = t.app.part("Close", window="OddSnap")
    parts = [part for part in t.app.parts("OddSnap") if part.kind == "button" and part.top == close.top]
    return min(part.left for part in parts), min(part.top for part in parts), max(part.right for part in parts), max(part.bottom for part in parts)


def bar_is_on(t, one, scale=1.0):
    """16 px down from the top of this monitor, in its middle, with buttons of 36 px and 4 px around them."""
    found = bar_of_tools(t)
    left, top, right, _ = one.work
    main = screens()[0].percent / 100
    if main > 1 and abs((found[3] - found[1]) * main - round(36 * scale)) < 1.5:
        # The scaling of the main monitor changed while someone is signed in. Then Windows itself divides the places that it
        # gives to screen readers by it, for every program with buttons it does not know.
        print(f"      Windows says {found}, divided by {main}")
        found = [n * main for n in found]
    near(f"the bar on {one.name}: its middle, its top and the height of a button", ((found[0] + found[2]) / 2, found[1], found[3] - found[1]), ((left + right) / 2, top + round(16 * scale) + round(4 * scale), round(36 * scale)), 2)


@check("the bar is where the pointer is", "On the monitor with the pointer (Helpers/ToolbarLayout", "It follows the pointer to another monitor", settings=NOTHING)
def _(t):
    with desk(t) as d:
        move(*d.middle)
        open_over(t, d.all)
        bar_is_on(t, d.second)
        move(900, 600)
        time.sleep(0.3)
        bar_is_on(t, d.main)
        move(*d.middle)
        time.sleep(0.3)
        bar_is_on(t, d.second)
        # Its buttons work there.
        t.app.press("More tools")
        t.app.press("Center select")
        x, y = d.middle
        drag(x, y, x + 100, y + 60)
        is_away(t, d.all)
        is_exact("the capture", t.picture(), (x - 100, y - 60, x + 100, y + 60))


@check("the magnifier on the second monitor", "Beyond the edge of the screen it shows black", settings=MAGNIFIER | {"OverlayCaptureAllMonitors": True})
def _(t):
    with desk(t) as d:
        x0, y0, right, bottom = d.second.area
        open_over(t, d.all)
        for x, y in ((x0 + 200, y0 + 200), (x0 + 1, y0 + 300), (x0 + 400, y0 + 2)):
            point_at(x, y)
            same(f"cells that are right at {x}, {y}", lens_cells(x, y), 100)
        keys("esc")


def lens_cells(x, y, scale=1.0):
    """How many of the 11×11 cells beside the pointer are the pixels around it, but for the cross in the middle."""
    size, away = round(112 * scale), round(12 * scale) + 2
    now, right = pixels(screen((x + away, y + away, x + away + size, y + away + size))), 0
    wanted = there((x - 5, y - 5, x + 6, y + 6))
    for row in range(11):
        for column in range(11):
            if row != 5 and column != 5:
                at = [int((n + 0.5) * size / 11) for n in (row, column)]
                right += abs(now[at[0], at[1]] - wanted[row, column]).max() <= 2
    return right


@check("the color picker and the ruler on the second monitor", settings=NOTHING)
def _(t):
    with desk(t) as d:
        for x, y in ((d.middle[0] + 13, d.middle[1] + 7), (700, 500)):
            copy()
            t.app.run("color")
            wait("the capture screen", lambda: covers(t, d.all))
            time.sleep(0.3)
            click(x, y)
            is_away(t, d.all)
            r, g, b = there((x, y, x + 1, y + 1))[0, 0]
            same(f"the color at {x}, {y}", (wait("a copied color", copied_text) or "").lstrip("#").upper(), f"{r:02X}{g:02X}{b:02X}")
        area = d.place(100, 250, 500, 300)
        open_over(t, d.all)
        tool(t, "Ruler")
        x, y = area[0] + 100, area[1] + 100
        drag(x, y, x + 250, y)
        time.sleep(0.3)
        tool(t, "Rectangle select")
        drag(*area)
        is_away(t, d.all)
        other = (abs(pixels(t.picture()) - there(area)).max(axis=-1) > 40)
        ys, xs = numpy.nonzero(other)
        true("something is drawn", len(xs) > 200)
        true(f"the line is there: {xs.min()} to {xs.max()}, {ys.min()} to {ys.max()}", abs(int(xs.min()) - 100) <= 12 and abs(int(xs.max()) - 350) <= 12 and ys.min() > 50 and ys.max() < 150)


# What opens on the monitor with the pointer

def preview_is_at(window, one, scale=1.0, below=0):
    """At the bottom right, 8 px from the edge."""
    left, top, right, bottom = place_now(window)
    edge = round(8 * scale)
    same(f"the right and lower edge of the preview on {one.name}", (right, bottom), (one.work[2] - edge, one.work[3] - edge - below))


@check("previews on both monitors", "A preview shows after a capture, on the screen where the mouse is", "Each screen and corner has its own stack", settings=CLEAN | NOTHING | {"AutoPinPreviews": True})
def _(t):
    # Kept open, because otherwise a new one takes the place of the last, on whichever screen that is.
    with desk(t) as d:
        first_one = shoot(t, d.place(100, 200))
        preview_is_at(first_one, d.second)
        main_one = shoot(t, (300, 300, 620, 480))
        preview_is_at(main_one, d.main)
        preview_is_at(first_one, d.second)
        last_one = shoot(t, d.place(500, 200))
        places = sorted((place_now(one) for one in (first_one, last_one)), key=lambda one: one[1])
        same("the right edges", {place[2] for place in places}, {d.second.work[2] - 8})
        same("the lower one is at the edge, the other 8 px above it", (places[1][3], places[1][1] - places[0][3]), (d.second.work[3] - 8, 8))
        preview_is_at(main_one, d.main)


for _number, _where in ((1, "bottom left"), (2, "top left"), (3, "top right")):
    @check(f"a preview {_where} on the second monitor", "A preview shows after a capture, on the screen where the mouse is", settings=CLEAN | NOTHING | {"ToastPosition": _number})
    def _(t, where=_where):
        with desk(t) as d:
            left, top, right, bottom = d.second.work
            window = shoot(t, d.place(500, 300))
            w, h = window.size
            same("the place", place_now(window)[:2], (left + 8 if "left" in where else right - 8 - w, top + 8 if "top" in where else bottom - 8 - h))


@check("a preview does not slide over the other monitor", "If another screen is in the way it moves only 40 px and fades", settings=CLEAN | NOTHING)
def _(t):
    with desk(t) as d, Motion():
        again(t, **NOTHING, DisableAnimations=False, ToastDurationSeconds=1.5)
        # White, so that fading is seen.
        with Windows({"area": (600, 300, 1000, 600), "color": (255, 255, 255)}):
            window = shoot(t, (620, 320, 980, 580))
        time.sleep(0.5)
        home = place_now(window)
        x, y = (home[0] + home[2]) // 2, (home[1] + home[3]) // 2
        device, seen, places = user32.GetDC(None), [], []
        try:
            end = time.time() + 6
            while time.time() < end:
                try:
                    now = place_now(window)
                except Exception:
                    break
                seen.append(ctypes.windll.gdi32.GetPixel(device, x, y))
                places.append((now[0] - home[0], now[1] - home[1]))
            time.sleep(0.2)
            # The color of the page that is the least like white.
            shift = min((0, 8, 16), key=lambda n: ctypes.windll.gdi32.GetPixel(device, x, y) >> n & 255)
            behind = ctypes.windll.gdi32.GetPixel(device, x, y) >> shift & 255
        finally:
            user32.ReleaseDC(None, device)
        moved = [place for place in places if place != (0, 0)]
        true("it moved", moved)
        true(f"to the right, at most 40 px: {max(moved)}", all(0 <= x <= 40 and y == 0 for x, y in moved) and max(moved)[0] > 10)
        strength = [((one >> shift & 255) - behind) / (255 - behind) for one in seen]
        true(f"it was white and faded: {behind}, {sorted({round(one, 2) for one in strength})}", 255 - behind > 60 and max(strength) > 0.95 and any(0.1 < one < 0.9 for one in strength))


@check("small windows on the second monitor", "It opens at the top middle of the monitor with the mouse", "It opens at the top right, 12 px in, on the screen with the mouse", "Opens in the middle of the screen with the mouse", settings=CLEAN | NOTHING)
def _(t):
    with desk(t) as d:
        left, top, right, bottom = d.second.work
        for area in (d.place(100, 200), FREE):
            one = d.second if area != FREE else d.main
            left, top, right, bottom = one.work
            move(area[0] + 40, area[1] + 40)
            t.app.run("toolbar")
            window = t.app.window("Capture")
            near(f"the quick toolbar on {one.name}", (window.middle[0], window.area[1]), ((left + right) // 2, top + 12), 1)
            keys("esc")
            t.app.no_window("Capture")
            t.app.run("recent")
            window = t.app.window(RECENT, 10)
            time.sleep(0.4)
            seen = frame(window.handle)
            near(f"the recent captures on {one.name}", (seen[2], seen[1]), (right - 12, top + 12), 9)
            keys("esc")
            t.app.no_window(RECENT)
            file = WORK / "far-pin.png"
            many_colors().save(file)
            t.app.run("pin", str(file))
            window = t.app.window(PINNED)
            near(f"a pin on {one.name}", window.middle, ((left + right) // 2, (top + bottom) // 2), 1)
            click(*window.middle)
            keys("esc")
            t.app.no_window(PINNED)


@check("the editor and the settings on the second monitor", "Opens on the screen with the mouse, in the middle", "Window opens in the middle of the screen, also on a screen with other scaling", settings=CLEAN | NOTHING | {"OpenEditorAfterCapture": True})
def _(t):
    with desk(t) as d:
        for one, area in ((d.second, d.place(300, 300)), (d.main, FREE)):
            left, top, right, bottom = one.work
            open_over(t, d.all)
            drag(*area)
            window = t.app.window(EDITOR, 10)
            time.sleep(0.5)
            seen = frame(window.handle)
            true(f"the editor {seen} is on {one.name}", is_in(seen, one.area))
            near("its middle", ((seen[0] + seen[2]) // 2, (seen[1] + seen[3]) // 2), ((left + right) // 2, (top + bottom) // 2), 6)
            true("it closes", t.app.calm())
            move(area[0], area[1])
            t.app.run("settings")
            window = the_window(t)
            time.sleep(0.8)
            seen = frame(window.handle)
            true(f"the settings {seen} are on {one.name}", is_in(seen, one.area))
            near("their middle", ((seen[0] + seen[2]) // 2, (seen[1] + seen[3]) // 2), ((left + right) // 2, (top + bottom) // 2), 6)
            true("they close", t.app.calm())


# Recording and scrolling there

RECORDS = PLAIN | NOTHING


@check("recording on the second monitor", "Bar sits top middle of the monitor with the mouse", "Other monitors are not darkened", "It can be dragged, also to another monitor", settings=RECORDS)
def _(t):
    with desk(t) as d:
        area, w = d.place(300, 300, 480, 320), monitor()[0]
        for at, one in ((d.middle, d.second), ((800, 700), d.main)):
            move(*at)
            t.app.run("record")
            wait("the screen to choose an area", lambda: covers(t, d.all))
            time.sleep(0.4)
            ends = t.app.part("GIF"), t.app.part("MKV")
            # The words are left of the formats, so the right end is as far from the edge as the left one of the words.
            true(f"the formats are at the top of {one.name}: {ends}", is_in((ends[0].left, ends[0].top, ends[1].right, ends[1].bottom), one.area) and abs(ends[0].top - one.area[1] - 20) <= 2)
            true("right of the middle, below their words", (one.area[0] + one.area[2]) / 2 < ends[1].right < one.area[2] - 100)
            keys("esc")
            is_away(t, d.all)
        file_bar = []

        def meanwhile():
            there_now = small_bar(t)
            true(f"the bar {there_now.area} is on {d.second.name}", is_in(there_now.area, d.second.area))
            beside = d.place(20, 560, 240, 60)
            true(f"it is dark around it: {darker(beside):.2f}", darker(beside) < 0.85)
            true(f"but not on the other monitor: {darker((300, 300, 1200, 800)):.3f}", abs(darker((300, 300, 1200, 800)) - 1) < 0.001)
            left, top, right, bottom = there_now.area
            drag(left + 8, (top + bottom) // 2, 600, 700)
            file_bar.append(small_bar(t).area)

        file = record_at(t, area, meanwhile=meanwhile)
        near("the bar on the other monitor", (file_bar[0][0], (file_bar[0][1] + file_bar[0][3]) // 2), (592, 700), 2)
        same("the size", about(file)["size"], (480, 320))
        is_from(pictures(file)[-1], area[0], area[1])
        # At the edge between the monitors it goes to the one with the pointer and stays inside of it.
        true("it was on the main monitor", file_bar[0][2] <= w)


@check("recording across both monitors", "Areas over several monitors are put together from each", settings=RECORDS)
def _(t):
    with desk(t) as d:
        w = monitor()[0]
        area = (w - 240, 300, w + 240, 620)

        def meanwhile():
            for beside in ((300, 700, 900, 900), d.place(800, 500, 300, 150)):
                true(f"both monitors are dark around it: {darker(beside):.2f} at {beside}", darker(beside) < 0.85)

        picture = pictures(record_at(t, area, meanwhile=meanwhile))[-1]
        same("the size", picture.shape[:2], (320, 480))
        is_from(picture[:, :240], w - 240, 300)
        is_from(picture[:, 240:], w, 300)
        off = abs(picture.astype(int)[:, 200:280] - there((w - 40, 300, w + 40, 620))).max(axis=-1)
        true(f"nothing is moved at the edge: {(off > 40).mean():.3f} are different", (off > 40).mean() < 0.03)


@check("a clock on the second monitor is recorded in time", settings=RECORDS)
def _(t):
    with desk(t) as d, Clock(t) as clock:
        window = next(one for one in windows_of(clock.process.pid) if one.size == (320, 160))
        area = d.place(300, 300, 320, 160)
        win32gui.SetWindowPos(window.handle, W32.HWND_TOPMOST, area[0], area[1], 0, 0, W32.SWP_NOSIZE | W32.SWP_NOACTIVATE)
        wait("the clock is there", lambda: told(screen(area)) is not None)
        found = clocks(record_at(t, area, seconds=3))
        late = [when(n) - at for at, n in found]
        true(f"it goes on evenly: within {max(late) - min(late):.2f} s", max(late) - min(late) < 0.6)
        true(f"{len({n for _, n in found})} different pictures", len({n for _, n in found}) > 25)


@check("scrolling on the second monitor", "The monitor around the area gets dark, others stay as they are", settings=RECORDS)
def _(t):
    with desk(t) as d, Scroller(t) as page:
        area = d.place(200, 160, 700, 500)
        window = win32gui.FindWindow("Scroller", None)
        win32gui.SetWindowPos(window, W32.HWND_TOPMOST, area[0], area[1], 0, 0, W32.SWP_NOSIZE | W32.SWP_NOACTIVATE)
        time.sleep(0.4)
        scrolling(t, area)
        true(f"the bar {small_bar(t).area} is on {d.second.name}", is_in(small_bar(t).area, d.second.area))
        true(f"it is dark beside it: {darker(d.place(20, 200, 150, 300)):.2f}", darker(d.place(20, 200, 150, 300)) < 0.85)
        same("the other monitor", abs(darker((300, 300, 1200, 800)) - 1) < 0.001, True)
        for _ in range(4):
            turn(-120)
            time.sleep(0.3)
        keys("enter")
        same_page(t.picture(seconds=20), page.expected(0, 480))


@check("where the scrolling area can be chosen", settings=RECORDS)
def _(t):
    for all_of_them in (True, False):
        t.app.start(RECORDS | {"OverlayCaptureAllMonitors": all_of_them})
        t.page.to_front()
        with desk(t) as d:
            move(*d.middle)
            before = screen(d.second.area)
            open_over(t, d.all if all_of_them else d.second.area, "scroll")
            left, top, right, _ = d.second.area
            middle = (right - left) // 2
            # Something 40 px high is 16 px below the top, in the middle.
            now = screen(d.second.area)
            seen = lambda area: differs(now.crop(area), before.crop(area), 40)
            plate, above = seen((middle - 80, 18, middle + 80, 54)), seen((middle - 80, 0, middle + 80, 14))
            true(f"the words are at the top: {plate:.2f}, and {above:.2f} above them", plate > above + 0.2)
            keys("esc")
            is_away(t, d.all if all_of_them else d.second.area)


# Monitors that change

@check("a monitor is plugged in and taken away", "Monitors plugged in, removed or changed between captures still work", settings=NOTHING)
def _(t):
    before = how_it_is()
    try:
        with desk(t) as d:
            is_exact("with both", taken(t, d.place(200, 200), d.all, 1), d.place(200, 200))
        name = the_other()
        take_away(name)
        settle(t)
        w, h = monitor()
        same("monitors", len(screens()), 1)
        is_exact("with one", taken(t, FREE, (0, 0, w, h), 2), FREE)
        t.app.run("fullscreen")
        same("a full screen of one", t.picture(count=3).size, (w, h))
        # And back again, larger than before.
        with desk(t, sizes=LARGE) as d:
            is_exact("with both again", taken(t, d.place(1200, 700), d.all, 4), d.place(1200, 700))
        with desk(t, sizes=SMALL[2:]) as d:
            is_exact("with a smaller one", taken(t, d.place(300, 300), d.all, 5), d.place(300, 300))
            # While the capture screen is open: it would no longer fit.
            open_over(t, d.all)
            take_away(name)
            wait("the capture screen closes", lambda: not [one for one in t.app.windows("OddSnap") if one.size[0] >= w and one.size[1] >= h], 8)
        same("files", len(t.files()), 5)
    finally:
        put_back(before)
        settle(t)


@check("the last region when its monitor is gone", "It is cut to the monitors that are there now", "Fully off-screen counts as none", settings=NOTHING)
def _(t):
    w, h = monitor()
    before = how_it_is()
    try:
        with desk(t, page=False) as d:
            with Pages(d.second.area):
                across, there_only = (w - 200, 300, w + 300, 620), d.place(400, 300)
                is_exact("across", taken(t, across, d.all, 1), across)
                t.app.run("last")
                is_exact("the same again", t.picture(count=2), across)
            take_away(d.second.name)
            settle(t)
            t.app.run("last")
            is_exact("what is left of it", t.picture(count=3), (w - 200, 300, w, 620))
        with desk(t) as d:
            is_exact("only on the second", taken(t, there_only, d.all, 4), there_only)
            take_away(d.second.name)
            settle(t)
            t.app.run("last")
            t.app.message("No previous region")
            true("it offers a capture", t.app.find("Start Region Capture"))
            same("files", len(t.files()), 4)
        # One that is smaller now.
        with desk(t) as d:
            wide = d.second.area[2] - d.second.area[0]
            area = d.place(wide - 330, 300)
            is_exact("at its right edge", taken(t, area, d.all, 5), area)
            size = next(one for one in SMALL if one in modes_of(d.second.name) and area[0] - w < one[0] < area[2] - w)
            set_other(sizes=(size,))
            settle(t)
            with Pages(screens()[1].area):
                t.app.run("last")
                is_exact("cut at the new edge", t.picture(count=6), (area[0], area[1], w + size[0], area[3]))
    finally:
        put_back(before)
        settle(t)


@check("a monitor left of the main one", "Everything counts in real pixels, whatever scaling each monitor has", settings=CLEAN | NOTHING)
def _(t):
    with desk(t, at="left") as d:
        true(f"it is left of 0: {d.second.area}", d.second.area[0] < 0 and d.all[0] < 0)
        area = d.place(300, 200)
        is_exact("on it", taken(t, area, d.all, 1), area)
        preview = wait("its preview", lambda: next(iter(cards(t)), None))
        preview_is_at(preview, d.second)
        is_exact("across", taken(t, (-250, 250, 260, 600), d.all, 2), (-250, 250, 260, 600))
        t.app.run("last")
        is_exact("the last region", t.picture(count=3), (-250, 250, 260, 600))
        t.app.run("fullscreen")
        picture = t.picture(count=4)
        is_exact("all of it", picture.crop((area[0] - d.all[0], area[1] - d.all[1], area[2] - d.all[0], area[3] - d.all[1])), area)


@check("recording left of the main monitor", settings=RECORDS)
def _(t):
    with desk(t, at="left") as d:
        area = d.place(300, 200, 400, 300)
        picture = pictures(record_at(t, area))[-1]
        same("the size", picture.shape[:2], (300, 400))
        is_from(picture, area[0], area[1])
        picture = pictures(record_at(t, (-200, 250, 200, 550)))[-1]
        is_from(picture[:, :200], -200, 250)
        is_from(picture[:, 200:], 0, 250)


@check("a turned monitor", "Turned (rotated) monitors come out upright", settings=NOTHING)
def _(t):
    with desk(t, turned=True) as d:
        wide, high = d.second.area[2] - d.second.area[0], d.second.area[3] - d.second.area[1]
        true(f"it is upright: {wide}×{high}", high > wide)
        w = monitor()[0]
        for n, area in enumerate((d.place(100, 200, 500, 700), (w - 200, 300, w + 300, 700))):
            is_exact("the capture", taken(t, area, d.all, n + 1), area)
        t.app.run("fullscreen")
        area = d.place(20, 20, 600, 700)
        is_exact("in a full screen", t.picture(count=3).crop((area[0] - d.all[0], area[1] - d.all[1], area[2] - d.all[0], area[3] - d.all[1])), area)


@check("recording a turned monitor", settings=RECORDS)
def _(t):
    with desk(t, turned=True) as d:
        area = d.place(100, 300, 480, 640)
        picture = pictures(record_at(t, area))[-1]
        same("the size", picture.shape[:2], (640, 480))
        is_from(picture, area[0], area[1])


# Monitors with different scaling

def mixed(t, main, second, page=True):
    return desk(t, sizes=LARGE, main=main, second=second, page=page)


MIXES = ((100, 150), (150, 100))

for _main, _second in MIXES:
    _named = f"{_main} % and {_second} %"

    @check(f"captures with {_named}", "The capture screen keeps its size when it lies on monitors with different scaling", "Everything counts in real pixels, whatever scaling each monitor has", settings=NOTHING)
    def _(t, main=_main, second=_second):
        with mixed(t, main, second) as d:
            w = monitor()[0]
            for n, area in enumerate((FREE, d.place(300, 300), (w - 260, 300, w + 260, 660))):
                # The capture screen starts once from each monitor.
                move(*(d.middle if n % 2 else (900, 700)))
                is_exact("the capture", taken(t, area, d.all, n + 1), area)
            t.app.run("fullscreen")
            picture = t.picture(count=4)
            same("the size of all", picture.size, (d.all[2] - d.all[0], d.all[3] - d.all[1]))
            area = d.place(100, 100, 900, 700)
            is_exact("a part of it", picture.crop((area[0], area[1], area[2], area[3])), area)

    @check(f"the bar with {_named}", "The bar is as large as the monitor it is on wants", settings=NOTHING)
    def _(t, main=_main, second=_second):
        with mixed(t, main, second) as d:
            for at, one in ((d.middle, d.second), ((900, 700), d.main)):
                move(*at)
                open_over(t, d.all)
                bar_is_on(t, one, one.percent / 100)
                t.app.press("More tools")
                row = t.app.part("Ruler")
                true(f"its menu {row.area} is on {one.name}", is_in(row.area, one.area))
                one.row = row.bottom - row.top
                keys("esc", "esc")
                is_away(t, d.all)
            near("the rows of the menu", (d.second.row / d.main.row,), (second / main,), 0.08)

    @check(f"the bar goes to a monitor with other scaling, {_named}", "The bar is as large as the monitor it is on wants", "It follows the pointer to another monitor", settings=NOTHING)
    def _(t, main=_main, second=_second):
        with mixed(t, main, second) as d:
            move(900, 700)
            open_over(t, d.all)
            bar_is_on(t, d.main, main / 100)
            move(*d.middle)
            time.sleep(0.4)
            bar_is_on(t, d.second, second / 100)
            move(900, 700)
            time.sleep(0.4)
            bar_is_on(t, d.main, main / 100)
            keys("esc")

    @check(f"the magnifier with {_named}", "The lens is 112 px wide, times the scaling", settings=MAGNIFIER | {"OverlayCaptureAllMonitors": True})
    def _(t, main=_main, second=_second):
        with mixed(t, main, second) as d:
            for (x, y), one in (((d.second.area[0] + 500, d.second.area[1] + 500), d.second), ((700, 600), d.main)):
                scale = one.percent / 100
                move(x, y)
                before = screen((x - 20, y - 20, x + 260, y + 260))
                open_over(t, d.all)
                point_at(x, y)
                changed = abs(pixels(screen((x - 20, y - 20, x + 260, y + 260))) - pixels(before)).max(axis=-1) > 20
                ys, xs = numpy.nonzero(changed)
                near(f"the size of the lens on {one.name}", (xs.max() - xs.min() + 1, ys.max() - ys.min() + 1), (112 * scale, 112 * scale), 4)
                true(f"its cells: {lens_cells(x, y, scale)} of 100", lens_cells(x, y, scale) >= 96)
                keys("esc")
                is_away(t, d.all)

    @check(f"previews with {_named}", "A preview shows after a capture, on the screen where the mouse is", settings=CLEAN | NOTHING | {"AutoPinPreviews": True})
    def _(t, main=_main, second=_second):
        with mixed(t, main, second) as d:
            one, other = shoot(t, d.place(300, 300)), shoot(t, FREE)
            preview_is_at(one, d.second, second / 100)
            preview_is_at(other, d.main, main / 100)
            sizes = [[b - a for a, b in zip(place_now(window)[:2], place_now(window)[2:])] for window in (one, other)]
            near("how much larger one is", [a / b for a, b in zip(*sizes)], (second / main,) * 2, 0.03)

    @check(f"windows with {_named}", "Window opens in the middle of the screen, also on a screen with other scaling", settings=CLEAN | NOTHING)
    def _(t, main=_main, second=_second):
        with mixed(t, main, second) as d:
            sizes = []
            for at, one in ((d.middle, d.second), ((900, 700), d.main)):
                left, top, right, bottom = one.work
                move(*at)
                t.app.run("settings")
                window = the_window(t)
                time.sleep(1)
                seen = frame(window.handle)
                true(f"the settings {seen} are on {one.name}", is_in(seen, one.area))
                near("their middle", ((seen[0] + seen[2]) // 2, (seen[1] + seen[3]) // 2), ((left + right) // 2, (top + bottom) // 2), 6)
                same("the scaling that Windows gives them", user32.GetDpiForWindow(window.handle), one.percent * 96 // 100)
                sizes.append(client(window.handle))
                true("they close", t.app.calm())
            print("     ", "their insides:", sizes)

    @check(f"a recording with {_named}", "Areas over several monitors are put together from each", "Other monitors are not darkened", settings=RECORDS)
    def _(t, main=_main, second=_second):
        with mixed(t, main, second) as d:
            area = d.place(500, 400, 480, 320)
            seen = []

            def meanwhile():
                found = small_bar(t, second / 100)
                seen.append(found.area)
                true(f"the bar {found.area} is on {d.second.name}", is_in(found.area, d.second.area))
                true(f"not dark on the other: {darker((300, 300, 1000, 700)):.3f}", abs(darker((300, 300, 1000, 700)) - 1) < 0.001)

            picture = pictures(record_at(t, area, second / 100, meanwhile=meanwhile))[-1]
            same("the size", picture.shape[:2], (320, 480))
            is_from(picture, area[0], area[1])
            w = monitor()[0]
            # Most of it is on the main monitor, so its bar is there.
            picture = pictures(record_at(t, (w - 260, 400, w + 220, 720), main / 100))[-1]
            is_from(picture[:, :260], w - 260, 400)
            is_from(picture[:, 260:], w, 400)


@check("the menu of the icon at 150 %", "The menu has the scaling of the monitor it opens on", settings=PLAIN)
def _(t):
    high = {}
    for main in (100, 150):
        with mixed(t, main, 250 - main) as d:
            rows = t.app.open_tray()
            place = t.app.menu()[0].area
            true(f"the menu {place} is on {d.main.name}", is_in(place, d.main.area))
            high[main] = numpy.median([row.bottom - row.top for row in rows if row.name])
            keys("esc", "esc")
            wait("the menu is gone", lambda: not t.app.menu())
    print("     ", high)
    near("how much higher a row is", (high[150] / high[100],), (1.5,), 0.1)


@check("a pin goes to a monitor with other scaling", "A pin keeps sharp real pixels when moved to a screen with another scale", settings=CLEAN | NOTHING)
def _(t):
    with mixed(t, 100, 150) as d:
        window = pinned(t, many_colors())
        same("its size", window.size, (400, 240))
        x, y = window.middle
        to = d.middle
        drag(x, y, to[0], to[1] + 100, steps=30)
        time.sleep(0.6)
        now = t.app.window(PINNED).area
        near("its middle", ((now[0] + now[2]) // 2, (now[1] + now[3]) // 2), (to[0], to[1] + 100), 3)
        same("its size there", (now[2] - now[0], now[3] - now[1]), (400, 240))
        move(to[0], d.second.area[1] + 200)
        time.sleep(0.5)
        cut = (20, 20, 380, 220)
        true("every pixel of it", is_like(shot(now).crop(cut), many_colors().crop(cut), 0))
        drag(to[0], to[1] + 100, 700, 600, steps=30)
        time.sleep(0.6)
        now = t.app.window(PINNED).area
        same("its size back on the first", (now[2] - now[0], now[3] - now[1]), (400, 240))
        move(300, 900)
        time.sleep(0.5)
        true("every pixel of it again", is_like(shot(now).crop(cut), many_colors().crop(cut), 0))


@check("the scaling changes while a preview is there", "It moves to the right spot again when the scaling of the screen changes", settings=CLEAN | NOTHING)
def _(t):
    with mixed(t, 100, 100) as d:
        window = shoot(t, d.place(300, 300))
        preview_is_at(window, d.second)
        before = window.size
        # The mouse on it, so that its time does not end.
        move(*window.middle)
        set_scale(d.second.name, 150)
        time.sleep(1.5)
        second = next(one for one in screens() if one.name == d.second.name)
        left, top, right, bottom = place_now(window)
        preview_is_at(window, second, 1.5)
        near("its size", (right - left, bottom - top), (before[0] * 1.5, before[1] * 1.5), 3)
