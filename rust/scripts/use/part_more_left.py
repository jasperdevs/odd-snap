"""The last lines that a person can notice and no other check had seen: a real pen, undo while typing, all shortcuts, when memory is
given back, when the settings are written, FFmpeg that stands still, and how a few things look."""
import math
import winreg

from base import *

# The tools of the other files, without their checks. They are forgotten again, so their own part still brings its checks.
BEFORE, THERE = len(CHECKS), set(sys.modules)
import part_editor2 as editor  # noqa: E402
import part_history as past  # noqa: E402
import part_more_app as extra  # noqa: E402
import part_more_last as last  # noqa: E402
import part_more_unseen as unseen  # noqa: E402
import part_overlay as finding  # noqa: E402
import part_preview as shown  # noqa: E402
import part_reading as reading  # noqa: E402
import part_recording as films  # noqa: E402
import part_settings as page  # noqa: E402
import part_settings2 as page2  # noqa: E402
import part_setup as setup  # noqa: E402
import part_uploads as uploads  # noqa: E402
del CHECKS[BEFORE:]
for _name in set(sys.modules) - THERE:
    if _name.startswith("part_"):
        del sys.modules[_name]

seen, mine, Pane, begin = shown.seen, page.mine, page.Pane, page.begin
PLAIN, SETTINGS = films.PLAIN, "Settings"


# The editor

@editor.check("undo while typing", "Ctrl+Z while typing takes back the typed text first, then the drawings")
def _(t):
    e = editor.opened(t)
    keys("r")
    e.draw(300, 60, 380, 120)
    e.draw(420, 60, 500, 120)
    # Below the bar for text, which has a red dot.
    # Not the gray "Type here..." that comes when there are none.
    def letters():
        seen = pixels(e.seen())[102:150, 40:280].astype(int)
        return int((seen[..., 0] - seen[..., 1] > 100).sum())

    second = lambda: editor.red_in(e.seen(), 410, 50, 510, 130)
    editor.typing(e, "HHHHH")
    true(f"both are there: {letters(), second()}", letters() > 400 and second() > 300)
    keys("ctrl+z")
    # The caret can stay.
    wait("the letters are gone", lambda: letters() < 150, 3)
    true(f"the drawings stay: {second()}", second() > 300)
    keys("ctrl+z")
    wait("then the last drawing is gone", lambda: second() < 20, 3)
    keys("enter", "esc")
    same("what is kept", editor.kinds(e.drawings()), ["rectshape"])


class Pointer(ctypes.Structure):
    """What a pen says, as Windows wants it from a program that plays one. The end is only room, which a finger needs."""
    _fields_ = [("type", ctypes.c_uint32), ("gap", ctypes.c_uint32), ("kind", ctypes.c_uint32), ("id", ctypes.c_uint32), ("frame", ctypes.c_uint32), ("flags", ctypes.c_uint32),
                ("device", ctypes.c_void_p), ("window", ctypes.c_void_p), ("at", wintypes.POINT), ("places", ctypes.c_int32 * 6), ("time", ctypes.c_uint32), ("history", ctypes.c_uint32),
                ("data", ctypes.c_int32), ("keys", ctypes.c_uint32), ("count", ctypes.c_uint64), ("change", ctypes.c_uint64),
                ("pen_flags", ctypes.c_uint32), ("mask", ctypes.c_uint32), ("pressure", ctypes.c_uint32), ("rotation", ctypes.c_uint32), ("tilt", ctypes.c_int32 * 2), ("room", ctypes.c_uint32 * 6)]


def with_pen(points):
    """Draws this on the screen with a pen that Windows makes up."""
    same("the size of what is told", ctypes.sizeof(Pointer), 152)
    create, put = user32.CreateSyntheticPointerDevice, user32.InjectSyntheticPointerInput
    create.restype, create.argtypes = ctypes.c_void_p, [ctypes.c_uint32, ctypes.c_ulong, ctypes.c_uint32]
    put.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_uint32]
    user32.DestroySyntheticPointerDevice.argtypes = [ctypes.c_void_p]
    pen = create(3, 1, 1)
    true("Windows makes a pen", pen)

    def tell(at, flags, pressure=512):
        one = Pointer(type=3, kind=3, flags=flags, at=wintypes.POINT(*map(int, at)), mask=1, pressure=pressure)
        true(f"Windows takes what the pen does: {ctypes.GetLastError()}", put(pen, ctypes.byref(one), 1))
        time.sleep(0.02)

    try:
        # Near, down, moving, up and away.
        tell(points[0], 0x20002, 0)
        tell(points[0], 0x10006)
        for at in points[1:]:
            tell(at, 0x20006)
        tell(points[-1], 0x40002, 0)
        tell(points[-1], 0x20000, 0)
    finally:
        user32.DestroySyntheticPointerDevice(pen)
    time.sleep(0.4)


@editor.check("a pen gets its exact points", "A pen always gets its exact points, without smoothing", settings={"SmoothFreehand": True})
def _(t):
    corners = [(60, 60), (160, 220), (260, 60), (360, 220)]
    steps = [(x + (right - x) * n / 8, y + (bottom - y) * n / 8) for (x, y), (right, bottom) in zip(corners, corners[1:]) for n in range(8)] + corners[-1:]
    for is_pen in (True, False):
        e = editor.opened(t)
        keys("d")
        if is_pen:
            with_pen([e.at(*step) for step in steps])
        else:
            e.path(*corners, steps=8)
        done = e.drawings()
        same("drawn", editor.kinds(done), ["drawstroke"])
        same(f"exact with {'a pen' if is_pen else 'the mouse'}", bool(done[0]["PreservePoints"]), is_pen)
        if is_pen:
            for x, y in corners:
                near = min(math.hypot(x - a, y - b) for a, b in done[0]["Points"])
                true(f"the corner {x, y} is one of its points ({near:.1f} away)", near <= 1.5)
        t.app.calm()
        shutil.rmtree(CAPTURES, ignore_errors=True)


@seen("the text of a very large picture", "Very large pictures are shrunk first, to 6000 pixels or 12 megapixels", buttons=shown.EXTRAS)
def _(t):
    # Larger than Windows reads at all.
    picture = Image.new("RGB", (12000, 1500), "white")
    reading.ImageDraw.Draw(picture).text((400, 500), reading.FOX, font=reading.font(200), fill=(20, 20, 20))
    copy(picture)
    e = editor.Editor(t, picture, lambda: t.app.run("paste"))
    same("the size of the file", e.save().size, (12000, 1500))
    shown.of_picture(t)
    copy()
    shown.press(t, "Copy text")
    text = " ".join(wait("the text is copied", copied_text, 40).split())
    same("the text", text, reading.FOX)


# Shortcuts

OWN_KEYS = {"Ruler": "9", "Center": "1", "Scan": "2", "Sticker": "3", "Fullscreen": "4", "ActiveWindow": "5", "ScrollCapture": "6", "AiRedirect": "7"}
TOGETHER = {"free": "8", "_recordGif": "0", "_lastRegion": "q", "_pinLast": "w", "_recent": "e", "_toolbar": "d", "_copyOnly": "z"}
ALL_KEYS = {f"{name}HotkeyModifiers": 7 for name in OWN_KEYS} | {f"{name}HotkeyKey": ord(key) for name, key in OWN_KEYS.items()} | {"ToolHotkeys": {name: [7, ord(key.upper())] for name, key in TOGETHER.items()}}


@seen("all 19 shortcuts", "19 shortcuts: capture, text, color, scan, sticker, center, freeform, ruler, record, record GIF, fullscreen, active window, scroll, AI, last area, pin last, recent, toolbar, copy only", "Shows \"Drag to select scrolling area\" at the top of the monitor with the pointer",
      settings=PLAIN | ALL_KEYS)
def _(t):
    press = lambda name: keys(f"ctrl+alt+shift+{(OWN_KEYS | TOGETHER)[name]}")

    def leave():
        keys("esc")
        t.app.no_overlay()
        time.sleep(0.3)

    # Those that open the capture screen with their tool.
    for shortcut, tool in (("alt+shift+s", "rect"), ("alt+shift+t", "ocr"), ("alt+shift+c", "picker"), ("Scan", "scan"), ("Sticker", "sticker"), ("Center", "center"), ("free", "free"), ("Ruler", "ruler"), ("AiRedirect", None)):
        before = len(t.app.log())
        press(shortcut) if shortcut in OWN_KEYS | TOGETHER else keys(shortcut)
        wait(f"the capture screen for {shortcut}", t.app.overlay)
        if tool:
            wait(f"the tool for {shortcut}: {t.app.log()[before:][-300:]}", lambda: re.search(rf"mode={tool}\b", t.app.log()[before:]), 3)
        leave()
    # Those with an area for something else.
    press("ScrollCapture")
    wait("the screen to choose an area", t.app.overlay)
    # The words are only drawn, so a program finds none of them.
    time.sleep(0.4)
    middle = monitor()[0] // 2
    around = pixels(screen((middle - 90, 28, middle + 90, 46))).astype(int)
    light, dark = float((around.min(axis=-1) > 235).mean()), int((around.max(axis=-1) < 90).sum())
    true(f"words on a light panel at the top, in the middle: {light:.2f} light, {dark} dark pixels", light > 0.6 and dark > 100)
    leave()
    for shortcut, ending in (("alt+shift+r", None), ("_recordGif", ".gif")):
        press(shortcut) if shortcut in TOGETHER else keys(shortcut)
        wait(f"the screen to choose an area for {shortcut}", t.app.overlay)
        time.sleep(0.4)
        drag(*films.AREA)
        wait(f"the bar of the recording for {shortcut}", lambda: films.bar(t.app), 10)
        time.sleep(1.5)
        films.stop(t)
        found = films.saved(t).suffix
        true(f"{shortcut} makes {found}", found == ending if ending else found != ".gif")
        t.app.calm()
    # Those that take a picture.
    keys("alt+shift+s")
    wait("the capture screen", t.app.overlay)
    drag(300, 300, 400, 360)
    same("an area", place_of(t.picture()), (300, 300, 400, 360))
    press("_lastRegion")
    same("the last area", place_of(t.picture(count=2)), (300, 300, 400, 360))
    press("_pinLast")
    t.app.window(shown.PINNED)
    t.app.calm()
    press("Fullscreen")
    same("the whole screen", t.picture(count=3).size, monitor())
    t.app.calm()
    t.page.to_front()
    press("ActiveWindow")
    true("the window", t.picture(count=4).width > 1000)
    t.app.calm()
    copy()
    press("_copyOnly")
    wait("the capture screen", t.app.overlay)
    drag(500, 300, 640, 380)
    same("what is copied", place_of(wait("a copied picture", copied_picture)), (500, 300, 640, 380))
    time.sleep(1)
    same("and no file", len(t.files("png")), 4)
    # And those with a window of their own.
    for name, title in (("_recent", shown.RECENT), ("_toolbar", finding.BAR)):
        press(name)
        t.app.window(title)
        time.sleep(0.4)
        press(name)
        t.app.no_window(title)


# When memory is given back

def keeps(t, seconds, what):
    """Longer than the 20 seconds that are at least between two times."""
    most, end = setup.working_set(t), time.time() + seconds
    while time.time() < end:
        now = setup.working_set(t)
        if now < most * 0.6:
            raise Fail(f"{what}: it gave memory back, {most >> 20} MB became {now >> 20}")
        most = max(most, now)
        time.sleep(0.2)


@check("memory stays while it is used", "It does not give memory back during a capture, recording, upload or while a window of its own is in use", settings=PLAIN | uploads.AUTO)
def _(t):
    server = uploads.web()
    slow = server.answer = uploads.Slow(uploads.link(server))
    uploads.to_custom(t, server, top=PLAIN | {"AutoUploadVideos": False})
    try:
        t.app.capture()
        keeps(t, 24, "with the capture screen open")
        keys("esc")
        t.app.no_overlay()
        setup.next_drop(t, 45)
        films.record(t)
        keeps(t, 24, "while it records")
        films.stop(t)
        films.saved(t)
        t.app.calm()
        setup.next_drop(t, 45)
        file = uploads.take(t)
        wait("the upload began", lambda: server.asked, 10)
        keeps(t, 24, "while it uploads")
        slow.go()
        uploads.link_of(t, file)
        t.app.calm()
        setup.next_drop(t, 45)
        # Only a capture starts the waiting.
        t.app.capture()
        keys("esc")
        t.app.no_overlay()
        pane = Pane(t, "Capture")
        keeps(t, 24, "with the settings in front")
        pane.close()
        setup.next_drop(t, 45)
    finally:
        slow.go()


@mine("fast capture keeps everything ready", "Fast capture: on or off, default off, works after a restart", "Fast capture keeps everything in memory, unless OddSnap uses over 384 MB")
def _(t):
    begin(t)
    Pane(t, "Capture").flip("Fast capture", "FastCapture", True)
    t.app.restart()
    pane = Pane(t, "Capture")
    true("it is still on", pane.see("Fast capture", page.SWITCH).has("on"))
    pane.close()
    t.app.capture()
    drag(300, 300, 400, 360)
    same("a capture", place_of(t.picture()), (300, 300, 400, 360))
    t.app.calm()
    # Without it, memory goes back after 10 seconds, and after 20 more at the latest.
    keeps(t, 38, "with Fast capture")
    t.app.capture()
    drag(300, 300, 420, 360)
    same("one more", place_of(t.picture(count=2)), (300, 300, 420, 360))


# When the settings are written

def last_area(t):
    return tuple(page.saved(t, f"LastCaptureRegion{name}") for name in ("X", "Y", "Width", "Height"))


@check("the last area is written a moment later", "Changes are written 0.35 seconds after the last one")
def _(t):
    for n in range(3):
        area = 300, 300, 400 + 10 * n, 360
        wanted = area[0], area[1], area[2] - area[0], area[3] - area[1]
        t.app.capture()
        drag(*area, release=False)
        before = time.time()
        mouse_up()
        wait("the last area in the file", lambda: last_area(t) == wanted, 5, 0.02)
        after = (DATA / "settings.json").stat().st_mtime - before
        true(f"written after {after:.2f} seconds", 0.33 <= after <= 2)
        t.app.calm()


@check("closing writes at once", "Closing the app writes at once")
def _(t):
    answer = ctypes.c_size_t()
    for n in range(6):
        area = 300, 300, 400 + 10 * n, 360
        wanted = area[0], area[1], area[2] - area[0], area[3] - area[1]
        t.app.capture()
        drag(*area)
        # OddSnap has to know the area, but the 0.35 seconds may not be over. That is hard to meet, so there are more tries.
        time.sleep(0.1 + 0.04 * n)
        was = last_area(t)
        user32.SendMessageTimeoutW(t.app.tray_window(), 0x16, 1, 0, 0, 20000, ctypes.byref(answer))
        now = last_area(t)
        # Windows would do this now.
        t.app.stop()
        t.app.launch()
        if was != wanted and now == wanted:
            break
    else:
        raise Fail(f"the last area was never written when Windows ended it; the last time it was {was} before and {now} after that, not {wanted}")
    shutil.rmtree(CAPTURES, ignore_errors=True)
    t.app.run("last")
    same("the last area after a start", place_of(t.picture()), area)


@check("a capture while the settings cannot be written", "If that can't be saved, the capture still goes on", errors=True)
def _(t):
    was = last_area(t)
    with page2.held(DATA / "settings.json", 1):
        shown.shoot(t, (300, 300, 460, 390))
        same("the capture", place_of(t.picture()), (300, 300, 460, 390))
        wait("it could not write the settings", lambda: "settings.save" in t.new_log(), 5)
        same("the settings", last_area(t), was)
        t.app.run("last")
        same("it still knows the area", place_of(t.picture(count=2)), (300, 300, 460, 390))
        same("messages", t.app.messages(), [])


# Recording

@check("no border around the screen", "No yellow border from Windows on Windows 11", settings=PLAIN)
def _(t):
    w, h = monitor()
    # Not the bottom, where the clock is.
    edges = [(0, 0, w, 6), (0, 0, 6, h - 80), (w - 6, 0, w, h - 80)]
    # Everything outside of the area gets darker, so only the color tells.
    yellow = lambda edge: float(((lambda p: (p[..., 0] > 140) & (p[..., 1] > 120) & (p[..., 2] < 90))(pixels(screen(edge)))).mean())
    before = [yellow(edge) for edge in edges]
    films.record(t)
    try:
        for _ in range(4):
            time.sleep(0.5)
            for edge, old in zip(edges, before):
                now = yellow(edge)
                true(f"the edge {edge} of the screen gets no yellow: {old:.3f} became {now:.3f}", now < old + 0.05)
    finally:
        films.stop(t)
    films.saved(t)


@check("FFmpeg that stands still", "Saving waits as long as FFmpeg still works, and gives up after 30 idle seconds", settings=PLAIN, errors=True)
def _(t):
    films.record(t)
    time.sleep(1)
    held = unseen.suspended(t)
    try:
        began = time.time()
        films.stop(t)
        told = lambda: next((text for title, text in t.app.messages() if title == "Recording error"), None)
        while time.time() - began < 25:
            same(f"what it says after {time.time() - began:.0f} seconds", told(), None)
            time.sleep(1)
        text = wait("it gives up", told, 30, 0.3)
        print("     ", f"after {time.time() - began:.1f} seconds: {text!r}")
        true(f"what it says: {text!r}", "could not finish the recording" in text)
    finally:
        for one in held:
            try:
                win32api.TerminateProcess(one, 1)
            except win32api.error:
                # OddSnap ended it itself.
                pass
    # And everything goes on.
    t.app.calm()
    films.record(t)
    time.sleep(1)
    films.stop(t)
    true("the next recording", films.about(films.saved(t))["length"] > 0.5)


NO_BUTTONS = {f"Show{name}": False for name in ("Close", "Pin", "Save", "AiRedirect", "Share", "Float")}


@seen("the picture on the preview of a recording", "Preview uses the first picture, or the one at 0.4 seconds", settings=PLAIN | {"ToastDurationSeconds": 10}, buttons=NO_BUTTONS)
def _(t):
    with films.Clock(t):
        films.record(t, films.CLOCK)
        time.sleep(3)
        films.stop(t)
        file = films.saved(t)
        left, top, right, _ = t.app.preview().area
        move(5, 500)

        def on_it():
            # It is twice as wide as high, like the clock.
            return films.told(screen((left, top, right, top + (right - left) // 2)))
        shows = wait("the clock on the preview", on_it, 6)
    first = WORK / "first of it.png"
    films.tell("ffmpeg", "-y", "-v", "error", "-i", file, "-frames:v", "1", first)
    with Image.open(first) as picture:
        start = films.told(picture.convert("RGB"))
    after = (shows - start) & 0xFFFF
    true(f"it is from {after / 100} seconds after the start", after <= 60 or after >= 0xFFFF - 20)


# History

@check("old captures go when the settings open", "Opening Settings also cleans up history in the background", settings={"AutoIndexImages": False})
def _(t):
    past.begin(t, past.shot("new.png", 60), past.shot("old.png", 86400 - 30), more={"HistoryRetention": 1})
    same("at the start", past.names_in_db(t), ["new.png", "old.png"])
    # It becomes a day old while OddSnap runs.
    time.sleep(31)
    same("nothing was cleaned up by itself", past.names_in_db(t), ["new.png", "old.png"])
    t.app.run("settings")
    page.the_window(t)
    wait("the old one is gone", lambda: past.names_in_db(t) == ["new.png"], 8)


@check("the newest pictures are read first", "Two pictures are read at a time, newest first", settings={"AutoIndexImages": True})
def _(t):
    ages = [500, 100, 900, 300, 1100, 700, 200, 1000, 400, 800, 1200, 600]
    past.begin(t, *(past.shot(f"n{age:04}.png", age, text=f"Number {age}", size=(1600, 1000)) for age in ages))
    past.open_page(t)
    done = lambda: list(past.readings(t).values())
    age_of = lambda row: int(Path(row["filePath"]).stem[1:])
    wait("all of them are read", lambda: len(done()) == len(ages), 90, 0.5)
    found = [age_of(row) for row in sorted(done(), key=lambda row: row["indexedAt"])]
    # Of two that are read together, any can be ready first.
    true(f"the order: {found}", all(abs(n - found.index(age)) <= 3 for n, age in enumerate(sorted(ages))))


@check("every kind is kept", "Screenshots, GIFs, videos and stickers are kept", settings={"AutoIndexImages": False})
def _(t):
    past.begin(t, past.shot("a.png", 60), past.shot("b.gif", 60, 1), past.shot("c.mp4", 70, 3, b"x" * 99), past.shot("d.png", 60, 2))
    t.app.capture()
    drag(300, 300, 460, 390)
    name = t.file("png").name
    wait("the new one is in history", lambda: name in past.names_in_db(t))
    t.app.restart()
    past.open_page(t)
    for wanted in ("a.png", name):
        past.card(t, wanted)
    past.choose(t, "History category", past.VIDEOS)
    past.card(t, "b.gif", "GIF")
    past.card(t, "c.mp4", "video")
    past.choose(t, "History category", past.STICKERS)
    past.card(t, "d.png", "sticker")


@check("the ... of a card comes with the pointer", "A \"...\" button shows on pointing or focus", settings={"AutoIndexImages": False})
def _(t):
    past.begin(t, past.shot("a.png", 60))
    window = past.open_page(t)
    away = window.area[0] + 100, window.area[3] - 60
    one = past.card(t, "a.png")
    move(*one.middle)
    time.sleep(0.5)
    button = wait("the ...", lambda: next((part for part in t.app.parts(SETTINGS) if part.name == "Open history item actions" and one.left <= part.left and part.right <= one.right + 6 and part.top >= one.top), None))
    dots = button.left + 4, button.top + 4, button.right - 4, button.bottom - 4

    def is_there():
        picture = pixels(screen(dots)).mean(axis=-1)
        return int((abs(picture - numpy.median(picture)) > 40).sum()) > 5

    wait("it is there while the pointer is on the card", is_there, 3)
    move(*away)
    wait("it is gone without the pointer", lambda: not is_there(), 3)
    t.app.part("Screenshot history search", window=SETTINGS).click()
    move(*away)
    for _ in range(25):
        keys("tab")
        if past.card(t, "a.png").has("keyboard"):
            break
    else:
        raise Fail("Tab does not come to the card")
    wait("it is there with the keyboard on the card", is_there, 3)


@check("recordings open elsewhere without FFmpeg", "What can't be edited opens in the default app (App/App.RecentCaptures.cs:50", "What can't be edited opens in the default app (UI/Settings/Media/SettingsWindow.MediaCard.cs:417",
       settings={"AutoIndexImages": False})
def _(t):
    got, helper, kinds = WORK / "watched.txt", WORK / "watches.py", r"Software\Classes"
    got.unlink(missing_ok=True)
    helper.write_text(f"import sys; open({str(got)!r}, 'a', encoding='utf-8').write(sys.argv[1] + '\\n')", encoding="utf-8")
    winreg.SetValue(winreg.HKEY_CURRENT_USER, rf"{kinds}\.mkv", winreg.REG_SZ, "UseTest")
    winreg.SetValue(winreg.HKEY_CURRENT_USER, rf"{kinds}\UseTest\shell\open\command", winreg.REG_SZ, f'"{sys.executable}" "{helper}" "%1"')
    ctypes.windll.shell32.SHChangeNotify(0x08000000, 0, None, None)
    video = past.shot("a video.mkv", 60, 3, b"x" * 99)
    past.begin(t, video)
    films.without_ffmpeg(t)

    def opened(times):
        # A Windows that was asked once can take its own player the next time.
        plays = lambda: next((one for one in windows_of() if "Media Player" in one.title and one.handle not in before), None)
        count = lambda: got.exists() and got.read_text(encoding="utf-8").lower().split("\n").count(video.path.lower()) >= times
        # Windows can ask first which program it is, because this one is new.
        found = wait(f"the other program got it {times} times, or Windows asks", lambda: count() or plays() or past.question_which_app(t), 40)
        if isinstance(found, Window):
            win32gui.PostMessage(found.handle, win32con.WM_CLOSE, 0, 0)
            return
        if found is not True:
            time.sleep(0.5)
            question = past.question_which_app(t)
            next(part for part in question if part.is_shown and part.name.startswith("Python")).click()
            time.sleep(0.4)
            next(part for part in question if part.is_shown and part.name == "Just once").click()
        wait(f"the other program got it {times} times", count, 15)

    before = {one.handle for one in windows_of()}
    past.open_page(t, past.VIDEOS)
    past.card(t, "a video.mkv", "video").click()
    opened(1)
    # The menu says what is missing, because "Edit" was asked for.
    past.do(t, past.card(t, "a video.mkv", "video"), "Edit")
    t.app.message("Editing recordings needs FFmpeg")
    win32gui.PostMessage(t.app.window(SETTINGS).handle, win32con.WM_CLOSE, 0, 0)
    t.app.no_window(SETTINGS)
    window = shown.recent(t)
    click(*window.row(0))
    keys("enter")
    opened(2)


# How it looks

def missing(picture, inside, outside):
    """How many pixels of this corner are not there because it is round."""
    inside, outside = numpy.array(inside, float), numpy.array(outside, float)
    way = inside - outside
    covered = ((pixels(picture) - outside) @ way / (way @ way)).clip(0, 1)
    return float((1 - covered).sum())


@check("round corners and the space at the edge", "Corners are 8 on floating panels and 4 on buttons", "Space at the window edge is 24, in small floating panels 16", fresh=True)
def _(t):
    # A circle leaves out this much of its corner.
    left_out = lambda radius: radius * radius * (1 - math.pi / 4)
    pink = Image.new("RGB", (1700, 240), (255, 0, 255))
    with reading.Shown(t, pink, (110, 0)):
        t.app.capture()
        first = t.app.part("Select", window="OddSnap")
        # On the bar, but on no button.
        move(first.left - 2, first.middle[1])
        time.sleep(0.5)
        chosen = wait("the chosen tool", lambda: next((part for part in t.app.parts("OddSnap") if part.is_shown and part.kind == "button" and part.has("on")), None))
        seen_now = screen((0, 0, monitor()[0], 240))
        outside = editor.at(seen_now, first.left - 24, first.middle[1])
        inside = editor.at(seen_now, first.left - 2, first.middle[1])
        # Without its shadow.
        is_bar = (abs(pixels(seen_now)[:, 110:1810] - inside).max(axis=-1) < 40)
        left, top, right, bottom = editor.box(is_bar)
        left, right = left + 110, right + 110
        for name, corner in (("left", (left, top, left + 8, top + 8)), ("right", (right - 8, top, right, top + 8))):
            found = missing(seen_now.crop(corner), inside, outside)
            true(f"the {name} corner of the bar leaves out {found:.1f} pixels, not {left_out(8):.1f}", abs(found - left_out(8)) < 4)
        left, top, right, bottom = chosen.area
        found = missing(seen_now.crop((left, top, left + 6, top + 6)), editor.at(seen_now, chosen.middle[0], top + 2), inside)
        true(f"the corner of the chosen button leaves out {found:.1f} pixels, not {left_out(4):.1f}", abs(found - left_out(4)) < 2.2)
        keys("esc")
        t.app.no_overlay()
    t.app.run("pin")
    t.app.message("Nothing to pin yet")
    card = shown.cards(t)[0].area
    title = t.app.part("Nothing to pin yet", window="OddSnap", kind="text")
    # The icon before the text comes first.
    row = pixels(screen((card[0] + 4, title.top, title.left - 2, title.bottom))).astype(int)
    drawn = numpy.flatnonzero((abs(row - row[0, 0]).max(axis=-1) > 60).any(axis=0))
    true(f"the icon starts 16 after the edge, or a little later: {drawn[:3] + 4}", len(drawn) and 15 <= drawn[0] + 4 <= 19)
    t.app.calm()
    pane = Pane(t, "Capture", large=False)
    # The menu at the side is 220 wide.
    title = next(part for part in pane.read() if page.TEXT(part) and part.name == "Capture" and part.left > pane.area[0] + 200)
    true(f"the page at {title.left} starts 24 after the menu at {pane.area[0] + 220}", abs(title.left - pane.area[0] - 244) <= 1)


@mine("fonts for Chinese, Japanese and Korean", "Chinese, Japanese and Korean get their own fonts")
def _(t):
    fonts = Path(os.environ["WINDIR"]) / "Fonts"
    for file in ("msyh.ttc", "YuGothR.ttc", "malgun.ttf"):
        true(f"Windows has {file}", (fonts / file).exists())
    # The same signs, which each of these countries writes in its own way.
    words, looks = "\u76f4\u9aa8\u89d2\u6d77\u753b", {}
    for language in ("en", "zh-Hans", "ja", "ko"):
        window = last.in_language(t, language, 3, HidePrivateInfo=True, PrivateInfoKeywords=words)
        box = last.see(t, window, lambda part: page.EDIT(part) and part.value == words)
        looks[language] = last.ink_in(last.inside(box))
    alike = {language: round(last.alike(looks["zh-Hans"], look), 3) for language, look in looks.items()}
    print("     ", "like the Chinese ones:", alike)
    true(f"English takes the Chinese ones: {alike}", alike["en"] > 0.98)
    true(f"Japanese and Korean do not: {alike}", alike["ja"] < 0.95 and alike["ko"] < 0.95 and last.alike(looks["ja"], looks["ko"]) < 0.95)


# Settings

@mine("a preview button follows after 2 pixels", "A drag starts after moving 2 pixels")
def _(t):
    begin(t)
    layout = page.Layout(t)

    def push(by):
        """Presses the button, moves this far and lets go."""
        # The tip of the last time is gone after this.
        move(20, 700)
        time.sleep(0.5)
        x, y = layout.button("Save").middle
        move(x, y)
        time.sleep(0.3)
        mouse_down()
        time.sleep(0.2)
        for n in range(1, by + 1):
            move(x + n, y)
            time.sleep(0.1)
        mouse_up()
        time.sleep(0.5)

    push(1)
    true("1 pixel is a click, which picks it up", layout.spots())
    # Its tip has the same name.
    button = lambda: next(part for part in layout.pane.all if part.name == "Save button" and part.is_shown and part.kind == "button")
    layout.read()
    button().click()
    time.sleep(0.8)
    if layout.spots():
        part = button()
        move(*part.middle)
        time.sleep(0.4)
        mouse_down()
        time.sleep(0.15)
        mouse_up()
        time.sleep(0.8)
        raise Fail(f"a click right after one pixel does not let it go again, and a slow one {'does not either' if layout.spots() else 'does'}: {part}, {win32gui.GetCursorPos()}")
    # The first move after the press can only say where it starts.
    push(3)
    same("3 pixels are a drag, which ends when it is let go", layout.spots(), {})
    layout.pane.flip("Auto-pin screenshot previews", "AutoPinPreviews", True)
    same("it is where it was", page.saved(t, "ToastButtons.SaveSlot"), 7)


@check("Cancel on the card for FFmpeg", "The card's Install button turns into Cancel while it installs")
def _(t):
    _, during = extra.held()
    with extra.World(t), extra.Programs(t, during=during) as programs:
        pane = extra.open_page(t, programs, "Recording")
        button = pane.see("Install FFmpeg")
        extra.has_label(t, "Install FFmpeg", "Install")
        button.click()
        wait("winget is asked", programs.installs, 8)
        extra.has_label(t, "Install FFmpeg", "Cancel")
        # A second click right after the first does nothing.
        time.sleep(1)
        pane.see("Install FFmpeg").click()
        wait("winget is stopped", lambda: programs.stopped, 8)
        extra.has_label(t, "Install FFmpeg", "Install")
        same("messages", [title for title, _ in t.app.messages() if title != "Installing FFmpeg"], [])


# Uploads

@check("no upload when private text could not be looked for", "If that check fails, it says so and does not upload", settings=uploads.AUTO, errors=True)
def _(t):
    server = uploads.web()
    server.answer = uploads.link(server)
    # So many stars that the search for this word gets too large to be made.
    for words, goes in (("a" + "*" * 60_000, False), ("zebra", True)):
        server.asked.clear()
        uploads.to_custom(t, server, top=reading.COPIES | {"HidePrivateInfo": True, "PrivateInfoKeywords": words})
        with reading.Shown(t, reading.text_picture([reading.FOX])) as there:
            t.app.capture()
            drag(*there.place)
            t.app.no_overlay()
            file = t.file("png", seconds=30)
            if goes:
                uploads.link_of(t, file)
                same("uploads", len(server.asked), 1)
            else:
                text = t.app.message("Private info was not hidden", 20)
                true(f"what it says: {text!r}", "it was not uploaded" in text)
                time.sleep(3)
                same("uploads", server.asked, [])
                same("the link", uploads.row_of(t, file)["upload_url"], None)
        t.app.calm()
