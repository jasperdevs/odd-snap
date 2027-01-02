"""A second display, sound cards and a camera on a Mac. None of them exist, so this is no part_ file: it only runs where the
job for it put BlackHole.

The display is made by display.m, which this builds. It is there only during a check, because the other tools count on one
display. BlackHole is a sound card whose microphone hears what is played to it. macOS lets nobody make up a camera without
a restart and a click of its user, so two checks give OddSnap another "ffmpeg" that says it has cameras: they show what
OddSnap does with a picture, and not that a real camera works.

Started by itself this file is a page on a display, a plain color, or something that plays.
"""
import ctypes
import wave

from contextlib import contextmanager

import base
from base import *

_before = len(CHECKS)
from part_recording import AREA, PLAIN, about, is_from, saved, stop, tell  # noqa: E402

# Those checks belong to the other part.
del CHECKS[_before:]

# The second display. All places are pixels as in base.py; the program counts in points.

SECOND = (1280, 800)
LOWER = 40


def display_program():
    program = WORK / "display"
    if not program.exists():
        WORK.mkdir(exist_ok=True)
        done = subprocess.run(["clang", "-fobjc-arc", "-framework", "Cocoa", str(HERE / "display.m"), "-o", str(program)], capture_output=True, text=True, timeout=120)
        if done.returncode:
            raise Fail(f"{NOT_OURS}display.m cannot be built: {done.stderr[-1500:]}")
    return program


def displays():
    """From a new program each time: one that runs on may not hear of a change."""
    said = subprocess.run([str(display_program()), "list"], capture_output=True, text=True, timeout=30).stdout
    return [SimpleNamespace(**json.loads(line)) for line in said.splitlines()]


def count_pixels():
    """How many pixels a point has, for OddSnap and for base.py: those of the sharpest display."""
    found = displays()
    base._scale = float(max(one.scale for one in found))
    for one in found:
        one.area, one.work = (tuple(round(value * base._scale) for value in area) for area in (one.area, one.work))
    return found


class Desk:
    """Both displays, and the page on the second one."""

    def __init__(self, sharp):
        self.sharp, self.page, self.process = sharp, None, None

    def open(self):
        w, _ = (round(value / scale()) for value in monitor())
        how = ["make", *SECOND, w, LOWER, *([2] if self.sharp else [])]
        self.process = subprocess.Popen([str(display_program()), *map(str, how)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        # An empty line when it ended.
        said = self.process.stdout.readline()
        if not said:
            raise Fail(f"{NOT_OURS}there is no second display: {self.process.stderr.read().strip()}")
        number = json.loads(said)["id"]
        wait("both displays", lambda: len(displays()) == 2, 10)
        time.sleep(1)
        found = count_pixels()
        self.main, self.second = next(one for one in found if one.is_main), next(one for one in found if one.id == number)
        same(f"{NOT_OURS}where the second display is, in points", tuple(round(value / scale()) for value in self.second.area), (w, LOWER, w + SECOND[0], LOWER + SECOND[1]))
        self.all = (0, 0, self.second.area[2], max(self.main.area[3], self.second.area[3]))
        self.show_page()
        # OddSnap hears of the display on its own.
        time.sleep(1.5)

    def show_page(self):
        self.page = helper("page", area=[value / scale() for value in self.second.area], scale=self.second.scale, id=self.second.id)

    def close_page(self):
        if self.page:
            self.page.close()
            self.page = None

    def close(self):
        """Unplugs it."""
        self.close_page()
        if self.process:
            self.process.kill()
            self.process.wait()
            self.process = None
            try:
                wait("the second display is gone", lambda: len(displays()) == 1, 15)
            finally:
                count_pixels()
            time.sleep(1.5)

    def place(self, x, y, w=320, h=180):
        """On the second display."""
        left, top = self.second.area[:2]
        return left + x, top + y, left + x + w, top + y + h

    @property
    def middle(self):
        left, top, right, bottom = self.second.area
        return (left + right) // 2, (top + bottom) // 2


@contextmanager
def desk(sharp=False):
    d = Desk(sharp)
    try:
        d.open()
        if sharp and d.second.scale != 2:
            raise Fail(f"{NOT_OURS}the made-up display has {d.second.scale:g} pixels in a point, not 2")
        yield d
    except Exception:
        # After this there is no second display to look at.
        if d.process and "--pictures" in sys.argv:
            try:
                view(d.second.area).save(Path(sys.argv[sys.argv.index("--pictures") + 1]) / f"second-{time.time_ns()}.jpg", quality=80)
            except Exception as error:
                print("     no picture of the second display:", error)
        raise
    finally:
        let_go()
        d.close()


def view(area):
    """The screen at a place that is on one display."""
    left, top, right, bottom = (value / scale() for value in area)
    take, image = getattr(Quartz, "CGWindowListCreateImage", None), None
    if take:
        image = take(Quartz.CGRectMake(left, top, right - left, bottom - top), Quartz.kCGWindowListOptionOnScreenOnly, 0, Quartz.kCGWindowImageBestResolution)
    if image is not None and Quartz.CGImageGetBitsPerPixel(image) == 32:
        picture = from_mac(image)
    else:
        file = WORK / "view.png"
        file.unlink(missing_ok=True)
        subprocess.run(["/usr/sbin/screencapture", "-x", "-R", f"{left:g},{top:g},{right - left:g},{bottom - top:g}", str(file)], capture_output=True, timeout=30)
        picture = opened(file).convert("RGB") if file.exists() else None
    if picture is None:
        raise Fail("macOS does not give this script a picture of the second display")
    # One pixel of a display that is less sharp is several here.
    size = area[2] - area[0], area[3] - area[1]
    return picture if picture.size == size else picture.resize(size, Image.NEAREST)


def is_exact(what, picture, d, area, by=4):
    """Every pixel is from the page of the second display."""
    left, top = d.second.area[:2]
    wanted = pattern((area[0] - left, area[1] - top, area[2] - left, area[3] - top))
    found = pixels(picture)
    same(f"the size of {what}", found.shape, wanted.shape)
    off = abs(found - wanted).max(axis=-1)
    true(f"{what} is what was there: {(off > by).mean():.4f} are different, by up to {off.max()}", not (off > by).any())


def part_of(picture, d, area):
    """Of a picture of all displays."""
    return picture.crop((area[0] - d.all[0], area[1] - d.all[1], area[2] - d.all[0], area[3] - d.all[1]))


def over(t, one):
    """The capture screen, when it covers just this display."""
    near_it = lambda window: all(abs(a - b) <= 1 for a, b in zip(window.area, one.area))
    return next((window for window in t.app.windows() if window.level == ABOVE and near_it(window)), None)


def open_over(t, one, *how):
    if how:
        t.app.run(*how)
    else:
        keys("option+shift+s")
    wait(f"the capture screen on the display at {one.area}", lambda: over(t, one))
    time.sleep(0.4)


def is_away(t, one):
    wait("the capture screen is gone", lambda: not over(t, one), 6)


def taken(t, one, area, count):
    """The file of a capture on this display."""
    move((area[0] + area[2]) // 2, (area[1] + area[3]) // 2)
    time.sleep(0.2)
    open_over(t, one)
    drag(*area)
    is_away(t, one)
    return t.picture(count=count)


def near(what, found, wanted, by):
    true(f"{what}: {tuple(found)}, not {tuple(wanted)}", all(abs(a - b) <= by for a, b in zip(found, wanted)))


def is_in(area, where):
    return where[0] <= area[0] and where[1] <= area[1] and area[2] <= where[2] and area[3] <= where[3]


def middle_of(area):
    return (area[0] + area[2]) / 2, (area[1] + area[3]) / 2


# What runs beside the driver

def helper(kind, **how):
    """A window or a sound of this file, in a program of its own."""
    WORK.mkdir(exist_ok=True)
    log = WORK / f"{kind}-{time.time_ns()}.txt"
    process = subprocess.Popen([sys.executable, "-B", __file__, kind, str(log), json.dumps(how)], stderr=subprocess.PIPE, text=True)

    def close():
        process.kill()
        process.wait()

    try:
        wait(f"it is there: {kind}", lambda: log.exists() or process.poll() is not None, 25)
        true(f"{kind} runs", process.poll() is None)
        time.sleep(0.4)
    except Fail as why:
        close()
        raise Fail(f"{why} {process.stderr.read()[-800:]}") from None
    return SimpleNamespace(close=close, process=process, log=log)


@contextmanager
def beside(kind, **how):
    one = helper(kind, **how)
    try:
        yield one
    finally:
        one.close()


def playing(left=440, right=660, loud=0.3, device=None, has_window=True):
    """A tone for each ear. `device`: which card, or else the usual one. A player has a window, away from what is recorded."""
    return beside("tone", left=left, right=right, loud=loud, device=device, area=[0, 640, 40, 680] if has_window else None)


def run_helper(kind, log, how):
    import numpy
    from AppKit import NSApplication, NSBackingStoreBuffered, NSColor, NSGraphicsContext, NSMakeRect, NSScreen, NSSound, NSTimer, NSView, NSWindow
    from Foundation import NSData, NSObject, NSProcessInfo, NSRunLoop, NSRunLoopCommonModes
    from Quartz import CATransaction

    app = NSApplication.sharedApplication()
    # No icon in the Dock, and it never takes the keyboard.
    app.setActivationPolicy_(1)
    height = NSScreen.screens()[0].frame().size.height
    kept = []

    class Picture(NSView):
        def drawRect_(self, _):
            context = NSGraphicsContext.currentContext().CGContext()
            Quartz.CGContextSetInterpolationQuality(context, Quartz.kCGInterpolationNone)
            Quartz.CGContextDrawImage(context, self.bounds(), kept[0])

    def window(area, level=0):
        """`area` in points, from the left top corner."""
        left, top, right, bottom = area
        place = NSMakeRect(left, height - bottom, right - left, bottom - top)
        one = NSWindow.alloc().initWithContentRect_styleMask_backing_defer_(place, 0, NSBackingStoreBuffered, False)
        one.setHasShadow_(False)
        one.setLevel_(level)
        one.setIgnoresMouseEvents_(level > 0)
        one.setFrame_display_(place, True)
        return one

    def play(sound, device):
        if device:
            sound.setPlaybackDeviceIdentifier_(device)
        if not sound.play():
            sys.exit("macOS does not play it")
        kept.append(sound)

    def made_sound(samples):
        file = f"{log}.wav"
        with wave.open(file, "wb") as to:
            to.setnchannels(2)
            to.setsampwidth(2)
            to.setframerate(RATE)
            to.writeframes((samples * 32767).astype("<i2").tobytes())
        return NSSound.alloc().initWithContentsOfFile_byReference_(file, True)

    if kind == "page":
        left, top, right, bottom = how["area"]
        w, h = round((right - left) * how["scale"]), round((bottom - top) * how["scale"])
        content = numpy.zeros((h, w, 4), numpy.uint8)
        content[..., :3] = pattern((0, 0, w, h))
        data = content.tobytes()
        space = Quartz.CGDisplayCopyColorSpace(how["id"])
        provider = Quartz.CGDataProviderCreateWithCFData(NSData.dataWithBytes_length_(data, len(data)))
        kept.append(Quartz.CGImageCreate(w, h, 8, 32, w * 4, space, Quartz.kCGImageAlphaNoneSkipLast, provider, None, False, Quartz.kCGRenderingIntentDefault))
        one = window(how["area"])
        view_of = Picture.alloc().initWithFrame_(NSMakeRect(0, 0, right - left, bottom - top))
        one.setContentView_(view_of)
        screen_of = next((found for found in NSScreen.screens() if found.deviceDescription()["NSScreenNumber"] == how["id"]), None)
        if screen_of is None:
            sys.exit("the second display is not there")
        one.setColorSpace_(screen_of.colorSpace())
        one.orderFrontRegardless()
        kept.append(one)
    elif kind == "color":
        one = window(how["area"], 3)
        one.setBackgroundColor_(NSColor.colorWithDeviceRed_green_blue_alpha_(*(value / 255 for value in how["color"]), 1))
        one.orderFrontRegardless()
        kept.append(one)
    elif kind == "tone":
        if how["area"]:
            one = window(how["area"], 3)
            one.orderFrontRegardless()
            kept.append(one)
        at = numpy.arange(RATE * 150) / RATE
        play(made_sound(numpy.stack([numpy.sin(2 * numpy.pi * how[ear] * at) for ear in ("left", "right")], axis=1) * how["loud"]), how["device"])
    elif kind == "beeps":
        # Each second a beep, and it is white for as long as the beep is played.
        at = numpy.arange(RATE * 150) / RATE
        one = numpy.where(at % 1 < BEEP, numpy.sin(2 * numpy.pi * 1000 * at), 0) * 0.4
        sound, light = made_sound(numpy.stack([one, one], axis=1)), window(how["area"], 3)
        light.setBackgroundColor_(NSColor.blackColor())
        light.orderFrontRegardless()
        # It is not in front, and then macOS lets its timers wait.
        kept.append(NSProcessInfo.processInfo().beginActivityWithOptions_reason_(0xFF00FFFFFF, "light with sound"))
        play(sound, None)

        class Clock(NSObject):
            is_white = False

            def tick_(self, _):
                wanted = sound.isPlaying() and sound.currentTime() % 1 < BEEP
                if wanted != self.is_white:
                    self.is_white = wanted
                    light.setBackgroundColor_(NSColor.whiteColor() if wanted else NSColor.blackColor())
                    light.display()
                    CATransaction.flush()
                    if wanted:
                        with open(f"{log}.lights", "a", encoding="utf-8") as to:
                            to.write(f"{time.time():.3f}\n")

        clock = Clock.alloc().init()
        timer = NSTimer.timerWithTimeInterval_target_selector_userInfo_repeats_(0.005, clock, "tick:", None, True)
        timer.setTolerance_(0)
        NSRunLoop.mainRunLoop().addTimer_forMode_(timer, NSRunLoopCommonModes)
        kept.extend((light, clock, timer))
    Path(log).write_text("ready", encoding="utf-8")
    app.run()


# Sound cards

RATE, BEEP = 48000, 0.2
FIRST, OTHER = "BlackHole2ch_UID", "BlackHole16ch_UID"
NAMES = {FIRST: "BlackHole 2ch", OTHER: "BlackHole 16ch"}
DRIVER = Path("/Library/Audio/Plug-Ins/HAL/BlackHole16ch.driver")
MICROPHONE = PLAIN | {"RecordMicrophone": True}
DESKTOP = PLAIN | {"RecordDesktopAudio": True}
BOTH = PLAIN | {"RecordMicrophone": True, "RecordDesktopAudio": True}
LOST = {"microphone": "Microphone audio could not be written. The recording may not contain microphone audio.", "camera": "The camera could not start. The recording goes on without it."}


class Address(ctypes.Structure):
    _fields_ = [(name, ctypes.c_uint32) for name in ("what", "scope", "element")]


def _core_audio():
    folder = "/System/Library/Frameworks"
    audio, core = (ctypes.CDLL(f"{folder}/{name}.framework/{name}") for name in ("CoreAudio", "CoreFoundation"))
    core.CFStringCreateWithCString.restype = ctypes.c_void_p
    core.CFStringCreateWithCString.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_uint32]
    core.CFRelease.argtypes = [ctypes.c_void_p]
    return audio, core


def _address(what):
    return ctypes.byref(Address(int.from_bytes(what, "big"), int.from_bytes(b"glob", "big"), 0))


def card(id):
    """The number that macOS has for a sound card. 0 when it is not there."""
    audio, core = _core_audio()
    text = ctypes.c_void_p(core.CFStringCreateWithCString(None, id.encode(), 0x08000100))
    found, size = ctypes.c_uint32(0), ctypes.c_uint32(4)
    failed = audio.AudioObjectGetPropertyData(1, _address(b"uidd"), ctypes.sizeof(text), ctypes.byref(text), ctypes.byref(size), ctypes.byref(found))
    core.CFRelease(text)
    return 0 if failed else found.value


def usual_card(way):
    """`way`: b"dIn " or b"dOut"."""
    found, size = ctypes.c_uint32(0), ctypes.c_uint32(4)
    _core_audio()[0].AudioObjectGetPropertyData(1, _address(way), 0, None, ctypes.byref(size), ctypes.byref(found))
    return found.value


def make_usual(way, number):
    value = ctypes.c_uint32(number)
    failed = _core_audio()[0].AudioObjectSetPropertyData(1, _address(way), 0, None, 4, ctypes.byref(value))
    if failed:
        raise Fail(f"{NOT_OURS}the usual sound card cannot be changed ({failed})")
    wait("the usual sound card", lambda: usual_card(way) == number, 5)


@contextmanager
def usual(hears=FIRST, plays=FIRST):
    """These are the usual microphone and the usual output for a while."""
    for id in (FIRST, OTHER):
        if not card(id):
            raise Fail(f"{NOT_OURS}there is no sound card {NAMES[id]}")
    before = {way: usual_card(way) for way in (b"dIn ", b"dOut")}
    try:
        make_usual(b"dIn ", card(hears))
        make_usual(b"dOut", card(plays))
        time.sleep(0.5)
        yield
    finally:
        for way, number in before.items():
            if number:
                make_usual(way, number)


def record(t, meanwhile=None, seconds=2.5, area=AREA):
    """The file of a recording."""
    move(area[0] - 40, area[1] - 40)
    keys("option+shift+r")
    wait("the screen to choose an area", t.app.overlay)
    time.sleep(0.4)
    drag(*area)
    t.app.part("Stop", seconds=12)
    time.sleep(0.5)
    if meanwhile:
        meanwhile()
    time.sleep(seconds)
    stop(t)
    return saved(t, {1: "mp4", 2: "webm", 3: "mkv"}[t.app.wanted["RecordingFormat"]])


def videos():
    folder = CAPTURES / "Videos"
    return sorted(file.name for file in folder.iterdir()) if folder.is_dir() else []


def being_written(ending):
    """Channels, rate, bits and the samples until now of a sound file while it is recorded."""
    def look():
        file = next(iter((CAPTURES / "Videos").glob(f"*{ending}.wav")), None)
        content = file.read_bytes() if file else b""
        return content if len(content) > 44 + RATE else None

    content = wait(f"a file *{ending}.wav with sound in it", look, 6)
    channels, rate, bits = (int.from_bytes(content[at:at + size], "little") for at, size in ((22, 2), (24, 4), (34, 2)))
    data = content[44:]
    samples = numpy.frombuffer(data[:len(data) // (2 * channels) * 2 * channels], "<i2").reshape(-1, channels) / 32768
    return (channels, rate, bits), samples


def sound_facts(file):
    found = json.loads(tell("ffprobe", "-v", "error", "-show_streams", "-of", "json", file))["streams"]
    return [(one["codec_name"], one["sample_rate"], one["channels"]) for one in found if one["codec_type"] == "audio"]


def sound_of(file):
    """Samples from -1 to 1, one column for each channel. What starts later than the picture has silence before it."""
    channels = sound_facts(file)[0][2]
    raw = tell("ffmpeg", "-v", "error", "-i", file, "-vn", "-af", "aresample=async=1:first_pts=0", "-ar", RATE, "-f", "f32le", "-c:a", "pcm_f32le", "-")
    return numpy.frombuffer(raw, "<f4").reshape(-1, channels)


def loud(sound):
    return float(abs(sound).max()) if len(sound) else 0.0


def strength(sound, tone):
    """How loud one frequency is."""
    wave_of = numpy.exp(-2j * numpy.pi * tone * numpy.arange(len(sound)) / RATE) * numpy.hanning(len(sound))
    return float(abs((sound * wave_of).sum()) / len(sound) * 4)


def heard(what, sound, wanted, *others):
    """This tone is in the middle of it, and those are not. `sound`: one channel."""
    true(f"{what}: {len(sound) / RATE:.1f} seconds", len(sound) > RATE * 0.4)
    inside = sound[len(sound) // 5:len(sound) * 4 // 5]
    level = strength(inside, wanted)
    print(f"      {what}: {wanted} Hz at {level:.3f}, at most {loud(inside):.3f}")
    if loud(inside) < 0.0005:
        raise Fail(f"{what} is silent. The check of whose sound macOS gives says whether OddSnap records any here")
    true(f"{what}: {wanted} Hz is only {level:.4f} loud", level > 0.02)
    for other in others:
        true(f"{what}: also {other} Hz, {strength(inside, other):.4f} loud", strength(inside, other) < level / 20)


# What there is

@check("what devices this Mac has", settings=PLAIN)
def _(t):
    missing = []
    try:
        with desk() as d:
            print(f"      displays: {d.main.area} and {d.second.area}, {d.second.scale:g} pixels in a point")
            is_exact("the page on it", view(d.place(100, 100, 900, 600)), d, d.place(100, 100, 900, 600), 40)
    except Fail as why:
        missing.append(f"the second display: {why}")
    for id, name in NAMES.items():
        if not card(id):
            missing.append(f"the sound card {name}")
            continue
        file = WORK / "heard.wav"
        with playing(700, 700, device=id):
            try:
                done = subprocess.run(["ffmpeg", "-y", "-v", "error", "-f", "avfoundation", "-i", f":{name}", "-t", "1.5", "-ac", "1", "-ar", str(RATE), str(file)], capture_output=True, text=True, timeout=30)
            except subprocess.TimeoutExpired:
                missing.append(f"{name} says nothing to ffmpeg")
                continue
        level = loud(sound_of(file)) if done.returncode == 0 else 0
        print(f"      {name}: what is played to it is heard {level:.3f} loud by ffmpeg")
        if level < 0.02:
            missing.append(f"{name} is there, but ffmpeg hears nothing of what is played to it. {done.stderr.strip()[-200:]}")
    said = subprocess.run(["ffmpeg", "-hide_banner", "-f", "avfoundation", "-list_devices", "true", "-i", ""], capture_output=True, text=True, timeout=30).stderr
    print("      ffmpeg says:", " | ".join(line.split("] ", 1)[-1] for line in said.splitlines() if "AVFoundation" in line))
    print("      There is no camera, and none can be made up here. That is as it should be.")
    if missing:
        raise Fail(NOT_OURS + "; ".join(missing))


def page_says(t, wanted, seconds=8):
    return wait(f"the page says {wanted!r}", lambda: wanted in t.app.text("Recording").split("\n"), seconds)


def list_of(t, name):
    """What the list shows, and what can be chosen."""
    part = t.app.control(name, kind="AXPopUpButton", seconds=12)
    shown = str(part.now())
    part.click()
    rows = [row.name for row in wait("the choices", t.app.rows)]
    keys("esc")
    wait("the choices are gone", lambda: not t.app.menu(), 4)
    return shown, rows


@check("the page lists the microphones, and says there is no camera", "Microphone list, default is the system's microphone", "Microphones and outputs are listed on Mac and Linux too", "Without a camera the page says",
       "Settings say \"No camera found.\" when there is none", "Camera placement is hidden while the camera is off", settings=PLAIN)
def _(t):
    for id in (OTHER, FIRST):
        with usual(hears=id):
            t.app.open_settings("Recording")
            shown, rows = list_of(t, "Microphone input device")
            same("the usual one is the first", (shown, rows[0]), (NAMES[id],) * 2)
            true(f"both are there: {rows}", set(NAMES.values()) <= set(rows))
            page_says(t, "No camera found.")
            same("the corner of the camera", t.app.find("Camera position"), None)
            true("it closes", t.app.calm())


@check("the row for the sound of the desktop does not say that there is none", settings=DESKTOP)
def _(t):
    with usual():
        t.app.open_settings("Recording")
        t.app.control("Record desktop audio", kind="AXCheckBox")
        time.sleep(2)
        same("a list with nothing to choose", t.app.find("Desktop audio output device"), None)
        true("it does not say \"No audio output found\", because the sound is recorded", "No audio output found" not in t.app.text("Recording").split("\n"))


@check("a microphone chosen in the settings is the one that is recorded", "Record microphone: on or off, default off", "Microphone and output device can be chosen", "Either can be recorded alone", "Microphone is 48 kHz mono", settings=PLAIN)
def _(t):
    with usual(hears=FIRST), playing(500, 500, device=FIRST), playing(900, 900, device=OTHER):
        t.app.open_settings("Recording")
        t.app.switch("Record microphone")
        t.app.pick("Microphone input device", NAMES[OTHER])
        wait("the settings have it", lambda: (t.app.settings().get("RecordMicrophone"), t.app.settings().get("MicrophoneDeviceId")) == (True, OTHER), 4)
        true("it closes", t.app.calm())
        t.app.restart()
        t.page.to_front()
        t.app.open_settings("Recording")
        same("what the list shows after a restart", list_of(t, "Microphone input device")[0], NAMES[OTHER])
        true("it closes", t.app.calm())

        def meanwhile():
            time.sleep(1)
            kind, samples = being_written("_mic")
            same("channels, rate and bits", kind, (1, RATE, 16))
            same("a file for the desktop", [name for name in videos() if "_desktop" in name], [])
            heard("the microphone", samples[:, 0], 900, 500)

        file = record(t, meanwhile)
    same("files that are left", videos(), [file.name])
    same("tracks with sound", len(sound_facts(file)), 1)
    heard("the video", sound_of(file)[:, 0], 900, 500)


@check("without a choice the usual microphone is recorded", "Default device follows the system", "Without a chosen device it uses the default", settings=MICROPHONE)
def _(t):
    with playing(500, 500, device=FIRST), playing(900, 900, device=OTHER):
        for n, (id, wanted, other) in enumerate(((OTHER, 900, 500), (FIRST, 500, 900))):
            # The app runs on: it has to ask macOS again.
            with usual(hears=id):
                file = record(t)
            heard(f"with {NAMES[id]}", sound_of(file)[:, 0], wanted, other)
            true("the message goes", t.app.calm())
            shutil.rmtree(CAPTURES, ignore_errors=True)
            copy()


@check("whose sound of the desktop macOS gives", settings=DESKTOP)
def _(t):
    """A player that starts during the recording has to be heard. For the others this only says what can be proven here."""
    levels = {}
    with usual():
        for has_window in (True, False):
            for is_first in (False, True):
                players = []
                start = lambda: players.append(helper("tone", left=440, right=440, loud=0.3, device=None, area=[0, 640, 40, 680] if has_window else None))
                name = f"{'with' if has_window else 'without'} a window, started {'before' if is_first else 'during'} the recording"
                try:
                    if is_first:
                        start()
                    levels[name] = strength(sound_of(record(t, None if is_first else start))[-2 * RATE:, 0], 440)
                finally:
                    for one in players:
                        one.close()
                print(f"      a player {name}: {levels[name]:.3f}")
                t.app.calm()
                shutil.rmtree(CAPTURES, ignore_errors=True)
                copy()
    silent = [name for name, level in levels.items() if level < 0.02]
    if len(silent) == len(levels):
        raise Fail("every player is silent. Either OddSnap records nothing, or macOS does not let it hear")
    for name in silent:
        print(f"      CANNOT BE PROVEN HERE: the sound of a player {name}")
    true("a player with a window that starts during the recording is heard", levels["with a window, started during the recording"] > 0.02)


# macOS gives this sound without the microphone.
@check("the sound of the desktop in each format", "Record desktop audio: on or off, default on", "Desktop sound is 48 kHz stereo", "Records at 48 kHz in stereo", "Sound is added to the video after Stop",
       "MP4 and MKV sound is AAC", "WebM sound is Opus", "Mac: desktop sound needs only the screen permission", settings=DESKTOP)
def _(t):
    for number, ending, codec in ((1, "mp4", "aac"), (2, "webm", "opus"), (3, "mkv", "aac")):
        t.app.start(DESKTOP | {"RecordingFormat": number})
        t.page.to_front()

        players = []

        def meanwhile():
            # Here macOS gives nothing of a player that was there before, see the check of whose sound it gives.
            players.append(helper("tone", left=440, right=660, loud=0.3, device=None, area=[0, 640, 40, 680]))
            same("channels, rate and bits", being_written("_desktop")[0], (2, RATE, 16))
            same("a file for the microphone", [name for name in videos() if "_mic" in name], [])

        with usual():
            try:
                file = record(t, meanwhile, 4)
            finally:
                for one in players:
                    one.close()
        same("files that are left", videos(), [f"shot.{ending}"])
        same("the sound", sound_facts(file), [(codec, str(RATE), 2)])
        sound = sound_of(file)
        heard(f"left in {ending}", sound[-3 * RATE:, 0], 440, 660)
        heard(f"right in {ending}", sound[-3 * RATE:, 1], 660, 440)
        length = about(file).length
        true(f"it is as long as the picture: {len(sound) / RATE:.2f} and {length:.2f}", abs(len(sound) / RATE - length) < 0.35)
        t.app.calm()
        shutil.rmtree(CAPTURES, ignore_errors=True)
        copy()


@check("the sound of a program that played before the recording", settings=DESKTOP)
def _(t):
    # Most people start music first. On GitHub's machines macOS gave nothing of it, and nobody knows yet whose fault that is.
    with usual(), playing(440, 660):
        file = record(t)
    heard("what played before", sound_of(file)[:, 0], 440, 660)


@check("microphone and desktop together", "Both together are mixed at full loudness", settings=BOTH | {"MicrophoneDeviceId": OTHER})
def _(t):
    players = []

    def meanwhile():
        # Only once it records, as in the check before.
        players.append(helper("tone", left=440, right=440, loud=0.3, device=None, area=[0, 640, 40, 680]))
        time.sleep(2.5)
        # The microphone hears only what is played to its own card.
        heard("the microphone", being_written("_mic")[1][-RATE:, 0], 900, 440)
        heard("the desktop", being_written("_desktop")[1][-RATE:, 0], 440)

    with usual(), playing(900, 900, 0.3, OTHER):
        try:
            file = record(t, meanwhile, 3)
        finally:
            for one in players:
                one.close()
    same("tracks with sound", len(sound_facts(file)), 1)
    # The end, where both are.
    sound = sound_of(file)[-3 * RATE:, 0]
    for tone in (440, 900):
        heard("the video", sound, tone)
    true(f"it is not turned down: {strength(sound[RATE // 2:RATE * 3 // 2], 440):.3f}", strength(sound[RATE // 2:RATE * 3 // 2], 440) > 0.2)
    true(f"peaks are held back: {loud(sound):.3f}", loud(sound) < 0.98)


@check("OddSnap's own sounds", "Mac: OddSnap's own sounds are left out", "Recording does not contain its own start sound", "OddSnap makes no sounds while desktop sound is recorded", settings=MICROPHONE | {"MuteSounds": False, "SoundVolume": 100})
def _(t):
    def meanwhile():
        time.sleep(1)
        before = len(t.files("png"))
        t.app.run("fullscreen")
        wait("a capture during the recording", lambda: len(t.files("png")) > before)
        time.sleep(1)

    # The usual microphone hears what OddSnap plays.
    with usual():
        levels = {}
        for name, how in (("microphone", MICROPHONE), ("both", BOTH), ("desktop", DESKTOP)):
            t.app.start(how | {"MuteSounds": False, "SoundVolume": 100})
            t.page.to_front()
            sound = sound_of(record(t, meanwhile))
            # Its start is heard by a microphone in the room, and may be.
            levels[name] = loud(sound if name == "desktop" else sound[RATE:])
            t.app.calm()
            shutil.rmtree(CAPTURES, ignore_errors=True)
            copy()
    print("     ", levels)
    true(f"a capture is heard otherwise: {levels['microphone']:.4f}", levels["microphone"] > 0.01)
    true(f"no sound is made while the desktop is recorded: {levels['both']:.4f}", levels["both"] < 0.003)
    true(f"nothing of OddSnap is in the sound of the desktop: {levels['desktop']:.4f}", levels["desktop"] < 0.003)


def shown_lights(area, seconds):
    """How often macOS itself shows the light in this time, to tell it from a picture that is missing in the video."""
    left, top, right, bottom = area
    middle = ((left + right) // 2 - 8, (top + bottom) // 2 - 8, (left + right) // 2 + 8, (top + bottom) // 2 + 8)
    end, count, was_white = time.time() + seconds, 0, True
    while time.time() < end:
        is_white = pixels(view(middle)).mean() > 200
        count += is_white and not was_white
        was_white = is_white
        time.sleep(0.02)
    return count


def starts_of(level, at):
    """When it gets high."""
    is_high = level > max(level.max() / 2, 1e-6)
    return at[numpy.flatnonzero(is_high & ~numpy.concatenate([[True], is_high[:-1]]))]


@check("sound that starts later, and a pause, stay with the picture", "Silence is filled in, so later sound does not move forward", "Sound stays in step within 150 ms", "Paused time is cut out, with no gap in picture or sound", settings=DESKTOP)
def _(t):
    def meanwhile():
        # Nothing plays yet.
        time.sleep(2)
        lights.append(helper("beeps", area=[value / scale() for value in AREA]))
        print(f"      in 4 seconds macOS itself showed the light {shown_lights(AREA, 4)} times")
        t.app.press("Pause")
        t.app.part("Resume")
        time.sleep(3.4)
        t.app.press("Resume")
        t.app.part("Pause")

    lights = []
    with usual():
        try:
            file = record(t, meanwhile, 4)
        finally:
            for one in lights:
                one.close()
    # 100 times a second how bright the middle is, and how loud it is.
    raw = tell("ffmpeg", "-v", "error", "-i", file, "-vf", "crop=100:100,scale=1:1:flags=area,fps=100", "-f", "rawvideo", "-pix_fmt", "gray", "-")
    # The page before it is not dark.
    bright = numpy.frombuffer(raw, numpy.uint8).astype(float)
    dark = numpy.flatnonzero(bright < 40)
    true("the light is in the picture", len(dark) and bright.max() > 200)
    bright[:dark[0]] = 0
    seen = starts_of(bright, numpy.arange(len(bright)) / 100)
    sound = abs(sound_of(file)[:, 0])
    parts = sound[:len(sound) // 240 * 240].reshape(-1, 240).max(axis=1)
    true(f"the beeps are heard: {loud(parts):.3f}", loud(parts) > 0.05)
    beeps = starts_of(parts, numpy.arange(len(parts)) * 240 / RATE)
    print(f"      light {numpy.round(seen, 2)}, sound {numpy.round(beeps, 2)}")
    # When the window says that it was white, to tell it from a picture that is missing in the video.
    lit = [float(line) for line in Path(f"{lights[0].log}.lights").read_text(encoding="utf-8").split()]
    print(f"      the window was lit {len(lit)} times, at {numpy.round(numpy.array(lit) - min(lit, default=0), 2)}")
    true(f"{NOT_OURS}the light came each second", len(lit) > 5 and numpy.diff(lit).max() < 1.3)
    true(f"{len(seen)} lights and {len(beeps)} beeps", len(seen) >= 6 and abs(len(seen) - len(beeps)) <= 1)
    true(f"the first beep belongs to the first light: {beeps[0] - seen[0]:+.3f} s", abs(beeps[0] - seen[0]) <= 0.15)
    late = [float(beeps[abs(beeps - at).argmin()] - at) for at in seen]
    # One can lie at the cut of the pause.
    late = sorted(late, key=abs)[:-1]
    true(f"the sound is {min(late) * 1000:+.0f} to {max(late) * 1000:+.0f} ms from the picture", max(abs(one) for one in late) <= 0.15)
    true(f"no gap where the pause was: {numpy.diff(beeps).max():.2f} s", numpy.diff(beeps).max() < 2.1)


@check("Discard with sound", "Discard also deletes temporary sound files", settings=BOTH)
def _(t):
    with usual(), playing():
        keys("option+shift+r")
        wait("the screen to choose an area", t.app.overlay)
        time.sleep(0.4)
        drag(*AREA)
        t.app.part("Stop", seconds=12)
        being_written("_mic")
        being_written("_desktop")
        t.app.press("Discard")
        wait("the bar is gone", lambda: not t.app.find("Stop"), 8)
        time.sleep(1)
    same("files that are left", videos(), [])


def goes_on(t, file, what, why):
    """The recording is there in full, and the log says why something is not in it."""
    found = about(file)
    true(f"{found.length:.1f} seconds without {what}", found.length > 2)
    true(f"the log says {why!r}", why in t.new_log())


# What was lost may be written down as an error.
@check("a microphone that is not there", "If the microphone fails, the recording goes on and a message says so", settings=MICROPHONE | {"MicrophoneDeviceId": "gone"}, errors=True)
def _(t):
    file = record(t, lambda: true("a message says it", LOST["microphone"] in t.app.message("Recording")))
    goes_on(t, file, "the microphone", "The microphone could not be used")
    is_from(numpy.asarray(first_of(file)).astype(int), *AREA[:2])


# The camera

def first_of(file, seconds=0.0):
    raw = tell("ffmpeg", "-v", "error", "-ss", seconds, "-i", file, "-frames:v", "1", "-f", "image2pipe", "-c:v", "png", "-")
    return Image.open(io.BytesIO(raw)).convert("RGB")


@check("a recording with a camera, and there is none", "Camera fails: ", "Says \"No camera was found.\" without one", settings=PLAIN | {"RecordWebcam": True}, errors=True)
def _(t):
    file = record(t, lambda: true("a message says it", LOST["camera"] in t.app.message("Recording", 12)))
    goes_on(t, file, "the camera", "No camera was found.")


# Half red, and half blue or green. What is asked for it is passed on to the real one.
STAND_IN = r"""#!/bin/bash
# Not a camera: it only says that there are two, and gives a picture for each.
if [[ " $* " == *" -list_devices "* ]]; then
    printf '%s\n' "[AVFoundation indev @ 0x1] AVFoundation video devices:" "[AVFoundation indev @ 0x1] [0] First made up" "[AVFoundation indev @ 0x1] [1] Second made up" \
        "[AVFoundation indev @ 0x1] [2] Capture screen 0" "[AVFoundation indev @ 0x1] AVFoundation audio devices:" >&2
    exit 1
fi
words=("$@"); new=(); n=0
while (( n < ${#words[@]} )); do
    if [[ "${words[n]} ${words[n+1]} ${words[n+4]}" == "-f avfoundation -i" ]]; then
        other=blue; [[ "${words[n+5]}" == Second* ]] && other=lime
        new+=(-re -f lavfi -i "color=c=red:s=640x720:r=30[a];color=c=$other:s=640x720:r=30[b];[a][b]hstack"); n=$((n + 6))
    else
        new+=("${words[n]}"); n=$((n + 1))
    fi
done
exec "@REAL@" "${new[@]}"
"""


@contextmanager
def stand_in(t, settings):
    """Where OddSnap looks first for ffmpeg."""
    real, file = true("ffmpeg", shutil.which("ffmpeg")), DATA / "ffmpeg"
    DATA.mkdir(parents=True, exist_ok=True)
    try:
        file.write_text(STAND_IN.replace("@REAL@", real), encoding="utf-8")
        file.chmod(0o755)
        t.app.start(settings)
        t.page.to_front()
        yield
    finally:
        file.unlink(missing_ok=True)


CAMERA = PLAIN | {"RecordWebcam": True}


@check("a stand-in for a camera in the settings", "Camera corner: Bottom right, Bottom left, Top right, Top left", "Camera size: Small, Medium, Large", "Position and size are only shown when the camera is on", settings=PLAIN)
def _(t):
    with stand_in(t, PLAIN):
        t.app.open_settings("Recording")
        same("what can be chosen", list_of(t, "Camera"), ("First made up", ["First made up", "Second made up"]))
        same("the corner while it is off", t.app.find("Camera position"), None)
        t.app.switch("Show camera in recordings")
        same("the corners", list_of(t, "Camera position"), ("Bottom right", ["Bottom right", "Bottom left", "Top right", "Top left"]))
        same("the sizes", list_of(t, "Camera size"), ("Medium", ["Small", "Medium", "Large"]))
        for name, choice in (("Camera", "Second made up"), ("Camera position", "Top left"), ("Camera size", "Large")):
            t.app.pick(name, choice)
        wanted = {"RecordWebcam": True, "WebcamDeviceId": "Second made up", "WebcamPosition": 3, "WebcamSize": 2}
        wait("the settings have it", lambda: {name: t.app.settings().get(name) for name in wanted} == wanted, 4)
        t.app.switch("Show camera in recordings")
        wait("the corner is hidden again", lambda: not t.app.find("Camera position"))


@check("the picture of a stand-in for a camera in the video", "Four corners; bottom right by default", "Small, medium or large: 20, 28 or 36 %", "Mirrored, like a mirror", "Keeps a margin of 3 %", "Rounded corners (Capture/WebcamCompositor",
       "When the chosen camera is gone, the first one is used", settings=PLAIN)
def _(t):
    area, colors = (200, 180, 840, 540), {"blue": (0, 0, 255), "lime": (0, 255, 0)}
    w, h, margin = area[2] - area[0], area[3] - area[1], 11
    # None: as it is by itself.
    turns = ((None, None, None, 0.28, "blue"), (1, 0, "Second made up", 0.20, "lime"), (2, 2, "gone", 0.36, "blue"), (3, 1, "First made up", 0.28, "blue"))
    with beside("color", area=[value / scale() for value in area], color=(128, 128, 128)), stand_in(t, CAMERA):
        for corner, size, name, share, other in turns:
            t.app.start(CAMERA | {"WebcamPosition": corner, "WebcamSize": size, "WebcamDeviceId": name})
            t.page.to_front()
            picture = pixels(first_of(record(t, seconds=4, area=area), 2.5))
            high = h * share
            wide = high * 16 / 9
            left = margin if corner in (1, 3) else w - margin - wide
            top = margin if corner in (2, 3) else h - margin - high
            is_other = abs(picture - 128).max(axis=-1) > 60
            ys, xs = numpy.flatnonzero(is_other.sum(axis=1) > 8), numpy.flatnonzero(is_other.sum(axis=0) > 8)
            true(f"a camera is in the picture with corner {corner}", len(xs) and len(ys))
            near(f"its place with corner {corner} and size {size}", (xs[0], ys[0], xs[-1] + 1, ys[-1] + 1), (left, top, left + wide, top + high), 3)
            for part, color in ((0.25, colors[other]), (0.75, (255, 0, 0))):
                found = picture[round(top + high / 2), round(left + wide * part)]
                true(f"the color at {part} of its width is {tuple(found)}, not {color}", abs(found - numpy.array(color)).max() < 60)
            # The small one is rounded by 6 pixels, and the video mixes colors a little. So a corner is what is not the camera
            # in the outermost 6 x 6 pixels: 12 or more, and up to 4 when it is not round.
            inside = is_other[ys[0]:ys[-1] + 1, xs[0]:xs[-1] + 1]
            corners = [inside[down, along] for down in (slice(0, 6), slice(-6, None)) for along in (slice(0, 6), slice(-6, None))]
            free = [int((~one).sum()) for one in corners]
            true(f"its corners are round: {free} pixels are free", min(free) >= 8)
            middle, center = inside.shape[0] // 2, inside.shape[1] // 2
            true("its edges are straight", inside[2, center - 20:center + 20].all() and inside[-3, center - 20:center + 20].all() and inside[middle - 10:middle + 10, 2].all() and inside[middle - 10:middle + 10, -3].all())
            t.app.calm()
            shutil.rmtree(CAPTURES, ignore_errors=True)
            copy()


# Both displays

NOTHING = {"WindowDetection": 0, "ShowCaptureMagnifier": False, "ShowCrosshairGuides": False}


def bar_of_tools(t):
    parts = [t.app.part(name) for name in ("Select", "Close")]
    return min(part.area[0] for part in parts), min(part.area[1] for part in parts), max(part.area[2] for part in parts), max(part.area[3] for part in parts)


@check("the capture screen is on the display with the pointer", "With that setting off, only the monitor with the pointer is covered", "Mac always covers only the monitor with the pointer", "The capture screen covers one display, not all of them",
       "On the monitor with the pointer (Helpers/ToolbarLayout", "Dragging to the last pixel of a monitor includes that last row and column", settings=NOTHING)
def _(t):
    with desk() as d:
        right, bottom = d.second.area[2:]
        for n, (one, area) in enumerate(((d.second, d.place(300, 250)), (d.main, FREE), (d.second, (right - 300, bottom - 200, right - 1, bottom - 1)))):
            other = d.main if one is d.second else d.second
            move(area[0], area[1])
            time.sleep(0.3)
            before = view(other.area)
            open_over(t, one)
            same("a capture screen on the other display", over(t, other), None)
            true("the other display stays as it is", differs(before, view(other.area)) < 0.01)
            bar = bar_of_tools(t)
            near("the bar: its middle and the top of its buttons", (middle_of(bar)[0], bar[1]), (middle_of(one.work)[0], one.work[1] + 20), 3)
            drag(*area)
            is_away(t, one)
            picture = t.picture(count=n + 1)
            if one is d.main:
                same("where", place_of(picture), area)
            else:
                # The last one goes to the last pixel, and has it.
                is_exact("the capture", picture, d, (*area[:2], *((right, bottom) if n == 2 else area[2:])))
            t.app.calm()


@check("pictures of both displays", "Takes all monitors in one picture", "A frozen single monitor is put into a new picture of the whole desktop", "Mac: an area over several monitors is put together from each one", settings=NOTHING)
def _(t):
    w = monitor()[0]
    across = (w - 200, 300, w + 260, 620)
    t.app.start(NOTHING | {"LastCaptureRegionX": across[0], "LastCaptureRegionY": across[1], "LastCaptureRegionWidth": across[2] - across[0], "LastCaptureRegionHeight": across[3] - across[1]})
    t.page.to_front()

    def is_whole(picture):
        same("the size", picture.size, (d.all[2], d.all[3]))
        same("the main one", place_of(picture.crop(FREE)), FREE)
        area = d.place(100, 100, 900, 600)
        is_exact("the second one", part_of(picture, d, area), d, area)
        true("nothing above the second one, which is lower", not pixels(picture.crop((w + 5, 0, w + 600, d.second.area[1]))).any())

    with desk() as d:
        t.app.run("last")
        picture = t.picture(count=1)
        same("the size of the area over both", picture.size, (across[2] - across[0], across[3] - across[1]))
        same("its left part", place_of(picture.crop((0, 0, 200, 320))), (across[0], across[1], w, across[3]))
        is_exact("its right part", picture.crop((200, 0, 460, 320)), d, (w, *across[1:]))
        t.app.calm()
        for n, at in enumerate(((500, 640), d.middle)):
            move(*at)
            time.sleep(0.3)
            t.app.run("fullscreen")
            is_whole(t.picture(count=n + 2))
            t.app.calm()
        move(*d.middle)
        open_over(t, d.second)
        # The page is gone now, but the capture screen still has it.
        d.close_page()
        t.app.tool("Fullscreen capture")
        is_away(t, d.second)
        is_whole(t.picture(count=4))


@check("previews on both displays", "A preview shows after a capture, on the screen where the mouse is", settings=NOTHING)
def _(t):
    with desk() as d:
        ends = []
        for n, (one, area) in enumerate(((d.main, FREE), (d.second, d.place(300, 250)))):
            taken(t, one, area, n + 1)
            preview = t.app.preview()
            true(f"the preview {preview.around} is on the display at {one.area}", is_in(preview.area, one.work))
            ends.append((one.work[2] - preview.area[2], one.work[3] - preview.area[3]))
            t.app.calm()
        near("how far it is from the corner, on both", ends[1], ends[0], 1)
        true(f"it is near the corner: {ends}", max(ends[0]) < 40)


@check("small windows on both displays", "It opens at the top middle of the monitor with the mouse, 12 px down", "It opens at the top right, 12 px in, on the screen with the mouse", "Opens in the middle of the screen with the mouse", settings=NOTHING)
def _(t):
    with desk() as d:
        for one, at in ((d.second, d.place(300, 500)), (d.main, FREE)):
            left, top, right, _ = one.work
            move(*at[:2])
            t.app.run("toolbar")
            around = t.app.part("Rectangle select").around
            near("the quick toolbar: its middle and top", (middle_of(around)[0], around[1]), (middle_of(one.work)[0], top + 12), 2)
            t.app.run("toolbar")
            wait("it is gone", lambda: not t.app.windows())
            t.app.run("recent")
            window = t.app.window("Recent captures")
            time.sleep(0.4)
            near("the recent captures: right and top", (window.area[2], window.area[1]), (right - 12, top + 12), 3)
            t.app.run("recent")
            t.app.no_window("Recent captures")
            t.app.run("pin", str(made("far pin.png", (320, 200), (200, 1, 90))))
            pin = wait("the pin", lambda: t.app.panel_of(320, 200))
            near("the middle of the pin", pin.middle, middle_of(one.work), 3)
            true("it closes", t.app.calm())


@check("the settings open on the display with the pointer", "A window opens in the middle of the monitor with the mouse", settings=NOTHING)
def _(t):
    with desk() as d:
        for one, at in ((d.main, FREE), (d.second, d.place(500, 400))):
            move(*at[:2])
            t.app.run("settings")
            window = t.app.window(*PAGES, seconds=12)
            time.sleep(0.8)
            window = t.app.window(*PAGES)
            true(f"the settings at {window.area} are on the display at {one.area}", is_in(window.area, one.area))
            true("they close", t.app.calm())


@check("recording on the second display", "Bar sits top middle of the monitor with the mouse", "Other monitors are not darkened", settings=PLAIN | NOTHING)
def _(t):
    with desk() as d:
        area = d.place(320, 280, 480, 320)
        move(*d.middle)
        open_over(t, d.second, "record")
        ends = [t.app.part(name).area for name in ("GIF", "MKV")]
        true(f"the formats are at its top: {ends}", all(is_in(end, d.second.area) for end in ends) and ends[0][1] - d.second.work[1] < 60)
        # Words can be left of them.
        middle = middle_of(ends[0][:2] + ends[1][2:])[0]
        true(f"and near its middle: {middle}", abs(middle - middle_of(d.second.work)[0]) < SECOND[0] / 6)
        keys("esc")
        is_away(t, d.second)
        open_over(t, d.second, "record")
        drag(*area)
        stop_button = t.app.part("Stop", seconds=12)
        true(f"the bar {stop_button.around} is there too", is_in(stop_button.around, d.second.area))
        time.sleep(1)
        # macOS leaves the dark windows out of every picture, so only where they are can be seen.
        (left, top, right, bottom), (x, y, end_x, end_y) = d.second.area, area
        there = {window.area for window in t.app.windows()}
        dark = {(left, top, right, y), (left, end_y, right, bottom), (left, y, x, end_y), (end_x, y, right, end_y)}
        true(f"it is dark around it: {there}", dark <= there)
        same("windows on the main one, which stays as it is", [one for one in there if one[0] < d.main.area[2]], [])
        time.sleep(1)
        stop(t)
        file = saved(t)
        same("the size", about(file).size, (480, 320))
        left, top = d.second.area[:2]
        is_from(pixels(first_of(file, 0.5)), area[0] - left, area[1] - top)


@check("the second display is taken away", "A monitor that is added or removed is noticed", "Fully off-screen counts as none", settings=NOTHING)
def _(t):
    with desk() as d:
        area = d.place(400, 300)
        is_exact("the capture", taken(t, d.second, area, 1), d, area)
        t.app.preview()
        d.close()
        true("OddSnap goes on", t.app.answers())
        preview = t.app.find("Toast preview image")
        true(f"a preview is not left where no display is: {preview}", preview is None or is_in(preview.area, (0, 0, *monitor())))
        t.app.calm()
        t.app.run("last")
        t.app.message("No previous region")
        t.app.calm()
        move(500, 640)
        t.app.capture()
        t.app.take(*FREE)
        same("where the next capture is", place_of(t.picture(count=2)), FREE)
        t.app.calm()
        t.app.run("fullscreen")
        same("the size of a full screen", t.picture(count=3).size, monitor())


@check("a display with twice as many pixels", "Mac: pictures use the sharpest scale of all monitors", "Mac: everything is as sharp as the densest display", "The bar is as large as the monitor it is on wants",
       "The capture screen keeps its size when it lies on monitors with different scaling", settings=NOTHING)
def _(t):
    if scale() != 1:
        raise Fail(f"{NOT_OURS}the main display has {scale():g} pixels in a point, not 1")
    with desk(sharp=True) as d:
        # From here on there are two pixels for each point of the main display too.
        area = d.place(700, 500, 640, 360)
        is_exact("the capture", taken(t, d.second, area, 1), d, area)
        t.app.calm()
        picture = taken(t, d.main, tuple(2 * value for value in FREE), 2)
        same("the size of a capture on the main one", picture.size, (640, 360))
        off = abs(pixels(picture.resize((320, 180), Image.BOX)) - pattern(FREE))
        # macOS smooths what it makes larger. Where a color starts again after 255 that is far off.
        true(f"it is from the right place: {(off.max(axis=-1) > 12).mean():.3f} are different", (off.max(axis=-1) > 12).mean() < 0.05)
        t.app.calm()
        bars = []
        for one, at in ((d.main, (1000, 1000)), (d.second, d.middle)):
            move(*at)
            open_over(t, one)
            bar = bar_of_tools(t)
            near("the middle of the bar", middle_of(bar)[:1], middle_of(one.work)[:1], 4)
            bars.append(bar[3] - bar[1])
            keys("esc")
            is_away(t, one)
        near("the height of a button in points, on both", (bars[1] / 2,), (bars[0] / 2,), 1)
        t.app.run("fullscreen")
        same("the size of a full screen", t.picture(count=3).size, d.all[2:])


# The last one, because it takes a sound card away.
@check("the microphone is taken away during a recording", "Mac: 3 seconds without sound says \"The microphone stopped.\"", settings=MICROPHONE | {"MicrophoneDeviceId": OTHER}, errors=True)
def _(t):
    away = Path("/Library/Audio") / DRIVER.name

    def again():
        subprocess.run(["sudo", "-n", "killall", "coreaudiod"], check=True, capture_output=True, timeout=20)

    def meanwhile():
        time.sleep(1)
        being_written("_mic")
        subprocess.run(["sudo", "-n", "mv", str(DRIVER), str(away)], check=True, capture_output=True, timeout=20)
        again()
        true("a message says it", LOST["microphone"] in t.app.message("Recording", 15))
        t.app.part("Stop")

    with usual():
        pass
    try:
        file = record(t, meanwhile)
        goes_on(t, file, "the microphone", "The microphone stopped.")
        true("it went on after that", about(file).length > 5)
    finally:
        if away.exists():
            subprocess.run(["sudo", "-n", "mv", str(away), str(DRIVER)], check=True, capture_output=True, timeout=20)
            again()
            wait("the sound card is back", lambda: card(OTHER), 20)


if __name__ == "__main__":
    run_helper(sys.argv[1], sys.argv[2], json.loads(sys.argv[3]))
