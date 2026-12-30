"""What OddSnap gets later: updates, news, FFmpeg, Python, the translators and the speech model. And its commands, its log
and the links on the About page.

Nothing here comes from the internet. `World` of the uploads answers for GitHub and the others. winget, the starter of Python
and FFmpeg are one small program that asks this file what to say, in the folder where Windows looks first. The updater in an
installed copy is made here too. The environments of Python are real, only their packages are made up.
"""
import hashlib
import importlib
import shutil
import socket
import struct
import threading
import winreg
import zipfile
from contextlib import contextmanager

import base
from base import *


def helpers(name):
    """The tools of another file, without its checks. It is read once more for its own when all files are counted."""
    before = len(CHECKS)
    module = importlib.import_module(name)
    del CHECKS[before:]
    if name > __name__:
        sys.modules.pop(name, None)
    return module


more_uploads = helpers("part_more_uploads")
reading = helpers("part_reading")
recording = helpers("part_recording")
settings_page = helpers("part_settings")
setup = helpers("part_setup")
World, NoBrowser, said, ready = more_uploads.World, more_uploads.NoBrowser, more_uploads.said, more_uploads.ready
Pane, begin, saved, is_saved, BUTTON, SWITCH, LIST, TEXT, FEW = (getattr(settings_page, name) for name in ("Pane", "begin", "saved", "is_saved", "BUTTON", "SWITCH", "LIST", "TEXT", "FEW"))

SETTINGS = "Settings"
UPDATE = "Open or install update"
FEED = "/jasperdevs/odd-snap/releases/latest/download/"
LIST_FILE = "releases.win-x64.json"
NEXT = "0.12.0"
INSTALLER = f"/jasperdevs/odd-snap/releases/download/v{NEXT}/App-OddSnap-Setup-x64.exe"
CSC = Path(os.environ.get("WINDIR", "C:/Windows")) / "Microsoft.NET/Framework64/v4.0.30319/csc.exe"
STANDS = WORK / "stands"
QUIET_START = {"DisableAnimations": True, "ShowNewsAfterUpdate": False, "AutoCheckForUpdates": False}


class Focus(ctypes.Structure):
    _fields_ = [("size", ctypes.c_uint), ("flags", ctypes.c_uint), *((name, ctypes.c_void_p) for name in ("active", "focus", "capture", "menu", "moving", "caret")), ("place", ctypes.c_long * 4)]


def focus_of(window):
    # Its active window and the one with the keyboard.
    facts = Focus(size=ctypes.sizeof(Focus))
    user32.GetGUIThreadInfo(win32process.GetWindowThreadProcessId(window)[0], ctypes.byref(facts))
    return window, facts.active, facts.focus


def bare(text):
    return re.sub(r"\s", "", text)


def written(t):
    """All texts of the settings without spaces. A version is a link of its own in the middle of a sentence."""
    parts, texts = t.app.parts(SETTINGS), []
    for n, part in enumerate(parts):
        if TEXT(part):
            texts.append(part.name)
        elif part.kind in ("link", "hyperlink") and not any(TEXT(other) and settings_page.is_in(other, part.area) for other in parts[n + 1:n + 3]):
            texts.append(part.name.split(" ")[-1])
    return bare("".join(texts))


def page_says(t, text, seconds=10):
    """Something on the page of the settings."""
    try:
        wait(f"the settings say {text!r}", lambda: bare(text) in written(t), seconds, 0.15)
    except Fail as why:
        raise Fail(f"{why}; they say {t.app.text(SETTINGS)[-900:]}") from None


def says(t, title, *texts, seconds=12):
    """A message with this title has all these texts."""
    try:
        wait(f"{title}: {texts}", lambda: any(one == title and all(text in body for text in texts) for one, body in t.app.messages()), seconds, 0.15)
    except Fail:
        raise Fail(f"no message {title!r} with {texts}, but {t.app.messages()}") from None


def label(t, name):
    """What is written on the button with this name."""
    parts = t.app.parts(SETTINGS)
    one = next((part for part in parts if part.name == name and part.is_shown and BUTTON(part)), None)
    if one is None or one.letters:
        return one and one.letters
    inner = [part.name for part in parts if part is not one and part.is_shown and part.name != name and settings_page.is_in(part, one.area)]
    return inner[0] if inner else name


def has_label(t, name, wanted, seconds=8):
    wait(f"the button {name} says {wanted!r}, not {label(t, name)!r}", lambda: label(t, name) == wanted, seconds, 0.15)


def compiled(source, to, *more):
    """A small program. Windows has a compiler for it."""
    code = WORK / f"{Path(to).stem}.cs"
    code.write_text(source, encoding="utf-8")
    done = subprocess.run([str(CSC), "/nologo", "/target:winexe", *more, f"/out:{to}", str(code)], capture_output=True, text=True)
    same(f"making {Path(to).name}: {done.stdout}", done.returncode, 0)


def is_gone(line):
    """The other side has ended the connection."""
    try:
        line.settimeout(0.02)
        return line.recv(1) == b""
    except (TimeoutError, socket.timeout):
        return False
    except OSError:
        return True
    finally:
        try:
            line.settimeout(None)
        except OSError:
            pass


class Halfway:
    """Sends a part of a file, and the rest when it may go on. `left` is when the other side went away."""

    def __init__(self, part=0.4):
        self.part, self.going, self.began, self.left = part, threading.Event(), None, None

    def __call__(self, asked, data):
        to = asked.handler
        to.close_connection = True
        to.send_response(200)
        to.send_header("Content-Length", str(len(data)))
        to.end_headers()
        half = int(len(data) * self.part)
        try:
            to.wfile.write(data[:half])
            to.wfile.flush()
            self.began = time.time()
            while not self.going.wait(0.1):
                if is_gone(to.connection):
                    self.left = time.time()
                    return
            to.wfile.write(data[half:])
        except OSError:
            self.left = self.left or time.time()

    def go(self):
        self.going.set()


# Updates

# What the real one does with a package, as far as OddSnap has to do with it.
UPDATER = r'''
using System; using System.Diagnostics; using System.IO; using System.IO.Compression;
class P {
    static string After(string[] a, string name) { int n = Array.IndexOf(a, name); return n < 0 ? null : a[n + 1]; }
    static int Main(string[] a) {
        string root = AppDomain.CurrentDomain.BaseDirectory;
        File.AppendAllText(Path.Combine(root, "asked.txt"), string.Join("\t", a) + "\n");
        if (a[0] == "patch") {
            string made = Path.Combine(root, "made.nupkg");
            if (!File.Exists(made)) return 1;
            File.Copy(made, After(a, "--output"), true);
            return 0;
        }
        if (a[0] != "apply") return 0;
        try { Process.GetProcessById(int.Parse(After(a, "--waitPid"))).WaitForExit(60000); } catch (ArgumentException) { }
        File.AppendAllText(Path.Combine(root, "asked.txt"), "it ended\n");
        if (File.Exists(Path.Combine(root, "only asks"))) return 0;
        string current = Path.Combine(root, "current");
        for (int n = 0; ; n++) { try { Directory.Delete(current, true); break; } catch (IOException) { if (n > 40) throw; } catch (UnauthorizedAccessException) { if (n > 40) throw; } System.Threading.Thread.Sleep(100); }
        using (var zip = ZipFile.OpenRead(After(a, "--package")))
            foreach (var one in zip.Entries) if (one.FullName.StartsWith("lib/app/")) {
                string to = Path.Combine(current, one.FullName.Substring(8));
                Directory.CreateDirectory(Path.GetDirectoryName(to));
                one.ExtractToFile(to, true);
            }
        if (Array.IndexOf(a, "--norestart") >= 0) return 0;
        var info = new ProcessStartInfo(Path.Combine(current, "OddSnap.exe")) { UseShellExecute = false, WorkingDirectory = root };
        var made2 = Process.Start(info);
        File.WriteAllText(Path.Combine(root, "started.txt"), made2.Id.ToString());
        return 0;
    }
}
'''


def package(version, program=None, more=0):
    """An update as the release has it."""
    text = f"<package><metadata><id>JasperDevs.OddSnap</id><version>{version}</version><channel>win-x64</channel></metadata></package>"
    data = io.BytesIO()
    with zipfile.ZipFile(data, "w") as file:
        file.writestr("JasperDevs.OddSnap.nuspec", text)
        file.writestr("lib/app/sq.version", text)
        if program:
            file.write(program, "lib/app/OddSnap.exe")
        if more:
            file.writestr("lib/app/more.bin", os.urandom(more))
    return data.getvalue()


class Release:
    """The newest release on GitHub. Everything else there is a page for the browser."""

    def __init__(self, *files, status=200):
        self.files, self.status, self.how, self.assets = {}, status, {}, []
        for file in files:
            self.add(*file)

    def add(self, version, data, kind="Full", size=None):
        name = f"JasperDevs.OddSnap-{version}-{kind.lower()}.nupkg"
        self.files[name] = data
        self.assets.append({"PackageId": "JasperDevs.OddSnap", "Version": version, "Type": kind, "FileName": name, "SHA1": hashlib.sha1(data).hexdigest().upper(),
                            "SHA256": hashlib.sha256(data).hexdigest().upper(), "Size": size or len(data)})
        return name

    def __call__(self, asked):
        if not asked.path.startswith(FEED):
            return 200, f"<title>{more_uploads.OPENED}</title><h1>{more_uploads.OPENED}</h1>", {"Content-Type": "text/html"}
        name = asked.path[len(FEED):]
        if name == LIST_FILE:
            return self.status, json.dumps({"Assets": self.assets}) if self.status == 200 else ""
        if name in self.how:
            how = self.how[name]
            return how if isinstance(how, tuple) else how(asked, self.files[name])
        return (200, self.files[name]) if name in self.files else (404, "")

    def fetched(self, world):
        return [one.path[len(FEED):] for one in world.asked if one.path.startswith(FEED) and not one.path.endswith(LIST_FILE)]


@contextmanager
def old_copy(t, release, kind="installed", sites=(), applies=True, before=None, **settings):
    """An OddSnap of version 0.11.5 that can update itself, with the About page open."""
    setup.forget_usual()
    with setup.Copy(t, "updates", kind) as copy:
        tools = Tools(app=copy, page=t.page, log_start=0, began=time.time())
        (copy.root / "Update.exe").unlink()
        compiled(UPDATER, copy.root / "Update.exe", "/r:System.IO.Compression.dll", "/r:System.IO.Compression.FileSystem.dll")
        if not applies:
            (copy.root / "only asks").touch()
        if before:
            before(copy)
        with World(tools, {"github.com": release} if release else {}, sites=sites) as world:
            copy.start(QUIET_START | settings)
            setup.open_about(tools)
            yield tools, copy, world


def asked_of_updater(copy):
    file = copy.root / "asked.txt"
    return [line.split("\t") for line in file.read_text(encoding="utf-8").splitlines()] if file.exists() else []


class Runs:
    """A program that something else started, for `App`."""

    def __init__(self, pid):
        self.pid = pid

    def poll(self):
        return None if reading.runs(self.pid) else 0

    def kill(self):
        subprocess.run(["taskkill", "/PID", str(self.pid), "/F"], capture_output=True)

    def wait(self, seconds=15):
        end = time.time() + seconds
        while self.poll() is None:
            if time.time() > end:
                raise subprocess.TimeoutExpired("the new copy", seconds)
            time.sleep(0.05)
        return 0


def updates_itself(t, kind):
    release = Release()
    release.add(NEXT, package(NEXT, t.app.program, 3_000_000))
    with old_copy(t, release, kind, InterfaceLanguage="en", UiScale=1.1) as (tools, copy, world):
        page_says(tools, "Version 0.11.5 \u00b7 Update available")
        has_label(tools, UPDATE, "Update")
        true("nothing is loaded by itself", not release.fetched(world))
        (copy.data / "mine.txt").write_text("mine")
        old = copy.process
        tools.app.press(UPDATE, window=SETTINGS)
        same("how the old one ended", old.wait(40), 0)
        started = copy.root / "started.txt"
        pid = int(wait("the new one is started", lambda: started.exists() and started.read_text(), 60))
        copy.process = Runs(pid)
        wait("its icon by the clock", copy.tray_window, 30)
        asked = asked_of_updater(copy)[0]
        file = copy.root / "packages" / f"JasperDevs.OddSnap-{NEXT}-full.nupkg"
        same("what the updater was asked", asked, ["apply", "--waitPid", str(old.pid), "--package", str(file)])
        same("the package", file.read_bytes(), release.files[file.name])
        same("packages", [one.name for one in file.parent.iterdir() if one.suffix in (".nupkg", ".partial")], [file.name])
        same("other settings", (copy.settings()["UiScale"], (copy.data / "mine.txt").read_text()), (1.1, "mine"))
        setup.open_about(tools)
        page_says(tools, f"Version {NEXT} \u00b7 Up to date")


@check("an installed copy updates itself", "OddSnap closes, updates and opens again by itself", "OddSnap row shows the version and whether it is up to date", "Updates are checked when Settings opens")
def _(t):
    updates_itself(t, "installed")


@check("the portable copy updates itself", "The portable copy updates itself too and keeps its data")
def _(t):
    updates_itself(t, "portable")


@check("an update shows how far it is, and is cancelled", "Update downloads inside OddSnap, with a percentage and a bar", "A running update shows progress and can be cancelled")
def _(t):
    release = Release()
    name = release.add(NEXT, package(NEXT, more=8_000_000))
    release.how[name] = half = Halfway(0.4)
    with old_copy(t, release, applies=False) as (tools, copy, world):
        page_says(tools, "Update available")
        tools.app.press(UPDATE, window=SETTINGS)
        found = wait("a percentage", lambda: re.search(r"Downloading update\.\.\. (\d+)%", tools.app.text(SETTINGS)), 15)
        true(f"it says {found[1]} at 40", wait("40 %", lambda: re.search(r"Downloading update\.\.\. (39|40)%", tools.app.text(SETTINGS)), 10))
        page_says(tools, "Keep OddSnap open until the download finishes.")
        same("another check meanwhile", tools.app.part("Check for updates", window=SETTINGS).has("disabled"), True)
        has_label(tools, UPDATE, "Cancel")
        tools.app.press(UPDATE, window=SETTINGS)
        page_says(tools, "Version 0.11.5 \u00b7 Update available")
        wait("the download is stopped", lambda: half.left, 6)
        has_label(tools, UPDATE, "Update")
        same("messages", [title for title, _ in tools.app.messages() if "failed" in title or "timed" in title], [])
        same("what the updater was asked", asked_of_updater(copy), [])
        # The next try starts anew and works.
        release.how[name] = half = Halfway(0.4)
        tools.app.press(UPDATE, window=SETTINGS)
        wait("it loads again", lambda: half.began, 10)
        half.go()
        wait("the updater has it", lambda: ["it ended"] in asked_of_updater(copy), 30)


@check("an update that stands still", "The download can be cancelled, and stops after 60 seconds without progress", "Update download gives up after 60 seconds without progress", errors=True)
def _(t):
    release = Release()
    name = release.add(NEXT, package(NEXT, more=2_000_000))
    release.how[name] = half = Halfway(0.5)
    with old_copy(t, release, sites=("github.com",), applies=False) as (tools, copy, world):
        page_says(tools, "Update available")
        tools.app.press(UPDATE, window=SETTINGS)
        wait("it loads", lambda: half.began, 10)
        time.sleep(half.began + 50 - time.time())
        page_says(tools, "Downloading update... 50%")
        says(tools, "Update timed out", "60", seconds=20)
        true(f"after {time.time() - half.began:.0f} seconds", 58 < time.time() - half.began < 68)
        world.visited("github.com", INSTALLER)
        page_says(tools, "Update timed out Opened the latest setup download so you can install it manually.")
        same("what the updater was asked", asked_of_updater(copy), [])


@check("an update that is damaged", "If it fails or stalls, the installer for this computer opens in the browser", errors=True)
def _(t):
    release = Release()
    name = release.add(NEXT, package(NEXT, more=100_000))
    good = release.files[name]
    with old_copy(t, release, sites=("github.com",), applies=False) as (tools, copy, world):
        page_says(tools, "Update available")
        for bytes_, why in ((good[:-20] + bytes(20), "The download is damaged."), (None, "GitHub returned HTTP 500.")):
            release.how[name] = (200, bytes_) if bytes_ else (500, "")
            world.asked.clear()
            tools.app.calm()
            setup.open_about(tools)
            page_says(tools, "Update available")
            tools.app.press(UPDATE, window=SETTINGS)
            says(tools, "Update failed", "OddSnap could not install the update automatically. OddSnap will try to open the latest setup download.", why)
            world.visited("github.com", INSTALLER)
            world.close_browser()
        same("what the updater was asked", asked_of_updater(copy), [])
        folder = copy.root / "packages"
        same("what is left of it", [file.name for file in folder.iterdir() if file.suffix in (".nupkg", ".partial") and file.stat().st_size == len(good)], [])


@check("only what changed is loaded", "Only what changed is downloaded when coming from the version before")
def _(t):
    release = Release()
    new = package(NEXT, more=600_000)
    small = b"the difference" * 1000
    release.add(NEXT, new)
    release.add(NEXT, small, "Delta")
    old_name = "JasperDevs.OddSnap-0.11.5-full.nupkg"

    def before(copy):
        (copy.root / "packages").mkdir()
        (copy.root / "packages" / old_name).write_bytes(package("0.11.5", more=1000))
        (copy.root / "made.nupkg").write_bytes(new)

    with old_copy(t, release, applies=False, before=before) as (tools, copy, world):
        page_says(tools, "Update available")
        tools.app.press(UPDATE, window=SETTINGS)
        wait("the updater has it", lambda: ["it ended"] in asked_of_updater(copy), 30)
        folder = copy.root / "packages"
        same("what was loaded", release.fetched(world), [f"JasperDevs.OddSnap-{NEXT}-delta.nupkg"])
        patch, apply = asked_of_updater(copy)[:2]
        same("putting it together", (patch[:3], patch[-2:]), (["patch", "--old", str(folder / old_name)], ["--delta", str(folder / f"JasperDevs.OddSnap-{NEXT}-delta.nupkg")]))
        same("the package", (folder / f"JasperDevs.OddSnap-{NEXT}-full.nupkg").read_bytes(), new)
        true("it is put in place", apply[0] == "apply")
    # One that does not fit is no problem: then it takes all of it.
    release = Release((NEXT, new), (NEXT, small, "Delta"))
    with old_copy(t, release, applies=False, before=lambda copy: (before(copy), (copy.root / "made.nupkg").unlink())) as (tools, copy, world):
        page_says(tools, "Update available")
        tools.app.press(UPDATE, window=SETTINGS)
        wait("the updater has it", lambda: ["it ended"] in asked_of_updater(copy), 30)
        same("what was loaded", release.fetched(world), [f"JasperDevs.OddSnap-{NEXT}-{kind}.nupkg" for kind in ("delta", "full")])


@check("an update while something is not saved", "It asks about unsaved edits and saves a recording before closing")
def _(t):
    release = Release((NEXT, package(NEXT, more=100_000)))
    title = "Discard changes?"
    with old_copy(t, release, applies=False, **setup.RECORDS) as (tools, copy, world):
        page_says(tools, "Update available")
        file = WORK / "asks.png"
        Image.new("RGB", (600, 400), "white").save(file)
        copy.run("open", str(file))
        editor = copy.window("Edit picture")
        time.sleep(0.5)
        copy.press("Rectangle", window="Edit picture")
        x, y = editor.middle
        drag(x - 80, y - 60, x + 80, y + 40)
        user32.ShowWindow(editor.handle, 6)
        setup.bring(copy.window(SETTINGS).handle)
        copy.press(UPDATE, window=SETTINGS)
        copy.window(title, 20)
        same("what the updater was asked before the answer", asked_of_updater(copy), [])
        setup.press(tools, "Cancel", title)
        page_says(tools, "Update available")
        true("it goes on", copy.is_running() and copy.windows("Edit picture"))
        user32.ShowWindow(editor.handle, 9)
        setup.bring(editor.handle)
        # Esc never closes it, so this is its button.
        win32gui.PostMessage(editor.handle, win32con.WM_CLOSE, 0, 0)
        true(f"it asks: in front is {win32gui.GetWindowText(front())!r}, the keyboard is at {focus_of(editor.handle)}", wait_or_not(lambda: copy.windows(title)))
        tools.app.press("Discard")
        copy.no_window("Edit picture")
        # The recording is in a corner, away from the button.
        setup.start_recording(tools)
        setup.bring(copy.window(SETTINGS).handle)
        copy.press(UPDATE, window=SETTINGS)
        wait("the updater has it", lambda: ["it ended"] in asked_of_updater(copy), 50)
        film = tools.file("mp4")
        true("the recording is whole", setup.length_of(film) > 1.5)


@check("why there is no answer about updates", "Own messages for: too many questions, no release, GitHub down, too slow, no internet", "A failed check shows the real reason", errors=True)
def _(t):
    advice = " Try again later or open GitHub Releases manually."
    release = Release(status=429)
    with old_copy(t, release) as (tools, copy, world):
        for status, why in ((429, "GitHub is rate-limiting update checks right now." + advice), (403, "GitHub is rate-limiting update checks right now." + advice), (404, "GitHub did not return a latest OddSnap release." + advice),
                            (503, "GitHub Releases is temporarily unavailable." + advice), (504, "GitHub Releases timed out." + advice), (500, "GitHub returned HTTP 500." + advice),
                            (None, "OddSnap could not reach GitHub Releases. Check your internet connection and try again.")):
            if status is None:
                del world.answers["github.com"]
            else:
                release.status = status
            for close in [part for part in copy.parts() if part.name == "Close notification" and part.is_shown]:
                close.click()
                time.sleep(0.3)
            copy.press("Check for updates", window=SETTINGS)
            page_says(tools, f"Update check failed \u00b7 {why}")
            says(tools, "Update check failed", "OddSnap could not check GitHub Releases. Check your connection and try again.", why)
        same("a button for an update", copy.find(UPDATE, window=SETTINGS), None)


@check("the button for updates", "Check now button", "The button becomes Update when OddSnap can install it, else Open release")
def _(t):
    # The program of these checks is alone in its folder, so it cannot replace itself.
    release = Release(("0.11.5", package("0.11.5")))
    with World(t, {"github.com": release}, sites=("github.com",)) as world:
        t.app.start(QUIET_START)
        setup.open_about(t)
        page_says(t, "Up to date")
        same("a button for an update", t.app.find(UPDATE, window=SETTINGS), None)
        has_label(t, "Check for updates", "Check now")
        release.assets.clear()
        release.add("99.0.0", b"-")
        t.app.press("Check for updates", window=SETTINGS)
        page_says(t, "Update available")
        has_label(t, UPDATE, "Open release")
        t.app.press(UPDATE, window=SETTINGS)
        world.visited("github.com", "/jasperdevs/odd-snap/releases/download/v99.0.0/App-OddSnap-Setup-x64.exe")
        page_says(t, "Release opened")
    with old_copy(t, Release((NEXT, package(NEXT)))) as (tools, copy, world):
        page_says(tools, "Update available")
        has_label(tools, UPDATE, "Update")


# What is new

def notes(count):
    lines = "\n".join(f"- **Part {n}:** This is what changed in number {n}." for n in range(1, count + 1))
    return said(body=f"Downloads for everyone.\n\n## What's new\n\n{lines}\n\n## Other downloads\n\nNothing to see.")


@check("long news and their link", "Long lists scroll above 260 high", "Link \"Report bugs or request features\"")
def _(t):
    with World(t, {"api.github.com": (200, notes(3)), "github.com": Release()}, sites=("github.com", "getoddsnap.com")) as world:
        sizes = []
        for count in (3, 40, 80):
            world.answers["api.github.com"] = (200, notes(count))
            t.app.start({"ShowNewsAfterUpdate": True, "LastNewsSeen": "v0.1.0"})
            window = t.app.window(setup.NEWS, 20)
            time.sleep(0.6)
            sizes.append(window.size[1])
        few, many, more = sizes
        same("the height with 40 and with 80 notes", many, more)
        true(f"it is higher than with 3: {sizes}", many > few + 60)
        seen = lambda: [part for part in t.app.parts(setup.NEWS) if part.name.startswith(("Part ", "This is what changed")) or "This is what changed" in part.name]
        link = t.app.part("Report bugs or request features", window=setup.NEWS)
        area = (window.area[0] + 24, window.area[1] + 60, window.area[2] - 24, link.top - 4)
        true(f"the room for the notes: {area}", 240 <= area[3] - area[1] <= 320)
        before = screen(area)
        x, y = (area[0] + area[2]) // 2, (area[1] + area[3]) // 2
        move(x, y)
        wheel(-5)
        time.sleep(0.6)
        true("the wheel moves the notes", differs(before, screen(area)) > 0.01)
        true("notes in the window", seen())
        wheel(-60)
        time.sleep(0.6)
        last = screen(area)
        wheel(-10)
        time.sleep(0.4)
        true("there is an end", differs(last, screen(area)) < 0.002)
        link.click()
        world.visited("github.com", "/jasperdevs/odd-snap/issues/new/choose")
        true("the news stay", t.app.windows(setup.NEWS))
        world.close_browser()
        t.app.press("Website", window=setup.NEWS)
        world.visited("getoddsnap.com", "/")
        t.app.no_window(setup.NEWS)


# The links on the About page

LINKS = [("Issues", "github.com", "/jasperdevs/odd-snap/issues"), ("Source code", "github.com", "/jasperdevs/odd-snap"), ("Releases", "github.com", "/jasperdevs/odd-snap/releases/latest"),
         ("License", "github.com", "/jasperdevs/odd-snap/blob/main/LICENSE"), ("Ko-fi", "ko-fi.com", "/T6T71X9ZAM"), ("PayPal", "www.paypal.com", "/paypalme/9KGFX")]


@check("the links on the About page", "Issues link opens the browser", "Source code link", "Releases link, hidden in the Store version", "License link says GPL-3.0", "Ko-fi link", "PayPal link")
def _(t):
    with World(t, {"github.com": Release()}, sites=("github.com", "ko-fi.com", "www.paypal.com")) as world:
        t.app.start(QUIET_START)
        pane = Pane(t, "About")
        true("GPL-3.0", pane.see("GPL-3.0", TEXT))
        for name, host, path in LINKS:
            world.asked.clear()
            settings_page.to_front(pane.handle)
            pane.see(name).click()
            world.visited(host, path)
            world.close_browser()


@check("a link without a browser", "A link that can't open shows an error", errors=True)
def _(t):
    with World(t) as world, NoBrowser():
        t.app.start(QUIET_START)
        Pane(t, "About").see("Source code").click()
        says(t, "Open failed", "Windows did not open the support link. Copy the link from Settings -> About and open it manually.")
        same("pages", world.asked, [])


@check("the end of the About page", "Logo, version and \"Free and open source screenshot tool\" at the bottom")
def _(t):
    with World(t):
        t.app.start(QUIET_START)
        pane = Pane(t, "About")
        pane.scroll(-60)
        says_all = lambda part: part.is_shown and TEXT(part) and re.fullmatch(r"v\d+\.\d+\.\d+ \u00b7 Free and open source screenshot tool", part.name)
        text = wait("the version and what it is", lambda: next((part for part in pane.read() if says_all(part)), None))
        name = next((part for part in pane.all if part.is_shown and TEXT(part) and part.name == "OddSnap" and 0 < text.top - part.top < 60), None)
        true("the name over it", name)
        below = [part.name for part in pane.all if part.is_shown and part.left > pane.area[0] + 240 and part.top > text.bottom and part.bottom < pane.area[3]]
        same("what is below", below, [])
        left, top = min(name.left, text.left), min(name.top, text.top)
        bottom = max(name.bottom, text.bottom)
        logos = [screen(area) for area in ((left - 70, top - 4, left - 4, bottom + 4), (left - 4, top - 70, left + 130, top - 4), ((name.left + name.right) // 2 - 40, top - 70, (name.left + name.right) // 2 + 40, top - 4))]
        true("there is a picture beside or over it", any(len(numpy.unique(pixels(logo).reshape(-1, 3), axis=0)) > 12 for logo in logos))


@check("the demo from the About page", "How it works opens a moving demo with 4 steps", "Clicking a step in the demo jumps to it", "The demo loops every 12.8 seconds", settings={"DisableAnimations": False})
def _(t):
    user32.SystemParametersInfoW(0x1043, 0, ctypes.c_void_p(1), 0)
    with World(t):
        t.app.start(QUIET_START | {"DisableAnimations": False})
        setup.open_about(t)
        t.app.press("How it works", window=SETTINGS)
        window = t.app.window(setup.HOW)
        setup.bring(window.handle)
        found = setup.steps(t, setup.HOW)
        move(5, 500)
        # Each time the first step gets the mark.
        starts, last, end = [], setup.marked(found), time.time() + 30
        while time.time() < end and len(starts) < 2:
            now = setup.marked(found)
            if now is not None:
                if now == 0 and last not in (0, None):
                    starts.append(time.time())
                last = now
            time.sleep(0.05)
        true(f"it starts again: {starts}", len(starts) == 2)
        true(f"a round takes {starts[1] - starts[0]:.1f} seconds", abs(starts[1] - starts[0] - 12.8) < 0.7)
        for n in (2, 1):
            found[n].click()
            time.sleep(0.35)
            same(f"the mark after a click on step {n + 1}", setup.marked(found), n)


@check("the demo without animations from the About page", "With animations off each demo step is a still picture", "The demo shows your real capture shortcut")
def _(t):
    with World(t):
        t.app.start(QUIET_START | reading.READ | {"HotkeyModifiers": 3, "HotkeyKey": 0x4B})
        setup.open_about(t)
        t.app.press("How it works", window=SETTINGS)
        setup.bring(t.app.window(setup.HOW).handle)
        area, found, pictures = setup.demo_area(t, setup.HOW), setup.steps(t, setup.HOW), []
        for n in range(4):
            setup.click_step(t, n, setup.HOW)
            same("the marked step", setup.marked(found), n)
            true(f"step {n + 1} does not move", not setup.is_moving(area))
            pictures.append(screen(area))
        for n in range(3):
            true(f"steps {n + 1} and {n + 2} are not the same", differs(pictures[n], pictures[n + 1]) > 0.002)
        # The same step with another shortcut differs where the keys are, and with the same one it does not.
        def first_step(key):
            t.app.start(QUIET_START | {"HotkeyModifiers": 3, "HotkeyKey": key})
            setup.open_about(t)
            t.app.press("How it works", window=SETTINGS)
            setup.bring(t.app.window(setup.HOW).handle)
            setup.click_step(t, 0, setup.HOW)
            return screen(setup.demo_area(t, setup.HOW))

        same_key, other_key = first_step(0x4B), first_step(0x57)
        true(f"it shows the own shortcut: {differs(pictures[0], same_key):.4f}, {differs(pictures[0], other_key):.4f}", differs(pictures[0], same_key) < 0.0002 < differs(pictures[0], other_key))


@check("looking for updates by itself is a choice", "Automatically check for updates: on or off, default on")
def _(t):
    release = Release(("99.0.0", b"-"))
    with World(t, {"github.com": release}) as world:
        # Without the setting in the file it is on.
        begin(t, text=json.dumps({key: value for key, value in FEW.items() if key != "AutoCheckForUpdates"}))
        says(t, "Update available")
        pane = Pane(t, "About")
        pane.flip("Automatically check for updates", "AutoCheckForUpdates", False)
        t.app.quit()
        world.asked.clear()
        t.app.launch()
        time.sleep(6)
        same("what it asks now", [one.path for one in world.asked], [])
        same("messages", t.app.messages(), [])
        true("the switch is off", Pane(t, "About").see("Automatically check for updates", SWITCH).has("off"))


# Programs that OddSnap starts

STAND = r'''
using System; using System.Diagnostics; using System.IO; using System.Net.Sockets; using System.Text;
class P {
    static void Say(BinaryWriter to, string text) { byte[] all = Encoding.UTF8.GetBytes(text); to.Write(all.Length); to.Write(all); }
    static int Main(string[] a) {
        try {
            using (var line = new TcpClient("127.0.0.1", int.Parse(File.ReadAllText(@"%s")))) {
                var way = line.GetStream();
                var to = new BinaryWriter(way);
                to.Write(a.Length + 1);
                Say(to, Process.GetCurrentProcess().MainModule.FileName);
                foreach (string one in a) Say(to, one);
                to.Flush();
                var from = new BinaryReader(way);
                byte[] output = from.ReadBytes(from.ReadInt32()), errors = from.ReadBytes(from.ReadInt32());
                int code = from.ReadInt32();
                Console.OpenStandardOutput().Write(output, 0, output.Length);
                Console.OpenStandardError().Write(errors, 0, errors.Length);
                return code;
            }
        } catch (IOException) { return 99; } catch (SocketException) { return 98; }
    }
}
'''
FFMPEG, PYTHON = "Gyan.FFmpeg.Essentials", "Python.Python.3.13"
WINGET_FOLDER = Path(os.environ.get("LOCALAPPDATA", ".")) / "Microsoft/WinGet/Packages"
ALL_QUIET = ["--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"]


class Programs:
    """winget, py and FFmpeg. `versions`: package -> [what is installed, what is the newest]. A thing in `during` runs
    before an install is done, and can end it with an exit code."""

    def __init__(self, t, ffmpeg=None, python=None, newest=None, during=None):
        self.t, self.asked, self.during = t, [], during
        # What answers as FFmpeg: its place and its version.
        self.ffmpeg = {}
        self.python = dict(python or {})
        self.newest = {FFMPEG: "9.0.2", PYTHON: "3.13.17"} | (newest or {})
        self.pip = "works"
        self.stopped = []
        self.starts_with = ffmpeg

    def end_stands(self):
        """One that has to take too long is still there."""
        for name in ("winget", "py"):
            subprocess.run(["taskkill", "/F", "/T", "/IM", f"{name}.exe"], capture_output=True)

    def __enter__(self):
        self.t.app.stop()
        self.end_stands()
        self.folder = Path(self.t.app.program).parent
        # A program that was stopped just now still has its file for a moment.
        for _ in range(40):
            shutil.rmtree(STANDS, ignore_errors=True)
            if not STANDS.exists():
                break
            time.sleep(0.25)
        (STANDS / "temp").mkdir(parents=True, exist_ok=True)
        (STANDS / "bin").mkdir(exist_ok=True)
        self.line = socket.create_server(("127.0.0.1", 0))
        port = WORK / "stands.port"
        port.write_text(str(self.line.getsockname()[1]))
        self.stand = STANDS / "stand.exe"
        compiled(STAND % port, self.stand)
        for name in ("winget", "py"):
            for folder in (self.folder, STANDS / "bin"):
                shutil.copy(self.stand, folder / f"{name}.exe")
        self.before = {name: os.environ[name] for name in ("PATH", "TEMP", "TMP")}
        windows = os.environ["WINDIR"]
        os.environ["PATH"] = ";".join([str(STANDS / "bin"), f"{windows}\\System32", windows, f"{windows}\\System32\\WindowsPowerShell\\v1.0"])
        os.environ["TEMP"] = os.environ["TMP"] = str(STANDS / "temp")
        self.made = []
        if self.starts_with:
            self.put_ffmpeg(*self.starts_with)
        threading.Thread(target=self.listen, daemon=True).start()
        return self

    def __exit__(self, *_):
        os.environ.update(self.before)
        self.t.app.stop()
        self.line.close()
        self.end_stands()
        for name in ("winget", "py"):
            for _ in range(20):
                try:
                    (self.folder / f"{name}.exe").unlink(missing_ok=True)
                    break
                except OSError:
                    time.sleep(0.1)
        for folder in self.made:
            shutil.rmtree(folder, ignore_errors=True)

    def put_ffmpeg(self, place, version):
        """`place`: a folder, or None for where winget puts it."""
        if place is None:
            root = WINGET_FOLDER / f"{FFMPEG}_Microsoft.Winget.Source_8wekyb3d8bbwe"
            shutil.rmtree(root, ignore_errors=True)
            self.made.append(root)
            place = root / f"ffmpeg-{version}-essentials_build/bin"
        place = Path(place)
        true(f"{place} is free", not (place / "ffmpeg.exe").exists())
        if not place.exists():
            self.made.append(place)
        place.mkdir(parents=True, exist_ok=True)
        shutil.copy(self.stand, place / "ffmpeg.exe")
        self.ffmpeg = {str(place / "ffmpeg.exe").replace("/", "\\").lower(): version}

    def listen(self):
        while True:
            try:
                one = self.line.accept()[0]
            except OSError:
                return
            threading.Thread(target=self.talk, args=(one,), daemon=True).start()

    def talk(self, one):
        try:
            file = one.makefile("rb")
            number = lambda: struct.unpack("<i", file.read(4))[0]
            program, *arguments = [file.read(number()).decode("utf-8") for _ in range(number())]
            code, output, errors = self.answer(program, arguments, one)
            for text in (output, errors):
                text = text.encode("utf-8")
                one.sendall(struct.pack("<i", len(text)) + text)
            one.sendall(struct.pack("<i", code))
        except (OSError, struct.error):
            pass
        finally:
            one.close()

    def answer(self, program, arguments, line):
        name = Path(program).stem.lower()
        self.asked.append((name, arguments))
        if name == "ffmpeg":
            version = self.ffmpeg.get(program.lower())
            return (0, f"ffmpeg version {version}-essentials_build-www.gyan.dev Copyright (c) 2000-2026 the FFmpeg developers\r\n", "") if version else (1, "", "it is not installed")
        return self.of_winget(arguments, line) if name == "winget" else self.of_python(arguments)

    def of_winget(self, arguments, line):
        what, package = arguments[0], arguments[arguments.index("--id") + 1]
        version, newest = self.installed(package), self.newest.get(package)
        table = lambda columns: f"Name  Id  Version  Available\r\n-----------------\r\nSomething (Build) {package} {columns}\r\n"
        if what == "search":
            return (0, table(newest), "") if newest else (0x8A150014 - 2 ** 32, "No package found matching input criteria.", "")
        if what == "list":
            return 0, table(f"{version} {newest}") if version and newest != version else "No installed package found matching input criteria.", ""
        if self.during:
            code = self.during(self, what, package, lambda: is_gone(line))
            if code is None:
                self.stopped.append((what, package))
                return 1, "", ""
            if code:
                return code, "", "the installer says no"
        if package == FFMPEG:
            self.put_ffmpeg(None, newest)
        else:
            self.python[".".join(newest.split(".")[:2])] = newest
        return 0, "Successfully installed", ""

    def installed(self, package):
        if package == FFMPEG:
            return next(iter(self.ffmpeg.values()), None)
        return self.python.get(package.removeprefix("Python.Python."))

    def of_python(self, arguments):
        if arguments in (["--list-paths"], ["-0p"]):
            return 0, "".join(f" -V:{version}{' *' if n == 0 else '  '}        C:\\Python{version.replace('.', '')}\\python.exe\r\n" for n, version in enumerate(self.python)), ""
        which, *rest = arguments
        if which == "-3":
            own = STANDS / "own"
            if not own.exists():
                return 1, "", "No installed Python found!"
            done = subprocess.run([str(own / "Scripts/python.exe"), *rest], capture_output=True, text=True, timeout=60)
            return done.returncode, done.stdout, done.stderr
        version = self.python.get(which[1:])
        if not version:
            return 103, "", f"No suitable Python runtime found for {which}"
        if rest == ["--version"]:
            return 0, f"Python {version}\r\n", ""
        if rest[:2] == ["-m", "venv"]:
            environment(Path(rest[2]), self.pip)
            return 0, "", ""
        return 1, "", f"nobody expected {rest}"

    def installs(self):
        return [arguments for name, arguments in self.asked if name == "winget" and arguments[0] in ("install", "upgrade")]


def held(seconds=60):
    """An install that takes until `go`. Gives it, and what goes in `during`."""
    going = threading.Event()

    def during(programs, what, package, is_stopped):
        end = time.time() + seconds
        while not going.wait(0.1):
            if is_stopped() or time.time() > end:
                return None
        return 0
    return going, during


def open_page(t, programs, page="About", settings=None):
    t.app.start(QUIET_START | (settings or {}))
    return Pane(t, page)


ROW_LABELS = ("Check now", "Install", "Update", "Cancel", "Checking...")


def row_button(t, title):
    """The button in the row of FFmpeg or Python."""
    parts = [part for part in t.app.parts(SETTINGS) if part.is_shown]
    rows = [part for part in parts if part.name == title and part.kind != "list item"]
    buttons = [part for part in parts if BUTTON(part) and (part.letters or part.name) in ROW_LABELS]
    return next((button for row in rows for button in buttons if -20 < button.middle[1] - row.middle[1] < 40 and button.left > row.left), None)


def row_label(t, title, wanted, seconds=10):
    try:
        return wait(f"the button of {title} says {wanted}", lambda: (button := row_button(t, title)) and (button.letters or button.name) == wanted and button, seconds, 0.15)
    except Fail as why:
        raise Fail(f"{why}: {row_button(t, title)}; {t.app.text(SETTINGS)[-600:]}") from None


@check("FFmpeg and Python on the About page", "Rows for FFmpeg and Python with version and a link", "Each row says \"Up to date\", \"Update available\" or \"Update check failed\"", "\"Check now\" looks for updates again", "FFmpeg row: version, and Install, Update or Check now",
       "Python row: version, and Install, Update or Check now")
def _(t):
    with World(t, sites=("ffmpeg.org", "www.python.org")) as world, Programs(t, (None, "9.0.2"), {"3.13": "3.13.5"}) as programs:
        pane = open_page(t, programs)
        page_says(t, "Version 9.0.2 \u00b7 Up to date")
        page_says(t, "Version 3.13.5 \u00b7 Update available")
        row_label(t, "FFmpeg", "Check now")
        row_label(t, "Python", "Update")
        programs.newest = {FFMPEG: "9.1", PYTHON: "3.13.5"}
        row_label(t, "FFmpeg", "Check now").click()
        page_says(t, "Version 9.0.2 \u00b7 Update available")
        page_says(t, "Version 3.13.5 \u00b7 Up to date")
        row_label(t, "FFmpeg", "Update")
        row_label(t, "Python", "Check now")
        same("installs", programs.installs(), [])
        for title, host in (("FFmpeg", "ffmpeg.org"), ("Python", "www.python.org")):
            settings_page.to_front(pane.handle)
            version = {"FFmpeg": "9.0.2", "Python": "3.13.5"}[title]
            next(part for part in pane.read() if part.is_shown and part.kind != "text" and part.name.endswith(version)).click()
            world.visited(host)
            world.close_browser()


@check("looking for updates of FFmpeg fails")
def _(t):
    with World(t), Programs(t, (None, "9.0.2"), {"3.13": "3.13.5"}) as programs:
        usual = programs.of_winget
        programs.of_winget = lambda arguments, line: (5, "", "the source is broken")
        open_page(t, programs)
        page_says(t, "Version 9.0.2 \u00b7 Update check failed")
        page_says(t, "Version 3.13.5 \u00b7 Update check failed")
        programs.of_winget = usual
        row_label(t, "FFmpeg", "Check now").click()
        page_says(t, "Version 9.0.2 \u00b7 Up to date")


@check("looking for updates of FFmpeg takes too long", "Looking up versions gives up after 60 seconds", "The check gives up after 60 seconds")
def _(t):
    with World(t), Programs(t, (None, "9.0.2"), {"3.13": "3.13.5"}) as programs:
        left = []

        def never(arguments, line):
            while not is_gone(line):
                time.sleep(0.1)
            left.append(time.time())
            return 1, "", ""

        programs.of_winget = never
        began = time.time()
        open_page(t, programs)
        wait("it asks", lambda: any(name == "winget" for name, _ in programs.asked), 10)
        time.sleep(began + 48 - time.time())
        same("ended before its time", left, [])
        row_label(t, "FFmpeg", "Checking...", 3)
        page_says(t, "Version 9.0.2 \u00b7 Update check failed", 30)
        true(f"after {time.time() - began:.0f} seconds", 58 < time.time() - began < 76)
        wait("winget was ended", lambda: len(left) == 2, 5)


@check("FFmpeg is installed", "Installed from winget (Gyan.FFmpeg.Essentials), without administrator", "Missing ones say \"Not installed\" with an Install button", "Messages \"Installing FFmpeg / This can take a minute\" and \"FFmpeg is ready\"",
       "Install shows progress and can be cancelled", "Cancel does nothing in the first 0.7 seconds (Services/Ff", "These rows show progress with Cancel while installing")
def _(t):
    going, during = held()
    with World(t), Programs(t, during=during) as programs:
        open_page(t, programs)
        page_says(t, "Not installed")
        button = row_label(t, "FFmpeg", "Install")
        row_label(t, "Python", "Install")
        # A double click is not an install that is cancelled at once.
        button.click(times=2)
        says(t, "Installing FFmpeg", "This can take a minute. You can keep working.")
        time.sleep(1.2)
        same("stopped by the second click", programs.stopped, [])
        row_label(t, "FFmpeg", "Cancel")
        same("installs", programs.installs(), [["install", "--id", FFMPEG, "--exact", "--source", "winget", "--scope", "user", *ALL_QUIET]])
        same("stopped", programs.stopped, [])
        page_says(t, "This can take a minute. You can keep working.")
        # The download is a file that has its size at once and is filled in.
        folder = STANDS / "temp/WinGet" / f"{FFMPEG}.9.0.2"
        folder.mkdir(parents=True)
        load = folder / "DO1.tmp"
        load.touch()
        subprocess.run(["fsutil", "sparse", "setflag", str(load)], capture_output=True, check=True)
        with open(load, "r+b") as file:
            file.write(os.urandom(12_000_000))
        subprocess.run(["fsutil", "file", "seteof", str(load), "40000000"], capture_output=True, check=True)
        page_says(t, "Downloading... 30%")
        load.unlink()
        (folder / "installer.zip").write_bytes(bytes(2_000_000))
        page_says(t, "Installing...")
        row_label(t, "FFmpeg", "Cancel").click()
        wait("winget is stopped", lambda: programs.stopped, 6)
        row_label(t, "FFmpeg", "Install")
        same("messages about it", [title for title, _ in t.app.messages() if "was not" in title or "ready" in title], [])
        shutil.rmtree(folder)
        # And now to its end.
        row_label(t, "FFmpeg", "Install").click()
        wait("the second install", lambda: len(programs.installs()) == 2, 10)
        going.set()
        says(t, "FFmpeg is ready", "You can record MP4, WebM and MKV now.")
        page_says(t, "Version 9.0.2 \u00b7 Up to date")


@check("a missing part and its website", "A missing part shows \"Not installed\" with a link to its website")
def _(t):
    with World(t, sites=("ffmpeg.org", "www.python.org")) as world, Programs(t) as programs:
        pane = open_page(t, programs)
        row_label(t, "FFmpeg", "Install")
        for title, host, path in (("FFmpeg", "ffmpeg.org", "/download.html"), ("Python", "www.python.org", None)):
            settings_page.to_front(pane.handle)
            row = next(part for part in pane.read() if part.name == title and TEXT(part) and part.is_shown)
            link = lambda: next((part for part in pane.read() if part.is_shown and "Website" in part.name and not TEXT(part) and 0 < part.middle[1] - row.middle[1] < 40), None)
            true(f"{title} says {t.app.text(SETTINGS)[-700:]}", link())
            page_says(t, "Not installed \u00b7 Website")
            link().click()
            world.visited(host, path)
            world.close_browser()


@check("FFmpeg cannot be installed", "Failed: button \"Open download page\"")
def _(t):
    with World(t, sites=("ffmpeg.org",)) as world, Programs(t, during=lambda *_: 7) as programs:
        open_page(t, programs)
        row_label(t, "FFmpeg", "Install").click()
        says(t, "FFmpeg was not installed", "Windows could not install it. You can download it yourself instead.")
        row_label(t, "FFmpeg", "Install")
        t.app.press("Open download page", window="OddSnap")
        world.visited("ffmpeg.org", "/download.html")


@check("FFmpeg is updated", "\"Update\" installs the new version", "Not updated while in use: \"FFmpeg is in use\"")
def _(t):
    with World(t), Programs(t, (None, "9.0.2"), newest={FFMPEG: "9.1"}) as programs:
        open_page(t, programs)
        page_says(t, "Version 9.0.2 \u00b7 Update available")
        # Another program that has FFmpeg running. It waits for an answer that does not come.
        place, held_open = Path(next(iter(programs.ffmpeg))), threading.Event()
        usual = programs.answer
        programs.answer = lambda program, arguments, line: held_open.wait(60) and (0, "", "") if arguments == ["-i", "film"] else usual(program, arguments, line)
        other = subprocess.Popen([str(place), "-i", "film"])
        try:
            time.sleep(0.7)
            row_label(t, "FFmpeg", "Update").click()
            says(t, "FFmpeg is in use", "Another app is using it right now. Update it when that is done.")
            same("installs while it is in use", programs.installs(), [])
        finally:
            held_open.set()
            other.wait(10)
        row_label(t, "FFmpeg", "Update").click()
        says(t, "FFmpeg is ready", "It is up to date.")
        same("what winget was asked", programs.installs(), [["upgrade", "--id", FFMPEG, "--exact", "--source", "winget", *ALL_QUIET]])
        page_says(t, "Version 9.1 \u00b7 Up to date")
        row_label(t, "FFmpeg", "Check now")


@check("FFmpeg of the user", "A copy you put there yourself opens its website to update", "A copy the user put there by hand opens its web page instead")
def _(t):
    with World(t, sites=("ffmpeg.org",)) as world, Programs(t) as programs:
        programs.put_ffmpeg(STANDS / "bin", "8.0")
        open_page(t, programs)
        page_says(t, "Version 8.0 \u00b7 Update available")
        row_label(t, "FFmpeg", "Update").click()
        world.visited("ffmpeg.org", "/download.html")
        same("installs", programs.installs(), [])


@check("where FFmpeg is found", "An FFmpeg already on the computer is found in PATH, winget, Scoop, Chocolatey and Program Files")
def _(t):
    with World(t), Programs(t) as programs:
        # Folders of a made-up user, so nothing of this computer is there.
        local, files, choco = STANDS / "local", STANDS / "files", STANDS / "choco"
        old = {name: os.environ.get(name) for name in ("LOCALAPPDATA", "ProgramFiles", "ProgramW6432", "ChocolateyInstall")}
        os.environ.update({"LOCALAPPDATA": str(local), "ProgramFiles": str(files), "ProgramW6432": str(files), "ChocolateyInstall": str(choco)})
        try:
            t.app.start(QUIET_START)
            Pane(t, "About")
            row_label(t, "FFmpeg", "Install")
            for n, place in enumerate((STANDS / "bin", local / "Microsoft/WinGet/Packages/a.b_Microsoft.Winget.Source_x/ff/bin", local / "Microsoft/WinGet/Links", local / "scoop/shims", files / "ffmpeg/bin", choco / "bin")):
                t.app.stop()
                version = f"7.{n + 1}"
                programs.put_ffmpeg(place, version)
                t.app.start(QUIET_START)
                Pane(t, "About")
                page_says(t, f"Version {version}")
                t.app.stop()
                (place / "ffmpeg.exe").unlink()
        finally:
            for name, value in old.items():
                os.environ.pop(name) if value is None else os.environ.update({name: value})


@check("the card for FFmpeg on the Recording page", "Recording page shows an install card only while FFmpeg is missing")
def _(t):
    title = "FFmpeg is not installed"
    with World(t), Programs(t) as programs:
        pane = open_page(t, programs, "Recording")
        pane.see(title, TEXT)
        pane.see("Install FFmpeg").click()
        says(t, "FFmpeg is ready", "You can record MP4, WebM and MKV now.")
        wait("the card is gone", lambda: title not in t.app.text(SETTINGS))
        t.app.restart()
        pane = Pane(t, "Recording")
        time.sleep(1)
        pane.read()
        true("no card after a restart", not pane.is_there(title, TEXT))


@check("Python is installed", "Python 3.13 is installed from winget, without administrator", "Only one install of the same thing at a time", "Cancel does nothing in the first 0.7 seconds, against double clicks", "A cancelled install is not shown as an error", "Installs go on when Settings is closed",
       "A finished or failed install shows a message, wherever you are")
def _(t):
    going, during = held()
    wanted = ["install", "--id", PYTHON, "--exact", "--source", "winget", "--scope", "user", *ALL_QUIET, "--custom", "InstallLauncherAllUsers=0"]
    with World(t), Programs(t, during=during) as programs:
        pane = open_page(t, programs)
        row_label(t, "Python", "Install").click(times=2)
        wait("winget is asked", programs.installs, 8)
        time.sleep(1.2)
        same("installs", (programs.installs(), programs.stopped), ([wanted], []))
        row_label(t, "Python", "Cancel").click()
        wait("winget is stopped", lambda: programs.stopped, 6)
        row_label(t, "Python", "Install")
        time.sleep(0.7)
        same("messages", t.app.messages(), [])
        row_label(t, "Python", "Install").click()
        wait("the second install", lambda: len(programs.installs()) == 2, 8)
        pane.close()
        time.sleep(1)
        same("it goes on", len(programs.stopped), 1)
        going.set()
        says(t, "Python is ready", "You can install stickers and offline translation now.")
        same("no window of the settings", t.app.windows(SETTINGS), [])
        Pane(t, "About")
        page_says(t, "Version 3.13.17 \u00b7 Up to date")


@check("Python cannot be installed", "Failed: \"Windows could not install Python. Get Python 3.13 from python.org\"", errors=True)
def _(t):
    with World(t), Programs(t, during=lambda *_: 7) as programs:
        open_page(t, programs)
        row_label(t, "Python", "Install").click()
        says(t, "Python was not installed", "Windows could not install Python. Get Python 3.13 from python.org and try again.")
        row_label(t, "Python", "Install")


@check("Python is updated", "An update cannot be cancelled while files are being replaced")
def _(t):
    going, during = held()
    with World(t), Programs(t, python={"3.13": "3.13.5"}, during=during) as programs:
        open_page(t, programs)
        row_label(t, "Python", "Update").click()
        wait("winget is asked", programs.installs, 8)
        same("what", programs.installs(), [["upgrade", "--id", PYTHON, "--exact", "--source", "winget", *ALL_QUIET]])
        true("it can be cancelled at first", not row_label(t, "Python", "Cancel").has("disabled"))
        folder = STANDS / "temp/WinGet" / f"{PYTHON}.3.13.17"
        folder.mkdir(parents=True)
        (folder / "python-3.13.17-amd64.exe").write_bytes(bytes(2_000_000))
        page_says(t, "Installing...")
        wait("Cancel is off", lambda: row_button(t, "Python").has("disabled"), 5)
        going.set()
        says(t, "Python is ready", "It is up to date.")
        page_says(t, "Version 3.13.17 \u00b7 Up to date")


@check("which Python is used", "Python versions are tried in the order 3.13, 3.12, 3.11, 3.14")
def _(t):
    all_ = {"3.14": "3.14.2", "3.10": "3.10.4", "3.11": "3.11.9", "3.13": "3.13.6", "3.12": "3.12.8"}
    with World(t), Programs(t, python=all_) as programs:
        for version in ("3.13", "3.12", "3.11", "3.14"):
            open_page(t, programs)
            page_says(t, f"Version {all_[version]}")
            del programs.python[version]
        # One that is too old is none.
        open_page(t, programs)
        row_label(t, "Python", "Install")


# Translators

PIP = '''
import json, os, pathlib, sys, time
here = pathlib.Path(__file__).resolve().parents[1]
stands = pathlib.Path(r"%s")
with open(stands / "pip.txt", "a", encoding="utf-8") as file:
    file.write(json.dumps([str(here), sys.argv[1:]]) + "\\n")
how = (stands / "how pip is.txt").read_text()
packages = " ".join(sys.argv)
if "uninstall" in sys.argv:
    import shutil
    shutil.rmtree(here / "argostranslate")
    sys.exit()
if how == "hangs":
    (here / "half of it.txt").write_text("half")
    time.sleep(120)
if how != "works":
    sys.exit(how)
made = json.loads((stands / "packages.json").read_text(encoding="utf-8"))
for name, text in made["argos" if "argostranslate" in packages else "translate-local"].items():
    file = here / name
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_text(text, encoding="utf-8")
'''
# What the scripts of OddSnap use when they prepare the model, in place of the packages that take gigabytes.
MADE = {
    "translate-local": {
        "ctranslate2/__init__.py": reading.FAKES["translate-local"]["ctranslate2.py"].replace("def __init__(self, folder, **_):", "def __init__(self, folder, **how):\n        with open(os.path.join(folder, 'how.txt'), 'w') as file:\n            file.write(repr(how))"),
        "ctranslate2/converters.py": '''
import os
class TransformersConverter:
    def __init__(self, name):
        self.name = name
    def convert(self, folder, quantization):
        os.makedirs(folder)
        with open(os.path.join(folder, "model.bin"), "wb") as file:
            file.write(bytes(2 * 1024 * 1024))
        with open(os.path.join(folder, "made of.txt"), "w") as file:
            file.write(self.name)
''',
        "langid.py": reading.FAKES["translate-local"]["langid.py"],
        "transformers.py": reading.FAKES["translate-local"]["transformers.py"] + '''
    def save_pretrained(self, folder):
        import os
        with open(os.path.join(folder, "tokenizer_config.json"), "w") as file:
            file.write("{}")
''',
    },
    "argos": reading.FAKES["argos"] | {"argostranslate-1.11.0.dist-info/METADATA": "Metadata-Version: 2.1\nName: argostranslate\nVersion: 1.11.0\n"},
}
LOCAL_BUTTON, ARGOS_BUTTON = "Install open-source local translator", "Install Argos Translate"


def environment(folder, how="works"):
    """A real environment of Python whose pip only does what this file wants."""
    subprocess.run([sys.executable, "-m", "venv", "--without-pip", str(folder)], check=True, timeout=60)
    pip = folder / "Lib/site-packages/pip"
    pip.mkdir(parents=True)
    (pip / "__init__.py").touch()
    (pip / "__main__.py").write_text(PIP % STANDS, encoding="utf-8")
    (STANDS / "packages.json").write_text(json.dumps(MADE), encoding="utf-8")
    (STANDS / "how pip is.txt").write_text(how)


def pips():
    file = STANDS / "pip.txt"
    return [json.loads(line) for line in file.read_text(encoding="utf-8").splitlines()] if file.exists() else []


def open_engines(t, programs, **settings):
    """The OCR page, without any translator yet."""
    t.app.stop()
    for name in ("translate-local", "argos", "runtime-jobs.json"):
        path = DATA / name
        shutil.rmtree(path, ignore_errors=True) if path.is_dir() else path.unlink(missing_ok=True)
    pane = open_page(t, programs, "OCR", {"TranslationModel": 1} | settings)
    for name in (LOCAL_BUTTON, ARGOS_BUTTON):
        pane.see(name)
        has_label(t, name, "Install", 40)
    return pane


def packages_of(name):
    source = (HERE.parents[1] / "extras/src/translators.rs").read_text(encoding="utf-8")
    return re.findall(r'"([^"]+)"', re.search(rf"const {name}: [^=]+= ([^;]+);", source)[1])


def answer(t, title, button):
    wait(f"the question {title!r}", lambda: title in t.app.text(), 8)
    time.sleep(0.4)
    t.app.press(button, kind="button")


@check("the local translator is installed", "Local model row: Install or Uninstall, with progress", "An engine is chosen by itself after it installs", "After installing, that engine becomes the chosen one", "Install button for the local model in Settings", "Local model is M2M100 418M from Hugging Face",
       "Local model runs on the processor", "Each has its own folder; the user's Python is not changed", "Local model finds the language by itself")
def _(t):
    going = threading.Event()
    with World(t), Programs(t, python={"3.13": "3.13.5"}) as programs:
        usual = programs.of_python
        programs.of_python = lambda arguments: (going.wait(60) if "venv" in arguments else None, usual(arguments))[1]
        pane = open_engines(t, programs)
        page_says(t, "Not installed")
        pane.see(LOCAL_BUTTON).click()
        page_says(t, "Installing local translation dependencies...")
        has_label(t, LOCAL_BUTTON, "Cancel")
        going.set()
        says(t, "Open-source local ready", "Installed the local translator.", seconds=60)
        has_label(t, LOCAL_BUTTON, "Uninstall")
        is_saved(t, "TranslationModel", 2)
        root = DATA / "translate-local"
        same("what pip got", pips(), [[str(root / "env/Lib/site-packages"), ["install", "--disable-pip-version-check", *packages_of("LOCAL_PACKAGES")]]])
        same("the model", (root / "m2m100_ct2/made of.txt").read_text(), "facebook/m2m100_418M")
        same("what was asked of the user's own Python", [arguments for name, arguments in programs.asked if name == "py" and arguments[0] == "-3" and "install" in arguments], [])
        # It is used as it was installed.
        pane.close()
        reading.open_text(t)
        same("a German text", reading.translate(t, "Guten Tag"), "de: GUTEN TAG")
        same("an English text", reading.translate(t, "hello"), "en: HELLO")
        how = (root / "m2m100_ct2/how.txt").read_text()
        true(f"on the processor: {how}", "'device': 'cpu'" in how)


@check("a translator is removed", "Uninstalling an engine asks first", "Uninstall asks first", "Uninstall deletes the local model's folder", "Uninstall deletes the Argos folder", "Argos Translate row: Install or Uninstall, with progress", "Install button for Argos in Settings", "Argos 1.11.0 comes from the Python package site")
def _(t):
    with World(t), Programs(t, python={"3.13": "3.13.5"}) as programs:
        pane = open_engines(t, programs)
        for name, folder, done, question, gone, engine in ((LOCAL_BUTTON, "translate-local", "Open-source local ready", "Uninstall open-source local translation", "Open-source local removed", 2),
                                                           (ARGOS_BUTTON, "argos", "Argos ready", "Uninstall Argos Translate", "Argos removed", 0)):
            pane.see(name).click()
            says(t, done, seconds=60)
            is_saved(t, "TranslationModel", engine)
            true("its folder", (DATA / folder / "env").exists())
            has_label(t, name, "Uninstall")
            pane.see(name).click()
            answer(t, question, "Cancel")
            time.sleep(1)
            true("it is still there after Cancel", (DATA / folder / "env").exists())
            has_label(t, name, "Uninstall")
            pane.see(name).click()
            answer(t, question, "Uninstall")
            says(t, gone, seconds=20)
            true("its folder is gone", not (DATA / folder).exists())
            has_label(t, name, "Install")
        same("what pip got for Argos", pips()[1][1], ["install", "--disable-pip-version-check", "argostranslate==1.11.0"])


@check("an install of a translator is cancelled", "A running install can be cancelled", "Install button becomes Cancel while installing", "Cancelling removes the half install", "A stopped download never looks finished")
def _(t):
    with World(t), Programs(t, python={"3.13": "3.13.5"}) as programs:
        programs.pip = "hangs"
        pane = open_engines(t, programs)
        pane.see(LOCAL_BUTTON).click()
        half = DATA / "translate-local/env/Lib/site-packages/half of it.txt"
        wait("half of it is there", half.exists, 40)
        has_label(t, LOCAL_BUTTON, "Cancel")
        # Until then it could be the second half of a double click on Install.
        time.sleep(0.8)
        pane.see(LOCAL_BUTTON).click()
        wait("it is gone", lambda: not (DATA / "translate-local/env").exists(), 12)
        has_label(t, LOCAL_BUTTON, "Install")
        page_says(t, "Not installed")
        same("messages", t.app.messages(), [])
        is_saved(t, "TranslationModel", 1)
        t.app.restart()
        pane = Pane(t, "OCR")
        pane.see(LOCAL_BUTTON)
        has_label(t, LOCAL_BUTTON, "Install", 40)


@check("a translator needs Python", "Missing Python is installed on the way")
def _(t):
    with World(t), Programs(t) as programs:
        pane = open_engines(t, programs)
        pane.see(ARGOS_BUTTON).click()
        says(t, "Argos ready", "Installed Argos Translate.", seconds=60)
        same("what was installed first", [one[2] for one in programs.installs()], [PYTHON])


@check("a translator cannot be installed", "Failed: \"That didn't work. Please try again.\"", "Long error texts are cut to 260 letters", "State is remembered after a restart", errors=True)
def _(t):
    long = "".join(f"word{n:03} " for n in range(100)).strip()
    with World(t), Programs(t, python={"3.13": "3.13.5"}) as programs:
        programs.pip = long
        pane = open_engines(t, programs)
        pane.see(ARGOS_BUTTON).click()
        text = t.app.message("Argos install failed", 60)
        has_label(t, ARGOS_BUTTON, "Install")
        page_says(t, "That didn't work. Please try again. Details were logged.")
        true(f"what it says: {text!r}", "Check Settings and retry Argos Translate." in text and "word001" in text)
        detail = text[text.index("word000"):].split("\n")[0]
        true(f"{len(detail)} letters", len(detail) <= 260)
        t.app.restart()
        pane = Pane(t, "OCR")
        pane.see(ARGOS_BUTTON)
        page_says(t, "That didn't work. Please try again. Details were logged.", 40)
        has_label(t, ARGOS_BUTTON, "Install")


@check("Quit during an install", "Closing OddSnap stops running installs", "Quitting stops downloads and installs of extra parts")
def _(t):
    going, during = held(90)
    with World(t), Programs(t, during=during) as programs:
        open_page(t, programs)
        row_label(t, "Python", "Install").click()
        wait("winget is asked", programs.installs, 8)
        time.sleep(1)
        t.app.quit()
        wait("winget is stopped", lambda: programs.stopped, 5)


@check("OddSnap ended during an install", "OddSnap closed during an install: \"Interrupted. Retry from Settings.\"")
def _(t):
    going, during = held(90)
    with World(t), Programs(t, during=during) as programs:
        open_page(t, programs)
        row_label(t, "Python", "Install").click()
        wait("winget is asked", programs.installs, 8)
        jobs = lambda: {job["Key"]: job for job in json.loads((DATA / "runtime-jobs.json").read_text(encoding="utf-8"))}
        true("it is written down as running", wait("the file", lambda: (DATA / "runtime-jobs.json").exists() and jobs()["runtime:python"]["IsRunning"]))
        t.app.stop()
        t.app.launch()
        found = wait("it is corrected", lambda: (job := jobs()["runtime:python"]) and not job["IsRunning"] and job)
        same("what it says", (found["Status"], found["LastSucceeded"]), ("Interrupted. Retry from Settings.", False))
        same("why", found["LastError"], "Python was interrupted because OddSnap closed before it finished. Retry from Settings.")
        Pane(t, "About")
        row_label(t, "Python", "Install")


@check("a model that is broken is repaired", "Broken model files are repaired once by themselves")
def _(t):
    with World(t), Programs(t, python={"3.13": "3.13.5"}) as programs:
        # The first try finds what an older one left, which is how the converter says it.
        broken = MADE["translate-local"]["ctranslate2/converters.py"]
        once = STANDS / "said once"
        MADE["translate-local"]["ctranslate2/converters.py"] = broken.replace("        os.makedirs(folder)\n", f"        once = r'{once}'\n        if not os.path.exists(once):\n            open(once, 'w').close()\n            raise RuntimeError('output directory ' + folder + ' already exists')\n        os.makedirs(folder)\n")
        try:
            pane = open_engines(t, programs)
            root = DATA / "translate-local"
            pane.see(LOCAL_BUTTON).click()
            says(t, "Open-source local ready", seconds=70)
            true("it failed once", once.exists())
            same("installs of the packages", len(pips()), 1)
            true("the model is there", (root / "m2m100_ct2/model.bin").stat().st_size > 1024 ** 2)
        finally:
            MADE["translate-local"]["ctranslate2/converters.py"] = broken


@check("Argos of an older OddSnap", "Argos from an older OddSnap, in the user's Python, is removed too", "Rows say \"Checking install state...\" until it is known", "Uninstall cannot be cancelled")
def _(t):
    with World(t), Programs(t, python={"3.13": "3.13.5"}) as programs:
        t.app.stop()
        shutil.rmtree(DATA / "argos", ignore_errors=True)
        own = STANDS / "own"
        environment(own)
        for name, text in MADE["argos"].items():
            file = own / "Lib/site-packages" / name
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
        pane = open_page(t, programs, "OCR", {"TranslationModel": 0})
        pane.see(ARGOS_BUTTON)
        page_says(t, "Checking install state...")
        true("the button waits too", t.app.part(ARGOS_BUTTON, window=SETTINGS).has("disabled"))
        waits.set()
        has_label(t, ARGOS_BUTTON, "Uninstall", 30)
        true("the text is another one", bare("Argos TranslateInstalled") in written(t))
        pane.see(ARGOS_BUTTON).click()
        answer(t, "Uninstall Argos Translate", "Uninstall")
        page_says(t, "Uninstalling Argos Translate...")
        true("the button is off meanwhile", t.app.part(ARGOS_BUTTON, window=SETTINGS).has("disabled"))
        leaves.set()
        says(t, "Argos removed", seconds=20)
        same("it is gone from there", (own / "Lib/site-packages/argostranslate").exists(), False)
        true("the user's Python stays", (own / "Scripts/python.exe").exists())
        has_label(t, ARGOS_BUTTON, "Install")


@check("Google Translate", "Google's own error text is shown", "To: the app language by default", "From: Auto-detect by default", errors=True, settings=reading.READ | {"TranslationModel": 1, "GoogleTranslateApiKey": "my key"})
def _(t):
    host = "translation.googleapis.com"
    with World(t, {host: (200, said(data={"translations": [{"translatedText": "Bonjour"}]}))}) as world:
        t.app.start(reading.READ | {"TranslationModel": 1, "GoogleTranslateApiKey": "my key", "InterfaceLanguage": "en"})
        reading.open_text(t)
        same("the translation", reading.translate(t, "hello"), "Bonjour")
        one = world.asked[0]
        same("where", (one.method, one.path), ("POST", "/language/translate/v2?key=my%20key"))
        # Without "source" Google finds it itself.
        same("what is asked", one.body.decode(), "q=hello&target=en&format=text")
        world.answers[host] = (400, said(error={"message": "API key my key is not valid."}))
        reading.type_text(t, "again")
        t.app.press("Translate", window=reading.WINDOW, kind="button")
        reading.says(t, "Error: API key [redacted] is not valid.")
        same("the key in the log", "my key" in t.app.log() or "my%20key" in t.app.log(), False)
        world.answers[host] = (503, "")
        reading.type_text(t, "again and again")
        t.app.press("Translate", window=reading.WINDOW, kind="button")
        reading.says(t, "Error: Google Translate request failed (503).")
        # The language of the app is the usual one to translate into.
        t.app.stop()
        world.answers[host] = (200, said(data={"translations": [{"translatedText": "Hallo"}]}))
        world.asked.clear()
        t.app.start(reading.READ | {"TranslationModel": 1, "GoogleTranslateApiKey": "k", "InterfaceLanguage": "de"})
        with reading.Shown(t, reading.text_picture([reading.FOX])) as shown:
            reading.take(t, "text", shown.place)
            t.app.window("Textaufnahme", 15)
        time.sleep(1)
        t.app.press("\u00dcbersetzen", window="Textaufnahme", kind="button")
        wait("Google is asked", lambda: world.asked, 10)
        true(f"into German: {world.asked[0].body}", b"target=de" in world.asked[0].body)


@check("Google Translate does not answer", "Google gives up after 30 seconds", errors=True)
def _(t):
    left = threading.Event()
    with World(t, {"translation.googleapis.com": lambda one: left.wait(80) and None}) as world:
        try:
            t.app.start(reading.READ | {"TranslationModel": 1, "GoogleTranslateApiKey": "my key"})
            reading.open_text(t)
            reading.type_text(t, "hello")
            t.app.press("Translate", window=reading.WINDOW, kind="button")
            began = wait("Google is asked", lambda: world.asked, 10)[0].at
            time.sleep(began + 26 - time.time())
            true("it still waits after 26 seconds", "Error: " not in t.app.text(reading.WINDOW))
            reading.says(t, "Error: Translation did not finish. Check your connection or try a shorter selection.", 12)
        finally:
            left.set()


@check("the languages to translate", "List of languages plus Auto-detect", settings=reading.READ)
def _(t):
    reading.open_text(t)
    source = (HERE.parents[1].parent / "src/OddSnap/Services/TranslationService.cs").read_text(encoding="utf-8-sig")
    wanted = re.findall(r'\(?"([a-z]{2,5}(?:-[A-Za-z]+)?)"\s*,\s*"([^"]+)"\)?', source[source.index("SupportedLanguages"):][:4000])
    true(f"the list of the C# app: {wanted[:3]}", len(wanted) >= 40)
    t.app.press("Translate from", window=reading.WINDOW, kind="button")
    seen, same_again = [], 0
    for _ in range(90):
        # A list that is closed tells its own choice too.
        now = [part.name for part in t.app.parts() if part.kind == "list item" and part.is_shown and part.name != "Local model"]
        new = [name for name in now if name not in seen]
        seen += new
        same_again = 0 if new else same_again + 1
        if same_again > 4 and seen:
            break
        keys("down", "down", "down", pause=0.03)
        time.sleep(0.15)
    same("the languages", sorted(seen), sorted({name for _, name in wanted} | {"Auto-detect"}))
    same("the first one", seen[0], "Auto-detect")


# The speech model

HUGGING = "huggingface.co"
MODEL = "/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-base-q5_1.bin"
MODEL_SIZE = 59_707_625
CAPTIONS, TRY_AGAIN = "Add captions automatically", "The speech model could not be downloaded. Turn this off and on to try again."


def parts_of_model():
    folder = DATA / "captions"
    return [file.name for file in folder.iterdir()] if folder.exists() else []


@check("the speech model is loaded", "Add captions automatically: on or off, default off", "Turning captions on downloads the model and shows the percent", "Speech model can't be changed while it downloads", "A failed model download shows how to try again", "Models come from Hugging Face, ggerganov/whisper.cpp", "Fast model is the default",
       "Turning on automatic captions downloads the model and shows percent", "Failed there: \"The speech model could not be downloaded. Turn this off and on to try again.\"", "Half a download is deleted (Services/CaptionService", errors=True, fresh=True)
def _(t):
    # Of the right size, and nothing is right in it.
    bad, half = bytes(MODEL_SIZE), Halfway(0.4)
    with World(t, {HUGGING: lambda one: half(one, bad)}) as world:
        begin(t)
        pane = Pane(t, "Recording")
        pane.flip(CAPTIONS, "CaptionRecordings", True)
        page_says(t, "Downloading the speech model, 40%", 20)
        same("what was asked", [(one.host, one.path) for one in world.asked], [(HUGGING, MODEL)])
        true("the other model cannot be chosen", pane.see("Speech model", LIST).has("disabled"))
        same("files meanwhile", parts_of_model(), ["ggml-base-q5_1.bin.part"])
        half.go()
        page_says(t, TRY_AGAIN, 30)
        wait("nothing of it stays", lambda: not parts_of_model())
        true("the log says why", "The download was damaged. Try again." in t.app.log())
        true("the list is back", not pane.see("Speech model", LIST).has("disabled"))
        # Off and on tries again.
        world.asked.clear()
        half = Halfway(0.1)
        pane.flip(CAPTIONS, "CaptionRecordings", False)
        pane.flip(CAPTIONS, "CaptionRecordings", True)
        page_says(t, "Downloading the speech model, 10%", 20)
        true("the old text is gone", TRY_AGAIN not in t.app.text(SETTINGS))
        t.app.quit()
        wait("the end of OddSnap ends it", lambda: half.left, 5)


@check("the speech model for one recording", "Closing the editor stops the download", "A download is checked; a bad one says \"The download was damaged. Try again.\"", "Failure: \"Captions could not be made.\" with Try again", settings=recording.PLAIN, errors=True)
def _(t):
    bad, half = bytes(MODEL_SIZE), Halfway(0.5)
    with World(t, {HUGGING: lambda one: half(one, bad)}) as world:
        t.app.start(recording.PLAIN)
        shutil.rmtree(DATA / "captions", ignore_errors=True)
        recording.edited(t, recording.made("tone.mp4", 6, sound=True))
        t.app.press("Captions", window=recording.EDITING)
        t.app.press("Download, 60 MB", window=recording.EDITING)
        wait("it loads", lambda: half.began, 15)
        text = lambda: t.app.text(recording.EDITING)
        wait("it says so", lambda: "Downloading the speech model..." in text())
        half.go()
        wait("why it failed", lambda: "Captions could not be made." in text() and "The download was damaged. Try again." in text(), 30)
        same("what stays", parts_of_model(), [])
        half = Halfway(0.5)
        t.app.press("Try again", window=recording.EDITING)
        wait("it loads again", lambda: half.began, 15)
        same("asked", [one.path for one in world.asked], [MODEL, MODEL])
        time.sleep(0.5)
        keys("esc")
        t.app.no_window(recording.EDITING)
        wait("the download is stopped", lambda: half.left, 5)
        wait("nothing of it stays", lambda: not parts_of_model())


# Commands, start and log

@check("commands that open a window", "settings, open-settings: opens Settings", "history: opens History")
def _(t):
    for command in ("settings", "open-settings"):
        t.app.run(command)
        t.app.window(SETTINGS, 12)
        t.app.calm()
        t.app.no_window(SETTINGS)
    t.app.run("history")
    t.app.part("History category", window=SETTINGS, seconds=12)


@check("commands that capture", "capture, area: opens the capture screen", "fullscreen, screen: takes the whole screen", "scan, qr: scans a code", settings=reading.READ)
def _(t):
    for command in ("capture", "area"):
        t.app.capture(command)
        drag(300, 300, 460, 390)
        same(f"what {command} took", t.picture(count=1).size, (160, 90))
        for file in t.files():
            file.unlink()
        t.app.calm()
    for command in ("fullscreen", "screen"):
        t.app.run(command)
        same(f"what {command} took", t.picture(count=1).size, monitor())
        for file in t.files():
            file.unlink()
        t.app.calm()
    with reading.Shown(t, reading.code_picture(*reading.QR)) as shown:
        for command in ("scan", "qr"):
            copy()
            reading.take(t, command, shown.place)
            wait(f"{command} reads it", lambda: copied_text() == reading.QR_TEXT, 12)
            t.app.calm()


@check("commands for a sticker and scrolling", "sticker: makes a sticker", "scroll: scrolling capture", settings=recording.PLAIN)
def _(t):
    with World(t, {"api.remove.bg": (200, more_uploads.cut_out())}):
        more_uploads.stickers(t, more_uploads.REMOVE_BG)
        more_uploads.cut(t)
        more_uploads.is_cut(t.file("png"))
    t.app.start(recording.PLAIN)
    shutil.rmtree(CAPTURES, ignore_errors=True)
    with recording.Scroller(t):
        recording.scrolling(t)
        for _ in range(4):
            recording.turn(-120)
            time.sleep(0.3)
        keys("enter")
        picture = t.picture(seconds=20)
        true(f"{picture.size} is higher than what was seen", picture.size[1] > recording.VIEW[3] - recording.VIEW[1] + 100)


@check("the log of a start", "One text file a day, in the logs folder next to the settings", "The start time and slow steps are written in ms; the release test waits for \"perf.startup\"")
def _(t):
    t.app.stop()
    folder = DATA / "logs"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir()
    old = folder / "oddsnap-20260101.log"
    of_old = b"[2026-01-01 10:00:00.000] [INFO] of another day\r\n"
    old.write_bytes(of_old)
    t.app.launch()
    t.app.capture()
    keys("esc")
    today = folder / f"oddsnap-{time.strftime('%Y%m%d')}.log"
    wait("the log of today", today.exists)
    same("files", sorted(file.name for file in folder.iterdir()), sorted({old.name, today.name}))
    text = today.read_text(encoding="utf-8")
    line = r"(?m)^\[\d{4}-\d\d-\d\d \d\d:\d\d:\d\d\.\d{3}\] \[INFO\] %s: \d+\.\d ms"
    for what in (r"perf\.startup", r"perf\.capture\.overlay-shown"):
        true(f"{what} in {text[-600:]}", re.search(line % what, text))
    same("the old one", old.read_bytes(), of_old)


@check("no window at the start", "Runs in the background with an icon by the clock; no main window opens")
def _(t):
    t.app.restart()
    time.sleep(3)
    same("windows", t.app.windows(), [])
    true("its icon", t.app.tray_place())


@check("shortcuts that are changed while it runs", "They start working at once after a change, without a restart")
def _(t):
    # Settings that are brought in from a file, so nothing but the running program changes them.
    begin(t)
    old, new = WORK / "old keys.json", WORK / "new keys.json"
    now = json.loads((DATA / "settings.json").read_text(encoding="utf-8-sig"))
    new.write_text(json.dumps(now | {"HotkeyModifiers": 3, "HotkeyKey": 0x4B}), encoding="utf-8")
    pane = Pane(t, "General")
    pane.see("Import settings", BUTTON).click()
    settings_page.choose_file(t, new)
    says(t, "Settings imported")
    pane.close()
    t.page.to_front()
    keys("alt+shift+s")
    time.sleep(1)
    same("the old shortcut", t.app.overlay(), None)
    keys("ctrl+alt+k")
    wait("the capture screen", t.app.overlay)
    keys("esc")


@check("one capture at a time", "Only one capture runs at a time")
def _(t):
    t.app.capture()
    first = t.app.overlay()
    # Another tool is chosen in the one that is open.
    for command in ("text", "color", "capture"):
        t.app.run(command)
    time.sleep(1)
    w, h = monitor()
    same("capture screens", [one.handle for one in t.app.windows("OddSnap") if one.size[0] >= w and one.size[1] >= h], [first.handle])
    drag(300, 300, 460, 390)
    same("what it took", t.picture().size, (160, 90))
    time.sleep(0.5)
    same("a second one", (t.app.overlay(), len(t.files())), (None, 1))


# The camera

@check("a computer without a camera", "Without a camera the page says \"No camera found.\"", "Show camera in recordings: on or off, default off")
def _(t):
    asked = subprocess.run(["powershell", "-NoProfile", "-c", "@(Get-PnpDevice -Class Camera,Image -PresentOnly -ErrorAction SilentlyContinue).Count"], capture_output=True, text=True)
    same("cameras of this computer", asked.stdout.strip(), "0")
    begin(t)
    pane = Pane(t, "Recording")
    pane.see("No camera found.", TEXT)
    switch = pane.see("Show camera in recordings", SWITCH)
    true("it is off", switch.has("off"))
