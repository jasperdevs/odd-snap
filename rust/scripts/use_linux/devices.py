"""Two monitors, two microphones, two speakers and two cameras, all made up, for the machine of rust-desktops.yml.

It is not a `part_`, because ordinary machines have none of these. The screen is one of 2800 by 1000, that xrandr cuts in two
monitors. Sound goes into speakers that nobody hears, and a microphone hears what is played into a speaker of its own. FFmpeg
draws what the cameras see. What a check changes of these is as before when it ends.
"""
import atexit
import contextlib
import importlib.util
import wave

import base
from base import *

W, H = base.W, base.H = 2800, 1000


def lend(name):
    """What another part has, without its checks."""
    others = {one: file for one, file in sys.modules.items() if one.startswith("part_")}
    # It renames some of its own checks, and must not find those of others by the same name.
    checks, CHECKS[:] = CHECKS[:], []
    about = importlib.util.spec_from_file_location(f"devices_{name}", HERE / f"part_{name}.py")
    module = importlib.util.module_from_spec(about)
    about.loader.exec_module(module)
    CHECKS[:] = checks
    for one in [one for one in sys.modules if one.startswith("part_")]:
        del sys.modules[one]
    sys.modules.update(others)
    return module


recording, settings = lend("recording"), lend("more_settings")
film, Clock, Scroller, Pane, LIST = recording.film, recording.Clock, recording.Scroller, settings.Pane, settings.LIST

QUIET = {"WindowDetection": 0, "ShowCaptureMagnifier": False, "DefaultCaptureMode": 0}
ALONE = QUIET | {"OverlayCaptureAllMonitors": False}
FILM = film.PLAIN | QUIET
HEARS, SPEAKS = FILM | {"RecordDesktopAudio": True}, FILM | {"RecordMicrophone": True}
CAMERA = FILM | {"RecordWebcam": True}
ALL, LEFT, RIGHT, LOW = (0, 0, W, H), (0, 0, 1600, H), (1600, 0, W, H), (1600, 150, W, 850)
NOT_HERE = "_NET_WM_FULLSCREEN_MONITORS"


# The page over both monitors

WIDE = f"""import runpy, sys, tkinter
def wide(window, *how):
    # A window of its own size and without a frame. A large one would only be on one monitor.
    window.wm_attributes("-type", "splash")
    # One of exactly the size of the screen counts as fullscreen for Openbox, which then keeps it above everything else.
    window.geometry("{W}x{H + 2}+0+0")
tkinter.Tk.attributes = wide
sys.argv = sys.argv[1:]
runpy.run_path(sys.argv[0], run_name="__main__")"""


class WidePage(base.Page):
    def __init__(self, kind, *more):
        if kind != "pattern":
            return super().__init__(kind, *more)
        WORK.mkdir(exist_ok=True)
        self.log, self.title = WORK / f"wide-{time.time_ns()}.jsonl", "Page"
        self.process = subprocess.Popen([sys.executable, "-c", WIDE, str(HERE / "page.py"), kind, str(self.log)])
        wait("the page over both monitors", lambda: any(event["what"] == "ready" for event in self.heard()), 30)
        time.sleep(0.8)

    def to_front(self):
        try:
            super().to_front()
        except Fail:
            # As a person does it.
            click(20, H - 20)


base.Page = WidePage


def cards(app):
    """Messages and previews, on whatever monitor they are."""
    edges = [area[2] for _, area in monitors_now()]
    return [one for one in app.small_ones() if 130 <= one.size[0] <= 360 and one.size[1] >= 40 and any(edge - 16 <= one.area[2] <= edge for edge in edges)]


base.App.corner = cards


def is_page(what, picture, area):
    same(f"{what}: its size", picture.size, (area[2] - area[0], area[3] - area[1]))
    wrong = (pixels(picture) != pattern(area)).any(axis=-1)
    if wrong.any():
        y, x_ = numpy.argwhere(wrong)[0]
        raise Fail(f"{what}: {int(wrong.sum())} of {wrong.size} pixels are not those at {area}, the first at {x_}, {y}: {pixels(picture)[y, x_]}")


def light(area):
    """How light it is there, where 1 is the page itself."""
    return pixels(screen(area)).mean() / pattern(area).mean()


def changed(area, by=12, share=0.3):
    """Around everything there that is not the page, or None."""
    other = abs(pixels(screen(area)) - pattern(area)).max(axis=-1) > by
    columns = numpy.flatnonzero(other.mean(axis=0) > share)
    if len(columns) < 8:
        return None
    rows = numpy.flatnonzero(other[:, columns[0]:columns[-1] + 1].mean(axis=1) > share)
    return area[0] + int(columns[0]), area[1] + int(rows[0]), area[0] + int(columns[-1]) + 1, area[1] + int(rows[-1]) + 1


def near(what, found, wanted, by=2):
    true(f"{what}: {found}, not {wanted}", found is not None and all(abs(a - b) <= by for a, b in zip(found, wanted)))


def middle_of(area):
    return (area[0] + area[2]) // 2, (area[1] + area[3]) // 2


# Monitors

LAYOUTS = {"two": [("Left", LEFT), ("Right", RIGHT)], "uneven": [("Left", LEFT), ("Right", LOW)], "left": [("Left", LEFT)], "one": []}


def xrandr(*how):
    done = subprocess.run(["xrandr", *how], capture_output=True, text=True, timeout=20)
    if done.returncode:
        raise Fail(f"xrandr {' '.join(how)}: {done.stderr.strip()}")
    return done.stdout


def monitors_now():
    """Name and area of each."""
    found = re.findall(r"^\s*\d+:\s+\+?\*?(\S+)\s+(\d+)/\d+x(\d+)/\d+([+-]\d+)([+-]\d+)", xrandr("--listmonitors"), re.M)
    return [(name, (int(x_), int(y), int(x_) + int(w), int(y) + int(h))) for name, w, h, x_, y in found]


def put_monitors(wanted):
    """Exactly these. Without any it is the whole screen."""
    output = true("the screen has an output", re.search(r"^(\S+) connected", xrandr("--query"), re.M))[1]
    own = {name for layout in LAYOUTS.values() for name, _ in layout}
    for name, _ in monitors_now():
        if name in own:
            xrandr("--delmonitor", name)
    for n, (name, (left, top, right, bottom)) in enumerate(wanted):
        w, h = right - left, bottom - top
        xrandr("--setmonitor", name, f"{w}/{round(w * 0.2646)}x{h}/{round(h * 0.2646)}+{left}+{top}", "none" if n else output)
    # Real monitors say that they came or went. These do not, so another change says it.
    xrandr("--output", output, "--primary")
    xrandr("--output", output, "--noprimary")
    time.sleep(0.8)
    if wanted:
        same("the monitors", sorted(monitors_now()), sorted(wanted))


@contextlib.contextmanager
def laid_out(name):
    """Gives whether something is another now."""
    before, wanted = monitors_now(), LAYOUTS[name]
    is_other = sorted(before) != sorted(wanted) if wanted else [area for _, area in before] != [ALL]
    try:
        if is_other:
            put_monitors(wanted)
        yield is_other
    finally:
        if is_other:
            put_monitors([one for one in before if one[1] != ALL])


def on(layout, name, *covers, **how):
    """A check with these monitors. OddSnap is started with them, so that only checks about it need it to notice a change."""
    def add(act):
        def with_monitors(t):
            with laid_out(layout) as is_other:
                if is_other:
                    t.app.start(how.get("settings"))
                    # And again for the next one.
                    t.app.wanted = None
                    t.page.to_front()
                move(700, 700)
                act(t)
        check(name, *covers, **how)(with_monitors)
        return act
    return add


# The capture screen, and what is on it

def cover(t, area=ALL):
    """The capture screen, which has to be exactly there."""
    find = lambda: next((one for one in t.app.windows("OddSnap") if one.size[0] >= 1000 and one.size[1] >= 600), None)
    wait("the capture screen", find)
    time.sleep(0.4)
    found = true("the capture screen stays open", find())
    if found.area != area:
        knows = atom(NOT_HERE) in numbers(root(), "_NET_SUPPORTED")
        raise Fail(f"the capture screen is at {found.area}, not {area}. The window manager {'knows' if knows else 'does not know'} {NOT_HERE}, and the monitors are {monitors_now()}")
    return found


def capture(t, area=ALL):
    keys("alt+shift+s")
    return cover(t, area)


def no_cover(t):
    wait("the capture screen is gone", lambda: not [one for one in t.app.windows("OddSnap") if one.size[0] >= 1000 and one.size[1] >= 600])


def choose_area(t, how=None):
    t.app.run(how) if how else keys("alt+shift+r")
    cover(t)


film.chooser = choose_area


def scroll(t, area):
    t.app.run("scroll")
    cover(t)
    drag(*area)
    wait("the bar", lambda: film.bar(t.app), 8)
    move(*middle_of(area))
    time.sleep(0.6)


def tool(name, monitor):
    middle, top = (monitor[0] + monitor[2]) // 2, monitor[1]
    at = lambda x_, y: click(middle + x_ - 960, top + y)
    if name in BAR:
        at(BAR[name], 38)
    else:
        at(BAR["More tools"], 38)
        time.sleep(0.3)
        at(1080, 88 + 32 * MORE.index(name))
    time.sleep(0.3)


def strip(monitor, high=70):
    return monitor[0], monitor[1] + 4, monitor[2], monitor[1] + high


def bar_is_on(monitor, others=(), top=16):
    """The bar in the middle at the top of this one, and nothing on others. Gives its area."""
    found = wait(f"a bar at the top of {monitor}", lambda: changed(strip(monitor)), 3)
    near("the middle and the top of the bar", ((found[0] + found[2]) / 2, found[1]), ((monitor[0] + monitor[2]) / 2, monitor[1] + top), 5)
    for other in others:
        same(f"what is at the top of {other}", changed(strip(other)), None)
    return found


def place(picture, folder="devices"):
    file = WORK / folder / "picture.png"
    file.parent.mkdir(parents=True, exist_ok=True)
    picture.save(file)
    return file


# Sound

SOUNDS = [
    ("module-null-sink", "speaker", "sink_name=speaker sink_properties=device.description=Speaker"),
    ("module-null-sink", "headset", "sink_name=headset sink_properties=device.description=Headset"),
    # What is played into these is what the microphones hear.
    ("module-null-sink", "voice", "sink_name=voice sink_properties=device.description=Voice"),
    ("module-null-sink", "whisper", "sink_name=whisper sink_properties=device.description=Whisper"),
    ("module-remap-source", "microphone", "master=voice.monitor source_name=microphone source_properties=device.description=Microphone"),
    ("module-remap-source", "second", "master=whisper.monitor source_name=second source_properties=device.description=Second_microphone"),
]


def pactl(*how):
    done = subprocess.run(["pactl", *how], capture_output=True, text=True, timeout=15)
    if done.returncode:
        raise Fail(f"pactl {' '.join(how)}: {done.stderr.strip()}")
    return done.stdout


def modules():
    """Number and settings of each module, by the name of its device."""
    found = {}
    for line in pactl("list", "short", "modules").splitlines():
        # What a module was started with can have lines of its own.
        if not re.match(r"\d+\t", line):
            continue
        number, kind, *more = line.split("\t")
        name = re.search(r"(?:sink_name|source_name)=\"?([\w.-]+)", more[0]) if more else None
        if name and kind in ("module-null-sink", "module-remap-source"):
            found[name[1]] = number, more[0]
    return found


def devices(kind):
    """`sources` or `sinks`: name and what people read."""
    return [(one["name"], one["description"]) for one in json.loads(pactl("-f", "json", "list", kind))]


def has_server():
    return subprocess.run(["pactl", "info"], capture_output=True, timeout=15).returncode == 0


def sounds_ready():
    """All of them are there, as loud as they can be."""
    if not has_server():
        subprocess.Popen(["pipewire-pulse"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
        wait("the sound server", has_server, 10)
        time.sleep(1)
    for kind, name, how in SOUNDS:
        have = modules().get(name)
        master = re.search(r"master=\S+", how)
        if have and master and master[0] not in have[1]:
            pactl("unload-module", have[0])
            have = None
        if not have:
            pactl("load-module", kind, *how.split())
    names = lambda: {name for kind in ("sinks", "sources") for name, _ in devices(kind)}
    wait("all speakers and microphones", lambda: {name for _, name, _ in SOUNDS} <= names(), 8)
    for kind, name, _ in SOUNDS:
        what = "sink" if kind == "module-null-sink" else "source"
        pactl(f"set-{what}-volume", name, "100%")
        pactl(f"set-{what}-mute", name, "0")
    pactl("set-source-volume", "voice.monitor", "100%")
    pactl("set-source-volume", "whisper.monitor", "100%")
    pactl("set-default-sink", "speaker")
    pactl("set-default-source", "microphone")
    time.sleep(0.4)


@contextlib.contextmanager
def with_sounds():
    sounds_ready()
    try:
        yield
    finally:
        sounds_ready()


RATE = 48000


class Play:
    """Plays tones into a speaker: hertz for both sides, or for the left and the right."""

    def __init__(self, sink, *hertz, seconds=30.0, loud=0.25, samples=None):
        if samples is None:
            at = numpy.arange(round(seconds * RATE)) / RATE
            samples = numpy.stack([loud * numpy.sin(2 * numpy.pi * one * at) if one else at * 0 for one in (hertz * 2)[:2]], axis=-1)
        file = WORK / f"tone-{time.time_ns()}.wav"
        with wave.open(str(file), "wb") as out:
            out.setnchannels(2), out.setsampwidth(2), out.setframerate(RATE)
            out.writeframes((samples * 32767).astype("<i2").tobytes())
        self.process = subprocess.Popen(["paplay", f"--device={sink}", str(file)])
        time.sleep(0.5)
        true(f"paplay plays into {sink}", self.process.poll() in (None, 0))

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.process.kill()
        self.process.wait()


class Listen:
    """Everything that a device plays, and when."""

    def __init__(self, device="speaker.monitor"):
        how = [f"--device={device}", "--format=float32le", f"--rate={RATE}", "--channels=2", "--latency-msec=20", "--raw"]
        self.process = subprocess.Popen(["parec", *how], stdout=subprocess.PIPE)
        self.data, self.starts = bytearray(), []
        self.thread = threading.Thread(target=self.go_on, daemon=True)
        self.thread.start()
        wait(f"something is heard of {device}", lambda: self.data, 6)

    def go_on(self):
        while piece := self.process.stdout.read1(RATE // 100 * 8):
            self.data += piece
            self.starts.append(time.time() - len(self.data) / 8 / RATE)

    def samples(self, since=None, until=None):
        found = numpy.frombuffer(bytes(self.data[:len(self.data) // 8 * 8]), "<f4").reshape(-1, 2)
        first = lambda moment: max(0, round((moment - self.start) * RATE))
        return found[first(since) if since else 0:first(until) if until else None]

    @property
    def start(self):
        # What comes late was still made in time.
        return min(self.starts)

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.process.kill()
        self.process.wait()
        self.thread.join(3)


def sound_of(file):
    raw = film.tell("ffmpeg", "-v", "error", "-i", file, "-map", "0:a:0", "-f", "f32le", "-ac", "2", "-ar", str(RATE), "-")
    return numpy.frombuffer(raw, "<f4").reshape(-1, 2)


def loudness(samples, hertz):
    """Of this tone in each tenth of a second."""
    samples = samples.mean(axis=1) if samples.ndim == 2 else samples
    piece = RATE // 10
    whole = samples[:len(samples) // piece * piece].reshape(-1, piece)
    return 2 * abs((whole * numpy.exp(-2j * numpy.pi * hertz * numpy.arange(piece) / RATE)).mean(axis=1))


def tones_are(samples, there, not_there, low=0.15, high=0.35, share=0.8):
    """`share`: of the time that a tone has to be there. The start and the end may be without."""
    for hertz in there:
        found = loudness(samples, hertz)
        true(f"{hertz} Hz is heard: {found.round(2).tolist()}", len(found) and ((found > low) & (found < high)).mean() >= share)
    for hertz in not_there:
        found = loudness(samples, hertz)
        true(f"{hertz} Hz is not heard: {found.round(3).tolist()}", len(found) and found.max() < 0.01)


def is_quiet(what, samples):
    true(f"{what}: {len(samples)} samples, at most {abs(samples).max() if len(samples) else 0:.4f}", len(samples) and abs(samples).max() < 0.002)


def is_loud(what, samples):
    true(f"{what}: {len(samples)} samples, at most {abs(samples).max() if len(samples) else 0:.4f}", len(samples) and abs(samples).max() > 0.01)


def sound_files(kind):
    folder = CAPTURES / "Videos"
    return [file for file in folder.rglob(f"*_{kind}*") if file.is_file()] if folder.exists() else []


def head_of(kind):
    """Sides and samples a second in the file that is being written. The first bytes come after a moment."""
    head = wait(f"a file for the sound _{kind}", lambda: next((data for file in sound_files(kind) if len(data := file.read_bytes()[:46]) == 46), None), 5)
    return head[22], int.from_bytes(head[24:28], "little")


def said_in_a_card(t, sentence, seconds=12):
    wait(f"a message that says {sentence!r}", lambda: next((True for card in t.app.corner() if find_words(sentence, words(card.area))), None), seconds, 0.3)


BEEPS = [600 + 170 * n for n in range(6)]


def beeps():
    """One a second, each higher than the last."""
    at = numpy.arange(RATE // 4) / RATE
    whole = numpy.zeros((len(BEEPS) * RATE, 2))
    for n, hertz in enumerate(BEEPS):
        whole[n * RATE:n * RATE + len(at)] = (0.3 * numpy.sin(2 * numpy.pi * hertz * at))[:, None]
    return whole


def onset(samples, hertz):
    """The second at which it begins, or None."""
    one = samples.mean(axis=1) * numpy.exp(-2j * numpy.pi * hertz * numpy.arange(len(samples)) / RATE)
    sums, wide = numpy.concatenate([[0], numpy.cumsum(one)]), RATE // 50
    strong = 2 * abs(sums[wide:] - sums[:-wide]) / wide
    if not len(strong) or strong.max() < 0.1:
        return None
    return (int(numpy.argmax(strong > strong.max() / 2)) + wide / 2) / RATE


def times_of_day(file):
    """What time it was at a second of a recording of the clock."""
    shown = [(at, film.when(n)) for at, n in film.clocks(file)]

    def at_second(second):
        closest = sorted(shown, key=lambda one: abs(one[0] - second))[:5]
        return float(numpy.median([real - at for at, real in closest])) + second
    return at_second


def is_in_step(file, heard):
    """Every beep is in the video at the picture of the moment at which it was played."""
    found, real, late = sound_of(file), times_of_day(file), []
    for hertz in BEEPS:
        played, recorded = onset(heard.samples(), hertz), onset(found, hertz)
        true(f"{hertz} Hz was played and recorded: {played}, {recorded}", played is not None and recorded is not None)
        late.append(round(real(recorded) - (heard.start + played), 3))
    print("      late:", late)
    true(f"each beep within 0.15 s of its picture: {late}", max(map(abs, late)) <= 0.15)


# Cameras

COLORS = {"blue": (30, 30, 230), "pink": (230, 30, 230), "sky": (30, 230, 230), "white": (230, 230, 230)}
# From the left top, as the camera sees it. The page is never as blue as any of these.
SEES = [("blue", "pink", "sky", "white"), ("white", "sky", "pink", "blue")]
CORNERS = ["bottom right", "bottom left", "top right", "top left"]


def cameras():
    """Path and name of each, as the system has them."""
    folders = sorted(Path("/sys/class/video4linux").glob("video*")) if Path("/sys/class/video4linux").exists() else []
    return [(f"/dev/{one.name}", (one / "name").read_text().strip()) for one in folders if (one / "index").read_text().strip() == "0"]


class Feeds:
    """What the cameras see. The programs that did this before are there again at the end."""

    def __init__(self):
        self.running, self.before = {}, []

    def take_over(self):
        for folder in Path("/proc").iterdir():
            try:
                words_ = (folder / "cmdline").read_bytes().split(b"\0")[:-1] if folder.name.isdigit() else []
            except OSError:
                continue
            if words_ and Path(words_[0].decode()).name == "ffmpeg" and words_[-1].startswith(b"/dev/video") and int(folder.name) not in {one.pid for one in self.running.values()}:
                self.before.append(words_)
                os.kill(int(folder.name), signal.SIGTERM)
        if self.before:
            time.sleep(0.8)

    def ready(self, count=1):
        true(f"{count} cameras are there: {cameras()}", len(cameras()) >= count)
        if not self.running:
            self.take_over()
            atexit.register(self.end)
        for n, (path, _) in enumerate(cameras()[:2]):
            if path not in self.running or self.running[path].poll() is not None:
                self.start(path, SEES[n])

    def start(self, path, colors):
        paint = lambda name, x_, y, w, h: f"drawbox=x={x_}:y={y}:w={w}:h={h}:color=0x{'%02x%02x%02x' % COLORS.get(name, (0, 0, 0))}:t=fill"
        parts = [paint(name, 640 * (n % 2), 360 * (n // 2), 640, 360) for n, name in enumerate(colors)]
        # It blinks, so that a picture that stands still is not taken for a camera that works.
        parts.append(paint("black", 540, 260, 200, 200) + ":enable='lt(mod(t,1),0.5)'")
        how = ["ffmpeg", "-loglevel", "error", "-nostdin", "-re", "-f", "lavfi", "-i", "color=c=black:s=1280x720:r=30," + ",".join(parts), "-pix_fmt", "yuyv422", "-f", "v4l2", path]
        self.running[path] = subprocess.Popen(how)
        wait(f"{path} gives a picture", lambda: self.running[path].poll() is None and self.gives_picture(path), 12, 0.3)

    @staticmethod
    def gives_picture(path):
        try:
            return subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-f", "v4l2", "-i", path, "-frames:v", "1", "-f", "null", "-"], capture_output=True, timeout=5).returncode == 0
        except subprocess.TimeoutExpired:
            return False

    def stop(self, path):
        process = self.running.pop(path)
        process.kill()
        process.wait()
        return process

    def end(self):
        for path in list(self.running):
            self.stop(path)
        for one in self.before:
            subprocess.Popen(one, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
        self.before = []


feeds = Feeds()


@contextlib.contextmanager
def with_cameras(count=1):
    feeds.ready(count)
    try:
        yield
    finally:
        for process in feeds.running.values():
            if process.poll() is None:
                process.send_signal(signal.SIGCONT)
        if len(cameras()):
            feeds.ready()


def camera_place(w, h, corner=0, share=0.28):
    """Where FEATURES.md wants it: so much of the height, 3 % of the shorter side from the edge but at least 8, and not wider than half."""
    margin, high = max(8, round(min(w, h) * 0.03)), round(h * share)
    wide = round(high * 16 / 9)
    if wide > w // 2 - margin:
        wide = w // 2 - margin
        high = round(wide * 9 / 16)
    left = margin if "left" in CORNERS[corner] else w - margin - wide
    top = margin if "top" in CORNERS[corner] else h - margin - high
    return left, top, left + wide, top + high


def camera_in(picture):
    """Where a camera is in this picture, or None."""
    seen = picture[..., 2] > 130
    rows, columns = numpy.flatnonzero(seen.any(axis=1)), numpy.flatnonzero(seen.any(axis=0))
    return (int(columns[0]), int(rows[0]), int(columns[-1]) + 1, int(rows[-1]) + 1) if len(rows) else None


def colors_in(picture, area):
    """The four colors, from the left top."""
    left, top, right, bottom = area
    found = []
    for n in range(4):
        x_, y = left + (right - left) * (1 + 2 * (n % 2)) // 4, top + (bottom - top) * (1 + 2 * (n // 2)) // 4
        color = picture[y - 1:y + 2, x_ - 1:x_ + 2].reshape(-1, 3).mean(axis=0)
        found.append(min(COLORS, key=lambda name: abs(color - COLORS[name]).max()))
    return tuple(found)


def mirrored(colors):
    return colors[1], colors[0], colors[3], colors[2]


def camera_is(picture, wanted, sees=SEES[0]):
    near("where the camera is", camera_in(picture), wanted)
    same("what it shows, mirrored", colors_in(picture, wanted), mirrored(sees))


def filmed(t, area, seconds=2.5):
    found = film.pictures(film.short(t, area, seconds))
    if t.app.settings().get("RecordWebcam") and camera_in(found[-1]) is None:
        # These cameras need longer to begin on a busy machine. The app shows them from their first picture on.
        found = film.pictures(film.short(t, area, seconds + 8))
    return found


# What is here

@on("two", "which monitors, speakers, microphones and cameras are there")
def _(t):
    missing = []

    def look(what, act):
        try:
            act()
            print("      there:", what)
        except Exception as why:
            missing.append(f"{what}: {why}")

    look("the monitors Left and Right", lambda: same("monitors", sorted(monitors_now()), sorted(LAYOUTS["two"])))
    look("the page over both", lambda: is_page("the screen", screen(), ALL))
    look("a sound server", lambda: true("pactl info", has_server()))
    look("two speakers and two microphones", sounds_ready)
    for sink, source in (("speaker", "speaker.monitor"), ("headset", "headset.monitor"), ("voice", "microphone"), ("whisper", "second")):
        def hears():
            with Play(sink, 440, seconds=6), Listen(source) as heard:
                time.sleep(1.5)
            tones_are(heard.samples(), [440], [], share=0.5)
        look(f"{source} hears what {sink} plays", hears)
    look("two cameras", lambda: feeds.ready(2))
    for name in ("paplay", "parec", "pactl", "xrandr", "xrdb", "ffmpeg", "ffprobe"):
        look(name, lambda: true(name, shutil.which(name)))
    if missing:
        raise Fail("not a problem of OddSnap; missing here: " + " | ".join(missing))


# Choosing devices

QUICKLY = {name: value for name, value in FILM.items() if name not in ("RecordDesktopAudio", "RecordMicrophone", "RecordWebcam", "ToolHotkeys")}


def ends_with(t, pane, name, key, rows):
    """The last of the list is the last one that is wanted. `choose` then finds the others by their place, so there are no more."""
    pane.see(name, LIST).click()
    time.sleep(0.4)
    keys("end", "enter")
    settings.is_saved(t, key, rows[-1][1])
    time.sleep(0.3)


def begin(t):
    settings.begin(t, QUICKLY)
    t.page.to_front()


def shown_after_restart(t, lists):
    t.app.restart()
    pane = Pane(t, "Recording", large=False)
    for name, label in lists.items():
        pane.shows(pane.see(name, LIST), label)
    pane.close()
    t.page.to_front()


@on("one", "the microphone is chosen in the settings", "Record microphone: on or off, default off", "Microphone is off by default", "Linux: speaker monitors are not listed as microphones", "Microphones and outputs are listed on Mac and Linux too")
def _(t):
    with with_sounds():
        begin(t)
        there = [one for one in devices("sources") if not one[0].endswith(".monitor")]
        same("the microphones of this machine", {"microphone", "second"} <= {name for name, _ in there}, True)
        pane = Pane(t, "Recording", large=False)
        pane.flip("Record microphone", "RecordMicrophone", True)
        rows = [(label, name, n) for n, (name, label) in enumerate(there)]
        # The list has exactly these, so no speakers.
        ends_with(t, pane, "Microphone input device", "MicrophoneDeviceId", rows)
        chosen = next(row for row in rows if row[1] == "second")
        pane.choose("Microphone input device", "MicrophoneDeviceId", [*(row for row in rows if row != chosen), chosen])
        pane.close()
        shown_after_restart(t, {"Microphone input device": chosen[0]})
        settings.is_saved(t, "RecordMicrophone", True)
        with Play("whisper", 700), Play("voice", 1100):
            tones_are(sound_of(film.short(t, seconds=2)), [700], [1100])


@on("one", "the speakers are chosen in the settings", "Record desktop audio: on or off, default on", "Desktop sound is recorded by default", "Microphone and output device can be chosen; the system default is used first")
def _(t):
    with with_sounds():
        begin(t)
        with Play("speaker", 700), Play("headset", 1100):
            tones_are(sound_of(film.short(t, seconds=2)), [700], [1100])
        there = devices("sinks")
        pane = Pane(t, "Recording", large=False)
        pane.flip("Record desktop audio", "RecordDesktopAudio", False)
        pane.flip("Record desktop audio", "RecordDesktopAudio", True)
        rows = [(label, f"{name}.monitor", n) for n, (name, label) in enumerate(there)]
        chosen = next(row for row in rows if row[1] == "headset.monitor")
        ends_with(t, pane, "Desktop audio output device", "DesktopAudioDeviceId", rows)
        pane.choose("Desktop audio output device", "DesktopAudioDeviceId", [*(row for row in rows if row != chosen), chosen])
        pane.close()
        shown_after_restart(t, {"Desktop audio output device": chosen[0]})
        with Play("speaker", 700), Play("headset", 1100):
            tones_are(sound_of(film.short(t, seconds=2)), [1100], [700])


@on("one", "the camera is chosen in the settings", "Show camera in recordings: on or off", "Camera corner: ", "Camera size: ", "Camera placement is hidden while the camera is off", "Position and size are only shown when the camera is on",
    "Camera picture in the video; off by default")
def _(t):
    with with_cameras(2):
        begin(t)
        same("no camera at first", camera_in(filmed(t, film.AREA, 1.5)[-1]), None)
        pane = Pane(t, "Recording", large=False)
        pane.see("Camera", LIST)
        same("corner and size while it is off", [pane.visible(name, LIST) for name in ("Camera position", "Camera size")], [None, None])
        pane.flip("Show camera in recordings", "RecordWebcam", True)
        rows = [(name, path, n) for n, (path, name) in enumerate(cameras())]
        # Each of them once: the list has to be exactly this one.
        ends_with(t, pane, "Camera", "WebcamDeviceId", rows)
        pane.choose("Camera", "WebcamDeviceId", [*rows[:1], *rows[2:], rows[1]])
        pane.choose("Camera position", "WebcamPosition", [("Bottom left", 1, 1), ("Top right", 2, 2), ("Bottom right", 0, 0), ("Top left", 3, 3)], shown="Bottom right")
        pane.choose("Camera size", "WebcamSize", [("Small", 0, 0), ("Medium", 1, 1), ("Large", 2, 2)], shown="Medium")
        pane.close()
        shown_after_restart(t, {"Camera": rows[1][0], "Camera position": "Top left", "Camera size": "Large"})
        camera_is(filmed(t, (300, 250, 1300, 850))[-1], camera_place(1000, 600, 3, 0.36), SEES[1])


@on("one", "the device list comes from pactl", "Linux: the device list needs the program pactl", "No devices: \"No microphone found\"", "No outputs: \"No audio output found\"")
def _(t):
    # The first one that is found is asked. This one stands for the real one, and then for none.
    made_up = WORK / "bin" / "pactl"
    # Two, because the first one is shown as chosen already, and choosing that changes nothing.
    one = json.dumps([{"name": name, "description": says, "index": n, "state": "RUNNING", "properties": {}} for n, (name, says) in enumerate((("made_up", "Only here"), ("another", "Also here")))])
    try:
        for script, texts in ((f"#!/bin/sh\necho '{one}'\n", None), ("#!/bin/sh\nexit 1\n", ("No microphone found", "No audio output found"))):
            made_up.write_text(script, encoding="utf-8")
            made_up.chmod(0o755)
            begin(t)
            pane = Pane(t, "Recording", large=False)
            if texts is None:
                pane.choose("Microphone input device", "MicrophoneDeviceId", [("Also here", "another", 1), ("Only here", "made_up", 0)])
            else:
                for text in texts:
                    wait(text, lambda: text in t.app.text(SETTINGS), 4)
                same("lists", [pane.visible(name, LIST) for name in ("Microphone input device", "Desktop audio output device")], [None, None])
            pane.close()
    finally:
        made_up.unlink(missing_ok=True)
        t.app.wanted = None


# Recording sound

@on("one", "desktop sound", "Desktop sound is 48 kHz stereo", "Records at 48 kHz in stereo", "MP4 and MKV sound is AAC", "Linux: desktop sound is what the default speakers play", "Either can be recorded alone", settings=HEARS)
def _(t):
    with with_sounds(), Play("speaker", 440, 1000), Play("voice", 2500):
        for number in (1, 3):
            if number == 3:
                t.app.start(HEARS | {"RecordingFormat": 3})
                t.app.wanted = None
                t.page.to_front()
            film.record(t)
            head = head_of("desktop")
            time.sleep(2)
            film.stop(t)
            done = film.saved(t)
            same("sides and samples a second while it is recorded", head, (2, 48000))
            about = film.about(done)["sound"]
            same("the sound in the video", (about["codec_name"], about["channels"], about["sample_rate"]), ("aac", 2, "48000"))
            found = sound_of(done)
            tones_are(found[:, 0], [440], [1000, 2500])
            tones_are(found[:, 1], [1000], [440, 2500])


@on("one", "a microphone alone", "Microphone is 48 kHz mono", "Microphone list, default is the system's microphone", settings=SPEAKS)
def _(t):
    with with_sounds(), Play("speaker", 440), Play("voice", 900), Play("whisper", 1700):
        film.record(t)
        head = head_of("mic")
        same("a file for desktop sound", sound_files("desktop"), [])
        time.sleep(2)
        film.stop(t)
        same("sides and samples a second", head, (1, 48000))
        tones_are(sound_of(film.saved(t)), [900], [440, 1700])


@on("one", "desktop sound and microphone together", "Both together are mixed at full loudness, with peaks held back", settings=HEARS | {"RecordMicrophone": True})
def _(t):
    with with_sounds():
        with Play("speaker", 440), Play("voice", 900):
            tones_are(sound_of(film.short(t, seconds=2)), [440, 900], [])
        with Play("speaker", 440, loud=0.9), Play("voice", 900, loud=0.9):
            found = sound_of(film.short(t, seconds=2))
        true(f"the loudest is {abs(found).max():.2f}", 0.85 < abs(found).max() < 1.1)


@on("one", "sound in a WebM", "WebM sound is Opus", settings=HEARS | {"RecordingFormat": 2})
def _(t):
    with with_sounds(), Play("speaker", 440):
        file = film.short(t, seconds=2)
        same("the sound in the video", film.about(file)["sound"]["codec_name"], "opus")
        tones_are(sound_of(file), [440], [])


@on("one", "sound is added after Stop, and its files go away", "Sound is added to the video after Stop", "Discard also deletes temporary sound files", settings=HEARS | {"RecordMicrophone": True})
def _(t):
    with with_sounds(), Play("speaker", 440):
        film.record(t)
        same("files of sound while it records", (len(sound_files("desktop")), len(sound_files("mic"))), (1, 1))
        film.stop(t)
        file = film.saved(t)
        true("the video has it", film.about(file)["sound"])
        same("what is in the folder", film.videos(), [file.name])
        film.record(t)
        same("files of sound again", (len(sound_files("desktop")), len(sound_files("mic"))), (1, 1))
        t.app.press("Discard")
        wait("only the first video is left", lambda: film.videos() == [file.name], 8)


@on("one", "other speakers and another microphone become the usual ones", "Default device follows the system", "Without a chosen device it uses the default", settings=HEARS | {"RecordMicrophone": True})
def _(t):
    # The tones begin anew, because one that plays into the usual speakers goes along to the next ones.
    playing = lambda: [Play("speaker", 440), Play("headset", 900), Play("voice", 1700), Play("whisper", 2600)]

    def heard():
        tones = playing()
        try:
            return sound_of(film.short(t, seconds=2))
        finally:
            for tone in tones:
                tone.__exit__()

    with with_sounds():
        tones_are(heard(), [440, 1700], [900, 2600])
        pactl("set-default-sink", "headset")
        pactl("set-default-source", "second")
        time.sleep(0.5)
        tones_are(heard(), [900, 2600], [440, 1700])


for _name, _sink, _settings, _covers in (("desktop sound", "speaker", HEARS, ("Sound stays in step within 150 ms",)), ("the microphone", "voice", SPEAKS, ())):
    @on("one", f"{_name} is in step with the picture", *_covers, settings=_settings)
    def _(t, sink=_sink):
        with with_sounds(), Clock(t), Listen(f"{sink}.monitor") as heard:
            film.record(t, film.CLOCK)
            with Play(sink, samples=beeps()):
                time.sleep(len(BEEPS))
            film.stop(t)
            is_in_step(film.saved(t), heard)


@on("one", "no sound of a pause is recorded", "Paused time is cut out, with no gap in picture or sound", settings=HEARS)
def _(t):
    with with_sounds(), Clock(t), Listen() as heard:
        with Play("speaker", 440):
            film.record(t, film.CLOCK)
            time.sleep(1.5)
            t.app.press("Pause")
            t.app.part("Resume")
            time.sleep(0.4)
            with Play("speaker", 3000, seconds=1.5):
                time.sleep(2)
            paused = time.time()
            t.app.press("Resume")
            time.sleep(2)
        # What comes later belongs to the pictures of then.
        with Play("speaker", samples=beeps()):
            time.sleep(len(BEEPS))
        film.stop(t)
        file = film.saved(t)
        found = sound_of(file)
        tones_are(found, [], [3000])
        # Up to where the steady tone ended, there is no gap in it.
        steady = loudness(found, 440)
        last = int(numpy.flatnonzero(steady > 0.15)[-1])
        # Where the two parts meet, the waves of the tone do not fit, which makes one tenth of a second weaker.
        true(f"no gap in the tone: {steady[:last].round(2).tolist()}", (steady[3:last] <= 0.15).sum() <= 1)
        shown = film.clocks(file)
        steps = [film.when(b[1]) - film.when(a[1]) for a, b in zip(shown, shown[1:])]
        true(f"the pause is one jump of the clock: {max(steps):.2f} s", max(steps) > 2 and sorted(steps)[-2] < 0.6)
        true("it is before what was recorded after the pause", film.when(shown[steps.index(max(steps)) + 1][1]) > paused - 0.6)
        is_in_step(file, heard)


@on("one", "OddSnap is heard when a recording starts and stops", "Start sound plays", "Stop sound plays", settings=FILM | {"MuteSounds": False})
def _(t):
    with with_sounds(), Listen() as heard:
        time.sleep(0.5)
        began = time.time()
        film.record(t)
        time.sleep(1.5)
        is_loud("the start", heard.samples(began))
        ended = time.time()
        is_quiet("then nothing", heard.samples(ended - 0.4, ended))
        film.stop(t)
        time.sleep(1.2)
        is_loud("the end", heard.samples(ended))
        film.saved(t)


@on("one", "OddSnap is not heard while desktop sound is recorded", "Recording does not contain its own start sound", "OddSnap makes no sounds while desktop sound is recorded", settings=HEARS | {"MuteSounds": False})
def _(t):
    with with_sounds(), Listen() as heard:
        before = time.time()
        t.app.run("fullscreen")
        t.file()
        time.sleep(1.5)
        is_loud("a capture before it", heard.samples(before))
        t.app.calm()
        t.page.to_front()
        copy()
        time.sleep(1)
        began = time.time()
        film.record(t)
        t.app.run("fullscreen")
        time.sleep(1.5)
        ended = time.time()
        is_quiet("what the speakers played while it was recorded", heard.samples(began, ended))
        copy()
        film.stop(t)
        is_quiet("the sound of the video", sound_of(film.saved(t)))


# Sound that fails

def goes_on(t, seconds=2.5):
    """The clock of a recording that goes on. Gives when that was."""
    time.sleep(seconds)
    true("it still records", film.bar(t.app))
    return time.time()


def shows_the_end(file, ended):
    last = film.when(film.clocks(file)[-1][1])
    true(f"the video goes on to the end: {ended - last:.2f} s before it", abs(ended - last) < 0.7)


for _name, _device, _default, _settings, _sentence in (
        ("the speakers", "headset", "speaker", HEARS | {"DesktopAudioDeviceId": "headset.monitor"}, "Desktop audio could not be written"),
        ("the microphone", "second", "voice", SPEAKS | {"MicrophoneDeviceId": "second"}, "Microphone audio could not be written")):
    @on("one", f"{_name} go away while they are recorded" if _device == "headset" else f"{_name} goes away while it is recorded", settings=_settings, errors=True)
    def _(t, device=_device, default=_default, sentence=_sentence):
        with with_sounds(), Clock(t), Play({"second": "whisper"}.get(device, device), 700):
            film.record(t, film.CLOCK)
            time.sleep(1.5)
            pactl("unload-module", modules()[device][0])
            # The sound server may give it the usual device instead. When it does not, there has to be a message.
            with Play(default, 1300):
                ended = goes_on(t)
                try:
                    said_in_a_card(t, sentence, 3)
                    is_said = True
                except Fail:
                    is_said = False
                ended = goes_on(t, 0.5)
                film.stop(t)
            file = film.saved(t)
            shows_the_end(file, ended)
            found = sound_of(file)
            true("what was heard before is kept", (loudness(found, 700) > 0.15).sum() >= 10)
            goes_with_another = (loudness(found, 1300) > 0.1).sum() >= 10
            true(f"a message ({is_said}), or the sound of the usual device ({goes_with_another})", is_said or goes_with_another)


for _name, _sink, _settings, _sentence, _covers in (
        ("desktop sound", "speaker", HEARS, "Desktop audio could not be written", "If desktop sound fails, the recording goes on and a message says so"),
        ("the microphone", "voice", SPEAKS, "Microphone audio could not be written", "If the microphone fails, the recording goes on and a message says so")):
    @on("one", f"{_name} fails while it is recorded", _covers, settings=_settings, errors=True)
    def _(t, sink=_sink, sentence=_sentence):
        with with_sounds(), Clock(t), Play(sink, 700):
            film.record(t, film.CLOCK)
            time.sleep(2)
            subprocess.run(["pkill", "-x", "pipewire-pulse"], check=True)
            said_in_a_card(t, sentence)
            ended = goes_on(t, 1)
            film.stop(t)
            file = film.saved(t)
            shows_the_end(file, ended)
            true("what was heard before is kept", (loudness(sound_of(file), 700) > 0.15).sum() >= 10)


# The camera in a recording

LARGE = (300, 250, 1300, 850)

for _corner, _covers in enumerate((("No camera chosen, or it is gone: the first one is used", "Four corners; bottom right by default", "Medium by default", "Mirrored, like a mirror", "Rounded corners"), (), (), ())):
    @on("one", f"the camera at the {CORNERS[_corner]}", *_covers, settings=CAMERA | ({"WebcamPosition": _corner} if _corner else {}))
    def _(t, corner=_corner):
        with with_cameras():
            picture = filmed(t, LARGE)[-1].astype(int)
            wanted = camera_place(1000, 600, corner)
            camera_is(picture, wanted)
            left, top, right, bottom = wanted
            blue = picture[..., 2]
            for x_, y in ((left, top), (right - 3, top), (left, bottom - 3), (right - 3, bottom - 3)):
                true(f"the corner at {x_}, {y} is the page", blue[y:y + 3, x_:x_ + 3].mean() < 100)
            # The curve is 8 % of the shorter side, so here it is straight.
            for x_, y in ((left + 20, top + 2), (left + 2, top + 20), (right - 21, bottom - 3), (right - 3, bottom - 21)):
                true(f"the edge at {x_}, {y} is the camera", blue[y, x_] > 130)


for _number, _name, _share in ((0, "small", 0.20), (2, "large", 0.36)):
    @on("one", f"a {_name} camera", *(("Small, medium or large: 20, 28 or 36 % of the video height",) if _number else ()), settings=CAMERA | {"WebcamSize": _number})
    def _(t, share=_share):
        with with_cameras():
            camera_is(filmed(t, LARGE)[-1], camera_place(1000, 600, 0, share))


@on("one", "the camera in narrow and in small recordings", "Never wider than half the video", "Keeps a margin of 3 % of the shorter side, at least 8 pixels", settings=CAMERA)
def _(t):
    with with_cameras():
        for area in ((300, 200, 600, 900), (300, 200, 540, 360)):
            w, h = area[2] - area[0], area[3] - area[1]
            found = filmed(t, area)[-1]
            camera_is(found, camera_place(w, h))
            left, top, right, bottom = camera_in(found)
            true(f"{right - left} of {w} wide", right - left <= w / 2)
        near("the margin of a small one", (w - right, h - bottom), (8, 8), 1)


@on("one", "a chosen camera, and one that is gone", "When the chosen camera is gone, the first one is used", "Camera list falls back to the first camera", settings=CAMERA)
def _(t):
    with with_cameras(2):
        for path, sees in ((cameras()[1][0], SEES[1]), ("/dev/video99", SEES[0])):
            t.app.start(CAMERA | {"WebcamDeviceId": path})
            t.app.wanted = None
            t.page.to_front()
            camera_is(filmed(t, LARGE)[-1], camera_place(1000, 600), sees)
        pane = Pane(t, "Recording", large=False)
        pane.shows(pane.see("Camera", LIST), cameras()[0][1])
        pane.close()


@on("one", "the camera moves, and how it is read", "Camera is read through FFmpeg, 1280×720 at 30 frames", "Camera picture is 1280 by 720 at 30 frames", settings=CAMERA)
def _(t):
    with with_cameras():
        film.record(t, LARGE)
        path = cameras()[0][0].encode()
        readers = []
        for file in Path("/proc").glob("[0-9]*/cmdline"):
            with contextlib.suppress(OSError):
                said = file.read_bytes().split(b"\0")
                if path in said and b"rawvideo" in said:
                    readers.append(b" ".join(said).decode())
        time.sleep(2.5)
        film.stop(t)
        found = film.pictures(film.saved(t))
        same("programs that read the camera", len(readers), 1)
        true(f"how it is read: {readers[0]}", "ffmpeg" in readers[0] and "1280:720" in readers[0] and "-r 30" in readers[0])
        left, top, right, bottom = camera_place(1000, 600)
        middle = found[:, (top + bottom) // 2, (left + right) // 2].astype(int).mean(axis=-1)
        turns = int((abs(numpy.diff((middle > 110).astype(int))) > 0).sum())
        true(f"it blinks twice a second: {turns} changes in {len(found) / 30:.1f} s", abs(turns - len(found) / 15) <= 2)


@on("one", "a camera that is late", "Recording does not wait for the camera; it appears when ready", settings=CAMERA)
def _(t):
    with with_cameras():
        feed = feeds.running[cameras()[0][0]]
        feed.send_signal(signal.SIGSTOP)
        time.sleep(0.5)
        film.record(t, LARGE)
        time.sleep(1)
        feed.send_signal(signal.SIGCONT)
        time.sleep(3)
        film.stop(t)
        seen = [camera_in(picture) is not None for picture in film.pictures(film.saved(t))]
        first = seen.index(True) if True in seen else None
        print("      the camera comes with picture", first, "of", len(seen))
        true("it is there at last", seen[-1])
        true(f"it records before the camera comes: {first} pictures", first >= 15)


@on("one", "a camera that stops in the middle", "A camera that stops does not end the recording", settings=CAMERA, errors=True)
def _(t):
    with with_cameras(), Clock(t):
        area = 600, 300, 1300, 700
        film.record(t, area)
        time.sleep(2)
        feeds.stop(cameras()[0][0])
        ended = goes_on(t, 3)
        film.stop(t)
        found = film.pictures(film.saved(t))
        true("the camera was there", camera_in(found[45]))
        left, top, right, bottom = (n - area[i % 2] for i, n in enumerate(film.CLOCK))
        told = [film.told(picture[top:bottom, left:right]) for picture in found]
        last = film.when(next(n for n in reversed(told) if n is not None))
        true(f"the video goes on to the end: {ended - last:.2f} s before it", abs(ended - last) < 0.7)


@on("one", "a camera that cannot start", "Camera fails: \"The camera could not start.", settings=CAMERA, errors=True)
def _(t):
    with with_cameras():
        # There is a camera, but nothing comes from it, as when another program has it.
        feeds.stop(cameras()[0][0])
        film.record(t, LARGE)
        said_in_a_card(t, "The camera could not start. The recording goes on without it.")
        true("it still records", film.bar(t.app))
        film.stop(t)
        same("a camera in the video", camera_in(film.pictures(film.saved(t))[-1]), None)


@on("one", "no camera at all", "Settings say \"No camera found.\" when there is none", "Says \"No camera was found.\" without one", settings=CAMERA, errors=True)
def _(t):
    module = os.environ.get("CAMERA_KO")
    true("CAMERA_KO says where v4l2loopback.ko is, to take the cameras away", module and Path(module).exists())
    feeds.ready()
    how = Path("/sys/module/v4l2loopback/parameters")
    before = cameras()
    for path in list(feeds.running):
        feeds.stop(path)
    try:
        subprocess.run(["sudo", "rmmod", "v4l2loopback"], check=True, timeout=20)
        wait("no cameras", lambda: not cameras() and not how.exists())
        film.record(t, LARGE)
        said_in_a_card(t, "The camera could not start. The recording goes on without it.")
        true("why is written down", "No camera was found." in t.new_log())
        film.stop(t)
        film.saved(t)
        t.app.calm()
        pane = Pane(t, "Recording", large=False)
        wait("No camera found.", lambda: "No camera found." in t.app.text(SETTINGS), 4)
        pane.close()
    finally:
        if not cameras():
            labels = ",".join(name for _, name in before)
            subprocess.run(["sudo", "insmod", module, f"devices={len(before)}", f"exclusive_caps={','.join('1' * len(before))}", f"card_label={labels}"], check=True, timeout=20)
            wait("the cameras are back", lambda: len(cameras()) == len(before))
            time.sleep(1)
            subprocess.run(["sudo", "chmod", "a+rw", *(path for path, _ in cameras())], check=True)
        feeds.ready()


# Captures on two monitors

@on("two", "an area on the second monitor and one across both", "Covers all monitors by default", "The capture screen can cover all monitors", "Linux: it covers the panels, on several monitors too", settings=QUIET)
def _(t):
    for n, area in enumerate(((1900, 300, 2400, 700), (1350, 200, 1950, 800), (100, 100, 2700, 900))):
        capture(t)
        t.take(area)
        is_page("the capture", t.picture(count=n + 1), area)
        # Its preview would be in the next one.
        t.app.calm()
        t.page.to_front()


for _name, _monitor in (("left", LEFT), ("right", RIGHT)):
    @on("two", f"only the {_name} monitor is covered", *(("Dragging to the last pixel of a monitor includes that last row and column",) if _name == "right" else ()), settings=ALONE)
    def _(t, monitor=_monitor):
        move(*middle_of(monitor))
        capture(t, monitor)
        other = RIGHT if monitor == LEFT else LEFT
        same("what the other one shows", light((other[0] + 200, 300, other[2] - 200, 700)), 1)
        area = monitor[0] + 100, 200, monitor[2], monitor[3]
        drag(area[0], area[1], area[2] - 1, area[3] - 1)
        no_cover(t)
        is_page("up to the last pixel", t.picture(), area)


@on("two", "all monitors or one is chosen in the settings", "Select across all monitors: on or off, default on", "With that setting off, only the monitor with the pointer is covered")
def _(t):
    settings.begin(t, QUIET)
    pane = Pane(t, "Capture", large=False)
    pane.flip("Select across all monitors", "OverlayCaptureAllMonitors", False)
    pane.close()
    t.page.to_front()
    for monitor in (RIGHT, LEFT):
        move(*middle_of(monitor))
        capture(t, monitor)
        keys("esc")
        no_cover(t)


@on("two", "a capture of everything", "Takes all monitors in one picture", settings=QUIET)
def _(t):
    for n, monitor in enumerate((LEFT, RIGHT)):
        move(*middle_of(monitor))
        t.app.run("fullscreen")
        is_page("the capture", t.picture(count=n + 1), ALL)
        t.app.calm()


@on("two", "everything from the bar on one monitor", "A frozen single monitor is put into a new picture of the whole desktop", settings=ALONE)
def _(t):
    move(*middle_of(RIGHT))
    capture(t, RIGHT)
    tool("Fullscreen capture", RIGHT)
    no_cover(t)
    is_page("the capture", t.picture(), ALL)


@on("uneven", "what is beside a smaller monitor is black", "X11: parts outside the monitors are black", settings=QUIET)
def _(t):
    t.app.run("fullscreen")
    found = pixels(t.picture())
    wanted = pattern(ALL)
    wanted[:LOW[1], LOW[0]:] = 0
    wanted[LOW[3]:, LOW[0]:] = 0
    same("the size", found.shape, wanted.shape)
    for name, area in (("the left monitor", LEFT), ("above the right one", (1600, 0, W, 150)), ("the right one", LOW), ("below it", (1600, 850, W, H))):
        left, top, right, bottom = area
        same(f"wrong pixels in {name}", int((found[top:bottom, left:right] != wanted[top:bottom, left:right]).any(axis=-1).sum()), 0)


@on("uneven", "an area that is partly beside a smaller monitor", settings=QUIET)
def _(t):
    capture(t)
    t.take((1500, 50, 1900, 400))
    found, wanted = pixels(t.picture()), pattern((1500, 50, 1900, 400))
    wanted[:100, 100:] = 0
    same("the size", found.shape, wanted.shape)
    same("wrong pixels", int((found != wanted).any(axis=-1).sum()), 0)


@on("two", "a window on the second monitor and one across both", settings=QUIET)
def _(t):
    for n, (w, h, left, top) in enumerate(((500, 400, 1900, 350), (600, 400, 1300, 300))):
        with Page("plain", f"Window {n}", "#c83214", f"{w}x{h}+{left}+{top}") as one:
            one.to_front()
            time.sleep(0.4)
            t.app.run("window")
            found = t.picture(count=n + 1)
            box = true("the window is in the capture", box_of(found, (200, 50, 20), 0))
            same("its size", (box[2] - box[0], box[3] - box[1]), (w, h))
        t.app.calm()


@on("two", "the bar is where the pointer is", "On the monitor with the pointer (Helpers/ToolbarLayout", "It follows the pointer to another monitor", settings=QUIET)
def _(t):
    move(2200, 700)
    capture(t)
    bar_is_on(RIGHT, [LEFT])
    move(1700, 700), move(1500, 700), move(700, 700)
    time.sleep(0.5)
    bar_is_on(LEFT, [RIGHT])
    move(2200, 700), move(2201, 700)
    time.sleep(0.5)
    bar_is_on(RIGHT, [LEFT])
    # It works there too.
    tool("Freeform select", RIGHT)
    keys("esc")


@on("uneven", "the bar on a monitor that begins lower", settings=ALONE)
def _(t):
    move(*middle_of(LOW))
    capture(t, LOW)
    bar_is_on(LOW)
    keys("esc")


def quick_toolbar(t):
    t.app.run("toolbar")
    found = wait("the quick toolbar", lambda: next((one for one in t.app.small_ones() if one.size[0] > 150), None))
    time.sleep(0.4)
    return look_now(found.handle).area


@on("uneven", "the quick toolbar is where the pointer is", "It opens at the top middle of the monitor with the mouse, 12 px down", settings=QUIET)
def _(t):
    for monitor in (LOW, LEFT):
        move(*middle_of(monitor))
        area = quick_toolbar(t)
        near("its middle and its top", ((area[0] + area[2]) / 2, area[1]), ((monitor[0] + monitor[2]) / 2, monitor[1] + 12))
        keys("esc")
        wait("it is closed", lambda: not t.app.windows())


@on("uneven", "previews and messages are where the pointer is", settings=QUIET)
def _(t):
    for n, monitor in enumerate((LOW, LEFT)):
        move(*middle_of(monitor))
        t.app.run("fullscreen")
        t.file(count=n + 1)
        found = t.app.preview()
        time.sleep(0.3)
        near("the corner of the preview", look_now(found.handle).area[2:], (monitor[2] - 8, monitor[3] - 8), 3)
        t.app.calm()
        move(*middle_of(monitor))
        t.app.run("last")
        t.app.message("No previous region")
        near("the corner of the message", t.app.corner()[-1].area[2:], (monitor[2] - 8, monitor[3] - 8), 3)
        t.app.calm()


@on("two", "the color picker on the second monitor", settings=QUIET)
def _(t):
    move(2200, 700)
    capture(t)
    tool("Color picker", RIGHT)
    for at in ((2300, 600), (2301, 600)):
        move(*at)
    time.sleep(0.4)
    lens = changed((2304, 604, 2500, 800), share=0.04)
    # The code of the color is below it.
    near("the width of the lens", (lens[2] - lens[0],), (114,), 4)
    click(2301, 600)
    no_cover(t)
    wanted = "%02x%02x%02x" % tuple(pattern((2301, 600, 2302, 601))[0, 0])
    wait(f"{wanted} is copied", lambda: bare(copied_text() or "") == wanted)


@on("two", "pins on the second monitor", "Opens in the middle of the screen with the mouse", settings=QUIET)
def _(t):
    y, x_ = numpy.mgrid[0:240, 0:400]
    picture = Image.fromarray(numpy.stack([255 - (x_ >> 1), 255 - y, (x_ ^ y) & 127], axis=-1).astype("uint8"))
    file = place(picture)
    for monitor in (RIGHT, LEFT):
        move(monitor[0] + 100, 900)
        t.app.run("pin", file)
        pin = t.app.window("Pinned capture")
        near("its middle", pin.middle, middle_of(monitor))
        inside = lambda: screen(look_now(pin.handle).area).crop((10, 10, 390, 230))
        true("every pixel", is_like(inside(), picture.crop((10, 10, 390, 230)), 0))
        # To the other monitor and as sharp as before.
        other = LEFT if monitor == RIGHT else RIGHT
        drag(*pin.middle, *middle_of(other), steps=30)
        move(monitor[0] + 100, 900)
        time.sleep(0.4)
        near("where it was dragged", look_now(pin.handle).middle, middle_of(other), 3)
        true("every pixel there", is_like(inside(), picture.crop((10, 10, 390, 230)), 0))
        click(*middle_of(other))
        keys("esc")
        t.app.no_window("Pinned capture")


for _title, _open in ((SETTINGS, lambda t: t.app.run("settings")), (EDITOR, lambda t: t.app.run("open", place(plain((500, 300), "#c83214")))), (RECENT, lambda t: t.app.run("recent"))):
    @on("two", f"where the window {_title} opens", *(("A window opens in the middle of the monitor with the mouse",) if _title == SETTINGS else ()), settings=QUIET)
    def _(t, title=_title, open_it=_open):
        if title == RECENT:
            # So that there is something in it.
            t.app.run("fullscreen")
            t.file()
            t.app.calm()
        for monitor in (RIGHT, LEFT):
            move(monitor[0] + 60, 940)
            open_it(t)
            t.app.window(title, 15)
            time.sleep(1)
            found = t.app.window(title)
            # The frame of the window manager is above it.
            if title == RECENT:
                near("its corner at the top right", (found.area[2], found.area[1]), (monitor[2] - 12, monitor[1] + 34), 24)
            else:
                near("its middle", found.middle, middle_of(monitor), 20)
            found.close()
            t.app.no_window(title)


# Monitors that come and go

REGION = {"LastCaptureRegionX": 1400, "LastCaptureRegionY": 300, "LastCaptureRegionWidth": 500, "LastCaptureRegionHeight": 200}


@on("two", "the last region when a monitor is gone", "It is cut to the monitors that are there now", "Fully off-screen counts as none", settings=QUIET | REGION)
def _(t):
    t.app.run("last")
    is_page("with both", t.picture(), (1400, 300, 1900, 500))
    t.app.calm()
    with laid_out("left"):
        t.app.run("last")
        is_page("with the left one", t.picture(count=2), (1400, 300, 1600, 500))
        t.app.start(QUIET | REGION | {"LastCaptureRegionX": 2000})
        t.app.wanted = None
        t.app.run("last")
        t.app.message("No previous region")
        same("captures", len(t.files()), 2)


@on("left", "a monitor is added and removed", "A monitor that is added or removed is noticed", settings=QUIET)
def _(t):
    move(2200, 700)
    left = quick_toolbar(t)
    near("without the right one it is on the left one", ((left[0] + left[2]) / 2, left[1]), (800, 12))
    keys("esc")
    wait("it is closed", lambda: not t.app.windows())
    with laid_out("two"):
        area = quick_toolbar(t)
        near("on the new one", ((area[0] + area[2]) / 2, area[1]), (2200, 12))
        keys("esc")
        wait("it is closed", lambda: not t.app.windows())
    area = quick_toolbar(t)
    near("and back", ((area[0] + area[2]) / 2, area[1]), (800, 12))
    keys("esc")


@on("left", "the capture screen after a monitor was added", settings=QUIET)
def _(t):
    capture(t, LEFT)
    keys("esc")
    no_cover(t)
    with laid_out("two"):
        capture(t)
        t.take((1900, 300, 2400, 700))
        is_page("an area on the new one", t.picture(), (1900, 300, 2400, 700))


@on("two", "a preview goes along when its monitor is removed", settings=QUIET)
def _(t):
    move(2200, 700)
    t.app.run("fullscreen")
    t.file()
    preview = t.app.preview()
    move(700, 700)
    with laid_out("left"):
        time.sleep(0.5)
        near("the corner of the preview", look_now(preview.handle).area[2:], (LEFT[2] - 8, LEFT[3] - 8), 3)
    t.app.calm()


@on("two", "a capture screen that is open when a monitor is removed", settings=ALONE)
def _(t):
    capture(t, LEFT)
    with laid_out("left"):
        no_cover(t)
        capture(t, LEFT)
        t.take((300, 300, 700, 600))
        is_page("the next one", t.picture(), (300, 300, 700, 600))


# Recording on two monitors

def is_film_of(what, picture, area):
    """As the page is there, apart from what the codec changes at sharp edges."""
    wanted = pattern(area)
    same(f"{what}: its size", picture.shape, wanted.shape)
    off = abs(picture.astype(int) - wanted)
    true(f"{what}: {off.mean():.1f} off, half of it at most {numpy.median(off):.0f}", numpy.median(off) <= 3 and off.mean() < 12)


@on("two", "a recording on the second monitor", "Bar sits top middle of the monitor with the mouse", "Other monitors are not darkened", "Rest of the monitor is darkened", settings=FILM)
def _(t):
    area = 1900, 300, 2540, 660
    move(2200, 800)
    choose_area(t)
    bar_is_on(RIGHT, [LEFT])
    keys("esc")
    no_cover(t)
    with see_through():
        film.record(t, area)
        true(f"{light((1700, 800, 2700, 950)):.2f} of the light beside it", light((1700, 800, 2700, 950)) < 0.85)
        same("the light on the other one", light((0, 0, 1590, H)), 1)
        film.stop(t)
        is_film_of("the first picture", film.first(film.saved(t)), area)
        t.app.calm()


@on("two", "a recording across both monitors", settings=FILM)
def _(t):
    area = 1300, 300, 1940, 660
    with see_through():
        film.record(t, area)
        for beside in ((100, 800, 1200, 950), (2100, 800, 2700, 950)):
            true(f"{light(beside):.2f} of the light at {beside}", light(beside) < 0.85)
        film.stop(t)
        is_film_of("the first picture", film.first(film.saved(t)), area)
        t.app.calm()


@on("two", "the bar of a recording is dragged to the other monitor", "It can be dragged, also to another monitor", settings=FILM)
def _(t):
    film.record(t, (600, 400, 1000, 640))
    left, top, right, bottom = film.bar(t.app).area
    drag(left + 8, (top + bottom) // 2, 2208, 520, steps=30)
    time.sleep(0.3)
    near("where it is", film.bar(t.app).area[:2], (2200, 520 - (bottom - top) // 2), 2)
    # Not over the edge of that one.
    now = film.bar(t.app).area
    drag(now[0] + 8, (now[1] + now[3]) // 2, W - 5, 990, steps=20)
    time.sleep(0.3)
    now = film.bar(t.app).area
    true(f"it stays on the monitor: {now}", now[0] >= RIGHT[0] and now[2] <= W and now[3] <= H)
    t.app.press("Pause")
    t.app.part("Resume")
    t.app.press("Stop")
    film.saved(t)


@on("two", "a scrolling capture on the second monitor", "Shows \"Drag to select scrolling area\" at the top of the monitor with the pointer", "The monitor around the area gets dark, others stay as they are", settings=FILM)
def _(t):
    view = 1850, 200, 2550, 700
    with see_through(), Scroller(t) as page:
        window = wait("the page that scrolls", lambda: next((one for one in windows_of() if one.title == str(WORK / "page.png")), None))
        resize(window.handle, view[0], view[1], 700, 500)
        same("where the page that scrolls is", look_now(window.handle).area, view)
        move(2200, 850)
        t.app.run("scroll")
        cover(t)
        same("what is at the top of the left one", changed(strip(LEFT)), None)
        said = words(wait("something at the top", lambda: changed(strip(RIGHT))))
        true(f"what it says: {[word for word, _ in said]}", find_words("Drag to select scrolling area", said))
        keys("esc")
        no_cover(t)
        scroll(t, view)
        true(f"{light((1650, 800, 2750, 950)):.2f} of the light beside it", light((1650, 800, 2750, 950)) < 0.85)
        same("the light on the other one", light((0, 0, 1590, H)), 1)
        for _ in range(5):
            wheel(-1)
            time.sleep(0.3)
        keys("enter")
        film.same_page(t.picture(seconds=20), page.expected(0, 600))
        t.app.calm()


# Scaling. X has one number for the whole screen, so every monitor has the same.

@contextlib.contextmanager
def dots(number):
    """What a person sets as the scaling: 96 is 100 %."""
    before = subprocess.run(["xrdb", "-query"], capture_output=True, text=True, timeout=10).stdout
    try:
        subprocess.run(["xrdb", "-merge"], input=f"Xft.dpi: {number}\n", text=True, check=True, timeout=10)
        time.sleep(0.8)
        yield
    finally:
        if before.strip():
            subprocess.run(["xrdb", "-load"], input=before, text=True, check=True, timeout=10)
        else:
            # Nothing at all says nothing to anyone who waits for a change.
            subprocess.run(["xrdb", "-load"], input="Xft.dpi: 96\n", text=True, check=True, timeout=10)
        time.sleep(0.5)


def bar_wide(top, high):
    keys("alt+shift+s")
    time.sleep(0.8)
    found = wait("the bar", lambda: changed((0, 4, W, high)), 4)
    near("its middle and its top", ((found[0] + found[2]) / 2, found[1]), (W / 2, top), 8)
    keys("esc")
    time.sleep(0.4)
    return found[2] - found[0]


@on("one", "the bar at every scaling", "The bar is as large as the monitor it is on wants", settings=QUIET)
def _(t):
    usual = bar_wide(16, 70)
    near("at 100 %", (usual,), (692,), 8)
    for number in (144, 192):
        with dots(number):
            scale = number / 96
            near(f"at {scale:.0%}, changed while it runs", (bar_wide(round(16 * scale), round(70 * scale)) / scale,), (usual,), 6)
            t.app.start(QUIET)
            t.app.wanted = None
            t.page.to_front()
            near(f"at {scale:.0%} from the start", (bar_wide(round(16 * scale), round(70 * scale)) / scale,), (usual,), 6)


@on("one", "the lens at 200 %", "The lens is 112 px wide, times the scaling", settings=QUIET | {"ShowCaptureMagnifier": True})
def _(t):
    for number, wanted in ((96, 114), (192, 226)):
        with dots(number):
            capture(t)
            move(1000, 500), move(1001, 500)
            time.sleep(0.4)
            lens = true("a lens", changed((1006, 506, 1400, 900), share=0.04))
            near(f"its size at {number / 96:.0%}", (lens[2] - lens[0], lens[3] - lens[1]), (wanted, wanted), 6)
            keys("esc")
            no_cover(t)


@on("one", "a preview when the scaling changes", "It moves to the right spot again when the scaling of the screen changes", settings=QUIET)
def _(t):
    t.app.run("fullscreen")
    t.file()
    preview = t.app.preview()
    time.sleep(0.3)
    before = look_now(preview.handle)
    near("its corner", before.area[2:], (W - 8, H - 8), 2)
    with dots(192):
        now = wait("it is larger", lambda: (lambda one: one if one.size[0] > before.size[0] * 1.5 else None)(look_now(preview.handle)), 4)
        near("its corner at 200 %", now.area[2:], (W - 16, H - 16), 3)
        near("its size at 200 %", (now.size[0] / 2,), (before.size[0],), 3)
    wait("it is as before", lambda: all(abs(a - b) <= 2 for a, b in zip(look_now(preview.handle).area, before.area)), 4)


@on("one", "captures have real pixels at 200 %", settings=QUIET)
def _(t):
    with dots(192):
        t.app.stop()
        # The variable of GTK as well, as GNOME sets it.
        t.app.launch(GDK_SCALE="2")
        t.app.wanted = None
        t.page.to_front()
        area = 500, 400, 1100, 800
        capture(t)
        t.take(area)
        is_page("the capture", t.picture(), area)
