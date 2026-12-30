"""Recordings, looked at with ffprobe, and the History page: open, search, copy, select and delete."""
import math

from base import *

PLAIN = {
    "RecordingFormat": 1, "RecordingQuality": 0, "RecordingFps": 30, "GifFps": 15, "RecordDesktopAudio": False, "RecordMicrophone": False, "RecordWebcam": False,
    "AdjustRecordingArea": False, "RecordingCountdownSeconds": 0, "OpenEditorAfterRecording": False, "TrimRecordings": False, "ShowCursor": False,
    "ShowClicksInRecordings": False, "ShowKeysInRecordings": False, "MaxRecordingMegabytes": 0, "SaveHistory": True,
}
AREA = (400, 300, 640, 460)
SIZE = (240, 160)


def tell(*arguments):
    done = subprocess.run([str(one) for one in arguments], capture_output=True, timeout=120)
    if done.returncode:
        raise Fail(f"{arguments[0]}: {done.stderr.decode(errors='replace')[-500:]}")
    return done.stdout


def about(file):
    found = json.loads(tell("ffprobe", "-v", "error", "-show_streams", "-show_format", "-of", "json", file))
    video = next(stream for stream in found["streams"] if stream["codec_type"] == "video")
    return SimpleNamespace(codec=video["codec_name"], size=(video["width"], video["height"]), length=float(found["format"]["duration"]),
                           kinds=[stream["codec_type"] for stream in found["streams"]])


def frame_at(file, seconds=0.0):
    w, h = about(file).size
    raw = tell("ffmpeg", "-v", "error", "-ss", seconds, "-i", file, "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgb24", "-")
    true(f"a picture at {seconds} seconds", len(raw) == w * h * 3)
    return numpy.frombuffer(raw, numpy.uint8).reshape(h, w, 3).astype(int)


def around(values):
    """The middle of numbers that start again after 255."""
    angles = values * (2 * math.pi / 256)
    return math.atan2(numpy.sin(angles).mean(), numpy.cos(angles).mean()) * 256 / (2 * math.pi) % 256


def is_from(picture, x, y, by=4):
    """Whether its left top corner was there on the page. A video changes the colors a little, so the middle of all counts."""
    down, right = numpy.mgrid[:picture.shape[0], :picture.shape[1]]
    found = around(picture[..., 0] - right), around(picture[..., 1] - down)
    off = [abs((one - want + 128) % 256 - 128) for one, want in zip(found, (x & 255, y & 255))]
    true(f"it is from {x}, {y} (off by {off[0]:.1f}, {off[1]:.1f})", max(off) <= by)


def choose(t, *how):
    """Opens the screen to choose what is recorded."""
    if how:
        t.app.run(*how)
    else:
        keys("option+shift+r")
    wait("the screen to choose an area", t.app.overlay)
    time.sleep(0.4)


def record(t, *how, area=AREA):
    choose(t, *how)
    drag(*area)
    t.app.part("Stop", seconds=12)
    time.sleep(0.4)
    return time.time()


def stop(t):
    keys("option+shift+r")
    wait("the bar is gone", lambda: not t.app.find("Stop"), 8)
    return time.time()


def saved(t, ending="mp4", count=1):
    """The file, when all of it is written: then it is copied."""
    file = t.file(ending, count, seconds=30)
    wait("the recording is copied as a file", lambda: str(file.resolve()) in [str(Path(one).resolve()) for one in copied_files()], 20)
    return file


def nothing_is_left(t):
    time.sleep(1)
    same("the bar", t.app.find("Stop"), None)
    same("files", t.files(), [])
    same("the clipboard", clipboard_kinds(), [])


@check("start and stop with the shortcut", "Videos go to a \"Videos\" folder inside the save folder", "Missing save folder is made (Capture/RecordingForm.Recording.cs:97", "The file is copied to the clipboard (App/App.Capture.cs:232",
       "Recording is added to History when History is on", "Bar with a red dot and Stop, Pause and Discard buttons", "With none, recording starts at once", "Last picture lasts until the moment of Stop",
       "A finished recording shows its first picture with \"GIF recorded\" or \"Video recorded\"", settings=PLAIN)
def _(t):
    true("there is no folder", not CAPTURES.exists())
    began = record(t)
    for name in ("Pause", "Discard"):
        t.app.part(name)
    time.sleep(3)
    ended = stop(t)
    file = saved(t)
    same("where", file, CAPTURES / "Videos" / "shot.mp4")
    found = about(file)
    same("codec, size and streams", (found.codec, found.size, found.kinds), ("h264", SIZE, ["video"]))
    true(f"{found.length:.1f} seconds long, recorded for {ended - began:.1f}", ended - began - 1 < found.length < ended - began + 1.8)
    is_from(frame_at(file), 400, 300)
    is_from(frame_at(file, found.length - 0.5), 400, 300)
    t.app.message("Video recorded")
    wait("history has it", lambda: str(file) in [row["file_path"] for row in t.app.history()])


@check("pause and go on", "Pause button stops the clock and becomes Resume", "Paused time is cut out, with no gap in picture or sound", settings=PLAIN)
def _(t):
    began = record(t)
    time.sleep(1.5)
    t.app.press("Pause")
    paused = time.time()
    t.app.part("Resume")
    time.sleep(4)
    t.app.press("Resume")
    resumed = time.time()
    t.app.part("Pause")
    time.sleep(1.5)
    ended = stop(t)
    real = (paused - began) + (ended - resumed)
    length = about(saved(t)).length
    true(f"{length:.1f} seconds long, {real:.1f} without the pause of {resumed - paused:.1f}", real - 1.2 < length < real + 1.8)


@check("the buttons Stop and Discard", "Discard deletes the file, without asking", settings=PLAIN)
def _(t):
    record(t)
    time.sleep(1)
    t.app.press("Discard")
    nothing_is_left(t)
    record(t)
    time.sleep(1)
    t.app.press("Stop")
    same("the size", about(saved(t)).size, SIZE)


@check("GIF", "GIFs go to the save folder itself", "Videos go in a Videos folder inside it, GIFs do not", "A separate GIF shortcut always records GIF, whatever the setting", "GIFs repeat forever",
       settings=PLAIN | {"ToolHotkeys": {"_recordGif": [7, 0x47]}})
def _(t):
    keys("cmd+option+shift+g")
    wait("the screen to choose an area", t.app.overlay)
    time.sleep(0.4)
    drag(*AREA)
    t.app.part("Stop", seconds=12)
    time.sleep(2)
    keys("cmd+option+shift+g")
    file = saved(t, "gif")
    same("where", file.parent, CAPTURES)
    found = about(file)
    same("codec and size", (found.codec, found.size), ("gif", SIZE))
    true(f"{found.length:.1f} seconds long", 1 < found.length < 4.5)
    data = file.read_bytes()
    at = data.find(b"NETSCAPE2.0")
    true("it repeats", at > 0)
    same("how often, and 0 is forever", data[at + 13:at + 15], b"\0\0")


@check("WebM and MKV", "WebM uses VP9, quality 22")
def _(t):
    for number, ending, codec in ((2, "webm", "vp9"), (3, "mkv", "h264")):
        t.app.start(PLAIN | {"RecordingFormat": number})
        t.page.to_front()
        record(t)
        time.sleep(1.5)
        stop(t)
        found = about(saved(t, ending))
        same(f"codec and size of {ending}", (found.codec, found.size), (codec, SIZE))
        t.app.calm()


@check("the commands record and gif", "record: starts or stops recording in the chosen format", "gif: starts a GIF recording, or stops the recording that runs", settings=PLAIN)
def _(t):
    for word, ending in (("record", "mp4"), ("gif", "gif")):
        record(t, word)
        time.sleep(1)
        t.app.run(word)
        wait(f"{word} stops it", lambda: not t.app.find("Stop"))
        saved(t, ending)
        t.app.calm()


@check("the format is changed before", "Click a format button to switch format", "Tab goes to the next format, wrapping around", "Switching format counts for this recording only; the setting stays", settings=PLAIN)
def _(t):
    choose(t)
    t.app.press("GIF")
    drag(*AREA)
    t.app.part("Stop", seconds=12)
    time.sleep(1)
    stop(t)
    saved(t, "gif")
    t.app.calm()
    choose(t)
    keys("tab", "tab")
    drag(*AREA)
    t.app.part("Stop", seconds=12)
    time.sleep(1)
    stop(t)
    saved(t, "mkv")
    same("the setting", t.app.settings()["RecordingFormat"], 1)


@check("Esc and the right area before it starts", "Esc cancels while choosing, adjusting or counting down", "Arrow keys move the area 1 pixel", "Shift+arrow keys resize it 1 pixel at the bottom right", "Enter starts recording (Capture/RecordingForm.Area.cs:98",
       "Cancel button closes without recording", settings=PLAIN | {"AdjustRecordingArea": True})
def _(t):
    choose(t)
    keys("esc")
    t.app.no_overlay()
    choose(t)
    drag(*AREA)
    t.app.part("Record", seconds=8)
    keys("esc")
    t.app.no_overlay()
    choose(t)
    drag(*AREA)
    t.app.press("Cancel", seconds=8)
    t.app.no_overlay()
    nothing_is_left(t)
    choose(t)
    # The colors of the page jump at 512, to the right and down. Both are in this area.
    drag(400, 420, 640, 580)
    t.app.part("Record", seconds=8)
    keys("right", "right", "down", "shift+right", "shift+right", "shift+down", "shift+down", "enter")
    t.app.part("Stop", seconds=12)
    time.sleep(1.2)
    stop(t)
    file = saved(t)
    same("the size", about(file).size, (242, 162))
    picture = frame_at(file)
    is_from(picture, 402, 421)
    # A video changes colors by more than a pixel of the page does. The jumps stay where they are.
    light = picture @ (0.299, 0.587, 0.114)
    jumps = [int(abs(numpy.diff(light.mean(axis=side))).argmax()) + 1 for side in (0, 1)]
    same("where the page jumps", jumps, [512 - 402, 512 - 421])


@check("the countdown", "Enter starts now", "Number is never in the recording", settings=PLAIN | {"RecordingCountdownSeconds": 3})
def _(t):
    choose(t)
    drag(*AREA)
    t.app.part("Start now", seconds=4)
    keys("esc")
    wait("it is cancelled", lambda: not t.app.find("Start now"))
    nothing_is_left(t)
    choose(t)
    drag(*AREA)
    began = time.time()
    t.app.part("Start now", seconds=4)
    t.app.part("Stop", seconds=10)
    true(f"it waited {time.time() - began:.1f} s", 2.2 < time.time() - began < 7)
    time.sleep(1)
    stop(t)
    is_from(frame_at(saved(t)), 400, 300)
    t.app.calm()
    choose(t)
    drag(*AREA)
    t.app.part("Start now", seconds=4)
    began = time.time()
    keys("enter")
    t.app.part("Stop", seconds=10)
    true(f"at once: {time.time() - began:.1f} s", time.time() - began < 2.2)
    t.app.press("Discard")


@check("keys and clicks go to the page while recording", "Mouse and keyboard go back to the app below when recording starts", "Esc does nothing once recording runs", "Clicks go through the darkness (Capture/RecordingSurroundings.cs:69", settings=PLAIN)
def _(t):
    began = record(t)
    keys("j", "esc")
    click(800, 640)
    wait("the page gets both keys and the click", lambda: len(t.page.heard(began, "key")) >= 2 and t.page.heard(began, "press"))
    same("the keys", [event["key"] for event in t.page.heard(began, "key")], ["j", "Escape"])
    true("it still records", t.app.find("Stop"))
    # macOS leaves the dark windows out of every picture, so also out of those of this script. Only where they are can be seen.
    (w, h), (left, top, right, bottom) = monitor(), AREA
    dark = {(0, 0, w, top), (0, bottom, w, h), (0, top, left, bottom), (right, top, w, bottom)}
    there = [window.area for window in t.app.windows()]
    true(f"windows on all sides of the area: {there}", dark <= set(there))
    beside = (700, 560, 780, 620)
    same("the darkness in a picture", differs(screen(beside), page_at(beside)), 0.0)
    same("the inside", differs(screen((410, 310, 630, 450)), page_at((410, 310, 630, 450))), 0.0)
    t.app.press("Discard")


@check("a capture while recording", "Other captures do not show the darkness", settings=PLAIN)
def _(t):
    record(t)
    t.app.capture()
    t.app.take(660, 480, 860, 640)
    same("the capture", place_of(t.picture()), (660, 480, 860, 640))
    true("it still records", t.app.find("Stop"))
    time.sleep(0.5)
    stop(t)
    file = t.file("mp4", seconds=30)
    time.sleep(1)
    same("the size of the recording", about(file).size, SIZE)
    is_from(frame_at(file), 400, 300)


@check("what moves is in the recording", settings=PLAIN)
def _(t):
    with Page("notes") as notes:
        notes.to_front()
        x, y, _, _ = notes.window.area
        record(t, area=(x + 2, y + 40, x + 302, y + 140))
        time.sleep(1)
        notes.to_front()
        write("many letters are written here")
        time.sleep(1.2)
        stop(t)
        file = saved(t)
    first, last = frame_at(file), frame_at(file, about(file).length - 0.4)
    true("the letters came while it recorded", (abs(first - last).max(axis=-1) > 80).sum() > 200)


@check("quit while recording", "Quit while recording stops and saves the recording first", settings=PLAIN)
def _(t):
    record(t)
    time.sleep(1.5)
    t.app.tray("Quit")
    same("how it ended", t.app.wait_end(30), 0)
    found = about(t.file("mp4"))
    same("the size", found.size, SIZE)
    true(f"{found.length:.1f} seconds long", found.length > 0.8)


@check("a recording opens in its editor first", "Editor comes before copying, uploading and History", settings=PLAIN | {"OpenEditorAfterRecording": True})
def _(t):
    record(t)
    time.sleep(1.5)
    stop(t)
    t.app.window("Edit recording", seconds=20)
    time.sleep(1)
    same("copied before", copied_files(), [])
    t.app.press("Keep as is")
    t.app.no_window("Edit recording")
    same("the size", about(saved(t)).size, SIZE)


EDITING = "Edit recording"
IN_EDITOR = PLAIN | {"ToastButtons": {"ShowEdit": True}, "ToastDurationSeconds": 20}


def edited(t):
    """Opens the window with a film of 6 seconds in which every moment is different. The recording gets it as its file."""
    record(t)
    time.sleep(1)
    stop(t)
    file = saved(t)
    tell("ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=size=480x320:rate=30", "-t", 6, "-c:v", "libx264", "-pix_fmt", "yuv420p", file)
    t.app.press("Edit")
    t.app.window(EDITING, seconds=20)
    t.app.part("Timeline", window=EDITING, seconds=12)
    time.sleep(1)


def film_in(t):
    """The middle of the film in the window."""
    left, top, right, bottom = t.app.window(EDITING).area
    middle, down = (left + right) // 2, (top + bottom - round(190 * scale())) // 2
    wide, high = round(100 * scale()), round(60 * scale())
    return screen((middle - wide, down - high, middle + wide, down + high))


@check("a recording plays in its window", "The editor plays a recording itself", settings=IN_EDITOR)
def _(t):
    edited(t)
    keys("home", "space")
    t.app.part("Pause", window=EDITING)
    seen = []
    for _ in range(4):
        seen.append(film_in(t))
        time.sleep(0.35)
    others = [round(differs(one, other, 60), 3) for one, other in zip(seen, seen[1:])]
    # It is 6 seconds long, and a slow computer can be at its end before the last picture.
    true(f"the film goes on: {others}", min(others[:2]) > 0.02)
    if t.app.find("Pause", window=EDITING):
        keys("space")
    t.app.part("Play", window=EDITING)
    time.sleep(0.4)
    still = film_in(t)
    time.sleep(0.6)
    true("it stands still", differs(still, film_in(t)) < 0.01)


@check("the timeline and the film", "The timeline can be dragged", settings=IN_EDITOR)
def _(t):
    edited(t)
    left, top, right, _ = t.app.part("Timeline", window=EDITING).area
    side = round(14 * scale())
    at = lambda seconds: left + side + round((right - left - 2 * side) * seconds / 6)
    one, four, y = at(1), at(4), top + round(22 * scale())
    click(one, y)
    time.sleep(0.8)
    at_one = film_in(t)
    drag(one, y, four, y, release=False)
    wait("the film follows while the button is down", lambda: differs(at_one, film_in(t), 60) > 0.03)
    time.sleep(0.6)
    at_four = film_in(t)
    move((one + four) // 2, y), move(one, y)
    wait("and goes back", lambda: differs(at_one, film_in(t), 60) < 0.01)
    move(four, y)
    mouse_up()
    wait("it stays where it was let go", lambda: differs(at_four, film_in(t), 60) < 0.01)


@check("ten very short recordings", settings=PLAIN | {"RecordingFormat": 0})
def _(t):
    for n in range(10):
        choose(t)
        drag(*AREA)
        t.app.part("Stop", seconds=12)
        stop(t)
        t.file("gif", n + 1, 20)
    for file in t.files("gif"):
        same(f"the size of {file.name}", about(file).size, SIZE)


# History

def cards(t, kind="Screenshot"):
    """The names on the cards, as they are ordered."""
    begins = f"{kind} history item, ".lower()
    found = [part for part in t.app.parts("History") if part.kind == "AXButton" and part.is_shown and part.name.lower().startswith(begins)]
    return [part.name[len(begins):] for part in sorted(found, key=lambda part: (part.area[1], part.area[0]))]


def card(t, name, kind="Screenshot"):
    wait(f"the card of {name}", lambda: name in cards(t, kind))
    return next(part for part in t.app.parts("History") if part.is_shown and part.name.lower() == f"{kind} history item, {name}".lower())


def fill(t, *names, settings=None):
    """A capture for each name, one with another area than the next."""
    for n, name in enumerate(names):
        t.app.start({"FileNameTemplate": name, "AutoIndexImages": False} | (settings or {}))
        t.page.to_front()
        t.app.capture()
        t.app.take(300, 300, 460 + n * 40, 420)
        t.file(count=n + 1)
        wait(f"{name} in history", lambda: len(t.app.history()) == n + 1)
        t.app.calm()
        # Their order is by time.
        time.sleep(1)


def open_history(t):
    t.app.run("history")
    window = t.app.window("History", seconds=12)
    time.sleep(0.8)
    return window


def search(t, text):
    t.app.part("Screenshot history search", window="History").click()
    keys("cmd+a")
    write(text) if text else keys("back")
    time.sleep(0.6)


@check("the newest first, and a click opens one", "A click opens a capture for editing", fresh=True)
def _(t):
    fill(t, "apple", "banana", "cherry")
    open_history(t)
    wait("three cards", lambda: cards(t) == ["cherry.png", "banana.png", "apple.png"])
    card(t, "banana.png").click()
    window = t.app.window(EDITOR)
    time.sleep(0.6)
    t.app.tool("Black out")
    x, y = window.middle
    drag(x - 30, y - 30, x + 30, y + 10)
    keys("cmd+s")
    t.app.no_window(EDITOR)
    true("this file was changed", bool(changed(opened(CAPTURES / "banana.png"), (300, 300, 500, 420)).any()))
    same("the others were not", [place_of(opened(CAPTURES / f"{name}.png")) for name in ("apple", "cherry")], [(300, 300, 460, 420), (300, 300, 540, 420)])


@check("searching the history", "Pictures are found by file name and by the text in them", "One wrong letter is allowed from 4 letters, two from 8", "Escape clears the box", fresh=True)
def _(t):
    with Page("notes") as notes:
        notes.to_front()
        write("elephant parade")
        time.sleep(0.4)
        left, top, _, _ = notes.window.area
        t.app.start({"FileNameTemplate": "first", "AutoIndexImages": True})
        t.app.capture()
        t.app.take(left + 2, top + 32, left + 402, top + 132)
        t.file()
        t.app.calm()
    t.app.start({"FileNameTemplate": "second", "AutoIndexImages": True})
    t.app.capture()
    t.app.take()
    t.file(count=2)
    t.app.calm()
    open_history(t)
    wait("two cards", lambda: len(cards(t)) == 2)
    for word, wanted in (("second", ["second.png"]), ("secund", ["second.png"]), ("nothing like this", [])):
        search(t, word)
        wait(f"what {word!r} finds", lambda: cards(t) == wanted)
    search(t, "elephant")
    wait("the text in the picture is found", lambda: cards(t) == ["first.png"], 40)
    keys("esc")
    wait("all cards again", lambda: len(cards(t)) == 2)


@check("deleting from the menu and with the key", "Menu: Delete, which asks \"Delete capture?\"", "Delete deletes it after asking, or the selected ones in select mode", fresh=True)
def _(t):
    fill(t, "apple", "banana", "cherry")
    open_history(t)
    for how in ("esc", "Cancel", "Delete"):
        card(t, "apple.png").click("right")
        t.app.choose("Delete", wait("the menu", t.app.rows))
        wait("the question", lambda: "Delete capture?" in t.app.text())
        keys("esc") if how == "esc" else t.app.press(how, kind="AXButton")
        time.sleep(0.8)
        same(f"the file is there after {how}", (CAPTURES / "apple.png").exists(), how != "Delete")
    wait("its card is gone", lambda: cards(t) == ["cherry.png", "banana.png"])
    # The one that was opened last has the keys.
    card(t, "banana.png").click()
    t.app.window(EDITOR)
    keys("cmd+w")
    t.app.no_window(EDITOR)
    search(t, "")
    went = []
    while not went or went[-1][0] not in ("AXList", "AXGrid", "AXCollection"):
        true(f"Tab goes to the captures, not only to {went}", len(went) < 8)
        keys("tab")
        focus = ask(t.app.element, "AXFocusedUIElement")
        went.append((None, None) if focus is None else (ask(focus, "AXRole"), ask(focus, "AXDescription")))
    keys("delete")
    wait("the question", lambda: "Delete capture?" in t.app.text())
    true("which one", "banana.png" in t.app.text())
    t.app.press("Delete", kind="AXButton")
    wait("its card is gone", lambda: cards(t) == ["cherry.png"])
    same("rows", [Path(row["file_path"]).name for row in t.app.history()], ["cherry.png"])
    # They go to the Trash after the cards are gone.
    wait("only its file is left", lambda: [file.name for file in t.files()] == ["cherry.png"])


@check("copying from the menu", "Screenshots are copied as a picture", fresh=True)
def _(t):
    fill(t, "apple", "banana")
    open_history(t)
    copy()
    card(t, "apple.png").click("right")
    rows = wait("the menu", t.app.rows)
    name = next((row.name for row in rows if row.name.startswith("Copy") and "path" not in row.name), None)
    t.app.choose(true("a row to copy", name), rows)
    same("copied", place_of(wait("a copied picture", copied_picture)), (300, 300, 460, 420))


@check("selecting some and deleting them", "Select turns on ticking of cards; it becomes Done", "Delete selected asks once", "\"Delete selected (3)\" takes the place of \"Clear all\"", fresh=True)
def _(t):
    fill(t, "apple", "banana", "cherry")
    open_history(t)
    t.app.press("Select", "Select screenshots", kind="AXButton")
    t.app.part("Done", "Finish selecting screenshots", kind="AXButton")
    card(t, "apple.png").click()
    card(t, "cherry.png").click()
    same("editors", t.app.windows(EDITOR), [])
    true("the count", "Delete selected (2)" in t.app.text() or t.app.find("Delete selected screenshots"))
    t.app.press("Delete selected (2)", "Delete selected screenshots", kind="AXButton")
    wait("the question", lambda: "Delete 2 selected screenshots" in t.app.text())
    t.app.press("Delete", kind="AXButton")
    wait("one card is left", lambda: cards(t) == ["banana.png"])
    wait("only its file is left", lambda: [file.name for file in t.files()] == ["banana.png"])


@check("clear all asks three times", "Clear all asks three times", fresh=True)
def _(t):
    fill(t, "apple", "banana")
    open_history(t)
    for stop_at in (1, 3, None):
        t.app.press("Clear all", "Delete all 2 screenshots", kind="AXButton")
        for step in (1, 2, 3):
            wait(f"question {step}", lambda: f"Delete 2 screenshots ({step}/3)" in t.app.text())
            time.sleep(0.3)
            if step == stop_at:
                keys("esc")
                time.sleep(0.8)
                same(f"rows after stopping at {step}", len(t.app.history()), 2)
                break
            t.app.press("Delete", kind="AXButton")
    wait("the history is empty", lambda: not t.app.history())
    wait("no cards", lambda: not cards(t))


@check("recordings, colors and texts have their own lists", "Colour is saved in History when History is on", "A click copies the hex code", fresh=True, settings=PLAIN)
def _(t):
    record(t)
    time.sleep(1)
    stop(t)
    saved(t)
    t.app.calm()
    wanted = hex_at(500, 500)
    t.app.capture("color")
    click(500, 500)
    t.app.no_overlay()
    wait("the color is in history", lambda: t.app.history("color_entries"))
    t.app.calm()
    open_history(t)
    t.app.pick("History category", "Videos/GIFs")
    card(t, "shot.mp4", "Video")
    t.app.pick("History category", "Colors")
    copy()
    first = "Color history item #"
    found = wait("the color in the list", lambda: next((name for part in t.app.parts() for name in part.names if name.startswith(first)), None)).removeprefix(first)
    true(f"it is the color there: {found} is about {wanted}", is_color(found, wanted))
    wanted = found
    t.app.press(first + found)
    wait("the code is copied", lambda: (copied_text() or "").strip("#").upper() == wanted)
    same("editors", t.app.windows(EDITOR), [])


@check("a new capture shows while the page is open", fresh=True)
def _(t):
    fill(t, "apple")
    open_history(t)
    card(t, "apple.png")
    t.app.run("fullscreen")
    wait("two cards", lambda: len(cards(t)) == 2, 10)


@check("the history stays after a restart, and is not kept when that is off", fresh=True)
def _(t):
    fill(t, "apple", "banana")
    t.app.restart()
    open_history(t)
    wait("both cards", lambda: len(cards(t)) == 2)
    t.app.calm()
    t.app.start({"SaveHistory": False, "FileNameTemplate": "cherry"})
    t.app.capture()
    t.app.take()
    t.file(count=3)
    time.sleep(1.2)
    same("rows", len(t.app.history()), 2)
