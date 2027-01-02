//! What Apple calls the icons. All of them are in macOS 13.

/// For a character of the icon font of Windows, as the pages have them.
pub fn of_glyph(glyph: char) -> &'static str {
    match glyph {
        '\u{e1d1}' => "scope",
        '\u{e1d9}' => "aspectratio",
        '\u{e70f}' => "pencil",
        '\u{e711}' => "xmark",
        '\u{e712}' => "ellipsis",
        '\u{e713}' => "gearshape",
        '\u{e714}' => "video",
        '\u{e720}' => "mic",
        '\u{e721}' => "magnifyingglass",
        '\u{e722}' => "camera",
        '\u{e72e}' => "lock",
        '\u{e737}' => "macwindow",
        '\u{e73f}' => "arrow.down.right.and.arrow.up.left",
        '\u{e740}' | '\u{e9a6}' => "arrow.up.left.and.arrow.down.right",
        '\u{e74d}' => "trash",
        '\u{e74e}' => "square.and.arrow.down",
        '\u{e74f}' => "speaker.slash",
        '\u{e765}' => "keyboard",
        '\u{e767}' => "speaker.wave.2",
        '\u{e768}' => "play",
        // The smile is the page of the stickers, and here it is like the tool that makes them.
        '\u{e76e}' => "person.and.background.dotted",
        '\u{e777}' => "arrow.counterclockwise",
        '\u{e789}' => "megaphone",
        '\u{e790}' => "paintpalette",
        '\u{e7a8}' => "crop",
        '\u{e7ad}' => "arrow.clockwise",
        '\u{e7c4}' => "rectangle.stack",
        '\u{e7e8}' => "power",
        '\u{e7f0}' => "captions.bubble",
        '\u{e7f4}' => "display",
        '\u{e80a}' => "tablecells",
        '\u{e81c}' => "clock.arrow.circlepath",
        '\u{e840}' => "pin",
        '\u{e890}' => "eye",
        '\u{e895}' => "arrow.triangle.2.circlepath",
        '\u{e896}' => "arrow.down.to.line",
        '\u{e898}' => "arrow.up.to.line",
        '\u{e8a0}' => "sidebar.right",
        '\u{e8a1}' => "doc.richtext",
        '\u{e8a5}' => "doc",
        '\u{e8a7}' => "arrow.up.right.square",
        '\u{e8ab}' => "arrow.left.arrow.right",
        '\u{e8ac}' => "character.cursor.ibeam",
        '\u{e8b0}' => "cursorarrow",
        '\u{e8b7}' => "folder",
        '\u{e8b9}' => "photo.on.rectangle",
        '\u{e8c1}' => "globe",
        '\u{e8c6}' => "scissors",
        '\u{e8c8}' => "doc.on.doc",
        '\u{e8cb}' => "arrow.up.arrow.down",
        '\u{e8d2}' => "textformat",
        '\u{e8d7}' => "key",
        '\u{e8f4}' => "folder.badge.plus",
        '\u{e8fd}' => "list.bullet",
        '\u{e90f}' => "wrench.adjustable",
        '\u{e916}' => "timer",
        '\u{e91b}' => "photo",
        '\u{e943}' => "curlybraces",
        '\u{e945}' => "bolt",
        '\u{e946}' => "info.circle",
        '\u{e950}' => "cpu",
        '\u{e962}' => "cursorarrow.click",
        '\u{e964}' => "memorychip",
        '\u{e9d2}' => "chart.xyaxis.line",
        '\u{e9d5}' => "checklist",
        '\u{e9e9}' => "slider.horizontal.3",
        '\u{e9f9}' => "doc.text.magnifyingglass",
        '\u{ea8f}' => "bell",
        '\u{ebe8}' => "ladybug",
        '\u{f2b7}' => "character.bubble",
        _ => UNKNOWN,
    }
}

/// Better than no picture, for a page that is newer than this list.
const UNKNOWN: &str = "circle";

/// For a tool or a button of OddSnap, by its id.
pub fn of_id(id: &str) -> &'static str {
    match oddsnap_core::tools::icon_of(id) {
        "rect" => "rectangle.dashed",
        "center" => "plus.viewfinder",
        "free" => "lasso",
        "ocr" => "text.viewfinder",
        "sticker" => "person.and.background.dotted",
        "picker" => "eyedropper",
        "scan" => "qrcode.viewfinder",
        "select" => "cursorarrow",
        "arrow" => "arrow.up.right",
        "curvedArrow" => "arrow.turn.right.up",
        "text" => "textformat",
        "highlight" => "highlighter",
        "blur" => "drop",
        "blackout" => "rectangle.fill",
        "step" => "1.circle",
        "draw" => "scribble",
        "line" => "line.diagonal",
        "ruler" => "ruler",
        "rectShape" => "rectangle",
        "circleShape" => "circle",
        "emoji" => "face.smiling",
        "eraser" => "eraser",
        "cutout" => "scissors",
        "spotlight" => "flashlight.on.fill",
        "magnifier" => "plus.magnifyingglass",
        "addImage" => "photo.badge.plus",
        "resize" => "arrow.up.left.and.arrow.down.right",
        "backdrop" => "photo.artframe",
        "scrollCapture" => "arrow.up.and.down.square",
        "fullscreen" => "menubar.dock.rectangle",
        "activeWindow" => "macwindow",
        "lastRegion" => "rectangle.dashed.badge.record",
        "record" | "recordGif" => "record.circle",
        "recent" => "clock",
        "toolbar" => "ellipsis",
        "pin" | "pinLast" => "pin",
        "copy" | "copyOnly" => "doc.on.doc",
        "ai_redirect" | "aiRedirect" => "sparkles",
        "close" => "xmark",
        "keepOpen" => "timer",
        "save" => "square.and.arrow.down",
        "export" => "arrow.up.forward.app",
        "trash" => "trash",
        "share" => "square.and.arrow.up",
        "edit" => "pencil",
        "uploadButton" => "arrow.up.to.line",
        "folderButton" | "folder" => "folder",
        "print" => "printer",
        "smaller" => "arrow.down.right.and.arrow.up.left",
        "copyPath" => "link",
        "pdf" => "doc.richtext",
        "cpu" => "cpu",
        "filter" => "line.3.horizontal.decrease.circle",
        "gear" => "gearshape",
        _ => UNKNOWN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oddsnap_pages::{pages, picture_of, Icon, Kind, List, Picture, Usual, Values, BUTTONS};

    #[test]
    fn every_icon_of_the_pages_has_one() {
        let icons = pages().iter().flat_map(|page| {
            let rows = page.groups.iter().flat_map(|group| &group.rows).filter_map(|row| row.icon);
            rows.chain([page.icon]).chain(page.mac_icon)
        });
        for icon in icons {
            if let Icon::Glyph(glyph) = icon {
                assert_ne!(of_glyph(glyph), UNKNOWN, "{:x}", glyph as u32);
            }
        }
    }

    #[test]
    fn every_choice_with_an_icon_has_one() {
        let rows = pages().iter().flat_map(|page| &page.groups).flat_map(|group| &group.rows);
        for control in rows.flat_map(|row| &row.controls) {
            let Kind::Choice { choices, .. } = &control.kind else { continue };
            for choice in choices {
                if let Some(Picture::Icon(id)) = picture_of(control.setting, &choice.value) {
                    assert_ne!(of_id(id), UNKNOWN, "{id}");
                }
            }
        }
    }

    #[test]
    fn every_tool_and_button_has_one() {
        let values = Values::new(Usual { folder: Default::default(), portable: false });
        for list in [List::ToolbarTools, List::MoreTools, List::OtherShortcuts] {
            for row in values.tool_rows(list) {
                assert!(of_id(row.tool.id) != UNKNOWN || row.tool.id == "circleShape", "{}", row.tool.id);
            }
        }
        for button in &BUTTONS {
            assert_ne!(of_id(button.button.icon()), UNKNOWN, "{}", button.label);
        }
    }
}
