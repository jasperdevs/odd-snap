"""What was left: the tip of the icon while recording, long names of fonts, and what happens when a PDF, printing, a smaller copy, the
check for private text, the automatic cut or the automatic changes of a recording fail."""
from base import *

# Their tools, without their checks. They are forgotten again, so their own part still brings its checks.
BEFORE, THERE = len(CHECKS), set(sys.modules)
from part_editor import DEFAULTS, box, changed, flat, kept, opened, opened_file, typing  # noqa: E402
from part_editor import check as edits  # noqa: E402
from part_editor2 import file_window, first_file, stored  # noqa: E402
from part_more_editor import READS, Kept, one_of, says  # noqa: E402
from part_preview import Printer, answer_name, dialog  # noqa: E402
from part_reading import COPIES, private_page, Shown  # noqa: E402
from part_recording import CLOCK, EDITING, EDITOR, PLAIN, Clock, about, edited, kill_ffmpeg, made, new_one, record, saved, show_buttons, stop, sum_of, videos, without_ffmpeg  # noqa: E402
del CHECKS[BEFORE:]
for _name in set(sys.modules) - THERE:
    if _name.startswith("part_"):
        del sys.modules[_name]

import difflib  # noqa: E402
import threading  # noqa: E402

import win32service  # noqa: E402
import win32serviceutil  # noqa: E402

SMALLER = "Make smaller"
ORIGINAL_TOO = "Delete the original too?"


def letters(text):
    """Only what is surely read: letters that look the same are the same, and there are no dots or spaces."""
    return "".join(c for c in text.lower() if c.isalnum()).translate(str.maketrans("i10", "llo"))


# The icon by the clock

def tip_of_icon(t):
    """A picture of what Windows shows above the icon when the pointer rests on it."""
    left, top, right, bottom = t.app.tray_place()
    x, y = (left + right) // 2, (top + bottom) // 2
    area = max(0, x - 480), top - 120, min(monitor()[0], x + 480), top - 2
    move(900, 600)
    time.sleep(1)
    before = screen(area)
    move(x, y), move(x + 1, y)
    wait("a tip above the icon", lambda: changed(screen(area), before).sum() > 1500, 5)
    time.sleep(0.6)
    now = screen(area)
    left, top, right, bottom = box(changed(now, before))
    return now.crop((left + 2, top + 2, right - 2, bottom - 2))


@check("the tip of the icon while recording", "Tray tooltip: \"OddSnap recording - click to stop, right-click for menu\"", settings=PLAIN | READS)
def _(t):
    idle = tip_of_icon(t)
    record(t)
    busy = tip_of_icon(t)
    stop(t)
    saved(t)
    t.app.calm()
    same("what it says while recording", letters(says(t, busy)), letters("OddSnap recording - click to stop, right-click for menu"))
    text = letters(says(t, idle))
    true(f"something else before: {text!r}", text and letters("click to stop") not in text)


# The editor

@edits("long names of fonts", "Font names longer than 14 letters are cut on the button", settings=READS)
def _(t):
    # Exactly 14 letters are whole, 15 are too many.
    for name, file, wanted in (("Segoe UI Light", "segoeuil.ttf", "Segoe UI Light"), ("Segoe UI Symbol", "seguisym.ttf", "Segoe UI Symb"), ("Microsoft Sans Serif", "micross.ttf", "Microsoft San")):
        true(f"this machine has {name}", Path("C:/Windows/Fonts", file).exists())
        e = opened(t, choices={"TextFontFamily": name})
        typing(e, "abc")
        left, top, right, bottom = e.button("Font").area
        move(*e.at(580, 380))
        time.sleep(0.4)
        # Without the arrow at its end.
        label = screen((left + 3, top + 3, right - 22, bottom - 3))
        keys("esc", "esc")
        t.app.calm()
        # Thin letters are sometimes read as others, but where it ends is certain.
        now, whole = letters(says(t, label)), letters(wanted)
        alike = difflib.SequenceMatcher(None, now, whole).ratio()
        true(f"the button for {name}: {now} and {whole}, {alike:.2f}", now[-3:] == whole[-3:] and alike > 0.7)
        t.app.calm()


def black_out(e):
    keys("x")
    e.draw(60, 60, 200, 160)
    keys("esc", "ctrl+shift+s")
    wait("the editor closes", e.is_gone, 12)


@edits("something blacked out in a picture from elsewhere", "That question only comes when the original is in the history")
def _(t):
    file = stored(flat(), "from elsewhere.png")
    before = file.read_bytes()
    pictures = lambda: {one for folder in (file.parent, CAPTURES) if folder.exists() for one in folder.rglob("*.png")}
    old = pictures()
    black_out(opened_file(t, file))
    wait("the new one", lambda: pictures() - old, 10)
    end = time.time() + 3
    while time.time() < end:
        same("questions", t.app.windows(ORIGINAL_TOO), [])
        time.sleep(0.1)
    same("the first one", file.read_bytes(), before)
    t.app.calm()
    # The same with a capture asks.
    file = first_file(t)
    black_out(opened_file(t, file))
    t.app.press("Keep", window=ORIGINAL_TOO, kind="button", seconds=10)
    t.app.no_window(ORIGINAL_TOO)
    true("it is kept", file.exists())


@edits("a PDF that cannot be written", "Failure says \"Save failed\" with the reason", errors=True)
def _(t):
    file = first_file(t)
    pdf = file.with_suffix(".pdf")
    e = opened_file(t, file)
    # It is written under this name first. With a folder there, Windows refuses that.
    in_the_way = pdf.with_name(f"{pdf.name}.tmp")
    in_the_way.mkdir()
    e.press("Save as PDF")
    file_window(t, None)
    reason = t.app.message("Save failed", 20).split("\n")[-1]
    true(f"the reason: {reason!r}", "denied" in reason.lower())
    true("no PDF", not pdf.exists())
    true("the editor stays", not e.is_gone())
    in_the_way.rmdir()
    e.press("Save as PDF")
    file_window(t, None)
    true("a PDF the second time", t.file("pdf", seconds=20).read_bytes().startswith(b"%PDF"))


SPOOLER = "Spooler"


def is_spooler(state):
    return win32serviceutil.QueryServiceStatus(SPOOLER)[1] == state


@edits("printing that fails", "A failed print shows \"Printing failed\"", "Failure says \"Printing failed\" with the reason", errors=True)
def _(t):
    if not os.environ.get("GITHUB_ACTIONS"):
        raise Fail("this stops the printing of Windows for a moment, so it only runs on GitHub")
    file = WORK / "never printed.pdf"
    file.unlink(missing_ok=True)
    with Printer():
        e = opened(t)
        keys("ctrl+p")
        dialog("Print", 15)
        keys("enter")
        # Windows asks for the name in the middle of printing, and then its own service is gone.
        dialog("Save Print Output As", 15)
        try:
            win32serviceutil.StopServiceWithDeps(SPOOLER, waitSecs=30)
            wait("nothing prints", lambda: is_spooler(win32service.SERVICE_STOPPED), 30)
            answer_name(file, "Save Print Output As")
            reason = t.app.message("Printing failed", 40).strip()
        finally:
            if not is_spooler(win32service.SERVICE_RUNNING):
                win32serviceutil.StartService(SPOOLER)
            wait("printing works again", lambda: is_spooler(win32service.SERVICE_RUNNING), 30)
            time.sleep(2)
        true(f"the reason: {reason!r}", len(reason) > 8 and "success" not in reason.lower())
        true("the editor stays", not e.is_gone())


# So many stars that the search for this word gets too large to be made.
TOO_LARGE = "a" + "*" * 60_000


@edits("drawings when the check for private text failed", "Drawings are not kept when the check for private text failed", errors=True, settings=COPIES)
def _(t):
    picture, _places = private_page([["Nothing private", "in this row", "today"], ["Or in", "this one", "today"], ["The end", "of it", "today"]])
    # The one that keeps them is last, because both files are the same, and so is the name of what is kept.
    for words, keeps in ((TOO_LARGE, False), ("zebra", True)):
        shutil.rmtree(CAPTURES, ignore_errors=True)
        t.app.start(DEFAULTS | COPIES | {"HidePrivateInfo": True, "PrivateInfoKeywords": words, "ShowCaptureMagnifier": False})
        with Shown(t, picture, (300, 60)) as shown:
            t.app.capture("capture")
            keys("l")
            drag(330, 74, 900, 74)
            keys("enter")
            drag(*shown.place)
            t.app.no_overlay()
            file = t.file("png", seconds=40)
        with Image.open(file) as found:
            true("the line is in the picture", changed(found.convert("RGB"), picture, 60)[5:24, 60:580].sum() > 400)
        if keeps:
            same("drawings that are kept", len(kept(file, 10)["Drawings"]), 1)
        else:
            t.app.message("Private info was not hidden", 20)
            time.sleep(2)
            true("no drawings are kept", not one_of(file).exists())
        t.app.calm()


# Make smaller

def ask_smaller(t, clip, megabytes):
    """Asks for a copy of this film that is not larger. Returns the file of the first."""
    file = edited(t, clip, SMALLER)
    t.app.window(SMALLER)
    t.app.part("Megabytes", window=SMALLER, kind="edit").click()
    keys("ctrl+a")
    write(str(megabytes))
    time.sleep(0.2)
    t.app.press("Save as new", window=SMALLER)
    return file


def line_below(t):
    """What will happen, how far it is or what went wrong."""
    parts = t.app.parts(SMALLER)
    # The words on a button are a text too.
    on_buttons = {part.name for part in parts if part.kind == "button"}
    return next((part.name for part in reversed(parts) if part.kind == "text" and part.name and part.name not in on_buttons), "")


def percents(t, seconds=240):
    """What it shows until its window closes."""
    found, end = [], time.time() + seconds
    while t.app.windows(SMALLER):
        true("it is done in time", time.time() < end)
        now = re.fullmatch(r"Saving, (\d+)%", line_below(t))
        if now:
            found.append(int(now[1]))
    return found


def large_film():
    return made("large noise.mp4", 12, (1280, 720), noise=True, codec=("-c:v", "libx264", "-preset", "ultrafast", "-crf", "34"))


@check("how far the smaller recording is", "Recordings lose quality first, then size, and show a percentage", settings=PLAIN)
def _(t):
    clip = made("noise.mp4", 6, (640, 360), noise=True)
    file = ask_smaller(t, clip, 1)
    t.app.no_window(SMALLER, 180)
    small = file.with_name(f"{file.stem}-small.mp4")
    true(f"it was {clip.stat().st_size} and is {small.stat().st_size}", small.stat().st_size <= 1_000_000 < clip.stat().st_size)
    same("a little smaller has as many pixels", about(small)["size"], (640, 360))
    t.app.calm()
    shutil.rmtree(CAPTURES, ignore_errors=True)
    clip = made("noise of twelve seconds.mp4", 12, (1600, 900), noise=True, codec=("-c:v", "libx264", "-preset", "ultrafast", "-crf", "36"))
    file = ask_smaller(t, clip, 1)
    found = percents(t)
    true(f"it goes on: {found}", len(set(found)) >= 3 and all(0 <= n <= 100 for n in found))
    small = file.with_name(f"{file.stem}-small.mp4")
    true(f"{small.stat().st_size} bytes", small.stat().st_size <= 1_000_000)
    true(f"much smaller has fewer pixels: {about(small)['size']}", about(small)["size"][0] < 1600)


@check("a smaller recording without FFmpeg", "Recordings need FFmpeg; it offers to install it", settings=PLAIN)
def _(t):
    without_ffmpeg(t)
    show_buttons(t)
    record(t, how="gif")
    stop(t)
    saved(t)
    t.app.press(SMALLER, window="OddSnap")
    same("what it says", t.app.message("Editing recordings needs FFmpeg"), "It is free and only has to be installed once.")
    t.app.part("Install FFmpeg", window="OddSnap")
    same("windows", t.app.windows(SMALLER), [])


@check("a smaller recording that fails", "An error shows in the window and it can be tried again", errors=True, settings=PLAIN)
def _(t):
    file = ask_smaller(t, large_film(), 1)
    before = sum_of(file)
    wait("it works", lambda: re.fullmatch(r"Saving, [1-9]\d?%", line_below(t)), 60)
    kill_ffmpeg(t)
    why = wait("why it stopped", lambda: (line := line_below(t)) and not line.startswith("Saving") and line, 15)
    true(f"an error: {why!r}", not why.startswith("It gets a lower quality first"))
    same("files", videos(), [file.name])
    true("the button is on again", not t.app.part("Save as new", window=SMALLER).has("disabled"))
    t.app.press("Save as new", window=SMALLER)
    wait("it works again", lambda: line_below(t).startswith("Saving"), 10)
    t.app.no_window(SMALLER, 180)
    small = file.with_name(f"{file.stem}-small.mp4")
    true(f"{small.stat().st_size} bytes", small.stat().st_size <= 1_000_000)
    true("all of it", abs(about(small)["length"] - 12) < 0.3)
    same("the first one", sum_of(file), before)


# What happens by itself after a recording

@check("the automatic cut fails", "If the automatic cut fails, the whole recording is kept", errors=True, settings=PLAIN | {"TrimRecordings": True, "TrimRecordingStartSeconds": 1, "TrimRecordingEndSeconds": 1})
def _(t):
    folder, held, over = CAPTURES / "Videos", [], threading.Event()

    def hold():
        """Another program reads the recording from when the cut begins, so it cannot be replaced."""
        while not over.is_set():
            if any(folder.glob(".trim-*")):
                return held.append(Kept(folder / "shot.mp4"))
            time.sleep(0.003)

    helper = threading.Thread(target=hold, daemon=True)
    with Clock(t):
        began = record(t, CLOCK)
        time.sleep(8)
        ended = time.time()
        helper.start()
        try:
            stop(t)
            file = saved(t)
        finally:
            over.set()
            helper.join(5)
            for one in held:
                one.handle.Close()
    true("the cut was held up", held)
    true("the log says that it failed", "recording.trim" in t.app.log())
    length = about(file)["length"]
    true(f"{length} of {ended - began:.1f} seconds are there", length > ended - began - 0.4)
    same("files", [one.name for one in folder.iterdir()], [file.name])


@check("captions without the speech model", "Automatic captions are skipped when the speech model is not there", settings=EDITOR | {"CaptionRecordings": True})
def _(t):
    models = DATA / "captions"
    shutil.rmtree(models, ignore_errors=True)
    file = new_one(t)
    # With sound, so that only the model is missing.
    shutil.copyfile(made("tone.mp4", 6, sound=True), file)
    true("it has sound", about(file)["sound"])
    before = sum_of(file)
    t.app.press("Keep as is", window=EDITING)
    same("the file", saved(t), file)
    time.sleep(1)
    titles = [title for title, _text in t.app.messages()]
    true(f"nothing about captions: {titles}", not any("Finishing" in title or "without changes" in title for title in titles))
    same("it is as it was", sum_of(file), before)
    true("no model is loaded", not models.exists() or not any(models.iterdir()))


@check("the automatic changes fail", "Other failure: \"The recording was saved without changes\"", errors=True, settings=EDITOR | {"MaxRecordingMegabytes": 1})
def _(t):
    file = new_one(t)
    shutil.copyfile(large_film(), file)
    before = sum_of(file)
    t.app.press("Keep as is", window=EDITING)
    same("the message", t.app.message("Finishing your recording"), "Making it smaller...")
    time.sleep(1)
    kill_ffmpeg(t)
    why = t.app.message("The recording was saved without changes", 20).strip()
    true(f"with the reason: {why!r}", why)
    same("the file", saved(t), file)
    same("it is as it was", sum_of(file), before)
    same("files", videos(), [file.name])
