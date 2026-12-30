"""What OddSnap gets later: updates, news, FFmpeg, Python and the translators. And its commands, its logs, how it starts, and
what stays when it is removed.

Nothing here comes from the internet. `World` of the uploads answers for GitHub and the others. Python, pkexec, the package
managers and FFmpeg are one small program with many names, first in the PATH, that asks this file what to say. An AppImage is
the program in a folder like the one of a mounted image, with an updater that is made here. The environments of Python are
real, only their packages are made up.
"""
import contextlib
import getpass
import importlib.util
import itertools
import platform
import socket
import zipfile

import base
from base import *

# Its helpers, without its checks.
_count = len(CHECKS)
_about = importlib.util.spec_from_file_location("own_more_uploads", HERE / "part_more_uploads.py")
U = importlib.util.module_from_spec(_about)
_about.loader.exec_module(U)
del CHECKS[_count:]
H, S, World, says = U.H, U.S, U.World, U.says
B = H.private("more_setup").B
PYPI = "files.pythonhosted.org"
if PYPI not in U.more.OTHERS:
    U.more.OTHERS.append(PYPI)

PROCESSOR = "arm64" if platform.machine() == "aarch64" else "x64"
NEXT = "0.12.0"
FEED = "/jasperdevs/odd-snap/releases/latest/download/"
LIST_FILE = f"releases.linux-{PROCESSOR}.json"
SETUP_FILE = f"App-OddSnap-Linux-{PROCESSOR}.AppImage"
INSTALLER = f"/jasperdevs/odd-snap/releases/download/v{NEXT}/{SETUP_FILE}"
STANDS = WORK / "stands"
SITE = f"lib/python{sys.version_info[0]}.{sys.version_info[1]}/site-packages"
WINDOW = "Text capture"
UP_TO_DATE = f"Version {B.VERSION} \u00b7 Up to date"
AVAILABLE = f"Version {B.VERSION} \u00b7 Update available"


# The rows of the settings

# The title of the first row on the About page says what is going on.
OWN_ROW = ("OddSnap", "Release opened", "Open release failed", "Preparing update...", "Downloading update...", "Update timed out", "Update failed")


def row_of(t, title):
    """The row with this title: all its texts, and its buttons from the left with what is written on them. The names of the
    buttons do not always follow what they do now. A list that is chosen from has the same name on its item, without buttons."""
    first = None
    parts, names = t.app.parts(SETTINGS), OWN_ROW if title == "OddSnap" else (title,)
    for n, row in enumerate(parts):
        if row.kind != "list item" or not row.is_shown:
            continue
        texts, buttons, button = [], [], None
        for part in itertools.takewhile(lambda part: part.depth > row.depth, parts[n + 1:]):
            if button is not None and part.depth > button.depth:
                if S.TEXT(part) and part.name:
                    button.says = part.name
                continue
            button = None
            if S.BUTTON(part) and part.is_shown:
                button, part.says = part, part.name
                buttons.append(part)
            elif S.TEXT(part) and part.name and part.is_shown:
                texts.append(part.name)
        if (texts or [row.name])[0].startswith(names):
            found = SimpleNamespace(row=row, text=" ".join(texts), buttons=buttons)
            if buttons:
                return found
            first = first or found
    return first


def row_says(t, title, text, seconds=10):
    try:
        wait(f"the row {title} says {text!r}", lambda: (row := row_of(t, title)) and bare(text) in bare(row.text), seconds, 0.15)
    except Fail as why:
        row = row_of(t, title)
        raise Fail(f"{why}; it says {row and (row.text, [button.says for button in row.buttons])}") from None


def button_says(t, title, label, seconds=10):
    """Gives the button of this row that says so."""
    find = lambda: (row := row_of(t, title)) and next((button for button in row.buttons if button.says == label), None)
    try:
        return wait(f"a button {label} in the row {title}", find, seconds, 0.15)
    except Fail as why:
        row = row_of(t, title)
        raise Fail(f"{why}; it has {row and [button.says for button in row.buttons]} and says {row and row.text!r}") from None


def press_row(t, title, label, seconds=10, times=1):
    button_says(t, title, label, seconds).click(times=times)
    time.sleep(0.3)


def buttons_of(t, title):
    return [button.says for button in true(f"the row {title}", row_of(t, title)).buttons]


def open_about(t, **settings):
    t.app.start(A.QUIET_START | settings)
    pane = S.Pane(t, "About")
    wait("the rows", lambda: row_of(t, "OddSnap") and row_of(t, "Python"), 10)
    return pane


# Programs that OddSnap starts

STAND = f'''#!{sys.executable}
import json, socket, sys
with open({str(STANDS / "port")!r}) as file:
    port = int(file.read())
with socket.create_connection(("127.0.0.1", port)) as line:
    way = line.makefile("rw", encoding="utf-8")
    way.write(json.dumps([sys.argv[0], sys.argv[1:]]) + "\\n")
    way.flush()
    code, output, errors = json.loads(way.readline())
sys.stdout.write(output)
sys.stderr.write(errors)
sys.exit(code)
'''
MANAGERS = ("brew", "apt-get", "dnf", "pacman", "zypper")


def environment(folder, how="works"):
    """A real environment of Python whose pip only does what this file wants."""
    subprocess.run([sys.executable, "-m", "venv", "--without-pip", str(folder)], check=True, capture_output=True, timeout=60)
    pip = folder / SITE / "pip"
    pip.mkdir(parents=True)
    (pip / "__init__.py").touch()
    (pip / "__main__.py").write_text(A.PIP % STANDS, encoding="utf-8")
    (STANDS / "packages.json").write_text(json.dumps(A.MADE), encoding="utf-8")
    (STANDS / "how pip is.txt").write_text(how)


class Programs:
    """Everything with these names, for as long as it is open. `python`: two numbers -> the whole version. `python3` alone is
    only there when there is an environment "own". `ffmpeg`: its version, or None for one that cannot make every format.
    The real one is away then. `manager`: what installs programs, or None. A thing in `during` runs before an install is
    done, and can end it with an exit code."""
    NAMES = ("python3", "python3.14", "python3.13", "python3.12", "python3.11", "pkexec", "ffmpeg")

    def __init__(self, t, ffmpeg=None, python=None, during=None, manager="apt-get"):
        self.t, self.during, self.manager = t, during, manager
        self.asked, self.stopped, self.files, self.pip = [], [], [], "works"
        self.python = dict(python or {})
        self.ffmpeg = {str(WORK / "bin/ffmpeg"): ffmpeg}

    def __enter__(self):
        self.t.app.stop()
        if not all(self.ffmpeg.values()):
            take_away("ffmpeg")
        shutil.rmtree(STANDS, ignore_errors=True)
        STANDS.mkdir(parents=True)
        for file in (DATA / "ffmpeg", DATA / "runtime-jobs.json"):
            file.unlink(missing_ok=True)
        self.line = socket.create_server(("127.0.0.1", 0))
        (STANDS / "port").write_text(str(self.line.getsockname()[1]))
        for name in (*self.NAMES, *([self.manager] if self.manager else [])):
            self.put(WORK / "bin" / name)
        threading.Thread(target=self.listen, args=(self.line,), daemon=True).start()
        return self

    def __exit__(self, *_):
        self.t.app.stop()
        self.line.close()
        for file in self.files:
            file.unlink(missing_ok=True)
        put_back()
        # The next check starts it without these.
        self.t.app.wanted = None

    def put(self, file):
        file.parent.mkdir(parents=True, exist_ok=True)
        next_one = file.with_name(f"{file.name}.new")
        next_one.write_text(STAND, encoding="utf-8")
        next_one.chmod(0o755)
        next_one.rename(file)
        self.files.append(file)

    def download_ffmpeg(self, version):
        """There is one now where OddSnap puts its own. OddSnap itself only takes the real file from the internet."""
        self.ffmpeg[str(DATA / "ffmpeg")] = version
        self.put(DATA / "ffmpeg")

    def listen(self, line):
        while True:
            try:
                one = line.accept()[0]
            except OSError:
                return
            threading.Thread(target=self.talk, args=(one,), daemon=True).start()

    def talk(self, one):
        try:
            way = one.makefile("rw", encoding="utf-8")
            program, arguments = json.loads(way.readline())
            way.write(json.dumps(self.answer(program, arguments, one)) + "\n")
            way.flush()
        except (OSError, ValueError):
            pass
        finally:
            one.close()

    def answer(self, program, arguments, line):
        name = Path(program).name
        if name.startswith("python3"):
            # As the starter of Windows has it, so that both can be written once.
            arguments = [f"-{name.removeprefix('python')}", *arguments]
            self.asked.append(("py", arguments))
            return self.of_python(arguments)
        self.asked.append((name, arguments))
        if name == "ffmpeg":
            return self.of_ffmpeg(self.ffmpeg.get(program), arguments)
        if name == "pkexec":
            return self.of_manager(arguments, line)
        return 1, "", "nobody is allowed to do that"

    def of_ffmpeg(self, version, arguments):
        if "-encoders" in arguments:
            return 0, " V..... mpeg4  MPEG-4 part 2\n" + (" V..... libx264  H.264\n" if version else ""), ""
        return 0, f"ffmpeg version {version or '4.0'}-static Copyright (c) 2000-2026 the FFmpeg developers\n", ""

    def of_manager(self, arguments, line):
        code = self.during(self, "install", arguments, lambda: A.is_gone(line)) if self.during else 0
        if code is None:
            self.stopped.append(arguments)
            return 1, "", ""
        if code:
            return code, "", "the manager says no"
        self.python["3.13"] = "3.13.17"
        return 0, "done\n", ""

    def of_python(self, arguments):
        which, *rest = arguments
        own = STANDS / "own/bin/python3"
        if which == "-3" and own.exists():
            done = subprocess.run([str(own), *rest], capture_output=True, text=True, timeout=60)
            return done.returncode, done.stdout, done.stderr
        version = self.python.get(which[1:])
        if not version:
            return 127, "", "not found"
        if rest[:1] == ["-c"] and "ensurepip" in rest[1]:
            return 0, f"{which[1:]}\n", ""
        if rest == ["--version"]:
            return 0, f"Python {version}\n", ""
        if rest[:2] == ["-m", "venv"]:
            environment(Path(rest[2]), self.pip)
            return 0, "", ""
        return 1, "", f"nobody expected {rest}"

    def installs(self):
        return [arguments for name, arguments in self.asked if name == "pkexec"]


APT = [str(WORK / "bin/apt-get"), "install", "-y", "python3", "python3-venv"]


@contextlib.contextmanager
def no_managers():
    """This computer has nothing that installs programs, except for what is made up."""
    folders = dict.fromkeys(Path(os.path.realpath(folder)) for folder in (*os.environ["PATH"].split(":"), "/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin", "/snap/bin", "/opt/local/bin"))
    moved = []
    try:
        for file in [folder / name for folder in folders for name in MANAGERS if (folder / name).is_file()]:
            away = f"{file}.away"
            subprocess.run(["sudo", "mv", str(file), away], check=True, timeout=20)
            moved.append((away, file))
        yield
    finally:
        for away, file in moved:
            subprocess.run(["sudo", "mv", away, str(file)], check=True, timeout=20)


# The window with a text that was read

def fields(t, name, title=WINDOW):
    return [part for part in t.app.parts(title) if part.name == name and part.kind in ("text", "text box", "entry") and part.is_shown]


def open_text(t, text="hello", title=WINDOW):
    """Reads this from the screen. What is written there afterwards does not count."""
    file = WORK / "to read.png"
    lettering(text, file=file)
    with Page("picture", "To read", file, "managed"):
        t.app.run("text")
        wait("the capture screen", t.app.overlay)
        time.sleep(0.4)
        drag(302, 302, 918, 478)
        t.app.no_overlay()
        window = t.app.window(title, 15)
        time.sleep(0.6)
    # The languages and the engine can be changed from here on, so the next check starts OddSnap again.
    t.app.wanted = None
    return window


def type_text(t, text):
    wait("the field", lambda: fields(t, "Recognized text"))[0].click()
    keys("ctrl+a", "delete")
    S.write(text)
    time.sleep(0.3)


def window_says(t, text, seconds=10):
    try:
        wait(f"the window says {text!r}", lambda: text in t.app.text(WINDOW), seconds, 0.2)
    except Fail as why:
        raise Fail(f"{why}, but {t.app.text(WINDOW)[-500:]!r}") from None


def translate(t, text, seconds=25):
    type_text(t, text)
    before = [part.text for part in fields(t, "Translated text")]
    t.app.press("Translate", "Cancel", window=WINDOW, kind="button")

    def done():
        now = [part.text for part in fields(t, "Translated text")]
        return now[0] if now and now != before and now[0].strip() else None
    try:
        return wait(f"a translation of {text!r}", done, seconds, 0.2)
    except Fail as why:
        raise Fail(f"{why}; the window says {t.app.text(WINDOW)[-400:]!r}; {t.new_log()[-500:]}") from None


# The checks of Windows that are the same here

LOCAL, ARGOS = "Local model", "Argos Translate"
ENGINES = {"Install open-source local translator": LOCAL, "Install Argos Translate": ARGOS}


class Pane(S.Pane):
    """The buttons of the translators are found by their rows."""

    def see(self, name, test=S.ANY):
        if name not in ENGINES:
            return super().see(name, test)
        return wait(f"the button of {ENGINES[name]}", lambda: (row := row_of(self.t, ENGINES[name])) and row.buttons and row.buttons[-1], 12)


def page_says(t, text, seconds=10):
    try:
        wait(f"the settings say {text!r}", lambda: bare(text) in bare(t.app.text(SETTINGS)), seconds, 0.2)
    except Fail as why:
        raise Fail(f"{why}; they say {t.app.text(SETTINGS)[-900:]}") from None


reading = H.lend("reading", [], says=window_says, open_text=open_text, type_text=type_text, translate=translate)
A = H.lend("more_app", [
    "a translator is removed", "an install of a translator is cancelled", "a model that is broken is repaired", "Google Translate does not answer", "the log of a start",
], behind={"part_more_uploads": U.more, "part_reading": reading, "part_recording": SimpleNamespace(PLAIN={}), "part_settings": S.first, "part_setup": B},
    World=World, Pane=Pane, Programs=Programs, STANDS=STANDS, SETTINGS=SETTINGS, FEED=FEED, LIST_FILE=LIST_FILE, environment=environment, page_says=page_says, says=says, answer=S.answer,
    has_label=lambda t, name, wanted, seconds=8: button_says(t, ENGINES[name], wanted, seconds))
H.change("an install of a translator is cancelled", {"translate-local/env/Lib/site-packages/half of it.txt": f"translate-local/env/{SITE}/half of it.txt"})
Halfway, Release, held, pips, notes, open_engines = A.Halfway, A.Release, A.held, A.pips, A.notes, A.open_engines
LOCAL_BUTTON, ARGOS_BUTTON = ENGINES


# Updates

# What the real one does with a package, as far as OddSnap has to do with it.
UPDATER = f'''#!{sys.executable}
import pathlib, shutil, subprocess, sys, time, zipfile
root, a = pathlib.Path(__file__).resolve().parent, sys.argv[1:]
after = lambda name: a[a.index(name) + 1]
def write(text):
    with open(root / "asked.txt", "a", encoding="utf-8") as file:
        file.write(text + "\\n")
def runs(process):
    try:
        return pathlib.Path(f"/proc/{{process}}/stat").read_text().rpartition(")")[2].split()[0] != "Z"
    except OSError:
        return False
write("\\t".join(a))
if a[0] != "apply":
    sys.exit()
while runs(after("--waitPid")):
    time.sleep(0.05)
write("it ended")
if (root / "only asks").exists():
    sys.exit()
with zipfile.ZipFile(after("--package")) as package:
    (root / "sq.version").write_bytes(package.read("lib/app/sq.version"))
quiet = subprocess.DEVNULL
new = subprocess.Popen([str(root / "OddSnap"), *(a[a.index("--") + 1:] if "--" in a else [])], stdin=quiet, stdout=quiet, stderr=quiet, start_new_session=True)
(root / "started.txt").write_text(str(new.pid))
'''
PACKAGES = Path("/var/tmp/velopack/JasperDevs.OddSnap")


def manifest(version):
    return f"<package><metadata><id>JasperDevs.OddSnap</id><version>{version}</version><channel>linux-{PROCESSOR}</channel></metadata></package>"


def package(version, more=0):
    """An update as the release has it."""
    data = io.BytesIO()
    with zipfile.ZipFile(data, "w") as file:
        file.writestr("JasperDevs.OddSnap.nuspec", manifest(version))
        file.writestr("lib/app/sq.version", manifest(version))
        file.writestr("lib/app/more.bin", os.urandom(more))
    return data.getvalue()


class Runs:
    """A program that something else started, for `App`."""
    returncode = 0

    def __init__(self, pid):
        self.pid = pid

    def poll(self):
        try:
            return None if Path(f"/proc/{self.pid}/stat").read_text().rpartition(")")[2].split()[0] != "Z" else 0
        except OSError:
            return 0

    def kill(self):
        with contextlib.suppress(ProcessLookupError):
            os.kill(self.pid, signal.SIGKILL)

    def wait(self, seconds=15):
        end = time.time() + seconds
        while self.poll() is None:
            if time.time() > end:
                raise subprocess.TimeoutExpired("the new copy", seconds)
            time.sleep(0.05)
        return 0


@contextlib.contextmanager
def image(t, release=None, applies=True, **settings):
    """OddSnap as an AppImage that can update itself, with the About page open. `asked`: what its updater was told."""
    t.app.stop()
    program, was, mount = t.app.program, os.environ.get("APPIMAGE"), WORK / "mount of updates"
    root, file = mount / "usr/bin", WORK / "App-OddSnap updates.AppImage"
    shutil.rmtree(mount, ignore_errors=True)
    shutil.rmtree(PACKAGES, ignore_errors=True)
    root.mkdir(parents=True)
    shutil.copy(program, root / "OddSnap")
    (root / "sq.version").write_text(manifest(B.VERSION))
    (root / "UpdateNix").write_text(UPDATER, encoding="utf-8")
    (root / "UpdateNix").chmod(0o755)
    if not applies:
        (root / "only asks").touch()
    # The program only gets the path of this file. It is never started itself.
    file.write_bytes(b"in place of the image")
    os.environ["APPIMAGE"], t.app.program = str(file), str(root / "OddSnap")

    def asked():
        told = root / "asked.txt"
        return [line.split("\t") for line in told.read_text(encoding="utf-8").splitlines()] if told.exists() else []

    try:
        with World(t, {"github.com": release} if release else {}, sites=("github.com",)) as world:
            open_about(t, **settings)
            yield SimpleNamespace(root=root, file=file, world=world, asked=asked)
    finally:
        t.app.stop()
        t.app.program, t.app.wanted = program, None
        if was is None:
            del os.environ["APPIMAGE"]
        else:
            os.environ["APPIMAGE"] = was
        file.unlink(missing_ok=True)
        shutil.rmtree(mount, ignore_errors=True)
        shutil.rmtree(PACKAGES, ignore_errors=True)


@check("updates of a copy that cannot replace itself", "The button becomes Update when OddSnap can install it, else Open release", "Offers the AppImage or the dmg when it cannot update itself", "Says \"You're up to date\"",
       "A check by hand without news says \"OddSnap is up to date\"", "Looks for its own system and processor: osx or linux, arm64 or x64", "Updates are checked when Settings opens",
       "It reads a small file of the newest GitHub release, not GitHub's API, which has an hourly limit", "OddSnap row shows the version and whether it is up to date", "Check now button")
def _(t):
    # The program of these checks is only a file, so it leaves that to whoever put it there.
    release = Release((B.VERSION, package(B.VERSION)))
    with World(t, {"github.com": release}, sites=("github.com",)) as world:
        open_about(t)
        row_says(t, "OddSnap", UP_TO_DATE)
        same("what it asks when the settings open", [(one.host, one.path) for one in world.asked], [("github.com", FEED + LIST_FILE)])
        same("buttons", buttons_of(t, "OddSnap"), ["Check now"])
        press_row(t, "OddSnap", "Check now")
        says(t, "OddSnap is up to date", f"v{B.VERSION}")
        release.assets.clear()
        release.add(NEXT, b"-")
        press_row(t, "OddSnap", "Check now")
        row_says(t, "OddSnap", AVAILABLE)
        press_row(t, "OddSnap", "Open release")
        world.visited("github.com", INSTALLER)
        row_says(t, "OddSnap", "Release opened Use the installer from GitHub Releases to update this build.")
        same("what was loaded", release.fetched(world), [])
        true(f"it only asks github.com, not {world.elsewhere}", "api.github.com" not in world.elsewhere)


@check("an AppImage updates itself", "OddSnap closes, updates and opens again by itself", "Downloads the update, installs it and starts again", "The button becomes Update when OddSnap can install it, else Open release")
def _(t):
    release = Release()
    name = release.add(NEXT, package(NEXT, 3_000_000))
    with image(t, release, UiScale=1.1) as copy:
        row_says(t, "OddSnap", AVAILABLE)
        same("nothing is loaded by itself", release.fetched(copy.world), [])
        (DATA / "mine.txt").write_text("mine")
        old, started = t.app.process, copy.root / "started.txt"
        press_row(t, "OddSnap", "Update")
        same("how the old one ended", old.wait(40), 0)
        t.app.process = Runs(int(wait("the new one is started", lambda: started.exists() and started.read_text(), 30)))
        t.app.item = None
        wait("its icon in the panel", t.app.tray_item, 30)
        file = PACKAGES / "packages" / name
        same("what the updater was told", copy.asked()[:1], [["apply", "--waitPid", str(old.pid), "--package", str(file)]])
        same("the package", file.read_bytes(), release.files[name])
        same("packages", [one.name for one in file.parent.iterdir() if one.suffix in (".nupkg", ".partial")], [name])
        same("the settings and other files", (t.app.settings()["UiScale"], (DATA / "mine.txt").read_text()), (1.1, "mine"))
        (DATA / "mine.txt").unlink()
        S.Pane(t, "About")
        row_says(t, "OddSnap", f"Version {NEXT} \u00b7 Up to date")


@check("an update of an AppImage is cancelled", "Update downloads inside OddSnap, with a percentage and a bar", "A running update shows progress and can be cancelled")
def _(t):
    release = Release()
    name = release.add(NEXT, package(NEXT, 8_000_000))
    release.how[name] = half = Halfway(0.4)
    with image(t, release, applies=False) as copy:
        row_says(t, "OddSnap", "Update available")
        press_row(t, "OddSnap", "Update")
        wait("40 %", lambda: (row := row_of(t, "OddSnap")) and re.search(r"Downloading update\.\.\. (39|40)%", row.text), 15)
        row_says(t, "OddSnap", "Keep OddSnap open until the download finishes.")
        press_row(t, "OddSnap", "Cancel")
        row_says(t, "OddSnap", AVAILABLE)
        wait("the download is stopped", lambda: half.left, 6)
        same("messages", t.app.messages(), [])
        same("what the updater was told", copy.asked(), [])
        # The next try starts anew and works.
        release.how[name] = half = Halfway(0.4)
        press_row(t, "OddSnap", "Update")
        wait("it loads again", lambda: half.began, 10)
        half.go()
        wait("the updater has it", lambda: ["it ended"] in copy.asked(), 30)


@check("an update of an AppImage that stands still", "The download can be cancelled, and stops after 60 seconds without progress", "Update download gives up after 60 seconds without progress",
       "If it fails or stalls, the installer for this computer opens in the browser", errors=True)
def _(t):
    release = Release()
    name = release.add(NEXT, package(NEXT, 2_000_000))
    release.how[name] = half = Halfway(0.5)
    with image(t, release, applies=False) as copy:
        row_says(t, "OddSnap", "Update available")
        press_row(t, "OddSnap", "Update")
        wait("it loads", lambda: half.began, 10)
        time.sleep(half.began + 50 - time.time())
        row_says(t, "OddSnap", "Downloading update... 50%")
        row_says(t, "OddSnap", "Update timed out", 20)
        true(f"after {time.time() - half.began:.0f} seconds", 58 < time.time() - half.began < 69)
        says(t, "Update timed out", "The update download stopped making progress for 60 seconds.")
        copy.world.visited("github.com", INSTALLER, 8)
        row_says(t, "OddSnap", "Opened the latest setup download so you can install it manually.")
        same("what the updater was told", copy.asked(), [])


@check("an update of an AppImage that is damaged", "If it fails or stalls, the installer for this computer opens in the browser", errors=True)
def _(t):
    release = Release()
    name = release.add(NEXT, package(NEXT, 100_000))
    good = release.files[name]
    with image(t, release, applies=False) as copy:
        row_says(t, "OddSnap", "Update available")
        for answer, why in (((200, good[:-20] + bytes(20)), "The download is damaged."), ((500, ""), "GitHub returned HTTP 500.")):
            release.how[name] = answer
            copy.world.asked.clear()
            press_row(t, "OddSnap", "Update")
            says(t, "Update failed", "OddSnap could not install the update automatically.")
            wait(f"the log says {why}", lambda: why in t.new_log(), 4)
            copy.world.visited("github.com", INSTALLER, 8)
            row_says(t, "OddSnap", "Update failed")
        same("what the updater was told", copy.asked(), [])
        same("what is left of it", [file.name for file in (PACKAGES / "packages").iterdir() if file.suffix == ".nupkg"], [])


@check("an update of an AppImage while something is not saved", "It asks about unsaved edits and saves a recording before closing")
def _(t):
    title, blue, picture = "Discard changes?", (60, 120, 200), WORK / "asks.png"
    with image(t, Release((NEXT, package(NEXT, 100_000))), applies=False, **B.RECORDS) as copy:
        row_says(t, "OddSnap", "Update available")
        plain((600, 400), blue, picture)
        editor = Editor(t, picture, blue)
        editor.tool("Rectangle")
        editor.drag(150, 100, 350, 250)
        S.Pane(t, "About")
        press_row(t, "OddSnap", "Update")
        t.app.window(title, 20)
        same("what the updater was told before the answer", copy.asked(), [])
        B.press(t, "Cancel", title)
        row_says(t, "OddSnap", "Update available")
        true("it goes on", t.app.is_running() and t.app.windows(EDITOR))
        t.app.window(EDITOR).close()
        t.app.window(title)
        B.press(t, "Discard", title)
        t.app.no_window(EDITOR)
        t.app.calm()
        App.told.clear()
        try:
            B.start_recording(t)
        except Fail as why:
            # What it says instead, and whether anything else can start.
            t.app.run("record")
            said = t.app.messages()
            t.app.run("capture")
            raise Fail(f"{why}; with a second try it says {said}, a plain capture {'starts' if t.app.overlay() else 'does not start'}, windows {[one.title for one in t.app.windows()]}") from None
        S.Pane(t, "About")
        press_row(t, "OddSnap", "Update")
        wait("the updater has it", lambda: ["it ended"] in copy.asked(), 50)
        true("the recording is whole", B.length_of(t.file("mp4")) > 1.5)


@check("why there is no answer about updates of Linux", "Own messages for: too many questions, no release, GitHub down, too slow, no internet", "Says when GitHub has had too many questions", "Says when GitHub cannot be reached", errors=True)
def _(t):
    advice = " Try again later or open GitHub Releases manually."
    release, slow = Release(status=429), threading.Event()
    with World(t, {"github.com": release}) as world:
        open_about(t)
        for status, why in ((429, "GitHub is rate-limiting update checks right now." + advice), (403, "GitHub is rate-limiting update checks right now." + advice), (404, "GitHub did not return a latest OddSnap release." + advice),
                            (503, "GitHub Releases is temporarily unavailable." + advice), (504, "GitHub Releases timed out." + advice), (500, "GitHub returned HTTP 500." + advice),
                            (None, "OddSnap could not reach GitHub Releases. Check your internet connection and try again."), ("slow", "The update check timed out. Check your connection and try again.")):
            if status is None:
                del world.answers["github.com"]
            elif status == "slow":
                world.answers["github.com"] = lambda one: slow.wait(30) and None
            else:
                release.status = status
            press_row(t, "OddSnap", "Check now")
            row_says(t, "OddSnap", f"Update check failed \u00b7 {why}", 14)
            if status in (429, None):
                says(t, "Update check failed", "OddSnap could not check GitHub Releases.")
            same("buttons", buttons_of(t, "OddSnap"), ["Check now"])
        slow.set()


@check("a slow answer about updates", "A check gives up after 8 seconds (Services/UpdateService.cs:128", "Says when the check took too long", errors=True)
def _(t):
    slow = threading.Event()
    with World(t, {"github.com": (404, "")}) as world:
        try:
            open_about(t)
            row_says(t, "OddSnap", "Update check failed")
            world.answers["github.com"] = lambda one: slow.wait(40) and None
            world.asked.clear()
            press_row(t, "OddSnap", "Check now")
            began = wait("it asks", lambda: world.asked, 4)[0].at
            button = button_says(t, "OddSnap", "Checking...", 3)
            true("it cannot be pressed meanwhile", button.has("disabled"))
            row_says(t, "OddSnap", "The update check timed out. Check your connection and try again.", 14)
            true(f"after {time.time() - began:.1f} seconds", 7 <= time.time() - began <= 11.5)
            says(t, "Update check failed", "OddSnap could not check GitHub Releases.")
        finally:
            slow.set()


@check("a new version is told once", "A new version shows \"Update available\" once per start; nothing is downloaded by itself", "First check comes 3 seconds after start", "The answer is kept 15 minutes; \"Check now\" always asks again",
       "The answer is kept for 15 minutes", "Looked for 3 seconds after start, when the setting is on")
def _(t):
    release = Release((NEXT, b"-"))
    with World(t, {"github.com": release}) as world:
        began = time.time()
        t.app.start({"AutoCheckForUpdates": True})
        first = wait("it asks", lambda: world.asked, 12)[0]
        true(f"it asks {first.at - began:.1f} seconds after the start", 3 <= first.at - began < 8)
        says(t, "Update available", f"v{NEXT} is ready. Update in Settings")
        t.app.calm()
        world.asked.clear()
        S.Pane(t, "About")
        row_says(t, "OddSnap", AVAILABLE)
        time.sleep(3)
        same("what it asks again", [one.path for one in world.asked], [])
        same("a second message", t.app.messages(), [])
        press_row(t, "OddSnap", "Check now")
        wait("the button asks again", lambda: world.asked, 6)
        same("all it asks", {one.path for one in world.asked}, {FEED + LIST_FILE})


@check("looking for updates by itself on Linux", "Automatically check for updates: on or off, default on")
def _(t):
    release = Release(("99.0.0", b"-"))
    with World(t, {"github.com": release}) as world:
        # Without the setting in the file it is on.
        S.begin(t, text=json.dumps({key: value for key, value in S.first.FEW.items() if key != "AutoCheckForUpdates"}))
        says(t, "Update available")
        pane = S.Pane(t, "About")
        pane.flip("Automatically check for updates", "AutoCheckForUpdates", False)
        t.app.quit()
        world.asked.clear()
        t.app.launch()
        time.sleep(6)
        same("what it asks now", [one.path for one in world.asked], [])
        same("messages", t.app.messages(), [])
        same("the switch is on", S.Pane(t, "About").see("Automatically check for updates", S.SWITCH).has("on"), False)


# What is new

NEWS = {"ShowNewsAfterUpdate": True, "LastNewsSeen": "v0.1.0"}
ARABIC = "\u0627\u0644\u062c\u062f\u064a\u062f \u0641\u064a OddSnap"


@contextlib.contextmanager
def whole_screen(name, about=()):
    """A program that has the whole screen and the keyboard. `about`: more that it tells the desktop, numbers by their names."""
    own = base.display.Display()
    try:
        word, root_ = own.intern_atom, own.screen().root
        window = root_.create_window(0, 0, W, base.H, 0, X.CopyFromParent, background_pixel=0x206040, event_mask=X.KeyPressMask)
        window.set_wm_class(name, name)
        window.set_wm_name(name)
        window.change_property(word("_NET_WM_STATE"), word("ATOM"), 32, [word("_NET_WM_STATE_FULLSCREEN")])
        for what, number in about:
            window.change_property(word(what), word("CARDINAL"), 32, [number])
        window.map()
        own.sync()
        time.sleep(0.6)
        to_front(window.id)
        same("what has the keyboard", front(), window.id)
        yield window.id
    finally:
        own.close()
        time.sleep(0.4)


@check("what is new waits for a game", "Waits for the next start when a full screen game is open", "Notices when a program is full screen")
def _(t):
    seen = lambda: t.app.settings()["LastNewsSeen"]
    is_news = lambda: t.app.windows(B.NEWS)
    with World(t, sites=("getoddsnap.com",)) as world:
        world.answers["api.github.com"] = (200, notes(3))
        for name, about in (("steam_app_440", ()), ("Racing", [("_NET_WM_BYPASS_COMPOSITOR", 1)])):
            with whole_screen(name, about) as game:
                t.app.start(NEWS)
                for _ in range(16):
                    time.sleep(0.5)
                    same(f"windows over {name}", is_news(), [])
                same("what has the keyboard still", front(), game)
                same("the version that was seen", seen(), "v0.1.0")
            # Not when the game ends, but with the next start.
            time.sleep(2)
            same(f"after {name}", is_news(), [])
            t.app.stop()
            t.app.launch()
            wait(f"the news after {name}", is_news, 20)
            wait("this version counts as seen", lambda: seen() == f"v{B.VERSION}")
        # A browser that fills the screen is no game.
        with whole_screen("Browser") as browser:
            t.app.start(NEWS)
            wait("the news over a browser", is_news, 20)
            time.sleep(0.5)
            same("what has the keyboard", front(), browser)


@check("what is new in the corner", "Shown once per version, in the bottom right corner, without taking the keyboard", "The text comes from the release on GitHub, only the part under \"What's new\"",
       "Without internet or notes nothing shows; without internet the next start tries again", "Buttons: Don't show again, Website, Close; Escape closes")
def _(t):
    seen = lambda: t.app.settings()["LastNewsSeen"]
    is_news = lambda: t.app.windows(B.NEWS)
    with World(t, sites=("getoddsnap.com",)) as world:
        t.app.start(NEWS)
        wait("it asks for the notes", lambda: "api.github.com" in world.elsewhere, 10)
        time.sleep(2)
        same("without internet", (is_news(), seen()), ([], "v0.1.0"))
        # A release that says nothing.
        world.answers["api.github.com"] = (404, "")
        t.app.stop()
        t.app.launch()
        wait("a version without notes counts as seen", lambda: seen() == f"v{B.VERSION}", 10)
        same("its window", is_news(), [])
        world.answers["api.github.com"] = (200, notes(3))
        t.app.start(NEWS)
        t.app.stop()
        world.asked.clear()
        (DATA / "settings.json").write_text(json.dumps(USUAL | NEWS), encoding="utf-8")
        t.page.to_front()
        t.app.launch()
        window = wait("the news", is_news, 20)[0]
        time.sleep(0.8)
        same("what it asks", [(one.host, one.path) for one in world.asked], [("api.github.com", f"/repos/jasperdevs/odd-snap/releases/tags/v{B.VERSION}")])
        same("what has the keyboard", front(), t.page.window)
        true(f"{window.area} is in the corner", 0 <= W - window.area[2] <= 40 and 0 <= base.H - window.area[3] <= 60)
        text = t.app.text(B.NEWS)
        true(f"the three notes in {text!r}", all(f"This is what changed in number {n}." in text for n in (1, 2, 3)))
        true("nothing of the rest", not any(other in text for other in ("Downloads for everyone", "Other downloads", "Nothing to see")))
        wait("this version counts as seen", lambda: seen() == f"v{B.VERSION}")
        for name in ("Don't show again", "Website", "Close"):
            t.app.part(name, window=B.NEWS, kind="button")
        to_front(window.handle)
        keys("esc")
        t.app.no_window(B.NEWS)
        same("Esc is not Don't show again", t.app.settings()["ShowNewsAfterUpdate"], True)
        world.asked.clear()
        t.app.stop()
        t.app.launch()
        time.sleep(4)
        same("the same news again", (is_news(), world.asked), ([], []))
        for name in ("Close", "Website", "Don't show again"):
            t.app.start(NEWS)
            wait("the news", is_news, 20)
            t.app.press(name, window=B.NEWS, kind="button")
            if name == "Website":
                world.visited("getoddsnap.com", "/", 8)
            t.app.no_window(B.NEWS)
            wait(f"the setting after {name}", lambda: t.app.settings()["ShowNewsAfterUpdate"] is (name in ("Close", "Website")), 4)


@check("round panels without a title bar", "What's new, questions and the toolbar are round panels without title bar", settings={"ToastDurationSeconds": 1})
def _(t):
    def is_panel(what, window):
        """Its corners show what is behind it, and nothing of the desktop is around it."""
        time.sleep(0.8)
        same(f"the frame that the desktop puts around {what}", [side for side in numbers(object_of(window.handle), "_NET_FRAME_EXTENTS") if side], [])
        left, top, right, bottom = look_now(window.handle).area
        seen = pixels(screen((left, top, right, bottom)))
        h, w = seen.shape[:2]
        for name, corner, inside in (("left top", (1, 1), (14, 14)), ("right top", (w - 2, 1), (w - 15, 14)), ("left bottom", (1, h - 2), (14, h - 15)), ("right bottom", (w - 2, h - 2), (w - 15, h - 15))):
            off = int(abs(seen[corner[1], corner[0]] - seen[inside[1], inside[0]]).max())
            true(f"{what} is round at the {name}: {off}", off > 25)

    with see_through():
        with World(t, {"api.github.com": (200, notes(3))}):
            t.app.start(NEWS)
            is_panel("the news", wait("the news", lambda: t.app.windows(B.NEWS), 20)[0])
        t.app.start({})
        t.page.to_front()
        known = {one.handle for one in t.app.windows()}
        t.app.run("toolbar")
        is_panel("the toolbar", wait("the toolbar", lambda: [one for one in t.app.windows() if one.handle not in known])[0])
        t.app.calm()
        file = WORK / "to ask about.png"
        plain((600, 400), (60, 120, 200), file)
        editor = Editor(t, file, (60, 120, 200))
        editor.tool("Rectangle")
        editor.drag(150, 100, 350, 250)
        editor.window.close()
        is_panel("a question", t.app.window("Discard changes?"))
        keys("enter")
        t.app.no_window("Discard changes?")


@check("what is new for someone who reads from the right", "The notes are in English, left to right, in every language")
def _(t):
    with World(t, {"api.github.com": (200, notes(3))}):
        t.app.start(NEWS | {"InterfaceLanguage": "ar"})
        window = t.app.window(ARABIC, 20)
        time.sleep(0.8)
        found = [part for part in t.app.parts(ARABIC) if S.TEXT(part) and part.is_shown and "This is what changed" in part.name]
        same("notes in English", len(found), 3)
        true("the rest is in Arabic", "Close" not in t.app.text(ARABIC).splitlines())
        # Read from the left: that is where lines begin.
        for part in found:
            left, top, right, bottom = part.area
            half = (left + right) // 2
            ink = lambda area: float((255 - pixels(screen(area).convert("L")).astype(float)).std())
            true(f"{part} begins at the left of {window.area}", left - window.area[0] < 90 and ink((left, top, half, bottom)) > ink((max(half, right - 60), top, right, bottom)))


@check("many news and their link", "Long lists scroll above 260 high", "Link \"Report bugs or request features\"")
def _(t):
    with World(t, {"api.github.com": (200, notes(3))}, sites=("github.com",)) as world:
        sizes = []
        for count in (3, 40, 80):
            world.answers["api.github.com"] = (200, notes(count))
            t.app.start(NEWS)
            window = t.app.window(B.NEWS, 20)
            time.sleep(0.8)
            window = look_now(window.handle)
            sizes.append(window.size[1])
        few, many, more = sizes
        same("the height with 40 and with 80 notes", many, more)
        true(f"it is higher than with 3: {sizes}", many > few + 60)
        link = t.app.part("Report bugs or request features", window=B.NEWS)
        area = (window.area[0] + 24, window.area[1] + 60, window.area[2] - 24, link.top - 4)
        true(f"the room for the notes: {area}", 240 <= area[3] - area[1] <= 330)
        before = screen(area)
        move((area[0] + area[2]) // 2, (area[1] + area[3]) // 2)
        wheel(-5)
        time.sleep(0.8)
        true("the wheel moves the notes", differs(before, screen(area)) > 0.01)
        wheel(-80)
        time.sleep(0.8)
        last = screen(area)
        wheel(-10)
        time.sleep(0.5)
        true("there is an end", differs(last, screen(area)) < 0.004)
        link.click()
        world.visited("github.com", "/jasperdevs/odd-snap/issues/new/choose", 8)
        true("the news stay", t.app.windows(B.NEWS))


# The About page

@check("the demo of How it works goes round", "The demo loops every 12.8 seconds")
def _(t):
    with World(t):
        open_about(t, DisableAnimations=False)
        true("the row", row_of(t, "How it works")).row.click()
        window = t.app.window(B.HOW)
        to_front(window.handle)
        found = B.steps(t, B.HOW)
        move(5, 500)
        # Each time the first step gets the mark.
        starts, last, end = [], B.marked(found), time.time() + 32
        while time.time() < end and len(starts) < 2:
            now = B.marked(found)
            if now is not None:
                if now == 0 and last not in (0, None):
                    starts.append(time.time())
                last = now
            time.sleep(0.05)
        same(f"times it starts again: {starts}", len(starts), 2)
        true(f"a round takes {starts[1] - starts[0]:.1f} seconds", abs(starts[1] - starts[0] - 12.8) < 0.9)


@check("the link to the source code", "Source code link")
def _(t):
    with World(t, sites=("github.com",)) as world:
        open_about(t)
        world.asked.clear()
        row_of(t, "Source code").row.click()
        world.visited("github.com", "/jasperdevs/odd-snap", 8)


@check("the versions of FFmpeg and Python", "Rows for FFmpeg and Python with version and a link", "\"Check now\" looks for updates again", "FFmpeg row: version, and Install, Update or Check now", "Python row: version, and Install, Update or Check now",
       "On Mac and Linux no newer FFmpeg or Python is ever looked up", "Updates are never offered; the system does that")
def _(t):
    with World(t, sites=("ffmpeg.org", "www.python.org")) as world, Programs(t, "9.0.2", {"3.13": "3.13.5"}) as programs:
        pane = open_about(t)
        row_says(t, "FFmpeg", "Version 9.0.2")
        row_says(t, "Python", "Version 3.13.5 \u00b7 Up to date")
        for title in ("FFmpeg", "Python"):
            button_says(t, title, "Check now")
            true(f"no update for {title}", "Update available" not in row_of(t, title).text and "Update" not in buttons_of(t, title))
        # The system installs others meanwhile.
        programs.ffmpeg[str(WORK / "bin/ffmpeg")], programs.python["3.13"] = "9.1", "3.13.6"
        press_row(t, "FFmpeg", "Check now")
        row_says(t, "FFmpeg", "Version 9.1")
        row_says(t, "Python", "Version 3.13.6")
        same("what installs programs was asked", programs.installs(), [])
        same("others that were asked on the internet", [host for host in world.elsewhere if host != "github.com"], [])
        for title, host, path in (("FFmpeg", "ffmpeg.org", "/download.html"), ("Python", "www.python.org", None)):
            world.asked.clear()
            to_front(pane.handle)
            row_of(t, title).buttons[0].click()
            world.visited(host, path, 8)


@check("the website of Python is the one for this system")
def _(t):
    with World(t, sites=("www.python.org",)) as world, Programs(t, "9.0.2", {"3.13": "3.13.5"}):
        open_about(t)
        row_says(t, "Python", "Version 3.13.5")
        row_of(t, "Python").buttons[0].click()
        path = world.visited("www.python.org", None, 8).path
        true(f"it is not the page for Windows: {path}", path.startswith("/downloads") and "windows" not in path)


@check("a missing FFmpeg and Python and their websites", "Missing ones say \"Not installed\" with an Install button", "A missing part shows \"Not installed\" with a link to its website")
def _(t):
    with World(t, sites=("ffmpeg.org", "www.python.org")) as world, Programs(t):
        pane = open_about(t)
        for title, host in (("FFmpeg", "ffmpeg.org"), ("Python", "www.python.org")):
            row_says(t, title, "Not installed")
            button_says(t, title, "Install")
            world.asked.clear()
            to_front(pane.handle)
            true(f"the link of {title}: {buttons_of(t, title)}", len(buttons_of(t, title)) == 2)
            row_of(t, title).buttons[0].click()
            world.visited(host, None, 8)


@check("a Python that never answers", "Looking up versions gives up after 60 seconds", "The check gives up after 60 seconds", "Each row says \"Up to date\", \"Update available\" or \"Update check failed\"", errors=True)
def _(t):
    with World(t), Programs(t, "9.0.2", {"3.13": "3.13.5"}) as programs:
        usual, over = programs.of_python, threading.Event()
        programs.of_python = lambda arguments: over.wait(90) and (1, "", "") if arguments[1:2] == ["-c"] else usual(arguments)
        try:
            open_about(t)
            began = wait("it asks", lambda: any(name == "py" for name, _ in programs.asked) and time.time(), 10)
            time.sleep(began + 50 - time.time())
            for title in ("FFmpeg", "Python"):
                true(f"{title} waits: {buttons_of(t, title)}", button_says(t, title, "Checking...", 2).has("disabled"))
            row_says(t, "Python", "Update check failed", 25)
            true(f"after {time.time() - began:.0f} seconds", 57 < time.time() - began < 68)
            row_says(t, "FFmpeg", "Update check failed", 3)
        finally:
            over.set()
        programs.of_python = usual
        press_row(t, "Python", "Check now")
        row_says(t, "Python", "Version 3.13.5 \u00b7 Up to date")


# FFmpeg

WHEEL = {
    "x64": "/packages/5d/14/3b70aad546d18016d41ab45f41046ea0ab857a9b353fdf12f3f07a7a6f15/imageio_ffmpeg-0.8.2-py3-none-manylinux_2_28_x86_64.whl",
    "arm64": "/packages/1f/bb/215ed2738b3bc7ecfd2021d6017fcecfdd596615ff2ee4316e04ddd34868/imageio_ffmpeg-0.8.2-py3-none-manylinux_2_28_aarch64.whl",
}[PROCESSOR]


def left_of_ffmpeg():
    return sorted(file.name for file in DATA.glob("ffmpeg*"))


@check("FFmpeg is downloaded", "Downloaded from the Python package site (imageio-ffmpeg 0.8.2)", "Messages \"Installing FFmpeg / This can take a minute\" and \"FFmpeg is ready\"", "Install shows progress and can be cancelled",
       "Cancel does nothing in the first 0.7 seconds (Services/Ff", "These rows show progress with Cancel while installing", "Half a download is deleted (OddSnap.Desktop")
def _(t):
    half, data = Halfway(0.4), os.urandom(4_000_000)
    with World(t, {PYPI: lambda one: half(one, data)}) as world, Programs(t) as programs:
        open_about(t)
        row_says(t, "FFmpeg", "Not installed")
        # A double click is not a download that is cancelled at once.
        press_row(t, "FFmpeg", "Install", times=2)
        says(t, "Installing FFmpeg", "This can take a minute. You can keep working.")
        row_says(t, "FFmpeg", "Downloading... 40%")
        same("what was asked", [(one.host, one.path) for one in world.asked], [(PYPI, WHEEL)])
        same("stopped by the second click", half.left, None)
        same("files meanwhile", left_of_ffmpeg(), ["ffmpeg.part.zip"])
        t.app.calm()
        S.Pane(t, "About")
        press_row(t, "FFmpeg", "Cancel")
        wait("the download is stopped", lambda: half.left, 6)
        button_says(t, "FFmpeg", "Install")
        time.sleep(0.7)
        same("messages about it", t.app.messages(), [])
        same("what stays of it", left_of_ffmpeg(), [])
        # Only the real file is taken. So one appears in its place while it loads, and OddSnap looks whether there is one.
        half = Halfway(0.4)
        press_row(t, "FFmpeg", "Install")
        wait("it loads again", lambda: half.began, 10)
        programs.download_ffmpeg("9.0.2")
        half.go()
        says(t, "FFmpeg is ready", "You can record MP4, WebM and MKV now.")
        row_says(t, "FFmpeg", "Version 9.0.2")
        same("what is there", left_of_ffmpeg(), ["ffmpeg"])


@check("FFmpeg that is damaged or not there", "That download is checked; a bad one says \"The download was damaged. Try again.\"", "Failed: button \"Open download page\"", "Half a download is deleted (OddSnap.Desktop")
def _(t):
    with World(t, {PYPI: (200, os.urandom(100_000))}, sites=("ffmpeg.org",)) as world, Programs(t):
        open_about(t)
        for answer, why in (((200, os.urandom(100_000)), "The download was damaged. Try again."), ((503, ""), "PyPI answered with error 503."), (None, "PyPI could not be reached.")):
            if answer:
                world.answers[PYPI] = answer
            else:
                del world.answers[PYPI]
            press_row(t, "FFmpeg", "Install")
            wait(f"the log says {why}", lambda: why in t.new_log(), 10)
            says(t, "FFmpeg was not installed", "The system could not install it. You can download it yourself instead.")
            button_says(t, "FFmpeg", "Install")
            same("what stays of it", left_of_ffmpeg(), [])
        t.app.press_words("Open download page")
        world.visited("ffmpeg.org", "/download.html", 8)


@check("the card for a missing FFmpeg", "Recording page shows an install card only while FFmpeg is missing")
def _(t):
    for version in (None, "9.0.2"):
        with World(t), Programs(t, version):
            t.app.start(A.QUIET_START)
            pane = S.Pane(t, "Recording")
            if version:
                # Time to look for it.
                time.sleep(3)
                same("the card with an FFmpeg", pane.look(lambda: pane.visible("Install FFmpeg", S.BUTTON), 1), None)
            else:
                pane.see("Install FFmpeg", S.BUTTON)


@check("a video while FFmpeg is downloaded", "If FFmpeg is still installing: \"Installing FFmpeg / Try again when it is ready.\"")
def _(t):
    half = Halfway(0.4)
    with World(t, {PYPI: lambda one: half(one, bytes(1_000_000))}), Programs(t):
        t.app.start(A.QUIET_START | B.RECORDS)
        S.Pane(t, "Recording").see("Install FFmpeg", S.BUTTON).click()
        wait("it loads", lambda: half.began, 10)
        t.app.calm()
        t.app.run("record")
        says(t, "Installing FFmpeg", "Try again when it is ready.")
        same("the capture screen", t.app.overlay(), None)


# Python

@check("Python is installed by the system", "Linux shows the system's password window for that", "Only one install of the same thing at a time", "Cancel does nothing in the first 0.7 seconds, against double clicks",
       "A cancelled install is not shown as an error", "Installs go on when Settings is closed", "A finished or failed install shows a message, wherever you are", "These rows show progress with Cancel while installing")
def _(t):
    going, during = held()
    with World(t), Programs(t, during=during) as programs:
        pane = open_about(t)
        press_row(t, "Python", "Install", times=2)
        wait("the system is asked", programs.installs, 8)
        time.sleep(1.2)
        # pkexec is what shows the window for the password.
        same("installs", (programs.installs(), programs.stopped), ([APT], []))
        row_says(t, "Python", "This can take a minute. You can keep working.")
        press_row(t, "Python", "Cancel")
        wait("it is stopped", lambda: programs.stopped, 6)
        button_says(t, "Python", "Install")
        time.sleep(0.7)
        same("messages", t.app.messages(), [])
        press_row(t, "Python", "Install")
        wait("the second install", lambda: len(programs.installs()) == 2, 8)
        pane.window.close()
        t.app.no_window(SETTINGS)
        time.sleep(1)
        same("it goes on", len(programs.stopped), 1)
        going.set()
        says(t, "Python is ready", "You can install stickers and offline translation now.")
        same("no window of the settings", t.app.windows(SETTINGS), [])
        S.Pane(t, "About")
        row_says(t, "Python", "Version 3.13.17 \u00b7 Up to date")


@check("each package manager gets Python", "Python is installed with apt, dnf, pacman or zypper; the system asks for the password", "Python is installed with apt, dnf, pacman or zypper on Linux")
def _(t):
    wanted = {"apt-get": ["install", "-y", "python3", "python3-venv"], "dnf": ["install", "-y", "python3"], "pacman": ["-S", "--noconfirm", "python"], "zypper": ["--non-interactive", "install", "python3"]}
    with no_managers():
        for manager, words_ in wanted.items():
            with World(t), Programs(t, manager=manager) as programs:
                open_about(t)
                press_row(t, "Python", "Install")
                says(t, "Python is ready")
                same(f"what {manager} was asked", programs.installs(), [[str(WORK / "bin" / manager), *words_]])
                row_says(t, "Python", "Version 3.13.17")


@check("the system says no to Python", "Failed: \"Windows could not install Python.", "A finished or failed install shows a message, wherever you are", errors=True)
def _(t):
    with World(t), Programs(t, during=lambda *_: 126) as programs:
        open_about(t)
        press_row(t, "Python", "Install")
        says(t, "Python was not installed", "Check Settings and retry Python.")
        true("it says why", "could not install Python. Get Python 3.13 from python.org and try again." in t.new_log())
        true("the log has what the manager said", "package manager exit=126 the manager says no" in t.new_log())
        same("installs", programs.installs(), [APT])
        button_says(t, "Python", "Install")


@check("a computer without a package manager", "No package manager: \"No package manager was found.\"", "Says \"No package manager was found.\" without one", errors=True)
def _(t):
    with no_managers(), World(t), Programs(t, manager=None) as programs:
        open_about(t)
        press_row(t, "Python", "Install")
        says(t, "Python was not installed", "Check Settings and retry Python.")
        wait("it says so", lambda: "No package manager was found." in t.new_log(), 4)
        same("installs", programs.installs(), [])


@check("the best Python is used", "Python versions are tried in the order 3.13, 3.12, 3.11, 3.14")
def _(t):
    all_ = {"3.14": "3.14.2", "3.11": "3.11.9", "3.13": "3.13.6", "3.12": "3.12.8"}
    with World(t), Programs(t, python=all_) as programs:
        open_about(t)
        for version in ("3.13", "3.12", "3.11", "3.14"):
            row_says(t, "Python", f"Version {all_[version]}")
            del programs.python[version]
            press_row(t, "Python", "Check now")
        row_says(t, "Python", "Not installed")


@check("every Python that is new enough", "Python 3.11 to 3.14 work")
def _(t):
    with World(t), Programs(t) as programs:
        for version in ("3.11", "3.12", "3.13", "3.14"):
            programs.python = {version: f"{version}.1"}
            programs.asked.clear()
            open_engines(t, programs)
            press_row(t, ARGOS, "Install")
            button_says(t, ARGOS, "Uninstall", 40)
            made = [arguments for name, arguments in programs.asked if name == "py" and arguments[1:3] == ["-m", "venv"]]
            same(f"what {version} was asked", made, [[f"-{version}", "-m", "venv", str(DATA / "argos/env")]])
            same("installs of another Python", programs.installs(), [])


# Translators

@check("the local translator is installed and works", "Local model row: Install or Uninstall, with progress", "An engine is chosen by itself after it installs", "After installing, that engine becomes the chosen one", "Install button for the local model in Settings",
       "Local model is M2M100 418M from Hugging Face", "Local model runs on the processor", "Each has its own folder; the user's Python is not changed", "Local model finds the language by itself")
def _(t):
    going = threading.Event()
    with World(t) as world, Programs(t, python={"3.13": "3.13.5"}) as programs:
        usual = programs.of_python
        programs.of_python = lambda arguments: (going.wait(60) if "venv" in arguments else None, usual(arguments))[1]
        pane = open_engines(t, programs)
        row_says(t, LOCAL, "Not installed")
        press_row(t, LOCAL, "Install")
        row_says(t, LOCAL, "Installing local translation dependencies...")
        button_says(t, LOCAL, "Cancel")
        going.set()
        says(t, "Open-source local ready", "Installed the local translator.", seconds=60)
        button_says(t, LOCAL, "Uninstall")
        S.is_saved(t, "TranslationModel", 2)
        root = DATA / "translate-local"
        same("what pip got", pips(), [[str(root / "env" / SITE), ["install", "--disable-pip-version-check", *A.packages_of("LOCAL_PACKAGES")]]])
        same("the model", (root / "m2m100_ct2/made of.txt").read_text(), "facebook/m2m100_418M")
        same("installs with the user's own Python", [arguments for name, arguments in programs.asked if "install" in arguments], [])
        # It is used as it was installed.
        pane.window.close()
        t.app.no_window(SETTINGS)
        world.elsewhere.clear()
        open_text(t)
        same("a German text", translate(t, "Guten Tag"), "de: GUTEN TAG")
        same("an English text", translate(t, "good day"), "en: GOOD DAY")
        same("what it asked on the internet", (world.asked, world.elsewhere), ([], []))
        how = (root / "m2m100_ct2/how.txt").read_text()
        true(f"on the processor: {how}", "'device': 'cpu'" in how)


@check("Argos is installed, with Python on the way", "Missing Python is installed on the way", "Install button for Argos in Settings", "Install button becomes Cancel while installing", "Argos 1.11.0 comes from the Python package site")
def _(t):
    going, during = held()
    with World(t), Programs(t, during=during) as programs:
        open_engines(t, programs)
        press_row(t, ARGOS, "Install")
        button_says(t, ARGOS, "Cancel")
        wait("Python is installed first", programs.installs, 10)
        same("what pip got before", pips(), [])
        going.set()
        says(t, "Argos ready", "Installed Argos Translate.", seconds=60)
        same("installs", programs.installs(), [APT])
        same("what pip got", pips(), [[str(DATA / "argos/env" / SITE), ["install", "--disable-pip-version-check", "argostranslate==1.11.0"]]])
        S.is_saved(t, "TranslationModel", 0)


@check("Argos cannot be installed", "Failed: \"That didn't work. Please try again.\"", "State is remembered after a restart", errors=True)
def _(t):
    long = "".join(f"word{n:03} " for n in range(100)).strip()
    with World(t), Programs(t, python={"3.13": "3.13.5"}) as programs:
        programs.pip = long
        open_engines(t, programs)
        press_row(t, ARGOS, "Install")
        says(t, "Argos install failed", "Check Settings and retry Argos Translate.", "word000 word001", seconds=60)
        button_says(t, ARGOS, "Install")
        row_says(t, ARGOS, "That didn't work. Please try again. Details were logged.")
        S.is_saved(t, "TranslationModel", 1)
        error = next(one for one in json.loads((DATA / "runtime-jobs.json").read_text(encoding="utf-8")) if one["Key"] == "runtime:translation-argos")["LastError"]
        true(f"{len(error)} letters of the error: {error!r}", "word000 word001" in error and 140 <= len(error) <= 160)
        t.app.restart()
        S.Pane(t, "OCR")
        row_says(t, ARGOS, "That didn't work. Please try again. Details were logged.", 40)
        button_says(t, ARGOS, "Install")


@check("Argos of an older OddSnap in the user's Python", "Argos from an older OddSnap, in the user's Python, is removed too", "Rows say \"Checking install state...\" until it is known", "Uninstall cannot be cancelled", "Uninstall asks first")
def _(t):
    with World(t), Programs(t, python={"3.13": "3.13.5"}) as programs:
        shutil.rmtree(DATA / "argos", ignore_errors=True)
        own = STANDS / "own"
        environment(own)
        for name, text in A.MADE["argos"].items():
            file = own / SITE / name
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_text(text, encoding="utf-8")
        usual, waits, leaves = programs.of_python, threading.Event(), threading.Event()

        def slowly(arguments):
            if arguments == ["-3", "--version"]:
                waits.wait(30)
            if "uninstall" in arguments:
                leaves.wait(30)
            return usual(arguments)

        programs.of_python = slowly
        t.app.start(A.QUIET_START | {"TranslationModel": 0})
        S.Pane(t, "OCR")
        row_says(t, ARGOS, "Checking install state...")
        true("the button waits too", button_says(t, ARGOS, "Install").has("disabled"))
        waits.set()
        button_says(t, ARGOS, "Uninstall", 30)
        row_says(t, ARGOS, "Argos Translate Installed")
        press_row(t, ARGOS, "Uninstall")
        S.answer(t, "Uninstall Argos Translate", "Uninstall")
        row_says(t, ARGOS, "Uninstalling Argos Translate...")
        true("the button is off meanwhile", button_says(t, ARGOS, "Uninstall").has("disabled"))
        leaves.set()
        says(t, "Argos removed", seconds=20)
        same("it is gone from there", (own / SITE / "argostranslate").exists(), False)
        true("the user's Python stays", (own / "bin/python3").exists())
        button_says(t, ARGOS, "Install")


@check("Quit while something is installed", "Closing OddSnap stops running installs", "Quitting stops downloads and installs of extra parts")
def _(t):
    going, during = held(90)
    half = Halfway(0.4)
    with World(t, {PYPI: lambda one: half(one, bytes(1_000_000))}), Programs(t, during=during) as programs:
        open_about(t)
        press_row(t, "Python", "Install")
        press_row(t, "FFmpeg", "Install")
        wait("the system is asked", programs.installs, 8)
        wait("FFmpeg is loaded", lambda: half.began, 8)
        time.sleep(1)
        t.app.quit()
        wait("the install is stopped", lambda: programs.stopped, 5)
        wait("the download is stopped", lambda: half.left, 5)
        same("what stays of FFmpeg", left_of_ffmpeg(), [])


@check("OddSnap is killed while Python is installed", "OddSnap closed during an install: \"Interrupted. Retry from Settings.\"")
def _(t):
    going, during = held(90)
    file = DATA / "runtime-jobs.json"
    with World(t), Programs(t, during=during) as programs:
        open_about(t)
        press_row(t, "Python", "Install")
        wait("the system is asked", programs.installs, 8)
        job = lambda: next((one for one in json.loads(file.read_text(encoding="utf-8")) if one["Key"] == "runtime:python"), None) if file.exists() else None
        wait("it is written down as running", lambda: (now := job()) and now["IsRunning"])
        t.app.stop()
        t.app.launch()
        found = wait("it is corrected", lambda: (now := job()) and not now["IsRunning"] and now)
        same("what it says", (found["Status"], found["LastSucceeded"]), ("Interrupted. Retry from Settings.", False))
        same("why", found["LastError"], "Python was interrupted because OddSnap closed before it finished. Retry from Settings.")
        S.Pane(t, "About")
        button_says(t, "Python", "Install")


GOOGLE = "translation.googleapis.com"


@check("a text goes to Google", "Google's own error text is shown", "Google needs the user's own key", "Without it: \"Google Translate API key not set. Add it in Settings -> OCR.\"", errors=True)
def _(t):
    answer = lambda text: (200, U.more.said(data={"translations": [{"translatedText": text}]}))
    with World(t, {GOOGLE: answer("Bonjour")}) as world:
        t.app.start(A.QUIET_START | {"TranslationModel": 1})
        open_text(t)
        type_text(t, "hello")
        t.app.press("Translate", window=WINDOW, kind="button")
        window_says(t, "Google Translate API key not set. Add it in Settings -> OCR.")
        same("what was asked without a key", world.asked, [])
        t.app.start(A.QUIET_START | {"TranslationModel": 1, "GoogleTranslateApiKey": "my key"})
        open_text(t)
        same("the translation", translate(t, "hello"), "Bonjour")
        one = world.asked[0]
        same("where", (one.method, one.path), ("POST", "/language/translate/v2?key=my%20key"))
        # Without "source" Google finds it itself.
        same("what is asked", one.body.decode(), "q=hello&target=en&format=text")
        for reply, text in (((400, U.more.said(error={"message": "API key my key is not valid."})), "Error: API key [redacted] is not valid."), ((503, ""), "Error: Google Translate request failed (503).")):
            world.answers[GOOGLE] = reply
            type_text(t, f"again {reply[0]}")
            t.app.press("Translate", "Cancel", window=WINDOW, kind="button")
            window_says(t, text)
        true("the key is not in the log", "my key" not in t.app.log() and "my%20key" not in t.app.log())


@check("languages of a translation at first", "From: Auto-detect by default", "To: the app language by default", "Local model is the default (Models")
def _(t):
    with World(t, {GOOGLE: (200, U.more.said(data={"translations": [{"translatedText": "Hallo"}]}))}) as world:
        now = USUAL | {"InterfaceLanguage": "de", "GoogleTranslateApiKey": "k"}
        t.app.stop()
        (DATA / "settings.json").write_text(json.dumps({key: value for key, value in now.items() if key != "TranslationModel"}), encoding="utf-8")
        t.app.wanted = None
        t.app.launch()
        title = "Textaufnahme"
        open_text(t, title=title)
        text = t.app.text(title)
        true(f"the local model in {text!r}", "Lokales Modell" in text)
        t.app.start(A.QUIET_START | {"InterfaceLanguage": "de", "GoogleTranslateApiKey": "k", "TranslationModel": 1})
        open_text(t, title=title)
        t.app.press("\u00dcbersetzen", window=title, kind="button")
        asked = wait("Google is asked", lambda: world.asked, 10)[0].body
        true(f"into German, from what Google finds: {asked}", b"target=de" in asked and b"source" not in asked)


@check("the languages that tesseract reads", "OCR language: Auto or a language the system can read, default Auto", "A line says how many languages are available", "Copy text right away: on or off, default off")
def _(t):
    listed = subprocess.run(["tesseract", "--list-langs"], capture_output=True, text=True, timeout=20).stdout.splitlines()[1:]
    known = [name for name in listed if name not in ("osd", "equ", "snum")]
    true(f"tesseract knows English: {listed}", "eng" in known)
    S.begin(t)
    pane = S.Pane(t, "OCR")
    page_says(t, "1 language available from the system" if len(known) == 1 else f"{len(known)} languages available from the system")
    button = pane.see("OCR language", S.BUTTON)
    pane.shows(button, "Auto (system language)")
    button.click()
    time.sleep(0.5)
    S.write("English")
    time.sleep(0.4)
    keys("enter")
    wait("English is saved", lambda: str(S.saved(t, "OcrLanguageTag")).startswith("en"), 4)
    pane.flip("Auto-copy OCR text", "OcrAutoCopyToClipboard", True)
    pane.flip("Auto-copy OCR text", "OcrAutoCopyToClipboard", False)


# Commands, start and logs

@check("commands for windows and pictures", "settings, open-settings: opens Settings", "history: opens History", "capture, area: opens the capture screen", "fullscreen, screen: takes the whole screen")
def _(t):
    for command in ("settings", "open-settings"):
        t.app.run(command)
        t.app.window(SETTINGS, 12)
        t.app.calm()
        t.app.no_window(SETTINGS)
    t.app.run("history")
    t.app.part("History category", window=SETTINGS, seconds=12)
    t.app.calm()
    for command, size in (("capture", (160, 90)), ("area", (160, 90)), ("fullscreen", (W, base.H)), ("screen", (W, base.H))):
        t.app.run(command)
        if size != (W, base.H):
            wait(f"the capture screen after {command}", t.app.overlay)
            time.sleep(0.4)
            t.take((300, 300, 460, 390))
        same(f"what {command} took", t.picture(count=1).size, size)
        for file in t.files():
            file.unlink()
        t.app.calm()


@check("commands for texts, codes and stickers", "text, ocr: reads text", "scan, qr: scans a code", "sticker: makes a sticker")
def _(t):
    def choose(command, picture):
        file = WORK / "to read.png"
        picture.convert("RGB").save(file)
        with Page("picture", "To read", file, "managed"):
            t.app.run(command)
            wait(f"the capture screen after {command}", t.app.overlay)
            time.sleep(0.4)
            drag(301, 301, 299 + picture.width, 299 + picture.height)
            t.app.no_overlay()
            time.sleep(0.4)

    for command in ("text", "ocr"):
        choose(command, lettering("Good morning"))
        t.app.window(WINDOW, 15)
        wait(f"{command} reads it", lambda: any("Good morning" in part.text for part in fields(t, "Recognized text")))
        t.app.calm()
        t.app.no_window(WINDOW)
    for command in ("scan", "qr"):
        copy()
        choose(command, reading.code_picture(*reading.QR))
        wait(f"{command} reads it", lambda: copied_text() == reading.QR_TEXT, 12)
        t.app.calm()
    with World(t, {"api.remove.bg": (200, U.more.cut_out())}):
        U.more.stickers(t, U.more.REMOVE_BG)
        U.more.cut(t)
        U.more.is_cut(t.file("png"))


@check("logs are a choice", "On by default; off writes nothing and makes no folder")
def _(t):
    logs = DATA / "logs"
    t.app.stop()
    shutil.rmtree(logs, ignore_errors=True)
    t.app.start({"WriteDiagnosticLogs": False})
    t.app.run("fullscreen")
    t.file("png")
    t.app.quit()
    same("a folder when they are off", logs.exists(), False)
    file = DATA / "settings.json"
    now = json.loads(file.read_text(encoding="utf-8-sig"))
    del now["WriteDiagnosticLogs"]
    file.write_text(json.dumps(now), encoding="utf-8")
    t.app.wanted = None
    t.app.launch()
    wait("a log without the setting", lambda: "perf.startup" in t.app.log(), 8)


@check("no window after a start", "Runs in the background with an icon by the clock; no main window opens")
def _(t):
    t.app.restart()
    time.sleep(3)
    same("windows", t.app.windows(), [])
    true("its icon", t.app.tray_item())
    true("it runs", t.app.is_running())


@check("the ready message of the system", "Setting: \"OddSnap ready\" message from the system at start, with the shortcuts to use; off by default", "The ready message changes when the capture or color shortcut is not set",
       "The ready message is not shown when \"What's new\" is due, or when a shortcut failed")
def _(t):
    def told(settings, seconds=5):
        since = time.time()
        t.app.start(settings, is_new=True)
        with contextlib.suppress(Fail):
            wait("a message", lambda: t.desktop.heard("notice", since), seconds)
        return [(one.title, one.body) for one in t.desktop.heard("notice", since)]

    ready, title = {"ShowReadyNotification": True}, "OddSnap ready"
    no_s, no_c = {"HotkeyModifiers": 0, "HotkeyKey": 0}, {"PickerHotkeyModifiers": 0, "PickerHotkeyKey": 0}
    same("with both shortcuts", told(ready), [(title, "Alt+Shift+S to capture, Alt+Shift+C for colors")])
    same("without the color", told(ready | no_c), [(title, "Alt+Shift+S to capture. Right-click the tray icon for more tools.")])
    same("without the capture", told(ready | no_s), [(title, "Alt+Shift+C for colors. Left-click the tray icon to capture.")])
    same("without both", told(ready | no_s | no_c), [(title, "Left-click the tray icon to capture; right-click it for tools.")])
    same("by default", told({}), [])
    with World(t):
        same("when there is news", told(ready | NEWS), [])
    # Another program has Alt+Shift+C.
    t.app.stop()
    key = x().keysym_to_keycode(ord("c"))
    root().grab_key(key, X.Mod1Mask | X.ShiftMask, True, X.GrabModeAsync, X.GrabModeAsync)
    x().sync()
    try:
        same("when a shortcut failed", told(ready), [])
        t.app.message("Hotkey conflict")
    finally:
        root().ungrab_key(key, X.Mod1Mask | X.ShiftMask)
        x().sync()


@check("the tip of the icon follows its click and the language", "The tip says what a click does, in the chosen language")
def _(t):
    def tip():
        return " ".join(str(part) for part in t.app.icon("ToolTip")[2:])

    for click_, text in ((0, "OddSnap - Click to capture, right-click for menu"), (2, "OddSnap - Click for full screen capture, right-click for menu"), (7, "OddSnap - Right-click for menu")):
        t.app.start({"TrayLeftClickAction": click_})
        true(f"{text!r} in {tip()!r}", text in tip())
    t.app.start({"TrayLeftClickAction": 0, "InterfaceLanguage": "de"})
    true(f"it is German: {tip()!r}", "klick" in tip().lower() and "right-click" not in tip())


@check("the menu of the icon is made again each time", "The menu is made again each time, so language, shortcuts and recording are right", "They start working at once after a change, without a restart")
def _(t):
    S.begin(t)
    labels = lambda: [row.label for row in t.app.rows()]
    true(f"the usual keys in {labels()}", any("Alt+Shift+S" in label for label in labels()) and "Quit" in labels())
    now = json.loads((DATA / "settings.json").read_text(encoding="utf-8-sig"))
    # Settings that are brought in from a file, so nothing but the running program changes them.
    new = WORK / "new keys.json"
    new.write_text(json.dumps(now | {"HotkeyModifiers": 3, "HotkeyKey": 0x4B, "InterfaceLanguage": "de"}), encoding="utf-8")
    S.Pane(t, "General").see("Import settings", S.BUTTON).click()
    S.choose_file(t, new)
    wait("the menu has the new keys", lambda: any(re.search(r"(Strg|Ctrl)\+Alt\+K", label) for label in labels()) and not any("Alt+Shift+S" in label for label in labels()), 10)
    true(f"it is German: {labels()}", "Quit" not in labels() and "Beenden" in labels())
    t.app.calm()
    t.page.to_front()
    keys("alt+shift+s")
    time.sleep(1)
    same("the old shortcut", t.app.overlay(), None)
    keys("ctrl+alt+k")
    wait("the capture screen", t.app.overlay)
    keys("esc")


# One at a time

@check("every kind of copy shares one lock", "Store, installed and portable copies share one lock, so only one of them runs")
def _(t):
    mount, loose, file = WORK / "mount of another", WORK / "built/target/release", WORK / "App-OddSnap another.AppImage"
    try:
        for folder in (mount / "usr/bin", loose):
            shutil.rmtree(folder, ignore_errors=True)
            folder.mkdir(parents=True)
            shutil.copy(t.app.program, folder / "oddsnap")
        file.write_bytes(b"in place of the image")
        for n, (program, more) in enumerate(((mount / "usr/bin/oddsnap", {"APPIMAGE": str(file)}), (loose / "oddsnap", {}))):
            done = subprocess.run([str(program), "fullscreen"], env=t.app.environment() | more, cwd=WORK, capture_output=True, timeout=15)
            same(f"how {program} ended", done.returncode, 0)
            same("the one that runs took a picture", t.picture(count=n + 1).size, (W, base.H))
            t.app.calm()
    finally:
        shutil.rmtree(mount, ignore_errors=True)
        shutil.rmtree(WORK / "built", ignore_errors=True)
        file.unlink(missing_ok=True)


@check("where a second start talks to the first", "Each user of the computer has a channel of their own")
def _(t):
    folder = Path(os.environ.get("TMPDIR") or "/tmp")
    user = "".join(letter if letter.isalnum() or letter == "-" else "_" for letter in getpass.getuser())
    channel = folder / f"CoreFxPipe_OddSnapScreenshotTool_Activation_{user}"
    true(f"{channel} is there", channel.is_socket())
    same("who can use it", (channel.stat().st_uid, oct(channel.stat().st_mode & 0o777)), (os.getuid(), "0o600"))


def lock_file():
    folder = Path(os.environ.get("XDG_RUNTIME_DIR") or os.environ.get("TMPDIR") or "/tmp")
    user = "".join(letter if letter.isalnum() or letter == "-" else "_" for letter in getpass.getuser())
    return folder / f"OddSnapScreenshotTool_SingleInstance_{user}.lock"


def has_open(process, file):
    folder = Path(f"/proc/{process}/fd")
    try:
        return any(os.readlink(one) == str(file) for one in folder.iterdir())
    except OSError:
        return False


@check("a start waits a moment for the one before", "A second start waits 250 ms for the first one to end, then talks to it")
def _(t):
    import fcntl  # Windows, where the names of the checks are looked at, has none.
    file = lock_file()
    true(f"the running one has {file}", has_open(t.app.process.pid, file))
    t.app.quit()
    with open(file, "w") as held_:
        # One that does not end in time.
        fcntl.flock(held_, fcntl.LOCK_EX)
        second = subprocess.Popen([t.app.program], env=t.app.environment(), cwd=WORK, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        came = wait("it looks at the lock", lambda: has_open(second.pid, file) and time.time(), 10, 0.003)
        went = wait("it gives up", lambda: not has_open(second.pid, file) and time.time(), 5, 0.003)
        true(f"it waits {went - came:.2f} seconds", 0.2 <= went - came <= 0.5)
        # It goes on trying for half a minute, because the first one can still be starting.
        same("how it ended", second.wait(45), 0)

        # One that ends just then.
        before = t.app.process.pid

        def let():
            end = time.time() + 15
            while time.time() < end and (t.app.process.pid == before or not has_open(t.app.process.pid, file)):
                time.sleep(0.003)
            time.sleep(0.12)
            fcntl.flock(held_, fcntl.LOCK_UN)

        ends = threading.Thread(target=let, daemon=True)
        ends.start()
        t.app.launch()
        ends.join(5)
        true("the next one runs", t.app.is_running() and t.app.tray_item())
    t.app.run("fullscreen")
    same("a third one tells it what was asked", t.picture().size, (W, base.H))


@check("Quit twice while a recording is saved", "Quit a second time does not wait for the recording", settings=B.RECORDS, errors=True)
def _(t):
    # An FFmpeg that takes its time at the end.
    real, slow = true("FFmpeg", shutil.which("ffmpeg")), DATA / "ffmpeg"
    slow.write_text(f'#!/bin/sh\ncase "$*" in *-version*|*-encoders*) exec {real} "$@";; esac\n{real} "$@"\nsleep 25\n')
    slow.chmod(0o755)
    try:
        t.app.restart()
        t.app.wanted = None
        B.start_recording(t)
        t.app.tray("Quit")
        time.sleep(4)
        true("it waits for the recording", t.app.is_running())
        t.app.tray("Quit")
        began = time.time()
        same("how it ended", t.app.wait_end(8), 0)
        true(f"after {time.time() - began:.1f} seconds", time.time() - began < 5)
    finally:
        slow.unlink()


# Removing it

@contextlib.contextmanager
def built_copy(t):
    """OddSnap in a folder like the one it is built in. It has its settings beside it."""
    folder, program = WORK / "built again/target/release", t.app.program
    t.app.stop()
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    shutil.copy(program, folder / "oddsnap")
    t.app.program = str(folder / "oddsnap")
    try:
        yield folder
    finally:
        t.app.stop()
        t.app.program, t.app.wanted = program, None
        shutil.rmtree(WORK / "built again", ignore_errors=True)


_setup = H.private("more_setup")
ENTRIES, AUTOSTART, ENTRY = _setup.ENTRIES, _setup.AUTOSTART, _setup.ENTRY


@check("a copy from a build folder", "A copy from a build folder never starts with the system")
def _(t):
    # The usual one makes both, so nothing else is in the way.
    t.app.start(ENTRIES)
    wait("the entries of the usual one", lambda: AUTOSTART.exists() and ENTRY.exists(), 10)
    t.app.start({})
    wait("they are gone again", lambda: not AUTOSTART.exists() and not ENTRY.exists(), 10)
    with built_copy(t) as folder:
        (folder / "OddSnap").mkdir()
        (folder / "OddSnap/settings.json").write_text(json.dumps(USUAL | ENTRIES), encoding="utf-8")
        t.app.launch()
        wait("it reads the settings beside it", lambda: list((folder / "OddSnap/logs").glob("*.log")), 8)
        time.sleep(4)
        same("entries", [str(file) for file in (AUTOSTART, ENTRY) if file.exists()], [])


def remove(t, **more):
    t.app.stop()
    t.app.wanted = None
    done = subprocess.run([t.app.program, "--uninstall"], env=t.app.environment() | {"XDG_SESSION_TYPE": "wayland"} | more, cwd=WORK, capture_output=True, text=True, timeout=30)
    same(f"how it ended: {done.stderr[-300:]}", done.returncode, 0)


@check("the shortcuts of GNOME go too", "Uninstall removes the GNOME shortcuts", "Uninstall also deletes the app's data", fresh=True)
def _(t):
    keys_, place = "org.gnome.settings-daemon.plugins.media-keys", "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/"
    asked, stand = WORK / "asked of gsettings.txt", WORK / "bin/gsettings"
    asked.unlink(missing_ok=True)
    stand.write_text(f'''#!/bin/sh
printf '%s\\n' "$*" >> "{asked}"
if [ "$1" = get ]; then echo "['{place}custom0/', '{place}oddsnap-capture/', '{place}oddsnap-ocr/']"; fi
''')
    stand.chmod(0o755)
    try:
        true("there are settings before", (DATA / "settings.json").exists())
        remove(t, XDG_CURRENT_DESKTOP="ubuntu:GNOME")
        told = [line for line in asked.read_text().splitlines() if keys_ in line]
        same("what is asked first", told[0], f"get {keys_} custom-keybindings")
        same("what is changed", sorted(told[1:]), sorted([
            *(f"reset-recursively {keys_}.custom-keybinding:{place}oddsnap-{word}/" for word in ("capture", "ocr")), f"set {keys_} custom-keybindings ['{place}custom0/']"]))
        same("the data", DATA.exists(), False)
    finally:
        stand.unlink()


@check("the shortcuts of COSMIC go too", "Uninstall removes the COSMIC shortcuts", fresh=True)
def _(t):
    file = CONFIG / "cosmic/com.system76.CosmicSettings.Shortcuts/v1/custom"
    mine = '(modifiers: [Super], key: "t", description: Some("My, own")): Spawn("terminal --with \\"quotes\\", {braces}")'
    ours = '(modifiers: [Alt, Shift], key: "s", description: Some("OddSnap: Capture")): Spawn("sh -c \'gdbus call --session --dest com.jasperdevs.oddsnap\' oddsnap \'/a/b\' capture capture")'
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_text(f"{{\n    {ours},\n    {mine},\n}}\n")
    try:
        remove(t, XDG_CURRENT_DESKTOP="COSMIC")
        same("what is left", file.read_text(), f"{{\n    {mine},\n}}\n")
    finally:
        shutil.rmtree(CONFIG / "cosmic", ignore_errors=True)


@check("the hidden entry of KDE goes too", "Uninstall removes the hidden KDE entry", fresh=True)
def _(t):
    folder = SHARE / "applications"
    hidden, other = folder / "com.jasperdevs.oddsnap.pictures.desktop", folder / "org.example.other.desktop"
    folder.mkdir(parents=True, exist_ok=True)
    text = "[Desktop Entry]\nType=Application\nName=OddSnap\nNoDisplay=true\nExec={}\nX-KDE-DBUS-Restricted-Interfaces=org.kde.KWin.ScreenShot2\n"
    hidden.write_text(text.format(t.app.program))
    other.write_text(text.format("/usr/bin/true"))
    try:
        remove(t, XDG_CURRENT_DESKTOP="KDE")
        same("the entry of OddSnap and the other one", (hidden.exists(), other.exists()), (False, True))
    finally:
        for file in (hidden, other):
            file.unlink(missing_ok=True)
