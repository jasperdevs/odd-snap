"""Every language of the app: choosing it, the lists of languages, from right to left, and long words in small windows."""
import importlib.util

import base
from base import *


def tools_of(part):
    """The helpers of another part, without its checks. Under a name of its own, so it stays what it is for `run.py`."""
    before, files = len(CHECKS), dict(sys.modules)
    name = f"helpers_of_{part}"
    spec = importlib.util.spec_from_file_location(name, Path(__file__).with_name(f"part_{part}.py"))
    module = importlib.util.module_from_spec(spec)
    try:
        spec.loader.exec_module(module)
    finally:
        del CHECKS[before:]
        for one in [one for one in sys.modules if one.startswith("part_") and one not in files]:
            del sys.modules[one]
    return module


S = tools_of("more_settings")
SWITCH, BUTTON, EDIT, TEXT, ANY, PAGE_NAMES = S.SWITCH, S.BUTTON, S.EDIT, S.TEXT, S.ANY, S.PAGE_NAMES
begin, is_saved, saved, client, write, mine = S.begin, S.is_saved, S.saved, S.client, S.write, S.mine
LANGUAGES, FROM_RIGHT, translated = S.second.LANGUAGES, S.second.FROM_RIGHT, S.second.translated


def the_window(t, seconds=15):
    """The settings, in any language."""
    titles = {translated(code, SETTINGS) for code, *_ in LANGUAGES} | {SETTINGS}
    return wait("the window with the settings", lambda: [window for window in t.app.windows() if window.title in titles], seconds)[0]


@functools.cache
def names_of_pages():
    return {translated(code, name) for code, *_ in LANGUAGES for name in PAGE_NAMES}


def pages_in(t):
    """The names in the menu, and the side it is on."""
    window = the_window(t)
    left, top, right, _ = client(window.handle)
    parts = S.named(t.app.parts(window.title))
    size = saved(t, "UiScale") or 1
    lines = [part for part in parts if part.kind == "label" and part.is_shown and part.top > top + 60 * size and part.bottom - part.top < 40 * size]
    # Ten in one column, all as wide. The page beside it can have as many below each other, but not with names of pages. Long
    # words make the menu wider.
    columns = {}
    for part in lines:
        side = "left" if part.left + part.right < left + right else "right"
        columns.setdefault((side, part.left, part.right), []).append(part)
    (side, *_), found = max(columns.items(), key=lambda one: sum(part.name in names_of_pages() for part in one[1]), default=(("left",), []))
    # The name of the app and its version are below.
    return [part.name for part in sorted(found, key=lambda part: part.top) if part.name != "OddSnap" and not re.fullmatch(r"v\d+\..*", part.name)], side, parts


def is_in_language(t, code):
    names = [translated(code, name) for name in PAGE_NAMES]
    side = "right" if code in FROM_RIGHT else "left"
    end = time.time() + 6
    while True:
        found, where, parts = pages_in(t)
        if found == names and where == side:
            return parts
        if time.time() > end:
            raise Fail(f"the menu in {code}: {found} on the {where}, not {names} on the {side}")
        time.sleep(0.1)


def open_list(t, parts, name):
    button = next((part for part in parts if part.name == name and part.kind == "button" and part.is_shown), None)
    true(f"{name} is on the page", button)
    button.click()
    time.sleep(0.4)


def pick_language(t, parts, now, text):
    """Opens the list of languages, types this and takes the first."""
    open_list(t, parts, translated(now, "Interface language"))
    # The other letters are enough where one is not on every keyboard.
    write(text.split(" Bokm")[0])
    time.sleep(0.4)
    keys("enter")


def small_window(t, pane):
    """How it works, to the right of the settings."""
    window = S.how_it_works(t, pane)
    # Wide enough for the menu and the page in every language: with less room one of them goes away.
    resize(pane.handle, 20, 20, 1180, look_now(pane.handle).size[1])
    return window


NAMES = {
    "bg": "Bulgarian (bg)", "ca": "Catalan (ca)", "cs": "Czech (cs)", "da": "Danish (da)", "el": "Greek (el)", "es": "Spanish (es)", "et": "Estonian (et)", "fi": "Finnish (fi)", "fr": "French (fr)", "he": "Hebrew (he), right to left",
    "hi": "Hindi (hi)", "hr": "Croatian (hr)", "hu": "Hungarian (hu)", "id": "Indonesian (id)", "it": "Italian (it)", "ja": "Japanese (ja)", "ko": "Korean (ko)", "lt": "Lithuanian (lt)", "lv": "Latvian (lv)", "ms": "Malay (ms)",
    "nb": "Norwegian Bokmal (nb)", "nl": "Dutch (nl)", "pl": "Polish (pl)", "pt-BR": "Portuguese, Brazil (pt-BR)", "pt-PT": "Portuguese, Portugal (pt-PT)", "ro": "Romanian (ro)", "ru": "Russian (ru)", "sk": "Slovak (sk)", "sl": "Slovenian (sl)",
    "sr-Latn": "Serbian, Latin letters (sr-Latn)", "sv": "Swedish (sv)", "th": "Thai (th)", "tr": "Turkish (tr)", "uk": "Ukrainian (uk)", "vi": "Vietnamese (vi)", "zh-Hans": "Chinese, simplified (zh-Hans)", "zh-Hant": "Chinese, traditional (zh-Hant)",
    "ar": "Arabic (ar), right to left", "de": "German (de)",
}

for _n, _start in enumerate(range(1, len(LANGUAGES), 13)):
    _some = LANGUAGES[_start:_start + 13]

    @mine(f"every language in open windows, {_n + 1}: {_some[0][1]} to {_some[-1][1]}", "Interface language: Auto or one of 40 languages, default Auto", "A new language shows at once in all open windows", *(NAMES[code] for code, *_ in _some))
    def _(t, some=_some):
        begin(t, {"InterfaceLanguage": "auto"})
        pane = S.Pane(t, "About", large=False)
        small = small_window(t, pane)
        pane.go("General")
        pane.shows(pane.see("Interface language", BUTTON), "Auto (system language)")
        parts, now = pane.all, "en"
        for code, english, own in some:
            pick_language(t, parts, now, english)
            is_saved(t, "InterfaceLanguage", code)
            wait(f"the title of the settings in {code}", lambda: the_window(t).title == translated(code, SETTINGS), 4)
            parts, now = is_in_language(t, code), code
            wait(f"the title of the other window in {code}", lambda: look_now(small.handle).title == translated(code, "How it works"), 4)
        t.app.restart()
        t.app.run("settings")
        is_in_language(t, now)


@mine("English and Auto on an English system", "English (en)", "Choosing English on an English system is saved as Auto", "Going back to Auto brings back the system language", settings={"InterfaceLanguage": "fr"})
def _(t):
    t.app.run("settings")
    parts = is_in_language(t, "fr")
    for now, text, kept, then in (("fr", "English", "auto", "en"), ("en", "German", "de", "de"), ("de", "Auto", "auto", "en")):
        pick_language(t, parts, now, text)
        is_saved(t, "InterfaceLanguage", kept)
        parts = is_in_language(t, then)


@mine("the language of the system", "Auto uses the system language: exact match first, then the main language", "Auto with a language OddSnap does not have becomes English", settings={"InterfaceLanguage": "auto"})
def _(t):
    for system, wanted in (("pt_PT.UTF-8", "pt-PT"), ("de_AT.UTF-8", "de"), ("is_IS.UTF-8", "en"), ("he_IL.UTF-8", "he")):
        t.app.stop()
        t.app.launch(LANG=system, LC_ALL=system, LANGUAGE="")
        t.app.run("settings")
        is_in_language(t, wanted)


def shown_items(t, before):
    """What the open list has."""
    return [part for part in t.app.parts(SETTINGS) if part.kind == "label" and part.is_shown and part.path not in before]


@mine("what the list of languages has", "English is first in the list, the rest by English name", "Each language is shown in English and in its own words", "Typing in a language list filters it")
def _(t):
    begin(t)
    pane = S.Pane(t, "General")
    pane.see("Interface language", BUTTON)
    before = {part.path for part in pane.read()}
    wanted = ["Auto (system language)", "English", *(f"{english} - {own}" for _, english, own in LANGUAGES[1:])]
    pane.visible("Interface language", BUTTON).click()
    time.sleep(0.6)
    # Whether English has its own name twice does not matter.
    same("the list", [part.name.replace("English - English", "English") for part in shown_items(t, before)], wanted)
    for text, names in (("portu", ["Portuguese (Brazil) - Portugu\u00eas (Brasil)", "Portuguese (Portugal) - Portugu\u00eas (Portugal)"]), ("\u05e2\u05d1\u05e8", ["Hebrew - \u05e2\u05d1\u05e8\u05d9\u05ea"]), ("qqq", ["No languages match that filter."])):
        keys("esc")
        time.sleep(0.4)
        pane.see("Interface language", BUTTON).click()
        time.sleep(0.4)
        write(text)
        time.sleep(0.6)
        same(f"what is left for {text!r}", [part.name for part in shown_items(t, before)], names)
    keys("enter")
    time.sleep(0.5)
    true("Enter without a match changes nothing", saved(t, "InterfaceLanguage") in ("en", "auto"))


S.lend("settings2", ("the lists of languages for text", "other codes of languages in the file"), with_part=S.first, **S.COMMON | dict(is_in_language=is_in_language, pages_in=pages_in, the_window=the_window))


@mine("nothing says Windows", "Texts say \"the system\" or Linux instead of Windows on Linux", "Some texts have their own Mac or Linux version in every language")
def _(t):
    for code, own in (("en", "Show in the app menu"), ("de", None), ("fr", None)):
        begin(t, {"InterfaceLanguage": code})
        t.app.run("settings")
        all_words = []
        for page in PAGE_NAMES:
            parts = is_in_language(t, code)
            # The one in the menu: it is the first with this name below the title bar.
            top = client(the_window(t).handle)[1]
            next(part for part in parts if part.name == translated(code, page) and TEXT(part) and part.top > top + 60 and part.is_shown).click()
            time.sleep(0.6)
            all_words += [part.name for part in t.app.parts(the_window(t).title) if part.name]
        # A choice for what is found on the screen: windows of programs.
        wrong = sorted({text for text in all_words if re.search(r"\bWindows\b|\bExplorer\b", text) and text != "Windows only"})
        true(f"{code} speaks of Windows: {wrong}", not wrong)
        if own:
            true(f"{own} is there", own in all_words)
        else:
            true(f"the English text is not there in {code}", "Show in the app menu" not in all_words)


@mine("the whole window from right to left", "Arabic and Hebrew turn the whole window around (Services/LocalizationService.cs", "Arabic and Hebrew turn the whole window around (OddSnap.Toolkit")
def _(t):
    for code in ("ar", "he"):
        begin(t, {"InterfaceLanguage": code})
        t.app.run("settings")
        window = the_window(t)
        to_front(window.handle)
        parts = is_in_language(t, code)
        left, top, right, bottom = client(window.handle)
        title = next(part for part in parts if TEXT(part) and part.name == translated(code, "General") and part.is_shown and part.top < top + 60)
        true(f"the title is over the page, left of the menu: {title.area}", title.right < right - 220)
        name = translated(code, "Disable animations")
        switch = next(part for part in parts if part.name == name and SWITCH(part) and part.is_shown)
        label = next(part for part in parts if part.name == name and TEXT(part) and part.is_shown)
        true(f"{code}: the switch is left of its name", switch.right < label.left)
        same("the switch", switch.has("on"), True)
        switch.click()
        is_saved(t, "DisableAnimations", False)


@check("pictures from right to left", "Pictures and codes are not turned", fresh=True)
def _(t):
    # Red at the left and blue at the right, also where everything else is turned around.
    H = tools_of("more_history")
    picture = Image.new("RGB", (640, 400), (230, 20, 20))
    picture.paste((20, 20, 230), (320, 0, 640, 400))
    file = io.BytesIO()
    picture.save(file, "PNG")
    sides = {}
    for code in ("en", "ar"):
        H.begin(t, H.shot("two sides.png", data=file.getvalue()), more={"InterfaceLanguage": code})
        t.app.run("history")
        window = the_window(t)
        to_front(window.handle)
        find = lambda: next((part for part in t.app.parts(window.title) if part.is_shown and part.name.endswith("two sides.png") and part.bottom - part.top > 80), None)
        card = wait("the card", find, 12)

        def colors():
            seen = pixels(screen(card.area)).astype(int)
            red, blue = seen[..., 0] - seen[..., 2] > 120, seen[..., 2] - seen[..., 0] > 120
            return red.sum() > 500 and blue.sum() > 500 and (numpy.nonzero(red)[1].mean(), numpy.nonzero(blue)[1].mean())

        red, blue = wait("its picture", colors, 10)
        true(f"{code}: red at {red:.0f} is left of blue at {blue:.0f}", red + 40 < blue)
        sides[code] = card.left + card.right < sum(client(window.handle)[::2]) + 240 * (1 if code == "en" else -1)
    same("on which side the card is", sides, {"en": True, "ar": False})


@mine("the arrows in a field from right to left", "In text fields the arrows follow the reading direction")
def _(t):
    for code, text, back, wanted in (("en", "abc", "left", "abdc"), ("he", "\u05d0\u05d1\u05d2", "right", "\u05d0\u05d1d\u05d2")):
        begin(t, {"InterfaceLanguage": code})
        t.app.run("settings")
        window = the_window(t)
        to_front(window.handle)
        is_in_language(t, code)
        field = lambda: next((part for part in t.app.parts(window.title) if part.name == translated(code, "Search settings") and EDIT(part) and part.is_shown), None)
        wait("the search", field).click()
        write(text)
        wait("what was typed", lambda: field().value == text, 3)
        keys(back)
        write("d")
        time.sleep(0.4)
        same(f"in {code}, after {back}", field().value, wanted)


@mine("a list from right to left", "Lists open from the right edge")
def _(t):
    edges = {}
    for code in ("en", "he"):
        begin(t, {"InterfaceLanguage": code})
        t.app.run("settings")
        window = the_window(t)
        to_front(window.handle)
        parts = is_in_language(t, code)
        before = {one.handle for one in t.app.windows()}
        name = translated(code, "Interface language")
        button = next((part for part in parts if part.name == name and part.kind == "button" and part.is_shown), None)
        open_list(t, parts, name)
        wait("the list", lambda: any(one.handle not in before for one in t.app.windows()), 4)
        time.sleep(0.5)
        # What is drawn of it. Its window has room for a shadow around.
        shown = next(one for one in t.app.windows() if one.handle not in before)
        rows = [part for part in t.app.parts(window.title) if part.is_row and part.is_shown and part.area[2] > part.area[0]]
        left, _top, right, _bottom = shown.area
        edges[code] = left - button.left, right - button.right
        print("      list", shown.area, "button", button.area, "rows", [row.area for row in rows[:2]])
        keys("esc")
        time.sleep(0.4)
    # The same room at the side where it begins, turned around.
    true(f"left and right of the button: {edges}", abs(edges["en"][0] + edges["he"][1]) <= 6)


# Long words

def crowded(t, window):
    """Controls that lie over each other or stick out of the window. GTK tells where a control is without what is around its
    inside, so up to 16 dots to the side are no mistake."""
    left, top, right, _ = client(window.handle)
    parts = [part for part in t.app.parts(window.title) if part.is_shown and part.name and part.top > top + 60 and part.kind in ("label", "heading", "button", "switch", "combo box", "slider", "text", "entry", "text box", "password text", "spin button")]
    wrong = [f"{part} sticks out" for part in parts if part.left < left - 1 or part.right > right + 16]
    for n, one in enumerate(parts):
        for other in parts[n + 1:]:
            w, h = min(one.right, other.right) - max(one.left, other.left), min(one.bottom, other.bottom) - max(one.top, other.top)
            inside = any(a.left >= b.left - 16 and a.right <= b.right + 16 and a.top >= b.top - 8 and a.bottom <= b.bottom + 8 for a, b in ((one, other), (other, one)))
            if w > 16 and h > 8 and not inside:
                wrong.append(f"{one} is over {other}")
    return wrong


for _code, _scale in (("de", 1.0), ("ar", 1.0), ("de", 1.4)):
    @mine(f"no words over others in a small window: {_code} at {_scale:.0%}", settings={"InterfaceLanguage": _code, "UiScale": _scale})
    def _(t, code=_code, scale=_scale):
        t.app.run("settings")
        window = the_window(t)
        to_front(window.handle)
        for page in ("Capture", "Previews", "Uploads", "General"):
            # Big enough again for the whole menu.
            resize(window.handle, 20, 20, round(800 * scale), min(round(640 * scale), H - 60))
            time.sleep(0.6)
            parts = is_in_language(t, code)
            top = client(window.handle)[1]
            next(part for part in parts if part.name == translated(code, page) and TEXT(part) and part.top > top + 60 and part.is_shown).click()
            time.sleep(0.6)
            resize(window.handle, 20, 20, round(500 * scale), round(440 * scale))
            time.sleep(0.8)
            left, top, right, bottom = client(window.handle)
            for _ in range(6):
                wrong = crowded(t, window)
                true(f"{page} in {code}: {wrong[:4]}", not wrong)
                move((left + right) // 2 if code != "ar" else left + 8, bottom - 6)
                wheel(-4)
                time.sleep(0.4)
