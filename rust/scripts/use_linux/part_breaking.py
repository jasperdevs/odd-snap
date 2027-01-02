"""What nobody should do, and people do anyway: two things at once, folders that are gone, broken files, and hours of use."""
from base import *

NAMES = ["a picture of 12000 × 9000", "a picture of 1 × 1 and one of 1 × 3000", "very long names and strange letters", "damaged settings", "a damaged history",
         "the history is locked by another program", "the folder for captures is a file"]
shared = borrow("breaking", NAMES)
still_works = shared.still_works


def is_saved_or_told(t, folder):
    t.app.capture()
    t.take()
    t.app.message("Save failed")
    same("copied anyway", place_of(wait("a copied picture", copied_picture)), FREE)
    same("files there", list(folder.glob("*")) if folder.exists() else [], [])


@check("a folder that cannot be made", "A failed save shows \"Save failed\" and a preview that stays", settings={"SaveDirectory": "/proc/nowhere", "ToastDurationSeconds": 1.5}, errors=True)
def _(t):
    is_saved_or_told(t, Path("/proc/nowhere"))
    time.sleep(4)
    true("a preview stays", any(one.size[1] >= 100 for one in t.app.corner()))


@check("a folder that is locked", errors=True, settings={"SaveDirectory": str(WORK / "locked")})
def _(t):
    folder = WORK / "locked"
    folder.mkdir(exist_ok=True)
    folder.chmod(0o500)
    try:
        true("this user is not root", not os.access(folder, os.W_OK))
        is_saved_or_told(t, folder)
    finally:
        folder.chmod(0o700)
    t.app.calm()
    t.app.capture()
    t.take()
    wait("it saves again once the folder is open", lambda: list(folder.glob("*.png")))


@check("a folder that is deleted between two captures")
def _(t):
    still_works(t)
    shutil.rmtree(CAPTURES)
    still_works(t)


@check("settings that cannot be written", errors=True)
def _(t):
    before = (DATA / "settings.json").read_bytes()
    DATA.chmod(0o500)
    (DATA / "settings.json").chmod(0o400)
    try:
        still_works(t)
        true("it answers", t.app.answers())
        same("the file", (DATA / "settings.json").read_bytes(), before)
    finally:
        DATA.chmod(0o700)
        (DATA / "settings.json").chmod(0o600)


@check("a capture while the settings are open", "Settings and other windows are in screenshots by default", "With that setting off, they are left out")
def _(t):
    t.app.run("settings")
    t.app.window(SETTINGS, 12)
    # The window manager puts it in its place first.
    time.sleep(0.8)
    at_x, at_y = t.app.window(SETTINGS).middle
    area = (at_x - 60, at_y - 40, at_x + 60, at_y + 40)
    was = screen(area)
    t.app.capture()
    t.take(area)
    to_screen, to_page = differs(t.picture(), was), differs(t.picture(), page_picture(area))
    true(f"the settings at {area} are in the picture: {to_screen:.2f} is not as on the screen, {to_page:.2f} not as the page", to_screen < 0.02 and to_page > 0.5)
    t.app.start({"ShowOddSnapUiInScreenshots": False})
    t.app.run("settings")
    t.app.window(SETTINGS, 12)
    time.sleep(0.8)
    at_x, at_y = t.app.window(SETTINGS).middle
    t.app.capture()
    area = (at_x - 60, at_y - 40, at_x + 60, at_y + 40)
    t.take(area)
    same("the page, not the settings", place_of(t.picture(count=2)), area)
    true("the settings are still open", t.app.windows(SETTINGS))


@check("a capture while an editor asks about its changes")
def _(t):
    file = WORK / "asked.png"
    plain((700, 460), (60, 120, 200), file)
    editor = Editor(t, file, (60, 120, 200))
    editor.tool("Rectangle")
    editor.drag(100, 100, 300, 240)
    editor.window.close()
    t.app.window("Discard changes?")
    keys("alt+shift+s")
    time.sleep(1)
    if t.app.overlay():
        drag(100, 100, 160, 150)
        t.app.no_overlay()
    t.app.press("Discard", window="Discard changes?")
    t.app.no_window(EDITOR)
    still_works(t)


@check("the file of an open editor is deleted, and then saved")
def _(t):
    file = WORK / "gone.png"
    # Not white, as the bar above it is.
    plain((700, 460), (60, 120, 200), file)
    editor = Editor(t, file, (60, 120, 200))
    editor.tool("Black out")
    editor.drag(290, 190, 410, 270)
    file.unlink()
    keys("ctrl+s")
    wait("there is a file again, or it says why not", lambda: file.exists() or t.files() or t.app.corner(), 8)
    found = file if file.exists() else (t.files() or [None])[-1]
    true("nothing is lost", found or t.app.windows(EDITOR))
    if found:
        time.sleep(0.5)
        with Image.open(found) as picture:
            same("the middle is black", picture.convert("RGB").getpixel((350, 230)), (0, 0, 0))


@check("many commands at once")
def _(t):
    for word in ("settings", "recent", "history", "color", "ocr", "capture", "settings", "toolbar") * 2:
        t.app.run(word, wait_for=False)
    time.sleep(4)
    keys("esc")
    still_works(t)


@check("the clipboard is taken by another program all the time")
def _(t):
    ends = threading.Event()

    def take():
        while not ends.is_set():
            subprocess.run(["xclip", "-selection", "clipboard", "-i"], input=b"mine", stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=10)
            time.sleep(0.03)

    other = threading.Thread(target=take, daemon=True)
    other.start()
    try:
        t.app.capture()
        t.take()
        same("the file", place_of(t.picture()), FREE)
    finally:
        ends.set()
        other.join(10)
    still_works(t)


def _settings(t):
    t.app.run("settings")
    t.app.window("OddSnap Settings").close()
    t.app.no_window("OddSnap Settings")


def _editor(t):
    file = WORK / "again.png"
    if not file.exists():
        plain((1400, 900), (60, 120, 200), file)
    t.app.run("open", file)
    t.app.window(EDITOR).close()
    t.app.no_window(EDITOR)


def _pin(t):
    t.app.run("pin")
    t.app.window("Pinned capture")
    t.app.calm()


def _capture(t):
    t.app.run("fullscreen")
    wait("a preview", t.app.corner)
    t.app.calm()


def _recent(t):
    t.app.run("recent")
    time.sleep(0.7)
    t.app.run("recent")
    wait("nothing is open", lambda: not t.app.windows(), 5)


def _text(t):
    t.app.capture("text")
    keys("esc")
    t.app.no_overlay()


@check("every window again and again: what stays in memory", settings={"FastCapture": False, "ToastDurationSeconds": 1})
def _(t):
    _capture(t)

    def rested():
        # It is given back ten seconds after the last use, and at most every twenty.
        time.sleep(31)
        return t.app.memory()
    grown = {}
    for name, use in (("settings", _settings), ("the editor", _editor), ("a pin", _pin), ("captures", _capture), ("recent", _recent), ("reading text", _text)):
        use(t), use(t)
        before = rested()
        for _ in range(10):
            use(t)
        after = rested()
        print(f"      {name}: {before[0] >> 20} to {after[0] >> 20} MB, open files {before[1]} to {after[1]}", flush=True)
        if after[0] > before[0] + (25 << 20) or after[1] > before[1] + 5:
            grown[name] = f"{before[0] >> 20} to {after[0] >> 20} MB, {before[1]} to {after[1]} files"
    same("what stays after ten times", grown, {})


@check("100 captures: speed and memory", settings={"ToastDurationSeconds": 1})
def _(t):
    seen, waits = [], []
    for n in range(100):
        began = time.time()
        keys("alt+shift+s", pause=0)
        wait("the capture screen", t.app.overlay, every=0.005)
        waits.append(time.time() - began)
        time.sleep(0.05)
        if n % 5 == 4:
            keys("esc")
        else:
            drag(300, 300, 700, 600, steps=3)
        t.app.no_overlay()
        if n % 25 == 24:
            time.sleep(3)
            seen.append(t.app.memory())
            print("     ", n + 1, f"memory {seen[-1][0] >> 20} MB, {seen[-1][1]} open files", f"| capture screen after {1000 * sorted(waits[-25:])[12]:.0f} ms", flush=True)
    files = wait("80 files", lambda: len(t.files()) == 80 and t.files(), 20)
    same("different names", len({file.name for file in files}), 80)
    first, last = seen[1], seen[-1]
    true(f"memory {first[0] >> 20} to {last[0] >> 20} MB", last[0] < first[0] * 1.25 + (30 << 20))
    true(f"open files {first[1]} to {last[1]}", last[1] <= first[1] + 15)
