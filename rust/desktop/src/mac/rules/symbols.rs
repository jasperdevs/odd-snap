//! What Apple calls its own icon for each of ours, as in `MacIcons.cs`.

const NAMES: [(&str, &str); 81] = [
    ("rect", "rectangle.dashed"), ("center", "plus.viewfinder"), ("pan", "hand.raised"), ("undo", "arrow.uturn.backward"),
    ("redo", "arrow.uturn.forward"), ("free", "lasso"), ("ocr", "text.viewfinder"), ("sticker", "person.and.background.dotted"),
    ("picker", "eyedropper"), ("scan", "qrcode.viewfinder"), ("select", "cursorarrow"), ("arrow", "arrow.up.right"),
    ("curvedArrow", "arrow.turn.right.up"), ("text", "textformat"), ("highlight", "highlighter"), ("blur", "drop"),
    ("blackout", "rectangle.fill"), ("step", "1.circle"), ("draw", "scribble"), ("line", "line.diagonal"), ("plus", "plus"),
    ("ruler", "ruler"), ("rectShape", "rectangle"), ("circleShape", "circle"), ("emoji", "face.smiling"), ("eraser", "eraser"),
    ("cutout", "scissors"), ("spotlight", "flashlight.on.fill"), ("resize", "arrow.up.left.and.arrow.down.right"),
    ("addImage", "photo.badge.plus"), ("rotateRight", "rotate.right"), ("rotateLeft", "rotate.left"),
    ("flipHorizontal", "arrow.left.and.right.righttriangle.left.righttriangle.right"),
    ("flipVertical", "arrow.up.and.down.righttriangle.up.righttriangle.down"), ("backdrop", "photo.artframe"), ("thickness", "lineweight"),
    ("fill", "rectangle.inset.filled"), ("aiCheck", "sparkles"), ("gear", "gearshape"), ("minimize", "minus"), ("close", "xmark"),
    ("more", "ellipsis"), ("record", "record.circle"), ("stop", "stop.circle"), ("pause", "pause"), ("play", "play"),
    ("stopSquare", "stop"), ("folder", "folder"), ("filter", "line.3.horizontal.decrease"), ("gpu", "memorychip"), ("cpu", "cpu"),
    ("download", "arrow.down.to.line"), ("recent", "clock"), ("pin", "pin"), ("save", "square.and.arrow.down"), ("trash", "trash"),
    ("copy", "doc.on.doc"), ("eraseButton", "eraser"), ("bringBack", "arrow.uturn.backward"), ("copyPath", "link"),
    ("smaller", "arrow.down.right.and.arrow.up.left"), ("folderButton", "folder"), ("uploadButton", "arrow.up.to.line"),
    ("keepOpen", "timer"), ("cut", "scissors"), ("captions", "captions.bubble"), ("pdf", "doc.richtext"), ("print", "printer"),
    ("edit", "pencil"), ("export", "arrow.up.forward.app"), ("share", "square.and.arrow.up"), ("check", "checkmark"),
    ("ai_redirect", "sparkles"), ("search", "magnifyingglass"), ("magnifier", "plus.magnifyingglass"),
    ("warning", "exclamationmark.triangle"), ("scrollCapture", "arrow.up.and.down.square"), ("fullscreen", "menubar.dock.rectangle"),
    ("activeWindow", "macwindow"), ("lastRegion", "rectangle.dashed.badge.record"),
    ("zoomFit", "arrow.up.left.and.down.right.magnifyingglass"),
];

pub fn name_of(icon: &str) -> Option<&'static str> {
    NAMES.iter().find(|(ours, _)| *ours == icon).map(|(_, name)| *name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_icons_of_oddsnap() {
        for (ours, name) in NAMES {
            assert!(oddsnap_core::icons::outline(ours, false).is_some(), "{ours}");
            assert_eq!(name_of(ours), Some(name));
        }
        assert_eq!(name_of("none"), None);
    }
}
