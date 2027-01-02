"""Controls: lists, fields, Tab and arrows, scrolling, menus, from right to left, colors, tips, and what moves on the screen.

Most of these OddSnap draws itself. The windows for backgrounds and sizes stand for all that have such controls, and the
settings for those of GTK.
"""
import importlib.util

from base import *

# What other parts of here know, without their checks.
_count = len(CHECKS)
_about = importlib.util.spec_from_file_location("controls_more_history", HERE / "part_more_history.py")
own = importlib.util.module_from_spec(_about)
_about.loader.exec_module(own)
del CHECKS[_count:]
L = own.private("more_desktop")
R = own.private("more_recording")
O, S, P = L.O, L.S, L.P
D, preview, past = O.more, P.preview, own.past
first, second = D.first, D.second
translated = S.second.translated


def drawn(name, *covers, **how):
    """A check of the editor, with the windows that OddSnap draws in `t.app`."""
    add = D.check(name, *covers, **how)

    def dressed(act):
        add(lambda t: act(Tools(**vars(t) | {"app": D.Desk(t.app)})))
        return act
    return dressed


def open_from_editor(t, name, size=(600, 300)):
    """The window for backgrounds or for sizes, over the editor with a gray picture."""
    e = first.opened(t, first.flat(*size), look=second.LOOK)
    e.press(name)
    window = t.app.window(name)
    time.sleep(0.6)
    return e, window


def new_window(t, known, seconds=4):
    """One that was not there."""
    return wait("another window", lambda: next((one for one in t.app.windows() if one.handle not in known), None), seconds)


def handles(t):
    return {one.handle for one in t.app.windows()}


# Lists

@drawn("a closed list and the keys", "F4 or Alt with Up or Down opens a list", "Up and Down change a closed list")
def _(t):
    e, _ = open_from_editor(t, "Background")
    t.app.press("Shape")
    wait("the list", t.app.menu)
    keys("esc")
    wait("it is closed", lambda: not t.app.menu())
    for press in ("f4", "alt+down", "alt+up"):
        keys(press)
        wait(f"the list after {press}", t.app.menu, 3)
        keys("esc")
        wait("it is closed again", lambda: not t.app.menu(), 3)
    # The second one is Square.
    keys("down", "down", "up")
    same("no list is open", t.app.menu(), [])
    t.app.press("Apply")
    t.app.no_window("Background")
    time.sleep(0.4)
    high, wide = second.whole(e).shape[:2]
    same("a square", (wide, high), (wide, wide))


@S.mine("how high an open list is", "An open list is at most 420 high")
def _(t):
    S.begin(t)
    pane = S.Pane(t, "General")
    button = pane.see("Interface language", S.BUTTON)
    known = handles(t)
    button.click()
    # With 41 languages it is the longest one.
    size = new_window(t, known).size
    time.sleep(0.5)
    true(f"{size} is high, but not over 420", 200 < size[1] <= 420)
    keys("esc")


# Tab and the arrows

@drawn("Tab goes round", "Tab goes on and Shift+Tab back, around at the end")
def _(t):
    e, _ = open_from_editor(t, "Resize")
    # The width has the keyboard. Before it is the last one, Cancel.
    keys("shift+tab", "space")
    t.app.no_window("Resize")
    to_front(e.handle)
    e.press("Resize")
    t.app.window("Resize")
    time.sleep(0.5)
    sizes = lambda: (t.app.find("Width").value, t.app.find("Height").value)
    for presses, number, wanted in ((("shift+tab", "tab"), "300", ("300", "150")), (("shift+tab", "tab"), "200", ("400", "200"))):
        # The second time it begins in the height, where reading ended.
        keys(*presses)
        write(number)
        time.sleep(0.2)
        same(f"after {number}", sizes(), wanted)
    # From the height back to the width, which is selected then.
    keys("shift+tab")
    write("500")
    time.sleep(0.2)
    same("back in the width", sizes(), ("500", "250"))


@drawn("arrows go to what is beside", "Arrows go to the nearest control in that direction")
def _(t):
    _, window = open_from_editor(t, "Background")
    stage = window.area[0] + 10, window.area[1] + 10, window.area[2] - 330, window.area[3] - 90
    names, looks = ("Aurora", "Rose", "Forest", "Lavender"), {}
    for name in names:
        t.app.press(name, kind="button")
        time.sleep(0.6)
        looks[name] = screen(stage)
    true("each looks different", all(differs(looks[a], looks[b]) > 0.05 for a, b in itertools.combinations(names, 2)))
    # Six are in a row: Aurora is right of Lavender, and Rose and Forest are below them.
    for key, name in (("right", "Aurora"), ("down", "Forest"), ("left", "Rose"), ("up", "Lavender")):
        keys(key, "space")
        wait(f"{name} after {key}", lambda: differs(looks[name], screen(stage)) < 0.01, 3)


# Fields

@drawn("text that the app put in", "Text the app put in itself cannot be undone")
def _(t):
    open_from_editor(t, "Resize")
    t.app.press("50%")
    width = t.app.find("Width")
    same("what the button puts in", width.value, "300")
    keys("ctrl+z", "ctrl+z")
    same("after undoing", width.value, "300")
    write("44")
    time.sleep(0.2)
    same("what was typed", width.value, "44")
    keys(*["ctrl+z"] * 5)
    same("only that is undone", width.value, "300")


@drawn("what a field takes", "The text cursor is 2 wide on Mac and 1 on Linux", "Text over the limit is cut", "Line breaks become spaces in a field of one line")
def _(t):
    open_from_editor(t, "Background")
    t.app.press("Your own colors", kind="button")
    time.sleep(0.4)
    field = t.app.part("Your own colors", kind="edit")
    for pasted, wanted in (("ab" * 40, "ab" * 30), ("#ff0000\n#00ff00\n#0000ff", "#ff0000 #00ff00 #0000ff")):
        field.click()
        copy(pasted)
        keys("ctrl+a", "ctrl+v")
        time.sleep(0.3)
        same("what is in it", field.value, wanted)
    keys("ctrl+a", "delete")
    time.sleep(0.3)
    # The field is empty now, so only the cursor is in it.
    seen = pixels(screen((field.left + 5, field.top + 10, field.left + 80, field.bottom - 10)))
    same("columns with something", int((abs(seen - seen[:, -1:]).max(axis=-1) > 60).all(axis=0).sum()), 1)


# Scrolling

def rolled_by(before, after):
    """How far up it went."""
    before, after = pixels(before), pixels(after)
    for by in range(len(before) - 200):
        if (abs(before[by:] - after[:len(after) - by]).max(axis=-1) <= 3).mean() > 0.995:
            return by
    return None


@drawn("the wheel and the bar beside", "One wheel notch is 48 pixels", "A click beside the handle jumps there")
def _(t):
    _, window = open_from_editor(t, "Background")
    there = t.app.DRAWN["Background"](window)
    # Without the bar, which has a place of its own.
    side = there.side, there.top + 1, there.side + 264, there.top + there.high - 1
    there.roll(False)
    start = screen(side)
    for n in (1, 2):
        wheel(-1)
        time.sleep(0.25)
        same(f"after {n} notches", rolled_by(start, screen(side)), 48 * n)
    there.roll(True)
    end = screen(side)
    most = true("it can be rolled", rolled_by(start, end))
    there.roll(False)
    click(window.area[2] - 6, there.top + there.high - 3)
    time.sleep(0.25)
    same("a click at the end", rolled_by(start, screen(side)), most)
    click(window.area[2] - 6, there.top + 3)
    time.sleep(0.25)
    same("a click at the start", rolled_by(start, screen(side)), 0)


@S.mine("the wheel in the settings", "5 wheel notches scroll 150 to 1500 pixels")
def _(t):
    S.begin(t)
    pane = S.Pane(t, "Capture", large=False)
    # What is seen before and after, by its place in the window.
    tops = lambda: {part.path: part.top for part in pane.read() if S.TEXT(part) and part.left > pane.area[0] + 240 and part.top > pane.area[1] + 60}
    before = tops()
    pane.scroll(-5)
    time.sleep(0.6)
    after = {part.path: part.top for part in pane.read()}
    moved = sorted(before[path] - after[path] for path in before if path in after)
    true("parts that were there before", moved)
    middle = moved[len(moved) // 2]
    true(f"it went {middle} up", 150 <= middle <= 1500)


@check("the search of History stays", "The search bar stays while History scrolls")
def _(t):
    own.begin(t, *[past.shot(f"one {n:02}.png", 60 + n) for n in range(60)])
    past.open_page(t)
    find = lambda: t.app.part("Screenshot history search", window=SETTINGS)
    before, card = find().area, past.card(t, "one 00.png").area
    move(*past.card(t, "one 00.png").middle)
    wheel(-6)
    time.sleep(0.8)
    now = next((part for part in t.app.parts(SETTINGS) if part.name.endswith(", one 00.png")), None)
    true(f"the first card went up from {card}", now is None or now.top < card[1] - 100)
    same("where the search is", find().area, before)
    click(*find().middle)
    write("07")
    wait("it still works", lambda: past.order(t) == ["one 07.png"])


# Menus

def recents(t, language="en"):
    """The window with recent captures in this language, with three in it. Where the first is, and what windows there are."""
    preview.fill_history(t, [(file, 0) for file in preview.many(3)], InterfaceLanguage=language)
    t.app.run("recent")
    window = t.app.window(translated(language, RECENT), 10)
    time.sleep(0.6)
    return window, (window.area[0] + 150, window.area[1] + 82), handles(t)


def menus(t, known):
    return [one for one in t.app.windows("OddSnap") if one.handle not in known and one.kind == "free" and one.size[0] >= 100]


@check("a menu closes for another window", "Capture menus close when another window becomes active")
def _(t):
    _, at, known = recents(t)
    click(*at, "right")
    wait("the menu", lambda: menus(t, known))
    time.sleep(0.4)
    true("it stays while nothing happens", menus(t, known))
    to_front(t.page.window)
    wait("it is closed", lambda: not menus(t, known), 3)


@drawn("rows that are off", "Capture menus: Up and Down go around and skip what is off")
def _(t):
    open_from_editor(t, "Resize")
    width = t.app.find("Width")
    # With nothing selected and nothing to undo, only Paste and Select all can be chosen.
    for presses, wanted in ((("down",), "77"), (("down", "down", "down"), "77"), (("up", "up"), "77"), (("up",), None), (("down", "down"), None), (("up", "up", "up"), None)):
        t.app.press("100%")
        width.click()
        keys("end")
        copy("77")
        click(*width.middle, "right")
        wait("the menu", t.app.menu)
        keys(*presses, "enter")
        wait("it is closed", lambda: not t.app.menu(), 3)
        if wanted is None:
            # All is selected, so this takes its place.
            write("9")
        time.sleep(0.2)
        found = width.value
        true(f"after {presses}: {found}", found == "9" if wanted is None else "77" in found and len(found) == 5)


@check("the corners of a menu", "Capture menus have corners of 8", settings=O.QUIET)
def _(t):
    with see_through():
        before, place = L.menu_open(t)
        time.sleep(0.2)
        corner = place[0], place[1], place[0] + 8, place[1] + 8
        changed = abs(pixels(screen(corner)) - pixels(before.crop(corner))).max(axis=-1) > 12
        y, x_ = numpy.mgrid[0:8, 0:8] + 0.5
        away = numpy.hypot(8 - x_, 8 - y)
        true(f"nothing of it is outside of the round corner: {changed.astype(int).tolist()}", not changed[away > 9].any())
        true("it is there inside of it", changed[away < 7].all())
        keys("esc")


# From right to left

def ink(menu, row):
    """How much is empty before and behind the words of a row."""
    left, top, right, _ = menu.area
    seen = pixels(screen((left + 2, top + 4 + 32 * row + 6, right - 2, top + 4 + 32 * row + 26)))
    columns = numpy.flatnonzero((abs(seen - seen[0, 0]).max(axis=-1) > 60).any(axis=0))
    true("something is written there", len(columns))
    return int(columns[0]), seen.shape[1] - 1 - int(columns[-1])


@check("a menu from right to left", "The capture menu begins at the right")
def _(t):
    found = {}
    for language in ("en", "he"):
        _, at, known = recents(t, language)
        click(*at, "right")
        menu = wait("the menu", lambda: menus(t, known))[0]
        time.sleep(0.3)
        # Copy, a short word.
        found[language] = ink(menu, 2)
        if language == "he":
            true(f"{menu.area} goes to the left of {at}", menu.area[2] <= at[0] + 2)
            # Open in has a menu of its own, and is at the left from here.
            keys("home", *["down"] * 6, "left")
            wait("the menu in it", lambda: len(menus(t, known)) == 2, 3)
            keys("right")
            wait("only the first one", lambda: len(menus(t, known)) == 1, 3)
        keys("esc")
        wait("no menu", lambda: not menus(t, known), 3)
    (en_start, en_end), (he_end, he_start) = found["en"], found["he"]
    true(f"English begins at the left: {found}", en_start < 60 and en_end > en_start + 20)
    true(f"Hebrew begins as far from the right: {found}", abs(he_start - en_start) <= 4 and he_end > he_start + 20)


# Colors

def most_common(seen):
    colors, counts = numpy.unique(seen.reshape(-1, 3), axis=0, return_counts=True)
    return tuple(int(part) for part in colors[counts.argmax()])


@drawn("colors change while a window is open", "Follows a change of light, dark or accent while running", "Text on the accent is black or white, whichever reads better")
def _(t):
    space = "org.freedesktop.appearance"
    _, window = open_from_editor(t, "Resize")
    t.app.press("50%")
    button = D.Sizes(window).find("Resize").area
    inside = button[0] + 6, button[1] + 6, button[2] - 6, button[3] - 6
    bright = lambda: sum(int(part) for part in color_at(window.area[0] + 8, window.area[1] + 8)) / 3
    try:
        for is_dark in (False, True):
            t.desktop.set_dark(is_dark)
            wait(f"the window is {'dark' if is_dark else 'light'}", lambda: bright() < 80 if is_dark else bright() > 200)
        for given, is_it, has_dark_text in (((1.0, 0.85, 0.1), lambda r, g, b: min(r, g) > b + 80, True), ((0.2, 0.4, 0.9), lambda r, g, b: b > max(r, g) + 60, False)):
            t.desktop.set_look(space, "accent-color", GLib.Variant("(ddd)", given))
            wait(f"the button has the color {given}", lambda: is_it(*most_common(pixels(screen(inside)))))
            seen = pixels(screen(inside)).max(axis=-1)
            true(f"its text is {'dark' if has_dark_text else 'white'}: from {seen.min()}", seen.min() < 90 if has_dark_text else (pixels(screen(inside)).min(axis=-1) > 225).any())
    finally:
        t.desktop.set_look(space, "accent-color", GLib.Variant("(ddd)", (0.2, 0.4, 0.9)))


@check("the colors of GNOME", "Linux colors are those of GNOME apps", settings=O.QUIET)
def _(t):
    # For dark and for light. As in the C# app the menu of the bar has the color of the bar, and only menus of windows are lighter.
    for is_dark, surface, menu in ((True, (48, 48, 52), (48, 48, 52)), (False, (250, 250, 251), (250, 250, 251))):
        t.desktop.set_dark(is_dark)
        t.page.to_front()
        _, place = L.menu_open(t)
        move(300, 800)
        time.sleep(0.3)
        for what, area, wanted in (("the bar", (BAR["Select"] - 10, 22, BAR["Close"] + 10, 54), surface), ("the menu", (place[0] + 4, place[1] + 6, place[2] - 4, place[3] - 6), menu)):
            found = most_common(pixels(screen(area)))
            true(f"{what} is {found}, not {wanted}", is_near(found, wanted, 3))
        keys("esc")
        t.app.no_overlay()


@S.mine("the title in light and dark", "Title text is light or dark after the window color")
def _(t):
    S.begin(t)
    pane = S.Pane(t, "General", large=False)
    top = pane.area[1]
    title = true("the title", next((part for part in pane.read() if S.TEXT(part) and part.name == "General" and part.is_shown and part.top < top + 60), None))
    for is_dark in (False, True, False):
        t.desktop.set_dark(is_dark)

        def fits():
            seen = pixels(screen(title.area)).mean(axis=-1)
            return seen.min() < 80 and seen.max() > 170 and (numpy.median(seen) < 80) == is_dark
        wait(f"the title on a {'dark' if is_dark else 'light'} window", fits)


# Tips, and dragging

@S.mine("a long tip", "A long tip wraps")
def _(t):
    # In Danish it has 87 letters.
    sound = WORK / "own.wav"
    with S.wave.open(str(sound), "wb") as file:
        file.setnchannels(1), file.setsampwidth(2), file.setframerate(8000), file.writeframes(b"\0\0" * 800)
    S.begin(t, {"InterfaceLanguage": "da", "SoundPack": dict(S.first.PACKS)["Custom"], "CustomCaptureSoundPath": str(sound)})
    title = translated("da", SETTINGS)
    t.app.run("settings")
    window = t.app.window(title, 15)
    time.sleep(1)
    to_front(window.handle)
    sizes = []
    for name in ("Play the capture sound", "Choose custom capture sound file"):
        part = t.app.part(translated("da", name), window=title, kind="button")
        part.show()
        time.sleep(0.6)
        part = t.app.part(translated("da", name), window=title, kind="button")
        move(window.area[0] + 400, window.area[1] + 20)
        time.sleep(0.8)
        known = handles(t)
        move(part.middle[0] - 2, part.middle[1]), move(*part.middle)
        new_window(t, known)
        time.sleep(0.3)
        sizes.append(new_window(t, known).size)
    true(f"the long one has another line: {sizes}", sizes[1][1] >= sizes[0][1] + 12)


@S.mine("the pointer where nothing can be dropped", "The pointer shows where dropping is not possible")
def _(t):
    if not x().has_extension("XFIXES"):
        raise Fail("this screen cannot say how the pointer looks")
    from Xlib.ext import xfixes
    xfixes.query_version(x())
    S.begin(t)
    rows, shapes, signs = S.Rows(t), [], []

    def look():
        time.sleep(0.3)
        # What is dragged is at the pointer, with a red sign where nothing takes it. GTK itself has one pointer for both unless
        # the theme has more, and that of Ubuntu has not.
        at = root().query_pointer()
        near = screen((at.root_x + 4, at.root_y - 26, at.root_x + 44, at.root_y + 34))
        near.save(t.out / f"beside-pointer-{len(shapes) + 1}.png")
        signs.append(int((abs(pixels(near) - (0xC0, 0x1C, 0x28)) < 24).all(axis=-1).sum()))
        found = xfixes.get_cursor_image(x(), root())
        shapes.append((found.width, found.height, tuple(found.cursor_image)))
        picture = numpy.array(found.cursor_image, dtype=numpy.uint32).astype("<u4").tobytes()
        Image.frombytes("RGBA", (found.width, found.height), picture, "raw", "BGRA").save(t.out / f"pointer-{len(shapes)}.png")

    text, other = rows.row("Text"), rows.row("Sticker")
    left, _, _, bottom = rows.pane.area
    # Beside the menu with the pages there is nothing that takes it. Esc puts it back each time.
    for to in ((text.left + 6, other.middle[1] - 8), (left + 80, bottom - 120)):
        S.pull(text.left + 6, text.middle[1], *to, lambda: (look(), keys("esc", pause=0.4)))
        time.sleep(0.4)
    print("     ", "another pointer:", shapes[0] != shapes[1], "red dots beside it:", signs)
    true(f"a sign beside the pointer over the menu and none over the list; red dots there: {signs}", signs[0] == 0 and signs[1] > 60)
    same("the order is as before", S.saved(t, "ToolbarToolOrderIds"), None)


# The capture screen

@check("the ruler with the magnifier", "The ruler works at every angle, with the magnifier", settings=O.QUIET | {"ShowCaptureMagnifier": True})
def _(t):
    lines = (200, 200, 620, 200), (1000, 200, 1300, 330), (1700, 200, 1700, 480), (500, 500, 250, 760), (1250, 900, 1020, 720), (700, 950, 380, 950)
    t.app.capture()
    tool("Ruler")
    move(900, 600)
    time.sleep(0.3)
    before = screen()
    for line in lines:
        drag(*line, release=False)
        time.sleep(0.3)
        near = max(0, line[2] - 150), max(0, line[3] - 150), min(W, line[2] + 150), min(H, line[3] + 150)
        true(f"the lens at the end of {line}", differs(before.crop(near), screen(near)) > 0.08)
        mouse_up()
        time.sleep(0.2)
    move(960, 560)
    time.sleep(0.3)
    now = screen()
    for left, top, right, bottom in lines:
        # A quarter of the way, where neither its label nor the end is.
        at_x, at_y = left + (right - left) // 4, top + (bottom - top) // 4
        spot = at_x - 4, at_y - 4, at_x + 5, at_y + 5
        true(f"the line at {at_x}, {at_y}", differs(before.crop(spot), now.crop(spot), 30) > 0.08)
    keys("esc", "esc")


@drawn("where the magnifier lands", "The magnifier lands where the button is let go", settings={"ShowCaptureMagnifier": False})
def _(t):
    picture = first.flat()
    e = first.opened(t, picture)
    keys("g")
    move(*e.at(100, 100)), move(*e.at(250, 150))
    time.sleep(0.3)
    true("moving alone puts nothing down", is_like(second.whole(e), picture))
    e.click(250, 150)
    clicked = second.whole(e)
    true("a click does", not is_like(clicked, picture))
    keys("ctrl+z")
    time.sleep(0.2)
    true("it is taken back", is_like(second.whole(e), picture))
    e.draw(80, 60, 250, 150)
    time.sleep(0.2)
    true("after dragging it is where the button was let go, and only there", is_like(second.whole(e), clicked))


@check("the flash comes and goes", "The flash is gone after 0.8 seconds", "Clicks go through the flash", "No flash with animations off", "The flash is the same as on Windows", settings=L.FLASHES)
def _(t):
    middle, went_through = (460, 390), False
    with L.Together(middle) as desk:
        for n in range(5):
            t.app.capture()
            began = time.time()
            t.take()
            flash = wait("the flash", lambda: (desk.of(FREE)[n:] or [None])[0], 3, every=0.002)
            click(*middle)
            time.sleep(0.8)
            true("it is gone", flash.ended and flash.ended - flash.began < 0.8)
            presses = t.page.heard(began, "press")
            went_through |= any(flash.began <= one["time"] <= flash.ended and (one["x"], one["y"]) == middle for one in presses)
            t.app.calm()
            if went_through:
                break
        true("a click reached the page while it was there", went_through)
        t.app.capture()
        t.take()
        time.sleep(0.8)
        flash = desk.of(FREE)[-1]
        # Nothing is see-through here, so its color is how strong it is: 18% of white at first, and 6% half way.
        seen = [(at - flash.began, color[0]) for at, color in list(desk.colors) if flash.began <= at <= flash.ended and max(color) - min(color) <= 2 and color[0] <= 60]
        true(f"it begins with 18%: {seen}", seen and 34 <= seen[0][1] <= 47)
        half = [gray for at, gray in seen if 0.045 <= at <= 0.075]
        true(f"half way it is about 6%: {half}", half and 6 <= sum(half) / len(half) <= 26)
        t.app.calm()
        t.app.start(L.FLASHES | {"DisableAnimations": True})
        t.app.wanted = None
        t.page.to_front()
        count = len(desk.of(FREE))
        t.app.capture()
        t.take()
        time.sleep(0.8)
        same("flashes with animations off", len(desk.of(FREE)) - count, 0)


@P.check("a window is only where its picture is", "Without window effects a window is only where its picture is")
def _(t):
    before = screen()
    window = preview.shoot(t)
    preview.away()
    time.sleep(0.4)
    left, top, right, bottom = window.area
    is_there = numpy.zeros((bottom - top, right - left), bool)
    for one in object_of(window.handle).shape_get_rectangles(0).rectangles:
        is_there[one.y:one.y + one.height, one.x:one.x + one.width] = True
    true("it has round corners that are left out", not is_there[0, 0] and not is_there[-1, -1] and is_there.mean() > 0.9)
    changed = abs(pixels(screen(window.area)) - pixels(before.crop(window.area))).max(axis=-1) > 2
    same("dots beside it that are not as before", int((changed & ~is_there).sum()), 0)


# Recordings

def film_in(t):
    """The middle of the film in the window for editing."""
    left, top, right, bottom = t.app.window(R.EDITING).area
    middle, down = (left + right) // 2, (top + bottom - 190) // 2
    return screen((middle - 140, down - 70, middle + 140, down + 70))


@R.mine("a recording plays in its window", "The editor plays a recording itself", settings=R.PLAIN)
def _(t):
    R.edited(t, R.SIX())
    keys("home", "space")
    t.app.part("Pause", window=R.EDITING)
    seen = []
    for _ in range(4):
        seen.append(film_in(t))
        time.sleep(0.35)
    true("the film goes on", all(differs(one, other, 60) > 0.03 for one, other in zip(seen, seen[1:])))
    keys("space")
    t.app.part("Play", window=R.EDITING)
    time.sleep(0.3)
    still = film_in(t)
    time.sleep(0.6)
    true("it stands still", differs(still, film_in(t)) < 0.01)
    same("no other program", t.opened(), [])


@R.mine("the timeline and the film", "The timeline can be dragged", settings=R.PLAIN)
def _(t):
    R.edited(t, R.SIX())
    (one, y), (four, _) = (R.film.on_line(t, second_, 6) for second_ in (1, 4))
    click(one, y)
    time.sleep(0.6)
    at_one = film_in(t)
    drag(one, y, four, y, release=False)
    wait("the film follows while the button is down", lambda: differs(at_one, film_in(t), 60) > 0.03)
    time.sleep(0.4)
    at_four = film_in(t)
    move((one + four) // 2, y), move(one, y)
    wait("and goes back", lambda: differs(at_one, film_in(t), 60) < 0.01)
    move(four, y)
    mouse_up()
    wait("it stays where it was let go", lambda: differs(at_four, film_in(t), 60) < 0.01)


@R.mine("the colors of a GIF without FFmpeg", "Without FFmpeg, OddSnap makes the GIF itself with the best 256 colors for each frame", settings=R.GIF)
def _(t):
    from PIL import ImageSequence
    left, top, right, bottom = area = R.film.AREA
    # Something with other colors comes over the page.
    y, x_ = numpy.mgrid[0:bottom + 5 - 300, 0:right + 5 - 300]
    red = Image.fromarray(numpy.stack([255 - x_ // 3, y // 2, 40 + (x_ + y) // 8], axis=-1).clip(0, 255).astype("uint8"))
    file = WORK / "other colors.png"
    red.save(file)
    R.without_ffmpeg(t)
    R.record(t, how="gif")
    with Page("picture", "Other colors", file, "managed"):
        time.sleep(1.5)
        same("an FFmpeg", R.of_ffmpeg(t), {})
        R.stop(t)
        made = R.saved(t)
    with Image.open(made) as film:
        pictures = [numpy.asarray(one.convert("RGB")).astype(int) for one in ImageSequence.Iterator(film)]
    for what, wanted in (("the page", pattern(area)), ("the other colors", pixels(red.crop((left - 300, top - 300, right - 300, bottom - 300))))):
        same("the size", pictures[0].shape, wanted.shape)
        closest = min(pictures, key=lambda one: abs(one - wanted).mean())
        colors = len(numpy.unique(closest.reshape(-1, 3), axis=0))
        by = abs(closest - wanted).mean()
        true(f"{what}: {colors} colors, each {by:.1f} away", 100 < colors <= 256 and by < 6)


# Memory

@check("memory after a while", "Gives unused memory back when idle", settings=O.QUIET | {"FastCapture": False})
def _(t):
    t.app.restart()
    t.page.to_front()
    for _ in range(2):
        t.app.capture()
        keys("esc")
        t.app.no_overlay()
    time.sleep(1)
    used = t.app.memory()[0]
    # Ten seconds after the last time.
    time.sleep(6)
    near = t.app.memory()[0]
    try:
        wait("less memory", lambda: t.app.memory()[0] < used - 3_000_000, 14, 0.5)
    except Fail:
        raise Fail(f"it used {used >> 20} MB, {near >> 20} MB after 7 seconds and {t.app.memory()[0] >> 20} MB later") from None
    t.app.capture()
    drag(*FREE)
    same("a capture after that", place_of(t.picture()), FREE)
