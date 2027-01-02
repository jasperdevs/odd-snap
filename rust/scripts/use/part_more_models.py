"""Stickers that are cut out on this computer, and captions of what is said.

The models are the real ones: OddSnap downloads them when its button is clicked, once for all checks here. What is cut out
is a red ball that is drawn here, and what is said is spoken by a voice of Windows into a file, so both are known.
"""
import difflib
import hashlib
import math
import threading
from contextlib import contextmanager

from PIL import ImageFont

from base import *

# The tools of other files, without their checks. They are read once more for their own when all files are counted.
_before, _known = len(CHECKS), set(sys.modules)
import part_editor as editor
import part_editor2 as editor2
import part_more_app as more_app
import part_preview as preview
del CHECKS[_before:]
for _name in [name for name in sys.modules if name.startswith("part_") and name not in _known]:
    del sys.modules[_name]

more_uploads, reading, recording = more_app.more_uploads, more_app.reading, more_app.recording
Halfway, World, page_says = more_app.Halfway, more_app.World, more_app.page_says
QUIET, SETTINGS, begin, choose, into_view, model, open_stickers, row_of, says, without_models = (getattr(more_uploads, name) for name in (
    "QUIET", "SETTINGS", "begin", "choose", "into_view", "model", "open_stickers", "row_of", "says", "without_models"))
EDITING, EDITOR, PLAIN, about, edited, is_long, new_one, on_line, pictures, save, sum_of = (getattr(recording, name) for name in (
    "EDITING", "EDITOR", "PLAIN", "about", "edited", "is_long", "new_one", "on_line", "pictures", "save", "sum_of"))

# Copies of what was downloaded, because other checks start without anything.
KEPT = WORK / "kept models"


# Stickers

MODELS = DATA / "rembg/models"
U2NETP, RUNNER = MODELS / "u2netp.onnx", DATA / "parts/onnxruntime-1.32.0/onnxruntime.dll"
U2NETP_MD5 = "8e83ca70e441ab06c318d82300c84806"
GET = "Download sticker model"
LABEL = "U2Netp (Fastest, Lowest quality)"
READY, MISSING = "Ready to create stickers.", "Download a model to create stickers."
SIZE = (480, 360)


def scene():
    """A red ball on a table before a green wall. Also how far each pixel is from the edge of the ball: inside is below 0."""
    w, h = SIZE
    y, x = numpy.mgrid[:h, :w].astype(float)
    grain = Image.fromarray(numpy.random.default_rng(3).integers(0, 256, (h // 12, w // 12), numpy.uint8)).resize(SIZE, Image.BICUBIC)
    grain = numpy.asarray(grain).astype(float)[..., None] - 128
    behind = numpy.where((y < h * 0.72)[..., None], (70, 120, 90) + grain * (0.12, 0.2, 0.12), (150, 130, 105) + grain * (0.15, 0.15, 0.1))
    middle_x, middle_y, radius = w / 2, h * 0.5, h * 0.3
    below = numpy.exp(-(((x - middle_x - 14) / (radius * 1.1)) ** 2 + ((y - middle_y - radius) / (radius * 0.18)) ** 2))
    behind *= (1 - 0.55 * below)[..., None]
    right, down = (x - middle_x) / radius, (y - middle_y) / radius
    light = numpy.clip(-0.5 * right - 0.55 * down + 0.67 * numpy.sqrt(numpy.clip(1 - right ** 2 - down ** 2, 0, 1)), 0, 1)
    ball = numpy.stack([60 + 180 * light, 15 + 30 * light, 20 + 35 * light], axis=-1) + (204 * light ** 30)[..., None]
    outside = numpy.hypot(x - middle_x, y - middle_y) - radius
    solid = numpy.clip(0.5 - outside, 0, 1)[..., None]
    return Image.fromarray((behind * (1 - solid) + ball * solid).clip(0, 255).astype(numpy.uint8)), outside


def sticker(t, picture, count=1, seconds=60):
    """The file of the sticker that is cut out of this picture on the screen."""
    with reading.Shown(t, picture) as shown:
        reading.take(t, "sticker", shown.place)
    return t.file("png", count=count, seconds=seconds)


def opened(file):
    with Image.open(file) as picture:
        same("the kind of file", picture.format, "PNG")
        return numpy.asarray(picture.convert("RGBA")).astype(int)


def is_the_ball(file, picture, outside):
    """All of the ball is there, and nothing around it."""
    found = opened(file)
    same("its size", found.shape, (SIZE[1], SIZE[0], 4))
    solid = found[..., 3]
    inside = (solid[outside < -6] > 245).mean()
    true(f"the ball is there: {inside:.1%} of it", inside > 0.98)
    left = (solid[outside > 14] > 0).mean()
    true(f"the rest is gone: {left:.1%} of it is still there", left < 0.01)
    same("colors that are left where nothing is seen", int((found[solid == 0] != 0).sum()), 0)
    off = abs(found[..., :3] - pixels(picture))[outside < -6].max()
    true(f"the ball has its own colors: {off} off", off <= 2)
    return found


def keep(*files):
    KEPT.mkdir(parents=True, exist_ok=True)
    for file in files:
        shutil.copyfile(file, KEPT / file.name)


def bring(file):
    file.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(KEPT / file.name, file)


def download_model(t):
    """With the button in the settings. From where people get it."""
    begin(t)
    open_stickers(t)
    page_says(t, MISSING)
    true("nothing is there yet", not U2NETP.exists() and not RUNNER.exists())
    button = into_view(t, GET, "button")
    same("the button", button.letters, "Download model")
    button.click()
    try:
        says(t, "Sticker model ready", f"Downloaded {LABEL}.", seconds=150)
    except Fail as why:
        raise Fail(f"{why}; the settings say {t.app.text(SETTINGS)[-600:]}") from None
    keep(U2NETP, RUNNER)


def with_model(t, how=None, before=None, has_model=True, **top):
    """Starts with these settings of stickers, and with what was downloaded."""
    if not (KEPT / U2NETP.name).exists() or not (KEPT / RUNNER.name).exists():
        download_model(t)

    def put():
        bring(RUNNER)
        if has_model:
            bring(U2NETP)
        if before:
            before()

    begin(t, before=put, more={"StickerUploadSettings": how or {}} | top)


def provider_of(t, file):
    return wait("history knows the sticker", lambda: row_of(t, file), 10)["upload_provider"]


def libraries(process):
    handle = win32api.OpenProcess(0x410, False, process)
    try:
        return [win32process.GetModuleFileNameEx(handle, one).lower().replace("\\", "/") for one in win32process.EnumProcessModules(handle)]
    finally:
        win32api.CloseHandle(handle)


@check("a sticker is cut out on this computer", "Sticker capture cuts the subject out", "Models run inside OddSnap", "Cut-away parts keep nothing", settings=QUIET)
def _(t):
    picture, outside = scene()
    with without_models():
        download_model(t)
        same("the model", hashlib.md5(U2NETP.read_bytes()).hexdigest(), U2NETP_MD5)
        page_says(t, READY)
        file = sticker(t, picture)
        same("its name", file.name, "shot_sticker.png")
        is_the_ball(file, picture, outside)
        same("what made it", provider_of(t, file), LABEL)
        true("the program itself runs the model", str(RUNNER).lower().replace("\\", "/") in libraries(t.app.process.pid))
        same("nothing else was installed", (DATA / "rembg/runtime").exists(), False)


@check("the sticker model is loaded once", "A model is downloaded once, with a percentage", settings=QUIET)
def _(t):
    picture, outside = scene()
    half = Halfway(0.404)
    with without_models():
        with_model(t)
        data = (KEPT / U2NETP.name).read_bytes()
        answer = lambda asked: half(asked, data) if asked.path.endswith(".onnx") else (404, "")
        with World(t, {"github.com": answer}) as world:
            models = lambda: [one.path for one in world.asked if one.path.endswith(".onnx")]
            with_model(t, has_model=False)
            open_stickers(t)
            page_says(t, MISSING)
            into_view(t, GET, "button").click()
            page_says(t, f"{LABEL}: 40%", 20)
            same("files meanwhile", [one.name for one in MODELS.iterdir()], ["u2netp.onnx.part"])
            half.go()
            says(t, "Sticker model ready", LABEL, seconds=20)
            page_says(t, READY)
            same("files", [one.name for one in MODELS.iterdir()], ["u2netp.onnx"])
            same("it is complete", U2NETP.read_bytes() == data, True)
            for count in (1, 2):
                is_the_ball(sticker(t, picture, count), picture, outside)
            t.app.restart()
            is_the_ball(sticker(t, picture, 3), picture, outside)
            same("models that were asked for", models(), ["/danielgatis/rembg/releases/download/v0.0.0/u2netp.onnx"])


@check("half a sticker model", "An incomplete model download is thrown away with a message", settings=QUIET, errors=True)
def _(t):
    with without_models():
        with_model(t)
        data = (KEPT / U2NETP.name).read_bytes()

        def breaks_off(asked):
            to = asked.handler
            to.close_connection = True
            to.send_response(200)
            to.send_header("Content-Length", str(len(data)))
            to.end_headers()
            to.wfile.write(data[:len(data) // 2])

        # One that ends too early but says that it is all, and one where the connection breaks.
        for what, answer, text in (("a short one", lambda asked: (200, data[:2 * 1024 ** 2]), "The sticker model did not arrive complete. Try downloading it again."), ("a broken one", breaks_off, "")):
            with World(t, {"github.com": lambda asked: answer(asked) if asked.path.endswith(".onnx") else (404, "")}):
                with_model(t, has_model=False)
                open_stickers(t)
                into_view(t, GET, "button").click()
                says(t, "Sticker model setup failed", text, seconds=30)
                page_says(t, "Sticker setup failed. Try again or select Copy details.")
                same(f"what stays of {what}", [one.name for one in MODELS.iterdir()], [])


@check("a model of the rembg program", "Models from the rembg program are found and used too", settings=QUIET)
def _(t):
    picture, outside = scene()

    def of_rembg():
        more_uploads.OF_REMBG.mkdir()
        shutil.copyfile(KEPT / U2NETP.name, more_uploads.OF_REMBG / U2NETP.name)

    with without_models():
        with_model(t)
        with World(t) as world:
            with_model(t, before=of_rembg, has_model=False)
            open_stickers(t)
            page_says(t, READY)
            is_the_ball(sticker(t, picture), picture, outside)
            same("models of OddSnap", list(MODELS.iterdir()) if MODELS.exists() else [], [])
            # The settings look for a new version when they open.
            same("other servers", set(world.elsewhere) - {"github.com"}, set())


def chosen_in(t, box):
    """The text that a closed list shows."""
    inside = lambda part: box.left <= part.left and part.right <= box.right and box.top <= part.top and part.bottom <= box.bottom
    return next((part.name for part in t.app.parts(SETTINGS) if part.is_shown and inside(part) and part.name and part.name != box.name and not 0xE000 <= ord(part.name[0]) <= 0xF8FF), None)


@check("the ways to make stickers", "Ways: on this computer (default), Remove.bg, Photoroom or none", settings=QUIET)
def _(t):
    begin(t)
    open_stickers(t)
    box = lambda: t.app.part("Sticker provider", window=SETTINGS, kind="combo box")
    same("at first", chosen_in(t, box()), "Local model")
    for number, name in ((1, "Remove.bg"), (2, "Photoroom"), (0, "None"), (3, "Local model")):
        choose(t, "Sticker provider", name)
        wait(f"{name} is saved", lambda: (t.app.settings().get("StickerUploadSettings") or {}).get("Provider") == number)
        same("what is chosen", chosen_in(t, box()), name)
    # The other three are used in part_more_uploads.py.
    choose(t, "Sticker provider", "None")
    drag_a_sticker(t)
    says(t, "Sticker setup needed", "Choose a sticker provider in Settings > Stickers.")
    same("files", t.files(), [])


def drag_a_sticker(t, area=(300, 300, 460, 390)):
    t.page.to_front()
    reading.take(t, "sticker", area)


@check("the sticker models", "Five models: BRIA RMBG, U2Netp, U2Net, BiRefNet Lite, ISNet", settings=QUIET, errors=True)
def _(t):
    files = ("bria-rmbg-2.0", "u2netp", "u2net", "BiRefNet-general-bb_swin_v1_tiny-epoch_232", "isnet-general-use")
    labels = ("BRIA RMBG (Recommended, Best quality)", LABEL, "U2Net (Older, Middle quality)", "BiRefNet Lite (High quality)", "ISNet General Use (Balanced)")
    with without_models():
        with_model(t)
        for number, (file, label) in enumerate(zip(files, labels)):
            half = Halfway(0.25)
            with World(t, {"github.com": lambda asked: half(asked, bytes(4000)) if asked.path.endswith(".onnx") else (404, "")}) as world:
                with_model(t, {"LocalCpuEngine": number}, has_model=False)
                open_stickers(t)
                into_view(t, GET, "button").click()
                page_says(t, f"{label}: 25%", 20)
                same(f"what {label} asks for", [one.path.rsplit("/", 1)[1] for one in world.asked if one.path.endswith(".onnx")], [f"{file}.onnx"])


@check("the old setting for the sticker model", "Old single sticker model (Services", settings=QUIET)
def _(t):
    for old, chosen, now in ((4, "ISNet General Use (Balanced)", 4), (3, "U2Netp (Fastest)", 1), (0, "BRIA RMBG", 0)):
        # In that time 0 was not a way to have none.
        begin(t, more={"StickerUploadSettings": {"Provider": 0, "LocalEngine": old}})
        open_stickers(t)
        same("the way", chosen_in(t, t.app.part("Sticker provider", window=SETTINGS, kind="combo box")), "Local model")
        same(f"the model for {old}", chosen_in(t, into_view(t, "Sticker CPU model", "combo box")), chosen)
        # Any change writes the new settings down.
        into_view(t, "Add white outline").click()
        saved = wait("it is saved", lambda: (all := t.app.settings().get("StickerUploadSettings") or {}).get("AddStroke") and all)
        same("what is saved", (saved["Provider"], saved["LocalCpuEngine"]), (3, now))


def ends(found, middle):
    """How far something is seen from the middle, for 72 directions, and the pixel that is last."""
    all_ends = []
    for n in range(72):
        right, down = math.cos(n * math.pi / 36), math.sin(n * math.pi / 36)
        far = numpy.arange(60, 175, 0.5)
        ys, xs = numpy.rint(middle[1] + down * far).astype(int), numpy.rint(middle[0] + right * far).astype(int)
        line = found[ys, xs]
        last = numpy.flatnonzero(line[:, 3] > 127)[-1]
        all_ends.append((far[last], line[last]))
    return all_ends


@check("a sticker with an outline and a shadow", "Outline option: white, 3 pixels; off by default", "Shadow option: soft, down and right; off by default", settings=QUIET)
def _(t):
    picture, outside = scene()
    w, h = SIZE
    with_model(t)
    usual = t.app.settings().get("StickerUploadSettings") or {}
    same("at first", (bool(usual.get("AddStroke")), bool(usual.get("AddShadow"))), (False, False))
    plain = is_the_ball(sticker(t, picture), picture, outside)

    with_model(t, {"AddStroke": True})
    lined = opened(sticker(t, picture))
    same("the size with an outline", lined.shape[:2], (h + 8, w + 8))
    before, after = ends(plain, (w / 2, h / 2)), ends(lined, (w / 2 + 4, h / 2 + 4))
    wide = [now[0] - old[0] for now, old in zip(after, before)]
    true(f"it is 3 wide: {numpy.median(wide)}, from {min(wide)} to {max(wide)}", 2 <= numpy.median(wide) <= 4.5 and min(wide) >= 1 and max(wide) <= 6)
    white = [int(end[1][:3].min()) for end in after]
    true(f"it is white: {min(white)}", min(white) > 215)
    solid = plain[..., 3] == 255
    same("the ball is as before", (lined[4:-4, 4:-4][solid] == plain[solid]).all(), True)

    with_model(t, {"AddShadow": True})
    dark = opened(sticker(t, picture))
    same("the size with a shadow", dark.shape[:2], (h + 36, w + 36))
    same("the ball is as before with a shadow", (dark[18:-18, 18:-18][solid] == plain[solid]).all(), True)
    base = numpy.zeros(dark.shape[:2], int)
    base[18:-18, 18:-18] = plain[..., 3]
    shadow = (base == 0) & (dark[..., 3] > 0)
    true(f"there is a shadow: {shadow.sum()} pixels", shadow.sum() > 500)
    same("its color", int(dark[shadow][:, :3].max()), 0)
    true(f"it is soft: up to {dark[shadow][:, 3].max()} of 255, {len(set(dark[shadow][:, 3]))} tones", dark[shadow][:, 3].max() <= 70 and len(set(dark[shadow][:, 3])) > 10)
    ys, xs = numpy.nonzero(shadow)
    true(f"it is right of the ball and below: {xs.mean() - w / 2 - 18:.0f}, {ys.mean() - h / 2 - 18:.0f}", xs.mean() - w / 2 - 18 > 15 and ys.mean() - h / 2 - 18 > 15)
    same("shadow at the left top", int((shadow & (numpy.mgrid[:h + 36, :w + 36].sum(axis=0) < (w + h) / 2 + 36 - 80)).sum()), 0)


@contextmanager
def canvas_of(t, file, size):
    """The window that changes this sticker."""
    usual = preview.W, preview.H
    preview.W, preview.H = size
    try:
        t.app.run("open", str(file))
        yield preview.Canvas(t)
    finally:
        preview.W, preview.H = usual


@check("the picture behind a sticker is kept", "The picture a sticker was cut from is kept on this computer only", settings=QUIET)
def _(t):
    picture, outside = scene()
    with_model(t)
    with World(t) as world:
        with_model(t)
        file = sticker(t, picture)
        found = is_the_ball(file, picture, outside)
        kept = DATA / "drawings" / f"{hashlib.sha256(file.read_bytes()).hexdigest().upper()}.sticker"
        wait(f"what is kept of it, {kept.name[:12]}", kept.exists)
        same("the corner is gone", int(found[10:50, 10:50, 3].max()), 0)
        with canvas_of(t, file, SIZE) as canvas:
            true("parts can be brought back", not t.app.part("Bring back", window=preview.STICKER).has("disabled"))
            canvas.dab(30, 30)
            now = preview.saved_sticker(t, file)
        same("the corner is there again", int(now[25:35, 25:35, 3].min()), 255)
        off = abs(now[25:35, 25:35, :3] - pixels(picture)[25:35, 25:35]).max()
        true(f"as it was on the screen: {off} off", off <= 2)
        time.sleep(2)
        same("servers that were asked", (world.hosts_asked(), world.elsewhere), ([], []))


def png_of(pixels_):
    file = io.BytesIO()
    Image.fromarray(pixels_.astype(numpy.uint8)).save(file, "PNG")
    return file.getvalue()


@check("a cutout of another shape", "A cutout with another shape than the picture can't be brought back, only erased", settings=QUIET)
def _(t):
    # The service cuts off what is empty: 160 x 90 becomes 100 x 100.
    red = numpy.full((100, 100, 4), (200, 40, 40, 255))
    red[:, 60:] = 0
    with World(t, {"api.remove.bg": (200, png_of(red))}):
        begin(t, more={"StickerUploadSettings": more_uploads.REMOVE_BG})
        drag_a_sticker(t)
        file = t.file("png", seconds=15)
        same("its size", opened(file).shape[:2], (100, 100))
        time.sleep(1)
        same("what is kept", list((DATA / "drawings").glob("*.sticker")) if (DATA / "drawings").exists() else [], [])
        with canvas_of(t, file, (100, 100)) as canvas:
            true("Bring back is grey", t.app.part("Bring back", window=preview.STICKER).has("disabled"))
            canvas.dab(30, 50)
            canvas.dab(85, 50)
            now = preview.saved_sticker(t, file)
        same("what was erased", int(now[50, 30, 3]), 0)
        same("what was not there", int(now[:, 60:, 3].max()), 0)
        same("the rest", tuple(now[3, 3]), (200, 40, 40, 255))


@check("stickers and replaced files may be large", "The file size limit does not apply to stickers or to replacing a file", settings=QUIET)
def _(t):
    dice = numpy.random.default_rng(5)
    noise = dice.integers(0, 256, (600, 800, 4))
    noise[..., 3] = 255
    noise[:, :60] = 0
    limit = 1024 ** 2
    with World(t, {"api.remove.bg": (200, png_of(noise))}):
        begin(t, more={"StickerUploadSettings": more_uploads.REMOVE_BG, "MaxScreenshotMegabytes": 1})
        drag_a_sticker(t, (300, 200, 1100, 800))
        file = t.file("png", seconds=20)
        true(f"the sticker is larger than 1 MB: {file.stat().st_size}", file.stat().st_size > limit)
        same("its pixels", (opened(file) == noise).all(), True)
        same("files", len(t.files()), 1)
        # A picture that is opened, changed and saved in its place. One color along the edge, so it is found on the screen.
        # Only one of its own is replaced, so it is in the history.
        noise[..., 3] = 255
        noise[:10] = noise[-10:] = noise[:, :10] = noise[:, -10:] = (90, 90, 90, 255)
        own = more_uploads.shot("large.png", folder=CAPTURES, size=(800, 600), data=png_of(noise))
        begin(t, own, more={"MaxScreenshotMegabytes": 1})
        file = Path(own.path)
        before = sum_of(file)
        e = editor.opened_file(t, file)
        keys("a")
        e.draw(200, 200, 400, 300)
        keys("esc")
        e.save()
        time.sleep(3)
        same("files after saving", [one.name for one in t.files()], ["large.png"])
        true("the file changed", sum_of(file) != before)
        same("its size in pixels", opened(file).shape[:2], (600, 800))
        true(f"it is still larger than 1 MB: {file.stat().st_size}", file.stat().st_size > limit)


@check("an online service that never answers", "Online services get 120 seconds", settings=QUIET)
def _(t):
    over, came = threading.Event(), []

    def never(asked):
        came.append(time.time())
        over.wait(200)

    with World(t, {"api.remove.bg": never}):
        try:
            begin(t, more={"StickerUploadSettings": more_uploads.REMOVE_BG})
            drag_a_sticker(t)
            wait("the service is asked", lambda: came, 15)
            says(t, "Sticker failed", "Check your model or provider in Settings > Stickers and try again.", seconds=150)
            took = time.time() - came[0]
            true(f"it waits for 120 seconds: {took:.1f}", 117 < took < 130)
            same("files", t.files(), [])
        finally:
            over.set()


# Stands for the program rembg, for a graphics card that is not here.
REMBG = """import pathlib
AT = pathlib.Path(r"{at}")
def new_session(name):
    with open(AT / "asked.txt", "a") as file:
        file.write(name + "\\n")
    if (AT / "breaks").exists():
        raise RuntimeError("no card")
def remove(data, session=None):
    return (AT / "cut.png").read_bytes()
"""


@check("the graphics card and the processor", "Graphics card uses BiRefNet Lite by default", "When the graphics card fails, the processor does it", settings=QUIET)
def _(t):
    picture, outside = scene()
    at = WORK / "card"
    shutil.rmtree(at, ignore_errors=True)
    at.mkdir(parents=True)
    pink = numpy.full((SIZE[1], SIZE[0], 4), (250, 60, 160, 255))
    pink[:, :100] = 0
    (at / "cut.png").write_bytes(png_of(pink))

    def put():
        folder = DATA / "rembg/runtime/gpu"
        folder.parent.mkdir(parents=True)
        subprocess.run([sys.executable, "-m", "venv", "--without-pip", str(folder)], check=True, timeout=60)
        (folder / "Lib/site-packages/rembg.py").write_text(REMBG.format(at=at), encoding="utf-8")
        (folder / ".oddsnap-runtime-version").write_text("4")
        model(MODELS, "birefnet-general-lite")

    with without_models():
        with_model(t, before=put)
        window = open_stickers(t)
        choose(t, "Sticker execution mode", "GPU (CUDA)")
        wait("it is saved", lambda: (t.app.settings().get("StickerUploadSettings") or {}).get("LocalExecutionProvider") == 1)
        same("the model for the card", chosen_in(t, into_view(t, "Sticker GPU model", "combo box")), "BiRefNet Lite (High quality)")
        page_says(t, READY)
        win32gui.PostMessage(window.handle, win32con.WM_CLOSE, 0, 0)
        t.app.no_window(SETTINGS)
        file = sticker(t, picture)
        same("the sticker is from the card", (opened(file) == pink).all(), True)
        same("what made it", provider_of(t, file), "BiRefNet Lite (High quality)")
        same("the model that was asked for", (at / "asked.txt").read_text().split(), ["birefnet-general-lite"])
        (at / "breaks").touch()
        file = sticker(t, picture, 2)
        is_the_ball(file, picture, outside)
        same("what made it then", provider_of(t, file), f"{LABEL} (CPU fallback)")
        same("the card was asked first", len((at / "asked.txt").read_text().split()), 2)


# Captions

PURPLE = (150, 30, 130)
SPEECH = DATA / "captions/ggml-base-q5_1.bin"
SPEECH_SHA = "422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898"
FIRST, SECOND, YES = "The first train leaves the station early in the morning.", "Please take your umbrella with you.", "Yes."
LONG = "Every visitor who wants to join the long walk through the green valley should bring good shoes, warm clothes and enough water for the whole day."
HEARS = "Click a text to correct it. Empty ones are left out."
NOBODY = "No one is speaking in this recording."
RATE = 48000

# No sound comes of it: the voice speaks into a file.
SPEAK = """
Add-Type -AssemblyName System.Speech
$kind = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(48000, [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen, [System.Speech.AudioFormat.AudioChannel]::Mono)
$voice = New-Object System.Speech.Synthesis.SpeechSynthesizer
try { $voice.SelectVoice('Microsoft Zira Desktop') } catch { $voice.SelectVoiceByHints('NotSet', 'NotSet', 0, 'en-US') }
$voice.SetOutputToWaveFile($env:SPEAK_TO, $kind)
$voice.Speak($env:SPEAK_WHAT)
$voice.Dispose()
"""


def spoken(text):
    """What a voice of Windows makes of it, without the silence around it."""
    import wave
    file = WORK / f"voice-{hashlib.sha256(text.encode()).hexdigest()[:12]}.wav"
    if not file.exists():
        done = subprocess.run(["powershell", "-NoProfile", "-Command", SPEAK], env=os.environ | {"SPEAK_TO": str(file), "SPEAK_WHAT": text}, capture_output=True, timeout=60)
        true(f"a voice says {text!r}: {done.stderr.decode(errors='replace')[-300:]}", file.exists() and file.stat().st_size > 5000)
    with wave.open(str(file)) as wav:
        sound = numpy.frombuffer(wav.readframes(wav.getnframes()), numpy.int16) / 32768
    loud = numpy.flatnonzero(abs(sound) > 0.004)
    return sound[loud[0]:loud[-1] + 1]


def music(seconds):
    at = numpy.arange(int(seconds * RATE)) / RATE
    sound = numpy.zeros(len(at))
    for n in range(int(seconds * 2)):
        now = (at >= n / 2) & (at < n / 2 + 0.5)
        for tone in ((262, 330, 392), (349, 440, 523), (392, 494, 587), (262, 330, 392))[n % 4]:
            sound[now] += 0.1 * numpy.sin(2 * math.pi * tone * at[now]) * numpy.exp(-3 * (at[now] - n / 2))
    return sound


def film(name, *parts, size=(640, 360), fps=30, has_clock=False, whole=True, has_sound=True):
    """A purple film in which this is heard: seconds of silence, sounds, or a text that is spoken. Gives the file, and when
    each text is said. With `whole` it goes on in silence to the end of a second."""
    sounds, times, at = [], [], 0.0
    for part in parts:
        sound = spoken(part) if isinstance(part, str) else part if isinstance(part, numpy.ndarray) else numpy.zeros(round(part * RATE))
        if isinstance(part, str):
            times.append((at, at + len(sound) / RATE))
        sounds.append(sound)
        at += len(sound) / RATE
    seconds = math.ceil(at) if whole else at
    file, wav = WORK / name, WORK / f"{name}.pcm"
    if file.exists():
        return file, times
    # A little hiss, as of a real microphone. Some new versions of FFmpeg never end when they write exact silence twice.
    sound = numpy.random.default_rng(7).normal(0, 0.0001, round(seconds * RATE))
    joined = numpy.concatenate(sounds)[:len(sound)]
    sound[:len(joined)] += joined * 0.95
    wav.write_bytes((sound * 32767).round().astype(numpy.int16).tobytes())
    w, h = size
    how = ["ffmpeg", "-y", "-v", "error"]
    how += ["-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{w}x{h}", "-r", str(fps), "-i", "-"] if has_clock else ["-f", "lavfi", "-i", f"color=c=0x{bytes(PURPLE).hex()}:s={w}x{h}:r={fps}:d={seconds}"]
    how += ["-f", "s16le", "-ar", str(RATE), "-ac", "1", "-i", str(wav), "-c:a", "aac"] if has_sound else []
    part = file.with_name(f"making-{name}")
    making = subprocess.Popen([*how, "-c:v", "libx264", "-preset", "veryfast", "-g", str(fps), "-pix_fmt", "yuv420p", str(part)], stdin=subprocess.PIPE)
    if has_clock:
        picture = numpy.full((h, w, 3), PURPLE, numpy.uint8)
        for n in range(round(seconds * fps)):
            picture[CLOCK[1]:CLOCK[3], CLOCK[0]:CLOCK[2]] = recording.clock_picture(round(n * 100 / fps))
            making.stdin.write(picture.tobytes())
    making.stdin.close()
    same("ffmpeg", making.wait(), 0)
    part.rename(file)
    return file, times


# Where the clock is in a film of 640 x 360.
CLOCK = (160, 20, 480, 180)
TALK = lambda: film("talk.mp4", 1, FIRST, 1.5, SECOND, 1.5, YES, 1.5, LONG, has_clock=True)


def panel(t):
    """What the window says. A long text is there line by line."""
    return " ".join(t.app.text(EDITING).split())


def open_captions(t, seconds=240):
    """Opens the panel and waits until everything was heard. It gets the model the first time."""
    if not SPEECH.exists() and (KEPT / SPEECH.name).exists():
        bring(SPEECH)
    t.app.press("Captions", window=EDITING, kind="button")
    if not SPEECH.exists():
        t.app.press("Download, 60 MB", window=EDITING)
        wait("the speech model is there", SPEECH.exists, 150, 0.5)
    try:
        says_it = lambda text: any(one in text for one in (HEARS, NOBODY, "Captions could not be made."))
        wait("the captions", lambda: says_it(panel(t)), seconds, 0.4)
    except Fail as why:
        raise Fail(f"{why}; the window says {panel(t)[-600:]}") from None
    true(f"it could listen: {panel(t)[-600:]}", "Captions could not be made." not in panel(t))
    if not (KEPT / SPEECH.name).exists():
        keep(SPEECH)


def in_file(t, name):
    """The captions that "Save as .srt file" saves: from, to in seconds and text."""
    file = CAPTURES / name
    t.app.press("Save as .srt file", window=EDITING)
    editor2.file_window(t, file)
    wait("the file with the captions", file.exists)
    time.sleep(0.2)
    text = file.read_text(encoding="utf-8-sig").replace("\r\n", "\n")
    seconds = lambda h, m, s, ms: int(h) * 3600 + int(m) * 60 + int(s) + int(ms) / 1000
    found = []
    for n, block in enumerate(text.strip("\n").split("\n\n"), 1):
        number, times, *lines = block.split("\n")
        said = re.fullmatch(r"(\d\d):(\d\d):(\d\d),(\d{3}) --> (\d\d):(\d\d):(\d\d),(\d{3})", times)
        true(f"a block of a .srt file: {block!r}", number == str(n) and said and len(lines) == 1)
        found.append((seconds(*said.groups()[:4]), seconds(*said.groups()[4:]), lines[0]))
    return found


def plain(text):
    return " ".join(re.findall(r"[a-z0-9]+", text.lower()))


def is_near(found, wanted, by=0.9):
    how = difflib.SequenceMatcher(None, plain(found), plain(wanted), autojunk=False).ratio()
    true(f"{how:.0%} of {wanted!r} is in {found!r}", how >= by)


def letters(size):
    return ImageFont.truetype("C:/Windows/Fonts/seguisb.ttf", 200), size / 200


def laid(text, w, h):
    """How wide and high the box of a caption is in a video of this size, and how large its letters are."""
    size = min(max(min(h * 0.05, w * 0.042), 12), 96)
    font, by = letters(size)
    lines, now = [], ""
    for word in text.split():
        longer = f"{now} {word}".strip()
        if now and font.getlength(longer) * by > w * 0.86 - size * 1.4:
            lines, now = [*lines, now], word
        else:
            now = longer
    lines.append(now)
    return max(font.getlength(line) for line in lines) * by + size * 1.2, len(lines) * size * 1.3 + size * 0.64, size


def box_in(picture):
    """What is on the purple in the lower part: left, top, right, bottom. None when there is nothing."""
    picture = numpy.asarray(picture)[..., :3].astype(int)
    h, w, _ = picture.shape
    low = int(h * 0.55)
    other = abs(picture[low:] - picture[h - 3, 3]).max(axis=-1) > 30
    rows, columns = numpy.flatnonzero(other.sum(axis=1) > 3), numpy.flatnonzero(other.sum(axis=0) > 3)
    return (int(columns[0]), int(rows[0]) + low, int(columns[-1]) + 1, int(rows[-1]) + 1 + low) if len(rows) and len(columns) else None


def has_caption(what, picture, text, of=None):
    """White on a dark box near the bottom, as large as this text needs. `of`: the size of the video, when it is shown smaller."""
    picture = numpy.asarray(picture)[..., :3].astype(int)
    h, w, _ = picture.shape
    video = of or (w, h)
    by = w / video[0]
    wide, high, size = (one * by for one in laid(text, *video))
    found = true(f"{what}: a caption {text!r}", box_in(picture))
    left, top, right, bottom = found
    facts = f"{what}: the box of {text!r} is {right - left} x {bottom - top}, {h - bottom} above the end and {left}, {w - right} from the sides"
    true(f"{facts}, not {wide:.0f} x {high:.0f}", abs(right - left - wide) <= 5 + w * 0.02 and abs(bottom - top - high) <= 3 + high * 0.05)
    true(f"{facts}, not {h * 0.055:.0f} above", abs(h - bottom - h * 0.055) <= 3)
    true(f"{facts}, not in the middle", abs(left - (w - right)) <= 4)
    inside = picture[top:bottom, left:right]
    edge = max(1, round(size * 0.1))
    dark = numpy.median(inside[edge:2 * edge + 1, len(inside[0]) // 3:-(len(inside[0]) // 3)].reshape(-1, 3), axis=0)
    true(f"{what}: the box is dark: {dark}", dark.max() < 80)
    white = (inside.min(axis=-1) > 200).mean()
    true(f"{what}: letters in it are white: {white:.1%} of it", 0.02 < white < 0.5)
    return bottom - top


def at_moment(file, second):
    return pictures(file, "-ss", f"{second:.3f}", "-t", "0.2")[0]


@check("what is said becomes captions", "Lines have about 42 letters", "Each sentence starts a new caption", "Each caption shows at least 1 second", settings=PLAIN)
def _(t):
    clip, times = TALK()
    edited(t, clip)
    if not (KEPT / SPEECH.name).exists():
        shutil.rmtree(SPEECH.parent, ignore_errors=True)
    open_captions(t)
    same("the model", sum_of(SPEECH), SPEECH_SHA)
    found = in_file(t, "said.srt")
    print("     ", found)
    is_near(" ".join(text for *_, text in found), " ".join((FIRST, SECOND, YES, LONG)))
    true(f"captions: {len(found)}", len(found) >= 5)
    for (start, end, text), wanted in zip(found, (FIRST, SECOND, YES)):
        is_near(text, wanted)
    for (start, end, text), (begins, stops) in zip([*found[:3], (found[3][0], found[-1][1], LONG)], times):
        true(f"{text!r} from {start} to {end} is seen while it is said, from {begins:.1f} to {stops:.1f}", start < begins + 0.8 and end > stops - 0.8 and start > begins - 1.8)
    said = times[2][1] - times[2][0]
    true(f"what is said in {said:.2f} seconds is there for {found[2][1] - found[2][0]:.2f}", said < 0.9 and found[2][1] - found[2][0] >= 0.999)
    true(f"each is there for a second: {[round(end - start, 2) for start, end, _ in found]}", all(end - start >= 0.999 for start, end, _ in found))
    true("one after the other", all(one[1] <= other[0] + 0.001 for one, other in zip(found, found[1:])))
    # The long sentence has 145 letters.
    parts = [len(text) for *_, text in found[3:]]
    true(f"letters in the parts of the long one: {parts}", len(parts) >= 3 and all(25 <= one <= 64 for one in parts))
    same("the first one in the window", t.app.part("Captions 1", window=EDITING).value, found[0][2])


@check("speech stays on this computer", "Speech is turned into text on this computer", settings=PLAIN)
def _(t):
    # In a world without any server, with the model that is there already.
    clip, _ = TALK()
    if (KEPT / SPEECH.name).exists() and not SPEECH.exists():
        bring(SPEECH)
    true("the model is there, from the check before", SPEECH.exists())
    with World(t) as world:
        t.app.start(PLAIN)
        edited(t, clip)
        open_captions(t)
        is_near(t.app.part("Captions 1", window=EDITING).value, FIRST)
        same("servers that were asked", (world.hosts_asked(), world.elsewhere), ([], []))


@check("a pause ends a caption", "A pause over 0.6 seconds starts a new caption", settings=PLAIN)
def _(t):
    first, rest = "When the rain has stopped,", "we will walk along the river to the old bridge."
    # The same words, once in one go and once with ten seconds between them.
    for name, pause in (("no pause.mp4", 0.05), ("pause.mp4", 10)):
        clip, times = film(name, 0.5, first, pause, rest, 2)
        edited(t, clip)
        open_captions(t)
        found = in_file(t, f"{name}.srt")
        print("     ", found)
        is_near(" ".join(text for *_, text in found), f"{first} {rest}")
        ends_there = plain(found[0][2]).endswith("stopped")
        same(f"a caption ends where the pause would be: {found}", ends_there, pause > 1)
        if pause > 1:
            true(f"nothing is shown in a part of it: {found}", found[1][0] - found[0][1] > 0.6)
        t.app.calm()


@check("when nobody speaks", "Too quiet, or under 0.5 seconds, gives no captions", "Nothing found: \"No one is speaking in this recording.\"", settings=PLAIN)
def _(t):
    quiet = numpy.concatenate([numpy.zeros(RATE // 2), spoken(SECOND) * 0.01, numpy.zeros(RATE // 2)])
    for name, parts, whole in (("quiet.mp4", [quiet], True), ("short.mp4", [spoken(YES)[:int(RATE * 0.38)]], False), ("silent.mp4", [3], True), ("music.mp4", [music(8)], True)):
        clip, _ = film(name, *parts, whole=whole)
        edited(t, clip)
        open_captions(t)
        true(f"{name}: {panel(t)[-300:]}", NOBODY in panel(t))
        same(f"captions of {name}", t.app.find("Captions 1", window=EDITING), None)
        same("the button for a file", t.app.find("Save as .srt file", window=EDITING), None)
        t.app.calm()
    # The same words, loud enough.
    clip, _ = film("loud.mp4", 0.5, SECOND, 0.5)
    edited(t, clip)
    open_captions(t)
    is_near(t.app.part("Captions 1", window=EDITING).value, SECOND)


def film_place(t):
    """Where the film is in the window, by its color: left, top, right, bottom on the screen."""
    left, top, right, _ = t.app.window(EDITING).area
    below = t.app.part("Play", window=EDITING).top
    seen = abs(pixels(screen((left, top, right, below))) - PURPLE).max(axis=-1) < 45
    rows, columns = numpy.flatnonzero(seen.sum(axis=1) > 60), numpy.flatnonzero(seen.sum(axis=0) > 60)
    if not len(rows) or not len(columns):
        return None
    return left + int(columns[0]), top + int(rows[0]), left + int(columns[-1]) + 1, top + int(rows[-1]) + 1


def shows(t, second, text):
    """The window shows the film at this moment, with this caption over it."""
    place = wait("the film in the window", lambda: film_place(t))
    by = (place[2] - place[0]) / 640
    last = []

    def is_there():
        picture = numpy.asarray(screen(place).convert("RGB"))
        n = recording.told(picture[round(CLOCK[1] * by):round(CLOCK[3] * by), round(CLOCK[0] * by):round(CLOCK[2] * by)])
        last[:] = [n]
        return picture if n is not None and abs(n - second * 100) <= 7 else None
    try:
        wait(f"the moment {second:.2f}", lambda: is_there() is not None)
    except Fail as why:
        raise Fail(f"{why}; the clock in the picture says {last}") from None
    time.sleep(0.3)
    picture = is_there()
    if text is None:
        same("a caption over the picture", box_in(picture), None)
    else:
        has_caption("in the window", picture, text, (640, 360))


@check("captions are corrected", "Each caption can be changed, up to 300 letters", "Enter goes to the next caption", "Clicking into a caption jumps to its moment", "Empty captions are left out", "Captions are shown over the picture while editing", settings=PLAIN)
def _(t):
    clip, _ = TALK()
    edited(t, clip)
    open_captions(t)
    before = in_file(t, "before.srt")
    box = lambda n: t.app.part(f"Captions {n}", window=EDITING)
    has_keys = lambda n: wait(f"the keyboard is in caption {n}", lambda: box(n).has("keyboard"))
    box(2).click()
    has_keys(2)
    shows(t, before[1][0] + 0.05, before[1][2])
    keys("ctrl+a")
    write("Take the blue coat.")
    wait("the new text", lambda: box(2).value == "Take the blue coat.")
    shows(t, before[1][0] + 0.05, "Take the blue coat.")
    keys("enter")
    has_keys(3)
    shows(t, before[2][0] + 0.05, before[2][2])
    keys("ctrl+a", "delete")
    wait("it is empty", lambda: not box(3).value)
    shows(t, before[2][0] + 0.05, None)
    box(1).click()
    has_keys(1)
    shows(t, before[0][0] + 0.05, before[0][2])
    keys("ctrl+a")
    many = "abcdefghi " * 32
    write(many, 0.004)
    wait("300 letters", lambda: len(box(1).value or "") >= 299)
    time.sleep(0.5)
    same("the text of 320 letters", box(1).value.rstrip(), many[:300].rstrip())
    after = in_file(t, "after.srt")
    wanted = [(*before[0][:2], many[:300].strip()), (*before[1][:2], "Take the blue coat."), *before[3:]]
    same("what is saved", after, wanted)


@check("captions in the saved film", "Captions are only saved into the video while their panel is open", "Saved captions are part of the picture: white on a dark rounded box near the bottom", settings=PLAIN)
def _(t):
    clip, _ = TALK()
    file = edited(t, clip)
    true("nothing to save yet", not recording.is_on(t, "Save"))
    open_captions(t)
    found = in_file(t, "saved.srt")
    wait("captions can be saved", lambda: recording.is_on(t, "Save"))
    t.app.press("Captions", window=EDITING, kind="button")
    wait("without them there is nothing to save", lambda: not recording.is_on(t, "Save"))
    t.app.press("Captions", window=EDITING, kind="button")
    t.app.part("Captions 1", window=EDITING)
    save(t, seconds=120)
    now = about(file)
    same("the film", (now["size"], [one for one in json.loads(recording.tell("ffprobe", "-v", "error", "-show_streams", "-of", "json", file))["streams"] if one["codec_type"] == "subtitle"]), ((640, 360), []))
    for start, end, text in found:
        picture = at_moment(file, (start + end) / 2)
        has_caption(f"at {(start + end) / 2:.1f}", picture, text)
        # The corners of the box are round, so the film is seen there.
        left, top, right, bottom = box_in(picture)
        for x, y in ((left, top), (right - 1, top), (left, bottom - 1), (right - 1, bottom - 1)):
            true(f"a round corner at {x}, {y}: {picture[y, x]}", abs(picture[y, x].astype(int) - PURPLE).max() < 60)
    t.app.calm()
    # The same with a closed panel, and with a cut so that there is something to save.
    file = edited(t, clip)
    open_captions(t)
    t.app.press("Captions", window=EDITING, kind="button")
    time.sleep(0.3)
    keys("home", "shift+right", "i")
    is_long(t, about(clip)["length"] - 1)
    save(t, seconds=120)
    for start, end, text in found:
        same(f"a caption at {(start + end) / 2 - 1:.1f}", box_in(at_moment(file, max(0.1, (start + end) / 2 - 1))), None)


@check("captions follow cuts and speeds", "Captions follow cuts and speeds", "\"Save as .srt file\" saves them apart, with the times after cutting", settings=PLAIN)
def _(t):
    clip, _ = TALK()
    whole = about(clip)["length"]
    file = edited(t, clip)
    open_captions(t)
    before = in_file(t, "whole.srt")
    # The first 4 seconds go, and from 10 seconds on it is twice as fast.
    click(*on_line(t, 1, whole))
    keys("home", *["shift+right"] * 4, "s", *["shift+right"] * 6, "s", pause=0.12)
    click(*on_line(t, 2, whole))
    keys("delete")
    is_long(t, whole - 4)
    click(*on_line(t, 14, whole))
    t.app.press("Speed", window=EDITING)
    t.app.choose("2×")
    is_long(t, 6 + (whole - 10) / 2)

    def then(second):
        return 0 if second <= 4 else second - 4 if second <= 10 else 6 + (second - 10) / 2

    wanted = [(then(start), then(end), text) for start, end, text in before if then(end) - then(start) >= 0.12]
    after = in_file(t, "cut.srt")
    print("     ", before, after)
    same("the texts", [text for *_, text in after], [text for *_, text in wanted])
    for one, other in zip(after, wanted):
        true(f"{one} is at {other[0]:.2f} to {other[1]:.2f}", abs(one[0] - other[0]) < 0.06 and abs(one[1] - other[1]) < 0.06)
    save(t, seconds=120)
    true(f"the film is {about(file)['length']} long", abs(about(file)["length"] - 6 - (whole - 10) / 2) < 0.3)
    for start, end, text in after:
        if end - start > 0.6:
            has_caption(f"at {(start + end) / 2:.1f}", at_moment(file, (start + end) / 2), text)


@check("captions in small and large films", "Caption size follows the video, 12 to 96 pixels", settings=PLAIN)
def _(t):
    for (w, h), size in (((320, 180), 12), ((1280, 720), 36), ((3840, 2160), 96)):
        clip, _ = film(f"{h} high.mp4", 0.5, SECOND, 1, size=(w, h), fps=10)
        file = edited(t, clip)
        open_captions(t)
        start, end, text = in_file(t, f"{h}.srt")[0]
        same(f"letters for {w} x {h}", round(laid(text, w, h)[2], 3), size)
        save(t, seconds=180)
        # The box of one line is 1.94 times as high as its letters.
        high = has_caption(f"{w} x {h}", at_moment(file, (start + end) / 2), text)
        true(f"{high} for {size}", abs(high - 1.94 * size) <= 3 + size * 0.1)
        t.app.calm()


@check("captions after a recording", "Automatic captions; off by default", "Automatic captions are skipped when there is no sound", settings={key: value for key, value in EDITOR.items() if key != "CaptionRecordings"})
def _(t):
    if not SPEECH.exists():
        true("the speech model was downloaded before", (KEPT / SPEECH.name).exists())
        bring(SPEECH)
    clip, _ = TALK()

    def made(clip):
        """After a recording that looks and sounds like this film. The file, and whether captions were written."""
        copy()
        file = new_one(t)
        shutil.copyfile(clip, file)
        t.app.press("Keep as is", window=EDITING)
        is_told, end = False, time.time() + 240
        while not copied_files():
            is_told = is_told or ("Finishing your recording", "Writing captions...") in t.app.messages()
            if time.time() > end:
                raise Fail(f"the recording is not ready; messages: {t.app.messages()}")
            time.sleep(0.2)
        same("the file that is copied", [Path(one).name for one in copied_files()], [file.name])
        return file, is_told

    true("the setting is off", not t.app.settings().get("CaptionRecordings"))
    file, is_told = made(clip)
    same("without the setting", (is_told, sum_of(file)), (False, sum_of(clip)))

    t.app.start(EDITOR | {"CaptionRecordings": True})
    shutil.rmtree(CAPTURES, ignore_errors=True)
    file, is_told = made(clip)
    true("it says that it writes captions", is_told)
    same("the size of the film", about(file)["size"], (640, 360))
    true(f"its length: {about(file)['length']}", abs(about(file)["length"] - about(clip)["length"]) < 0.3)
    has_caption("while the first sentence is said", at_moment(file, 2.3), FIRST)

    t.app.start(EDITOR | {"CaptionRecordings": True})
    shutil.rmtree(CAPTURES, ignore_errors=True)
    mute, _ = film("mute.mp4", 4, has_sound=False)
    file, is_told = made(mute)
    same("a film without sound", (is_told, sum_of(file)), (False, sum_of(mute)))


SHORT = ("The red car is very fast.", "My brother lives in London.", "We had soup for dinner.", "The window is open again.", "She reads a book every week.",
         "Two birds sit on the roof.", "The shop closes at noon.", "He never drinks cold milk.")


@check("many captions", "Uses half the processor, 1 to 8 parts", "Very long caption lists still scroll quickly", settings=PLAIN)
def _(t):
    parts = [one for n in range(120) for one in (SHORT[n % 8], 0.7)]
    clip, _ = film("long talk.mp4", 0.5, *parts, size=(320, 180), fps=10)
    edited(t, clip)
    if not SPEECH.exists():
        true("the speech model was downloaded before", (KEPT / SPEECH.name).exists())
        bring(SPEECH)
    handle = win32api.OpenProcess(0x1000, False, t.app.process.pid)

    def used():
        now = win32process.GetProcessTimes(handle)
        return time.time(), (now["KernelTime"] + now["UserTime"]) / 1e7

    t.app.press("Captions", window=EDITING, kind="button")
    wait("it listens", lambda: "Listening..." in panel(t), 20)
    rates, last, end = [], used(), time.time() + 300
    while "Listening..." in panel(t):
        time.sleep(1.5)
        now = used()
        rates.append((now[1] - last[1]) / (now[0] - last[0]))
        last = now
        if time.time() > end:
            raise Fail("it still listens after 300 seconds")
    win32api.CloseHandle(handle)
    half = min(max(os.cpu_count() // 2, 1), 8)
    # The first and the last ones are only partly while it listens.
    busy = float(numpy.median(rates[1:-1] or rates))
    true(f"it uses {busy:.2f} of {os.cpu_count()} processors, and half are {half}: {[round(one, 1) for one in rates]}", half * 0.6 < busy < half + 0.6)

    first = t.app.part("Captions 1", window=EDITING)
    count = len(in_file(t, "many.srt"))
    true(f"captions: {count}", count >= 90)
    move(*first.middle)
    began, slowest = time.time(), 0.0
    for _ in range(60):
        wheel(-10)
        before = time.time()
        true("it answers", t.app.answers())
        slowest = max(slowest, time.time() - before)
        if t.app.find(f"Captions {count}", window=EDITING):
            break
    else:
        raise Fail(f"the last of {count} captions does not come: {[part.name for part in t.app.parts(EDITING) if part.name.startswith('Captions ')]}")
    true(f"after ten turns of the wheel it answers in {slowest:.2f} seconds, and the end came after {time.time() - began:.1f}", slowest < 0.4 and time.time() - began < 30)
    is_near(t.app.part(f"Captions {count}", window=EDITING).value, SHORT[119 % 8], 0.7)


# The last one, because it takes the longest: some hundred megabytes of Python packages.

@check("the graphics card option installs what it needs", "Graphics card option installs its own Python and rembg", settings=QUIET)
def _(t):
    picture, outside = scene()
    with without_models():
        # With the small model, which is there. A machine without a card takes the processor, and rembg does that itself.
        with_model(t, {"LocalExecutionProvider": 1, "LocalGpuEngine": 1})
        open_stickers(t)
        page_says(t, "The model is downloaded. Select Set up model to finish setup.")
        button = into_view(t, GET, "button")
        same("the button", button.letters, "Set up model")
        button.click()
        page_says(t, "Installing rembg packages", 90)
        end = time.time() + 540
        while not any(title.startswith("Sticker model") for title, _ in t.app.messages()):
            if time.time() > end:
                raise Fail(f"it is not installed; the settings say {t.app.text(SETTINGS)[-600:]}")
            time.sleep(2)
        says(t, "Sticker model ready", LABEL, seconds=2)
        page_says(t, READY)
        own = DATA / "rembg/runtime/gpu/Scripts/python.exe"
        where = subprocess.run([str(own), "-c", "import importlib.metadata as m, sys, rembg; print(sys.prefix, m.version('rembg'), rembg.__file__, sep='|')"], capture_output=True, text=True, timeout=120).stdout.strip().splitlines()[-1].split("|")
        same("its own Python", Path(where[0]), own.parents[1])
        true(f"its own rembg: {where}", Path(where[2]).is_relative_to(own.parents[1]))
        file = sticker(t, picture, seconds=120)
        same("rembg made it", provider_of(t, file), LABEL)
        found = opened(file)
        true(f"the ball is there: {(found[..., 3][outside < -6] > 230).mean():.1%}", (found[..., 3][outside < -6] > 230).mean() > 0.97)
        true(f"the rest is gone: {(found[..., 3][outside > 14] > 0).mean():.1%} is there", (found[..., 3][outside > 14] > 0).mean() < 0.02)
