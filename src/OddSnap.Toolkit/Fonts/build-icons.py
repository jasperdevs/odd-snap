"""Makes Icons.ttf: the icons that the app uses from Windows' own icon font, drawn from Microsoft's
Fluent System Icons (MIT licence, see LICENSE-FluentSystemIcons.txt), at the same places in the font.

    python build-icons.py <folder with FluentSystemIcons-Regular.ttf and FluentSystemIcons-Filled.ttf>

An icon that is new in the app needs a line here, and the font made again. A test checks that none is missing.
"""
import os
import sys
from fontTools import subset
from fontTools.ttLib import TTFont

ICONS = {
    0xE1D1: "add_20", 0xE1D9: "center_horizontal_20",
    0xE700: "navigation_24", 0xE706: "brightness_high_20", 0xE70D: "chevron_down_20", 0xE70F: "edit_20", 0xE710: "add_20",
    0xE711: "dismiss_20", 0xE712: "more_horizontal_24", 0xE713: "settings_20", 0xE714: "video_20", 0xE718: "pin_20",
    0xE720: "mic_20", 0xE721: "search_20", 0xE722: "camera_20", 0xE72A: "arrow_right_20", 0xE72E: "lock_closed_20",
    0xE734: "star_20", 0xE735: "star_20_filled", 0xE737: "window_20", 0xE738: "subtract_20", 0xE73E: "checkmark_20",
    0xE73F: "arrow_minimize_20", 0xE740: "arrow_maximize_20", 0xE74D: "delete_20", 0xE74E: "save_20", 0xE74F: "speaker_mute_20",
    0xE765: "keyboard_20", 0xE767: "speaker_2_20", 0xE768: "play_20", 0xE76E: "emoji_20", 0xE76F: "re_order_dots_horizontal_20",
    0xE777: "arrow_reset_20", 0xE789: "gift_20", 0xE790: "color_20", 0xE7A8: "crop_20", 0xE7AD: "arrow_rotate_clockwise_20",
    0xE7BA: "warning_20", 0xE7C4: "task_list_square_ltr_20", 0xE7E8: "power_20", 0xE7F0: "closed_caption_20", 0xE7F4: "desktop_20",
    0xE80A: "grid_20", 0xE81C: "history_20", 0xE838: "folder_open_20", 0xE840: "pin_20_filled", 0xE890: "eye_20",
    0xE895: "arrow_sync_20", 0xE896: "arrow_download_20", 0xE898: "arrow_upload_20", 0xE8A0: "panel_right_20",
    0xE8A1: "panel_left_20", 0xE8A5: "document_20", 0xE8A7: "open_20", 0xE8AB: "arrow_swap_20", 0xE8AC: "rename_20",
    0xE8B0: "cursor_20", 0xE8B7: "folder_20", 0xE8B9: "image_20", 0xE8BB: "dismiss_20", 0xE8C1: "translate_20",
    0xE8C6: "cut_20", 0xE8C8: "copy_20", 0xE8CB: "arrow_sort_20", 0xE8D2: "text_font_20", 0xE8D7: "key_20",
    0xE8DB: "text_italic_20", 0xE8DD: "text_bold_20", 0xE8F4: "folder_add_20", 0xE8FD: "text_bullet_list_20",
    0xE90F: "wrench_20", 0xE916: "timer_20", 0xE91B: "image_20", 0xE921: "subtract_20", 0xE922: "maximize_20",
    0xE923: "square_multiple_20", 0xE943: "code_20", 0xE945: "flash_20", 0xE946: "info_20", 0xE950: "developer_board_20",
    0xE962: "cursor_click_20", 0xE964: "developer_board_20", 0xE9A6: "square_hint_20", 0xE9D2: "data_area_20",
    0xE9D5: "clipboard_task_list_ltr_20", 0xE9E9: "options_20", 0xE9F9: "document_text_20", 0xEA8F: "alert_20",
    0xEB90: "error_circle_20", 0xEBE8: "bug_20", 0xF2B7: "local_language_20",
    # The app names these, in SymbolRegular (Buttons.cs).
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
    # A filled one takes the place of the outline of the same icon, under a name that is free.
    wanted, replaced = {}, {}
    spare = iter(name for name in outlines if "_48_" in name)
    for code, name in ICONS.items():
        full = f"ic_fluent_{name}" if name.endswith("_filled") else f"ic_fluent_{name}_regular"
        if full in filled_outlines:
            replaced[place := next(spare)] = full
            full = place
        wanted[code] = full
    missing = sorted({name for name in wanted.values() if name not in outlines})
    if missing:
        sys.exit("The font has no " + ", ".join(missing))

    for place, full in replaced.items():
        font["glyf"][place] = filled["glyf"][full]
        font["hmtx"][place] = filled["hmtx"][full]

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
    family = "OddSnap Icons"
    for name_id, text in {1: family, 2: "Regular", 3: family, 4: family, 6: "OddSnapIcons", 13: "MIT, from Microsoft's Fluent System Icons"}.items():
        font["name"].setName(text, name_id, 3, 1, 0x409)
    target = os.path.join(here, "Icons.ttf")
    font.save(target)
    print(f"{len(wanted)} icons, {os.path.getsize(target)} bytes, {font['head'].unitsPerEm} units, from {font['hhea'].ascent} to {font['hhea'].descent}")


main()
