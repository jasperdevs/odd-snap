"""The editor: every tool, colors, widths, text, picking and changing drawings, undo; then opening, saving and zoom.

The checks are those of Windows. Here the buttons have no names to read, so `Drawn` knows where they are.
"""
from base import *


def spot(left, top, right, bottom, is_on=False, is_dim=False):
    """A button that is drawn."""
    middle = (left + right) // 2, (top + bottom) // 2
    return SimpleNamespace(left=left, top=top, right=right, bottom=bottom, area=(left, top, right, bottom), middle=middle, click=lambda: click(*middle),
                           has=lambda word: is_on if word == "on" else is_dim if word == "disabled" else False)


# The middle of each, from the left or the right edge of the window.
BELOW = {"Undo": 36, "Redo": 80, "Rotate or flip": 136, "Resize": 180, "Add a picture": 224}
AT_THE_END = {"Pin on top": 0, "Save as PDF": 44, "Print": 88, "Copy": 132}


def drawn_button(self, *names):
    x_, y, w, h = self.client
    name = names[0]
    if name in EDITOR_TOOLS:
        # The chosen one has another color beside its icon than most.
        beside = {one: color_at(x_ + w // 2 + at - 14, y + 38) for one, at in EDITOR_TOOLS.items()}
        usual = max(beside.values(), key=list(beside.values()).count)
        middle = x_ + w // 2 + EDITOR_TOOLS[name]
        return spot(middle - 18, y + 20, middle + 18, y + 56, is_on=not is_near(beside[name], usual, 4))
    top, bottom = y + h - 48, y + h - 16
    if name in BELOW:
        middle = x_ + BELOW[name]
        seen = pixels(screen((middle - 11, top + 5, middle + 11, bottom - 5)))
        return spot(middle - 20, top, middle + 20, bottom, is_dim=abs(seen - pixels(screen((x_ + 2, top, x_ + 3, top + 1)))[0, 0]).max() < 130)
    if name == "Save":
        return spot(x_ + w - 16 - 96, top, x_ + w - 16, bottom)
    if name in AT_THE_END:
        end = x_ + w - 16 - 96
        # A file that was opened can also be saved as a new one.
        words_there = find_words("Save as new", words((end - 180, top, end, bottom)))
        end = words_there[0] - 12 if words_there else end
        middle = end - 36 - AT_THE_END[name]
        return spot(middle - 20, top, middle + 20, bottom)
    raise Fail(f"where {name} is, is not known here")


def drawn_press(self, *names):
    part = self.button(*names)
    part.click()
    time.sleep(0.25)
    return part


def file_window(t, path, seconds=10):
    dialog = file_dialog(t, seconds)
    if path is None:
        keys("enter")
        wait("the window for a file is gone", lambda: dialog.handle not in [one.handle for one in t.app.windows()], seconds)
    else:
        answer_file(t, path, dialog)
    time.sleep(0.4)


FIRST = [
    "the letters of the tools", "own shortcuts for tools", "another tool ends typing", "what stays picked with another tool", "Enter while drawing",
    "right click while capturing", "the lens for drawing", "no lens for drawing", "dragging through the colors", "saved colors", "using and removing a saved color",
    "another color for a drawing", "the color of what is picked", "four widths", "fill and hand-drawn", "the shadow button", "changing width, fill and hand-drawn later",
    "while drawing and after", "what a new user starts with", "too short to keep", "steps of 45 degrees", "the arrow", "the curved arrow", "shapes", "hand-drawn",
    "the same wobble", "free lines", "smooth lines", "highlights", "blur", "two blurs", "black out", "nothing shows what is blacked out", "spotlights", "the eraser",
    "cut out a level band", "cut out an upright band", "drawings and a cut", "a cut while capturing", "the ruler", "the magnifier", "the color of a step number",
    "step numbers", "empty text", "ending a text", "the caret and the mouse", "changing a text", "the frame around a text", "the shadow of text", "a box and the outline",
    "how near is near enough", "which tools pick what", "what does not stay picked", "a new drawing stays picked", "moving", "the ends of a line", "corners",
    "corners of steps, emojis and glasses", "turning", "what can't be turned", "undo and redo", "two hundred steps",
]
SECOND = [
    "the editor after each capture", "the same picture again", "a picture from a file window", "a copied picture", "a picture that is none", "where the window opens",
    "a large picture", "a picture with drawings", "Esc in the editor", "Copy", "PDF", "Save and Save as new", "saving fails",
    "the original with something blacked out", "the wheel", "moving the picture", "drawings when the picture is turned", "a file on top", "a picture beside",
    "beside a very wide picture", "drawings are not kept", "a picture on top after opening again", "files that others changed", "drawings from the capture screen",
    "a glass that looks outside",
]
first = borrow("editor", FIRST)
first.Editor.button, first.Editor.press = drawn_button, drawn_press
first.to_front = to_front
first.STANDARD["TextFontFamily"] = "DejaVu Sans"
second = borrow("editor2", SECOND, to_front=to_front, file_window=file_window, work_area=lambda: (0, 0, W, H))
# Without what other checks left: drawings are found by what is in the file, and theirs is the same.
next(one for one in CHECKS if one.name == "drawings are not kept").fresh = True


@check("turning and flipping with the keys and the menu", "Rotate right (Ctrl+R) (Capture/RegionOverlayForm.EditorImage", "Rotate left (Ctrl+Shift+R)", "Flip sideways", "Flip upside down",
       settings=first.DEFAULTS)
def _(t):
    picture = first.field()
    was = pixels(picture)
    e = first.opened(t, picture)

    def flip(name):
        e.press("Rotate or flip")
        t.app.choose(name)

    for what, act, wanted in (
        ("right", lambda: keys("ctrl+r"), numpy.rot90(was, -1)), ("left", lambda: keys("ctrl+shift+r"), numpy.rot90(was, 1)),
        ("sideways", lambda: flip("Flip sideways"), was[:, ::-1]), ("upside down", lambda: flip("Flip upside down"), was[::-1]),
    ):
        act()
        time.sleep(0.3)
        found = second.whole(e)
        true(what, found.shape == wanted.shape and (found == wanted).all())
        keys("ctrl+z")
        time.sleep(0.2)
    true("undo takes it back", (second.whole(e) == was).all())


@check("closing with changes asks first", "Changes also count drawings, crop, turn and background", settings=first.DEFAULTS)
def _(t):
    file = second.first_file(t)
    e = first.opened_file(t, file)
    look_now(e.handle).close()
    wait("without a change it just closes", e.is_gone)
    before = file.read_bytes()
    for what, act in (("a drawing", lambda: (keys("l"), e.draw(60, 60, 200, 60), keys("esc"))), ("a turn", lambda: keys("ctrl+r")),
                      ("a crop", lambda: (keys("c"), e.draw(60, 60, 300, 200), keys("enter")))):
        e = first.opened_file(t, file)
        act()
        time.sleep(0.3)
        look_now(e.handle).close()
        t.app.window("Discard changes?")
        t.app.press("Cancel", window="Discard changes?")
        t.app.no_window("Discard changes?")
        true(f"{what}: Cancel keeps it open", not e.is_gone())
        look_now(e.handle).close()
        t.app.press("Discard", window="Discard changes?")
        wait("the editor closes", e.is_gone)
    same("the file", file.read_bytes(), before)
