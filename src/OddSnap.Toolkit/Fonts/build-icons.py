"""Makes Icons.ttf: the icons that the app uses from Windows' own icon font, drawn from Microsoft's
Fluent System Icons (MIT licence, see LICENSE-FluentSystemIcons.txt), at the same places in the font.

    python build-icons.py <folder with FluentSystemIcons-Regular.ttf and FluentSystemIcons-Filled.ttf>

An icon that is new in the app needs a line here, and the font made again. A test checks that none is missing.
"""
import os
import sys
from fontTools import subset
from fontTools.misc.transform import Transform
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont

# Windows' own icons fill their square. These leave a margin, and would look smaller than there.
SIZE = 1.2
# From here on the app names them, in SymbolRegular (Buttons.cs), and Windows shows these very same ones.
NAMED = 0xF501

ICONS = {
    0xE1D1: "arrow_up_right_20", 0xE1D9: "arrow_maximize_20",
    0xE700: "navigation_24", 0xE706: "brightness_high_20", 0xE70D: "chevron_down_20", 0xE70F: "edit_20", 0xE710: "add_20",
    0xE711: "dismiss_20", 0xE712: "more_horizontal_24", 0xE713: "settings_20", 0xE714: "video_20", 0xE718: "pin_20",
    0xE720: "mic_20", 0xE721: "search_20", 0xE722: "camera_20", 0xE72A: "arrow_right_20", 0xE72E: "lock_closed_20",
    0xE734: "star_20", 0xE735: "star_20_filled", 0xE737: "window_20", 0xE738: "subtract_20", 0xE73E: "checkmark_20",
    0xE73F: "arrow_minimize_20", 0xE740: "arrow_maximize_20", 0xE74D: "delete_20", 0xE74E: "save_20", 0xE74F: "speaker_mute_20",
    0xE765: "keyboard_20", 0xE767: "speaker_2_20", 0xE768: "play_20", 0xE76E: "emoji_20", 0xE76F: "re_order_20",
    0xE777: "arrow_counterclockwise_20", 0xE789: "megaphone_20", 0xE790: "color_20", 0xE7A8: "crop_20", 0xE7AD: "arrow_rotate_clockwise_20",
    0xE7BA: "warning_20", 0xE7C4: "slide_multiple_20", 0xE7E8: "power_20", 0xE7F0: "closed_caption_20", 0xE7F4: "desktop_20",
    0xE80A: "table_20", 0xE81C: "history_20", 0xE838: "folder_open_20", 0xE840: "pin_20", 0xE890: "eye_20",
    0xE895: "arrow_sync_20", 0xE896: "arrow_download_20", 0xE898: "arrow_upload_20", 0xE8A0: "panel_right_expand_20",
    0xE8A1: "content_view_20", 0xE8A5: "document_20", 0xE8A7: "open_20", 0xE8AB: "arrow_swap_20", 0xE8AC: "rename_a_20",
    0xE8B0: "cursor_20", 0xE8B7: "folder_20", 0xE8B9: "image_multiple_20", 0xE8BB: "dismiss_20", 0xE8C1: "local_language_20",
    0xE8C6: "cut_20", 0xE8C8: "copy_20", 0xE8CB: "arrow_sort_20", 0xE8D2: "text_font_20", 0xE8D7: "key_20",
    0xE8DB: "text_italic_20", 0xE8DD: "text_bold_20", 0xE8F4: "folder_add_20", 0xE8FD: "text_bullet_list_20",
    0xE90F: "wrench_20", 0xE916: "timer_20", 0xE91B: "image_20", 0xE921: "subtract_20", 0xE922: "maximize_20",
    0xE923: "square_multiple_20", 0xE943: "braces_20", 0xE945: "flash_20", 0xE946: "info_20", 0xE950: "developer_board_20",
    0xE962: "cursor_click_20", 0xE964: "ram_20", 0xE9A6: "full_screen_maximize_20", 0xE9D2: "data_area_20",
    0xE9D5: "task_list_ltr_20", 0xE9E9: "options_20", 0xE9F9: "document_data_20", 0xEA8F: "alert_20",
    0xEB90: "dismiss_circle_20_filled", 0xEBE8: "bug_20", 0xF2B7: "local_language_20",
    0xF501: "arrow_minimize_20", 0xF502: "arrow_redo_20", 0xF503: "arrow_undo_20", 0xF504: "closed_caption_20",
    0xF505: "delete_20", 0xF506: "eraser_20", 0xF507: "paint_brush_20", 0xF508: "pause_20", 0xF509: "play_16",
    0xF50A: "play_20", 0xF50B: "search_16", 0xF50C: "split_vertical_20", 0xF50D: "top_speed_20", 0xF50E: "zoom_fit_20",
}


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    font = TTFont(os.path.join(sys.argv[1], "FluentSystemIcons-Regular.ttf"))
    filled = TTFont(os.path.join(sys.argv[1], "FluentSystemIcons-Filled.ttf"))
    outlines = {name: code for code, name in font.getBestCmap().items()}
    filled_outlines = set(filled.getBestCmap().values())
    # A filled one takes the place of the outline of the same icon, under a name that is free. So does one that keeps
    # its size, because Windows' own icons may use it as well.
    wanted, replaced = {}, {}
    spare = iter(name for name in outlines if "_48_" in name)
    for code, name in ICONS.items():
        full = f"ic_fluent_{name}" if name.endswith("_filled") else f"ic_fluent_{name}_regular"
        if full in filled_outlines or code >= NAMED:
            replaced[place := next(spare)] = full
            full = place
        wanted[code] = full
    missing = sorted({name for name in [*wanted.values(), *replaced.values()] if name not in outlines and name not in filled_outlines})
    if missing:
        sys.exit("The font has no " + ", ".join(missing))

    for place, full in replaced.items():
        source = filled if full in filled_outlines else font
        font["glyf"][place] = source["glyf"][full]
        font["hmtx"][place] = source["hmtx"][full]

    options = subset.Options()
    options.glyph_names = False
    options.layout_features = []
    options.notdef_outline = True
    options.name_IDs = []
    worker = subset.Subsetter(options)
    worker.populate(unicodes=[outlines[name] for name in wanted.values()])
    worker.subset(font)
    for table in font["cmap"].tables:
        table.cmap = dict(wanted) if table.isUnicode() else {}
    glyphs, middle = font.getGlyphSet(), font["head"].unitsPerEm / 2
    height = (font["hhea"].ascent + font["hhea"].descent) / 2
    larger = {}
    for name in {name for code, name in wanted.items() if code < NAMED}:
        pen = TTGlyphPen(None)
        glyphs[name].draw(TransformPen(pen, Transform().translate(middle, height).scale(SIZE).translate(-middle, -height)))
        larger[name] = pen.glyph()
    for name, glyph in larger.items():
        glyph.recalcBounds(font["glyf"])
        font["glyf"][name] = glyph
        font["hmtx"][name] = (font["hmtx"][name][0], glyph.xMin)
    # Without the space on their left in this table too, they would start at the edge of their square.
    for name in {name for code, name in wanted.items() if code >= NAMED}:
        font["hmtx"][name] = (font["hmtx"][name][0], font["glyf"][name].xMin)
    # Lines that are as high as the icons, or these would not be in the middle of a button everywhere.
    font["hhea"].lineGap = font["OS/2"].sTypoLineGap = font["OS/2"].usWinDescent = 0
    font["OS/2"].usWinAscent = font["hhea"].ascent
    family = "OddSnap Icons"
    for name_id, text in {1: family, 2: "Regular", 3: family, 4: family, 6: "OddSnapIcons", 13: "MIT, from Microsoft's Fluent System Icons"}.items():
        font["name"].setName(text, name_id, 3, 1, 0x409)
    target = os.path.join(here, "Icons.ttf")
    font.save(target)
    print(f"{len(wanted)} icons, {os.path.getsize(target)} bytes, {font['head'].unitsPerEm} units, from {font['hhea'].ascent} to {font['hhea'].descent}")


main()
