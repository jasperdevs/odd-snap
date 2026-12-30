"""History: what is kept, clearing by age, repair, older versions, and the History page with its search.

Most checks write the history themselves before OddSnap starts, in the form that OddSnap has it on the disk.
"""
import datetime
import glob
import hashlib
import winreg

from PIL import ImageDraw, ImageFont

from contextlib import closing, contextmanager

import base as driver
from base import *

SETTINGS = "Settings"
EDITOR = "Edit picture"
DB = HISTORY / "history.db"
OUTSIDE = WORK / "outside"
YOINK = Path(os.environ["APPDATA"]) / "Yoink"
YOINK_PICTURES = Path.home() / "Pictures" / "Yoink History"
DAY = 86400
BLUE, RED, GREEN, YELLOW = (40, 90, 200), (210, 40, 40), (30, 160, 70), (240, 210, 30)
# The names of the tabs for a screen reader, and what a card of each begins with.
IMAGES, TEXTS, VIDEOS, COLORS, STICKERS, CODES = "Image history", "Text history", "Video and GIF history", "Color history", "Sticker history", "Code history"
READER = "winocr-v2"
TABLES = """
CREATE TABLE history_entries (file_path TEXT PRIMARY KEY, file_name TEXT NOT NULL, captured_at_ticks INTEGER NOT NULL, width INTEGER NOT NULL,
    height INTEGER NOT NULL, file_size_bytes INTEGER NOT NULL, kind INTEGER NOT NULL, upload_url TEXT NULL, upload_provider TEXT NULL, upload_error TEXT NULL);
CREATE TABLE ocr_entries (id INTEGER PRIMARY KEY AUTOINCREMENT, text TEXT NOT NULL, captured_at_ticks INTEGER NOT NULL);
CREATE TABLE color_entries (id INTEGER PRIMARY KEY AUTOINCREMENT, hex TEXT NOT NULL, captured_at_ticks INTEGER NOT NULL);
CREATE TABLE code_entries (id INTEGER PRIMARY KEY AUTOINCREMENT, text TEXT NOT NULL, format TEXT NOT NULL, captured_at_ticks INTEGER NOT NULL);
"""
RECORD = {
    "filePath": "TEXT PRIMARY KEY NOT NULL", "fileName": "TEXT NOT NULL", "ocrText": "TEXT NOT NULL", "indexedAt": "TEXT NOT NULL",
    "ocrState": "INTEGER NOT NULL", "ocrRetryCount": "INTEGER NOT NULL", "nextOcrRetryUtcTicks": "INTEGER NOT NULL",
    "fileLengthBytes": "INTEGER NOT NULL DEFAULT 0", "lastWriteTimeUtcTicks": "INTEGER NOT NULL DEFAULT 0", "ocrLanguageTag": "TEXT NOT NULL DEFAULT ''",
    "ocrEngineId": "TEXT NOT NULL DEFAULT ''", "ocrCompleted": "INTEGER NOT NULL DEFAULT 0", "lastError": "TEXT NOT NULL DEFAULT ''",
}


# Writing a history

def plain_ticks(when):
    """The time as .NET counts it: tenths of a microsecond since the year 1."""
    return 621355968000000000 + int(when * 1000) * 10_000


def ticks(when):
    """The same, marked as UTC, the way it is in history.db."""
    return (plain_ticks(when) | 1 << 63) - (1 << 64)


def when_of(value):
    """Seconds since 1970 of a time in history.db."""
    return ((value & (1 << 62) - 1) - 621355968000000000) / 10_000_000


def png(size=(640, 400), color=BLUE, text=None):
    picture = Image.new("RGB", size, color)
    if text:
        ImageDraw.Draw(picture).text((40, 60), text, fill="black", font=ImageFont.truetype("arial.ttf", 54))
    file = io.BytesIO()
    picture.save(file, "PNG")
    return file.getvalue()


def month(when=None):
    return time.strftime("%Y-%m", time.localtime(when or time.time()))


def shot(name, age=60.0, kind=0, data=None, folder=None, path=None, url=None, provider=None, error=None, size=(640, 400), color=BLUE, text=None, read=None, **reading):
    """A capture for `begin`. `age`: seconds. `path`: only a row, without a file. `read`: what the search knows of it."""
    place = path or str((folder or HISTORY / ("stickers" if kind == 2 else ".") / month()) / name)
    return SimpleNamespace(name=name, age=age, kind=kind, data=data if data is not None else png(size, color, text), path=place, has_file=path is None,
                           url=url, provider=provider, error=error, size=size, read=read, reading=reading)


def write_search(base, shots, now, left_out=(), version="4"):
    columns = {name: kind for name, kind in RECORD.items() if name not in left_out}
    base.execute(f"CREATE TABLE image_search_records ({', '.join(f'{name} {kind}' for name, kind in columns.items())})")
    base.execute("CREATE VIRTUAL TABLE image_search_fts USING fts5(filePath UNINDEXED, fileName, ocrText, tokenize = 'unicode61')")
    base.execute("CREATE TABLE image_search_meta (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL)")
    base.execute("INSERT INTO image_search_meta VALUES ('schemaVersion', ?)", (version,))
    for one in shots:
        if one.read is None:
            continue
        about = os.stat(one.path) if one.has_file else None
        row = {
            "filePath": one.path, "fileName": Path(one.name).stem, "ocrText": one.read,
            "indexedAt": time.strftime("%Y-%m-%dT%H:%M:%S.0000000Z", time.gmtime(now)), "ocrState": 1, "ocrRetryCount": 0, "nextOcrRetryUtcTicks": 0,
            "fileLengthBytes": about.st_size if about else 0, "lastWriteTimeUtcTicks": 621355968000000000 + about.st_mtime_ns // 100 if about else 0,
            "ocrLanguageTag": "auto", "ocrEngineId": READER, "ocrCompleted": 1, "lastError": "",
        } | one.reading
        row = {name: value for name, value in row.items() if name in columns}
        base.execute(f"INSERT INTO image_search_records ({', '.join(row)}) VALUES ({', '.join('?' * len(row))})", list(row.values()))
        base.execute("INSERT INTO image_search_fts VALUES (?, ?, ?)", (one.path, row["fileName"], one.read))


def is_right():
    with closing(sqlite3.connect(DB)) as base:
        return base.execute("pragma integrity_check").fetchone()


def begin(t, *shots, texts=(), colors=(), codes=(), before=None, search=None, more=None):
    """Starts OddSnap again with exactly this history. Notes are (text, age), codes (text, format, age). `before` runs
    when everything is written and OddSnap does not run yet. `more`: settings beside those of the check."""
    if not hasattr(t, "own"):
        t.own = t.app.wanted or {}
    t.app.stop()
    for folder in (DATA, HISTORY, CAPTURES, OUTSIDE, YOINK, YOINK_PICTURES):
        shutil.rmtree(folder, ignore_errors=True)
    # Windows can need a moment.
    wait("the old history is gone", lambda: not DB.exists() or DB.unlink(missing_ok=True), 5)
    HISTORY.mkdir(parents=True)
    now, folders = time.time(), set()
    for one in shots:
        if one.has_file:
            place = Path(one.path)
            if place.parent not in folders:
                place.parent.mkdir(parents=True, exist_ok=True)
                folders.add(place.parent)
            place.write_bytes(one.data)
    base = sqlite3.connect(DB)
    base.execute("PRAGMA journal_mode=WAL")
    base.executescript(TABLES)
    base.executemany("INSERT INTO history_entries VALUES (?,?,?,?,?,?,?,?,?,?)", [
        (one.path, one.name, ticks(now - one.age), *one.size, len(one.data), one.kind, one.url, one.provider, one.error) for one in shots])
    # The newest has the highest number, as when they came one after another.
    base.executemany("INSERT INTO ocr_entries(text, captured_at_ticks) VALUES (?,?)", [(text, ticks(now - age)) for text, age in reversed(texts)])
    base.executemany("INSERT INTO color_entries(hex, captured_at_ticks) VALUES (?,?)", [(text, ticks(now - age)) for text, age in reversed(colors)])
    base.executemany("INSERT INTO code_entries(text, format, captured_at_ticks) VALUES (?,?,?)", [(text, kind, ticks(now - age)) for text, kind, age in reversed(codes)])
    if search or any(one.read is not None for one in shots):
        write_search(base, shots, now, **(search or {}))
    base.commit()
    base.close()
    if before:
        before()
    # It writes the settings file itself, so nothing else may.
    t.app.start(t.own | (more or {}))
    # The log is a new one.
    t.log_start, t.began = 0, time.time()


def icon_is_out(program):
    promote_icon()
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Control Panel\NotifyIconSettings") as icons:
        for n in range(winreg.QueryInfoKey(icons)[0]):
            try:
                with winreg.OpenKey(icons, winreg.EnumKey(icons, n)) as icon:
                    if winreg.QueryValueEx(icon, "ExecutablePath")[0].lower() == str(program).lower():
                        return winreg.QueryValueEx(icon, "IsPromoted")[0] == 1
            except OSError:
                pass
    return False


@contextmanager
def installed(t, errors=False):
    """An installed copy takes the place of the usual one. Only that one takes over what older versions left: a portable
    one knows no folder but its own, and there "history" and "History" are the same."""
    # Not at the top: then the checks of that file would be missing where all files are counted.
    before = len(CHECKS)
    from part_setup import USUAL_DATA, USUAL_HISTORY, Copy, forget_entries
    del CHECKS[before:]

    def use(data, history):
        global DATA, HISTORY, DB
        DATA, HISTORY, DB = data, history, history / "history.db"
        driver.DATA, driver.HISTORY = data, history

    own, places = t.app, (DATA, HISTORY)
    copy = Copy(t, "installed", "installed")
    copy.wanted = own.wanted
    t.app = copy
    use(USUAL_DATA, USUAL_HISTORY)
    try:
        # Windows keeps the icon of a new program behind the arrow, and takes note of another wish when it comes again.
        copy.start(own.wanted)
        wait("Windows knows the icon", lambda: icon_is_out(copy.program), 15)
        copy.stop()
        yield
        bad = [line for line in copy.log().splitlines() if "unexpected:" in line or "[ERROR]" in line and not errors]
        same("what went wrong in its log", bad, [])
    except Fail as why:
        raise Fail(f"{why}; its log: {copy.log()[-1500:]}") from None
    finally:
        copy.__exit__()
        forget_entries()
        for folder in (USUAL_HISTORY, YOINK, YOINK_PICTURES):
            shutil.rmtree(folder, ignore_errors=True)
        t.app = own
        use(*places)
        # The next check starts the usual one again.
        own.wanted = None
        t.log_start = len(own.log())


def close_settings(t):
    win32gui.PostMessage(t.app.window(SETTINGS).handle, win32con.WM_CLOSE, 0, 0)
    t.app.no_window(SETTINGS)


def names_in_db(t):
    return sorted(row["file_name"] for row in t.app.history())


def readings(t):
    """What the search knows, by the name of the file."""
    try:
        return {Path(row["filePath"]).name: row for row in t.app.history("image_search_records")}
    except sqlite3.OperationalError:
        return {}


# The History page

def open_page(t, tab=None, size=(1300, 940)):
    t.app.run("history")
    window = t.app.window(SETTINGS, 15)
    w, h = monitor()
    win32gui.MoveWindow(window.handle, 60, 30, min(size[0], w - 80), min(size[1], h - 90), True)
    t.app.part("History category", window=SETTINGS, seconds=12)
    if tab:
        choose(t, "History category", tab)
    time.sleep(0.4)
    # Where it is now, not where it opened.
    return t.app.window(SETTINGS)


def choose(t, box, item):
    """Of a list that opens."""
    box = t.app.part(box, window=SETTINGS, kind="combo box")
    # Lists that are closed tell their own choice as an item too.
    before = {(part.name, part.area) for part in t.app.parts() if part.kind == "list item"}
    box.click()
    is_it = lambda part: part.kind == "list item" and part.name == item and part.is_shown and (part.name, part.area) not in before
    wait(f"{item} in the list", lambda: next((part for part in t.app.parts() if is_it(part)), None)).click()
    time.sleep(0.4)


def explorer(t, begins, seconds=25):
    """The window of Explorer whose title begins like this, with or without the name of the program behind it."""
    find = lambda: next((w for w in windows_of() if w.kind == "CabinetWClass" and w.title.startswith(begins)), None)
    try:
        return wait(f"a window of Explorer with {begins}", find, seconds)
    except Fail as why:
        t.snap("explorer")
        raise Fail(f"{why}; open are {[(w.kind, w.title) for w in windows_of() if w.title]}; messages: {t.app.messages()}") from None


def says(t, text, seconds=6):
    """One part of the page is exactly this text."""
    try:
        wait(repr(text), lambda: any(part.name == text for part in t.app.parts(SETTINGS)), seconds)
    except Fail:
        near = [part.name for part in t.app.parts(SETTINGS) if part.kind == "text" and re.search(r"captures?|colors?|codes?|stickers?|GIF", part.name)]
        raise Fail(f"the page does not say {text!r}, but {near[-6:]}") from None


def cards(t, kind="screenshot"):
    """The cards that are there, in the order of the page."""
    begins = {"text": "Text history item", "color": "Color history item"}.get(kind, f"{kind} history item, ")
    found = [part for part in t.app.parts(SETTINGS) if part.is_shown and part.name.startswith(begins)]
    return sorted(found, key=lambda part: (part.top, part.left))


def order(t, kind="screenshot"):
    return [part.name.split(", ", 1)[1] for part in cards(t, kind)]


def card(t, name, kind="screenshot", seconds=6):
    return wait(f"the card of {name}", lambda: next((part for part in cards(t, kind) if part.name.endswith(f", {name}")), None), seconds)


def no_card(t, name, seconds=6):
    wait(f"no card of {name}", lambda: not any(part.name.endswith(f", {name}") for part in t.app.parts(SETTINGS)), seconds)


def rows_of_menu(t, one):
    """Opens the menu of a card with the right button."""
    one.click("right")
    wait("the menu of the card", lambda: t.app.find("Delete", kind="menu item"))
    # That of the title bar is always there.
    return [part.name for part in t.app.parts() if part.kind == "menu item" and part.name != "System"]


def do(t, one, action):
    rows_of_menu(t, one)
    t.app.press(action, kind="menu item")


def search(t, text):
    field = t.app.part("Screenshot history search", "Text history search", "Color history search", "Code history search", window=SETTINGS)
    field.click()
    keys("ctrl+a", "delete")
    write(text)
    time.sleep(0.5)


def asks(t, title):
    wait(f"the question {title!r}", lambda: title in t.app.text())
    time.sleep(0.3)


def answer(t, button):
    t.app.part(button, kind="button").click()
    time.sleep(0.4)


def color_at(x, y):
    return screen((x, y, x + 1, y + 1)).convert("RGB").getpixel((0, 0))


def is_near(color, wanted, by=30):
    return all(abs(a - b) <= by for a, b in zip(color, wanted))


def shows(t, name, color, kind="screenshot", seconds=8):
    """The small picture on a card has this color, a little above its middle."""
    def look():
        one = card(t, name, kind)
        return is_near(color_at(one.middle[0], one.top + 22), color)
    wait(f"{name} is shown in {color}", look, seconds)


def in_bin(name):
    """Whether the Recycle Bin has a file with this name."""
    for file in glob.glob("C:/$Recycle.Bin/*/$I*"):
        try:
            if name in Path(file).read_bytes()[28:].decode("utf-16-le", "ignore"):
                return True
        except OSError:
            pass
    return False


def thumbnail(path, folder="thumbs"):
    """The files with the small picture of a capture."""
    key = hashlib.sha1(str(path).encode("utf-8")).hexdigest()
    return [file for file in (HISTORY / "cache" / folder).glob(f"{key}*") if ".new." not in file.name]


def show_picture(picture):
    """A window with this picture at 300, 300, above everything."""
    file = WORK / "shown.png"
    picture.save(file)
    code = ("import ctypes, sys, tkinter; ctypes.windll.user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4)); root = tkinter.Tk(); root.overrideredirect(True); "
            "root.attributes('-topmost', True); root.geometry('+300+300'); image = tkinter.PhotoImage(file=sys.argv[1]); "
            "tkinter.Label(root, image=image, borderwidth=0, highlightthickness=0).pack(); root.mainloop()")
    process = subprocess.Popen([sys.executable, "-c", code, str(file)])
    area = (300, 300, 300 + picture.width, 300 + picture.height)
    try:
        wait("the picture is on the screen", lambda: is_like(screen(area), picture, 3), 15)
    except Fail:
        process.kill()
        raise
    return process, area


def ean13(digits):
    left = "0001101 0011001 0010011 0111101 0100011 0110001 0101111 0111011 0110111 0001011".split()
    right = ["".join("10"[int(bit)] for bit in code) for code in left]
    sides = "LLLLLL LLGLGG LLGGLG LLGGGL LGLLGG LGGLLG LGGGLL LGLGLG LGLGGL LGGLGL".split()[int(digits[0])]
    bits = "101" + "".join(left[int(n)] if side == "L" else right[int(n)][::-1] for n, side in zip(digits[1:7], sides))
    bits += "01010" + "".join(right[int(n)] for n in digits[7:]) + "101"
    picture = Image.new("RGB", ((len(bits) + 24) * 4, 220), "white")
    for i, bit in enumerate(bits):
        if bit == "1":
            picture.paste("black", ((i + 12) * 4, 30, (i + 13) * 4, 190))
    return picture


def noon(days_ago):
    """The age of the middle of that day, and the day."""
    day = datetime.datetime.now().replace(hour=12, minute=0, second=0) - datetime.timedelta(days=days_ago)
    return time.time() - day.timestamp(), day


# What is kept

@check("own copies when nothing is saved as a file", "History's own copies are named oddsnap_date_time_ms", settings={"SaveToFile": False, "AfterCapture": 0})
def _(t):
    begin(t)
    t.app.run("fullscreen")
    row = wait("the capture is in history", t.app.history, 10)[0]
    file = Path(row["file_path"])
    true(f"its name {file.name}", re.fullmatch(r"oddsnap_\d{8}_\d{6}_\d{3}\.png", file.name))
    same("its folder", file.parent, HISTORY / month())
    true("the date in its name is today", file.name[8:16] in (time.strftime("%Y%m%d"), time.strftime("%Y%m%d", time.gmtime())))
    with Image.open(file) as picture:
        same("its size", (picture.size, (row["width"], row["height"])), (monitor(), monitor()))
    same("files in the folder for captures", t.files(), [])


@check("an own copy as a JPEG", "Own JPEG copies have quality 85", settings={"SaveToFile": False, "AfterCapture": 0, "CaptureImageFormat": 1})
def _(t):
    begin(t)
    t.app.run("fullscreen")
    row = wait("the capture is in history", t.app.history, 10)[0]
    same("the ending", Path(row["file_path"]).suffix, ".jpg")
    wanted = io.BytesIO()
    Image.new("RGB", (16, 16)).save(wanted, "JPEG", quality=85)
    with Image.open(row["file_path"]) as picture, Image.open(wanted) as other:
        same("how it is made smaller", {tuple(sorted(one)) for one in picture.quantization.values()}, {tuple(sorted(one)) for one in other.quantization.values()})


@check("a saved capture is only listed", "A saved capture is only listed, not copied a second time")
def _(t):
    begin(t)
    t.app.run("fullscreen")
    file = t.file("png")
    rows = wait("it is in history", t.app.history)
    same("what history lists", [row["file_path"].lower() for row in rows], [str(file).lower()])
    same("other pictures in the folder of history", [one for one in HISTORY.rglob("*.png") if "cache" not in one.parts], [])


@check("the newest 200 texts, colors and codes, and a code scanned twice", "Read text, colors and codes are kept too, the newest 200 of each",
       "The same code scanned again moves to the top instead of being doubled")
def _(t):
    code = "4006381333931"
    old = [(f"old {n}", 100 + n) for n in range(200)]
    codes = [(f"old {n}", "QR_CODE", 100 + n) for n in range(199)]
    # The code is known already, in the middle.
    codes.insert(50, (code, "EAN_13", 150.5))
    begin(t, texts=old, colors=[(f"{n:06X}", 100 + n) for n in range(200)], codes=codes)
    t.app.run("color")
    wait("the capture screen", t.app.overlay)
    click(333, 444)
    t.app.no_overlay()
    r, g, b = pattern((333, 444, 334, 445))[0, 0]
    newest = lambda table: sorted(t.app.history(table), key=lambda row: row["captured_at_ticks"], reverse=True)
    wait("the new color is in history", lambda: newest("color_entries")[0]["hex"].strip("#").upper() == f"{r:02X}{g:02X}{b:02X}")
    colors = newest("color_entries")
    same("colors", (len(colors), colors[-1]["hex"]), (200, f"{198:06X}"))

    shown, area = show_picture(ean13(code))
    try:
        t.app.run("scan")
        wait("the capture screen", t.app.overlay)
        time.sleep(0.4)
        drag(area[0] - 15, area[1] - 15, area[2] + 15, area[3] + 15)
        t.app.no_overlay()
        wait("the code is the newest", lambda: newest("code_entries")[0]["text"] == code, 12)
    finally:
        shown.kill()
    codes = newest("code_entries")
    same("codes, and how often this one is there", (len(codes), sum(row["text"] == code for row in codes)), (200, 1))
    true("its time is a new one", abs(when_of(codes[0]["captured_at_ticks"]) - time.time()) < 60)
    t.app.calm()

    picture = Image.new("RGB", (620, 180), "white")
    ImageDraw.Draw(picture).text((40, 50), "Purple elephant", fill="black", font=ImageFont.truetype("arial.ttf", 60))
    shown, area = show_picture(picture)
    try:
        t.app.run("text")
        wait("the capture screen", t.app.overlay)
        time.sleep(0.4)
        drag(area[0] + 5, area[1] + 5, area[2] - 5, area[3] - 5)
        wait("the text is the newest", lambda: "elephant" in newest("ocr_entries")[0]["text"].lower(), 20)
    finally:
        shown.kill()
    texts = newest("ocr_entries")
    same("texts", (len(texts), texts[-1]["text"]), (200, "old 198"))


@check("an edited capture that is saved again", "Saving an edited capture again moves it to the front and drops its old upload link")
def _(t):
    begin(t, shot("newer.png", 60), shot("older.png", 3600, url="https://localhost/old", provider="Custom"))
    open_page(t)
    same("before", order(t), ["newer.png", "older.png"])
    card(t, "older.png").click()
    window = t.app.window(EDITOR)
    time.sleep(0.5)
    x, y = window.middle
    keys("r")
    drag(x - 80, y - 50, x + 60, y + 30)
    keys("ctrl+s")
    row = wait("the link is gone", lambda: next((row for row in t.app.history() if row["file_path"].endswith("older.png") and not row["upload_url"]), None))
    same("the host", row["upload_provider"], None)
    true("it is the newest", row["captured_at_ticks"] == max(one["captured_at_ticks"] for one in t.app.history()))
    with Image.open(HISTORY / month() / "older.png") as picture:
        true("the file has the drawing", len(picture.convert("RGB").getcolors(1 << 20)) > 1)
    wait("it is the first card", lambda: order(t)[:1] == ["older.png"])
    same("cards", len(order(t)), 2)


@check("what is listed after files changed on the disk", "Files deleted outside OddSnap disappear from history", "They stay listed when their drive is just not connected",
       "File types it does not know are dropped", settings={"AutoIndexImages": False})
def _(t):
    known = ["a.png", "b.jpg", "c.jpeg", "d.bmp", "e.gif", "f.webp", "g.mp4", "h.webm", "i.mkv"]
    unknown = ["j.txt", "k.svg", "l.exe", "m"]
    away = next(letter for letter in "QRSTUVW" if not os.path.exists(f"{letter}:/"))
    begin(t, *(shot(name, 60 + n) for n, name in enumerate(known + unknown)), shot("away.png", 90, path=f"{away}:\\captures\\away.png"),
          shot("deleted before.png", 95, path=str(HISTORY / "deleted before.png")))
    open_page(t)
    wait("only those are left", lambda: names_in_db(t) == sorted([*known, "away.png"]))
    for name in unknown:
        true(f"the file {name} is still there", (HISTORY / month() / name).exists())
    began = time.time()
    (HISTORY / month() / "a.png").unlink()
    no_card(t, "a.png", 8)
    print(f"      gone from the page after {time.time() - began:.1f} s")
    wait("and from the file", lambda: "a.png" not in names_in_db(t))
    card(t, "away.png")


@check("a history file that is busy", "If the history file is busy it tries again")
def _(t):
    begin(t, shot("before.png"))
    base = sqlite3.connect(DB, isolation_level=None)
    base.execute("BEGIN IMMEDIATE")
    try:
        t.app.run("fullscreen")
        t.file("png")
        time.sleep(3)
        same("what is in it while another program writes", names_in_db(t), ["before.png"])
        true("OddSnap still answers", t.app.answers())
    finally:
        base.execute("ROLLBACK")
        base.close()
    wait("the capture is in it", lambda: len(t.app.history()) == 2, 20)


@check("quitting while the history file is busy")
def _(t):
    begin(t, shot("before.png"))
    base = sqlite3.connect(DB, isolation_level=None)
    base.execute("BEGIN IMMEDIATE")
    try:
        t.app.run("fullscreen")
        t.file("png")
        time.sleep(1)
        t.app.tray("Quit")
        time.sleep(3)
        true("it waits", t.app.is_running())
    finally:
        base.execute("ROLLBACK")
        base.close()
    t.app.wait_end()
    same("captures in history", len(t.app.history()), 2)


@check("quitting while the history file stays busy", "On exit it waits up to 10 seconds for clean-up to finish", errors=True)
def _(t):
    begin(t, shot("before.png"))
    base = sqlite3.connect(DB, isolation_level=None)
    base.execute("BEGIN IMMEDIATE")
    try:
        t.app.run("fullscreen")
        t.file("png")
        time.sleep(1)
        began = time.time()
        t.app.tray("Quit")
        time.sleep(4)
        true("it waits a while", t.app.is_running())
        # Each time it is written it waits half a minute for the file, and at the end once more, as the C# app did.
        t.app.wait_end(80)
        print(f"      it ended after {time.time() - began:.1f} s")
    finally:
        base.execute("ROLLBACK")
        base.close()


@check("a deleted capture leaves nothing", "The found text of a deleted capture is deleted too", "What was drawn on a deleted capture is deleted too", "Selected files go to the Recycle Bin",
       "Delete selected asks once", settings={"AutoIndexImages": False})
def _(t):
    name = f"to the bin {time.time_ns()}.png"
    one, other = shot(name, 60, color=RED, read="walrus secret"), shot("stays.png", 120, read="ordinary")
    drawings = [DATA / "drawings" / f"{hashlib.sha256(each.data).hexdigest().upper()}.drawing" for each in (one, other)]

    def draw():
        drawings[0].parent.mkdir(parents=True)
        for file in drawings:
            file.write_bytes(b"made up")

    begin(t, one, other, before=draw)
    open_page(t)
    t.app.press("Select screenshots", window=SETTINGS)
    card(t, name).click()
    t.app.press("Delete selected screenshots", window=SETTINGS)
    asks(t, "Delete 1 selected screenshot")
    true("it says where the file goes", "The files are moved to the Recycle Bin" in t.app.text())
    answer(t, "Delete")
    no_card(t, name)
    wait("the file is gone", lambda: not Path(one.path).exists())
    true("it is in the Recycle Bin", in_bin(name))
    wait("the row is gone", lambda: names_in_db(t) == ["stays.png"])
    wait("its text is gone", lambda: list(readings(t)) == ["stays.png"])
    same("where the search finds text", [row["filePath"] for row in t.app.history("image_search_fts")], [other.path])
    wait("its drawing is gone", lambda: not drawings[0].exists())
    true("the drawing of the other stays", drawings[1].exists())


@check("deleted texts are wiped from the file", "Deleted entries are wiped from the history file, not just hidden", "Texts, colors and codes can't be brought back")
def _(t):
    secret = "zebrafinch-password-9174"
    begin(t, texts=[("first text", 60), (secret, 120), ("last text", 180)])
    true("it is in the file before", secret.encode() in DB.read_bytes())
    open_page(t, TEXTS)
    t.app.press("Select text captures", window=SETTINGS)
    cards(t, "text")[1].click()
    t.app.press("Delete selected text captures", window=SETTINGS)
    asks(t, "Delete 1 selected text capture")
    true("it says that this is final", "This cannot be undone." in t.app.text())
    answer(t, "Delete")
    wait("the row is gone", lambda: [row["text"] for row in t.app.history("ocr_entries")] == ["last text", "first text"])
    files = [DB, DB.with_name("history.db-wal")]
    wait("the text is in no byte of the files", lambda: not any(file.exists() and secret.encode() in file.read_bytes() for file in files), 8)


# Clearing by age

AGES = {"half a day": 0.5, "2 days": 2, "8 days": 8, "31 days": 31, "89 days": 89, "91 days": 91}


def aged(**more):
    return [shot(f"{name}.png", days * DAY, **more) for name, days in AGES.items()]


@check("90 days are cleared at the start", "\"3 months\" is 90 days", "It also clears texts, colors and codes", settings={"HistoryRetention": 4})
def _(t):
    notes = [(name, days * DAY) for name, days in AGES.items()]
    # Nothing is opened here: this is what happens in the background after the start.
    begin(t, *aged(), texts=notes, colors=[(f"{n:06X}", days * DAY) for n, days in enumerate(AGES.values())], codes=[(name, "QR_CODE", age) for name, age in notes])
    wait("the oldest is gone", lambda: "91 days.png" not in names_in_db(t), 15)
    same("captures", len(t.app.history()), 5)
    wait("its file is gone", lambda: not (HISTORY / month() / "91 days.png").exists())
    true("the file of the next one stays", (HISTORY / month() / "89 days.png").exists())
    for table, column in (("ocr_entries", "text"), ("code_entries", "text"), ("color_entries", "hex")):
        rows = [row[column] for row in t.app.history(table)]
        same(f"rows of {table}", (len(rows), "91 days" in rows or "000005" in rows), (5, False))


@check("never clears nothing, and a choice clears at once", "Auto-clear: Never (default), 1 day, 7 days, 30 days, 3 months", "Changing the setting clears at once",
       "Choosing an auto-clear time clears old items at once", "Only history's own files are deleted; files saved elsewhere stay", settings={"AutoIndexImages": False})
def _(t):
    outside = [shot("outside old.png", 40 * DAY, folder=OUTSIDE), shot("outside new.png", 60, folder=OUTSIDE)]
    begin(t, *aged(), *outside)
    open_page(t)
    time.sleep(1)
    same("captures with Never", len(t.app.history()), 8)
    left = 8
    t.app.press("Settings", window=SETTINGS, kind="radio button")
    box = t.app.part("Auto-clear history", window=SETTINGS, kind="combo box")
    for choice, stays in (("3 months", 7), ("30 days", 4), ("7 days", 3), ("1 day", 2)):
        choose(t, "Auto-clear history", choice)
        wait(f"{stays} are left of {left} after choosing {choice}", lambda: len(t.app.history()) == stays, 8)
        left = stays
    same("what is left", names_in_db(t), ["half a day.png", "outside new.png"])
    same("the setting", t.app.settings()["HistoryRetention"], 1)
    wait("the own old files are gone", lambda: [file.name for file in (HISTORY / month()).glob("*.png")] == ["half a day.png"])
    true("the old file elsewhere stays", Path(outside[0].path).exists())
    box.click()
    items = [part.name for part in t.app.parts() if part.kind == "list item" and part.name in ("Never", "1 day", "7 days", "30 days", "3 months")]
    keys("esc")
    same("the choices", items, ["Never", "1 day", "7 days", "30 days", "3 months"])


@check("clearing by age with the files elsewhere", "\"Also delete the saved files\" moves those to the Recycle Bin", "On a drive without a Recycle Bin those files stay",
       settings={"HistoryRetention": 1, "HistoryRetentionRecyclesFiles": True})
def _(t):
    name = f"outside {time.time_ns()}.png"
    # A folder of the network has no bin.
    far = Path("//127.0.0.1/C$/use/outside/far")
    (WORK / "outside").mkdir(parents=True, exist_ok=True)
    true("the drive can be reached over the network", os.path.exists("//127.0.0.1/C$/use"))
    begin(t, shot(name, 3 * DAY, folder=OUTSIDE), shot("no bin here.png", 3 * DAY, folder=far), shot("young.png", 60, folder=OUTSIDE))
    wait("the old ones left history", lambda: names_in_db(t) == ["young.png"], 15)
    wait("the file is gone", lambda: not (OUTSIDE / name).exists())
    true("it is in the Recycle Bin", in_bin(name))
    time.sleep(1)
    true("the one without a bin stays", (OUTSIDE / "far" / "no bin here.png").exists())
    true("the young one stays", (OUTSIDE / "young.png").exists())


# Repair and older versions

def break_page(holds, end=False):
    """Writes over the page of history.db that has the rows with this text."""
    data = bytearray(DB.read_bytes())
    size = int.from_bytes(data[16:18], "big") or 65536
    found = [at for at in range(size, len(data), size) if data[at] == 0x0D and holds.encode() in data[at:at + size]]
    true(f"a page has {holds!r}", found)
    at = found[-1]
    data[at:at + size] = b"\xFF" * size
    DB.write_bytes(data)


@check("a history file with a broken page", "A damaged history file is rebuilt from what can still be read", "Rows are read forward, backward and one by one",
       "The damaged file is kept as history.damaged.db only if something could not be read", "The captures themselves are never touched by a repair",
       settings={"AutoIndexImages": False}, errors=True)
def _(t):
    away = next(letter for letter in "QRSTUVW" if not os.path.exists(f"{letter}:/"))
    shots = [shot(f"row {n:04}.png", 60 + n, path=f"{away}:\\captures\\row {n:04}.png", data=b"") for n in range(3000)]
    real = [shot("first.png", 10, color=RED), shot("last.png", 9000, color=GREEN)]
    begin(t, *real, *shots, colors=[("ABCDEF", 60)], before=lambda: break_page("row 1500.png"))
    open_page(t)
    rows = wait("the rows are read again", lambda: [row["file_name"] for row in t.app.history()], 20)
    true(f"most of 3002 are there: {len(rows)}", 2900 < len(rows) < 3002)
    for name in ("first.png", "last.png", "row 0000.png", "row 2999.png"):
        true(f"{name} is there", name in rows)
    same("the color", [row["hex"] for row in t.app.history("color_entries")], ["ABCDEF"])
    true("the damaged file is kept", (HISTORY / "history.damaged.db").exists())
    same("the new file is right", is_right(), ("ok",))
    for one in real:
        same(f"the file {one.name}", Path(one.path).read_bytes() == one.data, True)
    card(t, "first.png")


@check("a file that is no database at all", settings={"AutoIndexImages": False}, errors=True)
def _(t):
    one = shot("mine.png")
    begin(t, one, before=lambda: DB.write_bytes(b"this is no database " * 5000))
    open_page(t)
    says(t, "No captures yet", 15)
    same("the capture", Path(one.path).read_bytes() == one.data, True)
    true("the damaged file is kept", (HISTORY / "history.damaged.db").exists())
    t.app.run("fullscreen")
    t.file("png")
    wait("a new capture is in history", lambda: len(t.app.history()) == 1, 15)


@check("a repair that loses nothing keeps no copy, and pictures are read again", "Text in pictures is read again after a repair")
def _(t):
    begin(t, shot("words.png", text="Purple elephant", color="white", read="what it said before"), before=lambda: (HISTORY / "history.db.damaged").write_bytes(b""))
    open_page(t)
    wait("the picture is read again", lambda: "elephant" in readings(t).get("words.png", {"ocrText": ""})["ocrText"].lower(), 25)
    same("captures", names_in_db(t), ["words.png"])
    true("no damaged copy", not (HISTORY / "history.damaged.db").exists())
    true("the sign for the repair is gone", not (HISTORY / "history.db.damaged").exists())


@check("damage while OddSnap runs", "Damage found while running is repaired at the next start", settings={"AutoIndexImages": False}, errors=True)
def _(t):
    begin(t, shot("mine.png"), colors=[(f"{n:06X}", 100 + n) for n in range(200)])
    open_page(t, COLORS)
    says(t, "200 colors")
    t.app.calm()
    time.sleep(0.5)
    # The page that new colors go to. About 180 fit in one, so the older ones are in another.
    break_page("000000")
    t.app.run("color")
    wait("the capture screen", t.app.overlay)
    click(333, 444)
    t.app.no_overlay()
    wait("it remembers that the file is damaged", lambda: (HISTORY / "history.db.damaged").exists(), 10)
    t.app.stop()
    t.app.launch()
    open_page(t)
    card(t, "mine.png", seconds=15)
    true("it was repaired", not (HISTORY / "history.db.damaged").exists())
    same("the file is right", is_right(), ("ok",))
    true("colors are left", len(t.app.history("color_entries")) > 20)


@check("history that can't be read has a Retry button", "If captures can't be loaded, there is a Retry button", settings={"AutoIndexImages": False}, errors=True)
def _(t):
    aside = HISTORY / "aside.db"

    def block():
        DB.rename(aside)
        DB.mkdir()

    begin(t, shot("mine.png"), before=block)
    open_page(t)
    says(t, "Couldn't load captures", 12)
    t.app.press("Retry", window=SETTINGS)
    says(t, "Couldn't load captures")
    DB.rmdir()
    aside.rename(DB)
    t.app.press("Retry", window=SETTINGS)
    card(t, "mine.png", seconds=12)


def iso(age):
    return datetime.datetime.fromtimestamp(time.time() - age).astimezone().isoformat(timespec="microseconds")


def old_folders():
    """What the first versions left behind."""
    app, yoink = DATA / "history", YOINK / "history"
    for folder in (app, yoink, yoink / "stickers", YOINK_PICTURES, HISTORY / ".thumbs", HISTORY / "Videos" / ".thumbs"):
        folder.mkdir(parents=True, exist_ok=True)
    (app / "same.png").write_bytes(png(color=RED))
    (yoink / "same.png").write_bytes(png(color=GREEN))
    (yoink / "loose.png").write_bytes(png(color=YELLOW))
    (yoink / "stickers" / "cut.png").write_bytes(png())
    (YOINK_PICTURES / "third.png").write_bytes(png())
    (HISTORY / ".thumbs" / "small.png").write_bytes(png((20, 10)))
    (HISTORY / "Videos" / ".thumbs" / "small.jpg").write_bytes(b"small")
    listed = lambda folder, name, age, kind=0, **more: {
        "FileName": name, "FilePath": str(folder / name), "CapturedAt": iso(age), "Width": 640, "Height": 400, "FileSizeBytes": 1, "Kind": kind, **more}
    lists = {
        app / "index.json": [listed(app, "same.png", 5000, UploadUrl="https://localhost/same", UploadProvider="Imgur")] * 2,
        yoink / "index.json": [listed(yoink, "same.png", 6000), listed(yoink / "stickers", "cut.png", 6100, 2), listed(yoink, "is gone.png", 6200)],
        yoink / "ocr_index.json": [{"Text": "an old text", "CapturedAt": iso(7000)}],
        yoink / "color_index.json": [{"Hex": "FF8800", "CapturedAt": "2024-02-03T10:20:30.1234567+00:00"}] * 2,
        yoink / "code_index.json": [{"Text": "https://localhost/code", "Format": "QR_CODE", "CapturedAt": iso(7200)}],
    }
    for file, content in lists.items():
        file.write_text(json.dumps(content), encoding="utf-8")
    return list(lists)


@check("history of older versions moves in", "History of older versions is moved in from the OddSnap and Yoink app folders", "Old lists of captures, texts, colors and codes are all read",
       "Loose old pictures without a list are added too", "Files with the same name get", "Doubles are merged", "Old list files get .migrated at the end",
       "Old thumbnail folders are deleted", settings={"AutoIndexImages": False})
def _(t):
    with installed(t):
        lists = []
        begin(t, shot("already here.png"), before=lambda: lists.extend(old_folders()))
        open_page(t)
        wait("all captures are in history", lambda: names_in_db(t) == ["already here.png", "cut.png", "loose.png", "same (1).png", "same.png", "third.png"], 15)
        rows = {row["file_name"]: row for row in t.app.history()}
        for name in ("same.png", "same (1).png", "loose.png", "third.png"):
            same(f"where {name} is", (rows[name]["file_path"], (HISTORY / name).exists()), (str(HISTORY / name), True))
        same("the sticker", (Path(rows["cut.png"]["file_path"]).parent, rows["cut.png"]["kind"]), (HISTORY / "stickers", 2))
        linked = next(row for row in rows.values() if row["upload_url"])
        same("the link is still with its picture", (linked["upload_url"], linked["upload_provider"], Image.open(linked["file_path"]).getpixel((5, 5))), ("https://localhost/same", "Imgur", RED))
        true("its time stays", abs(when_of(linked["captured_at_ticks"]) - (time.time() - 5000)) < 90)
        same("texts", [row["text"] for row in t.app.history("ocr_entries")], ["an old text"])
        same("colors", [row["hex"] for row in t.app.history("color_entries")], ["FF8800"])
        same("codes", [(row["text"], row["format"]) for row in t.app.history("code_entries")], [("https://localhost/code", "QR_CODE")])
        for file in lists:
            same(f"{file.name} in {file.parent}", (file.exists(), file.with_name(f"{file.name}.migrated").exists()), (False, True))
        same("folders of old small pictures", [folder for folder in (HISTORY / ".thumbs", HISTORY / "Videos" / ".thumbs") if folder.exists()], [])
        t.app.restart()
        open_page(t)
        says(t, f"5 captures \u00b7 {sum(row['file_size_bytes'] for name, row in rows.items() if name != 'cut.png') / 1024:.1f} KB")


@check("an old file that can't be moved yet", "If moving fails, everything is put back and tried again at the next start", settings={"AutoIndexImages": False}, errors=True)
def _(t):
    with installed(t, errors=True):
        lists, held = [], []

        def hold():
            lists.extend(old_folders())
            # Python lets others read it, but nobody can move or delete it now.
            held.append(open(YOINK_PICTURES / "third.png", "rb"))

        begin(t, shot("already here.png"), before=hold)
        try:
            open_page(t)
            card(t, "already here.png", seconds=12)
            time.sleep(1)
            same("captures", names_in_db(t), ["already here.png"])
            for file in (DATA / "history" / "same.png", YOINK / "history" / "same.png", YOINK / "history" / "loose.png", *lists):
                true(f"{file} is where it was", file.exists())
            same("nothing is left half moved", [file.name for file in HISTORY.glob("*.png")], [])
        finally:
            held[0].close()
        t.app.quit()
        t.app.launch()
        open_page(t)
        wait("now everything is there", lambda: len(t.app.history()) == 6, 15)


# The page: tabs and list

@check("days, ages and the count", "Cards are grouped by day: Today, Yesterday, or the date", "Times read \"Just now\", \"5m ago\"", settings={"AutoIndexImages": False})
def _(t):
    (yesterday, _), (third, third_day), (old, old_day) = noon(1), noon(3), noon(40)
    now = datetime.datetime.now()
    since_midnight = (now - now.replace(hour=0, minute=0, second=0)).total_seconds()
    begin(t, shot("a.png", 2), shot("b.png", 5.5 * 60), shot("c.png", 3.5 * 3600), shot("yesterday.png", yesterday), shot("third.png", third), shot("old.png", old))
    # As high as it can be, so that the last day is in view too.
    open_page(t, size=(1300, 990))
    says(t, f"6 captures \u00b7 {6 * len(png()) / 1024:.1f} KB")
    parts = [part for part in t.app.parts(SETTINGS) if part.is_shown]
    date = lambda day: f"{day:%B} {day.day}, {day.year}"
    tops = {name: next((part.top for part in parts if part.name == name), None) for name in ("Today", "Yesterday", date(third_day), date(old_day))}
    print("     ", tops)
    true("a heading for every day", None not in tops.values())
    same("from the newest", sorted(tops.values()), list(tops.values()))
    for name, below in (("a.png", "Today"), ("yesterday.png", "Yesterday"), ("third.png", date(third_day)), ("old.png", date(old_day))):
        top = card(t, name).top
        true(f"{name} is below {below}", tops[below] < top and not any(tops[below] < other < top for other in tops.values()))
    text = t.app.text(SETTINGS)
    for age in ("Just now", "5m ago", "3h ago", f"{old_day:%b} {old_day.day}"):
        true(f"a card says {age}", f"History capture time: {age}" in text)
    days = int(third // DAY)
    true("days", f"History capture time: {days}d ago" in text)
    if since_midnight > 3.6 * 3600:
        true("three from today", card(t, "c.png").top < tops["Yesterday"])


@check("sizes, and the cards of recordings and stickers", "Sizes show in B, KB, MB or GB", "GIF cards have a GIF label", "Stickers are shown whole; other pictures fill the card", settings={"AutoIndexImages": False})
def _(t):
    def grow():
        for name, size in (("mega.mp4", 5 * 1024 * 1024 // 2), ("giga.mp4", 3 * 1024 ** 3 // 2)):
            with open(HISTORY / month() / name, "wb") as file:
                file.truncate(size)
        with closing(sqlite3.connect(DB, isolation_level=None)) as base:
            for name, size in (("mega.mp4", 5 * 1024 * 1024 // 2), ("giga.mp4", 3 * 1024 ** 3 // 2)):
                base.execute("update history_entries set file_size_bytes = ? where file_name = ?", (size, name))

    moving = io.BytesIO()
    Image.new("RGB", (300, 200), RED).save(moving, "GIF", save_all=True, append_images=[Image.new("RGB", (300, 200), BLUE)], duration=200)
    tall = png((120, 480), RED)
    begin(t, shot("tiny.mp4", 60, 3, b"x" * 512), shot("kilo.mp4", 70, 3, b"x" * 2048), shot("mega.mp4", 80, 3, b""), shot("giga.mp4", 90, 3, b""),
          shot("moving.gif", 100, 1, moving.getvalue(), size=(300, 200)), shot("tall.png", 60, 2, tall, size=(120, 480)), shot("tall picture.png", 60, 0, tall, size=(120, 480)), before=grow)
    open_page(t, VIDEOS)
    says(t, f"5 videos/GIFs \u00b7 1.50 GB", 10)
    text = t.app.text(SETTINGS)
    for size in ("512 B", "2.0 KB", "2.5 MB", "1.50 GB"):
        true(f"a card says {size}: {re.findall('Media capture time.*', text)}", f"Media capture time: {size} \u00b7 1m ago" in text)
    same("labels for a GIF", text.count("This history item is an animated GIF."), 1)
    shows(t, "moving.gif", RED, "GIF")
    choose(t, "History category", IMAGES)
    shows(t, "tall picture.png", RED)
    one = card(t, "tall picture.png")
    true("a picture goes to the sides of its card", is_near(color_at(one.left + 6, one.top + 40), RED))
    choose(t, "History category", STICKERS)
    says(t, f"1 sticker \u00b7 {len(tall) / 1024:.1f} KB" if len(tall) >= 1024 else f"1 sticker \u00b7 {len(tall)} B")
    one = card(t, "tall.png", "sticker")
    wait("the sticker is shown", lambda: is_near(color_at(one.middle[0], one.top + 40), RED))
    true("beside a sticker is nothing of it", not is_near(color_at(one.left + 6, one.top + 40), RED, 60) and not is_near(color_at(one.right - 6, one.top + 40), RED, 60))


@check("cards fill the row at every width", "Cards are 148 to 220 wide, and fill the row", settings={"AutoIndexImages": False})
def _(t):
    begin(t, *(shot(f"{n}.png", 1 + n / 10) for n in range(24)))
    window = open_page(t)
    scale = user32.GetDpiForWindow(window.handle) / 96
    for width in (800, 930, 1110, 1300):
        win32gui.MoveWindow(window.handle, 60, 30, int(width * scale), 900, True)
        time.sleep(0.7)
        all_cards = cards(t)
        row = [one for one in all_cards if one.top == all_cards[0].top]
        wide = {round((one.right - one.left) / scale) for one in row}
        true(f"cards are {wide} wide in a window of {width}", len(wide) == 1 and 148 <= min(wide) <= 220)
        right = t.app.part("Image search filters", window=SETTINGS).right
        true(f"{len(row)} cards end at {row[-1].right} and the page at {right}", 0 <= right - row[-1].right <= 24 * scale)


@check("uploads on a card, and their filters", "A card shows the upload link or the upload error", "Filter: All uploads, Uploaded, Not uploaded, Failed",
       "Filter by host: only hosts that were used are listed", "The host filter goes back to all when that host is gone from the list", "With a filter or search it shows \"x of y\"",
       "The filters are there for images, videos/GIFs and stickers", settings={"AutoIndexImages": False})
def _(t):
    begin(t, shot("sent.png", 60, url="https://localhost/sent", provider="Imgur"), shot("broken.png", 70, provider="Zebra", error="The host said no"),
          shot("again.png", 80, url="https://localhost/again", provider="Imgur", error="Second try failed"), shot("never.png", 90),
          shot("clip.mp4", 60, 3, b"x" * 100, url="https://localhost/clip", provider="Catbox"), shot("cut.png", 60, 2), texts=[("text", 60)])
    open_page(t)
    text = t.app.text(SETTINGS)
    for wanted in ("Upload link: https://localhost/sent", "Upload error: The host said no", "Upload error: Second try failed", "Uploaded with Imgur."):
        true(f"a card says {wanted}", wanted in text)
    kilo = len(png()) / 1024
    states = "Screenshot upload state filter"
    for item, names in (("Uploaded history items", ["sent.png"]), ("Not uploaded history items", ["never.png"]), ("Failed upload history items", ["broken.png", "again.png"]), ("All uploads", None)):
        choose(t, states, item)
        if names is None:
            says(t, f"4 captures \u00b7 {4 * kilo:.1f} KB")
        else:
            says(t, f"{len(names)} of 4 captures shown by filter \u00b7 {len(names) * kilo:.1f} KB")
            same(item, order(t), names)
    t.app.part("Screenshot upload provider filter", window=SETTINGS, kind="combo box").click()
    listed = wait("the hosts", lambda: [part.name for part in t.app.parts() if part.kind == "list item" and part.name in ("All providers", "Imgur", "Zebra", "Catbox", "Gyazo")])
    same("the hosts of screenshots", listed, ["All providers", "Imgur", "Zebra"])
    t.app.part("Zebra", kind="list item").click()
    time.sleep(0.4)
    says(t, f"1 of 4 captures shown by filter \u00b7 {kilo:.1f} KB")
    same("those of Zebra", order(t), ["broken.png"])
    (HISTORY / month() / "broken.png").unlink()
    says(t, f"3 captures \u00b7 {3 * kilo:.1f} KB", 10)
    same("then all are there", sorted(order(t)), ["again.png", "never.png", "sent.png"])
    for tab, name in ((VIDEOS, "Video/GIF"), (STICKERS, "Sticker")):
        choose(t, "History category", tab)
        true(f"filters for {tab}", t.app.find(f"{name} upload state filter", window=SETTINGS) and t.app.find(f"{name} upload provider filter", window=SETTINGS))
    choose(t, "Sticker upload state filter", "Uploaded history items")
    says(t, "0 of 1 sticker shown by filter \u00b7 0 B")
    choose(t, "Sticker upload state filter", "All uploads")
    choose(t, "History category", TEXTS)
    true("texts have none", not any("upload state filter" in part.name for part in t.app.parts(SETTINGS) if part.is_shown))
    search(t, "nothing like it")
    says(t, "0 of 1 text capture")


@check("the list stays where it is after deleting", "The list stays in place after deleting something", settings={"AutoIndexImages": False})
def _(t):
    begin(t, *(shot(f"{n:02}.png", 1 + n / 10, color=(n * 3, 90, 160)) for n in range(80)))
    window = open_page(t)
    card(t, "00.png")
    move(*window.middle)
    wheel(-6)
    time.sleep(0.6)
    inside = [one for one in cards(t) if one.top > window.area[1] + 260 and one.bottom < window.area[3] - 60]
    true("the page scrolled", order(t)[0] != "00.png" or cards(t)[0].top < window.area[1])
    first, last = inside[0], inside[-1]
    do(t, last, "Delete")
    asks(t, "Delete capture?")
    answer(t, "Delete")
    no_card(t, last.name.split(", ", 1)[1])
    now = card(t, first.name.split(", ", 1)[1])
    same("where the first card is", (now.left, now.top), (first.left, first.top))


@check("5050 captures", "Long lists of 120 or more only draw the cards in view", "At most 5000 results show", "From 120 captures the button is \"Refresh index\"", settings={"AutoIndexImages": False})
def _(t):
    data = png((64, 40))
    begin(t, *(shot(f"wave {n:04}.png", 60 + n, data=data, size=(64, 40), read="") for n in range(5050)))
    began = time.time()
    window = open_page(t)
    card(t, "wave 0000.png", seconds=20)
    print(f"      the first card is there after {time.time() - began:.1f} s")
    says(t, "Refresh index", 15)
    numbers = re.findall(r"^([\d,. ]+) captures", "\n".join(part.name for part in t.app.parts(SETTINGS)), re.M)
    same("captures on the page", [re.sub(r"\D", "", one) for one in numbers], ["5050"])
    count = len([part for part in t.app.parts(SETTINGS) if part.name.startswith("screenshot history item, ")])
    true(f"{count} cards are made", 12 <= count < 250)
    move(*window.middle)

    def at_the_end():
        user32.mouse_event(0x800, 0, 0, (-120 * 400) & 0xFFFFFFFF, 0)
        time.sleep(0.3)
        return any(part.name.endswith("wave 5049.png") for part in t.app.parts(SETTINGS))

    wait("the oldest is at the end", at_the_end, 30)
    count = len([part for part in t.app.parts(SETTINGS) if part.name.startswith("screenshot history item, ")])
    true(f"{count} cards are made at the end", 1 <= count < 250)
    search(t, "wave")
    found = lambda: [re.sub(r"\D", "", one) for one in re.findall(r"^([\d,. ]+) captures", "\n".join(part.name for part in t.app.parts(SETTINGS)), re.M)]
    wait("5000 are found", lambda: found() == ["5000"], 12)
    search(t, "wave 4711")
    wait("one is found among all", lambda: order(t) == ["wave 4711.png"], 12)
    keys("esc")
    t.app.press("Delete all 5050 screenshots", "Delete all 5,050 screenshots", window=SETTINGS)
    for step in (1, 2, 3):
        wait(f"question {step}", lambda: f"screenshots ({step}/3)" in t.app.text())
        time.sleep(0.3)
        answer(t, "Delete")
    began = time.time()
    says(t, "No captures yet", 15)
    print(f"      the page is empty after {time.time() - began:.1f} s")
    wait("history.db is empty", lambda: not t.app.history(), 30)
    wait("all files are gone", lambda: not any((HISTORY / month()).iterdir()), 90, 1)


@check("how often the page looks at the files", "The page notices files changed on disk every 2.5 seconds, or 20 seconds above 1000 captures", settings={"AutoIndexImages": False})
def _(t):
    data = png((64, 40))
    many = [shot(f"{n:04}.png", 60 + n, data=data, size=(64, 40), read="") for n in range(1010)]

    def lasts(name, longest):
        began = time.time()
        Path(HISTORY / month() / name).unlink()
        no_card(t, name, longest)
        return time.time() - began

    begin(t, *many[:20])
    open_page(t)
    card(t, "0000.png")
    lasts("0000.png", 7)
    after = lasts("0001.png", 7)
    true(f"with a few it takes {after:.1f} s", after < 5)
    begin(t, *many)
    open_page(t)
    card(t, "0000.png", seconds=15)
    # Until it has just looked.
    lasts("0000.png", 32)
    after = lasts("0001.png", 32)
    true(f"with 1009 it takes {after:.1f} s", 14 < after < 28)


# Small pictures

@check("small pictures are kept, and new ones made", "Small pictures are 336 wide and kept on disk for next time", "A changed file gets a new small picture", settings={"AutoIndexImages": False})
def _(t):
    one = shot("big.png", size=(1344, 800))
    begin(t, one)
    open_page(t)
    shows(t, "big.png", BLUE)
    file = wait("its small picture is a file", lambda: thumbnail(one.path))[0]
    with Image.open(file) as small:
        same("its size", small.size, (336, 200))
    t.app.quit()
    # To see that this one is used the next time.
    Image.new("RGB", (336, 200), YELLOW).save(file)
    t.app.launch()
    open_page(t)
    shows(t, "big.png", YELLOW)
    # A page that is open keeps what it has, as in the C# app.
    close_settings(t)
    Path(one.path).write_bytes(png((1344, 800), RED))
    open_page(t)
    shows(t, "big.png", RED, seconds=12)


def film(name, *scenes):
    """A video of these colors: (color, seconds)."""
    file = HISTORY / month() / name
    file.parent.mkdir(parents=True, exist_ok=True)
    inputs = [part for color, seconds in scenes for part in ("-f", "lavfi", "-i", f"color=c={color}:s=320x200:r=10:d={seconds}")]
    joined = "".join(f"[{n}]" for n in range(len(scenes)))
    done = subprocess.run(["ffmpeg", "-y", "-loglevel", "error", *inputs, "-filter_complex", f"{joined}concat=n={len(scenes)}:v=1", "-pix_fmt", "yuv420p", str(file)],
                          capture_output=True, text=True)
    true(f"ffmpeg made {name}: {done.stderr}", file.exists())
    with closing(sqlite3.connect(DB, isolation_level=None)) as base:
        base.execute("update history_entries set file_size_bytes = ? where file_name = ?", (file.stat().st_size, name))


@check("small pictures of videos", "A video's small picture comes from 0.4, then 1, then 2 seconds in", "If those are nearly black (92% dark), it looks for a better one in the video",
       "Small pictures of videos that are gone are deleted", settings={"AutoIndexImages": False})
def _(t):
    def make():
        film("a.mp4", ("green", 0.7), ("red", 3))
        film("b.mp4", ("black", 0.8), ("red", 0.8), ("blue", 2))
        film("c.mp4", ("black", 1.7), ("blue", 2))
        # Black just where it looks first. It then takes the most usual one of the first 24 pictures.
        film("d.mp4", ("yellow", 0.3), ("black", 0.3), ("yellow", 0.3), ("black", 0.3), ("yellow", 0.7), ("black", 0.3), ("yellow", 1))

    begin(t, *(shot(f"{name}.mp4", 60 + n, 3, b"-") for n, name in enumerate("abcd")), before=make)
    open_page(t, VIDEOS)
    for name, color in (("a", (0, 128, 0)), ("b", (255, 0, 0)), ("c", (0, 0, 255)), ("d", (255, 255, 0))):
        file = wait(f"the small picture of {name}.mp4", lambda: thumbnail(HISTORY / month() / f"{name}.mp4", "video-thumbs"), 40)[0]
        with Image.open(file) as small:
            true(f"{name}.mp4 is {small.convert('RGB').getpixel((9, 9))}", is_near(small.convert("RGB").getpixel((9, 9)), color, 40))
    shows(t, "b.mp4", (255, 0, 0), "video")
    (HISTORY / month() / "a.mp4").unlink()
    no_card(t, "a.mp4", 8)
    wait("its small picture is gone", lambda: not thumbnail(HISTORY / month() / "a.mp4", "video-thumbs"))
    true("the others stay", thumbnail(HISTORY / month() / "b.mp4", "video-thumbs"))


@check("a video that could not be read gets another try", "A video that failed is not tried again until its file changes", settings={"AutoIndexImages": False})
def _(t):
    begin(t, shot("late.mp4", 60, 3, b"no video " * 300))
    open_page(t, VIDEOS)
    card(t, "late.mp4", "video")
    time.sleep(4)
    place = HISTORY / month() / "late.mp4"
    same("small pictures of a broken video", thumbnail(place, "video-thumbs"), [])
    close_settings(t)
    film("late.mp4", ("red", 4))
    open_page(t, VIDEOS)
    wait("a small picture once the video is whole", lambda: thumbnail(place, "video-thumbs"), 20)
    shows(t, "late.mp4", (255, 0, 0), "video")


# Opening, menus and keys

@check("a click, Enter and Space open a capture", "A click opens a capture for editing", "Enter and Space do the same", "Ctrl+C copies the item", "Screenshots are copied as a picture",
       settings={"AutoIndexImages": False})
def _(t):
    begin(t, shot("one.png", 60, color=RED), shot("two.png", 70, color=GREEN))
    open_page(t)
    card(t, "one.png").click()
    window = t.app.window(EDITOR)
    time.sleep(0.5)
    true("the editor has the picture", is_near(color_at(*window.middle), RED))
    keys("esc")
    if t.app.windows(EDITOR):
        win32gui.PostMessage(window.handle, win32con.WM_CLOSE, 0, 0)
    t.app.no_window(EDITOR)
    for key, name, color in (("enter", "one.png", RED), ("space", "two.png", GREEN)):
        # The first card gets the keyboard from the field above it.
        search(t, "")
        for _ in range(12):
            if any(part.has("keyboard") for part in cards(t)):
                break
            keys("tab")
        if name == "two.png":
            keys("right")
        true(f"{name} has the keyboard", card(t, name).has("keyboard"))
        copy()
        keys("ctrl+c")
        picture = wait("a copied picture", copied_picture)
        same("the copy", (picture.size, picture.convert("RGB").getpixel((9, 9))), ((640, 400), color))
        same("what it says", t.app.message("Copied"), "640 x 400 screenshot copied")
        keys(key)
        window = t.app.window(EDITOR)
        time.sleep(0.5)
        true(f"the editor has {name}", is_near(color_at(*window.middle), color))
        win32gui.PostMessage(window.handle, win32con.WM_CLOSE, 0, 0)
        t.app.no_window(EDITOR)
        t.app.window(SETTINGS)
        user32.SetForegroundWindow(t.app.window(SETTINGS).handle)


@check("a double click opens one editor", settings={"AutoIndexImages": False})
def _(t):
    begin(t, shot("one.png"))
    open_page(t)
    card(t, "one.png").click(times=2)
    t.app.window(EDITOR)
    time.sleep(1)
    same("editors", len(t.app.windows(EDITOR)), 1)


@check("the menu of every kind", "Right-click opens the same menu at the mouse", "Menu: Open in AI, for screenshots", "Menu: Edit, for screenshots, stickers, videos and GIFs", "\"Open in\" lists ChatGPT, Claude, Gemini and Google Lens",
       settings={"AutoIndexImages": False})
def _(t):
    begin(t, shot("a.png", 60), shot("b.gif", 60, 1), shot("c.mp4", 70, 3, b"x" * 99), shot("d.png", 60, 2))
    open_page(t)
    picture = ["Copy image", "Upload now", "Open in", "Edit", "Pin on top", "Print", "Make smaller", "Open in default app", "Show in folder", "Delete"]
    one = card(t, "a.png")
    same("a screenshot", rows_of_menu(t, one), picture)
    first = next(part for part in t.app.parts() if part.kind == "menu item")
    x, y = one.middle
    true(f"the menu at {first.area} is where the mouse is, {x, y}", abs(first.left - x) < 40 and first.top - 40 < y < first.top + 440)
    t.app.press("Open in", kind="menu item")
    inside = wait("the sites", lambda: [part.name for part in t.app.parts() if part.kind == "menu item" and part.name in ("ChatGPT", "Claude", "Gemini", "Google Lens")])
    same("the sites", inside, ["ChatGPT", "Claude", "Gemini", "Google Lens"])
    keys("esc", "esc")
    hover = card(t, "a.png")
    move(*hover.middle)
    time.sleep(0.4)
    dots = next(part for part in t.app.parts(SETTINGS) if part.name == "Open history item actions" and hover.left <= part.left and part.right <= hover.right + 6)
    true("the ... is at the right side", dots.right > one.right - 48)
    dots.click()
    wait("its menu", lambda: t.app.find("Delete", kind="menu item"))
    same("the same with the ...", [part.name for part in t.app.parts() if part.kind == "menu item" and part.name != "System"], picture)
    keys("esc")
    moving = ["Upload now", "Edit", "Make smaller", "Open in default app", "Show in folder", "Delete"]
    choose(t, "History category", VIDEOS)
    same("a GIF", rows_of_menu(t, card(t, "b.gif", "GIF")), ["Copy GIF", *moving])
    keys("esc")
    same("a video", rows_of_menu(t, card(t, "c.mp4", "video")), ["Copy video", *moving])
    keys("esc")
    choose(t, "History category", STICKERS)
    same("a sticker", rows_of_menu(t, card(t, "d.png", "sticker")), ["Copy image", "Upload now", "Edit", "Open in default app", "Show in folder", "Delete"])
    keys("esc")


@check("copying from the menu", "Menu: copy image, video or GIF", "Videos and GIFs are copied as a file", "Menu: with an upload it is \"Copy link\", and it copies the link",
       "Menu: after a failed new upload it is \"Copy previous link\"", settings={"AutoIndexImages": False})
def _(t):
    gif, video = shot("b.gif", 60, 1), shot("c.mp4", 70, 3, b"x" * 99)
    begin(t, shot("a.png", 60, color=GREEN), shot("sent.png", 70, url="https://localhost/one", provider="Custom"),
          shot("again.png", 80, url="https://localhost/two", provider="Custom", error="No"), gif, video)
    open_page(t)
    do(t, card(t, "a.png"), "Copy image")
    same("the picture", wait("a copied picture", copied_picture).convert("RGB").getpixel((9, 9)), GREEN)
    do(t, card(t, "sent.png"), "Copy link")
    wait("the link", lambda: copied_text() == "https://localhost/one")
    same("what it says", t.app.message("Upload link copied"), "https://localhost/one")
    do(t, card(t, "again.png"), "Copy previous link")
    wait("the link of before", lambda: copied_text() == "https://localhost/two")
    choose(t, "History category", VIDEOS)
    do(t, card(t, "b.gif", "GIF"), "Copy GIF")
    wait("the file of the GIF", lambda: [one.lower() for one in copied_files()] == [gif.path.lower()])
    do(t, card(t, "c.mp4", "video"), "Copy video")
    wait("the file of the video", lambda: [one.lower() for one in copied_files()] == [video.path.lower()])


def question_which_app(t):
    """The parts of the window in which Windows asks for a program. It is in front, or in the middle of the screen."""
    w, h = monitor()
    for handle in {front(), win32gui.GetAncestor(win32gui.WindowFromPoint((w // 2, h // 2)), win32con.GA_ROOT)}:
        process = win32process.GetWindowThreadProcessId(handle)[1] if handle else 0
        if process in (0, os.getpid(), t.app.process.pid):
            continue
        try:
            parts = driver.App.parts(SimpleNamespace(names=t.app.names, process=SimpleNamespace(pid=process)))
        except subprocess.TimeoutExpired:
            continue
        if {"Just once", "Always"} <= {part.name for part in parts}:
            return parts
    return None


@check("pin, make smaller, show in folder and the default app", "Menu: Pin on top, for screenshots", "Menu: Make smaller, for screenshots, videos and GIFs", "Menu: Open in default app", "Menu: Show in folder",
       settings={"AutoIndexImages": False})
def _(t):
    opened, kinds = WORK / "opened.txt", r"Software\Classes"
    opened.unlink(missing_ok=True)
    helper = WORK / "opens.py"
    helper.write_text(f"import sys; open({str(opened)!r}, 'w', encoding='utf-8').write(sys.argv[1])", encoding="utf-8")
    winreg.SetValue(winreg.HKEY_CURRENT_USER, rf"{kinds}\.mkv", winreg.REG_SZ, "UseTest")
    winreg.SetValue(winreg.HKEY_CURRENT_USER, rf"{kinds}\UseTest\shell\open\command", winreg.REG_SZ, f'"{sys.executable}" "{helper}" "%1"')
    ctypes.windll.shell32.SHChangeNotify(0x08000000, 0, None, None)
    video = shot("a video.mkv", 60, 3, b"x" * 99)
    begin(t, shot("a.png", 60, color=GREEN, size=(300, 200)), video)
    open_page(t, size=(820, 700))
    before = {window.handle for window in t.app.windows()}
    do(t, card(t, "a.png"), "Pin on top")
    pin = wait("the pin", lambda: next((w for w in t.app.windows() if w.handle not in before and w.size[0] >= 300 and w.size[1] >= 200 and is_near(color_at(*w.middle), GREEN)), None))
    true("it is above other windows", win32gui.GetWindowLong(pin.handle, win32con.GWL_EXSTYLE) & win32con.WS_EX_TOPMOST)
    win32gui.PostMessage(pin.handle, win32con.WM_CLOSE, 0, 0)
    do(t, card(t, "a.png"), "Make smaller")
    small = t.app.window("Make smaller")
    win32gui.PostMessage(small.handle, win32con.WM_CLOSE, 0, 0)
    do(t, card(t, "a.png"), "Show in folder")
    folder = explorer(t, month())
    win32gui.PostMessage(folder.handle, win32con.WM_CLOSE, 0, 0)
    time.sleep(0.5)
    user32.SetForegroundWindow(t.app.window(SETTINGS).handle)
    choose(t, "History category", VIDEOS)
    do(t, card(t, "a video.mkv", "video"), "Open in default app")
    got = lambda: opened.exists() and opened.read_text(encoding="utf-8").lower() == video.path.lower()
    # Windows can ask first which program it is, because this one is new.
    if wait("the other program got the file, or Windows asks", lambda: got() or question_which_app(t), 15) is not True:
        time.sleep(0.5)
        question = question_which_app(t)
        next(part for part in question if part.is_shown and part.name.startswith("Python")).click()
        time.sleep(0.4)
        next(part for part in question if part.is_shown and part.name == "Just once").click()
    wait("the other program got the file", got, 15)


@check("only links to pages are opened", "Only http and https links are opened", settings={"AutoIndexImages": False}, errors=True)
def _(t):
    made = WORK / "must not open.txt"
    made.write_text("no", encoding="utf-8")
    begin(t, shot("odd link.png", url=made.as_uri(), provider="Custom"))
    open_page(t)
    before = {window.handle for window in windows_of()}
    do(t, card(t, "odd link.png"), "Open URL")
    true("it says so", "could not open the upload URL" in t.app.message("Open failed"))
    time.sleep(1)
    same("new windows of others", [w.title for w in windows_of() if w.handle not in before and "must not open" in w.title], [])


@check("every action on a file that is gone", "Every action on a missing file says the file is gone", settings={"AutoIndexImages": False})
def _(t):
    # On a drive that is not there they stay on the page.
    away = next(letter for letter in "QRSTUVW" if not os.path.exists(f"{letter}:/"))
    actions = ["Copy image", "Edit", "Pin on top", "Print", "Make smaller", "Open in default app", "Show in folder"]
    begin(t, *(shot(f"gone {n}.png", 60 + n, path=f"{away}:\\x\\gone {n}.png") for n in range(len(actions) + 2)))
    open_page(t)
    windows = len(t.app.windows(SETTINGS))
    for n, action in enumerate(actions):
        names = rows_of_menu(t, card(t, f"gone {n}.png"))
        true("nothing to upload", not any("pload" in name for name in names))
        t.app.press(action, kind="menu item")
        wait(f"the message after {action}", lambda: any(title == "File missing" and f"gone {n}.png" in body for title, body in t.app.messages()))
    n = len(actions)
    card(t, f"gone {n}.png").click()
    wait("the message after a click", lambda: any(title == "File missing" and f"gone {n}.png" in body for title, body in t.app.messages()))
    same("no other window", (len(t.app.windows(EDITOR)), len(t.app.windows(SETTINGS))), (0, windows))
    same("they are all still listed", len(t.app.history()), len(actions) + 2)


@check("the keyboard while a question comes and goes", settings={"AutoIndexImages": False})
def _(t):
    # Nothing on the page can have the keyboard then, and OddSnap once gave it back without an end until it was gone.
    # Some of these keys say yes, so there are more than enough.
    begin(t, *(shot(f"{n}.png", 60 + n) for n in range(30)))
    open_page(t)
    window = t.app.window(SETTINGS)
    for n, (pause, pressed) in enumerate([(p, k) for p in (0, 0.05, 0.15) for k in (
            ("enter", "tab"), ("esc", "tab", "tab"), ("tab", "tab", "tab", "tab"), ("esc", "shift+tab", "shift+tab"), ("enter", "down", "enter"), ("tab", "enter", "tab", "space"))]):
        # The keys can have gone to another page.
        if not wait_or_not(lambda: cards(t), 2):
            open_page(t)
        do(t, wait("a card", lambda: cards(t))[0], "Delete")
        if n % 2:
            asks(t, "Delete capture?")
        for key in pressed:
            keys(key)
            time.sleep(pause)
        # Also when another program had the keyboard in between, with the question still there.
        if n % 3 == 0 and window.handle:
            t.page.to_front()
            time.sleep(0.1)
            user32.SetForegroundWindow(window.handle)
            click((window.area[0] + window.area[2]) // 2, window.area[1] + 12)
            keys("down", "enter", "tab")
        time.sleep(0.5)
        true(f"it is still there after {pressed}: {'' if t.app.is_running() else t.app.how_it_ended()}", t.app.is_running())
        for _ in range(3):
            if any(part.name == "Cancel" and part.kind == "button" and part.is_shown for part in t.app.parts(SETTINGS)):
                keys("esc")
                time.sleep(0.6)
        keys("esc")
        time.sleep(0.3)
    # Which ones are left depends on what the keys said yes to.
    open_page(t)
    true("the page is still right", cards(t))


@check("deleting one from the menu and with the key", "Menu: Delete, which asks \"Delete capture?\"", "Delete deletes it after asking, or the selected ones in select mode", settings={"AutoIndexImages": False})
def _(t):
    begin(t, *(shot(f"{n}.png", 60 + n) for n in range(6)))
    open_page(t)
    do(t, card(t, "0.png"), "Delete")
    asks(t, "Delete capture?")
    keys("esc")
    time.sleep(0.6)
    do(t, card(t, "0.png"), "Delete")
    asks(t, "Delete capture?")
    answer(t, "Cancel")
    do(t, card(t, "0.png"), "Delete")
    asks(t, "Delete capture?")
    keys("enter")
    time.sleep(0.8)
    same("after Esc, Cancel and Enter", len(t.app.history()), 6)
    do(t, card(t, "0.png"), "Delete")
    asks(t, "Delete capture?")
    true("it says which one", "0.png" in t.app.text())
    answer(t, "Delete")
    no_card(t, "0.png")
    search(t, "")
    for _ in range(12):
        if any(part.has("keyboard") for part in cards(t)):
            break
        keys("tab")
    same("the one with the keyboard", [part.name for part in cards(t) if part.has("keyboard")], ["screenshot history item, 1.png"])
    keys("delete")
    asks(t, "Delete capture?")
    answer(t, "Delete")
    no_card(t, "1.png")
    t.app.press("Select screenshots", window=SETTINGS)
    card(t, "4.png").click()
    card(t, "3.png").click()
    keys("delete")
    asks(t, "Delete 2 selected screenshots")
    answer(t, "Delete")
    wait("what is left", lambda: names_in_db(t) == ["2.png", "5.png"])
    wait("their files are gone", lambda: sorted(file.name for file in (HISTORY / month()).glob("*.png")) == ["2.png", "5.png"])


@check("a file that another program holds", settings={"AutoIndexImages": False})
def _(t):
    begin(t, shot("held.png", 60), shot("free.png", 70))
    open_page(t)
    with open(HISTORY / month() / "held.png", "rb"):
        for name in ("held.png", "free.png"):
            do(t, card(t, name), "Delete")
            asks(t, "Delete capture?")
            answer(t, "Delete")
            no_card(t, name)
        wait("the other file is gone", lambda: not (HISTORY / month() / "free.png").exists())
        wait("history is empty", lambda: not t.app.history())
        true("OddSnap still answers", t.app.answers())


@check("deleting a capture that is open and pinned", settings={"AutoIndexImages": False})
def _(t):
    begin(t, shot("open.png", 60, color=RED), shot("other.png", 70))
    open_page(t, size=(820, 700))
    card(t, "open.png").click()
    window = t.app.window(EDITOR)
    time.sleep(0.5)
    user32.SetForegroundWindow(t.app.window(SETTINGS).handle)
    time.sleep(0.4)
    do(t, card(t, "open.png"), "Delete")
    asks(t, "Delete capture?")
    answer(t, "Delete")
    no_card(t, "open.png")
    wait("the file is gone", lambda: not (HISTORY / month() / "open.png").exists())
    same("history", names_in_db(t), ["other.png"])
    if t.app.windows(EDITOR):
        user32.SetForegroundWindow(window.handle)
        time.sleep(0.4)
        true("the editor still has the picture", is_near(color_at(*window.middle), RED))
        keys("ctrl+c")
        picture = wait("it can still be copied", copied_picture)
        same("the copy", picture.convert("RGB").getpixel((9, 9)), RED)


@check("very long names", settings={"AutoIndexImages": False})
def _(t):
    long = "x" * (240 - len(str(HISTORY / month()))) + ".png"
    wide = "\u6f22\u5b57 \u0639\u0631\u0628\u064a \U0001F600 & 'b'.png"
    begin(t, shot(long, 60), shot(wide, 70))
    window = open_page(t)
    for name in (long, wide):
        one = card(t, name)
        true(f"the card of {name[:9]} is {one.right - one.left} wide", one.right - one.left < 460 and one.right < window.area[2])
    card(t, wide).click()
    t.app.window(EDITOR)
    win32gui.PostMessage(t.app.window(EDITOR).handle, win32con.WM_CLOSE, 0, 0)
    t.app.no_window(EDITOR)
    do(t, card(t, long), "Delete")
    asks(t, "Delete capture?")
    button = t.app.part("Delete", kind="button")
    true("the button is inside the window", window.area[0] < button.left and button.bottom < window.area[3])
    answer(t, "Delete")
    no_card(t, long)
    wait("the file is gone", lambda: not (HISTORY / month() / long).exists())


@check("a card is dragged into another program", "Cards can be dragged into other apps", settings={"AutoIndexImages": False})
def _(t):
    target = WORK / "dropped here"
    shutil.rmtree(target, ignore_errors=True)
    target.mkdir()
    one = shot("dragged.png")
    begin(t, one)
    subprocess.Popen(["explorer.exe", str(target)])
    folder = explorer(t, "dropped here")
    try:
        window = open_page(t, size=(760, 640))
        w, h = monitor()
        win32gui.MoveWindow(folder.handle, window.area[2] - 40 if w < 1500 else 900, 60, w - 940 if w >= 1500 else w - window.area[2] + 40, h - 160, True)
        time.sleep(1)
        area = win32gui.GetWindowRect(folder.handle)
        drag(*card(t, "dragged.png").middle, (area[0] + area[2] * 2) // 3, (area[1] + area[3] * 2) // 3, steps=30, release=False)
        time.sleep(0.6)
        mouse_up()
        wait("the file is in the folder", lambda: (target / "dragged.png").exists() and (target / "dragged.png").read_bytes() == one.data, 10)
        true("history still has it", Path(one.path).exists())
        same("editors", t.app.windows(EDITOR), [])
    finally:
        win32gui.PostMessage(folder.handle, win32con.WM_CLOSE, 0, 0)


@check("a card that Explorer asks about", settings={"AutoIndexImages": False})
def _(t):
    one = shot("dragged.png")
    begin(t, one)
    t.page.to_front()
    window = open_page(t, size=(1000, 640))
    with explorer_asks(t, "dragged.png", lambda: drag(*card(t, "dragged.png").middle, 1500, 760, steps=30), own=(window.handle,)) as answer:
        # The page it came from closes while it is still being given.
        close_settings(t)
        settings_open(t, 3, at_once=2)
        answer(one.data)
        settings_open(t, 2)
        open_page(t)
        card(t, "dragged.png")


# Select and delete

@check("selecting", "Select turns on ticking of cards; it becomes Done", "Leaving select mode forgets the selection", "What a search or filter hides is no longer selected", "\"Delete selected (3)\" takes the place of \"Clear all\"",
       settings={"AutoIndexImages": False})
def _(t):
    begin(t, *(shot(name, 60 + n, read="") for n, name in enumerate(("apple.png", "banana.png", "cherry.png", "damson.png"))))
    open_page(t)
    clear = true("Clear all", t.app.find("Delete all 4 screenshots", window=SETTINGS))
    chosen = lambda: t.app.part("Delete selected screenshots", window=SETTINGS)

    def count(n):
        """A screen reader is not told the number on the button, so the question has to say it."""
        chosen().click()
        asks(t, f"Delete {n} selected screenshot" + "s" * (n > 1))
        answer(t, "Cancel")
        wait("the question is gone", lambda: not t.app.find("Cancel", kind="button"))
        same("files in history", len(t.app.history()), 4)

    t.app.press("Select screenshots", window=SETTINGS)
    t.app.part("Finish selecting screenshots", window=SETTINGS)
    t.snap("selecting-says-done")
    true("Clear all is gone", not t.app.find("Delete all 4 screenshots", window=SETTINGS))
    true("nothing to delete yet", chosen().has("disabled"))
    true(f"it is where Clear all was: {chosen()}, {clear}", chosen().top == clear.top and abs(chosen().right - clear.right) <= 2)
    for name in ("apple.png", "banana.png", "cherry.png"):
        card(t, name).click()
    same("no editor opened", t.app.windows(EDITOR), [])
    t.snap("selecting-says-delete-selected-3")
    count(3)
    card(t, "banana.png").click()
    count(2)
    search(t, "cherry")
    wait("one card", lambda: order(t) == ["cherry.png"])
    count(1)
    # Not with Esc: the keyboard is not in the field after the question.
    search(t, "")
    wait("all cards", lambda: len(order(t)) == 4)
    # What was hidden is not selected again.
    count(1)
    t.app.press("Finish selecting screenshots", window=SETTINGS)
    t.app.press("Select screenshots", window=SETTINGS)
    true("nothing is selected any more", chosen().has("disabled"))
    same("everything is still there", len(t.app.history()), 4)


@check("clear all asks three times", "Clear all asks three times", "It says what happens to files saved in other folders", "Clear all only clears the kind that is open", settings={"AutoIndexImages": False})
def _(t):
    outside = shot("outside.png", 80, folder=OUTSIDE)
    begin(t, shot("a.png", 60), shot("b.png", 70), outside, shot("c.mp4", 60, 3, b"x"), shot("d.png", 60, 2), texts=[("text", 60)], colors=[("FF0000", 60)], codes=[("code", "QR_CODE", 60)])
    open_page(t)
    for stop_at in (1, 2, 3, None):
        t.app.press("Delete all 3 screenshots", window=SETTINGS)
        for step in (1, 2, 3):
            asks(t, f"Delete 3 screenshots ({step}/3)")
            if step == 3:
                true("it says what happens to the other file", "Files you saved in other folders stay." in t.app.text())
            if step == stop_at:
                keys("esc") if step == 2 else answer(t, "Cancel")
                time.sleep(0.6)
                same(f"after stopping at {step}", len(t.app.history()), 5)
                break
            answer(t, "Delete")
    says(t, "No captures yet")
    wait("only the other kinds are left", lambda: names_in_db(t) == ["c.mp4", "d.png"])
    same("texts, colors and codes", [len(t.app.history(table)) for table in ("ocr_entries", "color_entries", "code_entries")], [1, 1, 1])
    wait("the own files are gone", lambda: sorted(file.name for file in (HISTORY / month()).iterdir()) == ["c.mp4"])
    true("the file elsewhere stays", Path(outside.path).exists())


@check("clear all with the files elsewhere", settings={"AutoIndexImages": False, "HistoryRetentionRecyclesFiles": True})
def _(t):
    name = f"cleared {time.time_ns()}.png"
    begin(t, shot(name, 80, folder=OUTSIDE))
    open_page(t)
    t.app.press("Delete all 1 screenshot", window=SETTINGS)
    for step in (1, 2, 3):
        asks(t, f"Delete 1 screenshot ({step}/3)")
        if step == 3:
            true("it says that they go to the bin", "are moved to the Recycle Bin" in t.app.text())
        answer(t, "Delete")
    wait("the file is gone", lambda: not (OUTSIDE / name).exists())
    true("it is in the Recycle Bin", in_bin(name))


@check("a delete that can't be written", "A failed delete shows a message", settings={"AutoIndexImages": False}, errors=True)
def _(t):
    begin(t, colors=[("FF0000", 60), ("00FF00", 70)])
    open_page(t, COLORS)
    says(t, "2 colors")
    time.sleep(1)
    os.chmod(DB, 0o444)
    try:
        t.app.press("Select colors", window=SETTINGS)
        cards(t, "color")[0].click()
        t.app.press("Delete selected colors", window=SETTINGS)
        asks(t, "Delete 1 selected color")
        answer(t, "Delete")
        true("it says so", "could not finish deleting" in t.app.message("Delete failed", 45))
    finally:
        os.chmod(DB, 0o666)


# Texts, colors and codes

@check("texts are copied, opened and searched", "A click on a text copies all of it", "Long texts (over 220 characters or 3 line breaks) are cut", "Copy all copies the whole text", "Search finds the exact words as typed, in any case")
def _(t):
    long = "Hello World " + "word " * 700 + "the end"
    begin(t, texts=[("a" * 220, 60), ("b" * 221, 70), ("1\n2\n3\n4", 80), ("1\n2\n3\n4\n5", 90), (long, 100)])
    open_page(t, TEXTS)
    says(t, "5 text captures")
    parts = [part for part in t.app.parts(SETTINGS) if part.is_shown]
    tops = [one.top for one in cards(t, "text")]
    of = lambda part: max(i for i, top in enumerate(tops) if top <= part.top)
    same("which can be opened", sorted(of(part) for part in parts if part.name == "Show more text"), [1, 3, 4])
    cards(t, "text")[4].click()
    wait("all of it is copied", lambda: copied_text() and copied_text().replace("\r\n", "\n") == long)
    same("what it says", t.app.message("Copied"), "Text copied")
    copy()
    button = next(part for part in t.app.parts(SETTINGS) if part.name == "Copy text history item" and of(part) == 1)
    button.click()
    wait("the second text", lambda: copied_text() == "b" * 221)
    high = lambda n: cards(t, "text")[n].bottom - cards(t, "text")[n].top
    before = high(3)
    next(part for part in t.app.parts(SETTINGS) if part.name == "Show more text" and of(part) == 3).click()
    wait("it is higher", lambda: high(3) > before)
    t.app.press("Show less text", window=SETTINGS)
    wait("it is as before", lambda: high(3) == before)
    search(t, "hello wOR")
    says(t, "1 of 5 text captures")
    search(t, "world hello")
    says(t, "0 of 5 text captures")
    says(t, "No text captures match your search")
    keys("esc")
    says(t, "5 text captures")


@check("the tip of a long text", "The tooltip shows up to 1800 characters")
def _(t):
    text = " ".join(f"w{n}" for n in range(900))
    begin(t, texts=[(text, 60)])
    open_page(t, TEXTS)
    one = cards(t, "text")[0]
    move(one.left + 60, one.top + 24)
    time.sleep(0.3)
    move(one.left + 64, one.top + 26)
    tip = lambda: next((part.name for part in t.app.parts() if part.name.startswith("w0 w1 w2") and len(part.name) > 1300), None)
    says_all = wait("a tip with the text", tip, 5)
    true(f"it has {len(says_all)} letters", 1750 <= len(says_all) <= 1900)


@check("colors are copied and found by what they are", "A click copies the hex code", "A broken color shows as \"Invalid color\"", "Search finds hex and RGB numbers", "Search finds names like red, teal, brown, gold or gray",
       "Search finds words like dark, light, warm, cool, muted and vibrant")
def _(t):
    begin(t, colors=[("FF0000", 60), ("008080", 70), ("5A3A20", 80), ("FFD700", 90), ("808080", 100), ("102040", 110), ("nonsense", 120)])
    open_page(t, COLORS)
    says(t, "7 colors")
    text = t.app.text(SETTINGS)
    same("broken ones", text.count("Invalid color"), 1)
    same("the numbers of one", text.count("RGB(255, 215, 0)"), 1)
    cards(t, "color")[1].click()
    wait("the second is copied", lambda: (copied_text() or "").strip("#") == "008080")
    true("it says which one", "008080" in t.app.message("Copied"))
    for word, count in {"red": 1, "teal": 1, "brown": 1, "gold": 1, "gray": 1, "dark": 1, "light": 2, "warm": 3, "cool": 2, "muted": 1, "vibrant": 4, "#ffd7": 1, "255, 215": 1, "red cool": 0}.items():
        search(t, word)
        says(t, f"{count} of 7 colors")
    says(t, "No colors match your search")
    keys("esc")
    says(t, "7 colors")


@check("codes are copied and found", "Codes over 2048 characters have no picture", "A click copies the text", "Text that starts with www. counts as a link", "Search finds text, kind of code, web address, and words like")
def _(t):
    begin(t, codes=[("www.example.test/page", "QR_CODE", 60), ("4006381333931", "EAN_13", 70), ("x" * 2048, "QR_CODE", 80), ("y" * 2049, "QR_CODE", 90), ("just words", "AZTEC", 100)])
    open_page(t, CODES)
    says(t, "5 codes")
    all_codes = lambda: sorted((part for part in t.app.parts(SETTINGS) if part.is_shown and part.kind == "button" and re.fullmatch(r"(QR Code|EAN-13|Aztec) history item", part.name)), key=lambda part: part.top)
    same("links", len([part for part in t.app.parts(SETTINGS) if part.name == "Open code URL"]), 1)
    rows = all_codes()
    same("cards", [part.name.removesuffix(" history item") for part in rows], ["QR Code", "EAN-13", "QR Code", "QR Code", "Aztec"])

    # That of an Aztec code is small. Where there is none, nothing is dark.
    def has_picture(part):
        small = pixels(screen((part.left + 12, part.top + 10, part.left + 66, part.bottom - 10))).max(axis=-1)
        return bool((small < 120).mean() > 0.003 and (small > 200).mean() > 0.1)

    same("which have a picture", [has_picture(part) for part in rows], [True, True, True, False, True])
    rows[1].click()
    wait("it is copied", lambda: copied_text() == "4006381333931")
    for word, count in {"example.test": 1, "link": 1, "qr": 3, "1d": 1, "ean": 1, "words": 1, "qr words": 0}.items():
        search(t, word)
        says(t, f"{count} of 5 codes")


# Search

@check("the search field for images can be hidden", "The box for images can be hidden in settings", settings={"AutoIndexImages": False, "ShowImageSearchBar": False})
def _(t):
    begin(t, shot("a.png"), texts=[("text", 60)])
    open_page(t)
    card(t, "a.png")
    true("no field and no filters", not t.app.find("Screenshot history search", "Image search filters", window=SETTINGS))
    choose(t, "History category", TEXTS)
    t.app.part("Text history search", window=SETTINGS)


@check("the filters of the search", "Escape clears the box", "A Filters menu has File name, OCR text and Exact match", "Both sources are on by default", "Exact match is off by default", "With both sources off it says the search sources are off",
       "Filters menu: File name, default on", "Filters menu: OCR text, default on", "Filters menu: Exact match, default off", settings={"AutoIndexImages": False})
def _(t):
    begin(t, shot("walrus.png", 60, read="mountain"), shot("mountain.png", 70, read="walrus river"), shot("else.png", 80, read="river walrus"))
    open_page(t)

    def filters(press=None):
        t.app.press("Image search filters", window=SETTINGS)
        found = {name: t.app.part(name) for name in ("Search file names", "Search OCR text", "Exact match search")}
        found = {name: part.has("on") for name, part in found.items()}
        t.app.part(press).click() if press else keys("esc")
        time.sleep(0.5)
        return list(found.values())

    same("name, text, exact", filters("Search OCR text"), [True, True, False])
    wait("the setting", lambda: t.app.settings().get("ImageSearchSources") == 1)
    search(t, "walrus")
    wait("only by name", lambda: order(t) == ["walrus.png"])
    filters("Search OCR text")
    filters("Search file names")
    wait("only by text", lambda: sorted(order(t)) == ["else.png", "mountain.png"])
    search(t, "walrus river")
    wait("in any order", lambda: len(order(t)) == 2)
    filters("Exact match search")
    wait("exactly so", lambda: order(t) == ["mountain.png"])
    wait("the setting", lambda: t.app.settings().get("ImageSearchExactMatch") is True)
    same("name, text, exact", filters("Search OCR text"), [False, True, True])
    # The list is not cut by a search then. With nothing in it, it says why.
    choose(t, "Screenshot upload state filter", "Failed upload history items")
    says(t, "Search sources are off")
    choose(t, "Screenshot upload state filter", "All uploads")
    t.app.part("Screenshot history search", window=SETTINGS).click()
    keys("esc")
    wait("an empty field", lambda: not t.app.part("Screenshot history search", window=SETTINGS).value)
    wait("all cards", lambda: len(order(t)) == 3)
    true("the window is still open", t.app.windows(SETTINGS))


@check("a filter that can't be saved", "If a filter change can't be saved, the old choice comes back", settings={"AutoIndexImages": False}, errors=True)
def _(t):
    begin(t, shot("a.png", read=""))
    open_page(t)
    file = DATA / "settings.json"
    os.chmod(file, 0o444)
    # Another name can't take its place either while this is open.
    held = open(file, "rb")
    try:
        t.app.press("Image search filters", window=SETTINGS)
        t.app.press("Exact match search")
        time.sleep(1)
        t.app.press("Image search filters", window=SETTINGS)
        true("Exact match is off again", not t.app.part("Exact match search").has("on"))
        keys("esc")
    finally:
        held.close()
        os.chmod(file, 0o666)
    same("the setting", t.app.settings().get("ImageSearchExactMatch", False), False)


@check("what the search of pictures finds", "Pictures are found by file name and by the text in them", "There is no search by meaning any more: only words", "All words must be there, in any order", "The last word may be unfinished",
       "Capital letters and special characters don't matter", "Letters that look alike are treated as the same", "One wrong letter is allowed from 4 letters, two from 8", "Words with numbers must be right",
       "Wrong letters only count when fewer than 3 pictures have the real word", "Matches in the name come first", "Words next to each other rank higher; then the newest", settings={"AutoIndexImages": False})
def _(t):
    texts = {
        "alpha": "the quick brown fox jumps", "beta": "slow the fox brown jumps", "gamma": "\u00dcn\u00efcode caf\u00e9 R\u00c9SUM\u00c9", "delta": "modern kitchen",
        "epsilon": "invoice 4711", "zeta a": "wallet", "zeta b": "wallet", "quick notes": "nothing here", "eta": "glass cool", "theta": "photosynthesis",
        "s1": "signal", "s2": "signal", "s3": "signal", "s4": "signel", "p1": "planet", "p2": "planet", "p3": "planot",
    }
    begin(t, *(shot(f"{name}.png", 60 + 2 * n if name != "beta" else 30, read=text) for n, (name, text) in enumerate(texts.items())))
    open_page(t)
    card(t, "beta.png")
    wrong = []
    for query, names, in_order in (
        ("alpha", ["alpha"], True), ("kitchen", ["delta"], True), ("animal", [], True), ("purse", [], True),
        ("fox quick", ["alpha"], True), ("fox kitchen", [], True), ("quick fo", ["alpha"], True),
        ("CAFE resume", ["gamma"], True), ("unicode", ["gamma"], True), ("Caf\u00c9!", ["gamma"], True),
        ("modem", ["delta"], True), ("vvallet", ["zeta a", "zeta b"], True), ("gla55", [], True), ("c00l", [], True),
        ("kitchan", ["delta"], True), ("kotchan", [], True), ("fix", [], True), ("photosinthesys", ["theta"], True),
        ("invoice 4711", ["epsilon"], True), ("invoice 4712", [], True),
        ("signal", ["s1", "s2", "s3"], True), ("planet", ["p1", "p2", "p3"], False),
        ("quick", ["quick notes", "alpha"], True), ("brown fox", ["alpha", "beta"], True), ("wallet", ["zeta a", "zeta b"], True),
    ):
        search(t, query)
        wanted = [f"{name}.png" for name in names]
        found = lambda: order(t) if in_order else sorted(order(t))
        try:
            wait(query, lambda: found() == wanted, 3)
        except Fail:
            wrong.append(f"{query!r} finds {found()}, not {wanted}")
    same("searches", wrong, [])


@check("the exact words", "Exact match looks for the words just as typed", settings={"AutoIndexImages": False, "ImageSearchExactMatch": True})
def _(t):
    begin(t, shot("a.png", 60, read="the quick brown fox"), shot("b.png", 70, read="fox brown quick"), shot("c.png", 80, read="modern kitchen"))
    open_page(t)
    card(t, "a.png")
    for query, names in (("brown fox", ["a.png"]), ("fox brown", ["b.png"]), ("quick fox", []), ("modem", []), ("kitchan", []), ("kitchen", ["c.png"])):
        search(t, query)
        wait(f"{query!r} finds {names}", lambda: order(t) == names, 4)


# Reading text in pictures

@check("a new screenshot is read by itself", "New screenshots are read in the background; on by default")
def _(t):
    begin(t)
    picture = Image.new("RGB", (620, 180), "white")
    ImageDraw.Draw(picture).text((40, 50), "Purple elephant", fill="black", font=ImageFont.truetype("arial.ttf", 60))
    shown, area = show_picture(picture)
    try:
        t.app.capture()
        drag(area[0] + 2, area[1] + 2, area[2] - 2, area[3] - 2)
        t.app.no_overlay()
        name = t.file("png").name
    finally:
        shown.kill()
    wait("its text is known", lambda: "elephant" in readings(t).get(name, {"ocrText": ""})["ocrText"].lower(), 30)


@check("what is read again, and what never", "Only screenshots are read, not stickers, GIFs or videos", "A picture is read again when its file, the language or the reader changes")
def _(t):
    words = {"text": "Purple elephant", "color": "white"}
    begin(t, shot("same.png", 60, read="before", **words), shot("file.png", 70, read="before", fileLengthBytes=5, **words), shot("language.png", 80, read="before", ocrLanguageTag="xx", **words),
          shot("reader.png", 90, read="before", ocrEngineId="winocr-v1", **words), shot("new.png", 100, **words), shot("cut.png", 60, 2, **words), shot("moving.gif", 60, 1, **words))
    open_page(t)
    read = lambda name: readings(t).get(name, {"ocrText": ""})["ocrText"].lower()
    for name in ("file.png", "language.png", "reader.png", "new.png"):
        wait(f"{name} is read", lambda: "elephant" in read(name), 30)
    same("the one that is the same", read("same.png"), "before")
    choose(t, "History category", STICKERS)
    time.sleep(2)
    same("stickers and GIFs", [name for name in readings(t) if name in ("cut.png", "moving.gif")], [])
    choose(t, "History category", IMAGES)
    search(t, "elephant")
    wait("the search finds them", lambda: sorted(order(t)) == ["file.png", "language.png", "new.png", "reader.png"], 8)


@check("pictures that can't be read", "A failed picture is tried again after 2, 10 and 30 minutes", "After 4 tries it says \"OCR failed\"", settings={"ShowImageSearchDiagnostics": True}, errors=True)
def _(t):
    past = plain_ticks(time.time() - 100)
    broken = lambda n: {"data": b"no picture at all" * 9, "read": "", "ocrState": 3, "ocrRetryCount": n, "nextOcrRetryUtcTicks": past, "ocrCompleted": 0}
    begin(t, shot("first.png", 60, data=b"no picture at all" * 9), shot("second.png", 70, **broken(1)), shot("third.png", 80, **broken(2)), shot("fourth.png", 90, **broken(3)),
          shot("waits.png", 100, **(broken(1) | {"nextOcrRetryUtcTicks": plain_ticks(time.time() + 500)})))
    began = time.time()
    open_page(t)
    tries = lambda name: readings(t).get(name, {"ocrRetryCount": 0})["ocrRetryCount"]
    for n, (name, minutes) in enumerate((("first.png", 2), ("second.png", 10), ("third.png", 30))):
        wait(f"{name} was tried", lambda: tries(name) == n + 1, 20)
        after = (readings(t)[name]["nextOcrRetryUtcTicks"] - plain_ticks(began)) / 600_000_000
        true(f"{name} is tried again after {after:.1f} minutes", minutes - 0.1 < after < minutes + 1)
    wait("the last one was tried", lambda: tries("fourth.png") == 4, 20)
    same("its state", readings(t)["fourth.png"]["ocrState"], 4)
    same("the one that still waits", tries("waits.png"), 1)
    wait("its card says so", lambda: "OCR failed" in t.app.text(SETTINGS), 8)


@check("what the cards say about reading", "Cards say OCR ready, No text, OCR error or OCR failed", "Search details can be shown for each picture", settings={"ShowImageSearchDiagnostics": True, "AutoIndexImages": False})
def _(t):
    later = {"ocrCompleted": 0, "ocrRetryCount": 1, "nextOcrRetryUtcTicks": plain_ticks(time.time() + 900)}
    begin(t, shot("ready.png", 65, read="walrus"), shot("empty.png", 66, read=""), shot("error.png", 67, read="", ocrState=3, **later), shot("failed.png", 68, read="", ocrState=4, **(later | {"ocrRetryCount": 4})))
    open_page(t)
    text = wait("a word on every card", lambda: (text := t.app.text(SETTINGS)).count("History capture time and search status") == 4 and text, 8)
    for status in ("OCR ready", "No text", "OCR error", "OCR failed"):
        true(f"a card says {status}", f"search status: 1m ago \u00b7 {status}" in text)
    search(t, "walrus")
    wait("it says where", lambda: "Match: OCR" in t.app.text(SETTINGS))
    search(t, "ready")
    wait("it says where", lambda: "Match: file name" in t.app.text(SETTINGS))


@check("reading what is left with the button", "A button reads what is left: \"Index 5 remaining\"", "Progress shows as \"Indexing screenshots 12/80\"", "A thin moving bar shows while reading", settings={"AutoIndexImages": False})
def _(t):
    words = "\n".join(f"Line {n} with many words that take a while to read" for n in range(14))
    many = png((1800, 1000), "white", words)
    begin(t, *(shot(f"{n:03}.png", 60 + n, data=many, size=(1800, 1000)) for n in range(110)))
    open_page(t)
    card(t, "000.png")
    # With the setting off nothing is read before someone asks for it.
    says(t, "Index 110 remaining", 15)
    time.sleep(2)
    same("read by itself", len(readings(t)), 0)
    t.app.press("Index 110 remaining", window=SETTINGS)
    seen = set()

    def look():
        parts = t.app.parts(SETTINGS)
        if any(re.fullmatch(r"Indexing screenshots \d+/110", part.name) for part in parts):
            seen.add("progress")
        if any(part.kind == "progress bar" and part.is_shown for part in parts):
            seen.add("bar")
        return len(seen) == 2

    wait(f"the progress and the bar, seen {seen}", look, 20, 0)
    wait("all are read", lambda: len(readings(t)) == 110, 150, 1)
    wait("nothing is left to press", lambda: not any("remaining" in part.name or part.name.startswith("Indexing") for part in t.app.parts(SETTINGS)), 10)


@check("the search starts over", "\"Reset cache\" throws away what was read and starts again", "Search index: Reset cache button, asks first")
def _(t):
    begin(t, shot("words.png", text="Purple elephant", color="white", read="what it said before"))
    window = open_page(t)
    card(t, "words.png")
    time.sleep(1)
    same("it is not read by itself", readings(t)["words.png"]["ocrText"], "what it said before")
    t.app.press("Settings", window=SETTINGS, kind="radio button")
    move(*window.middle)
    wheel(-15)
    time.sleep(0.5)
    t.app.press("Reset image search cache", window=SETTINGS)
    asks(t, "Reset Image Indexes")
    answer(t, "Cancel")
    time.sleep(1)
    same("after Cancel", readings(t)["words.png"]["ocrText"], "what it said before")
    t.app.press("Reset image search cache", window=SETTINGS)
    asks(t, "Reset Image Indexes")
    answer(t, "Reset")
    t.app.message("Image indexes reset")
    wait("it is read again", lambda: "elephant" in readings(t).get("words.png", {"ocrText": ""})["ocrText"].lower(), 30)


@check("search data of older versions", "Search data of older versions is taken over without reading again", "Old search files are deleted")
def _(t):
    with installed(t):
        old = [HISTORY / "image_search_index.json", *(DATA / "history" / f"image_search_index.{ending}" for ending in ("db", "db-shm", "db-wal", "json"))]

        def leave():
            (DATA / "history").mkdir(parents=True)
            for file in old:
                file.write_bytes(b"old")

        # The first versions did not write down whether the reading was complete.
        begin(t, shot("words.png", text="Purple elephant", color="white", read="walrus from before"), search={"left_out": ("ocrCompleted", "lastError"), "version": "3"}, before=leave)
        open_page(t)
        search(t, "walrus")
        wait("the old text is found", lambda: order(t) == ["words.png"], 10)
        time.sleep(4)
        same("its text", readings(t)["words.png"]["ocrText"], "walrus from before")
        same("the version", [row["value"] for row in t.app.history("image_search_meta") if row["key"] == "schemaVersion"], ["4"])
        same("old files", [file for file in old if file.exists()], [])


@check("a capture while the page is open", settings={"AutoIndexImages": False})
def _(t):
    begin(t, shot("before.png"))
    open_page(t)
    says(t, f"1 capture \u00b7 {len(png()) / 1024:.1f} KB")
    t.app.run("fullscreen")
    file = t.file("png")
    t.app.run("history")
    card(t, file.name, seconds=8)
    same("cards", len(order(t)), 2)
