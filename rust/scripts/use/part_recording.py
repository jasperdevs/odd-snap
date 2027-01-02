"""Recordings, the window that edits them, and scrolling captures. It looks at the pictures in the files.

Run by itself this file is one of two windows that can be recorded: a clock that every picture can be read from, and a
page that scrolls.
"""
import hashlib
import math
import threading

import win32file

from base import *

# Everything that a check here can change, because settings stay for the next one.
PLAIN = {
    "RecordingFormat": 1, "RecordingQuality": 0, "RecordingFps": 30, "GifFps": 15, "RecordDesktopAudio": False, "RecordMicrophone": False, "RecordWebcam": False,
    "AdjustRecordingArea": False, "RecordingCountdownSeconds": 0, "OpenEditorAfterRecording": False, "TrimRecordings": False, "ShowCursor": False,
    "ShowClicksInRecordings": False, "ShowKeysInRecordings": False, "RecordingKeys": 0, "MaxRecordingMegabytes": 0, "SaveHistory": True,
    "CaptionRecordings": False, "CaptionModel": 0, "ScrollingCaptureMode": 0, "ToolHotkeys": None,
}
ADJUST = PLAIN | {"AdjustRecordingArea": True}
COUNT = PLAIN | {"RecordingCountdownSeconds": 10}
EDITOR = PLAIN | {"OpenEditorAfterRecording": True}
CLICKS = PLAIN | {"ShowClicksInRecordings": True, "ShowKeysInRecordings": True}

# On the page behind.
AREA = (400, 300, 640, 460)
CLOCK = (700, 400, 1020, 560)
VIEW = (300, 200, 1000, 700)
EDITING = "Edit recording"


# A clock: 16 blocks, black or white, that say the hundredths of a second in Gray code

def blocks(n):
    n &= 0xFFFF
    return [bool((n ^ n >> 1) >> bit & 1) for bit in range(16)]


def told(picture):
    """The hundredths of a second in a picture of the clock, of any size. None when it is not one."""
    gray = numpy.asarray(picture)[..., :3].astype(int).mean(axis=-1)
    h, w = gray.shape
    n = value = 0
    for bit in range(16):
        x, y = int((bit % 8 + 0.5) * w / 8), int((bit // 8 + 0.5) * h / 2)
        light = gray[y - 1:y + 2, x - 1:x + 2].mean()
        if 80 < light < 175:
            return None
        n |= (light > 127) << bit
    while n:
        value ^= n
        n >>= 1
    return value


def clock_picture(n, w=320, h=160):
    picture = numpy.zeros((h, w, 3), numpy.uint8)
    for bit, on in enumerate(blocks(n)):
        picture[bit // 8 * h // 2:(bit // 8 + 1) * h // 2, bit % 8 * w // 8:(bit % 8 + 1) * w // 8] = 255 * on
    return picture


def when(n):
    """The time of day that the clock meant, near now."""
    now = time.time()
    return now + ((n - int(now * 100) + 32768 & 0xFFFF) - 32768) / 100


class Clock:
    """Over the page while it is used."""

    def __init__(self, t):
        self.page = t.page

    def __enter__(self):
        self.process = subprocess.Popen([sys.executable, __file__, "clock"])

        def is_there():
            now = told(screen(CLOCK))
            return now is not None and abs(when(now) - time.time()) < 1
        try:
            wait("the clock", is_there, 20)
            self.page.to_front()
        except Exception:
            self.__exit__()
            raise
        return self

    def __exit__(self, *_):
        self.process.kill()
        self.process.wait()


# Files

def tell(*arguments):
    done = subprocess.run([str(a) for a in arguments], capture_output=True, timeout=180)
    if done.returncode:
        raise Fail(f"{arguments[0]}: {done.stderr.decode(errors='replace')[-600:]}")
    return done.stdout


def about(file):
    """Of the picture, with `length` in seconds and `sound`."""
    found = json.loads(tell("ffprobe", "-v", "error", "-show_streams", "-show_format", "-of", "json", file))
    kinds = {stream["codec_type"]: stream for stream in found["streams"]}
    above, below = kinds["video"]["r_frame_rate"].split("/")
    return kinds["video"] | {"length": float(found["format"]["duration"]), "fps": int(above) / int(below), "size": (kinds["video"]["width"], kinds["video"]["height"]), "sound": kinds.get("audio")}


def moments(file):
    """When each picture is shown."""
    found = json.loads(tell("ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "frame=best_effort_timestamp_time", "-of", "json", file))
    return [float(frame["best_effort_timestamp_time"]) for frame in found["frames"]]


def pictures(file, *how):
    w, h = about(file)["size"]
    # The quick way of FFmpeg to RGB cuts off instead of rounding, so everything would be 1 or 2 too dark.
    exact = "scale=flags=bicubic+accurate_rnd+full_chroma_int,format=rgb24"
    raw = tell("ffmpeg", "-v", "error", *how, "-i", file, "-fps_mode", "passthrough", "-vf", exact, "-f", "rawvideo", "-pix_fmt", "rgb24", "-")
    return numpy.frombuffer(raw, numpy.uint8).reshape(-1, h, w, 3)


def first(file):
    raw = pictures(file, "-t", "0.2")
    return raw[0]


def clocks(file):
    """Of each picture: when it is shown, and what the clock in it says."""
    found = [(at, told(picture)) for at, picture in zip(moments(file), pictures(file))]
    good = [(at, n) for at, n in found if n is not None]
    true(f"{len(good)} of {len(found)} pictures can be read", len(good) >= max(1, len(found) * 0.9))
    return good


def is_in_time(late):
    """`late`: for each picture, what the clock in it says minus when it is shown. The clock is a program too and can stand still
    for a moment, so a few pictures may be further off."""
    low, high = numpy.percentile(late, [5, 95])
    half = len(late) // 2
    drift = numpy.median(late[half:]) - numpy.median(late[:half])
    facts = f"most within {high - low:.2f} s, all within {max(late) - min(late):.2f} s, {drift:+.2f} s from the first half to the second"
    print("     ", facts)
    true(f"the time in it is right: {facts}; {[round(float(one - low), 2) for one in late]}", high - low < 0.35 and max(late) - min(late) < 0.6 and abs(drift) < 0.15)


def around(values):
    """The middle of numbers that start again after 255."""
    angles = values * (2 * math.pi / 256)
    return math.atan2(numpy.sin(angles).mean(), numpy.cos(angles).mean()) * 256 / (2 * math.pi) % 256


def is_from(picture, x, y, by=0.7):
    """Whether the left top corner of a recorded picture was there on the page. One pixel beside it is wrong."""
    y_in, x_in = numpy.mgrid[:picture.shape[0], :picture.shape[1]]
    found = around(picture[..., 0].astype(int) - x_in), around(picture[..., 1].astype(int) - y_in)
    off = [abs((one - want + 128) % 256 - 128) for one, want in zip(found, (x & 255, y & 255))]
    true(f"it starts at {x}, {y} (found {found[0]:.2f}, {found[1]:.2f} of {x & 255}, {y & 255})", max(off) <= by)


def made(name, seconds, size=(320, 160), fps=30, noise=False, sound=False, codec=("-c:v", "libx264", "-g", "60")):
    """A recording of the clock from 0 on, or of noise. Made only once."""
    file = WORK / name
    if file.exists():
        return file
    w, h = size
    part = file.with_name(f"making-{name}")
    how = ["ffmpeg", "-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{w}x{h}", "-r", str(fps), "-i", "-"]
    how += ["-f", "lavfi", "-i", f"sine=frequency=1000:sample_rate=48000:duration={seconds}", "-c:a", "aac"] if sound else []
    process = subprocess.Popen([*how, *codec, "-pix_fmt", "yuv420p", str(part)], stdin=subprocess.PIPE)
    dice = numpy.random.default_rng(1)
    some = [dice.integers(0, 256, (h, w, 3), numpy.uint8).tobytes() for _ in range(12)] if noise else None
    for n in range(round(seconds * fps)):
        process.stdin.write(some[n % 12] if noise else clock_picture(round(n * 100 / fps), w, h).tobytes())
    process.stdin.close()
    same("ffmpeg", process.wait(), 0)
    part.rename(file)
    return file


def sum_of(file):
    return hashlib.sha256(Path(file).read_bytes()).hexdigest()


def videos():
    folder = CAPTURES / "Videos"
    return sorted(file.name for file in folder.rglob("*") if file.is_file()) if folder.exists() else []


# Recording

def bar(app):
    """The small bar beside the area. Messages are higher, and the tip of a button is smaller."""
    return next((one for one in app.windows("OddSnap") if 30 < one.size[1] < 60 and 2 * one.size[1] < one.size[0] < 1000), None)


def middle_of(app):
    """Where the bar is: it keeps its middle and its top when its words get longer or shorter."""
    left, top, right, _ = bar(app).area
    return (left + right) / 2, top


def stays(what, app, there):
    now = middle_of(app)
    true(f"{what}: {now}, before {there}", abs(now[0] - there[0]) <= 1 and now[1] == there[1])


def chooser(t, how=None):
    t.app.run(how) if how else keys("alt+shift+r")
    wait("the screen to choose an area", t.app.overlay)
    time.sleep(0.4)


def record(t, area=AREA, how=None):
    """Returns when it was surely recording."""
    starts = lambda: t.app.log().count("perf.recording.start")
    before = starts()
    chooser(t, how)
    drag(*area)
    wait("the bar of the recording", lambda: bar(t.app), 10)
    # The bar can be there some time before the first picture is taken, which is 0.26 seconds after this line.
    end = time.time() + 4
    while starts() == before and time.time() < end:
        time.sleep(0.05)
    time.sleep(0.6)
    return time.time()


def stop(t):
    keys("alt+shift+r")
    wait("the bar is gone", lambda: not bar(t.app), 5)


def saved(t, seconds=60):
    """The file, which is copied when all is done. For when no editor opens."""
    is_one = lambda: [file for file in copied_files() if Path(file).suffix in (".mp4", ".webm", ".mkv", ".gif")]
    file = Path(wait("the recording is copied as a file", is_one, seconds, 0.3)[0])
    copy()
    return file


def on_preview(t, title, seconds=8):
    """The text below this title on a preview. `message` only knows cards without a picture."""
    def look():
        texts = [part.name for part in t.app.parts("OddSnap") if part.kind == "text"]
        return next(((texts[n + 1:] or [" "])[0] for n, text in enumerate(texts) if text == title), None)
    return wait(f"a preview that says {title!r}", look, seconds)


def short(t, area=AREA, seconds=1.0, how=None):
    record(t, area, how)
    time.sleep(seconds)
    stop(t)
    return saved(t)


def nothing_was_made(t):
    time.sleep(1.2)
    same("the bar", bar(t.app), None)
    same("files", t.files(), [])
    same("the clipboard", clipboard_kinds(), [])


@check("what moves is recorded, at the right time", "Videos go to a \"Videos\" folder inside the save folder", "File name follows the name pattern from settings (App/App.Capture.cs:93", "Missing save folder is made (Capture/RecordingForm.Recording.cs:97",
       "The file is copied to the clipboard (App/App.Capture.cs:232", settings=PLAIN)
def _(t):
    true("the folder is not there", not CAPTURES.exists())
    with Clock(t):
        began = record(t, CLOCK)
        time.sleep(3)
        ended = time.time()
        stop(t)
        file = saved(t)
    same("where", file, CAPTURES / "Videos" / "shot.mp4")
    found = about(file)
    same("codec, size and pictures a second", (found["codec_name"], found["size"], found["fps"], found["pix_fmt"]), ("h264", (320, 160), 30, "yuv420p"))
    same("sound", found["sound"], None)
    shown = [(at, when(n)) for at, n in clocks(file)]
    late = [real - at for at, real in shown]
    is_in_time(late)
    true(f"it only goes on", all(b[1] >= a[1] for a, b in zip(shown, shown[1:])))
    true(f"it ends when it was stopped: {ended - shown[-1][1]:.2f}", -0.6 < ended - shown[-1][1] < 0.5)
    true(f"it starts at once: {shown[0][1] - began:.2f}", shown[0][1] < began + 0.8)
    true(f"{len({n for _, n in shown})} different pictures", len({n for _, n in shown}) > 25)


@check("a page that stands still", "A full picture every 2 seconds, so jumping in the video is quick", "Last picture lasts until the moment of Stop", "A finished MP4 is a normal file that starts quickly online",
       "H.264 has a top data rate that grows with size and frame rate, at least 8 Mbit/s", settings=PLAIN)
def _(t):
    began = record(t)
    time.sleep(5)
    ended = time.time()
    stop(t)
    file = saved(t)
    length = about(file)["length"]
    true(f"{length:.2f} seconds, and it was {ended - began:.2f} and a moment", ended - began - 0.8 < length < ended - began + 1.5)
    is_from(pictures(file)[-1], 400, 300)
    packets = json.loads(tell("ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "packet=pts_time,flags", "-of", "json", file))["packets"]
    full = [round(float(packet["pts_time"]), 1) for packet in packets if packet["flags"].startswith("K")]
    same("the full pictures", full[:3], [0, 2, 4])
    data = file.read_bytes()
    true("what it is comes before the pictures", 0 < data.find(b"moov") < data.find(b"mdat"))
    true("it is in one piece", b"moof" not in data)
    small = re.search(rb"vbv_maxrate=(\d+)", data)
    t.app.start(PLAIN | {"RecordingFps": 60})
    large = re.search(rb"vbv_maxrate=(\d+)", short(t, (300, 200, 1900, 1000)).read_bytes())
    same("the top data rate of a small one", int(small[1]), 8000)
    same("and of a large one", int(large[1]), 1600 * 800 * 60 * 16 // 100 // 1000)


@check("the colors are right", "Colours are marked as HD colours, so white, black and red look right in players", settings=PLAIN)
def _(t):
    wanted = [(255, 255, 255), (0, 0, 0), (230, 20, 20), (20, 200, 40), (30, 60, 220)]
    painted = subprocess.Popen([sys.executable, __file__, "colors", json.dumps(wanted)])
    try:
        wait("the colors", lambda: screen((410, 340, 411, 341)).convert("RGB").getpixel((0, 0)) == wanted[0], 20)
        file = short(t, (400, 300, 900, 400))
    finally:
        painted.kill()
        painted.wait()
    found = about(file)
    same("how they are marked", [found.get(name) for name in ("color_space", "color_primaries", "color_transfer")], ["bt709"] * 3)
    picture = first(file)
    for n, color in enumerate(wanted):
        got = picture[40:60, n * 100 + 40:n * 100 + 60].reshape(-1, 3).mean(axis=0)
        true(f"{color} is {got.round()}", abs(got - color).max() < 8)


@check("a very short one, and one stopped at once", errors=True, settings=PLAIN)
def _(t):
    chooser(t)
    drag(*AREA)
    wait("the bar", lambda: bar(t.app), 10)
    stop(t)
    # Nothing is recorded in the first 0.26 seconds, so there may be no picture at all. Then it has to say so.
    wait("a file, or a message", lambda: copied_files() or t.app.find("Recording error", window="OddSnap"), 20)
    print("     ", "stopped at once:", copied_files(), t.app.messages())
    t.app.calm()
    copy()
    record(t)
    stop(t)
    file = saved(t)
    is_from(first(file), 400, 300)
    true("shorter than 2 seconds", about(file)["length"] < 2)


@check("Stop with a double click", settings=PLAIN)
def _(t):
    record(t)
    t.app.part("Stop").click(times=2)
    saved(t)
    nothing = t.app.overlay()
    same("another screen to choose", nothing, None)
    same("files", videos(), ["shot.mp4"])


@check("two recordings, and the first is not touched", "An existing file is never replaced; a new name is chosen", settings=PLAIN)
def _(t):
    one = short(t)
    before = sum_of(one)
    two = short(t, (900, 600, 1100, 700))
    true(f"another name: {two.name}", one != two and len(videos()) == 2)
    same("the first", sum_of(one), before)
    is_from(first(two), 900, 600)


@check("history has it, or not", "Recording is added to History when History is on", settings=PLAIN)
def _(t):
    # The checks before this one made a file with the same name, and its row is there until the new one is written.
    old = {(row["file_path"], row["captured_at_ticks"]) for row in t.app.history()}
    file = short(t)
    row = wait("a new row in history", lambda: [row for row in t.app.history() if row["file_path"].lower() == str(file).lower() and (row["file_path"], row["captured_at_ticks"]) not in old])[0]
    same("its size", row["file_size_bytes"], file.stat().st_size)
    t.app.start(PLAIN | {"SaveHistory": False, "FileNameTemplate": "not kept"})
    file = short(t)
    same("its name", file.name, "not kept.mp4")
    time.sleep(1)
    same("rows with the other", [row for row in t.app.history() if "not kept" in row["file_path"]], [])


@check("in a folder of the month", "Month folders are used when that setting is on", settings=PLAIN | {"SaveInMonthlyFolders": True})
def _(t):
    file = short(t)
    same("the folder above", file.parent.parent, CAPTURES / "Videos")
    true(f"{file.parent.name} is a month", re.fullmatch(time.strftime("%Y.?%m"), file.parent.name))


@check("Pause leaves no gap", "Pause button stops the clock and becomes Resume", "While paused the dot is grey", settings=PLAIN)
def _(t):
    def seen():
        return screen(bar(t.app).area)

    def red(picture):
        picture = pixels(picture)
        return int(((picture[..., 0] > 200) & (picture[..., 1] < 90) & (picture[..., 2] < 90)).sum())

    with Clock(t):
        record(t, CLOCK)
        time.sleep(1)
        true("a red dot", red(seen()) > 20)
        t.app.press("Pause")
        paused = time.time()
        t.app.part("Resume")
        move(300, 900)
        time.sleep(0.4)
        before = seen()
        same("red while paused", red(before), 0)
        time.sleep(2.2)
        same("the clock of the bar moved", differs(before, seen()), 0)
        t.app.press("Resume")
        resumed = time.time()
        t.app.part("Pause")
        true("red again", red(seen()) > 20)
        time.sleep(1.5)
        stop(t)
        file = saved(t)
    shown = [(at, when(n)) for at, n in clocks(file)]
    jumps = [(a, b) for a, b in zip(shown, shown[1:]) if b[1] - a[1] > 1]
    same("jumps of the clock", len(jumps), 1)
    (at, last), (then, new) = jumps[0]
    true(f"the pause of {resumed - paused:.1f} s is out ({new - last:.1f} s)", abs((new - last) - (resumed - paused)) < 0.9)
    true(f"the picture before it does not stay: {then - at:.2f}", then - at < 0.35)
    late = [real - at for at, real in shown if real <= last]
    true("the same clock before", max(late) - min(late) < 0.35)
    true(f"the length {about(file)['length']:.1f} is without it", abs(about(file)["length"] - (shown[-1][1] - shown[0][1] - (new - last))) < 0.4)


@check("Discard deletes it", "Discard deletes the file, without asking", settings=PLAIN)
def _(t):
    record(t)
    true("it is written", wait("a file", videos))
    t.app.press("Discard")
    wait("the file is gone", lambda: not videos(), 8)
    nothing_was_made(t)
    same("windows", t.app.windows(), [])


@check("the mouse and the keys belong to the page below", "Mouse and keyboard go back to the app below when recording starts", "Clicks go through the darkness (Capture/RecordingSurroundings.cs:69", "Esc does nothing once recording runs",
       "Red border of 2 pixels", "Rest of the monitor is darkened", settings=PLAIN)
def _(t):
    began = record(t)
    keys("j", "esc")
    click(1300, 800)
    click(500, 380)
    heard = wait("the page hears a key and two clicks", lambda: (lambda all: all if len(all) >= 4 else None)([event for event in t.page.heard(began) if event["what"] in ("key", "press")]))
    same("the keys", [event["key"] for event in heard if event["what"] == "key"], ["j", "Escape"])
    same("the clicks", [(event["x"], event["y"]) for event in heard if event["what"] == "press"], [(1300, 800), (500, 380)])
    true("it still records", bar(t.app))
    around_it = pixels(screen((390, 290, 650, 470)))
    line = around_it[80, 10 - 4:10]
    true(f"red left of it: {line.tolist()}", ((line[:, 0] > 200) & (line[:, 1] < 90)).sum() == 2)
    same("the inside", differs(screen((400, 300, 640, 460)), Image.fromarray(pattern(AREA).astype(numpy.uint8))), 0)
    outside = pixels(screen((1200, 700, 1400, 800))).mean() / pattern((1200, 700, 1400, 800)).mean()
    true(f"{outside:.2f} of the light beside it", outside < 0.85)
    stop(t)
    saved(t)


@check("the bar can be dragged", "Bar can be dragged and stays there", settings=PLAIN)
def _(t):
    record(t)
    left, top, right, bottom = bar(t.app).area
    drag(left + 8, (top + bottom) // 2, left + 208, (top + bottom) // 2 + 300)
    there = bar(t.app).area
    true(f"it moved from {left, top} to {there}", abs(there[0] - left - 200) <= 2 and abs(there[1] - top - 300) <= 2)
    # The text gets longer. The buttons stay, so a second click in the same place is no other button.
    there = t.app.part("Pause").area
    t.app.press("Pause")
    same("where Resume is after Pause", t.app.part("Resume").area, there)
    time.sleep(1)
    same("and later", t.app.part("Resume").area, there)
    t.app.press("Stop")
    saved(t)


@check("Stop takes everything away at once", "Stop closes bar and border at once and saves in the background", settings=PLAIN | {"RecordingFormat": 0, "GifFps": 30})
def _(t):
    with Clock(t):
        record(t, (300, 200, 1700, 950))
        time.sleep(4)
        t.app.press("Stop")
        wait("no bar and no border", lambda: not [w for w in t.app.windows() if not w.title or w.size[1] < 60], 1)
        same("what is copied then", clipboard_kinds(), [])
        saved(t)


@check("another one starts while the last is saved", "A new recording can start while the last one is saving", "Message \"Recording / Encoding, please wait...\"", settings=PLAIN | {"RecordingFormat": 0, "GifFps": 30})
def _(t):
    with Clock(t):
        record(t, (300, 200, 1700, 950))
        # Long enough that it takes longer to save than to choose an area.
        time.sleep(18)
        stop(t)
        same("the message", t.app.message("Recording"), "Encoding, please wait...")
        chooser(t, "record")
        # The format of this one only.
        keys("tab")
        drag(*CLOCK)
        wait("the bar", lambda: bar(t.app), 10)
        same("the first is not ready", clipboard_kinds(), [])
        one = saved(t, 90)
        same("the first", (one.name, one.read_bytes()[:3]), ("shot.gif", b"GIF"))
        true("the second still runs", bar(t.app))
        stop(t)
        two = saved(t)
    same("the second", (two.suffix, about(two)["size"]), (".mp4", (320, 160)))


# Other ways to start and stop

@check("the shortcut for GIF", "A separate GIF shortcut always records GIF, whatever the setting", settings=PLAIN | {"ToolHotkeys": {"_recordGif": [5, 0x47]}})
def _(t):
    keys("alt+shift+g")
    wait("the screen to choose an area", t.app.overlay)
    time.sleep(0.4)
    drag(*AREA)
    wait("the bar", lambda: bar(t.app), 10)
    time.sleep(1)
    keys("alt+shift+g")
    same("the ending", saved(t).name, "shot.gif")
    same("the setting", t.app.settings()["RecordingFormat"], 1)


@check("Record in the capture bar", "Record button in the capture bar starts, or stops a running recording", settings=PLAIN)
def _(t):
    def press_record():
        t.app.capture()
        if not t.app.find("Record"):
            t.app.press("More tools")
        t.app.press("Record")

    press_record()
    wait("the formats", lambda: t.app.find("WebM"))
    drag(*AREA)
    wait("the bar", lambda: bar(t.app), 10)
    time.sleep(1)
    press_record()
    wait("the bar is gone", lambda: not bar(t.app), 5)
    is_from(first(saved(t)), 400, 300)


@check("the quick toolbar and the menu of the icon", "Record in the quick toolbar and tray menu does the same", "Tray menu has \"Stop recording\" while recording", "Tray menu has \"Pause\" or \"Resume\" while recording", settings=PLAIN)
def _(t):
    t.app.run("toolbar")
    t.app.press("Record", window="Capture")
    wait("the screen to choose an area", t.app.overlay)
    time.sleep(0.4)
    drag(*AREA)
    wait("the bar", lambda: bar(t.app), 10)
    names = [row.name.split("\t")[0] for row in t.app.open_tray()]
    same("the first rows", names[:2], ["Stop recording", "Pause"])
    t.app.choose("Pause")
    t.app.part("Resume", window="OddSnap")
    t.app.tray("Resume")
    t.app.part("Pause", window="OddSnap")
    t.app.tray("Stop recording")
    saved(t)
    t.app.tray("Record")
    wait("the screen to choose an area", t.app.overlay)
    time.sleep(0.4)
    drag(*AREA)
    wait("the bar", lambda: bar(t.app), 10)
    time.sleep(0.8)
    t.app.run("toolbar")
    t.app.press("Record", window="Capture")
    saved(t)
    same("the menu when nothing runs", [row.name for row in t.app.open_tray() if "Stop" in row.name or "Pause" in row.name], [])


@check("the icon by the clock while recording", "Tray icon gets a red dot while recording", "Left click on the tray icon stops a running recording", settings=PLAIN)
def _(t):
    def red():
        # The taskbar is darker while something is recorded, and the dot with it.
        seen = pixels(screen(t.app.tray_place()))
        return int(((seen[..., 0] > seen[..., 1] + 60) & (seen[..., 0] > seen[..., 2] + 60)).sum())

    same("red before", red(), 0)
    record(t)
    move(600, 700)
    true("red now", wait("a red dot", red, 4) > 6)
    t.app.tray_click()
    wait("the bar is gone", lambda: not bar(t.app), 5)
    saved(t)
    move(600, 700)
    wait("no red dot", lambda: red() == 0, 4)
    same("a capture screen", t.app.overlay(), None)


@check("only one choice at a time", "Only one capture or recording choice at a time", settings=PLAIN)
def _(t):
    chooser(t)
    keys("alt+shift+s")
    keys("alt+shift+t")
    time.sleep(0.6)
    w, h = monitor()
    same("capture screens", len([one for one in t.app.windows("OddSnap") if one.size[0] >= w and one.size[1] >= h]), 1)
    true("it is still for a recording", t.app.find("WebM"))
    keys("esc")
    t.app.no_overlay()
    nothing_was_made(t)


@check("quitting saves what is recorded", "Closing OddSnap finishes and saves a running recording first", settings=PLAIN)
def _(t):
    record(t)
    time.sleep(2)
    t.app.tray("Quit")
    t.app.wait_end(40)
    same("files", videos(), ["shot.mp4"])
    file = CAPTURES / "Videos" / "shot.mp4"
    true(f"{about(file)['length']} seconds", about(file)["length"] > 1.8)
    is_from(pictures(file)[-1], 400, 300)
    true("it is in history", [row for row in t.app.history() if row["file_path"].lower() == str(file).lower()])


@check("the computer stays awake", "Computer stays awake during a video", "Computer stays awake during a GIF", settings=PLAIN)
def _(t):
    def keeps():
        found = tell("powercfg", "/requests").decode(errors="replace")
        return "oddsnap.exe" in found.lower()

    same("before", keeps(), False)
    for how in ("record", "gif"):
        record(t, how=how)
        true(f"during {how}", keeps())
        stop(t)
        saved(t)
        wait(f"not after {how}", lambda: not keeps(), 4)


@check("a program that is killed loses little", "MP4 is written in pieces, so a crash loses only seconds", settings=PLAIN)
def _(t):
    with Clock(t):
        record(t, CLOCK)
        time.sleep(8)
        ended = time.time()
        t.app.stop()
        time.sleep(2)
        same("files", videos(), ["shot.mp4"])
        shown = clocks(CAPTURES / "Videos" / "shot.mp4")
        true(f"{ended - when(shown[-1][1]):.1f} seconds are lost", ended - when(shown[-1][1]) < 5)
    true(f"{shown[-1][0]} seconds are there", shown[-1][0] > 3)


@check("FFmpeg that dies", "Then: \"The recording stopped early, for example because the disk is full. What was recorded until then is saved.\"", errors=True, settings=PLAIN)
def _(t):
    # A page that stands still makes so little that FFmpeg has written nothing yet.
    with Clock(t):
        record(t, CLOCK)
        time.sleep(12)
        kill_ffmpeg(t)
    wait("it stops by itself", lambda: not bar(t.app), 10)
    file = saved(t)
    true(f"{len(pictures(file))} pictures can be played", len(pictures(file)) > 60)
    same("the message", on_preview(t, "Recording error"), "The recording stopped early, for example because the disk is full. What was recorded until then is saved.")


def kill_ffmpeg(t):
    """At once. PowerShell needs seconds for this, and by then FFmpeg can be done."""
    class Entry(ctypes.Structure):
        _fields_ = [("size", ctypes.c_uint32), ("usage", ctypes.c_uint32), ("id", ctypes.c_uint32), ("heap", ctypes.c_size_t), ("module", ctypes.c_uint32), ("threads", ctypes.c_uint32),
                    ("parent", ctypes.c_uint32), ("priority", ctypes.c_long), ("flags", ctypes.c_uint32), ("name", ctypes.c_wchar * 260)]

    system = ctypes.WinDLL("kernel32", use_last_error=True)
    system.CreateToolhelp32Snapshot.restype = system.OpenProcess.restype = ctypes.c_void_p
    system.Process32FirstW.argtypes = system.Process32NextW.argtypes = (ctypes.c_void_p, ctypes.c_void_p)
    system.TerminateProcess.argtypes, system.CloseHandle.argtypes = (ctypes.c_void_p, ctypes.c_uint32), (ctypes.c_void_p,)

    def at_work():
        every, entry, found = system.CreateToolhelp32Snapshot(2, 0), Entry(size=ctypes.sizeof(Entry)), []
        more = system.Process32FirstW(every, ctypes.byref(entry))
        while more:
            if entry.parent == t.app.process.pid and entry.name.lower() == "ffmpeg.exe":
                found.append(entry.id)
            more = system.Process32NextW(every, ctypes.byref(entry))
        system.CloseHandle(every)
        return found

    for one in wait("FFmpeg is at work", at_work, 5):
        # 1 is the right to end it.
        handle = system.OpenProcess(1, False, one)
        if handle:
            system.TerminateProcess(handle, 1)
            system.CloseHandle(handle)


# Choosing the area

@check("the formats", "Click a format button to switch format", "Switching format counts for this recording only; the setting stays", "Mouse becomes a hand over the format buttons", settings=PLAIN)
def _(t):
    chooser(t)
    parts = [t.app.part(name) for name in ("GIF", "MP4", "WebM", "MKV")]
    true("from left to right", all(a.right <= b.left for a, b in zip(parts, parts[1:])))
    true(f"at the top: {parts[0].area}", parts[0].top < 90)
    hand = user32.LoadCursorW(None, 32649)
    move(*parts[2].middle)
    wait("a hand over it", lambda: win32gui.GetCursorInfo()[1] == hand, 2)
    move(900, 700)
    wait("no hand beside it", lambda: win32gui.GetCursorInfo()[1] != hand, 2)
    parts[2].click()
    time.sleep(0.3)
    true("it is still open", t.app.overlay())
    drag(*AREA)
    wait("the bar", lambda: bar(t.app), 10)
    time.sleep(1)
    stop(t)
    file = saved(t)
    same("the file", (file.suffix, about(file)["codec_name"]), (".webm", "vp9"))
    is_from(first(file), 400, 300)
    same("the setting", t.app.settings()["RecordingFormat"], 1)
    same("the next one", short(t).suffix, ".mp4")


@check("Tab and Shift+Tab change the format", "Tab goes to the next format, wrapping around", "Shift+Tab goes to the previous format", settings=PLAIN)
def _(t):
    chooser(t)
    keys("tab", "tab", "tab")
    drag(*AREA)
    wait("the bar", lambda: bar(t.app), 10)
    time.sleep(0.8)
    stop(t)
    same("three to the right", saved(t).suffix, ".gif")
    chooser(t)
    keys("shift+tab", "shift+tab")
    drag(*AREA)
    wait("the bar", lambda: bar(t.app), 10)
    time.sleep(0.8)
    stop(t)
    file = saved(t)
    same("two to the left", (file.suffix, about(file)["codec_name"]), (".mkv", "h264"))


@check("the formats hide while dragging", "Format bar hides while dragging", settings=PLAIN)
def _(t):
    chooser(t)
    one, last = t.app.part("GIF"), t.app.part("MKV")
    place = (one.left, one.top, last.right, last.bottom)

    drag(*AREA, release=False)
    during = pixels(screen(place))
    keys("esc")
    mouse_up()
    t.app.no_overlay()
    beneath = pixels(screen(place))
    # What is there without the bar is all of one darkness.
    share = float((during * beneath).sum() / (beneath * beneath).sum())
    true(f"only what is below: {abs(during - beneath * share).mean():.1f}", abs(during - beneath * share).mean() < 4)


@check("a window with a click, also when the hand shakes", "Click chooses the window under the mouse", "A move under 3 pixels counts as a click, not a drag", settings=PLAIN)
def _(t):
    page = Page("notes")
    try:
        page.to_front()
        place = wintypes.RECT()
        ctypes.windll.dwmapi.DwmGetWindowAttribute(wintypes.HWND(page.window), 9, ctypes.byref(place), ctypes.sizeof(place))
        for by in (0, 2):
            chooser(t)
            move(500, 500)
            time.sleep(0.5)
            move(500, 500), mouse_down(), move(500 + by, 500), mouse_up()
            wait("the bar", lambda: bar(t.app), 10)
            time.sleep(0.8)
            stop(t)
            w, h = about(saved(t))["size"]
            true(f"{w} × {h} is the window {place.right - place.left} × {place.bottom - place.top}", abs(w - place.right + place.left) <= 3 and abs(h - place.bottom + place.top) <= 3)
    finally:
        page.close()


@check("the window under the mouse is light", "Window under the mouse is outlined and the rest dimmed", settings=PLAIN)
def _(t):
    page = Page("notes")
    try:
        page.to_front()
        inside, outside = (400, 480, 800, 640), (1200, 480, 1600, 640)
        before = [pixels(screen(place)).mean() for place in (inside, outside)]
        left, _, _, _ = win32gui.GetWindowRect(page.window)
        edge = (left - 6, 480, left + 20, 500)
        plain = screen(edge)
        chooser(t)
        move(600, 660)
        time.sleep(0.6)
        after = [pixels(screen(place)).mean() for place in (inside, outside)]
        line = pixels(screen(edge))
        keys("esc")
        t.app.no_overlay()
    finally:
        page.close()
    true(f"the window stays light: {before[0]:.0f}, {after[0]:.0f}", abs(after[0] - before[0]) < 4)
    true(f"the rest gets dark: {before[1]:.0f}, {after[1]:.0f}", after[1] < before[1] * 0.85)
    # Neither as it was nor only darker.
    plain, dark = pixels(plain), after[1] / before[1]
    other = numpy.minimum(abs(line - plain), abs(line - plain * dark)).mean(axis=(0, 2))
    true(f"a line at its edge: {other.round()}", other.max() > 20)


@check("a very small area is ignored", "Areas of 10×10 pixels or smaller are ignored", settings=PLAIN)
def _(t):
    chooser(t)
    drag(500, 500, 510, 510)
    time.sleep(0.7)
    true("it is still open", t.app.overlay())
    same("the bar", bar(t.app), None)
    drag(500, 500, 540, 530)
    wait("the bar", lambda: bar(t.app), 10)
    time.sleep(0.8)
    stop(t)
    same("the size", about(saved(t))["size"], (40, 30))


@check("the whole screen", "Dragging to the last pixel takes the whole screen", settings=PLAIN | {"RecordingFps": 15})
def _(t):
    w, h = monitor()
    file = short(t, (0, 0, w - 1, h - 1))
    same("the size", about(file)["size"], (w, h))


@check("Esc at every step", "Esc cancels while choosing, adjusting or counting down", settings=PLAIN | {"AdjustRecordingArea": True, "RecordingCountdownSeconds": 10})
def _(t):
    chooser(t)
    keys("esc")
    t.app.no_overlay()
    chooser(t)
    drag(*AREA, release=False)
    keys("esc")
    mouse_up()
    t.app.no_overlay()
    chooser(t)
    drag(*AREA)
    t.app.part("Record")
    keys("esc")
    t.app.no_overlay()
    chooser(t)
    drag(*AREA)
    t.app.part("Record")
    keys("enter")
    t.app.part("Start now")
    keys("esc")
    wait("the bar is gone", lambda: not bar(t.app), 3)
    nothing_was_made(t)
    same("windows", t.app.windows(), [])


# Adjusting

def adjusted(t, *steps, size, at):
    """Chooses an area, changes it, records it and looks where that was."""
    chooser(t)
    drag(*AREA)
    t.app.part("Record")
    for step in steps:
        step()
        time.sleep(0.25)
    keys("enter")
    wait("the bar", lambda: bar(t.app), 10)
    time.sleep(0.9)
    stop(t)
    file = saved(t)
    same("the size", about(file)["size"], size)
    is_from(first(file), *at)


@check("the arrows change the area", "Arrow keys move the area 1 pixel", "Shift+arrow keys resize it 1 pixel at the bottom right", "Enter starts recording (Capture/RecordingForm.Area.cs:98", settings=ADJUST)
def _(t):
    adjusted(t, lambda: keys(*["right"] * 9, *["down"] * 5, *["left"] * 3, "up", pause=0.02), lambda: keys(*["shift+right"] * 12, *["shift+down"] * 8, *["shift+left"] * 2, *["shift+up"] * 2, pause=0.02), size=(250, 166), at=(406, 304))


@check("the mouse changes the area", "Area can be moved and resized before it starts", settings=ADJUST)
def _(t):
    adjusted(t, lambda: drag(500, 380, 530, 400), lambda: drag(670, 480, 710, 520), lambda: drag(430, 320, 420, 300), size=(290, 220), at=(420, 300))


@check("the smallest area", "Smallest side is 16 pixels, or smaller if chosen that small", settings=ADJUST)
def _(t):
    adjusted(t, lambda: drag(640, 380, 300, 380), size=(16, 160), at=(400, 300))
    chooser(t)
    drag(500, 500, 512, 540)
    t.app.part("Record")
    keys("enter")
    wait("the bar", lambda: bar(t.app), 10)
    time.sleep(0.8)
    stop(t)
    same("one that was chosen smaller", about(saved(t))["size"], (12, 40))


@check("the area stays on the screen", "Area cannot leave the screen", settings=ADJUST)
def _(t):
    adjusted(t, lambda: drag(500, 380, 3, 380), size=(240, 160), at=(0, 300))
    w = monitor()[0]
    adjusted(t, lambda: drag(500, 380, w - 4, 380), lambda: keys("right", "right"), size=(240, 160), at=(w - 240, 300))


@check("a drag outside is a new area", "Dragging outside the area starts a new one", settings=ADJUST)
def _(t):
    adjusted(t, lambda: drag(900, 600, 1100, 700), size=(200, 100), at=(900, 600))


@check("a double click starts it", "Double-click inside the area starts recording", settings=ADJUST)
def _(t):
    chooser(t)
    drag(*AREA)
    t.app.part("Record")
    click(500, 380, times=2)
    t.app.no_overlay()
    wait("the bar", lambda: bar(t.app), 10)
    time.sleep(0.8)
    stop(t)
    is_from(first(saved(t)), 400, 300)


@check("Cancel, and the bar follows the area", "Cancel button closes without recording", "Bar moves next to the area after each change", settings=ADJUST)
def _(t):
    chooser(t)
    drag(*AREA)
    before = t.app.part("Record")
    true(f"above the area: {before.area}", before.bottom < 300)
    drag(500, 380, 700, 480)
    time.sleep(0.4)
    after = t.app.part("Record")
    true(f"it moved from {before.area} to {after.area}", abs(after.left - before.left - 200) <= 2 and abs(after.top - before.top - 100) <= 2)
    t.app.press("Cancel")
    t.app.no_overlay()
    nothing_was_made(t)


# The countdown

def counting(t, area=AREA):
    chooser(t)
    drag(*area)
    return t.app.part("Start now", seconds=10)


def number(t, area):
    """The round window in the middle of the area."""
    middle = (area[0] + area[2]) // 2, (area[1] + area[3]) // 2
    return next((one for one in t.app.windows() if one.size[0] == one.size[1] and abs(one.middle[0] - middle[0]) <= 1 and abs(one.middle[1] - middle[1]) <= 1), None)


@check("Enter and Start now end the countdown", "Enter starts now", settings=COUNT)
def _(t):
    for how in ("enter", "button"):
        start = counting(t)
        keys("enter") if how == "enter" else start.click()
        began = time.time()
        t.app.part("Stop", seconds=5)
        true(f"{time.time() - began:.1f} seconds after {how}", time.time() - began < 5)
        time.sleep(0.6)
        stop(t)
        is_from(first(saved(t)), 400, 300)


@check("the number of the countdown", "Big number in the middle of the area, in a 48 to 128 pixel circle", "Clicks go through the number", settings=COUNT)
def _(t):
    for area, side in (((400, 300, 460, 360), 48), (AREA, 80), ((300, 200, 1300, 900), 128)):
        counting(t, area)
        found = true("the number", number(t, area))
        same(f"how large in {area}", found.size[0], side)
        began = time.time()
        click(*found.middle)
        heard = wait("the page hears the click", lambda: t.page.heard(began, "press"))
        same("where", (heard[0]["x"], heard[0]["y"]), found.middle)
        t.app.press("Cancel")
        wait("the number is gone", lambda: not bar(t.app) and not number(t, area))
    nothing_was_made(t)


@check("things can be got ready during the countdown", "Real screen shows during the countdown, to get things ready", settings=COUNT)
def _(t):
    with Clock(t):
        counting(t, (300, 200, 1500, 900))
        # Beside the number.
        same("the page can be seen", differs(screen((320, 220, 420, 300)), Image.fromarray(pattern((320, 220, 420, 300)).astype(numpy.uint8))), 0)
        t.app.press("Cancel")
        wait("the bar is gone", lambda: not bar(t.app))
        # The number is beside the clock.
        counting(t, (660, 380, 1700, 1000))
        seen = []
        for _ in range(4):
            time.sleep(0.4)
            seen.append(screen(CLOCK).convert("L").tobytes())
        same("different pictures of the clock", len(set(seen)), 4)


def unseen(t):
    """Starts it as people have it: what it draws beside a recording is in no picture."""
    t.app.stop()
    t.app.process = subprocess.Popen([t.app.program], env={key: value for key, value in os.environ.items() if key != "ODDSNAP_IN_PICTURES"})
    # The next check gets the other one again.
    t.app.wanted = None
    wait("the icon by the clock", t.app.tray_window, 20)
    wait("it answers", t.app.answers, 20)
    time.sleep(0.7)


@check("what OddSnap shows is in no picture", "Number is never in the recording", "Other captures do not show the darkness", settings=PLAIN | {"RecordingCountdownSeconds": 5})
def _(t):
    unseen(t)
    is_page = lambda area: is_like(screen(area), Image.fromarray(pattern(area).astype(numpy.uint8)), 0)
    counting(t)
    true("the number is there", number(t, AREA))
    true("but not in a picture", is_page((390, 290, 650, 470)))
    wait("it records", lambda: not number(t, AREA), 8)
    time.sleep(1)
    true("no line and no darkness in a picture", is_page((300, 250, 1500, 900)))
    t.app.run("capture")
    wait("the capture screen", t.app.overlay)
    time.sleep(0.5)
    drag(350, 280, 900, 700)
    same("another capture", place_of(t.picture()), (350, 280, 900, 700))
    true("it still records", bar(t.app))
    stop(t)
    file = saved(t)
    for picture in pictures(file)[::10]:
        true("only the page is in it", abs(picture[4:-4, 4:-4].astype(int) - pattern(AREA)[4:-4, 4:-4]).mean() < 6)


@check("the bar is not in a recording of the whole screen", "Bar is left out of the video", settings=PLAIN | {"RecordingFps": 15})
def _(t):
    unseen(t)
    w, h = monitor()
    record(t, (0, 0, w - 1, h - 1))
    left, top, right, bottom = bar(t.app).area
    time.sleep(1)
    plain = pixels(screen((left, top, right, bottom)))
    stop(t)
    seen = pictures(saved(t))[-1][top:bottom, left:right].astype(int)
    true(f"what is there is the page: {abs(seen - plain).mean():.1f}", abs(seen - plain).mean() < 8)


# Formats

@check("without any settings", "Countdown is 3 seconds by default", "This step can be turned off; on by default", fresh=True, settings={"RecordDesktopAudio": False})
def _(t):
    chooser(t)
    drag(*AREA)
    t.app.part("Record", seconds=8)
    t.app.press("Record")
    began = time.time()
    wide = wait("the bar", lambda: bar(t.app)).size[0]
    wait("the buttons of the recording", lambda: bar(t.app).size[0] < wide, 9, 0.05)
    true(f"{time.time() - began:.1f} seconds", 2.4 < time.time() - began < 4.2)
    time.sleep(1)
    stop(t)
    t.app.window(EDITING, 40)
    same("pictures a second", about(CAPTURES / "Videos" / "shot.mp4")["fps"], 60)
    t.app.calm()
    t.app.start(PLAIN)
    chooser(t)
    drag(*AREA)
    t.app.no_overlay(3)
    t.app.part("Stop")
    # In the first 0.26 seconds nothing is recorded.
    time.sleep(1)
    stop(t)
    saved(t)


@check("GIF without any settings", "GIF frame rate is 15 by default", fresh=True, settings={"RecordDesktopAudio": False})
def _(t):
    with Clock(t):
        chooser(t, "gif")
        drag(*CLOCK)
        t.app.part("Record", seconds=8)
        keys("enter")
        t.app.part("Start now")
        keys("enter")
        time.sleep(4)
        stop(t)
        t.app.window(EDITING, 40)
    at = moments(CAPTURES / "shot.gif")
    middle = float(numpy.median(numpy.diff(at)))
    true(f"{middle:.3f} seconds for a picture", 0.055 <= middle <= 0.08)


@check("GIF", "GIFs go to the save folder itself", "Plays at the speed it was really captured", "GIF made with FFmpeg repeats forever", "GIF frame rate is kept between 5 and 30, also if 60 is chosen", "Preview says \"Video recorded\" or \"GIF recorded\"", settings=PLAIN | {"RecordingFormat": 0, "GifFps": 60})
def _(t):
    with Clock(t):
        record(t, CLOCK)
        time.sleep(3)
        stop(t)
        file = saved(t)
    same("where", file, CAPTURES / "shot.gif")
    on_preview(t, "GIF recorded")
    data = file.read_bytes()
    where = data.find(b"NETSCAPE2.0")
    true("it repeats", where > 0)
    same("how often", data[where + 13:where + 15], b"\0\0")
    shown = clocks(file)
    late = [when(n) - at for at, n in shown]
    is_in_time(late)
    steps = numpy.diff([at for at, _ in shown])
    true(f"{len(shown)} pictures, the shortest {min(steps):.3f} s", min(steps) >= 0.029 and numpy.median(steps) < 0.06)
    t.app.start(PLAIN)
    short(t)
    on_preview(t, "Video recorded")


@check("pictures a second", "Video frame rate is kept between 5 and 60", "Video and GIF each remember their own frame rate", settings=PLAIN | {"RecordingFps": 500, "GifFps": 10})
def _(t):
    same("500", about(short(t))["fps"], 60)
    with Clock(t):
        file = short(t, CLOCK, 2.5, "gif")
    middle = float(numpy.median(numpy.diff(moments(file))))
    true(f"{middle:.3f} seconds for a picture of a GIF", 0.09 <= middle <= 0.12)
    t.app.start(PLAIN | {"RecordingFps": 2})
    same("2", about(short(t))["fps"], 5)
    t.app.start(PLAIN | {"RecordingFps": 24})
    same("24", about(short(t))["fps"], 24)


@check("a largest height", "Height limit only makes it smaller, never larger", settings=PLAIN | {"RecordingQuality": 3})
def _(t):
    w, h = about(short(t, (300, 200, 1500, 900)))["size"]
    true(f"{w} × {h}", h == 480 and abs(w - 1200 * 480 / 700) <= 2)
    same("a small one", about(short(t))["size"], (240, 160))
    t.app.start(PLAIN | {"RecordingQuality": 2})
    file = short(t, (300, 100, 1300, 1000))
    same("720", about(file)["size"][1], 720)


@check("an odd size", "Odd sizes lose one line of pixels, instead of a black line", settings=PLAIN)
def _(t):
    file = short(t, (400, 300, 721, 461))
    same("the size", about(file)["size"], (320, 160))
    picture = first(file).astype(int)
    is_from(picture, 400, 300)
    there = pattern((400, 300, 720, 460))
    for name, one, other in (("the last column", picture[8:-8, -1], there[8:-8, -1]), ("the last row", picture[-1, 8:-8], there[-1, 8:-8])):
        true(f"{name} is the page: {abs(one - other).mean():.0f}", abs(one - other).mean() < 14)


@check("the pointer", "Mouse pointer is in the recording only when that setting is on; off by default", fresh=True, settings={name: value for name, value in PLAIN.items() if name != "ShowCursor"})
def _(t):
    for has_it in (False, True):
        if has_it:
            t.app.start(PLAIN | {"ShowCursor": True})
        record(t)
        move(520, 380)
        time.sleep(1)
        stop(t)
        picture = pictures(saved(t))[-1].astype(int)
        off = abs(picture - pattern(AREA)).max(axis=-1)
        at_pointer, elsewhere = int((off[78:104, 118:138] > 60).sum()), int((off[10:60, 10:100] > 60).sum())
        true(f"{at_pointer} other pixels at the pointer", at_pointer > 30 if has_it else at_pointer == 0)
        same("and elsewhere", elsewhere, 0)


# Clicks and keys

def changes(file, by=45):
    """For each picture: when, and which pixels are not those of the first one."""
    all_of_it = pictures(file)
    plain = all_of_it[0].astype(numpy.int16)
    return [(at, abs(picture - plain).max(axis=-1) > by, picture) for at, picture in zip(moments(file), all_of_it)]


def typed(text):
    keys(*text, pause=0.02)


def box(mask):
    y, x = numpy.nonzero(mask)
    return (int(x.min()), int(y.min()), int(x.max()) + 1, int(y.max()) + 1) if len(x) else None


WIDE = (400, 300, 1300, 700)


@check("clicks are shown", "Left clicks are yellow", "Other clicks are blue", "A disc stays while the button is held and follows the mouse", settings=CLICKS)
def _(t):
    record(t, WIDE)
    move(600, 400), mouse_down()
    time.sleep(1)
    move(800, 500)
    time.sleep(1)
    mouse_up()
    time.sleep(1)
    move(1100, 450), mouse_down("right")
    time.sleep(1)
    mouse_up("right")
    keys("esc")
    time.sleep(1)
    stop(t)
    found = changes(saved(t), 28)
    beneath = found[0][2]

    def longest(x, y, color):
        """How long the middle there has this color over it."""
        want = beneath[y - 3:y + 4, x - 3:x + 4] * (1 - 110 / 255) + numpy.array(color) * 110 / 255
        times = [at for at, _, picture in found if abs(picture[y - 3:y + 4, x - 3:x + 4] - want).mean() < 22]
        return max(times) - min(times) if times else 0

    yellow, blue = (255, 200, 0), (60, 150, 255)
    true(f"yellow where it was pressed: {longest(200, 100, yellow):.2f} s", 0.7 < longest(200, 100, yellow) < 1.6)
    true(f"it came along: {longest(400, 200, yellow):.2f} s", 0.7 < longest(400, 200, yellow) < 1.6)
    true(f"blue for the right button: {longest(700, 150, blue):.2f} s", 0.7 < longest(700, 150, blue) < 1.6)
    true("no yellow there", longest(700, 150, yellow) < 0.2)
    same("what is left at the end", box(found[-1][1][:220]), None)


@check("many recordings one after another are in time", "Videos go to a \"Videos\" folder inside the save folder", settings=PLAIN)
def _(t):
    """The start is where it can stand still, so it starts often."""
    facts = []
    with Clock(t):
        for n in range(8):
            record(t, CLOCK)
            time.sleep(2)
            stop(t)
            late = [when(number) - at for at, number in clocks(saved(t))]
            still = max(late[0:20]) - min(late[0:20])
            facts.append((round(max(late) - min(late), 2), round(still, 2)))
            t.app.calm()
            time.sleep(0.3)
    print("     ", "spread in all, and at the start:", facts)
    true(f"spread in all, and at the start: {facts}", all(whole < 0.45 for whole, _ in facts))


@check("the ring of a click", "A ring grows and fades in 0.45 seconds", settings=CLICKS | {"RecordingFps": 60})
def _(t):
    record(t, WIDE)
    move(700, 450)
    time.sleep(0.5)
    mouse_down(), mouse_up()
    time.sleep(1.2)
    stop(t)
    found = [(at, box(mask[50:250, 200:400])) for at, mask, _ in changes(saved(t), 14)]
    found = [(at, right - left) for at, one in found if one for left, _, right, _ in [one]]
    true(f"it is there for {found[-1][0] - found[0][0]:.2f} seconds, with these widths: {found}", 0.2 < found[-1][0] - found[0][0] < 0.65)
    true(f"it grows from {found[0][1]} to {max(wide for _, wide in found)}", max(wide for _, wide in found) > found[0][1] + 8)


def keys_in(t, *acts, area=WIDE, between=2.2, how=None):
    """Does these one after the other, and says for each how the box of the keys looked: how long, and where."""
    record(t, area, how)
    for act in acts:
        act()
        time.sleep(between)
    # Not with the shortcut, which would be shown too.
    t.app.press("Stop", window="OddSnap")
    wait("the bar is gone", lambda: not bar(t.app), 5)
    found = changes(saved(t))
    groups, last = [], None
    for at, mask, picture in found:
        there = box(mask)
        if not there:
            continue
        if last is None or at - last > 0.4:
            groups.append([])
        groups[-1].append((at, there, picture))
        last = at
    return [SimpleNamespace(seconds=group[-1][0] - group[0][0], place=max((one[1] for one in group), key=lambda one: one[2] - one[0]), picture=group[len(group) // 2][2]) for group in groups]


@check("shortcuts are shown and typed text is not", "Keys stay 1.5 seconds", "Keys are at the bottom middle on a dark box", "\"Shortcuts only\" shows shortcuts and named keys such as Enter, Esc, arrows, F-keys",
       "Repeated keys are shown as \"×N\"", "Ctrl, Shift, Alt alone are never shown", settings=CLICKS)
def _(t):
    alone = lambda: [keys(key) for key in ("ctrl", "shift", "ctrl")]
    shown = keys_in(t, lambda: typed("secret"), alone, lambda: keys("ctrl+shift+f"), *(lambda key=key: keys(key) for key in ("enter", "esc", "left", "f6")), lambda: keys("ctrl+k"), lambda: keys("ctrl+k", "ctrl+k", "ctrl+k"))
    same("how often something was shown", len(shown), 7)
    for one in shown:
        left, top, right, bottom = one.place
        true(f"{one.place} is in the middle", abs((left + right) / 2 - 450) <= 4)
        true("at the bottom", 300 < top < bottom < 400)
        inside = one.picture[top + 3:bottom - 3, left + 6:left + 11]
        true(f"the box is dark: {inside.mean(axis=(0, 1)).round()}", inside.mean() < 70)
        true(f"{one.seconds:.2f} seconds", 1.2 < one.seconds < 2.0)
    wide = [one.place[2] - one.place[0] for one in shown]
    true(f"three keys are longer than one: {wide}", wide[0] > wide[1])
    true(f"with a number it is longer: {wide[-2:]}", wide[-1] > wide[-2] + 8)


@check("by default no clicks and no keys", "Clicks can be shown; off by default", "Keys can be shown; off by default", "\"Shortcuts only\" never shows typed text, and is the default", fresh=True,
       settings={name: value for name, value in PLAIN.items() if name not in ("ShowClicksInRecordings", "ShowKeysInRecordings", "RecordingKeys")})
def _(t):
    def act():
        record(t, WIDE)
        typed("secret")
        click(700, 450)
        keys("ctrl+shift+f")
        time.sleep(0.4)
        stop(t)
        return [box(mask) for _, mask, _ in changes(saved(t), 30) if mask.any()]

    same("what was drawn", act(), [])
    t.app.start({name: value for name, value in CLICKS.items() if name != "RecordingKeys"})
    true("a click and a key when they are on", {place[1] > 250 for place in act()} == {True, False})
    same("only typed", keys_in(t, lambda: typed("secret")), [])


@check("typed text when all keys are wanted", "\"All keys\" shows typed text too, the last 28 characters", settings=CLICKS | {"RecordingKeys": 1})
def _(t):
    shown = keys_in(t, lambda: typed("nu" * 7), lambda: typed("nu" * 14), lambda: typed("nu" * 22))
    same("how often", len(shown), 3)
    wide = [one.place[2] - one.place[0] for one in shown]
    true(f"14, 28 and 44 letters are {wide} wide", wide[0] < wide[1] * 0.7 and abs(wide[1] - wide[2]) <= 3)


@check("clicks and keys in a GIF, and large ones", "Both work in video and GIF", "Clicks and keys get larger with larger recordings, 0.8 to 2.2 times", settings=CLICKS)
def _(t):
    record(t, WIDE, "gif")
    move(600, 450), mouse_down()
    time.sleep(0.8)
    mouse_up()
    time.sleep(0.8)
    keys("f6")
    time.sleep(1)
    stop(t)
    masks = [mask for _, mask, _ in changes(saved(t), 60)]
    clicked, pressed = max(mask[130:170, 180:220].sum() for mask in masks), max(mask[330:380, 420:480].sum() for mask in masks)
    true(f"the click is in the GIF: {clicked} pixels", clicked > 150)
    true(f"the key is in the GIF: {pressed} pixels", pressed > 800)
    small, large = keys_in(t, lambda: keys("f6"))[0].place, keys_in(t, lambda: keys("f6"), area=(100, 40, 1800, 1030))[0].place
    grown = (large[3] - large[1]) / (small[3] - small[1])
    true(f"the box is {grown:.2f} times as high", 1.2 < grown < 1.55)


# Cutting by itself

@check("the ends are cut by themselves", "Automatic cut of start and end; off by default", fresh=True, settings={name: value for name, value in PLAIN.items() if name != "TrimRecordings"})
def _(t):
    with Clock(t):
        record(t, CLOCK)
        time.sleep(2.5)
        ended = time.time()
        stop(t)
        shown = clocks(saved(t))
        true(f"nothing is cut: {ended - when(shown[-1][1]):.2f}", ended - when(shown[-1][1]) < 0.5)
        t.app.start(PLAIN | {"TrimRecordings": True, "TrimRecordingStartSeconds": 2, "TrimRecordingEndSeconds": 1})
        t.page.to_front()
        began = record(t, CLOCK) - 0.5
        time.sleep(4.5)
        ended = time.time()
        stop(t)
        shown = clocks(saved(t))
    start, end = when(shown[0][1]) - began, ended - when(shown[-1][1])
    true(f"2 seconds of the start are gone: {start:.2f}", 1.5 < start < 3.1)
    true(f"1 second of the end is gone: {end:.2f}", 0.6 < end < 1.6)


@check("one that is too short is not cut", "Automatic cut is skipped if less than 0.5 seconds would be left", settings=PLAIN | {"TrimRecordings": True, "TrimRecordingStartSeconds": 2, "TrimRecordingEndSeconds": 1})
def _(t):
    with Clock(t):
        began = record(t, CLOCK)
        time.sleep(1.5)
        ended = time.time()
        stop(t)
        shown = clocks(saved(t))
    true("the start is there", when(shown[0][1]) < began)
    true("the end is there", ended - when(shown[-1][1]) < 0.5)


# Without FFmpeg

def without_ffmpeg(t):
    path = ";".join(folder for folder in os.environ["PATH"].split(";") if folder and not (Path(folder) / "ffmpeg.exe").exists())
    t.app.stop()
    t.app.process = subprocess.Popen([t.app.program], env=os.environ | {"ODDSNAP_IN_PICTURES": "1", "PATH": path})
    t.app.wanted = None
    wait("the icon by the clock", t.app.tray_window, 20)
    wait("it answers", t.app.answers, 20)
    time.sleep(0.7)


@check("without FFmpeg", "Without FFmpeg, MP4, WebM and MKV do not start", "Without FFmpeg, GIF recording still works", "Without FFmpeg, the format buttons cannot switch format", "Built-in GIF maker is used without FFmpeg",
       "Built-in GIF maker on Windows", settings=PLAIN)
def _(t):
    without_ffmpeg(t)
    keys("alt+shift+r")
    t.app.message("Video recording needs FFmpeg")
    t.app.part("Install FFmpeg", window="OddSnap")
    same("the screen to choose", t.app.overlay(), None)
    with Clock(t):
        chooser(t, "gif")
        same("other formats", t.app.find("MP4", "WebM", "MKV"), None)
        keys("tab")
        drag(*CLOCK)
        wait("the bar", lambda: bar(t.app), 10)
        time.sleep(2.5)
        stop(t)
        file = saved(t)
    same("the file", file.name, "shot.gif")
    shown = clocks(file)
    late = [when(n) - at for at, n in shown]
    true(f"{len(shown)} pictures at the right time", len(shown) > 10 and max(late) - min(late) < 0.4)


# The window for editing

def show_buttons(t):
    """Edit and Make smaller on previews. It reads the file again when the next recording starts."""
    now = t.app.settings()
    wanted = {"ShowEdit": True, "EditSlot": 9, "Extra": {"Smaller": 5}}
    if (now.get("ToastButtons") or {}) | wanted != now.get("ToastButtons"):
        now["ToastButtons"] = (now.get("ToastButtons") or {}) | wanted
        (DATA / "settings.json").write_text(json.dumps(now), encoding="utf-8")


def edited(t, clip=None, press="Edit"):
    """Opens the window with this film: a recording is made, and its file gets it. Returns the file."""
    show_buttons(t)
    record(t)
    stop(t)
    file = saved(t)
    if clip:
        shutil.copyfile(clip, file)
    t.app.press(press, window="OddSnap")
    if press == "Edit":
        t.app.window(EDITING, 15)
        t.app.part("Play", window=EDITING)
        time.sleep(0.5)
    return file


def status(t):
    """Such as "0:04.0 of 0:06.0 · 28 KB", or what it says instead."""
    return next((part.name for part in t.app.parts(EDITING) if part.kind == "text"), "")


def length(t):
    """In seconds, as the window says it. None when it says something else."""
    found = re.match(r"(?:(\d+):)?(\d+):(\d+(?:\.\d)?) of ", status(t))
    return found and int(found[1] or 0) * 3600 + int(found[2]) * 60 + float(found[3])


def is_long(t, seconds, by=0.11):
    end = time.time() + 5
    while (now := length(t)) is None or abs(now - seconds) > by:
        if time.time() > end:
            raise Fail(f"it says {status(t)!r}, not {seconds} seconds")
        time.sleep(0.1)


def on_line(t, second, seconds):
    """Where a moment is on the timeline."""
    line = t.app.part("Timeline", window=EDITING)
    return round(line.left + 14 + (line.right - line.left - 28) * second / seconds), line.top + 22


def is_on(t, name):
    return not t.app.part(name, window=EDITING).has("disabled")


def save(t, how="ctrl+s", seconds=90):
    keys(how)
    t.app.no_window(EDITING, seconds)
    return t.app.message("Recording saved")


SIX = lambda: made("six.mp4", 6)


@check("a saved recording opens once", "Recordings open in the recording editor, only with FFmpeg", "Opens for saved recordings too", "Opening the same recording twice shows the open window", "Window is 1000×700", "Times are shown as m:ss.t, or with hours past 1 hour", "Save is only on when something changed or the file is over the limit", settings=PLAIN)
def _(t):
    file = edited(t, SIX())
    window = t.app.window(EDITING)
    same("the inside", win32gui.GetClientRect(window.handle)[2:], (1000, 700))
    true(f"{status(t)!r}", status(t).startswith("0:06.0 of 0:06.0 · "))
    same("Save", (is_on(t, "Save"), is_on(t, "Save as new"), is_on(t, "Undo"), is_on(t, "Remove part")), (False, False, False, False))
    before = sum_of(file)
    t.page.to_front()
    # The preview went away with its button Edit, and "open" on the command line is only for pictures.
    t.app.run("history")
    t.app.press("History category", window="Settings", kind="combo box", seconds=15)
    t.app.press("Video and GIF history", kind="list item")
    is_it = lambda part: part.is_shown and part.name.startswith("video history item, ") and part.name.endswith(f", {file.name}")
    wait("the card of the recording", lambda: next((part for part in t.app.parts("Settings") if is_it(part)), None), 10).click()
    wait("it is in front again", lambda: front() == window.handle)
    same("windows", len(t.app.windows(EDITING)), 1)
    keys("end", "shift+left", "o")
    is_long(t, 5)
    true("Save is on now", is_on(t, "Save"))
    keys("ctrl+z")
    is_long(t, 6)
    same("Save when it is undone", is_on(t, "Save"), False)
    keys("ctrl+s")
    time.sleep(0.5)
    true("Ctrl+S does nothing then", t.app.windows(EDITING))
    keys("esc")
    t.app.no_window(EDITING)
    same("the file", sum_of(file), before)
    t.app.calm()
    hour = made("hour.mp4", 3725, (64, 32), 1, codec=("-c:v", "libx264", "-preset", "ultrafast", "-g", "60"))
    edited(t, hour)
    true(f"with hours: {status(t)!r}", status(t).startswith("1:02:05 of 1:02:05 · "))


@check("the end is cut", "End goes to the kept end", "Shift+Left and Shift+Right step 1 second", "O sets the end here", "Save replaces the original; Ctrl+S", "Cutting only the end copies the video with no quality loss",
       "Saved: \"Recording saved\" with name and size, and added to History", settings=PLAIN)
def _(t):
    clip = SIX()
    file = edited(t, clip)
    keys("end", "shift+left", "o")
    is_long(t, 5)
    keys("home", "end", "shift+left", "o")
    is_long(t, 4)
    text = save(t)
    true(f"the message {text!r}", re.fullmatch(r"shot\.mp4 · [\d.]+ [KM]B", text))
    same("files", videos(), ["shot.mp4"])
    true(f"{about(file)['length']} seconds", abs(about(file)["length"] - 4) < 0.12)
    of_each = lambda one: tell("ffmpeg", "-v", "error", "-i", one, "-map", "0:v", "-f", "framemd5", "-").decode().splitlines()
    sums = lambda one: [line.split(",")[-1].strip() for line in of_each(one) if not line.startswith("#")]
    new, old = sums(file), sums(clip)
    true(f"{len(new)} pictures, all as they were", 115 <= len(new) <= 125 and set(new) <= set(old))
    row = wait("history has its new size", lambda: [row for row in t.app.history() if row["file_path"].lower() == str(file).lower() and row["file_size_bytes"] == file.stat().st_size])
    same("rows", len(row), 1)


@check("the start is cut, as a new file", "Home goes to the kept start", "I sets the start here", "\"Save as new\" makes \"name-edited\"; Ctrl+Shift+S", settings=PLAIN)
def _(t):
    file = edited(t, SIX())
    before = sum_of(file)
    keys("home", "shift+right", "shift+right", "i")
    is_long(t, 4)
    keys("end", "home", "shift+right", "i")
    is_long(t, 3)
    save(t, "ctrl+shift+s")
    same("files", videos(), ["shot-edited.mp4", "shot.mp4"])
    same("the first", sum_of(file), before)
    new = file.with_name("shot-edited.mp4")
    shown = clocks(new)
    true(f"it goes from {shown[0][1]} to {shown[-1][1]}", abs(shown[0][1] - 300) <= 7 and shown[-1][1] >= 590)
    true("the time in it is right", all(abs(n / 100 - 3 - at) < 0.12 for at, n in shown))
    wait("both are in history", lambda: len([row for row in t.app.history() if Path(row["file_path"]).name in videos() and "Videos" in row["file_path"]]) == 2)


@check("a part in the middle is removed", "Split with the button or S", "Click a part to select it", "Remove a part with the button, Del or Backspace", "Removing a removed part puts it back", "Removed parts are dark with stripes", "Selected part has a white frame", settings=PLAIN)
def _(t):
    file = edited(t, SIX())
    keys("home", "shift+right", "shift+right", "s", "shift+right", "shift+right")
    t.app.press("Split", window=EDITING)
    x, y = on_line(t, 3, 6)
    left, right = on_line(t, 2, 6)[0], on_line(t, 4, 6)[0]
    plain = pixels(screen((left + 12, y - 12, x - 12, y + 12)))
    click(x, y)
    time.sleep(0.4)
    line = pixels(screen((left - 2, y - 22 - 3, right + 2, y + 24)))
    white = (line.min(axis=-1) > 235)
    true("a white line along its top or bottom", max(white[:8].mean(axis=1).max(), white[-8:].mean(axis=1).max()) > 0.8)
    for key in ("delete", "back"):
        keys(key)
        is_long(t, 4)
        t.app.part("Put part back", window=EDITING)
        keys(key)
        is_long(t, 6)
    t.app.press("Remove part", window=EDITING)
    is_long(t, 4)
    move(x, y - 200)
    time.sleep(0.3)
    dark = pixels(screen((left + 12, y - 12, x - 12, y + 12)))
    # The film is black and white blocks.
    true(f"it is dark: {plain.mean():.0f}, {dark.mean():.0f}", dark.mean() < plain.mean() * 0.75)
    save(t, "ctrl+shift+s")
    shown = clocks(file.with_name("shot-edited.mp4"))
    said = [n for _, n in shown]
    true("nothing of the part is there", not [n for n in said if 206 < n < 394])
    true(f"the rest is: {said[0]} to {said[-1]}", said[0] < 8 and said[-1] > 590 and max(n for n in said if n < 300) > 190 and min(n for n in said if n > 300) < 410)
    true(f"{shown[-1][0]:.2f} seconds", abs(shown[-1][0] - 4) < 0.15)


@check("something is always left", "Something must always be left", settings=PLAIN)
def _(t):
    edited(t, SIX())
    keys("delete")
    is_long(t, 6)
    keys("home", "shift+right", "shift+right", "s", "delete")
    is_long(t, 2)
    click(*on_line(t, 1, 6))
    same("Remove part", is_on(t, "Remove part"), False)
    keys("delete")
    is_long(t, 2)


@check("handles and splits are dragged", "Drag the start handle to cut the start", "Drag the end handle to cut the end", "Only touching a handle changes nothing", "One drag is one undo step", "Splits can be dragged", "Splits stay between their neighbours",
       "Shortest part is 0.1 seconds", "Drag anywhere else on the timeline to move the position", settings=PLAIN)
def _(t):
    edited(t, SIX())
    x0, y = on_line(t, 0, 6)
    at = lambda second: on_line(t, second, 6)[0]
    click(x0 - 7, y)
    is_long(t, 6)
    same("Undo after a touch", is_on(t, "Undo"), False)
    drag(x0 - 7, y, at(1.5) - 7, y)
    is_long(t, 4.5)
    drag(at(6) + 7, y, at(5) + 7, y)
    is_long(t, 3.5)
    keys("ctrl+z")
    is_long(t, 4.5)
    keys("ctrl+z")
    is_long(t, 6)
    # The position, which I uses.
    drag(at(1), y, at(3), y)
    keys("i")
    is_long(t, 3)
    keys("ctrl+z")
    click(at(2), y)
    keys("s")
    drag(at(2), y, at(4), y)
    click(at(1), y)
    keys("delete")
    is_long(t, 2)
    keys("ctrl+z")
    click(at(5), y)
    keys("s")
    drag(at(4), y, at(5.8), y)
    click(at(5.5), y)
    keys("delete")
    # From about 5 on only: the part between is as short as it can be.
    is_long(t, 5)
    keys("ctrl+z")
    click(at(2), y)
    keys("delete")
    is_long(t, 1.1)


@check("speeds", "Speeds per part: 0.5, 1, 1.25, 1.5, 2, 4 and 8 times", "Choosing a speed on a removed part puts it back", settings=PLAIN)
def _(t):
    file = edited(t, SIX())
    t.app.press("Speed", window=EDITING)
    same("the menu", [row.name.split("\t")[0] for row in wait("a menu", t.app.rows)], ["0.5×", "Normal", "1.25×", "1.5×", "2×", "4×", "8×"])
    t.app.choose("0.5×")
    is_long(t, 12)
    for name, seconds in (("1.25×", 4.8), ("1.5×", 4), ("4×", 1.5), ("8×", 0.75), ("Normal", 6)):
        t.app.press("Speed", window=EDITING)
        t.app.choose(name)
        is_long(t, seconds)
    keys("home", "shift+right", "shift+right", "s", "delete")
    is_long(t, 2)
    t.app.press("Speed", window=EDITING)
    t.app.choose("2×")
    is_long(t, 4)
    save(t, "ctrl+shift+s")
    shown = clocks(file.with_name("shot-edited.mp4"))
    true(f"{shown[-1][0]:.2f} seconds", abs(shown[-1][0] - 4) < 0.15)
    true("the start at its own speed", all(abs(n / 100 - at) < 0.12 for at, n in shown if at < 1.9))
    true("the rest twice as fast", all(abs(n / 100 - 2 - (at - 2) * 2) < 0.2 for at, n in shown if at > 2.1))


@check("undo and redo", "Undo with Ctrl+Z", "Redo with Ctrl+Y", "Redo also with Ctrl+Shift+Z", settings=PLAIN)
def _(t):
    edited(t, SIX())
    keys("end", "shift+left", "o", "shift+left", "o")
    is_long(t, 4)
    keys("ctrl+z")
    is_long(t, 5)
    keys("ctrl+z")
    is_long(t, 6)
    keys("ctrl+z")
    is_long(t, 6)
    keys("ctrl+y")
    is_long(t, 5)
    keys("ctrl+shift+z")
    is_long(t, 4)
    t.app.press("Undo", window=EDITING)
    is_long(t, 5)
    t.app.press("Redo", window=EDITING)
    is_long(t, 4)
    keys("ctrl+z", "end", "shift+left", "shift+left", "o")
    is_long(t, 3)
    same("Redo after another change", is_on(t, "Redo"), False)


@check("steps of one picture", "Left and Right step one timeline picture, 1/12 second or more in long recordings", settings=PLAIN)
def _(t):
    edited(t, SIX())
    keys("home", *["right"] * 14, *["left"] * 2, "i", pause=0.05)
    is_long(t, 5)
    t.app.calm()
    edited(t, made("long.mp4", 300, (64, 32), 10, codec=("-c:v", "libx264", "-preset", "ultrafast", "-g", "60")))
    # Not more than 600 pictures: one is half a second.
    keys("home", *["right"] * 8, "i", pause=0.05)
    is_long(t, 296)


@check("playing", "Play and stop with the button or Space", "Playing from the end starts again at the start", settings=PLAIN)
def _(t):
    edited(t, SIX())
    keys("home", "space")
    t.app.part("Pause", window=EDITING)
    time.sleep(1)
    keys("space")
    t.app.part("Play", window=EDITING)
    keys("i")
    wait("it went on", lambda: length(t) and 0.5 < length(t) < 5.3)
    now = length(t)
    time.sleep(1)
    same("it stands still", length(t), now)
    keys("ctrl+z", "end")
    t.app.press("Play", window=EDITING)
    t.app.press("Pause", window=EDITING)
    t.app.part("Play", window=EDITING)
    keys("i")
    wait("it began at the start", lambda: length(t) and 2.5 < length(t) < 6)
    keys("ctrl+z", "home", "space")
    time.sleep(3)
    t.app.part("Play", window=EDITING, seconds=12)


@check("playing skips what is removed, at its speed", "Playing skips removed parts and uses the chosen speeds", settings=PLAIN)
def _(t):
    edited(t, made("twenty.mp4", 20))
    keys("home", "shift+right", "s", *["shift+right"] * 17, "s", pause=0.05)
    click(*on_line(t, 10, 20))
    keys("delete")
    is_long(t, 3)
    click(*on_line(t, 19, 20))
    t.app.press("Speed", window=EDITING)
    t.app.choose("0.5×")
    is_long(t, 5)
    # Speed has the keyboard now, so Space would open its menu again.
    keys("home")
    began = time.time()
    t.app.press("Play", window=EDITING)
    t.app.part("Pause", window=EDITING)
    t.app.part("Play", window=EDITING, seconds=25)
    true(f"{time.time() - began:.1f} seconds", 4.3 < time.time() - began < 11)


@check("a largest size", "Size menu: \"Any size\" or \"Up to N MB\"", "Size menu starts at the limit from settings", "Video is not made smaller than 240 pixels on the shorter side", settings=PLAIN | {"MaxRecordingMegabytes": 25})
def _(t):
    clip = made("noise.mp4", 6, (640, 360), noise=True)
    true(f"a file of {clip.stat().st_size}", clip.stat().st_size > 1_500_000)
    file = edited(t, clip)
    t.app.press("Up to 25 MB", window=EDITING)
    names = [row.name.split("\t")[0] for row in wait("a menu", t.app.rows)]
    same("the menu", names, ["Any size", *(f"Up to {n} MB" for n in (1, 5, 10, 25, 50, 100, 500))])
    t.app.choose("Any size")
    same("Save", is_on(t, "Save"), False)
    t.app.press("Any size", window=EDITING)
    t.app.choose("Up to 1 MB")
    true("Save is on because it is too large", is_on(t, "Save"))
    save(t, seconds=180)
    found = about(file)
    true(f"{file.stat().st_size} bytes", file.stat().st_size <= 1_000_000)
    true(f"{found['length']} seconds of {found['size']}", abs(found["length"] - 6) < 0.2 and min(found["size"]) >= 240)


@check("Esc while it saves", "Saving shows percent", "Closing while saving stops it and keeps the original", settings=PLAIN)
def _(t):
    file = edited(t, made("large noise.mp4", 12, (1280, 720), noise=True, codec=("-c:v", "libx264", "-preset", "ultrafast", "-crf", "34")))
    before = sum_of(file)
    t.app.press("Speed", window=EDITING)
    t.app.choose("0.5×")
    is_long(t, 24)
    keys("ctrl+s")
    wait("how far it is", lambda: re.fullmatch(r"Saving, \d+%", status(t)), 60)
    same("Save again", is_on(t, "Save"), False)
    keys("esc")
    t.app.no_window(EDITING)
    time.sleep(3)
    same("the file", sum_of(file), before)
    same("files", videos(), ["shot.mp4"])
    same("a message", [one for one in t.app.messages() if "saved" in one[0]], [])


@check("Delete", "Delete moves the recording to the Recycle Bin", "Deleting also removes it from History", settings=PLAIN)
def _(t):
    class Bin(ctypes.Structure):
        _fields_ = [("size", wintypes.DWORD), ("bytes", ctypes.c_int64), ("count", ctypes.c_int64)]

    def in_bin():
        found = Bin(size=ctypes.sizeof(Bin))
        shell32.SHQueryRecycleBinW("C:\\", ctypes.byref(found))
        return found.count

    file = edited(t, SIX())
    is_it = lambda: [row for row in t.app.history() if row["file_path"].lower() == str(file).lower()]
    wait("history has it", is_it)
    before = in_bin()
    t.app.press("Delete", window=EDITING)
    t.app.no_window(EDITING)
    same("the message", t.app.message("Deleted"), "shot.mp4")
    same("the file is there", file.exists(), False)
    same("one more in the bin", in_bin(), before + 1)
    wait("history lost it", lambda: not is_it())


@check("Delete while another program has it", "Deleting waits 5 seconds for a file in use, then says", errors=True, settings=PLAIN)
def _(t):
    file = edited(t, SIX())
    held = win32file.CreateFile(str(file), win32con.GENERIC_READ, win32con.FILE_SHARE_READ | win32con.FILE_SHARE_WRITE, None, win32con.OPEN_EXISTING, 0, None)
    try:
        t.app.press("Delete", window=EDITING)
        began = time.time()
        text = t.app.message("Delete failed", 15)
        true(f"after {time.time() - began:.1f} seconds", 4 < time.time() - began < 9)
        true(f"{text!r}", "Another app is still using this recording." in text)
        true("it is still there", file.exists())
    finally:
        held.Close()


@check("a file that is no recording", "Unreadable file: \"OddSnap could not open this recording.\"", errors=True, settings=PLAIN)
def _(t):
    show_buttons(t)
    record(t)
    stop(t)
    saved(t).write_bytes(b"this is no film" * 100)
    t.app.press("Edit", window="OddSnap")
    true("what it says", "OddSnap could not open this recording." in t.app.message("Edit failed"))
    same("windows", t.app.windows(EDITING), [])


@check("editing without FFmpeg", "No FFmpeg: \"Editing recordings needs FFmpeg\" with an Install button", settings=PLAIN)
def _(t):
    without_ffmpeg(t)
    show_buttons(t)
    record(t, how="gif")
    stop(t)
    saved(t)
    t.app.press("Edit", window="OddSnap")
    t.app.message("Editing recordings needs FFmpeg")
    t.app.part("Install FFmpeg", window="OddSnap")
    same("windows", t.app.windows(EDITING), [])


@check("the sound of a film", "Voices keep their pitch at other speeds", settings=PLAIN)
def _(t):
    file = edited(t, made("tone.mp4", 6, sound=True))
    true("Captions is on", is_on(t, "Captions"))
    t.app.press("Speed", window=EDITING)
    t.app.choose("2×")
    is_long(t, 3)
    save(t)
    true(f"{about(file)['length']} seconds", abs(about(file)["length"] - 3) < 0.15)
    raw = numpy.frombuffer(tell("ffmpeg", "-v", "error", "-i", file, "-ac", "1", "-ar", "48000", "-f", "s16le", "-"), numpy.int16).astype(float)
    true(f"{len(raw) / 48000:.2f} seconds of sound", abs(len(raw) / 48000 - 3) < 0.2)
    part = raw[48000:96000]
    tone = int(abs(numpy.fft.rfft(part * numpy.hanning(48000))).argmax())
    true(f"the tone is {tone} Hz, not 2000", 960 < tone < 1040)


@check("captions ask for the model first", "Button \"Download, N MB\" before the first use", "Fast model, 60 MB", settings=PLAIN)
def _(t):
    edited(t, made("tone.mp4", 6, sound=True))
    t.app.press("Captions", window=EDITING)
    t.app.part("Download, 60 MB", window=EDITING)
    keys("esc")
    t.app.no_window(EDITING)
    same("a download", [file for file in DATA.rglob("*.bin")], [])


@check("the accurate model", "Accurate model, 190 MB", settings=PLAIN | {"CaptionModel": 1})
def _(t):
    edited(t, made("tone.mp4", 6, sound=True))
    t.app.press("Captions", window=EDITING)
    t.app.part("Download, 190 MB", window=EDITING)


@check("Make smaller", "\"Make smaller\" saves a smaller copy of a saved recording or picture", "\"Make smaller\" shows the size now and offers sizes below it", "\"Make smaller\" takes an own number of MB", "\"Make smaller\" starts at the largest fitting size up to 10 MB",
       "The smaller copy is named \"name-small\"", settings=PLAIN)
def _(t):
    clip = made("noise.mp4", 6, (640, 360), noise=True)
    size = clip.stat().st_size
    file = edited(t, clip, "Make smaller")
    window = "Make smaller"
    t.app.window(window)
    megabytes = f"{size / 1e6:.1f}".removesuffix(".0")
    wait(f"it says {megabytes} MB", lambda: f"It is {megabytes} MB now." in t.app.text(window))
    fits = [n for n in (1, 5, 10, 25, 50, 100, 500) if n * 1_000_000 < size]
    offered = [int(part.name.split()[0]) for part in t.app.parts(window) if part.kind == "button" and re.fullmatch(r"\d+ MB", part.name)]
    same("the sizes", offered, fits)
    field = t.app.part("Megabytes", window=window, kind="edit")
    same("the first one", field.value, str(max(n for n in fits if n <= 10)))
    field.click()
    keys("ctrl+a")
    write("0.9")
    before = sum_of(file)
    t.app.press("Save as new", window=window)
    t.app.no_window(window, 180)
    same("files", videos(), ["shot-small.mp4", "shot.mp4"])
    small = file.with_name("shot-small.mp4")
    true(f"{small.stat().st_size} bytes", small.stat().st_size <= 900_000)
    true("all of it", abs(about(small)["length"] - 6) < 0.2)
    same("the first", sum_of(file), before)
    t.app.message("Recording saved")


@check("closing Make smaller", "Closing \"Make smaller\" stops it", settings=PLAIN)
def _(t):
    edited(t, made("large noise.mp4", 12, (1280, 720), noise=True, codec=("-c:v", "libx264", "-preset", "ultrafast", "-crf", "34")), "Make smaller")
    t.app.window("Make smaller")
    t.app.press("1 MB", window="Make smaller")
    t.app.press("Save as new", window="Make smaller")
    wait("it works", lambda: "Saving" in t.app.text("Make smaller"), 20)
    t.app.press("Cancel", window="Make smaller")
    t.app.no_window("Make smaller")
    time.sleep(3)
    same("files", videos(), ["shot.mp4"])


# After a new recording

def new_one(t, area=AREA, seconds=2.0):
    record(t, area)
    time.sleep(seconds)
    stop(t)
    t.app.window(EDITING, 40)
    t.app.part("Keep as is", window=EDITING)
    time.sleep(0.4)
    return CAPTURES / "Videos" / "shot.mp4"


@check("a new recording is edited first", "Editor comes before copying, uploading and History", "Rest of OddSnap keeps working while it is open", "\"Keep as is\" closes a new recording unchanged", settings=EDITOR)
def _(t):
    rows = lambda: [row["captured_at_ticks"] for row in t.app.history() if row["file_path"].lower() == str(CAPTURES / "Videos" / "shot.mp4").lower()]
    old = rows()
    file = new_one(t)
    before = sum_of(file)
    same("the clipboard", clipboard_kinds(), [])
    same("history", rows(), old)
    same("a preview", t.app.find("Toast preview image"), None)
    t.page.to_front()
    t.app.capture()
    drag(1500, 900, 1600, 960)
    same("a capture meanwhile", t.picture().size, (100, 60))
    copy()
    # The page is above it.
    user32.keybd_event(0x87, 0, 0, 0)
    user32.keybd_event(0x87, 0, 2, 0)
    user32.SetForegroundWindow(t.app.window(EDITING).handle)
    wait("the editor is in front", lambda: front() == t.app.window(EDITING).handle, 3)
    time.sleep(0.3)
    t.app.press("Keep as is", window=EDITING)
    same("what is copied", saved(t), file)
    same("the file", sum_of(file), before)
    wait("history has it", lambda: rows() != old)
    on_preview(t, "Video recorded")


@check("a new recording is cut, and that is what is copied", settings=EDITOR)
def _(t):
    file = new_one(t, seconds=3)
    keys("end", "shift+left", "o", "ctrl+s")
    now = about(saved(t))["length"]
    true(f"{now} seconds", 1.5 < now < 3.3)
    same("files", videos(), ["shot.mp4"])
    is_from(first(file), 400, 300)


@check("a new recording is deleted", "Deleting in the editor ends it: nothing is copied or uploaded", settings=EDITOR)
def _(t):
    file = new_one(t)
    t.app.press("Delete", window=EDITING)
    t.app.no_window(EDITING)
    same("the message", t.app.message("Deleted"), "shot.mp4")
    time.sleep(1)
    same("the clipboard", clipboard_kinds(), [])
    same("files", videos(), [])
    same("a preview", t.app.find("Toast preview image"), None)


@check("the editor is closed halfway", settings=EDITOR)
def _(t):
    file = new_one(t)
    before = sum_of(file)
    keys("home", "shift+right", "i")
    win32gui.PostMessage(t.app.window(EDITING).handle, win32con.WM_CLOSE, 0, 0)
    t.app.no_window(EDITING)
    same("it is kept as it was", (saved(t), sum_of(file)), (file, before))


@check("a new one over the limit gets smaller", "Unchanged recordings then get automatic captions and the size limit", "Message \"Finishing your recording\" with", "Recordings over the limit are made smaller", settings=EDITOR | {"MaxRecordingMegabytes": 1})
def _(t):
    # Read when the window is closed, so the file can be another one by then.
    file = new_one(t)
    shutil.copyfile(made("large noise.mp4", 12, (1280, 720), noise=True, codec=("-c:v", "libx264", "-preset", "ultrafast", "-crf", "34")), file)
    t.app.press("Keep as is", window=EDITING)
    same("the message", t.app.message("Finishing your recording"), "Making it smaller...")
    same("the file", saved(t, 180), file)
    true(f"{file.stat().st_size} bytes", file.stat().st_size <= 1_000_000)
    true("all of it", abs(about(file)["length"] - 12) < 0.3)


# Scrolling captures

def content(tall, wide=700):
    """The page that scrolls. The same every time."""
    dice = numpy.random.default_rng(7)
    small = dice.integers(0, 256, (tall // 6 + 1, wide // 14 + 1, 3), numpy.uint8)
    picture = small.repeat(6, axis=0).repeat(14, axis=1)[:tall, :wide]
    # Lines of text have space between them.
    picture[numpy.arange(tall) % 36 > 26] = 250
    return picture


def fixed(high, wide=700):
    """What stays at the top or the bottom."""
    picture = numpy.full((high, wide, 3), (30, 60, 110), numpy.uint8)
    picture[4:-4, 20:wide // 2] = content(max(high - 8, 0) + 900, wide)[900:900 + high - 8, 20:wide // 2]
    return picture


class Scroller:
    """The page that scrolls, over the other one. `pace`: pixels for each of the 120 parts of a turn of the wheel."""

    def __init__(self, t, **how):
        self.page = t.page
        self.how = {"tall": 3000, "wide": 700, "header": 0, "footer": 0, "pace": 1.0, "top": 0, "film": False, "bar": False} | how
        self.log = WORK / f"scroller-{time.time_ns()}.jsonl"

    def __enter__(self):
        self.process = subprocess.Popen([sys.executable, __file__, "scroller", str(self.log), json.dumps(self.how)])
        try:
            wait("the page that scrolls", self.log.exists, 20)
        except Exception:
            self.__exit__()
            raise
        time.sleep(0.5)
        return self

    def __exit__(self, *_):
        self.process.kill()
        self.process.wait()

    def turns(self):
        return [json.loads(line) for line in self.log.read_text().splitlines() if line.endswith("}")]

    def expected(self, top, last):
        """The whole page from one place to another: the header once, the footer once."""
        high = 500 - self.how["header"] - self.how["footer"]
        page = content(self.how["tall"], self.how["wide"])[top:last + high]
        return numpy.concatenate([fixed(self.how["header"], self.how["wide"]), page, fixed(self.how["footer"], self.how["wide"])])


def turn(by):
    """The wheel. 120 is one step up."""
    user32.mouse_event(0x800, 0, 0, by & 0xFFFFFFFF, 0)


def scrolling(t, area=VIEW, inside=True):
    t.app.run("scroll")
    wait("the screen to choose an area", t.app.overlay)
    time.sleep(0.4)
    drag(*area)
    wait("the bar", lambda: bar(t.app), 8)
    if inside:
        move((area[0] + area[2]) // 2, (area[1] + area[3]) // 2)
    time.sleep(0.6)


def same_page(picture, expected, columns=slice(None)):
    found = pixels(picture)
    same("the size", found.shape, expected.shape)
    wrong = (found[:, columns] != expected[:, columns]).any(axis=(1, 2))
    if wrong.any():
        # Which rows of the page they are instead: all from a little higher up means that a picture was half painted.
        def from_where(y):
            near = range(max(0, y - 500), min(len(expected), y + 500))
            return next((other - y for other in sorted(near, key=lambda other: abs(other - y)) if (expected[other, columns] == found[y, columns]).all()), None)
        rows = numpy.flatnonzero(wrong)
        raise Fail(f"{len(rows)} rows are not those of the page, from {rows[0]} to {rows[-1]}; row and how far away it is on the page: {[(int(y), from_where(int(y))) for y in rows[:60]]}")


@check("scrolling with the wheel", "Enter or Finish ends it", "The result is saved or opened in the editor like other captures", "Screen readers can read it (Capture/CaptureControlBar.cs:95", settings=PLAIN)
def _(t):
    for n, how in enumerate(("enter", "Finish")):
        with Scroller(t) as page:
            scrolling(t)
            for _ in range(5):
                turn(-120)
                time.sleep(0.3)
            keys("enter") if how == "enter" else t.app.press("Finish", window="OddSnap")
            wait("the bar is gone", lambda: not bar(t.app), 3)
            same_page(t.picture(count=n + 1, seconds=20), page.expected(0, 600))
            t.app.preview()
            true("a copied picture", wait("a copied picture", copied_picture).size == (700, 1100))


@check("holding Down until the end", "Holding Down scrolls the page at a steady pace", "The pace is 14 of 120 wheel units about 60 times a second", "The pointer moves to the middle of the area if it is elsewhere", "While Down is held, 1.2 seconds without movement means the end, and it finishes",
       "Windows and Mac: the bar has the keyboard for those keys", "Automatic by default; Manual can be set", fresh=True, settings={"RecordDesktopAudio": False})
def _(t):
    with Scroller(t, tall=3500) as page:
        scrolling(t, inside=False)
        move(200, 950)
        began = time.time()
        key_down("down")
        try:
            wait("it ends by itself", lambda: not bar(t.app), 25)
            ended = time.time()
        finally:
            key_up("down")
        same("the pointer", win32api.GetCursorPos(), (650, 450))
        turns = page.turns()
        true("Windows joins the turns when it is late, so each is some times 14", all(one["by"] % 14 == 0 and one["by"] < 0 for one in turns))
        moving = [one for one in turns if one["moved"]]
        a_second = (len(moving) - 1) / (moving[-1]["time"] - moving[0]["time"])
        true(f"{a_second:.0f} times a second", 30 < a_second < 70)
        # It turns no further than half of the area ahead of what it has seen, so the wheel stops before that.
        true(f"it waited at the end: {ended - moving[-1]['time']:.2f} s", 0.9 < ended - moving[-1]["time"] < 4)
        same_page(t.picture(seconds=20), page.expected(0, 3000))
        same("the page behind", [event for event in t.page.heard(began, "key")], [])
    # The other way is chosen, and then nothing is taken by itself.
    t.app.start(PLAIN | {"ScrollingCaptureMode": 1})
    with Scroller(t):
        scrolling(t)
        turn(-120)
        time.sleep(0.8)
        keys("enter")
        same("the height", t.picture(count=2, seconds=20).size, (700, 500))


@check("a header and a footer", "A fixed header appears once", "A fixed footer appears once, at the end", "Header and footer can be up to a third of the area each", settings=PLAIN)
def _(t):
    for n, (header, footer, step) in enumerate(((60, 40, 90), (160, 160, 60))):
        with Scroller(t, header=header, footer=footer) as page:
            scrolling(t)
            for _ in range(8):
                turn(-step)
                time.sleep(0.3)
            keys("enter")
            same_page(t.picture(count=n + 1, seconds=20), page.expected(0, step * 8))


@check("too far, and back", "Scrolling back to where it fits goes on normally", "A picture is only added when its place is clear, never guessed", settings=PLAIN)
def _(t):
    with Scroller(t) as page:
        scrolling(t)
        turn(-120)
        time.sleep(0.4)
        # Nothing of the last picture is there any more.
        turn(-900)
        time.sleep(0.6)
        keys("enter")
        same_page(t.picture(seconds=20), page.expected(0, 120))
    with Scroller(t) as page:
        scrolling(t)
        turn(-120)
        time.sleep(0.4)
        turn(-900)
        time.sleep(0.6)
        turn(780)
        time.sleep(0.4)
        for _ in range(3):
            turn(-120)
            time.sleep(0.3)
        keys("enter")
        same_page(t.picture(count=2, seconds=20), page.expected(0, 600))


@check("up is not joined", "Only downward scrolling is joined", settings=PLAIN)
def _(t):
    with Scroller(t, top=1000) as page:
        scrolling(t)
        for _ in range(4):
            turn(120)
            time.sleep(0.3)
        keys("enter")
        same_page(t.picture(seconds=20), page.expected(1000, 1000))


@check("two pictures that share a fifth", "Two pictures need to overlap by a fifth", settings=PLAIN)
def _(t):
    with Scroller(t) as page:
        scrolling(t)
        turn(-380)
        time.sleep(0.5)
        keys("enter")
        same_page(t.picture(seconds=20), page.expected(0, 380))
    with Scroller(t) as page:
        scrolling(t)
        turn(-425)
        time.sleep(0.5)
        keys("enter")
        same_page(t.picture(count=2, seconds=20), page.expected(0, 0))


@check("a film and a caret in the page", "Playing videos and blinking carets don't break it, if half the width stays steady", "Scroll bars at the side are ignored", settings=PLAIN)
def _(t):
    with Scroller(t, film=True, bar=True) as page:
        scrolling(t)
        for _ in range(9):
            turn(-100)
            time.sleep(0.3)
        keys("enter")
        same_page(t.picture(seconds=20), page.expected(0, 900), slice(20, 400))


@check("Esc after a click in the page", "Escape or Cancel throws it away", settings=PLAIN)
def _(t):
    """The page has the keyboard then."""
    with Scroller(t):
        scrolling(t)
        click(650, 450)
        time.sleep(0.3)
        turn(-120)
        time.sleep(0.5)
        keys("esc")
        wait("it ends", lambda: not bar(t.app), 5)
        time.sleep(1.5)
        same("files", t.files(), [])


@check("Esc after a recording ended beside it", "Escape or Cancel throws it away", settings=PLAIN)
def _(t):
    """A recording has Esc for its countdown. When it ends, that of a scrolling capture stays."""
    bars = lambda: [one for one in t.app.windows("OddSnap") if 30 < one.size[1] < 60 and 2 * one.size[1] < one.size[0] < 1000]
    with Scroller(t):
        record(t, (1100, 300, 1500, 700))
        same("one bar", len(bars()), 1)
        t.app.run("scroll")
        wait("the screen to choose an area", t.app.overlay)
        time.sleep(0.4)
        drag(*VIEW)
        wait("two bars", lambda: len(bars()) == 2, 8)
        # Not `stop`, which waits until there is no bar at all.
        keys("alt+shift+r")
        file = saved(t)
        wait("the bar of the recording is gone", lambda: len(bars()) == 1, 8)
        click(650, 450)
        time.sleep(0.3)
        keys("esc")
        wait("the scrolling ends", lambda: not bars(), 5)
        time.sleep(1.5)
        same("files", t.files(), [file])


@check("the longest picture", "Longest result is 50,000 px", settings=PLAIN)
def _(t):
    for again in range(3):
        try:
            return longest(t)
        except Fail as why:
            # A computer that stops for a moment loses the page, which the bar says. Then it can only be done again.
            if again == 2 or not is_lost(t.app):
                raise
            print("     ", why)
            t.app.press("Cancel", window="OddSnap")
            t.app.no_overlay(3)


def is_lost(app):
    return bar(app) and "Lost track" in app.text()


def longest(t):
    # 120 pixels for a turn of the wheel, about as in browsers. Much faster, and a computer that stops for 0.3 seconds loses the page, also in C#.
    with Scroller(t, tall=51_500, wide=300) as page:
        scrolling(t, (300, 200, 600, 700))
        key_down("down")
        try:
            wait("it ends by itself", lambda: not bar(t.app) or is_lost(t.app), 120)
            true("the page is not lost", not is_lost(t.app))
        finally:
            key_up("down")
        picture = t.picture(seconds=40)
        same("the size", picture.size, (300, 50_000))
        same_page(picture, page.expected(0, 49_500))


@check("one picture at a time by hand", "Manual takes one with \"Capture frame\" or Space", settings=PLAIN | {"ScrollingCaptureMode": 1})
def _(t):
    with Scroller(t) as page:
        scrolling(t)
        for n in range(4):
            turn(-150)
            time.sleep(0.25)
            keys("space") if n % 2 else t.app.press("Capture frame", window="OddSnap")
            # The button is above the page, and the wheel is for the page.
            move(650, 450)
            time.sleep(0.4)
        turn(-150)
        time.sleep(0.5)
        same("where the page was", [round(one["top"]) for one in page.turns()], [150, 300, 450, 600, 750])
        keys("enter")
        found = t.picture(seconds=20)
        true(f"the picture is {found.height} high, not 1100: with 950 each one shows the page as it was before the last turn", found.height == 1100)
        same_page(found, page.expected(0, 600))


@check("a scrolling capture is thrown away", "Escape or Cancel throws it away", settings=PLAIN)
def _(t):
    for how in ("esc", "Cancel"):
        with Scroller(t):
            scrolling(t)
            turn(-120)
            time.sleep(0.4)
            keys("esc") if how == "esc" else t.app.press("Cancel", window="OddSnap")
            wait("the bar is gone", lambda: not bar(t.app), 3)
            nothing_was_made(t)


@check("choosing what scrolls", "Must be larger than 20×20 px, else choose again", "A plain click takes no window", "Right click does nothing", settings=PLAIN)
def _(t):
    t.app.run("scroll")
    wait("the screen to choose an area", t.app.overlay)
    time.sleep(0.4)
    for act in (lambda: click(700, 500), lambda: click(700, 500, "right"), lambda: drag(500, 500, 520, 520)):
        act()
        time.sleep(0.6)
        true("it is still open", t.app.overlay())
        same("the bar", bar(t.app), None)
    drag(500, 500, 540, 540)
    wait("the bar", lambda: bar(t.app), 8)
    t.app.no_overlay()


@check("clicks beside what scrolls", "The monitor around the area gets dark, others stay as they are", "Clicks go through the dark parts", settings=PLAIN)
def _(t):
    scrolling(t, AREA)
    place = (1200, 700, 1400, 800)
    share = pixels(screen(place)).mean() / pattern(place).mean()
    true(f"{share:.2f} of the light beside it", share < 0.85)
    same("the area itself", differs(screen(AREA), Image.fromarray(pattern(AREA).astype(numpy.uint8))), 0)
    began = time.time()
    click(1300, 800)
    heard = wait("the page hears the click", lambda: t.page.heard(began, "press"))
    same("where", (heard[0]["x"], heard[0]["y"]), (1300, 800))


# The small bar

@check("where the small bar is", "Goes above the area, else below, right, left, then screen edges and corners", "A full-screen area gets the spot that covers least", "16 px from the area and 12 px from the screen edge", settings=PLAIN)
def _(t):
    w, h = monitor()
    middle = lambda one: ((one[0] + one[2]) / 2, (one[1] + one[3]) / 2)
    for name, area, is_there in (
        ("above", (600, 400, 1000, 600), lambda one: one[3] == 384 and abs(middle(one)[0] - 800) <= 1),
        ("below", (600, 20, 1000, 600), lambda one: one[1] == 616 and abs(middle(one)[0] - 800) <= 1),
        ("right", (400, 0, 900, h - 1), lambda one: one[0] == 916 and abs(middle(one)[1] - h / 2) <= 1),
        ("left", (1000, 0, w - 1, h - 1), lambda one: one[2] == 984 and abs(middle(one)[1] - h / 2) <= 1),
        ("the top edge", (0, 0, w - 1, h - 1), lambda one: one[1] == 12 and abs(middle(one)[0] - w / 2) <= 1),
        ("a little inside", (1700, 400, 1900, 500), lambda one: one[2] == w - 12 and one[3] == 384),
    ):
        scrolling(t, area)
        found = bar(t.app).area
        true(f"{name}: {found}", is_there(found))
        keys("esc")
        wait("the bar is gone", lambda: not bar(t.app))


@check("the small bar is dragged and pressed", "Once dragged it stays there", "Tab and arrows choose a button, with a ring around it", "Enter or Space presses the chosen button", "A button only acts when the mouse goes up on it", settings=PLAIN)
def _(t):
    has_keyboard = lambda name: t.app.part(name, window="OddSnap").has("keyboard")
    with Scroller(t):
        scrolling(t)
        left, top, right, bottom = bar(t.app).area
        drag(left + 6, (top + bottom) // 2, left + 306, (top + bottom) // 2 + 20)
        there = bar(t.app).area
        true(f"it moved to {there}", abs(there[0] - left - 300) <= 2 and abs(there[1] - top - 20) <= 2)
        there = t.app.part("Cancel", window="OddSnap").area
        move(650, 450)
        for _ in range(3):
            turn(-120)
            time.sleep(0.3)
        same("where Cancel is after other words", t.app.part("Cancel", window="OddSnap").area, there)
        cancel = t.app.part("Cancel", window="OddSnap")
        move(*cancel.middle), mouse_down(), move(650, 450), mouse_up()
        time.sleep(0.5)
        true("still there", bar(t.app))
        before = screen(cancel.area)
        keys("tab")
        true("Finish has the keyboard", has_keyboard("Finish"))
        keys("right")
        true("Cancel has the keyboard", has_keyboard("Cancel"))
        true("it looks different", differs(before, screen(cancel.area)) > 0.02)
        keys("shift+tab")
        true("Finish has it again", has_keyboard("Finish"))
        keys("tab", "space")
        wait("Space pressed Cancel", lambda: not bar(t.app), 3)
        scrolling(t)
        keys("tab", "tab", "enter")
        wait("Enter pressed Cancel", lambda: not bar(t.app), 3)
        nothing_was_made(t)


# The windows that are recorded

def clock():
    import tkinter
    root = tkinter.Tk()
    root.overrideredirect(True)
    root.attributes("-topmost", True)
    left, top, right, bottom = CLOCK
    root.geometry(f"{right - left}x{bottom - top}+{left}+{top}")
    canvas = tkinter.Canvas(root, highlightthickness=0, borderwidth=0, background="black")
    canvas.pack(fill="both", expand=True)
    all_of_them = [canvas.create_rectangle(bit % 8 * 40, bit // 8 * 80, bit % 8 * 40 + 40, bit // 8 * 80 + 80, width=0) for bit in range(16)]

    def go_on():
        for one, on in zip(all_of_them, blocks(int(time.time() * 100))):
            canvas.itemconfigure(one, fill="white" if on else "black")
        root.after(12, go_on)

    go_on()
    root.mainloop()


def colors(wanted):
    import tkinter
    root = tkinter.Tk()
    root.overrideredirect(True)
    root.attributes("-topmost", True)
    root.geometry(f"{100 * len(wanted)}x100+400+300")
    for n, (r, g, b) in enumerate(wanted):
        tkinter.Frame(root, background=f"#{r:02x}{g:02x}{b:02x}").place(x=n * 100, y=0, width=100, height=100)
    root.mainloop()


def scroller(log, how):
    """Made of plain Windows, because tkinter only tells about whole turns of the wheel."""
    from PIL import ImageWin
    how = SimpleNamespace(**how)
    page, header, footer = content(how.tall, how.wide), fixed(how.header, how.wide), fixed(how.footer, how.wide)
    high = 500 - how.header - how.footer
    at = [float(how.top)]
    dice = numpy.random.default_rng()

    def paint(window):
        top = int(at[0])
        view = page[top:top + high].copy()
        if how.film:
            for start in range(200, how.tall, 700):
                y = max(start - top, 0), min(start + 150 - top, high)
                if y[1] > y[0]:
                    view[y[0]:y[1], 420:640] = dice.integers(0, 256, (1, 220, 3), numpy.uint8)
            y = 60 + how.top - top
            if time.time() % 1 < 0.5 and 0 <= y < high - 20:
                view[y:y + 20, 10:12] = 0
        if how.bar:
            view[:, -16:] = 235
            thumb = int(at[0] / how.tall * high)
            view[thumb:thumb + high * high // how.tall, -13:-3] = 120
        whole = ImageWin.Dib(Image.fromarray(numpy.concatenate([header, view, footer])))
        device, paper = win32gui.BeginPaint(window)
        # Right after Windows showed the last one, so that it never shows a half painted one.
        ctypes.windll.dwmapi.DwmFlush()
        whole.expose(device)
        win32gui.EndPaint(window, paper)
        return 0

    def wheel_turned(window, _, w, __):
        by = ctypes.c_short(w >> 16 & 0xFFFF).value
        before = at[0]
        at[0] = min(max(before - by * how.pace, 0), how.tall - high)
        file.write(json.dumps({"by": by, "time": time.time(), "moved": before != at[0], "top": at[0]}) + "\n")
        file.flush()
        # Painted when no more turns are waiting.
        win32gui.InvalidateRect(window, None, False)
        return 0

    kind = win32gui.WNDCLASS()
    kind.lpszClassName = "Scroller"
    kind.hCursor = win32gui.LoadCursor(0, win32con.IDC_ARROW)
    kind.lpfnWndProc = {
        win32con.WM_PAINT: lambda window, *_: paint(window),
        win32con.WM_ERASEBKGND: lambda *_: 1,
        win32con.WM_MOUSEWHEEL: wheel_turned,
        win32con.WM_DESTROY: lambda *_: win32gui.PostQuitMessage(0),
    }
    win32gui.RegisterClass(kind)
    window = win32gui.CreateWindowEx(win32con.WS_EX_TOOLWINDOW, "Scroller", "Scroller", win32con.WS_POPUP, VIEW[0], VIEW[1], how.wide, 500, 0, 0, 0, None)
    win32gui.SetWindowPos(window, win32con.HWND_TOPMOST, 0, 0, 0, 0, win32con.SWP_NOMOVE | win32con.SWP_NOSIZE | win32con.SWP_SHOWWINDOW)
    if how.film:
        def again():
            while True:
                time.sleep(0.06)
                win32gui.InvalidateRect(window, None, False)
        threading.Thread(target=again, daemon=True).start()
    with open(log, "a", encoding="utf-8") as file:
        win32gui.UpdateWindow(window)
        win32gui.PumpMessages()


if __name__ == "__main__":
    user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    what, *more = sys.argv[1:]
    if what == "clock":
        clock()
    elif what == "colors":
        colors(json.loads(more[0]))
    elif what == "scroller":
        scroller(more[0], json.loads(more[1]))
