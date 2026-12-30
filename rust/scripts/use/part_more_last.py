"""What was still open: what moves and how fast, the picture of a sound, logos, windows from right to left, the accent color,
contrast themes, small and high windows, and the rest of History. Windows, without a sound."""
import contextlib
import importlib
import winreg

import win32ui

from base import *


def helpers():
    """The tools of the other files, without their checks. Those that come later are read again then, with their checks."""
    before, known = len(CHECKS), set(sys.modules)
    names = ("part_editor", "part_history", "part_more_uploads", "part_preview", "part_reading", "part_settings", "part_settings2", "part_uploads")
    found = [importlib.import_module(name) for name in names]
    del CHECKS[before:]
    for name in set(sys.modules) - known:
        if name.startswith("part_") and name > __name__:
            del sys.modules[name]
    return found


editor, past, web, shown_there, reading, page, page2, uploads = helpers()
BUTTON, LIST, SWITCH, TEXT, Pane, begin, is_saved, mine, saved, translated = (
    page.BUTTON, page.LIST, page.SWITCH, page.TEXT, page.Pane, page.begin, page.is_saved, page.mine, page.saved, page2.translated)

MOVES = {"DisableAnimations": False}
ASSETS = HERE.parents[2] / "src/OddSnap/Assets"


# What moves

@contextlib.contextmanager
def windows_moves():
    """Windows itself has to allow it."""
    was = ctypes.c_int()
    user32.SystemParametersInfoW(0x1042, 0, ctypes.byref(was), 0)
    user32.SystemParametersInfoW(0x1043, 0, ctypes.c_void_p(1), 2)
    try:
        yield
    finally:
        user32.SystemParametersInfoW(0x1043, 0, ctypes.c_void_p(was.value), 2)


def frames(area, seconds=0.8):
    """What is there, again and again: when, and the picture."""
    left, top, right, bottom = (int(n) for n in area)
    size = right - left, bottom - top
    # Only this part of the screen: all of it takes so long that a short move is over after two pictures.
    whole = win32gui.GetDC(0)
    source = win32ui.CreateDCFromHandle(whole)
    to, picture = source.CreateCompatibleDC(), win32ui.CreateBitmap()
    picture.CreateCompatibleBitmap(source, *size)
    to.SelectObject(picture)
    found, began = [], time.perf_counter()
    try:
        while time.perf_counter() - began < seconds:
            at = time.perf_counter() - began
            to.BitBlt((0, 0), size, source, (left, top), win32con.SRCCOPY)
            found.append((at, picture.GetBitmapBits(True)))
            time.sleep(0.004)
    finally:
        to.DeleteDC(), source.DeleteDC(), win32gui.ReleaseDC(0, whole), win32gui.DeleteObject(picture.GetHandle())
    return [(at, numpy.frombuffer(bits, numpy.uint8).reshape(size[1], size[0], 4)[:, :, 2::-1].astype(int)) for at, bits in found]


def places(found, area, part, along, reach):
    """How far what is in `part` at the end is from there, in each frame where it is seen. `along`: 0 is down, 1 is right."""
    end = found[-1][1].mean(axis=-1)
    back = float(numpy.median(end))
    ink = lambda picture: abs(picture - back) > 40
    left, top, right, bottom = part[0] - area[0], part[1] - area[1], part[2] - area[0], part[3] - area[1]
    letters = ink(end)[top:bottom, left:right]
    true("there is something to follow", letters.sum() > 30)
    moved = []
    for at, picture in found:
        now = ink(picture.mean(axis=-1))
        for by in sorted(range(-reach, reach + 1), key=abs):
            y, x = (by, 0) if along == 0 else (0, by)
            if top + y < 0 or left + x < 0:
                continue
            there = now[top + y:bottom + y, left + x:right + x]
            # Most of what is drawn has to be the same, not most of what is empty.
            if there.shape == letters.shape and (there & letters).sum() > 0.9 * letters.sum() and there.sum() < 1.15 * letters.sum():
                moved.append((round(at, 3), by))
                break
    return moved


def press_and_look(part, area, seconds=0.8):
    move(*part.middle)
    time.sleep(0.4)
    mouse_down(), mouse_up()
    return frames(area, seconds)


@mine("the tabs of History slide in", "Tabs inside History slide in from the side")
def _(t):
    with windows_moves():
        begin(t, MOVES)
        pane = Pane(t, "History")
        tab = lambda name: next(part for part in pane.read() if part.name == name and "radio" in part.kind and part.is_shown)
        text = lambda name: next(part for part in pane.read() if part.name == name and TEXT(part) and part.is_shown)
        names = [part.name for part in pane.read() if "radio" in part.kind and part.is_shown]
        true(f"two tabs: {names}", len(names) == 2 and names[1] == "Settings")
        first = text("No captures yet").area
        tab("Settings").click()
        time.sleep(0.6)
        title = text("Auto-clear history").area
        tab(names[0]).click()
        time.sleep(0.6)
        for name, part, sign, side in (("Settings", title, 1, "right"), (names[0], first, -1, "left")):
            area = (part[0] - 34, part[1] - 4, part[2] + 34, part[3] + 4)
            for again in range(5):
                moved = places(press_and_look(tab(name), area), area, part, 1, 30)
                away = [(at, by) for at, by in moved if by]
                if away:
                    break
                # The machine was busy with something else in those 0.2 seconds.
                tab(names[0] if name == "Settings" else "Settings").click()
                time.sleep(0.8)
            true(f"{name} comes from the {side}: {moved[:12]}", away and all(0 < by * sign <= 28 for _, by in away))
            true(f"{name} is at its place in time: {away[-1]}", away[-1][0] < 0.45 and moved[-1][1] == 0)


@mine("the bar beside the pages", "A colored bar slides and stretches to the chosen page in 220 ms")
def _(t):
    with windows_moves():
        begin(t, MOVES)
        pane = Pane(t, "General")
        for name in ("About", "General"):
            pane.go(name)
        items = {part.name: part for part in pane.menu(True)}
        first, last = items["General"], items["About"]
        area = (first.left - 2, first.top - 4, first.left + 12, last.bottom + 4)
        # Above some there is room and a line, which belong to them.
        middle = lambda item: item.bottom - 20 * pane.scale

        def bar(picture):
            """From where to where there is a strong color."""
            rows = (picture.max(axis=-1) - picture.min(axis=-1) > 60).any(axis=1).nonzero()[0]
            return (int(rows[0]) + area[1], int(rows[-1]) + 1 + area[1]) if len(rows) else None

        for old, new in ((first, last), (last, first)):
            before = bar(pixels(screen(area)).astype(int))
            true(f"the bar is 16 long and beside {old.name}: {before}", before and abs(before[1] - before[0] - 16) <= 1 and abs(sum(before) / 2 - middle(old)) <= 2)
            seen = [(round(at, 3), bar(picture)) for at, picture in press_and_look(new, area)]
            seen = [one for one in seen if one[1]]
            after = seen[-1][1]
            true(f"at the end it is 16 long and beside {new.name}: {after}", abs(after[1] - after[0] - 16) <= 1 and abs(sum(after) / 2 - middle(new)) <= 2)
            between = [(at, ends) for at, ends in seen if ends not in (before, after)]
            true(f"it is longer on the way: {seen[:14]}", any(ends[1] - ends[0] > 32 for _, ends in between))
            true(f"it is there in time: {between[-1]}", between[-1][0] < 0.5)


@mine("the menu slides over the page", "The menu opens over the page with a 200 ms slide")
def _(t):
    with windows_moves():
        begin(t, MOVES)
        pane = Pane(t, large=False)
        user32.SetWindowPos(pane.handle, 0, 60, 40, 640, 600, 0x14)
        time.sleep(0.6)
        same("the menu is not there", pane.menu(True), [])
        text = lambda: next(part.area for part in pane.read() if part.name == "UI scale" and TEXT(part) and part.is_shown)
        place = text()
        left, top, right, bottom = pane.area
        area = (left, top + 60, left + 420, bottom - 20)
        button = next(part for part in pane.read() if part.name == "Open menu" and part.is_shown)
        before = pixels(screen(area)).astype(int)
        found = press_and_look(button, area)
        after = found[-1][1]
        same("the menu is there", len(pane.menu(True)), 10)
        same("the page stays where it is", text(), place)
        covered = (abs(after - before).max(axis=-1) > 6).any(axis=0).nonzero()[0]
        true(f"the menu covers the left of the page, from {covered[0]} to {covered[-1]}", covered[0] < 60 and covered[-1] < 420)
        changing = [at for at, picture in found if (abs(picture - after).max(axis=-1) > 6).mean() > 0.005]
        begins = [at for at, picture in found if (abs(picture - before).max(axis=-1) > 6).mean() > 0.005]
        half = [at for at in changing if at in begins]
        true("there are pictures on the way", half)
        true(f"it takes {changing[-1] - begins[0]:.3f} seconds", changing[-1] - begins[0] < 0.45)
        # It slides: at first only its end is there, so far from the left nothing has changed yet.
        edges = [(abs(picture - before).max(axis=-1) > 6).mean(axis=0) for at, picture in found if at in half]
        shares = [(round(edge[4:30].mean(), 2), round(edge[190:215].mean(), 2)) for edge in edges]
        true(f"the menu is not at its full width at first: {shares[:12]}", any(far < 0.7 * near for near, far in shares))


@mine("a row in the hand and the others", "The lifted row follows the mouse and the others slide aside in 180 ms")
def _(t):
    with windows_moves():
        begin(t, MOVES)
        rows = page.Rows(t)
        one, next_one = rows.row("Text"), rows.row("Black out")
        high = next_one.top - one.top
        true(f"a row is {high} high", 40 <= high <= 120)
        x = one.left + 6
        name = pixels(screen(one.area)).mean(axis=-1)
        ink = abs(name - numpy.median(name)) > 40
        drag(x, one.middle[1], x, one.middle[1] + 12, release=False, steps=8)
        time.sleep(0.3)
        lifted = lambda by: pixels(screen((one.left, one.top + by, one.right, one.bottom + by))).mean(axis=-1)
        for by in (12, 20):
            move(x, one.middle[1] + by)
            time.sleep(0.25)
            now = lifted(by)
            there = abs(now - numpy.median(now)) > 30
            # The letters are smoothed in another way while the row is in the hand.
            there = there | numpy.roll(there, 1, axis=1) | numpy.roll(there, -1, axis=1)
            alike = max((numpy.roll(there, n, axis=0) & ink).sum() for n in (-2, -1, 0, 1, 2)) / ink.sum()
            true(f"the row is {by} lower, like the pointer: {alike:.2f}", alike > 0.8)
        area = (next_one.left, one.top - 2, next_one.right, next_one.bottom + 2)
        target = (next_one.left, next_one.top - high, next_one.right, next_one.bottom - high)
        # Below the other one, and to the side, where the row in the hand does not cover it.
        move(x + next_one.right - next_one.left + 260, next_one.middle[1] + 6)
        found = frames(area)
        moved = places(found, area, target, 0, high)
        away = [(at, by) for at, by in moved if 0 < by < high]
        true(f"the other row slides up: {moved[:14]}", away and moved[-1][1] == 0)
        true(f"it is there in time: {away[-1]}", away[-1][0] < 0.42)
        keys("esc")
        mouse_up()
        time.sleep(0.6)
        same("the order after Esc", saved(t, "ToolbarToolOrderIds"), None)


@mine("the mouse is taken away during a drag", "Losing the mouse during a drag puts everything back")
def _(t):
    begin(t)
    rows = page.Rows(t)
    one, below = rows.row("Text"), rows.row("Black out")
    place = lambda name: next(part.area for part in rows.pane.read() if TEXT(part) and part.name == name and part.is_shown)
    before = place("Black out")
    x = one.left + 6
    drag(x, one.middle[1], x, below.middle[1] + 10, release=False, steps=20)
    time.sleep(0.4)
    try:
        # Another window comes, like with Alt+Tab.
        t.page.to_front()
        wait("the other window is in front", lambda: front() != rows.pane.handle)
        time.sleep(0.6)
    finally:
        mouse_up()
    page.to_front(rows.pane.handle)
    time.sleep(0.6)
    same("the order in the file", saved(t, "ToolbarToolOrderIds"), None)
    rows.are(page.PINNED, page.MORE)
    same("where the next row is", place("Black out"), before)


@mine("the picture of the sound", "A small picture of 24 bars shows the sound and lights up while it plays")
def _(t):
    with windows_moves():
        begin(t, MOVES)
        pane = Pane(t, "General")
        button = pane.see("Play the capture sound", BUTTON)
        move(button.left - 200, button.top)
        time.sleep(0.6)
        area = wave_of(button)
        bars = columns(area)
        same("how many bars", len(bars), 24)
        true(f"each is 2 wide, and there are 2 between them: {bars}", all(right - left == 2 for left, right in bars) and all(other[0] - one[0] == 4 for one, other in zip(bars, bars[1:])))
        picture = pixels(screen(area)).astype(int)
        back = numpy.median(picture.reshape(-1, 3), axis=0)
        heights = [int((abs(picture[:, left:right] - back).max(axis=-1) > 30).any(axis=1).sum()) for left, right in bars]
        true(f"they have several heights, up to 20: {heights}", len(set(heights)) >= 4 and max(heights) <= 20 and min(heights) >= 2)
        lit = lambda one: [bool((one[:, left:right].max(axis=-1) - one[:, left:right].min(axis=-1) > 60).any()) for left, right in bars]
        same("bars with a color before", sum(lit(picture)), 0)
        found = press_and_look(button, area, 1.6)
        counts = [sum(lit(one)) for _, one in found]
        true(f"they light up: {counts}", max(counts) >= 20)
        some = next(one for _, one in found if 0 < sum(lit(one)) < 24)
        true("from the left", lit(some)[:sum(lit(some))] == [True] * sum(lit(some)))
        same("bars with a color afterwards", counts[-1], 0)


def wave_of(button):
    """The place of the bars in the button: 24 of 2, with 2 between them, 8 from its end."""
    return button.right - 8 - 94 - 5, button.middle[1] - 12, button.right - 4, button.middle[1] + 12


def columns(area):
    """From where to where something is drawn, along the picture."""
    picture = pixels(screen(area)).astype(int)
    back = numpy.median(picture.reshape(-1, 3), axis=0)
    drawn = (abs(picture - back).max(axis=-1) > 30).any(axis=0)
    ends = numpy.flatnonzero(numpy.diff(numpy.concatenate([[False], drawn, [False]]).astype(int)))
    return [(int(left), int(right)) for left, right in zip(ends[::2], ends[1::2])]


# From a message to a page

@check("from a message to the settings of a service", "Opening upload settings from elsewhere jumps to Uploads or Stickers and scrolls to the top", fresh=True)
def _(t):
    uploads.ready(t, uploads.WEBDAV, top={"AutoUploadScreenshots": True, "AutoIndexImages": False, "StickerUploadSettings": {"Provider": 1}}, WebDavUrl="https://localhost/dav")
    pane = Pane(t, large=False)
    for name, how, message, action, first in (("Uploads", "capture", "Upload setup needed", "Open Upload Settings", "Upload service"), ("Stickers", "sticker", "Sticker setup needed", "Open Sticker Settings", None)):
        page.to_front(pane.handle)
        user32.SetWindowPos(pane.handle, 0, 1000, 60, 800, 440, 0x14)
        time.sleep(0.4)
        pane.go(name)
        heading = lambda: next((part.top for part in pane.read() if TEXT(part) and part.name == name and part.is_shown and part.bottom - part.top > 26 and part.left > pane.area[0] + 200), None)
        top_part = lambda: next((part.name, part.top) for part in sorted(pane.read(), key=lambda part: part.top) if TEXT(part) and part.is_shown and part.left > pane.area[0] + 230 and part.top > pane.area[1] + 100)
        at_top = top_part()
        pane.scroll(-15)
        true(f"{name} is scrolled down", top_part() != at_top)
        pane.go("General")
        t.page.to_front()
        t.app.capture(how)
        drag(300, 300, 460, 390)
        t.app.no_overlay()
        t.app.message(message, 15)
        # The preview comes under it, and then it goes up.
        time.sleep(1)
        t.app.press(action)
        wait("the settings are in front", lambda: front() == pane.handle)
        wait(f"the page {name}", lambda: pane.heading(True) == name)
        time.sleep(0.4)
        same(f"the first text of {name}", top_part(), at_top)
        true("its title is seen", heading())
        if first:
            true(f"{first} is seen", pane.visible(first, LIST))


# Logos

def logo_file(name):
    return Image.open(ASSETS / name).convert("RGBA")


def looks_like(area, name, reach=5, size=16):
    """How far what is on the screen is from this logo, at the best place near the middle of `area`."""
    picture = pixels(screen((area[0] - reach, area[1] - reach, area[2] + reach, area[3] + reach))).astype(float)
    back = numpy.median(picture.reshape(-1, 3), axis=0) if size > 16 else picture[0, 0]
    logo = logo_file(name)
    logo.thumbnail((size, size), Image.LANCZOS)
    drawn = numpy.asarray(logo).astype(float)
    alpha = drawn[..., 3:] / 255
    wanted = drawn[..., :3] * alpha + back * (1 - alpha)
    high, wide = wanted.shape[:2]
    return min(float(abs(picture[y:y + high, x:x + wide] - wanted).mean()) for y in range(picture.shape[0] - high + 1) for x in range(picture.shape[1] - wide + 1))


# The number of a service, and its logo.
LOGOS = {4: "litterbox", 22: "tmpfiles", 7: "uguu", 23: "gofile", 3: "catbox", 1: "imgur", 2: "imgbb", 24: "imgpile", 5: "gyazo", 9: "dropbox", 10: "gdrive", 11: "onedrive", 12: "azure", 14: "immich", 18: "aws"}


@mine("the logos of the services", "Each service has its own logo in the list")
def _(t):
    begin(t)
    pane = Pane(t, "Uploads")
    files = {number: f"{name}_sq.png" for number, name in LOGOS.items()}
    done, wrong = [], []
    for n in range(len(page2.SERVICES)):
        box = pane.see("Upload service", LIST)
        number = saved(t, "ImageUploadDestination") or 0
        label = page2.SERVICES[n][0]
        move(box.left - 100, box.top)
        time.sleep(0.25)
        # In the closed list the choice stands with its picture, 12 from the edge.
        area = (box.left + 12, box.middle[1] - 8, box.left + 28, box.middle[1] + 8)
        true(f"{label} has a picture", numpy.ptp(pixels(screen(area)).astype(int).reshape(-1, 3), axis=0).max() > 40)
        if number in files:
            far = {name: looks_like(area, name) for name in files.values()}
            best = min(far, key=far.get)
            if best != files[number] or far[best] > 30:
                wrong.append(f"{label} looks like {best} ({far[best]:.0f}), and {far[files[number]]:.0f} from its own")
            done.append(number)
        if n + 1 < len(page2.SERVICES):
            box.click()
            time.sleep(0.3)
            keys("down", "enter", pause=0.05)
            is_saved(t, "ImageUploadDestination", page2.SERVICES[n + 1][1])
            time.sleep(0.3)
    same("wrong logos", wrong, [])
    same("services with a logo", sorted(done), sorted(files))


@mine("logos of one color in light and dark", "One-color logos follow light and dark mode")
def _(t):
    was = page2.is_light_now()
    try:
        page2.set_light(0)
        begin(t, {"ImageUploadDestination": 13})
        pane = Pane(t, "Uploads")
        for light, own, other in ((0, "github_on_dark.png", "github_on_light.png"), (1, "github_on_light.png", "github_on_dark.png"), (0, "github_on_dark.png", "github_on_light.png")):
            page2.set_light(light)
            wait("the window has the new colors", lambda: page2.is_near(page2.back_of(pane.handle), page2.LIGHT if light else page2.DARK), 6)
            box = pane.see("Upload service", LIST)
            move(box.left - 100, box.top)
            time.sleep(0.5)
            area = (box.left + 12, box.middle[1] - 8, box.left + 28, box.middle[1] + 8)
            near, far = looks_like(area, own), looks_like(area, other)
            true(f"{own} with light {light}: {near:.0f}, and {far:.0f} from the other", near < 30 and near < far / 1.5)
    finally:
        page2.set_light(was)


@check("who has the upload, on the card", "A card shows the logo of the upload host, or up to 4 letters of its name", fresh=True)
def _(t):
    providers = ("Catbox", "Imgur", "WebDAV", "FTP")
    shots = [past.shot(f"by {name}.png", 60 + n, url=f"https://localhost/{n}", provider=name, color=(120, 120, 120)) for n, name in enumerate(providers)]
    past.begin(t, *shots, more={"AutoIndexImages": False, "UiScale": 1.0})
    past.open_page(t)
    move(5, 500)
    time.sleep(1)
    sign = lambda name: next((part for part in t.app.parts(past.SETTINGS) if part.is_shown and part.name == f"Uploaded with {name}."), None)
    for name, other in (("Catbox", "imgur_sq.png"), ("Imgur", "catbox_sq.png")):
        part = wait(f"the sign of {name}", lambda: sign(name))
        area = (part.middle[0] - 8, part.middle[1] - 8, part.middle[0] + 8, part.middle[1] + 8)
        own = f"{name.lower()}_sq.png"
        near, far = looks_like(area, own, 4), looks_like(area, other, 4)
        true(f"the logo of {name}: {near:.0f}, and {far:.0f} from another", near < 0.65 * far)
    # Large, so the letters do not touch each other.
    past.begin(t, *shots, more={"AutoIndexImages": False, "UiScale": 1.4})
    past.open_page(t)
    move(5, 500)
    time.sleep(1)
    for name, letters in (("WebDAV", 4), ("FTP", 3)):
        part = wait(f"the sign of {name}", lambda: sign(name))
        picture = pixels(screen(part.area)).mean(axis=-1)
        drawn = (picture - numpy.median(picture) > 90).any(axis=0)
        ends = numpy.flatnonzero(numpy.diff(numpy.concatenate([[False], drawn, [False]]).astype(int)))
        # Two of them can touch each other.
        true(f"{name} has {letters} letters: {len(ends) // 2}", letters - 1 <= len(ends) // 2 <= letters)


# History

@check("a long history", "More cards load while scrolling, 18 at a time", fresh=True)
def _(t):
    # The windows makes the cards that are near what is seen, so not 18 at a time.
    names = [f"n{n:03}.png" for n in range(90)]
    past.begin(t, *(past.shot(name, 60 + n, size=(64, 40)) for n, name in enumerate(names)), more={"AutoIndexImages": False})
    window = past.open_page(t)
    seen = past.order(t)
    true(f"{len(seen)} cards at first", 8 <= len(seen) < 60)
    same("the first ones", seen, names[:len(seen)])
    found = set(seen)
    move(*window.middle)
    for _ in range(40):
        wheel(-3)
        time.sleep(0.25)
        found |= set(past.order(t))
        if names[-1] in found:
            break
    same("cards that never came", sorted(set(names) - found), [])


@check("a video without FFmpeg", "This needs FFmpeg; without it a plain VIDEO picture shows", fresh=True)
def _(t):
    path = os.environ["PATH"]
    try:
        os.environ["PATH"] = ";".join(folder for folder in path.split(";") if not (Path(folder) / "ffmpeg.exe").exists())
        true("there is no FFmpeg", not shutil.which("ffmpeg"))
        past.begin(t, past.shot("clip.mp4", kind=3, data=shown_there.made_video("clip.mp4", 1).read_bytes()), more={"AutoIndexImages": False})
        past.open_page(t)
        past.choose(t, "History category", next(name for name in tabs(t) if "ideo" in name))
        one = past.card(t, "clip.mp4", "video")
        move(5, 500)
        time.sleep(2)
        picture = pixels(screen((one.left + 4, one.top + 4, one.right - 4, one.top + 90))).astype(int)
        true("something is drawn in place of the film", numpy.ptp(picture.reshape(-1, 3), axis=0).max() > 60)
        same("small pictures of it", past.thumbnail(HISTORY / past.month() / "clip.mp4"), [])
        true("the sign to play it", any(part.name.startswith("This history item is a video.") for part in t.app.parts(past.SETTINGS)))
    finally:
        os.environ["PATH"] = path
        t.app.wanted = None


def tabs(t):
    box = t.app.part("History category", window=past.SETTINGS, kind="combo box")
    box.click()
    time.sleep(0.4)
    names = [part.name for part in t.app.parts() if part.kind == "list item" and part.is_shown]
    keys("esc")
    time.sleep(0.3)
    return names


@check("the search index cannot be reset", "A failed index reset leaves the old index in place", fresh=True, errors=True)
def _(t):
    past.begin(t, past.shot("words.png", text="Purple elephant", color="white", read="what it said before"))
    window = past.open_page(t)
    past.card(t, "words.png")
    time.sleep(1)
    t.app.press("Settings", window=past.SETTINGS, kind="radio button")
    move(*window.middle)
    wheel(-15)
    time.sleep(0.5)
    other = sqlite3.connect(past.DB, timeout=10, isolation_level=None)
    try:
        # Another program writes and does not stop. OddSnap waits 30 seconds for it.
        other.execute("BEGIN IMMEDIATE")
        t.app.press("Reset image search cache", window=past.SETTINGS)
        past.asks(t, "Reset Image Indexes")
        past.answer(t, "Reset")
        text = t.app.message("Reset index failed", 40)
        true(f"{text!r}", "Existing search data was left in place." in text)
        same("messages that it worked", [title for title, _ in t.app.messages() if title == "Image indexes reset"], [])
    finally:
        if other.in_transaction:
            other.execute("ROLLBACK")
        other.close()
    time.sleep(1.5)
    same("what the search knows", past.readings(t)["words.png"]["ocrText"], "what it said before")


# How drawings and texts look

@check("the look of drawings from the file", "Drawing look: color, text color, line weight, filled shapes, hand-drawn style", "Text look: font, size, bold, italic, outline, shadow, background", settings={})
def _(t):
    look = {"ToolColorArgb": editor.number_of(editor.GREEN), "TextColorArgb": editor.number_of(editor.BLUE), "LineWeight": 2.0, "FillShapes": True, "HandDrawn": True, "TextFontFamily": "Verdana",
            "TextFontSize": 36.0, "TextBold": False, "TextItalic": True, "TextStroke": False, "TextShadow": False, "TextBackground": True}
    for _ in range(2):
        e = editor.opened(t, choices=look)
        keys("r")
        e.draw(60, 60, 200, 140)
        keys("t")
        e.click(60, 220)
        write("abc")
        keys("esc")
        shape, text = e.drawings(len(t.files("png")) + 1)
        same("the rectangle", [shape[name] for name in ("$type", "Color", "Weight", "Filled", "HandDrawn")], ["rectshape", look["ToolColorArgb"], 2, True, True])
        same("the text", [text[name] for name in ("$type", "Text", "Color", "FontFamily", "FontSize", "Bold", "Italic", "Stroke", "Shadow", "Background")],
             ["text", "abc", look["TextColorArgb"], "Verdana", 36, False, True, False, False, True])
        # By hand it is filled with lines.
        inside_it = [editor.at(e.result, x, y) == editor.GREEN for x in range(90, 170, 3) for y in range(80, 121, 3)]
        true(f"the rectangle is filled in its color: {sum(inside_it)} of {len(inside_it)}", sum(inside_it) > 0.12 * len(inside_it))
        # Once more after a start, from what it wrote itself.
        t.app.restart()
        now = t.app.settings()["Annotation"]
        same("the file", {name: now.get(name) for name in look}, look)


@check("private info when the drawings are deleted", "Changeable drawings kept for later are covered too", fresh=True, settings=reading.HIDES | {"ShowCaptureMagnifier": False})
def _(t):
    picture, found = reading.private_page([["Mail", "jane.doe@example.com", "today"], ["Nothing to see in this row"]])
    with reading.Shown(t, picture, (300, 60)) as shown:
        t.app.capture("capture")
        # Over the address, so that the drawing covers it at first.
        keys("l")
        left, top, right, bottom = found[0][1]
        drag(300 + left, 60 + (top + bottom) // 2, 300 + right, 60 + (top + bottom) // 2)
        keys("enter")
        drag(*shown.place)
        t.app.no_overlay()
        file = t.file(seconds=40)
    editor.kept(file, 10)
    with Image.open(file) as saved_:
        e = editor.Editor(t, saved_.convert("RGB"), lambda: t.app.run("open", str(file)))
    before = file.read_bytes()
    left, top, right, bottom = found[0][1]
    keys("v")
    e.click((left + right) // 2, (top + bottom) // 2)
    keys("delete")
    time.sleep(0.3)
    keys("ctrl+s")
    wait("it is saved without the line", lambda: file.read_bytes() != before, 12)
    time.sleep(0.3)
    with Image.open(file) as after:
        true("the address is still covered", reading.is_black(after.convert("RGB"), found[0][1]))


# Languages

@check("dates and numbers of a language", "Dates and numbers follow the chosen language", fresh=True)
def _(t):
    long_ago = time.mktime((2025, 3, 14, 12, 0, 0, 0, 0, -1))
    shots = lambda: (past.shot("old.png", time.time() - long_ago), past.shot("film.mp4", 7200, kind=3, data=b"x" * (3 * 512 * 1024)))
    for language, month, size in (("en", "March 14, 2025", "1.5 MB"), ("de", "M\u00e4rz 14, 2025", "1,5 MB"), ("fr", "mars 14, 2025", "1,5 MB")):
        past.begin(t, *shots(), more={"InterfaceLanguage": language, "AutoIndexImages": False})
        t.app.run("history")
        page.the_window(t)
        found = lambda: [part.name for part in t.app.parts() if part.is_shown]
        wait(f"the day in {language}", lambda: month in found(), 12)
        t.app.stop()
        # The films have a list of their own.
        past.begin(t, *shots()[1:], more={"InterfaceLanguage": language, "AutoIndexImages": False})
        t.app.run("history")
        window = page.the_window(t)
        time.sleep(1)
        box = next(part for part in t.app.parts() if part.kind == "combo box" and part.is_shown and part.name == translated(language, "History category"))
        for _ in range(4):
            if any(size in name for name in found()):
                break
            box.click()
            time.sleep(0.3)
            keys("down", "enter", pause=0.05)
            time.sleep(0.7)
        true(f"the size in {language} is {size}", any(size + " " in name or name.endswith(size) for name in found()))


def in_language(t, language, number, **settings):
    """A page in this language, by its place in the menu."""
    begin(t, {"InterfaceLanguage": language} | settings)
    t.app.run("settings")
    window = page.the_window(t)
    user32.SetWindowPos(window.handle, 0, 40, 20, 1100, 940, 0x14)
    page.to_front(window.handle)
    time.sleep(1)
    menu = lambda: sorted((part for part in t.app.parts() if part.kind == "list item" and part.is_shown and 150 < part.right - part.left < 230), key=lambda part: part.top)
    wait("the menu with ten pages", lambda: len(menu()) == 10)
    items = menu()
    items[number].click()
    time.sleep(0.8)
    # Where it is now.
    return page.the_window(t)


def see(t, window, find):
    """Scrolls down until it is there, from the top."""
    move(window.area[0] + 550, window.area[1] + 500)
    wheel(40)
    time.sleep(0.4)
    for _ in range(14):
        found = next((part for part in t.app.parts() if part.is_shown and window.area[1] + 60 < part.top and part.bottom < window.area[1] + 900 and find(part)), None)
        if found:
            move(window.area[0] + 550, window.area[1] + 45)
            time.sleep(0.4)
            return found
        wheel(-3)
        time.sleep(0.3)
    raise Fail("it is not on the page")


def ink_in(area, strong=45):
    """What is drawn there, cut out of its surroundings."""
    picture = pixels(screen(area)).mean(axis=-1)
    drawn = abs(picture - numpy.median(picture)) > strong
    true(f"there is something at {area}", drawn.any())
    lines, across = drawn.any(axis=1).nonzero()[0], drawn.any(axis=0).nonzero()[0]
    return drawn[lines[0]:lines[-1] + 1, across[0]:across[-1] + 1]


def alike(one, other):
    """The share of the points that are the same. The edges can be one point further."""
    high, wide = min(one.shape[0], other.shape[0]), min(one.shape[1], other.shape[1])
    if abs(one.shape[0] - other.shape[0]) > 1 or abs(one.shape[1] - other.shape[1]) > 1:
        return 0.0
    return float((one[:high, :wide] == other[:high, :wide]).mean())


@mine("what is not turned around", "Pictures, shortcuts, addresses, codes and sound bars are not turned", "Arrows that lead onward are turned")
def _(t):
    looks = {}
    for language in ("en", "ar"):
        window = in_language(t, language, 0)
        name = translated(language, "Play the capture sound")
        button = see(t, window, lambda part: BUTTON(part) and part.name == name)
        area = wave_of(button)
        if language == "ar":
            # The button is not turned as a whole, or it is: the bars are at the one end or at the other.
            other = (button.left + 4, area[1], button.left + 8 + 94 + 5, area[3])
            area = max(area, other, key=lambda one: len(columns(one)))
        same(f"bars in {language}", len(columns(area)), 24)
        looks[language, "bars"] = ink_in(area, 25)
        window = in_language(t, language, 9)
        title = see(t, window, lambda part: TEXT(part) and part.name == "OddSnap")
        y = title.bottom
        logo = (title.left - 16 - 30, y - 16, title.left - 14, y + 16) if language == "en" else (title.right + 14, y - 16, title.right + 16 + 30, y + 16)
        looks[language, "logo"] = ink_in(logo)
        how = translated(language, "How it works")
        row = see(t, window, lambda part: BUTTON(part) and part.name == how)
        arrow = (row.right - 34, row.middle[1] - 10, row.right - 8, row.middle[1] + 10) if language == "en" else (row.left + 8, row.middle[1] - 10, row.left + 34, row.middle[1] + 10)
        looks[language, "arrow"] = ink_in(arrow)
        # A shortcut, an address and a code.
        window = in_language(t, language, 3, FileNameTemplate="{year}-7 (a)")
        name = translated(language, "File name pattern")
        looks[language, "pattern"] = ink_in(inside(see(t, window, lambda part: page.EDIT(part) and part.name == name)))
        window = in_language(t, language, 2, FullscreenHotkeyModifiers=3, FullscreenHotkeyKey=0x37)
        keys_ = lambda part: BUTTON(part) and any(text and re.fullmatch(r"Ctrl ?\+ ?Alt ?\+ ?7", text) for text in (part.value, part.name, page.help_of(part)))
        looks[language, "shortcut"] = ink_in(inside(see(t, window, keys_)))
    for what in ("bars", "logo", "pattern", "shortcut"):
        share = alike(looks["en", what], looks["ar", what])
        true(f"{what} look the same in Arabic: {share:.3f}, {looks['en', what].shape} and {looks['ar', what].shape}", share > 0.95)
    true("the logo is not the same when it is turned", alike(looks["en", "logo"], looks["en", "logo"][:, ::-1]) < 0.9)
    arrow = looks["en", "arrow"]
    share = alike(arrow[:, ::-1], looks["ar", "arrow"])
    true(f"the arrow is turned: {share:.3f}, and {alike(arrow, looks['ar', 'arrow']):.3f} when it were not", share > 0.88 and share > alike(arrow, looks["ar", "arrow"]))


def inside(part):
    return part.left + 6, part.top + 5, part.right - 6, part.bottom - 5


@check("links and codes on cards in Arabic", fresh=True)
def _(t):
    looks = {}
    link = "https://localhost/a/b/"
    for language in ("en", "ar"):
        past.begin(t, past.shot("half.png", data=halves()), past.shot("sent.png", 70, url=link, provider="Imgur"), more={"InterfaceLanguage": language, "AutoIndexImages": False})
        t.app.run("history")
        window = page.the_window(t)
        user32.SetWindowPos(window.handle, 0, 40, 20, 1300, 900, 0x14)
        time.sleep(1.5)
        move(5, 500)
        part = wait("the link", lambda: next((part for part in t.app.parts() if part.is_shown and TEXT(part) and part.name.endswith(link)), None))
        looks[language] = ink_in((part.left - 1, part.top, part.right + 1, part.bottom), 60)
        one = wait("the card", lambda: next((part for part in t.app.parts() if part.is_shown and BUTTON(part) and part.name.endswith(", half.png")), None))
        time.sleep(1)
        y = one.top + 40
        color = lambda x: tuple(int(n) for n in pixels(screen((x, y, x + 1, y + 1)))[0, 0])
        left, right = color(one.left + 20), color(one.right - 20)
        true(f"the picture in {language} is red at the left and blue at the right: {left}, {right}", left[0] > 150 > left[2] and right[2] > 150 > right[0])
    true(f"the link looks the same: {alike(looks['en'], looks['ar']):.3f}", alike(looks["en"], looks["ar"]) > 0.9)


def halves():
    picture = Image.new("RGB", (640, 400), (220, 30, 30))
    picture.paste((30, 30, 220), (320, 0, 640, 400))
    file = io.BytesIO()
    picture.save(file, "PNG")
    return file.getvalue()


def side_of(before, after):
    """On which side of the box what is new was drawn: 0 is left, 1 is right."""
    new = (abs(after - before).max(axis=-1) > 40).any(axis=0).nonzero()[0]
    true("something is new in the box", len(new))
    return float(new.mean() / before.shape[1])


def typed_side(part, text, margin=0):
    """Types into a box and looks where it comes."""
    part.click()
    time.sleep(0.4)
    keys("ctrl+a", "delete")
    time.sleep(0.3)
    left, top, right, bottom = inside(part)
    area = (left + margin, top, right - margin, bottom - 2)
    write(text)
    time.sleep(0.5)
    with_text = pixels(screen(area)).astype(int)
    keys("ctrl+a", "delete")
    time.sleep(0.5)
    return side_of(pixels(screen(area)).astype(int), with_text)


@mine("boxes of one line in Arabic", "One-line text boxes and password boxes stay left to right", "Search boxes do turn around")
def _(t):
    window = in_language(t, "ar", 8, ImageUploadDestination=16)
    for name in ("SFTP host", "SFTP password"):
        wanted = translated("ar", name)
        part = see(t, window, lambda part: page.EDIT(part) and part.name == wanted)
        part.click()
        time.sleep(0.3)
        left, top, right, bottom = inside(part)
        # No placeholder and no line of the keyboard: the text appears where it is.
        area = (left, top, right - 40, bottom - 3)
        before = pixels(screen(area)).astype(int)
        write("abc")
        time.sleep(0.4)
        side = side_of(before, pixels(screen(area)).astype(int))
        true(f"{name} begins at the left: {side:.2f}", side < 0.35)
    left, top, right, bottom = page.client(window.handle)
    box = next(part for part in t.app.parts() if part.kind == "edit" and part.is_shown and part.left > right - 230)
    box.click()
    time.sleep(0.3)
    write("qz")
    time.sleep(0.5)
    left, top, right, bottom = inside(box)
    # The magnifying glass and the button to empty it are at the ends.
    picture = pixels(screen((left, top, right, bottom - 3))).mean(axis=-1)
    drawn = (abs(picture - numpy.median(picture)) > 60).any(axis=0).nonzero()[0] / picture.shape[1]
    # Letters that are written from the left stay together at the left, as in every box of Windows. What belongs to the box is turned.
    true(f"the glass is at the right and the button to empty it at the left: {drawn}", drawn.max() > 0.9 and drawn.min() < 0.12)


@check("free text goes its own way", "Text boxes with free text follow their first letter", fresh=True)
def _(t):
    for language in ("en", "ar"):
        t.app.start(reading.READ | {"InterfaceLanguage": language}, is_new=True)
        with reading.Shown(t, reading.text_picture([reading.FOX])) as shown:
            reading.take(t, "text", shown.place)
            title = translated(language, "Text capture")
            window = t.app.window(title, 15)
            time.sleep(0.6)
        name = translated(language, "Recognized text")
        for text, is_right in (("abc", False), ("\u05e9\u05dc\u05d5\u05dd", True), ("12 abc", False), ("- \u05e9\u05dc\u05d5\u05dd", True)):
            page.to_front(window.handle)
            part = t.app.part(name, window=title)
            part.click()
            keys("ctrl+a")
            write(text)
            wait("what was typed", lambda: t.app.part(name, window=title).value == text, 5)
            time.sleep(0.4)
            # The first line only.
            picture = pixels(screen((part.left + 6, part.top + 5, part.right - 14, part.top + 28))).mean(axis=-1)
            drawn = (abs(picture - numpy.median(picture)) > 60).any(axis=0).nonzero()[0] / picture.shape[1]
            true(f"{text!r} in {language} is at the {'right' if is_right else 'left'}: {drawn.mean() if len(drawn) else None}", len(drawn) and (drawn.mean() > 0.7) == is_right and (drawn.mean() < 0.3) != is_right)


# Colors

ACCENT = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent"


@contextlib.contextmanager
def accent(*eight):
    """The colors that Windows makes of the one that somebody chose, from light to dark: three light ones, itself, three dark ones and one more."""
    with winreg.CreateKeyEx(winreg.HKEY_CURRENT_USER, ACCENT, 0, winreg.KEY_ALL_ACCESS) as key:
        try:
            old = winreg.QueryValueEx(key, "AccentPalette")[0]
        except OSError:
            old = None

        def tell():
            answer = ctypes.c_size_t()
            user32.SendMessageTimeoutW(0xFFFF, 0x1A, 0, "ImmersiveColorSet", 2, 500, ctypes.byref(answer))

        try:
            winreg.SetValueEx(key, "AccentPalette", 0, winreg.REG_BINARY, bytes(n for color in eight for n in (*color, 0)))
            tell()
            yield
        finally:
            winreg.SetValueEx(key, "AccentPalette", 0, winreg.REG_BINARY, old) if old is not None else winreg.DeleteValue(key, "AccentPalette")
            tell()


def contrast(one, other):
    linear = lambda n: n / 255 / 12.92 if n / 255 <= 0.04045 else ((n / 255 + 0.055) / 1.055) ** 2.4
    light = sorted((sum(share * linear(n) for share, n in zip((0.2126, 0.7152, 0.0722), color)) + 0.05 for color in (one, other)), reverse=True)
    return light[0] / light[1]


def color_of_switch(t):
    """The fill of a switch that is on."""
    pane = Pane(t, "Capture", large=False)
    part = pane.see("Save screenshots to file", SWITCH)
    true("the switch is on", part.has("on"))
    pane.rest()
    time.sleep(0.5)
    # It is 40 by 20, at the end of its place, and the knob is at its right.
    picture = pixels(screen((part.left, part.middle[1] - 6, part.right, part.middle[1] + 6))).astype(int)
    colors, counts = numpy.unique(picture.reshape(-1, 3), axis=0, return_counts=True)
    back = picture[0, 0]
    found = [(count, tuple(int(n) for n in color)) for color, count in zip(colors, counts) if abs(color - back).max() > 12]
    true("the switch has a color", found)
    return max(found)[1]


def color_of_bar(t):
    """The colors of the bar with the tools, where one is chosen."""
    t.page.to_front()
    t.app.capture()
    chosen = next(part for part in t.app.parts("OddSnap") if part.is_shown and part.kind == "button" and part.has("on"))
    move(chosen.left - 300, chosen.bottom + 400)
    time.sleep(0.4)
    picture = pixels(screen(chosen.area)).astype(int)
    keys("esc")
    t.app.no_overlay()
    return picture


GREENS = [(200, 255, 200), (40, 220, 90), (30, 180, 70), (20, 150, 50), (10, 110, 40), (5, 80, 30), (0, 50, 20), (255, 0, 255)]


@mine("the accent color", "Uses the accent color of the system (Presentation/Theme.Windows")
def _(t):
    was = page2.is_light_now()
    try:
        for light, wanted in ((0, GREENS[1]), (1, GREENS[4])):
            page2.set_light(light)
            with accent(*GREENS):
                begin(t, {"SaveToFile": True})
                found = color_of_switch(t)
                true(f"the switch with light {light} is {found}, not {wanted}", page2.is_near(found, wanted, 8))
                near = (abs(color_of_bar(t) - wanted).max(axis=-1) < 24).sum()
                true(f"the bar with the tools has it too: {near} points", near > 12)
    finally:
        page2.set_light(was)


@mine("an accent color that is too dark or too pale", "A very dark or very pale accent is shifted so text on it stays readable")
def _(t):
    was = page2.is_light_now()
    dark, pale = [(12, 10, 40)] * 8, [(250, 245, 200)] * 8
    try:
        for light, colors, on in ((0, dark, (0, 0, 0)), (1, pale, (255, 255, 255))):
            page2.set_light(light)
            with accent(*colors):
                begin(t, {"SaveToFile": True})
                found = color_of_switch(t)
                true(f"the color {found} of the switch has a contrast of {contrast(found, on):.1f} with what is on it", contrast(found, on) >= 4.8)
                strongest = max(contrast(tuple(int(n) for n in color), on) for color in color_of_bar(t).reshape(-1, 3))
                true(f"so has that of the bar with the tools: {strongest:.1f}", strongest >= 4.8)
    finally:
        page2.set_light(was)


# Text, window, chosen, on what is chosen, buttons, gray, links.
THEME = (8, 5, 13, 14, 15, 18, 17, 26)


def of_theme():
    found = []
    for number in THEME:
        color = user32.GetSysColor(number)
        found.append((color & 255, color >> 8 & 255, color >> 16 & 255))
    return numpy.array(sorted(set(found)), dtype=float)


def strangers(picture, theme):
    """The share of the points that are not a color of the theme, and not between two of them like the edges of letters."""
    colors = picture.reshape(-1, 3).astype(float)
    far = numpy.full(len(colors), 1e9)
    for n, one in enumerate(theme):
        for other in theme[n:]:
            way = other - one
            length = float(way @ way)
            share = numpy.clip((colors - one) @ way / length, 0, 1)[:, None] if length else 0
            far = numpy.minimum(far, abs(colors - (one + share * way)).max(axis=1))
    return float((far > 26).mean())


def failed_message(t):
    """A message that something failed. Where it is."""
    t.page.to_front()
    t.app.capture("capture")
    drag(300, 300, 460, 390)
    t.app.no_overlay()
    t.app.message("Save failed", 12)
    parts = t.app.parts("OddSnap")
    cards = []
    for part in parts:
        if part.kind == "tool bar":
            cards.append([part])
        elif cards:
            cards[-1].append(part)
    card = next(card for card in cards if any(part.name == "Save failed" for part in card))
    move(300, 900)
    time.sleep(0.8)
    return card


def middle_edge(card):
    """From outside to inside, in the middle of its left side."""
    bar = card[0]
    y = (bar.top + bar.bottom) // 2
    return pixels(screen((bar.left - 6, y, bar.left + 12, y + 1)))[0].astype(int)


@mine("everything in the colors of a contrast theme", "A Windows contrast theme replaces every color with its own", "Surfaces get a 1 pixel outline in contrast themes, else none", "Red and green are dropped, the icon and text say it instead", errors=True)
def _(t):
    settings = {"SaveDirectory": "Q:\\nowhere", "SaveToFile": True, "SaveHistory": True, "AfterCapture": 0}
    red = lambda picture: int(((picture[..., 0] - picture[..., 1:].max(axis=-1)) > 60).sum())
    begin(t, settings)
    card = failed_message(t)
    ordinary = pixels(screen(card[0].area)).astype(int)
    true(f"a failure is red in an ordinary theme: {red(ordinary)}", red(ordinary) > 15)
    surface = numpy.median(ordinary.reshape(-1, 3), axis=0)
    edge = middle_edge(card)
    first = next(n for n, color in enumerate(edge) if abs(color - surface).max() <= 6)
    true(f"nothing is around it: {edge.tolist()}", first == 0 or abs(edge[first:] - surface).max() <= 6)
    try:
        page2.set_contrast(True)
        wait("the theme is on", lambda: user32.GetSysColor(5) != 0xFFFFFF, 20)
        time.sleep(3)
        begin(t, settings)
        theme = of_theme()
        card = failed_message(t)
        found = pixels(screen(tuple(card[0].area))).astype(int)
        share = strangers(found[4:-4, 4:-4], theme)
        true(f"{share:.4f} of the message has colors that are not of the theme {theme.tolist()}", share < 0.004)
        same("red points", red(found), 0)
        names = [part.name for part in card]
        true(f"the text says it: {names}", "Save failed" in names)
        number = user32.GetSysColor(5)
        window = numpy.array((number & 255, number >> 8 & 255, number >> 16 & 255))
        number = user32.GetSysColor(8)
        ink = numpy.array((number & 255, number >> 8 & 255, number >> 16 & 255))
        edge = middle_edge(card)
        line = [n for n, color in enumerate(edge) if abs(color - ink).max() < 40 and n + 1 < len(edge) and abs(edge[n + 1] - window).max() < 12]
        true(f"a line of one point in the color of the text: {edge.tolist()}", line and (line[-1] == 0 or abs(edge[line[-1] - 1] - ink).max() >= 40))
        pane = Pane(t, "General", large=False)
        move(5, 900)
        time.sleep(0.6)
        left, top, right, bottom = pane.area
        whole = pixels(screen((left + 2, top + 48, right - 2, bottom - 2))).astype(int)
        share = strangers(whole, theme)
        true(f"{share:.4f} of the settings has other colors", share < 0.004)
    finally:
        page2.set_contrast(False)
        time.sleep(3)


# Sizes

@check("the smallest window at 80%", "Windows never get smaller than 320 x 240 by scaling", fresh=True)
def _(t):
    window = shown_there.recent(t, [(file, 0) for file in shown_there.many(2)], UiScale=0.8).window
    wide, high = window.size
    true(f"it is smaller than usual: {wide} x {high}", abs(wide - 320) <= 16 and abs(high - 512) <= 16)
    win32gui.SetWindowPos(window.handle, 0, 900, 60, 60, 60, win32con.SWP_NOZORDER | win32con.SWP_NOACTIVATE)
    time.sleep(0.4)
    wide, high = t.app.window(shown_there.RECENT).size
    # 340 x 320 at 80% would be 272 x 256.
    true(f"it is {wide} x {high} at least, not under 320 x 240", 320 <= wide <= 336 and 240 <= high <= 272)


@mine("a window on a low screen", "Dialogs that would not fit the screen are scaled less")
def _(t):
    def shown(scale):
        """The window of how it works: its size, and where it is."""
        begin(t, {"UiScale": scale})
        Pane(t, "About").see("How it works", BUTTON).click()
        window = wait("the window", lambda: next((window for window in t.app.windows() if window.kind == "OddSnapSmall"), None))
        time.sleep(0.6)
        return page.size_of(page.client(window.handle)), win32gui.GetWindowRect(window.handle)

    (wide, high), _ = shown(1.0)
    (large, tall), _ = shown(1.4)
    true(f"with room it is 1.4 times as wide: {wide} and {large}", abs(large - wide * 1.4) <= 3)
    free = wintypes.RECT()
    user32.SystemParametersInfoW(0x30, 0, ctypes.byref(free), 0)
    # A bar of another program takes most of the screen.
    low = wintypes.RECT(free.left, free.top, free.right, free.top + 56 + round(high * 1.2))
    try:
        user32.SystemParametersInfoW(0x2F, 0, ctypes.byref(low), 0)
        (now, _), area = shown(1.4)
        true(f"now it is 1.2 times as wide: {wide} and {now}", abs(now - wide * 1.2) <= 8)
        true(f"it is on the free part of the screen: {area}", area[1] >= low.top - 1 and area[3] <= low.bottom + 9)
    finally:
        user32.SystemParametersInfoW(0x2F, 0, ctypes.byref(free), 0)
