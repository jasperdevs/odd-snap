//! What is in the window around the pages, in English.

macro_rules! words {
    ($($(#[$about:meta])* $name:ident = $text:literal;)*) => {
        $($(#[$about])* pub const $name: &str = $text;)*
        #[cfg(test)]
        pub const ALL: &[&str] = &[$($text),*];
    };
}

words! {
    WINDOW = "OddSnap Settings";
    SETTINGS = "Settings";
    FIND = "Find a setting";
    SEARCH = "Search settings";
    OPEN_MENU = "Open menu";
    SHORTCUTS = "Keyboard shortcuts";
    ADD_SHORTCUT = "Add shortcut";
    CHANGE_SHORTCUT = "Change shortcut";
    CLEAR_SHORTCUT = "Clear shortcut";
    PRESS_KEYS = "Press keys...";
    ENABLE_TOOL = "Enable tool";
    ON = "On";
    OFF = "Off";
    MORE_OPTIONS = "More options";
    MOVE_UP = "Move up";
    MOVE_DOWN = "Move down";
    MOVE_TO_MORE = "Move to More menu";
    PIN = "Pin to toolbar";
    TOOL_REQUIRED = "Tool required";
    KEEP_ONE_TOOL = "Keep at least one capture tool enabled.";
    BUTTON = "{0} button";
    SPOT = "{0} spot";
    NOT_SHOWN = "{0}, not on the preview";
    /// For screen readers, about a button of a preview.
    CHOOSE_SPOT = "Press Enter or Space, then choose a spot.";
    SELECTED = "Selected: {0}";
    DRAG = "Drag to reorder";
    NOT_SAVED = "{0} change was not saved. Previous setting restored.";
}
