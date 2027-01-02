"""Recordings and scrolling captures. It looks at the pictures in the files, with ffprobe and FFmpeg.

Most checks are those of Windows. The clock and the page that scrolls are windows of `page.py` here.
"""
from base import *


class Clock:
    """Over the page while it is used. Every picture of it says when it was."""

    def __init__(self, t):
        self.page = t.page

    def __enter__(self):
        self.process = subprocess.Popen([sys.executable, "-c", MANAGED, str(HERE / "page.py"), "clock", str(WORK / "clock.jsonl"), *map(str, film.CLOCK)])

        late = time.time() + 3

        def is_there():
            now = film.told(screen(film.CLOCK))
            if now is None and time.time() > late:
                # The window manager can put it under the page.
                for one in windows_of(self.process.pid):
                    ask_window(one.handle, "_NET_ACTIVE_WINDOW", 2, X.CurrentTime, 0)
                time.sleep(0.3)
            return now is not None and abs(film.when(now) - time.time()) < 1
        try:
            wait("the clock", is_there, 20)
            self.page.to_front()
        except Exception as why:
            seen = f"{film.told(screen(film.CLOCK))} is read, its program {'ended' if self.process.poll() is not None else 'runs'}, windows from below: {[(one.title, one.area) for one in windows_of()]}"
            self.__exit__()
            raise Fail(f"{why}: {seen}") from None
        return self

    def __exit__(self, *_):
        self.process.kill()
        self.process.wait()


class Scroller:
    """The page that scrolls, over the other one: 120 pixels for a step of the wheel."""

    def __init__(self, t, **how):
        self.page = t.page
        self.how = {"tall": 3000, "wide": 700, "header": 0, "footer": 0, "top": 0} | how

    def __enter__(self):
        parts = []
        for name, picture in (("page", film.content(self.how["tall"])), ("header", film.fixed(self.how["header"])), ("footer", film.fixed(self.how["footer"]))):
            parts.append(WORK / f"{name}.png")
            Image.fromarray(picture if len(picture) else numpy.zeros((1, 700, 3), numpy.uint8)).save(parts[-1])
        log = WORK / f"scroller-{time.time_ns()}.jsonl"
        self.process = subprocess.Popen([sys.executable, "-c", MANAGED, str(HERE / "page.py"), "scroller", str(log), *map(str, parts), *(str(self.how[name]) for name in ("header", "footer", "top"))])
        try:
            wait("the page that scrolls", log.exists, 20)
        except Exception:
            self.__exit__()
            raise
        time.sleep(0.8)
        return self

    def __exit__(self, *_):
        self.process.kill()
        self.process.wait()

    def expected(self, top, last):
        """The whole page from one place to another: the header once, the footer once."""
        high = 500 - self.how["header"] - self.how["footer"]
        return numpy.concatenate([film.fixed(self.how["header"]), film.content(self.how["tall"])[top:last + high], film.fixed(self.how["footer"])])


def start_without_ffmpeg(t):
    t.app.stop()
    take_away("ffmpeg")
    t.app.launch()
    # The next check gets the other one again.
    t.app.wanted = None


def open_edit(t):
    """The button in the middle at the bottom of the picture. Below that are two lines of text, which a capture has not."""
    left, _, right, bottom = wait("the preview", lambda: next((one for one in reversed(t.app.corner()) if one.size[1] >= 100), None)).area
    move((left + right) // 2, bottom - 130)
    time.sleep(0.4)
    click((left + right) // 2, bottom - 90)


def edited(t, clip=None):
    film.show_buttons(t)
    film.record(t)
    film.stop(t)
    file = film.saved(t)
    if clip:
        shutil.copyfile(clip, file)
    open_edit(t)
    t.app.window(film.EDITING, 15)
    time.sleep(2)
    return file


def save_edit(t, how="ctrl+s", seconds=90):
    keys(how)
    t.app.no_window(film.EDITING, seconds)
    return t.app.message("Recording saved")


NAMES = [
    "what moves is recorded, at the right time", "a page that stands still", "Stop with a double click",
    "two recordings, and the first is not touched", "history has it, or not", "in a folder of the month", "Pause leaves no gap", "Discard deletes it",
    "the bar can be dragged", "Stop takes everything away at once", "another one starts while the last is saved",
    "quitting saves what is recorded", "a program that is killed loses little", "Tab and Shift+Tab change the format", "a very small area is ignored", "the whole screen",
    "Esc at every step", "the arrows change the area", "the mouse changes the area", "the smallest area", "the area stays on the screen", "a drag outside is a new area",
    "a double click starts it", "Cancel, and the bar follows the area", "Enter and Start now end the countdown", "without any settings", "GIF without any settings", "GIF",
    "pictures a second", "a largest height", "an odd size", "the pointer", "clicks are shown", "the ring of a click", "shortcuts are shown and typed text is not",
    "by default no clicks and no keys", "typed text when all keys are wanted", "the ends are cut by themselves", "one that is too short is not cut",
    "the start is cut, as a new file", "scrolling with the wheel", "up is not joined", "a scrolling capture is thrown away",
]


def pressed(t, *acts, **how):
    """As on Windows, and says what it found, which tells what was shown when it is too much."""
    shown = in_keys(t, *acts, **how)
    print("     ", "shown:", [(one.place, round(one.seconds, 2)) for one in shown])
    return shown


film = borrow("recording", NAMES, Clock=Clock, Scroller=Scroller, without_ffmpeg=start_without_ffmpeg, edited=edited, save=save_edit,
              # What it says is drawn; the file is looked at instead.
              is_long=lambda *_, **__: time.sleep(0.4), on_preview=lambda t, title, seconds=8: t.app.message(title, seconds))
in_keys, film.keys_in = film.keys_in, pressed
PLAIN, AREA, bar, record, stop, saved = (getattr(film, name) for name in ("PLAIN", "AREA", "bar", "record", "stop", "saved"))


def without_corners(act):
    """The page is in the round corners of the bar, and can be as red as its dot."""
    def add(t):
        film.screen = lambda area: screen((area[0] + 6, area[1] + 6, area[2] - 6, area[3] - 6))
        try:
            act(t)
        finally:
            film.screen = screen
    return add


for _one in CHECKS:
    if _one.name == "Pause leaves no gap":
        _one.act = without_corners(_one.act)


@check("where the pieces are from")
def _(t):
    # The other checks depend on these two.
    for name in ("ffmpeg", "ffprobe"):
        true(f"{name} is here", shutil.which(name))
    with Clock(t):
        true("the clock can be read", film.told(screen(film.CLOCK)) is not None)


for _number, _ending, _kind, _covers in ((1, "mp4", "h264", ("Videos go to a \"Videos\" folder inside the save folder", "The file is copied to the clipboard (App/App.Capture.cs:232", "X11: records directly, with no question")),
                                         (2, "webm", None, ()), (3, "mkv", "h264", ())):
    @check(f"recorded as {_ending}", *_covers, settings=PLAIN | {"RecordingFormat": _number})
    def _(t, ending=_ending, kind=_kind):
        file = film.short(t, seconds=2)
        same("where", file, CAPTURES / "Videos" / f"shot.{ending}")
        about = film.about(file)
        same("the size", about["size"], (240, 160))
        true(f"{about['codec_name']}, {about['length']:.1f} s", kind in (None, about["codec_name"]) and 1.5 < about["length"] < 4.5)
        film.is_from(film.pictures(file)[-1], 400, 300, 2.5)


@check("the keyboard and the border while recording", "Mouse and keyboard go back to the app below when recording starts", "Esc does nothing once recording runs", "Red border of 2 pixels", settings=PLAIN)
def _(t):
    began = record(t)
    keys("j", "esc")
    click(500, 380)
    wait("the page hears both keys", lambda: [event["key"] for event in t.page.heard(began, "key")] == ["j", "Escape"])
    wait("and the click", lambda: [(event["x"], event["y"]) for event in t.page.heard(began, "press")] == [(500, 380)])
    true("it still records", bar(t.app))
    line = pixels(screen((394, 380, 400, 381)))[0]
    same(f"red dots left of it: {line.tolist()}", int(((line[:, 0] > 200) & (line[:, 1] < 90)).sum()), 2)
    same("the inside", differs(screen(AREA), page_picture(AREA)), 0)
    stop(t)
    saved(t)


@check("the screen stays on while recording", "Computer stays awake during a video", "Computer stays awake during a GIF", "The screen stays on while recording", settings=PLAIN)
def _(t):
    same("before", t.desktop.awake, {})
    for how in ("record", "gif"):
        record(t, how=how)
        wait(f"it asks for that during {how}", lambda: t.desktop.awake, 4)
        stop(t)
        saved(t)
        wait(f"not after {how}", lambda: not t.desktop.awake, 5)


@check("FFmpeg that dies", errors=True, settings=PLAIN)
def _(t):
    record(t)
    time.sleep(6)
    found = subprocess.run(["pgrep", "-P", str(t.app.process.pid), "ffmpeg"], capture_output=True, text=True).stdout.split()
    true("FFmpeg runs", found)
    for number in found:
        os.kill(int(number), signal.SIGKILL)
    wait("it stops by itself", lambda: not bar(t.app), 10)
    file = saved(t)
    count = len(film.pictures(file))
    true(f"{count} pictures can be played", count > 40)
    true("it says so", "The recording stopped early" in t.app.message("Recording error"))


@check("without FFmpeg", "Without FFmpeg, MP4, WebM and MKV do not start", "Without FFmpeg, GIF recording still works", settings=PLAIN)
def _(t):
    start_without_ffmpeg(t)
    keys("alt+shift+r")
    t.app.message("Video recording needs FFmpeg")
    same("the screen to choose", t.app.overlay(), None)
    with Clock(t):
        film.chooser(t, "gif")
        drag(*film.CLOCK)
        wait("the bar", lambda: bar(t.app), 10)
        time.sleep(2.5)
        stop(t)
        file = saved(t)
    same("the file", file.name, "shot.gif")
    shown = film.clocks(file)
    late = [film.when(n) - at for at, n in shown]
    true(f"{len(shown)} pictures at the right time", len(shown) > 10 and max(late) - min(late) < 0.4)


@check("a very short one, and one stopped at once", errors=True, settings=PLAIN)
def _(t):
    film.chooser(t)
    drag(*AREA)
    wait("the bar", lambda: bar(t.app), 10)
    stop(t)
    # As on Windows: there may be no picture yet, and then it has to say so. That is drawn here.
    said = lambda: [one for one in t.app.corner() if find_words("Recording error", t.app.said(one))]
    told = wait("a file, or a message", lambda: copied_files() or [Said(" ".join(word for word, _ in t.app.said(one))) for one in said()], 20)
    print("     ", "stopped at once:", told)
    t.app.calm()
    copy()
    record(t)
    stop(t)
    file = saved(t)
    film.is_from(film.first(file), 400, 300)
    true("shorter than 2 seconds", film.about(file)["length"] < 2)


@check("the end is cut", "O sets the end here", "Save replaces the original; Ctrl+S", settings=PLAIN)
def _(t):
    file = edited(t, film.SIX())
    keys("end", "shift+left", "shift+left", "o")
    time.sleep(0.4)
    save_edit(t)
    same("files", film.videos(), ["shot.mp4"])
    length = film.about(file)["length"]
    true(f"{length} seconds", abs(length - 4) < 0.12)
    said = [n for _, n in film.clocks(file)]
    true(f"from {said[0]} to {said[-1]}", said[0] < 8 and 385 < said[-1] < 412)


@check("a file that is no recording", "Unreadable file: \"OddSnap could not open this recording.\"", errors=True, settings=PLAIN)
def _(t):
    film.show_buttons(t)
    record(t)
    stop(t)
    saved(t).write_bytes(b"this is no film" * 100)
    open_edit(t)
    true("what it says", "could not open this recording" in t.app.message("Edit failed"))
    same("windows", t.app.windows(film.EDITING), [])


@check("scrolling with a header and a footer", "A fixed header appears once", "A fixed footer appears once, at the end", settings=PLAIN)
def _(t):
    with Scroller(t, header=60, footer=40) as page:
        film.scrolling(t)
        for _ in range(5):
            wheel(-1)
            time.sleep(0.35)
        keys("enter")
        film.same_page(t.picture(seconds=20), page.expected(0, 600))


@check("a capture while something is recorded", settings=PLAIN)
def _(t):
    record(t)
    t.app.capture()
    t.take((900, 500, 1100, 600))
    same("where", place_of(t.picture()), (900, 500, 1100, 600))
    time.sleep(0.5)
    true("it still records", bar(t.app))
    stop(t)
    file = Path(wait("the video", lambda: [name for name in copied_files() if name.endswith(".mp4")], 40)[0])
    true("it can be played", len(film.pictures(file)) > 20)
