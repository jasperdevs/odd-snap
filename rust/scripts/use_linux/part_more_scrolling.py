"""More of scrolling captures: choosing what scrolls, the wheel that OddSnap turns itself, the keys and words of its bar, and what
pages can do that makes them hard to join.

The page that scrolls is a program of its own here. How far it goes with one turn of the wheel is read from a file, because X
only has whole turns: `turn(-380)` is one turn that moves it by 380.
"""
import contextlib
import importlib.util

from base import *


@contextlib.contextmanager
def apart():
    """Parts of Windows and of here have the same names. What comes in is forgotten again, so each part finds its own."""
    before = {name: one for name, one in sys.modules.items() if name.startswith("part_")}
    groups = [(one, one.group) for one in CHECKS if hasattr(one, "group")]
    try:
        yield
    finally:
        for one, group in groups:
            one.group = group
        for name in [name for name in sys.modules if name.startswith("part_")]:
            del sys.modules[name]
        sys.modules.update(before)


def private(name):
    """Another part of here, for what it knows and without its checks."""
    count = len(CHECKS)
    with apart():
        about = importlib.util.spec_from_file_location(f"own_{name}", HERE / f"part_{name}.py")
        module = importlib.util.module_from_spec(about)
        about.loader.exec_module(module)
    del CHECKS[count:]
    return module


over = private("more_overlay")
PACE = WORK / "pace.txt"

# `film`: every picture of it is another one in 220 columns, and there is a caret. `bar`: a scroll bar at the right. `changed`: so
# many of every 20 rows are other ones after each turn.
PAGE = r'''
import json, sys, time, tkinter
import numpy
from PIL import Image, ImageTk
log, pace, page, header, footer, how = sys.argv[1:]
how = json.loads(how)
page, header, footer = (numpy.asarray(Image.open(one).convert("RGB")) for one in (page, header, footer))
header, footer = header[:how["header"]], footer[:how["footer"]]
wide, high = how["wide"], 500 - how["header"] - how["footer"]
at, turns, dice = how["top"], 0, numpy.random.default_rng()
root = tkinter.Tk()
root.overrideredirect(True)
root.geometry(f"{wide}x500+300+200")
canvas = tkinter.Canvas(root, highlightthickness=0, borderwidth=0)
canvas.pack(fill="both", expand=True)
shown = canvas.create_image(0, 0, anchor="nw")

def paint():
    view = page[at:at + high].copy()
    if how["film"]:
        for start in range(200, how["tall"], 700):
            first, last = max(start - at, 0), min(start + 150 - at, high)
            if last > first:
                view[first:last, 420:640] = dice.integers(0, 256, (1, 220, 3), numpy.uint8)
        y = 60 + how["top"] - at
        if time.time() % 1 < 0.5 and 0 <= y < high - 20:
            view[y:y + 20, 10:12] = 0
    if how["bar"]:
        view[:, -16:] = 235
        thumb = at * high // how["tall"]
        view[thumb:thumb + high * high // how["tall"], -13:-3] = 120
    if how["changed"]:
        rows = numpy.flatnonzero(numpy.arange(at, at + high) % 20 < how["changed"])
        new = numpy.random.default_rng(turns).integers(0, 256, (len(rows), wide // 14 + 1, 3), numpy.uint8).repeat(14, axis=1)[:, :wide]
        # A third of each, so that no column changes in more than a tenth of its rows: such a column is taken for a film.
        for n, row in enumerate(rows):
            part = slice((at + row) % 20 % 3 * wide // 3, ((at + row) % 20 % 3 + 1) * wide // 3)
            view[row, part] = new[n, part]
    canvas.picture = ImageTk.PhotoImage(Image.fromarray(numpy.concatenate([header, view, footer])))
    canvas.itemconfigure(shown, image=canvas.picture)

def turn(by):
    global at, turns
    before, far = at, int(open(pace).read())
    at = min(max(at - by * far, 0), how["tall"] - high)
    turns += 1
    file.write(json.dumps({"by": by * 120, "time": time.time(), "moved": before != at, "top": at}) + "\n")
    file.flush()
    paint()

def again():
    paint()
    root.after(60, again)

canvas.bind_all("<Button-4>", lambda _: turn(1))
canvas.bind_all("<Button-5>", lambda _: turn(-1))
paint()
if how["film"]:
    again()
root.lift()
root.update()
file = open(log, "a", encoding="utf-8")
root.mainloop()
'''


class Scroller:
    """The page that scrolls, over the other one. `pace`: how far it goes with a turn of the wheel."""

    def __init__(self, t, **how):
        self.how = {"tall": 3000, "wide": 700, "header": 0, "footer": 0, "pace": 120, "top": 0, "film": False, "bar": False, "changed": 0} | how
        self.log = WORK / f"scroller-{time.time_ns()}.jsonl"

    def __enter__(self):
        wide = self.how["wide"]
        files = []
        for name, picture in (("page", film.content(self.how["tall"], wide)), ("header", film.fixed(self.how["header"], wide)), ("footer", film.fixed(self.how["footer"], wide))):
            files.append(WORK / f"scrolls-{name}.png")
            Image.fromarray(picture if len(picture) else numpy.zeros((1, wide, 3), numpy.uint8)).save(files[-1])
        PACE.write_text(str(self.how["pace"]))
        code = WORK / "scrolls.py"
        code.write_text(PAGE, encoding="utf-8")
        self.process = subprocess.Popen([sys.executable, "-c", MANAGED, str(code), str(self.log), str(PACE), *map(str, files), json.dumps(self.how)])
        try:
            wait("the page that scrolls", self.log.exists, 20)
        except Exception:
            self.__exit__()
            raise
        time.sleep(0.8)
        return self

    def __exit__(self, *_):
        self.process.kill()
        self.process.wait()

    def turns(self):
        return [json.loads(line) for line in self.log.read_text(encoding="utf-8").splitlines() if line.endswith("}")]

    def expected(self, top, last):
        """The whole page from one place to another: the header once, the footer once."""
        high, wide = 500 - self.how["header"] - self.how["footer"], self.how["wide"]
        return numpy.concatenate([film.fixed(self.how["header"], wide), film.content(self.how["tall"], wide)[top:last + high], film.fixed(self.how["footer"], wide)])


def turn(by):
    """One turn of the wheel, with which the page goes that far. Below 0 is down."""
    PACE.write_text(str(abs(by)))
    wheel(-1 if by < 0 else 1)


NAMES = ["a header and a footer", "too far, and back", "two pictures that share a fifth", "a film and a caret in the page", "one picture at a time by hand", "choosing what scrolls"]
with apart():
    film = borrow("recording", NAMES, Scroller=Scroller, turn=turn)
PLAIN, AREA, VIEW, bar, scrolling, same_page, nothing_was_made = (getattr(film, name) for name in "PLAIN AREA VIEW bar scrolling same_page nothing_was_made".split())
MANUAL = PLAIN | {"ScrollingCaptureMode": 1}


def says(t):
    """The words on the bar."""
    return words(bar(t.app).area)


def choosing(t):
    t.app.run("scroll")
    wait("the screen to choose what scrolls", t.app.overlay)
    time.sleep(0.4)


# Choosing

@check("the screen for choosing what scrolls", "Shows \"Drag to select scrolling area\" at the top of the monitor with the pointer", "Size and dark surroundings show like in a normal capture",
       "Scrolling capture ignores the delay", "scroll: scrolling capture", settings=PLAIN | {"ShowCaptureMagnifier": False, "CaptureDelaySeconds": 5})
def _(t):
    began = time.time()
    choosing(t)
    true(f"after {time.time() - began:.1f} seconds", time.time() - began < 3.5)
    said = words((W // 2 - 300, 8, W // 2 + 300, 64))
    place = find_words("Drag to select scrolling area", said)
    true(f"what it says at the top: {said}", place and abs((place[0] + place[2]) / 2 - W / 2) < 30)
    drag(*AREA, release=False)
    time.sleep(0.3)
    outside = 1200, 700, 1400, 800
    share = pixels(screen(outside)).mean() / pattern(outside).mean()
    true(f"{share:.2f} of the light outside of it", 0.2 < share < 0.85)
    inside = AREA[0] + 8, AREA[1] + 8, AREA[2] - 60, AREA[3] - 60
    same("the inside is as it was", differs(screen(inside), page_picture(inside)), 0)
    # Only its own light place: the page around it has too many colors to read there.
    near = AREA[2] + 4, AREA[3] + 4, AREA[2] + 160, AREA[3] + 70
    light = pixels(screen(near)).min(axis=-1) > 235
    down, across = numpy.flatnonzero(light.sum(axis=1) > 20), numpy.flatnonzero(light.sum(axis=0) > 8)
    true("a light place for the size", len(down) and len(across))
    said = " ".join(word for word, _ in words((near[0] + int(across[0]), near[1] + int(down[0]), near[0] + int(across[-1]) + 1, near[1] + int(down[-1]) + 1)))
    true(f"the size beside the pointer: {said!r}", re.search(r"240\D{1,4}160", said))
    keys("esc")
    mouse_up()
    t.app.no_overlay()
    nothing_was_made(t)


@check("the magnifier for choosing what scrolls", "The magnifier setting works here too")
def _(t):
    for on in (True, False):
        t.app.start(PLAIN | {"WindowDetection": 0, "ShowCrosshairGuides": False, "ShowCaptureMagnifier": on})
        t.page.to_front()
        before = screen()
        choosing(t)
        for at in ((700, 500), (1100, 700)):
            over.point_at(*at)
            same(f"a lens at {at} with {on}", over.has_lens(before, *at), on)
        keys("esc")
        t.app.no_overlay()


# While it runs

@check("around what scrolls", "A white frame shows around the area", "Clicks go through the dark parts", settings=PLAIN)
def _(t):
    scrolling(t, AREA)
    seen = pixels(screen((AREA[0] - 6, AREA[1] - 6, AREA[2] + 6, AREA[3] + 6))).min(axis=-1) > 240
    for name, line in (("left", seen[20:-20, 3:5]), ("right", seen[20:-20, -5:-3]), ("top", seen[3:5, 20:-20]), ("bottom", seen[-5:-3, 20:-20])):
        true(f"a white line of 2 pixels at the {name}", line.all())
    same("the area itself", differs(screen(AREA), page_picture(AREA)), 0)
    began = time.time()
    click(1300, 800)
    heard = wait("the page hears the click", lambda: t.page.heard(began, "press"))
    same("where", (heard[0]["x"], heard[0]["y"]), (1300, 800))
    true("it still runs", bar(t.app))


@check("what the bar for scrolling says", "The bar says what to do first, then \"N frames\"", "Scrolling too far shows \"Lost track. Scroll back up a little\"", settings=PLAIN)
def _(t):
    with Scroller(t):
        scrolling(t)
        said = says(t)
        true(f"at first: {said}", find_words("to scroll, or scroll slowly", said))
        for count in (2, 3):
            turn(-120)
            time.sleep(0.6)
            said = says(t)
            true(f"after {count - 1} turns: {said}", find_words(f"{count} frames", said) and any(bare(word).startswith(str(count)) for word, _ in said))
        turn(-900)
        time.sleep(0.6)
        said = says(t)
        true(f"too far: {said}", find_words("Lost track. Scroll back up a little", said))
        turn(900)
        time.sleep(0.4)
        turn(-120)
        time.sleep(0.6)
        said = says(t)
        true(f"back again: {said}", find_words("4 frames", said))


@check("Down turns the wheel until the end", "Holding Down scrolls the page at a steady pace", "The pace is 14 of 120 wheel units about 60 times a second", "The pointer moves to the middle of the area if it is elsewhere",
       "While Down is held, 1.2 seconds without movement means the end, and it finishes", "Linux: Enter, Down and Space work while the page has the keyboard", "X11: scroll capture can turn the wheel itself",
       "Automatic by default; Manual can be set", fresh=True, settings={"RecordDesktopAudio": False})
def _(t):
    with Scroller(t, tall=3500) as page:
        before = front()
        scrolling(t, inside=False)
        move(200, 950)
        same("what has the keyboard", front(), before)
        began = time.time()
        key_down("down")
        try:
            wait("it ends by itself", lambda: not bar(t.app), 25)
            ended = time.time()
        finally:
            key_up("down")
        same("the pointer", where(), (650, 450))
        turns = page.turns()
        same("only down", {one["by"] for one in turns}, {-120})
        moving = [one for one in turns if one["moved"]]
        same("how often it moved", len(moving), 25)
        a_second = (len(moving) - 1) / (moving[-1]["time"] - moving[0]["time"])
        # X only has whole turns: 14 of 120, 60 times a second, are 7 of them.
        true(f"{a_second:.1f} turns a second", 5.3 < a_second < 7.7)
        steps = numpy.diff([one["time"] for one in moving])
        true(f"steady: {steps.min():.2f} to {steps.max():.2f} seconds between them", steps.max() < 0.4)
        # It stops turning when the page is behind, so the last turn says nothing about it.
        waited = ended - moving[-1]["time"]
        true(f"it waited at the end: {waited:.2f} seconds", waited > 1.0)
        same_page(t.picture(seconds=20), page.expected(0, 3000))
        same("the page behind", t.page.heard(began, "key"), [])


@check("nothing by itself with Manual", "Automatic by default; Manual can be set", "Linux: Enter, Down and Space work while the page has the keyboard", settings=MANUAL)
def _(t):
    with Scroller(t) as page:
        before = front()
        scrolling(t)
        said = says(t)
        true(f"what it says: {said}", find_words("Scroll, then capture a frame", said) and find_words("Capture frame", said))
        turn(-150)
        time.sleep(0.8)
        same("what has the keyboard", front(), before)
        keys("space")
        time.sleep(0.4)
        turn(-150)
        time.sleep(0.8)
        keys("enter")
        found = t.picture(seconds=20)
        true(f"it is {found.height} high: with the frame of Space, and at most that of the end", found.height in (650, 800))
        same_page(found, page.expected(0, found.height - 500))


@check("the pointer in a scrolling picture", "With the setting on, it is drawn in scrolling pictures")
def _(t):
    for n, on in enumerate((False, True)):
        t.app.start(PLAIN | {"ShowCursor": on})
        t.page.to_front()
        scrolling(t, AREA)
        move(520, 380)
        time.sleep(0.5)
        keys("enter")
        picture = pixels(t.picture(count=n + 1, seconds=20))
        same("the size", picture.shape[:2], (160, 240))
        off = abs(picture - pattern(AREA)).max(axis=-1) > 60
        at_pointer, elsewhere = int(off[60:110, 100:150].sum()), int(off.sum() - off[60:110, 100:150].sum())
        true(f"{at_pointer} other pixels at the pointer with {on}", at_pointer > 30 if on else at_pointer == 0)
        same("and elsewhere", elsewhere, 0)
        t.app.calm()


@check("the keys of the small bar", "Tab and arrows choose a button, with a ring around it", "Enter or Space presses the chosen button",
       "Keys of the capture bar work without the keyboard focus, all of them or none", settings=PLAIN)
def _(t):
    # Another program has Esc for itself. Then OddSnap cannot take its keys from the page, and its bar has the keyboard.
    from Xlib import error as xerror
    code, with_locks = code_of("esc"), (0, X.LockMask, X.Mod2Mask, X.LockMask | X.Mod2Mask)
    # Not with every key that can be held: openbox has Alt+Esc, and then X gives nothing at all.
    for held in with_locks:
        refused = xerror.CatchError(xerror.BadAccess)
        root().grab_key(code, held, True, X.GrabModeAsync, X.GrabModeAsync, onerror=refused)
        x().sync()
        true(f"this has Esc with {held} for itself: {refused.get_error()}", not refused.get_error())

    def ringed(before):
        """The middle of what looks different now."""
        area = bar(t.app).area
        changed = numpy.flatnonzero((abs(pixels(screen(area)) - pixels(before)).max(axis=-1) > 30).any(axis=0))
        return area[0] + int(changed[0] + changed[-1]) // 2 if len(changed) else None

    try:
        for how in ("space", "enter"):
            scrolling(t, AREA)
            said = says(t)
            finish, cancel = (true(name, find_words(name, said)) for name in ("Finish", "Cancel"))
            middle = lambda place: (place[0] + place[2]) / 2
            before = screen(bar(t.app).area)
            near = lambda at, place: at is not None and abs(at - middle(place)) < 30
            # The window manager can give it to the page for a moment.
            had, until = [], time.time() + 3
            while time.time() < until and (not had or had[-1] != bar(t.app).handle):
                now = x().get_input_focus().focus
                if not had or had[-1] != getattr(now, "id", now):
                    had.append(getattr(now, "id", now))
                time.sleep(0.004)
            keys("tab")
            time.sleep(0.2)
            has = x().get_input_focus().focus
            true(f"a ring around Finish: {ringed(before)}; the keyboard is with {getattr(has, 'id', has)}, the bar is {bar(t.app).handle} and the page {t.page.window}, before that {had}", near(ringed(before), finish))
            keys("right")
            time.sleep(0.2)
            true(f"a ring around Cancel: {ringed(before)}", near(ringed(before), cancel))
            keys("left")
            time.sleep(0.2)
            true(f"Finish again: {ringed(before)}", near(ringed(before), finish))
            keys("tab", how)
            wait(f"{how} pressed Cancel", lambda: not bar(t.app), 3)
            nothing_was_made(t)
        scrolling(t, AREA)
        keys("tab", "space")
        same("Space pressed Finish", t.picture(seconds=20).size, (240, 160))
    finally:
        for held in with_locks:
            root().ungrab_key(code, held)
        x().sync()


# Joining

@check("rows that change", "Up to 20% changed rows still count as the same place", settings=PLAIN)
def _(t):
    with Scroller(t, changed=3) as page:
        scrolling(t)
        for _ in range(5):
            turn(-120)
            time.sleep(0.35)
        keys("enter")
        found, wanted = pixels(t.picture(seconds=20)), page.expected(0, 600)
    same("the size", found.shape, wanted.shape)
    stays = numpy.arange(len(wanted)) % 20 >= 3
    same("other rows among those that stay", int((found[stays] != wanted[stays]).any(axis=(1, 2)).sum()), 0)


@check("the longest picture of a page", "Longest result is 50,000 px", "At the limit it says \"Reached the longest picture OddSnap can make\" and finishes after 1.5 s", settings=PLAIN)
def _(t):
    with Scroller(t, tall=51_500, wide=300, pace=160) as page:
        scrolling(t, (300, 200, 600, 700))
        seen = []

        def is_over():
            there = bar(t.app)
            if there and page.turns()[-1:] and page.turns()[-1]["top"] > 49_000:
                seen.append((time.time(), there.area, screen(there.area)))
            return not there
        key_down("down")
        try:
            wait("it ends by itself", is_over, 120, 0.08)
        finally:
            key_up("down")
        ended = time.time()
        picture = t.picture(seconds=40)
        same("the size", picture.size, (300, 50_000))
        same_page(picture, page.expected(0, 49_500))
    last, area, shown = seen[-1]
    # It is wider while it says that.
    began = next(at for at, place, _ in seen if place == area)
    true(f"it was there for {ended - began:.1f} seconds", 1.2 < ended - began < 2.4)
    large = shown.resize((shown.width * 3, shown.height * 3), Image.LANCZOS)
    file = io.BytesIO()
    large.save(file, "PNG")
    text = subprocess.run(["tesseract", "stdin", "stdout", "--psm", "11", "-l", "eng"], input=file.getvalue(), capture_output=True, timeout=60).stdout.decode("utf-8", "replace")
    true(f"what it says: {text!r}", bare("Reached the longest picture") in bare(text))
