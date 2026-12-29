"""More of recordings: choosing and adjusting, the small bar, formats, GIF, clicks and keys, recordings that fail, the window that edits
them, and fitting into a size."""
from base import *

# Their tools, without their checks. They are forgotten again, so their own part still brings its checks.
BEFORE, THERE = len(CHECKS), set(sys.modules)
from part_more_capture import ACTIVE_LENS, handles_are, is_above_again  # noqa: E402
from part_more_editor import READS, says  # noqa: E402
from part_overlay import lens_is_right, point_at  # noqa: E402
from part_reading import HeldClipboard  # noqa: E402
from part_recording import (ADJUST, AREA, CLICKS, CLOCK, COUNT, EDITING, EDITOR, PLAIN, SIX, WIDE, Clock, about, bar, chooser, clocks, counting, edited, is_long, keys_in,  # noqa: E402
                            kill_ffmpeg, made, moments, new_one, on_preview, pictures, record, save, saved, short, status, stop, sum_of, tell, videos)
from part_settings import MEGABYTES, SECONDS, UP_TO, Pane, begin  # noqa: E402
del CHECKS[BEFORE:]
for _name in set(sys.modules) - THERE:
    if _name.startswith("part_"):
        del sys.modules[_name]

import shutil  # noqa: E402
import tempfile  # noqa: E402

GIF = PLAIN | {"RecordingFormat": 0, "GifFps": 15}


def film(name, frames, fps, *how):
    """A film of these pictures. Made only once."""
    file = WORK / name
    if file.exists():
        return file
    h, w = frames[0].shape[:2]
    part = file.with_name(f"making-{name}")
    codec = how or ("-c:v", "libx264", "-crf", "12", "-pix_fmt", "yuv420p")
    process = subprocess.Popen(["ffmpeg", "-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{w}x{h}", "-r", str(fps), "-i", "-", *codec, str(part)], stdin=subprocess.PIPE)
    for frame in frames:
        process.stdin.write(frame.astype(numpy.uint8).tobytes())
    process.stdin.close()
    same("ffmpeg", process.wait(), 0)
    part.rename(file)
    return file


def one_color(w, h, color):
    return numpy.full((h, w, 3), color, numpy.uint8)


def noises(w, h, count):
    dice = numpy.random.default_rng(3)
    some = [dice.integers(0, 256, (h, w, 3), numpy.uint8) for _ in range(12)]
    return [some[n % 12] for n in range(count)]


# Choosing

@check("the screen to choose an area", "Full screen picture opens to choose the area", settings=PLAIN)
def _(t):
    with Clock(t):
        chooser(t)
        w, h = monitor()
        same("the whole screen", t.app.overlay().area, (0, 0, w, h))
        # It is a picture: what moves behind it stands still.
        one = screen(CLOCK)
        time.sleep(0.6)
        true("the clock stands still", is_like(one, screen(CLOCK), 0))
        keys("esc")
        t.app.no_overlay()
        time.sleep(0.3)
        one = screen(CLOCK)
        time.sleep(0.6)
        true("it goes on without that", not is_like(one, screen(CLOCK), 0))


@check("the words and the place of the formats", "Bar sits top middle of the monitor with the mouse", "With window finding off the hint is \"Drag to select recording area\"", settings=PLAIN | READS | {"WindowDetection": 0})
def _(t):
    chooser(t)
    move(300, 800)
    time.sleep(0.2)
    buttons = sorted((t.app.part(name) for name in ("GIF", "MP4", "WebM", "MKV")), key=lambda part: part.left)
    first, last = buttons[0], buttons[-1]
    w, _ = monitor()
    # The bar has 4 pixels around the buttons, and starts 16 pixels from the top.
    same("from the top", first.top - 4, 16)
    left = w - (last.right + 4)
    seen = pixels(screen((0, 0, w, 60)))
    row = (first.top + first.bottom) // 2
    surface = seen[row, left + 5]
    true("its left end is as far from the middle as its right end", abs(seen[row - 10:row + 10, left + 3:left + 9] - surface).max() <= 3 and abs(seen[row, left - 6:left - 2] - surface).max() > 10)
    words = screen((left + 6, first.top + 2, first.left - 4, first.bottom - 2))
    keys("esc")
    t.app.no_overlay()
    same("what it says", re.sub(r"[^a-z ]", "", says(t, words).lower()).strip(), "drag to select recording area")


@check("the lens for choosing", "Magnifier follows the mouse when that setting is on")
def _(t):
    w, h = monitor()
    for on in (True, False):
        t.app.start(PLAIN | ACTIVE_LENS | {"ShowCaptureMagnifier": on})
        t.page.to_front()
        chooser(t)
        for x, y in ((700, 500), (1100, 700)):
            point_at(x, y)
            found = lens_is_right(pixels(screen()), x, y, w, h)
            true(f"cells that are right at {x}, {y}: {found}", (found == 100) == on)
        keys("esc")
        t.app.no_overlay()


@check("another window comes above it", "Area screen is put back above other windows every 100 ms", settings=PLAIN)
def _(t):
    chooser(t)
    with is_above_again(t):
        pass
    keys("esc")
    t.app.no_overlay()


@check("handles of a recording's area", "Side handles are hidden on small areas", settings=ADJUST | {"WindowDetection": 0})
def _(t):
    for area, middles in ((AREA, True), ((900, 600, 965, 665), False), ((900, 600, 966, 666), True)):
        chooser(t)
        drag(*area)
        t.app.part("Record", seconds=5)
        handles_are(area, middles)
        keys("esc")
        t.app.no_overlay()


# The small bar

def words_on_bar(t, button):
    """The bar left of its first button."""
    area, part = bar(t.app).area, t.app.part(button)
    return screen((area[0] + 6, area[1] + 5, part.left - 2, area[3] - 5))


@check("what the small bar says", "Bar says \"Get ready\" with a \"Start now\" button", "While paused the bar says \"Paused mm:ss\"", settings=COUNT | READS)
def _(t):
    counting(t)
    ready = words_on_bar(t, "Start now")
    t.app.press("Start now")
    t.app.part("Stop", seconds=6)
    began = time.time()
    time.sleep(2.4)
    t.app.press("Pause")
    ended = time.time()
    move(900, 800)
    time.sleep(0.5)
    paused = words_on_bar(t, "Resume")
    time.sleep(1.5)
    true("the clock stands still", is_like(paused, words_on_bar(t, "Resume"), 2))
    t.app.press("Discard")
    wait("the bar is gone", lambda: not bar(t.app), 5)
    text = says(t, ready)
    true(f"before: {text!r}", "get ready" in text.lower())
    text = says(t, paused)
    found = re.search(r"paused\D*(\d\d)\D(\d\d)", text.lower().replace("o", "0"))
    true(f"while paused: {text!r}", found and found[1] == "00" and abs(int(found[2]) - (ended - began)) < 1.6)


@check("how long it can count down", "Countdown choices: none, 3, 5 or 10 seconds")
def _(t):
    begin(t, {"RecordDesktopAudio": False})
    Pane(t, "Recording").choose("Countdown", "RecordingCountdownSeconds", [(label, value, n) for n, (label, value) in enumerate(UP_TO)], "3 seconds")
    for seconds in (0, 3, 5):
        t.app.start(PLAIN | {"RecordingCountdownSeconds": seconds})
        t.page.to_front()
        before = t.app.log().count("perf.recording.start")
        chooser(t)
        drag(*AREA)
        began = time.time()
        wait("it records", lambda: t.app.log().count("perf.recording.start") > before, seconds + 5, 0.05)
        took = time.time() - began
        true(f"{took:.1f} seconds with {seconds}", seconds - 0.3 <= took < seconds + 1.8)
        t.app.press("Discard")
        wait("the bar is gone", lambda: not bar(t.app), 5)


# Settings of recordings

@check("what can be chosen for recordings", "Frame rate choices are 15, 24, 30 and 60", "Largest height: original, 1080, 720 or 480; original by default", "Cut choices: nothing, 0.5, 1, 2, 3, 5 or 10 seconds; 1 by default",
       "Size limit setting: any size, 1, 5, 10, 25, 50, 100 or 500 MB; any size by default")
def _(t):
    begin(t, {"TrimRecordings": True})
    pane = Pane(t, "Recording")
    placed = lambda choices: [(label, value, n) for n, (label, value) in enumerate(choices)]
    pane.choose("Recording resolution", "RecordingQuality", placed([("Original (sharpest)", 0), ("1080p max", 1), ("720p max", 2), ("480p max", 3)]), "Original (sharpest)")
    pane.choose("Recording FPS", "RecordingFps", placed([(str(n), n) for n in (15, 24, 30, 60)]))
    pane.choose("Cut from the start", "TrimRecordingStartSeconds", placed(SECONDS), "1 second")
    pane.choose("Cut from the end", "TrimRecordingEndSeconds", placed(SECONDS), "1 second")
    pane.choose("Max recording size", "MaxRecordingMegabytes", placed(MEGABYTES), "Any size")


# Formats

def orders(t):
    """What the FFmpeg that OddSnap started was asked for."""
    ask = f"Get-CimInstance Win32_Process -Filter \"ParentProcessId={t.app.process.pid} and Name='ffmpeg.exe'\" | ForEach-Object {{ $_.CommandLine }}"
    return tell("powershell", "-NoProfile", "-Command", ask).decode(errors="replace")


@check("codecs and their quality", "MP4 and MKV use H.264, quality 15", "WebM uses VP9, quality 22", "Video is always made by the processor; there is no graphics card encoder or choice")
def _(t):
    for number, ending, codec, encoder, quality in ((1, "mp4", "h264", "libx264", 15), (3, "mkv", "h264", "libx264", 15), (2, "webm", "vp9", "libvpx-vp9", 22)):
        t.app.start(PLAIN | {"RecordingFormat": number})
        t.page.to_front()
        record(t)
        line = orders(t)
        time.sleep(0.5)
        stop(t)
        file = saved(t)
        same("the kind of file", file.suffix, f".{ending}")
        same(f"what is in the {ending}", about(file)["codec_name"], codec)
        found = re.search(r"-c:v (\S+) .*?-crf (\d+)", line)
        same(f"what makes the {ending}", found and (found[1], int(found[2])), (encoder, quality))
        if encoder == "libx264":
            inside = re.search(rb"x264 - core.*?crf=([\d.]+)", file.read_bytes(), re.S)
            same("the quality that is written in the file", inside and float(inside[1]), 15.0)


# GIF

@check("the colors of a GIF", "Colours are chosen for this recording, up to 256", "Has no sound", settings=GIF | {"RecordDesktopAudio": True})
def _(t):
    # The page has many thousands of colors, in every area others.
    area = (520, 260, 680, 380)
    file = short(t, area)
    same("the kind of file", file.suffix, ".gif")
    same("sound", about(file)["sound"], None)
    colors = {tuple(color) for picture in pictures(file)[:3] for color in picture.reshape(-1, 3).tolist()}
    true(f"{len(colors)} colors", 64 < len(colors) <= 256)
    page = pattern(area)
    # With the usual 6 x 6 x 6 colors of the web nearly everything would be 15 away.
    all_of_them = numpy.array(sorted(colors))
    away = numpy.sqrt(((page[::4, ::4].reshape(-1, 1, 3) - all_of_them[None]) ** 2).sum(axis=-1)).min(axis=1)
    off = page.reshape(-1, 3) // 51 * 51 + 25
    usual = numpy.sqrt(((page.reshape(-1, 3) - off) ** 2).sum(axis=-1))
    true(f"they fit this area: {away.mean():.1f} away, and {usual.mean():.1f} with the same ones for all", away.mean() < 0.75 * usual.mean())


GIF_FOLDERS = lambda: [one for one in Path(tempfile.gettempdir()).glob("oddsnap_gif_*") if one.is_dir()]


@check("where a GIF waits", "Pictures wait in a lossless file on disk, so long GIFs do not fill the memory", settings=GIF)
def _(t):
    before = set(GIF_FOLDERS())
    with Clock(t):
        record(t, CLOCK)
        began = time.time()
        folder = wait("a folder for it", lambda: [one for one in GIF_FOLDERS() if one not in before])[0]
        # What Windows says about a file that is still written can be old. Its end is not.
        def size():
            total = 0
            for one in folder.iterdir():
                with open(one, "rb") as file:
                    total += file.seek(0, 2)
            return total

        # It is written in large pieces, and a small clock has few of them.
        first = wait("something of it is on the disk", lambda: size() > 1000 and size(), 60)
        wait(f"it gets larger than {first}", lambda: size() > first, 60)
        line = orders(t)
        true(f"nothing is lost in it: {line[-300:]}", "-qp 0" in line and "rgb" in line)
        # There have to be enough pictures to count.
        time.sleep(max(0, began + 7 - time.time()))
        stop(t)
        file = saved(t)
    true("a GIF", file.suffix == ".gif" and len(pictures(file)) > 60)
    wait("the folder is gone", lambda: not folder.exists(), 5)


@check("what a crash left", "Temporary folders left by a crash are removed after 1 day", settings=GIF)
def _(t):
    t.app.stop()
    place = Path(tempfile.gettempdir())
    old, new, other = place / "oddsnap_gif_old-one", place / "oddsnap_gif_new-one", place / "another_gif_old-one"
    try:
        for folder, hours in ((old, 25), (new, 23), (other, 25)):
            folder.mkdir(exist_ok=True)
            (folder / "frames.mkv").write_bytes(b"1")
            for one in (folder / "frames.mkv", folder):
                # A folder cannot be opened by os.utime alone on every Windows.
                handle = win32file_open(one)
                set_time(handle, time.time() - hours * 3600)
        t.app.start(GIF)
        wait("the old one is gone", lambda: not old.exists(), 10)
        same("the others", (new.exists(), other.exists()), (True, True))
    finally:
        for folder in (old, new, other):
            shutil.rmtree(folder, ignore_errors=True)


def win32file_open(path):
    import win32file
    return win32file.CreateFile(str(path), win32con.GENERIC_WRITE, 7, None, win32con.OPEN_EXISTING, win32con.FILE_FLAG_BACKUP_SEMANTICS, None)


def set_time(handle, moment):
    import datetime
    import win32file
    moment = datetime.datetime.fromtimestamp(moment, datetime.timezone.utc)
    win32file.SetFileTime(handle, moment, moment, moment)
    handle.Close()


# Clicks and keys

@check("clicks on OddSnap", "Clicks on OddSnap itself are not shown", settings=CLICKS)
def _(t):
    # Nearly the whole screen, so that the small bar is inside of it.
    area = (4, 4, 1916, 1076)
    record(t, area)
    left, top, right, bottom = bar(t.app).area
    true(f"the bar at {(left, top, right, bottom)} is inside", area[0] < left and area[1] < top and right < area[2] and bottom < area[3])
    # Its edge, where no button is: half of what would be drawn is beside it.
    spots = [(left + 4, (top + bottom) // 2), (600, 600)]
    for x, y in spots:
        move(x, y)
        time.sleep(0.3)
        mouse_down()
        time.sleep(0.8)
        mouse_up()
        time.sleep(0.8)
    t.app.press("Stop", window="OddSnap")
    wait("the bar is gone", lambda: not bar(t.app), 5)
    all_of_it = pictures(saved(t))
    most = []
    for x, y in spots:
        cut = numpy.s_[y - area[1] - 25:y - area[1] + 25, x - area[0] - 25:x - area[0] + 25]
        before = all_of_it[0][cut].astype(int)
        # Yellow has more red and green, and less blue.
        yellow = lambda now: int(((now[..., 0] - before[..., 0] > 15) & (before[..., 2] - now[..., 2] > 15)).sum())
        most.append(max(yellow(picture[cut].astype(int)) for picture in all_of_it))
    true(f"yellow pixels at the click on the bar and on the page: {most}", most[1] > 200 and most[0] < 20)


@check("keys fade away", "Keys fade in the last 0.25 seconds", settings=CLICKS | {"RecordingFps": 60})
def _(t):
    record(t, WIDE)
    keys("enter")
    time.sleep(2.4)
    t.app.press("Stop", window="OddSnap")
    wait("the bar is gone", lambda: not bar(t.app), 5)
    file = saved(t)
    frames, times = pictures(file), moments(file)
    plain = frames[-1][250:].astype(int)
    strong = numpy.array([abs(frame[250:].astype(int) - plain).mean() for frame in frames])
    most = float(numpy.median(strong[strong > strong.max() * 0.8]))
    whole = [at for at, value in zip(times, strong) if value > most * 0.95]
    some = [at for at, value in zip(times, strong) if value > most * 0.15]
    true(f"all of it for {whole[-1] - whole[0]:.2f} seconds", 1.0 < whole[-1] - whole[0] < 1.45)
    true(f"then it takes {some[-1] - whole[-1]:.2f} seconds to go: {[(round(at, 2), round(value / most, 2)) for at, value in zip(times, strong) if at > whole[-1] - 0.1][:40]}", 0.13 < some[-1] - whole[-1] < 0.45)
    between = [value for at, value in zip(times, strong) if whole[-1] < at < some[-1]]
    true(f"weaker and weaker: {[round(value / most, 2) for value in between]}", len(between) >= 2 and all(b <= a + most * 0.05 for a, b in zip(between, between[1:])))


@check("keys in a narrow recording", "Key text shrinks in narrow recordings", settings=CLICKS)
def _(t):
    act = lambda: keys("ctrl+shift+f")
    wide = keys_in(t, act)[0].place
    shutil.rmtree(CAPTURES, ignore_errors=True)
    # As high as the other one, so only the width is another.
    narrow = keys_in(t, act, area=(400, 300, 520, 700))[0].place
    size = lambda place: (place[2] - place[0], place[3] - place[1])
    true(f"it was {size(wide)} and is {size(narrow)}", size(wide)[0] > 120 and size(narrow)[0] <= 120 and size(narrow)[1] < size(wide)[1] - 3)
    true(f"both ends are there: {narrow}", narrow[0] > 0 and narrow[2] < 120)


# When it fails

@check("a recording that cannot start", "If it cannot start: \"OddSnap could not start recording. Try again, or check Settings -> Recording.\"", errors=True, settings=PLAIN | {"SaveDirectory": "Q:\\nowhere"})
def _(t):
    chooser(t)
    drag(*AREA)
    same("what it says", t.app.message("Recording error", 12).split("\n")[0], "OddSnap could not start recording. Try again, or check Settings -> Recording.")
    wait("the bar is gone", lambda: not bar(t.app), 5)


@check("a recording without anything in it", "Failed recording: \"OddSnap could not finish the recording. Try again, or check Settings -> Recording.\"", "Empty file of a failed recording is deleted", errors=True, settings=PLAIN)
def _(t):
    # A page that stands still makes so little that nothing is written yet.
    record(t)
    kill_ffmpeg(t)
    wait("it stops by itself", lambda: not bar(t.app), 12)
    same("what it says", t.app.message("Recording error", 20).split("\n")[0], "OddSnap could not finish the recording. Try again, or check Settings -> Recording.")
    same("files", videos(), [])
    same("the clipboard", clipboard_kinds(), [])


@check("what was recorded until FFmpeg died", "Full disk or a dead FFmpeg stops the recording and keeps the playable part", errors=True, settings=PLAIN)
def _(t):
    with Clock(t):
        record(t, CLOCK)
        time.sleep(15)
        kill_ffmpeg(t)
        wait("it stops by itself", lambda: not bar(t.app), 10)
        file = saved(t)
    shown = clocks(file)
    true(f"{shown[-1][0]:.1f} of 15 seconds can be played", shown[-1][0] > 5)
    late = [n / 100 - at for at, n in shown]
    true("in the right order and time", max(late) - min(late) < 0.4)


@check("a recording that cannot be copied", "If a recording can't be copied, the message says it was saved but not copied", "Failed copy: \"Saved; clipboard copy failed\"", errors=True, settings=PLAIN)
def _(t):
    record(t)
    time.sleep(1)
    with HeldClipboard():
        stop(t)
        text = on_preview(t, "Video recorded", 40)
    true(f"what it says: {text!r}", "Saved; clipboard copy failed" in text)
    same("files", videos(), ["shot.mp4"])


# The window for editing

def in_editor(t):
    left, top = win32gui.ClientToScreen(t.app.window(EDITING).handle, (0, 0))
    _, _, w, h = win32gui.GetClientRect(t.app.window(EDITING).handle)
    return left, top, left + w, top + h


@check("the size of the window for editing", "Window is at least 480 high, and wide enough for its buttons", settings=PLAIN)
def _(t):
    edited(t, SIX())
    handle = t.app.window(EDITING).handle
    win32gui.SetWindowPos(handle, 0, 200, 100, 200, 150, win32con.SWP_NOZORDER)
    time.sleep(0.6)
    left, top, right, bottom = in_editor(t)
    true(f"it is {bottom - top} high", 440 <= bottom - top <= 490)
    buttons = [part for part in t.app.parts(EDITING) if part.kind == "button" and part.is_shown and part.top > top]
    true("it has buttons", len(buttons) > 6)
    same("buttons that are cut off", [part.name for part in buttons if part.left < left or part.right > right or part.bottom > bottom], [])
    rows = sorted(buttons, key=lambda part: (part.top, part.left))
    same("buttons on top of each other", [(a.name, b.name) for a, b in zip(rows, rows[1:]) if a.top == b.top and a.right > b.left], [])


@check("the picture has no bars", "Picture has no black bars around it", settings=PLAIN)
def _(t):
    pink = (230, 40, 200)
    for name, w, h in (("pink wide.mp4", 640, 240), ("pink tall.mp4", 240, 640)):
        edited(t, film(name, [one_color(w, h, pink)] * 60, 30))
        area = in_editor(t)
        move(area[0] + 5, area[1] + 5)
        time.sleep(0.4)
        line = t.app.part("Timeline", window=EDITING)
        seen = pixels(screen((area[0], area[1], area[2], line.top - 4)))
        ys, xs = numpy.nonzero(abs(seen - pink).max(axis=-1) < 30)
        true("the film is seen", len(xs) > 10000)
        left, top, right, bottom = int(xs.min()), int(ys.min()), int(xs.max()) + 1, int(ys.max()) + 1
        true(f"its shape: {right - left} x {bottom - top}", abs((right - left) / (bottom - top) / (w / h) - 1) < 0.03)
        x, y = (left + right) // 2, (top + bottom) // 2
        beside = [seen[y, spot] for spot in (left - 6, right + 5) if 0 <= spot < seen.shape[1]] + [seen[spot, x] for spot in (top - 6, bottom + 5) if 0 <= spot < seen.shape[0]]
        true(f"what is beside it: {[tuple(map(int, one)) for one in beside]}", all(one.max() > 12 for one in beside))
        win32gui.PostMessage(t.app.window(EDITING).handle, win32con.WM_CLOSE, 0, 0)
        t.app.no_window(EDITING)
        t.app.calm()


STRIP = [(250, 30, 30), (30, 220, 30), (40, 40, 250), (240, 240, 30), (240, 30, 240), (30, 240, 240), (250, 250, 250), (10, 10, 10), (250, 140, 20), (130, 20, 220), (120, 250, 140), (140, 140, 140)]


@check("the pictures along the line", "Strip of 12 pictures along the timeline", settings=PLAIN)
def _(t):
    edited(t, film("twelve.mp4", [one_color(320, 160, STRIP[n // 15]) for n in range(180)], 30))
    line = t.app.part("Timeline", window=EDITING)
    move(line.left + 40, line.top - 60)

    def look():
        seen = pixels(screen(line.area))
        wide = line.right - line.left - 28
        return [tuple(map(int, numpy.median(seen[16:28, 14 + round((n + 0.35) * wide / 12):14 + round((n + 0.65) * wide / 12)].reshape(-1, 3), axis=0))) for n in range(12)]

    are_right = lambda found: [max(abs(a - b) for a, b in zip(one, color)) < 40 for one, color in zip(found, STRIP)]
    end = time.time() + 10
    while not all(are_right(look())) and time.time() < end:
        time.sleep(0.3)
    same("the twelve colors, one after the other", are_right(look()), [True] * 12)


@check("a speed on the line", "Changed speed is shown on the part", settings=PLAIN | READS)
def _(t):
    edited(t, film("gray.mp4", [one_color(320, 160, (90, 90, 90))] * 180, 30))
    line = t.app.part("Timeline", window=EDITING)
    away = lambda: (move(line.left + 40, line.top - 60), time.sleep(0.6))
    keys("home", "shift+right", "shift+right", "shift+right", "s")
    away()
    middle = (line.left + line.right) // 2
    halves = (line.left + 20, line.top, middle - 6, line.bottom), (middle + 6, line.top, line.right - 20, line.bottom)
    before = [screen(half) for half in halves]
    t.app.press("Speed", window=EDITING)
    t.app.choose("4×")
    # Three seconds as they are and three that are four times as fast.
    is_long(t, 3.75)
    away()
    after = [screen(half) for half in halves]
    marks = [abs(pixels(a) - pixels(b)).max(axis=-1) > 40 for a, b in zip(before, after)]
    same("which half got a mark", [int(mark.sum()) > 60 for mark in marks], [False, True])
    # It is too short to be read, but another speed has to look different.
    t.app.press("Speed", window=EDITING)
    t.app.choose("2×")
    is_long(t, 4.5)
    away()
    other = abs(pixels(after[1]) - pixels(screen(halves[1]))).max(axis=-1) > 40
    true(f"2 looks different than 4: {int(other.sum())}", other.sum() > 15)


@check("saving that fails", "Failure: \"Saving failed. The recording is unchanged.\"", "Original is only replaced when the new file is complete", errors=True, settings=PLAIN)
def _(t):
    file = edited(t, made("large noise.mp4", 12, (1280, 720), noise=True, codec=("-c:v", "libx264", "-preset", "ultrafast", "-crf", "34")))
    before = sum_of(file)
    t.app.press("Speed", window=EDITING)
    t.app.choose("0.5×")
    is_long(t, 24)
    keys("ctrl+s")
    wait("how far it is", lambda: re.fullmatch(r"Saving, ([1-9]|\d\d)%", status(t)), 60)
    same("the file while it is saved", sum_of(file), before)
    kill_ffmpeg(t)
    wait("what it says", lambda: status(t) == "Saving failed. The recording is unchanged.", 15)
    same("the file afterwards", sum_of(file), before)
    same("files", videos(), ["shot.mp4"])
    # It can be tried again.
    save(t, seconds=180)
    true(f"{about(file)['length']} seconds", abs(about(file)["length"] - 24) < 0.4)


# Fitting into a size

def smaller(t, clip, megabytes, seconds=240):
    """Asks for a smaller copy of this film. Its file, or what the window says when that is not possible."""
    window = "Make smaller"
    edited(t, clip, window)
    t.app.window(window)
    before = set(CAPTURES.rglob("*-small*"))
    t.app.part("Megabytes", window=window, kind="edit").click()
    keys("ctrl+a")
    write(str(megabytes))
    time.sleep(0.2)
    t.app.press("Save as new", window=window)
    new = lambda: [file for file in CAPTURES.rglob("*-small*") if file not in before and not file.name.startswith(".")]
    failed = lambda: next((line for line in t.app.text(window).split("\n") if "too long" in line), None) if t.app.windows(window) else None
    found = wait("the smaller one", lambda: failed() or not t.app.windows(window) and new(), seconds, 0.4)
    return found if isinstance(found, str) else found[0]


@check("a video that has to be smaller", "Video gets a lower quality first, then fewer pictures a second and fewer pixels", settings=PLAIN)
def _(t):
    clip = made("noise.mp4", 6, (640, 360), noise=True)
    found = about(smaller(t, clip, 1))
    same("a little smaller: size and pictures a second", (found["size"], round(found["fps"])), ((640, 360), 30))
    t.app.calm()
    clip = made("noise of twelve seconds.mp4", 12, (1600, 900), noise=True, codec=("-c:v", "libx264", "-preset", "ultrafast", "-crf", "36"))
    file = smaller(t, clip, 1)
    found = about(file)
    true(f"{file.stat().st_size} bytes", file.stat().st_size <= 1_000_000)
    true(f"much smaller: {found['size']}, {found['fps']:.0f} pictures a second", found["fps"] <= 24.5 and 240 <= min(found["size"]) < 860)


@check("the sound of a video that has to be smaller", "Sound goes down to 128, 64 or 32 kbit/s", settings=PLAIN)
def _(t):
    for seconds, wanted in ((6, 128), (20, 64), (60, 32)):
        clip = WORK / f"hiss {seconds}.mp4"
        if not clip.exists():
            tell("ffmpeg", "-y", "-v", "error", "-f", "lavfi", "-i", f"testsrc2=size=320x240:rate=15:duration={seconds}", "-f", "lavfi", "-i", f"anoisesrc=r=48000:d={seconds}:a=0.4:seed=4",
                 "-vf", "noise=alls=60:allf=t", "-c:v", "libx264", "-preset", "veryfast", "-b:v", "2500k", "-pix_fmt", "yuv420p", "-c:a", "aac", "-ac", "2", "-b:a", "256k", clip)
        file = smaller(t, clip, 1)
        rate = int(about(file)["sound"]["bit_rate"]) / 1000
        true(f"{rate:.0f} kbit/s of sound in {seconds} seconds, and {wanted} were to be there", abs(rate - wanted) < wanted * 0.2)
        true(f"{file.stat().st_size} bytes", file.stat().st_size <= 1_000_000)
        t.app.calm()


@check("a GIF that has to be smaller", "GIF gets fewer pictures first, down to 10 a second", "GIF then gets smaller, not under 60 pixels", "Not possible: \"This recording is too long to fit. Cut it, or allow a larger file.\"", settings=GIF)
def _(t):
    clip = film("noise.gif", noises(320, 180, 40), 20, "-loop", "0")
    size = clip.stat().st_size
    true(f"it has {size} bytes", size > 1_000_000)
    rate = lambda file: 1 / float(numpy.median(numpy.diff(moments(file))))
    file = smaller(t, clip, round(size * 0.8 / 1e6, 2))
    found = about(file)
    true(f"a little: {found['size']} and {rate(file):.1f} pictures a second", 9.8 <= rate(file) < 17.5 and rate(file) / 20 < min(found["size"]) / 180)
    t.app.calm()
    file = smaller(t, clip, round(size * 0.2 / 1e6, 2))
    found = about(file)
    true(f"much: {found['size']} and {rate(file):.1f} pictures a second", 60 <= min(found["size"]) < 150 and 9.5 <= rate(file) < 12.8)
    true(f"{file.stat().st_size} bytes", file.stat().st_size <= round(size * 0.2 / 1e6, 2) * 1e6)
    t.app.calm()
    before = set(CAPTURES.rglob("*-small*"))
    same("too small", smaller(t, clip, 0.01), "This recording is too long to fit. Cut it, or allow a larger file.")
    same("new files", set(CAPTURES.rglob("*-small*")) - before, set())


@check("a new recording that is too long for the limit", "Too long to fit: \"The recording is larger than you wanted\", and it is kept", errors=True, settings=EDITOR | {"MaxRecordingMegabytes": 1})
def _(t):
    # With fewer than 24000 bits for a second nothing can be seen any more, and a megabyte has 7.7 million of them.
    long = film("seven minutes.mp4", noises(128, 96, 420 * 5), 5, "-c:v", "libx264", "-preset", "ultrafast", "-crf", "40", "-pix_fmt", "yuv420p")
    true(f"it has {long.stat().st_size} bytes", long.stat().st_size > 1_000_000)
    file = new_one(t)
    shutil.copyfile(long, file)
    before = sum_of(file)
    t.app.press("Keep as is", window=EDITING)
    same("the file", saved(t, 120), file)
    wait("what it says", lambda: any("The recording is larger than you wanted" in part.name for part in t.app.parts("OddSnap")), 10)
    same("it is kept as it was", sum_of(file), before)
