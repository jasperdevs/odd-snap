//! What is on every page, in order. Icons are characters of Segoe Fluent Icons.

use crate::Kind::{Button, Folder, Link, List as Lists, Secret, Slider, Switch, Text};
use crate::{
    uploads, Choice, Control, Fact, Group, Icon, Kind, List, More, Page, Question, Row, Rule, Setting, System, Unlisted,
};
use serde_json::{json, Value};
use std::sync::LazyLock;

const GIF: &[i64] = &[0];
const JPG: &[i64] = &[1];
const CUSTOM_SOUND: &[i64] = &[8];
const FREE_INSTALL: &[&str] = &["Cancel", "Uninstall"];

const GITHUB: Icon = Icon::Drawing(&[(
    None,
    "M5,0h6v1h-6zM3,1h10v1h-10zM2,2h12v1h-12zM1,3h2v1h-2zM5,3h6v1h-6zM13,3h2v1h-2zM1,4h2v1h-2zM6,4h4v1h-4zM13,4h2v1h-2zM0,5h3v1h-3zM13,5h3v1h-3zM0,6h2v1h-2zM14,6h2v1h-2zM0,7h2v1h-2zM14,7h2v1h-2zM0,8h2v1h-2zM14,8h2v1h-2zM0,9h2v1h-2zM14,9h2v1h-2zM0,10h3v1h-3zM13,10h3v1h-3zM1,11h4v1h-4zM11,11h4v1h-4zM1,12h1v1h-1zM3,12h3v1h-3zM10,12h5v1h-5zM2,13h1v1h-1zM10,13h4v1h-4zM3,14h3v1h-3zM10,14h3v1h-3zM5,15h1v1h-1zM10,15h1v1h-1z",
)]);
const KO_FI: Icon = Icon::Drawing(&[
    (
        None,
        "M0,3h12v1h-12zM0,4h1v1h-1zM11,4h4v1h-4zM0,5h1v1h-1zM11,5h1v1h-1zM14,5h2v1h-2zM0,6h1v1h-1zM11,6h1v1h-1zM15,6h1v1h-1zM0,7h1v1h-1zM11,7h1v1h-1zM15,7h1v1h-1zM0,8h1v1h-1zM11,8h1v1h-1zM14,8h2v1h-2zM0,9h1v1h-1zM11,9h4v1h-4zM0,10h1v1h-1zM11,10h1v1h-1zM0,11h1v1h-1zM11,11h1v1h-1zM0,12h2v1h-2zM10,12h2v1h-2zM1,13h10v1h-10z",
    ),
    (
        Some(0xFFFF_FFFF),
        "M1,4h10v1h-10zM1,5h2v1h-2zM5,5h2v1h-2zM9,5h2v1h-2zM1,6h1v1h-1zM10,6h1v1h-1zM1,7h1v1h-1zM10,7h1v1h-1zM1,8h1v1h-1zM10,8h1v1h-1zM1,9h2v1h-2zM9,9h2v1h-2zM1,10h3v1h-3zM8,10h3v1h-3zM1,11h4v1h-4zM7,11h4v1h-4zM2,12h8v1h-8z",
    ),
    (
        Some(0xFFFF_5A3C),
        "M3,5h2v1h-2zM7,5h2v1h-2zM2,6h8v1h-8zM2,7h8v1h-8zM2,8h8v1h-8zM3,9h6v1h-6zM4,10h4v1h-4zM5,11h2v1h-2z",
    ),
]);
const PAYPAL: Icon = Icon::Drawing(&[
    (
        Some(0xFF1F_5FD0),
        "M3,1h8v1h-8zM3,2h10v1h-10zM3,3h11v1h-11zM2,4h12v1h-12zM2,5h12v1h-12zM2,6h12v1h-12zM2,7h11v1h-11zM1,8h11v1h-11zM1,9h9v1h-9zM1,10h4v1h-4zM1,11h4v1h-4zM1,12h3v1h-3zM1,13h3v1h-3z",
    ),
    (
        Some(0xFF45_B8F5),
        "M14,4h1v1h-1zM14,5h2v1h-2zM14,6h2v1h-2zM13,7h3v1h-3zM12,8h4v1h-4zM10,9h5v1h-5zM5,10h10v1h-10zM5,11h8v1h-8zM4,12h5v1h-5zM4,13h4v1h-4zM4,14h4v1h-4zM4,15h3v1h-3z",
    ),
]);

/// The names are English and are translated.
pub const TRANSLATES: [(&str, &str); 46] = [
    ("auto", "Auto-detect"),
    ("ar", "Arabic"),
    ("az", "Azerbaijani"),
    ("bg", "Bulgarian"),
    ("bn", "Bengali"),
    ("ca", "Catalan"),
    ("cs", "Czech"),
    ("da", "Danish"),
    ("de", "German"),
    ("el", "Greek"),
    ("en", "English"),
    ("eo", "Esperanto"),
    ("es", "Spanish"),
    ("et", "Estonian"),
    ("fa", "Persian"),
    ("fi", "Finnish"),
    ("fr", "French"),
    ("ga", "Irish"),
    ("he", "Hebrew"),
    ("hi", "Hindi"),
    ("hu", "Hungarian"),
    ("id", "Indonesian"),
    ("it", "Italian"),
    ("ja", "Japanese"),
    ("ko", "Korean"),
    ("lt", "Lithuanian"),
    ("lv", "Latvian"),
    ("ms", "Malay"),
    ("nb", "Norwegian"),
    ("nl", "Dutch"),
    ("pl", "Polish"),
    ("pt", "Portuguese"),
    ("ro", "Romanian"),
    ("ru", "Russian"),
    ("sk", "Slovak"),
    ("sl", "Slovenian"),
    ("sq", "Albanian"),
    ("sr", "Serbian"),
    ("sv", "Swedish"),
    ("th", "Thai"),
    ("tl", "Tagalog"),
    ("tr", "Turkish"),
    ("uk", "Ukrainian"),
    ("ur", "Urdu"),
    ("vi", "Vietnamese"),
    ("zh", "Chinese"),
];

pub(crate) const FILE_NAME_TAGS: &[(&str, &str)] = &[
    ("{year}", "Year"),
    ("{month}", "Month"),
    ("{day}", "Day"),
    ("{hour}", "Hour"),
    ("{min}", "Minute"),
    ("{sec}", "Second"),
    ("{ms}", "Milliseconds"),
    ("{process}", "Foreground app"),
    ("{date}", "Date"),
    ("{time}", "Time"),
    ("{datetime}", "Date time"),
    ("{w}", "Width"),
    ("{h}", "Height"),
    ("{aspect}", "Aspect"),
    ("{rand}", "Random"),
];

const RESET: &[Question] = &[
    question("Reset Settings", "Reset all settings to defaults?\n\nThis cannot be undone.", "Reset"),
    question("Confirm Reset", "Are you sure? All hotkeys, upload configs, and preferences will be lost.", "Reset"),
    question("Final Confirmation", "Last chance - reset everything?", "Reset"),
];

pub(crate) const fn question(title: &'static str, text: &'static str, yes: &'static str) -> Question {
    Question { title, text, yes, no: "Cancel" }
}

pub(crate) fn group(title: &'static str, rows: Vec<Row>) -> Group {
    Group { title, description: "", badges: &[], fold: None, shown: Rule::Always, rows }
}

/// Without controls. `with` adds them.
pub(crate) fn info(icon: Option<char>, title: &'static str, description: &'static str) -> Row {
    let icon = icon.map(Icon::Glyph);
    Row { title, description, instead: Vec::new(), live: None, icon, web: None, shown: Rule::Always, controls: Vec::new() }
}

fn row(icon: char, title: &'static str, description: &'static str, control: Control) -> Row {
    info(Some(icon), title, description).with(control)
}

impl Group {
    pub(crate) fn shown(self, shown: Rule) -> Self {
        Self { shown, ..self }
    }
}

impl Row {
    pub(crate) fn with(mut self, mut control: Control) -> Self {
        if control.name.is_empty() {
            control.name = self.title;
        }
        self.controls.push(control);
        self
    }

    pub(crate) fn shown(self, shown: Rule) -> Self {
        Self { shown, ..self }
    }

    fn live(self, name: &'static str) -> Self {
        Self { live: Some(name), ..self }
    }
}

impl Control {
    pub(crate) fn name(self, name: &'static str) -> Self {
        Self { name, ..self }
    }

    pub(crate) fn hint(self, hint: &'static str) -> Self {
        Self { hint, ..self }
    }

    pub(crate) fn shown(self, shown: Rule) -> Self {
        Self { shown, ..self }
    }

    pub(crate) fn enabled(self, enabled: Rule) -> Self {
        Self { enabled, ..self }
    }

    pub(crate) fn later(mut self, labels: &'static [&'static str]) -> Self {
        if let Button { later, .. } = &mut self.kind {
            *later = labels;
        }
        self
    }

    fn danger(mut self, asks: &[Question]) -> Self {
        if let Button { danger, questions, .. } = &mut self.kind {
            (*danger, *questions) = (true, asks.to_vec());
        }
        self
    }

    fn unlisted(mut self, show: Unlisted) -> Self {
        if let Kind::Choice { unlisted, .. } = &mut self.kind {
            *unlisted = show;
        }
        self
    }

    fn filter(mut self) -> Self {
        if let Kind::Choice { filter, .. } = &mut self.kind {
            *filter = true;
        }
        self
    }
}

pub(crate) fn control(kind: Kind, setting: Setting) -> Control {
    Control { kind, setting, name: "", hint: "", shown: Rule::Always, enabled: Rule::Always }
}

fn switch(key: &'static str) -> Control {
    control(Switch, Setting::Key(key))
}

pub(crate) fn button(label: &'static str, action: &'static str) -> Control {
    control(Button { label, action, later: &[], danger: false, questions: Vec::new() }, Setting::None)
}

fn choice_of(setting: Setting, choices: Vec<Choice>, more: Option<More>) -> Control {
    control(Kind::Choice { choices, more, unlisted: Unlisted::Nth(0), filter: false }, setting)
}

fn choices<V: Into<Value> + Copy>(list: &[(&str, V)]) -> Vec<Choice> {
    list.iter().map(|(label, value)| Choice { label: (*label).to_owned(), value: (*value).into(), is_name: false }).collect()
}

pub(crate) fn choice<V: Into<Value> + Copy>(key: &'static str, list: &[(&str, V)]) -> Control {
    choice_of(Setting::Key(key), choices(list), None)
}

/// Their numbers are 0, 1, 2 and so on.
fn counted(key: &'static str, labels: &[&'static str]) -> Control {
    let list: Vec<(&str, i64)> = labels.iter().copied().zip(0..).collect();
    choice(key, &list)
}

fn is(key: &'static str, numbers: &'static [i64]) -> Rule {
    Rule::Is(key, numbers)
}

pub(crate) fn not(rule: Rule) -> Rule {
    Rule::Not(Box::new(rule))
}

fn page(icon: char, title: &'static str, words: &'static [&'static str], groups: Vec<Group>) -> Page {
    Page { title, icon: Icon::Glyph(icon), mac_icon: None, words, line_before: false, tab: None, groups }
}

pub fn pages() -> &'static [Page] {
    static PAGES: LazyLock<Vec<Page>> = LazyLock::new(|| {
        vec![
            Page { mac_icon: Some(Icon::Glyph('\u{e713}')), ..page('\u{e9e9}', "General", &[], general()) },
            page('\u{e7f4}', "Previews", &[], previews()),
            page('\u{e90f}', "Tools", &["Keyboard shortcuts"], tools()),
            page('\u{e722}', "Capture", &[], capture()),
            page('\u{e714}', "Recording", &[], recording()),
            page('\u{e8d2}', "OCR", &["Translation"], ocr()),
            page('\u{e76e}', "Stickers", &[], stickers()),
            Page { line_before: true, tab: Some("Settings"), ..page('\u{e81c}', "History", &[], history()) },
            page('\u{e898}', "Uploads", uploads::SERVICES, uploads::groups()),
            Page { line_before: true, ..page('\u{e946}', "About", &[], about()) },
        ]
    });
    &PAGES
}

fn general() -> Vec<Group> {
    let mut languages = choices(&[("Auto (system language)", oddsnap_languages::AUTO)]);
    languages.extend(oddsnap_languages::LANGUAGES.iter().map(|l| {
        let (english, own) = (l.english_name, l.native_name);
        let label = if english == own { english.to_owned() } else { format!("{english} - {own}") };
        Choice { label, value: json!(l.code), is_name: true }
    }));
    vec![
        group(
            "Startup",
            vec![
                row(
                    '\u{e7e8}',
                    "Launch on startup",
                    "Start OddSnap automatically when Windows starts.",
                    switch("StartWithWindows"),
                ),
                row(
                    '\u{e8a5}',
                    "Create Start Menu shortcut",
                    "Show OddSnap in the Start menu.",
                    switch("CreateStartMenuShortcut"),
                )
                .shown(Rule::All(vec![not(Rule::System(System::Mac)), not(Rule::Fact(Fact::StoreVersion))])),
                row(
                    '\u{e7f4}',
                    "Tray icon left click",
                    "Choose what happens when you click the OddSnap tray icon.",
                    counted(
                        "TrayLeftClickAction",
                        &[
                            "Area capture",
                            "History",
                            "Full screen capture",
                            "Record",
                            "Scroll capture",
                            "Settings",
                            "Open menu",
                            "Do nothing",
                        ],
                    )
                    .name("Tray icon left click action"),
                ),
            ],
        ),
        group(
            "Appearance",
            vec![
                row(
                    '\u{f2b7}',
                    "Interface language",
                    "Choose your preferred language for OddSnap.",
                    choice_of(Setting::Key("InterfaceLanguage"), languages, None).filter(),
                ),
                row(
                    '\u{e740}',
                    "UI scale",
                    "Make OddSnap's windows and toolbars bigger or smaller.",
                    choice(
                        "UiScale",
                        &[("80%", 0.8), ("90%", 0.9), ("100%", 1.0), ("110%", 1.1), ("120%", 1.2), ("130%", 1.3), ("140%", 1.4)],
                    )
                    .unlisted(Unlisted::Nth(2)),
                ),
                row('\u{e7ad}', "Disable animations", "Turn off movement and fades.", switch("DisableAnimations")),
            ],
        ),
        group(
            "Sound",
            vec![
                // With a file chosen, the description is its name.
                row(
                    '\u{e767}',
                    "Sound pack",
                    "Choose the sounds OddSnap plays.",
                    button("", crate::PLAY_SOUND).name("Play the capture sound").hint("Play the capture sound"),
                )
                .live("sound-file")
                .with(
                    control(button("Change file", "choose-capture-sound").kind, Setting::Key("CustomCaptureSoundPath"))
                        .name("Choose custom capture sound file")
                        .hint("Choose the audio file (WAV, MP3, M4A, WMA, FLAC) played when you capture")
                        .shown(is("SoundPack", CUSTOM_SOUND)),
                )
                .with(
                    choice(
                        "SoundPack",
                        &[
                            ("Default", 0),
                            ("Custom", 8),
                            ("Soft", 1),
                            ("Retro", 2),
                            ("Shutter", 3),
                            ("Chime", 4),
                            ("Pop", 5),
                            ("Click", 6),
                            ("Arcade", 7),
                        ],
                    )
                    .hint("Choose the sound pack for notifications."),
                ),
                row(
                    '\u{e767}',
                    "Sound volume",
                    "How loud all sounds of OddSnap are.",
                    control(Slider { min: 0, max: 100, step: 5, unit: "%" }, Setting::Key("SoundVolume")),
                ),
                row('\u{e74f}', "Mute capture sounds", "Silence the sound played when capturing.", switch("MuteSounds")),
            ],
        ),
        group(
            "Back up and reset",
            vec![
                row(
                    '\u{e8c8}',
                    "Back up settings",
                    "Export your settings to a file, or import them on another PC.",
                    button("Export settings", "export-settings")
                        .name("Export settings")
                        .hint("Export redacted settings to a JSON file"),
                )
                .with(
                    button("Import settings", "import-settings").name("Import settings").hint("Import settings from a JSON file"),
                ),
                row(
                    '\u{e777}',
                    "Reset settings",
                    "Restore every setting to its default value.",
                    button("Reset", "reset-settings").hint("Reset all settings to defaults").danger(RESET),
                ),
            ],
        ),
    ]
}

fn previews() -> Vec<Group> {
    vec![
        group(
            "Placement",
            vec![
                row(
                    '\u{e8a0}',
                    "Preview position",
                    "Choose where screenshot previews appear.",
                    counted("ToastPosition", &["Right", "Left", "Top Left", "Top Right"]),
                ),
                row(
                    '\u{e916}',
                    "Preview duration",
                    "Set how long previews stay visible.",
                    choice(
                        "ToastDurationSeconds",
                        &[
                            ("1.5 seconds", 1.5),
                            ("2 seconds", 2.0),
                            ("2.5 seconds", 2.5),
                            ("3 seconds", 3.0),
                            ("4 seconds", 4.0),
                            ("5 seconds", 5.0),
                        ],
                    )
                    .unlisted(Unlisted::Nth(2)),
                ),
            ],
        ),
        group(
            "Behavior",
            vec![
                row(
                    '\u{e840}',
                    "Auto-pin screenshot previews",
                    "Keep new previews open until dismissed.",
                    switch("AutoPinPreviews"),
                ),
                row(
                    '\u{e7ad}',
                    "Fade out instead of sliding away",
                    "Previews fade away in place.",
                    switch("ToastFadeOutEnabled"),
                ),
                row(
                    '\u{e916}',
                    "Fade-out duration",
                    "Control how quickly faded previews disappear.",
                    choice(
                        "ToastFadeOutSeconds",
                        &[("1 second", 1.0), ("2 seconds", 2.0), ("3 seconds", 3.0), ("5 seconds", 5.0)],
                    )
                    .unlisted(Unlisted::Nth(2)),
                )
                .shown(Rule::On("ToastFadeOutEnabled")),
                row(
                    '\u{ea8f}',
                    "Show startup notification",
                    "Show “OddSnap ready” when the app starts.",
                    switch("ShowReadyNotification"),
                ),
                row(
                    '\u{e789}',
                    "Show what's new after an update",
                    "Show the changes once when a new version is installed.",
                    switch("ShowNewsAfterUpdate"),
                ),
                row(
                    '\u{e711}',
                    "Close preview after copying",
                    "Closes the preview when you press Copy.",
                    switch("ClosePreviewAfterCopy"),
                ),
            ],
        ),
        group(
            "Preview buttons",
            vec![
                row(
                    '\u{e8a1}',
                    "Button layout",
                    "Drag the buttons to move them, or onto \"More buttons\" to take them off the preview.",
                    button("Reset layout", "reset-preview-buttons")
                        .name("Reset layout")
                        .hint("Put every button back where it started"),
                )
                .with(control(Lists(List::PreviewButtons), Setting::None)),
                info(None, "More buttons", "Drag one onto the preview to add it.")
                    .with(control(Lists(List::UnusedButtons), Setting::None)),
            ],
        ),
    ]
}

fn tools() -> Vec<Group> {
    let list = |title: &'static str, list: List| {
        group(title, vec![info(None, "", "").with(control(Lists(list), Setting::None).name(title))])
    };
    let mut other = list("Other shortcuts", List::OtherShortcuts);
    other.rows.push(row(
        '\u{e777}',
        "Reset toolbar layout",
        "Restore the default toolbar layout.",
        button("Reset", "reset-toolbar"),
    ));
    vec![list("Toolbar", List::ToolbarTools), list("More menu", List::MoreTools), other]
}

fn capture() -> Vec<Group> {
    vec![
        group(
            "Capture tool",
            vec![
                row(
                    '\u{e722}',
                    "Default capture tool",
                    "The tool that is selected when capture opens.",
                    choice("DefaultCaptureMode", &[("Rectangle", 0), ("Center", 22), ("Freeform", 1)]),
                ),
                row(
                    '\u{e737}',
                    "Window detection",
                    "Highlight the window under the pointer, so one click captures it. Turn the mouse wheel to capture a part of it.",
                    counted("WindowDetection", &["Off", "Windows only"]),
                ),
                row(
                    '\u{e1d9}',
                    "Center aspect ratio",
                    "Keep center selections in a fixed shape.",
                    counted("CenterSelectionAspectRatio", &["Free", "Square", "16:9", "4:3", "3:2", "9:16"]),
                ),
                row(
                    '\u{e8cb}',
                    "Scrolling capture mode",
                    "Capture by itself as you scroll, or only when you click.",
                    counted("ScrollingCaptureMode", &["Automatic", "Manual"]),
                ),
                row(
                    '\u{e916}',
                    "Capture delay",
                    "Wait before the capture overlay opens.",
                    choice("CaptureDelaySeconds", &[("None", 0), ("3 seconds", 3), ("5 seconds", 5), ("10 seconds", 10)]),
                ),
                row(
                    '\u{e7a8}',
                    "Resize the area before capturing",
                    "Drag its edges and corners until it fits, then press Enter.",
                    switch("AdjustScreenshotArea"),
                ),
                row(
                    '\u{e945}',
                    "Fast capture",
                    "Keeps capture ready so it opens faster. Uses more memory. Takes effect after restarting OddSnap.",
                    switch("FastCapture"),
                ),
            ],
        ),
        group(
            "Background",
            vec![
                row(
                    '\u{e91b}',
                    "Add a background to screenshots",
                    "Puts every screenshot on a background, with a frame if you like. You can also add one in the editor.",
                    switch("AddBackdrop"),
                ),
                row('\u{e790}', "Look", "Colors, frame, shape, corners and shadow.", button("Choose look", "choose-background").name("Choose look"))
                    .shown(Rule::On("AddBackdrop")),
            ],
        ),
        group(
            "Private info",
            vec![
                row(
                    '\u{e72e}',
                    "Hide private info",
                    "Blacks out your words in screenshots before they are copied, saved or uploaded. It can miss very small text, so check before you share.",
                    switch("HidePrivateInfo"),
                ),
                row(
                    '\u{e721}',
                    "Find private info by itself",
                    "Email addresses, phone, card and bank numbers, IP addresses, passwords and keys. Names and street addresses still need to be typed below.",
                    switch("FindPrivateInfo"),
                )
                .shown(Rule::On("HidePrivateInfo")),
                info(None, "Words to hide", "Separate them with commas. Use * for any characters, like *@gmail.com or sk-*")
                    .with(control(
                        Text { placeholder: "Jane Doe, *@gmail.com, 555-0134", lines: false, code: false, tags: &[] },
                        Setting::Key("PrivateInfoKeywords"),
                    ))
                    .shown(Rule::On("HidePrivateInfo")),
            ],
        ),
        group(
            "Overlay",
            vec![
                row(
                    '\u{e8a7}',
                    "Toolbar position",
                    "Where the toolbar appears while you capture.",
                    counted("CaptureDockSide", &["Top", "Bottom", "Left", "Right"]),
                ),
                row(
                    '\u{e721}',
                    "Show pixel magnifier while selecting",
                    "Zoom in around the pointer for exact edges.",
                    switch("ShowCaptureMagnifier").hint("Zoom the cursor area during selection"),
                ),
                row(
                    '\u{e1d1}',
                    "Show crosshair guides",
                    "Lines across the screen that follow the pointer.",
                    switch("ShowCrosshairGuides").hint("Show alignment guides while selecting"),
                ),
                row(
                    '\u{e7f4}',
                    "Select across all monitors",
                    "Drag a selection across every screen at once.",
                    switch("OverlayCaptureAllMonitors").hint("Use one overlay across the full virtual desktop"),
                )
                .shown(not(Rule::System(System::Mac))),
                row(
                    '\u{e70f}',
                    "Outline and shadow on drawings",
                    "Keeps drawings easy to see on any background.",
                    switch("AnnotationStrokeShadow").hint("Keep annotations readable on mixed backgrounds"),
                ),
                row(
                    '\u{e70f}',
                    "Smooth freehand strokes",
                    "Turn off smoothing for handwriting. Windows pen input always keeps the original points.",
                    switch("SmoothFreehand"),
                ),
            ],
        ),
        group(
            "Output",
            vec![
                row(
                    '\u{e8b0}',
                    "Show cursor in captures and recordings",
                    "Include the mouse pointer.",
                    switch("ShowCursor").hint("Include the pointer in saved media"),
                ),
                row(
                    '\u{e890}',
                    "Show OddSnap in screenshots",
                    "Include OddSnap windows, previews, and notifications in screenshots.",
                    switch("ShowOddSnapUiInScreenshots"),
                ),
                row(
                    '\u{e790}',
                    "Older HDR capture method",
                    "Only turn this on if screenshots look wrong on an HDR screen.",
                    switch("HdrCaptureCompatibleMode").hint("Use the Windows color-managed capture path on HDR displays"),
                )
                .shown(Rule::System(System::Windows)),
            ],
        ),
        group(
            "After capture",
            vec![
                row('\u{e8c8}', "Copy to clipboard", "Copy the image to the clipboard.", control(Switch, Setting::CopyAfterCapture)),
                row(
                    '\u{e890}',
                    "Show image preview",
                    "Preview the image. Unsaved images still appear if copying is off.",
                    control(Switch, Setting::PreviewAfterCapture),
                ),
                row(
                    '\u{e8b7}',
                    "Show saved file in Explorer",
                    "Select the screenshot or sticker in its folder when saved to disk.",
                    switch("RevealAfterCapture"),
                ),
                row(
                    '\u{e70f}',
                    "Open editor after capture",
                    "Opens each capture in the editor before it is saved.",
                    switch("OpenEditorAfterCapture"),
                ),
                row(
                    '\u{e7a8}',
                    "Keep drawings changeable",
                    "Edit a saved capture again to move, recolor or remove what you drew. Kept only on this PC, never inside the picture. What you black out is gone for good.",
                    switch("KeepDrawingsChangeable"),
                ),
                row(
                    '\u{e7c4}',
                    "Show recent captures after capture",
                    "Opens the small Recent captures window. Needs capture history.",
                    switch("ShowRecentCapturesAfterCapture").enabled(Rule::On("SaveHistory")),
                ),
            ],
        ),
        group(
            "Saving",
            vec![
                row(
                    '\u{e74e}',
                    "Save screenshots to file",
                    "Keep every screenshot as a file in the folder below.",
                    switch("SaveToFile").hint("Write screenshots to the configured save folder"),
                ),
                row(
                    '\u{e8b7}',
                    "Save folder",
                    "",
                    control(Folder("Browse"), Setting::Key("SaveDirectory")).name("Choose save folder").hint("Choose save folder"),
                ),
                row(
                    '\u{e8f4}',
                    "Create monthly subfolders",
                    "Start a new folder each month.",
                    switch("SaveInMonthlyFolders").hint("Organize captures into year-month folders"),
                ),
                // An example of the name is under it.
                row(
                    '\u{e8d2}',
                    "File name pattern",
                    "Click a tag to add it to the name.",
                    control(Text { placeholder: "", lines: false, code: true, tags: FILE_NAME_TAGS }, Setting::Key("FileNameTemplate")),
                ),
                row(
                    '\u{e8ac}',
                    "Ask for file name every time",
                    "Choose a name before each capture is saved.",
                    switch("AskForFileNameOnSave").hint("Prompt for a file name before each saved capture"),
                ),
                row(
                    '\u{e8a5}',
                    "Default format",
                    "Set the file type for image captures.",
                    counted("CaptureImageFormat", &["PNG", "JPG", "BMP", "WebP"]),
                ),
                row(
                    '\u{e9d2}',
                    "JPG quality",
                    "Balance quality against file size.",
                    choice(
                        "JpegQuality",
                        &[("100 - Best", 100), ("90 - High", 90), ("85 - Balanced", 85), ("75 - Smaller", 75), ("60 - Tiny", 60)],
                    )
                    .unlisted(Unlisted::From(&[95, 90, 85, 75])),
                )
                .shown(is("CaptureImageFormat", JPG)),
                row(
                    '\u{e740}',
                    "Max image size",
                    "Shrink captures that are larger than this.",
                    choice(
                        "CaptureMaxLongEdge",
                        &[("Original", 0), ("2160p", 2160), ("1440p", 1440), ("1080p", 1080), ("720p", 720), ("480p", 480)],
                    ),
                ),
                row(
                    '\u{e73f}',
                    "Max file size",
                    "Larger files become a JPEG, with fewer pixels if that is not enough.",
                    megabytes("MaxScreenshotMegabytes"),
                ),
            ],
        ),
    ]
}

fn megabytes(key: &'static str) -> Control {
    let sizes = [1, 5, 10, 25, 50, 100, 500].map(|size| (format!("{size} MB"), size));
    let mut list = vec![("Any size", 0)];
    list.extend(sizes.iter().map(|(label, size)| (label.as_str(), *size)));
    choice(key, &list)
}

fn device(key: &'static str, more: More, found: Fact) -> Control {
    choice_of(Setting::Key(key), Vec::new(), Some(more)).shown(Rule::Fact(found))
}

fn recording() -> Vec<Group> {
    let seconds = |key| {
        choice(
            key,
            &[
                ("Nothing", 0.0),
                ("0.5 seconds", 0.5),
                ("1 second", 1.0),
                ("2 seconds", 2.0),
                ("3 seconds", 3.0),
                ("5 seconds", 5.0),
                ("10 seconds", 10.0),
            ],
        )
    };
    let missing = |mut row: Row, found: Fact, text: &'static str| {
        row.instead.push((not(Rule::Fact(found)), text));
        row
    };
    vec![
        group(
            "Recording",
            vec![
                row(
                    '\u{e714}',
                    "Format",
                    "MP4, WebM and MKV need FFmpeg on this PC. GIF works without it.",
                    counted("RecordingFormat", &["GIF", "MP4", "WebM", "MKV"])
                        .name("Recording format")
                        .hint("Choose the video container for recordings"),
                ),
                row(
                    '\u{e896}',
                    "FFmpeg is not installed",
                    "Free, and only needed once. Windows downloads and installs it for you.",
                    button("Install", "install-ffmpeg").name("Install FFmpeg").later(&["Cancel"]),
                )
                .live("ffmpeg-install")
                .shown(Rule::Fact(Fact::NoFfmpeg)),
                row(
                    '\u{e9d2}',
                    "Resolution",
                    "Limit recording size. Original keeps the selected area's pixels.",
                    counted("RecordingQuality", &["Original (sharpest)", "1080p max", "720p max", "480p max"])
                        .name("Recording resolution")
                        .hint("Limit recording size. Original keeps the sharpest output."),
                ),
                row(
                    '\u{e916}',
                    "FPS",
                    "Control how many frames are captured each second.",
                    choice_of(Setting::FramesPerSecond, choices(&[("15", 15), ("24", 24), ("30", 30), ("60", 60)]), None)
                        .unlisted(Unlisted::Nth(2))
                        .name("Recording FPS")
                        .hint("Choose how many frames are captured each second"),
                ),
            ],
        ),
        group(
            "Audio",
            vec![
                missing(
                    row(
                        '\u{e720}',
                        "Record microphone",
                        "Capture audio from the selected input device.",
                        device("MicrophoneDeviceId", More::Microphones, Fact::HasMicrophone)
                            .name("Microphone input device")
                            .hint("Choose the microphone input device"),
                    )
                    .with(switch("RecordMicrophone")),
                    Fact::HasMicrophone,
                    "No microphone found",
                ),
                missing(
                    row(
                        '\u{e767}',
                        "Record desktop audio",
                        "Capture system audio from the selected output device.",
                        device("DesktopAudioDeviceId", More::AudioOutputs, Fact::HasAudioOutput)
                            .name("Desktop audio output device")
                            .hint("Choose the desktop audio output device"),
                    )
                    .with(switch("RecordDesktopAudio")),
                    Fact::HasAudioOutput,
                    "No audio output found",
                ),
            ],
        )
        .shown(not(is("RecordingFormat", GIF))),
        group(
            "Before recording",
            vec![
                row(
                    '\u{e7a8}',
                    "Resize the area first",
                    "Drag its edges and corners until it fits, then start recording.",
                    switch("AdjustRecordingArea"),
                ),
                row(
                    '\u{e916}',
                    "Countdown",
                    "Time to get ready before recording starts.",
                    choice("RecordingCountdownSeconds", &[("None", 0), ("3 seconds", 3), ("5 seconds", 5), ("10 seconds", 10)]),
                ),
            ],
        ),
        group(
            "Clicks and keys",
            vec![
                row('\u{e962}', "Show clicks", "Draws a ring around every click.", switch("ShowClicksInRecordings")),
                row(
                    '\u{e765}',
                    "Show keys",
                    "Shortcuts only, or everything you type, passwords too.",
                    counted("RecordingKeys", &["Shortcuts only", "All keys"])
                        .name("Which keys to show")
                        .shown(Rule::On("ShowKeysInRecordings")),
                )
                .with(switch("ShowKeysInRecordings")),
            ],
        ),
        group(
            "Edit",
            vec![
                row('\u{e8c6}', "Trim automatically", "Cuts the same amount off every recording.", switch("TrimRecordings")),
                // The start and then the end.
                row(
                    '\u{e916}',
                    "Amount to cut",
                    "Recordings that are too short for this stay whole.",
                    seconds("TrimRecordingStartSeconds").name("Cut from the start").hint("Start"),
                )
                .with(seconds("TrimRecordingEndSeconds").name("Cut from the end").hint("End"))
                .shown(Rule::On("TrimRecordings")),
                row(
                    '\u{e70f}',
                    "Edit after recording",
                    "Opens the editor when you stop recording, to cut it, change its speed or add captions.",
                    switch("OpenEditorAfterRecording"),
                ),
            ],
        ),
        group(
            "Captions",
            vec![
                row(
                    '\u{e7f0}',
                    "Add captions automatically",
                    "Writes what is said into every video. Made on this PC, nothing is uploaded.",
                    switch("CaptionRecordings"),
                )
                .live("speech-model"),
                row(
                    '\u{e720}',
                    "Speech model",
                    "The accurate one hears more but takes about three times as long.",
                    counted("CaptionModel", &["Fast, 60 MB", "Accurate, 190 MB"]).enabled(not(Rule::Fact(Fact::LoadsSpeechModel))),
                ),
            ],
        ),
        group(
            "File size",
            vec![row(
                '\u{e73f}',
                "Max recording size",
                "Larger ones are made to fit, with a lower quality. Handy for chat apps with a limit.",
                megabytes("MaxRecordingMegabytes"),
            )],
        ),
        group(
            "Camera",
            vec![
                missing(
                    row(
                        '\u{e714}',
                        "Show camera in recordings",
                        "Add your webcam to a corner of video recordings.",
                        device("WebcamDeviceId", More::Cameras, Fact::HasCamera).name("Camera").hint("Choose the camera"),
                    )
                    .with(switch("RecordWebcam")),
                    Fact::HasCamera,
                    "No camera found.",
                ),
                row(
                    '\u{e80a}',
                    "Camera placement",
                    "Choose the corner and size of the camera.",
                    counted("WebcamPosition", &["Bottom right", "Bottom left", "Top right", "Top left"]).name("Camera position"),
                )
                .with(counted("WebcamSize", &["Small", "Medium", "Large"]).name("Camera size").unlisted(Unlisted::Nth(1)))
                .shown(Rule::On("RecordWebcam")),
            ],
        ),
    ]
}

fn ocr() -> Vec<Group> {
    let mut into = TRANSLATES;
    into[0].1 = "Interface language";
    let mut engines = group(
        "Engines",
        vec![
            row(
                '\u{e950}',
                "Local model",
                "Checking install state...",
                button("Install", "install-local-translation")
                    .name("Install open-source local translator")
                    .hint("Install or remove the open-source local translation runtime")
                    .later(FREE_INSTALL)
                    .danger(&[question(
                        "Uninstall open-source local translation",
                        "Uninstall the open-source local translation runtime?\n\nIt will need to be installed again before open-source local translation can run.",
                        "Uninstall",
                    )]),
            )
            .live("local-translation"),
            Row {
                web: Some("https://github.com/argosopentech/argos-translate"),
                ..row(
                    '\u{e950}',
                    "Argos Translate",
                    "Checking install state...",
                    button("Install", "install-argos")
                        .name("Install Argos Translate")
                        .hint("Install or remove the Argos local translation runtime")
                        .later(FREE_INSTALL)
                        .danger(&[question(
                            "Uninstall Argos Translate",
                            "Uninstall the Argos Translate runtime?\n\nIt will need to be installed again before Argos local translation can run.",
                            "Uninstall",
                        )]),
                )
                .live("argos")
            },
            row(
                '\u{e72e}',
                "Google Translate API key",
                "Only needed for Google Translate.",
                control(Secret, Setting::Key("GoogleTranslateApiKey")).hint(uploads::HIDDEN),
            ),
        ],
    );
    engines.description = "Only for translating. Reading text is built into Windows.";
    vec![
        group(
            "Recognition",
            vec![
                row(
                    '\u{f2b7}',
                    "OCR language",
                    "",
                    choice_of(
                        Setting::Key("OcrLanguageTag"),
                        choices(&[("Auto (system language)", "auto")]),
                        Some(More::ReadingLanguages),
                    )
                    .filter()
                    .hint("Choose the language used for text recognition."),
                )
                .live("reading-languages"),
                row(
                    '\u{e8c8}',
                    "Copy text right away",
                    "Copy recognized text without opening the result window.",
                    switch("OcrAutoCopyToClipboard").name("Auto-copy OCR text"),
                ),
            ],
        ),
        group(
            "Translation",
            vec![
                row(
                    '\u{e8c1}',
                    "Default source language",
                    "Language to translate from by default.",
                    choice("OcrDefaultTranslateFrom", &TRANSLATES.map(|(code, name)| (name, code))).filter(),
                ),
                row(
                    '\u{e8c1}',
                    "Default target language",
                    "Language to translate into by default.",
                    choice("OcrDefaultTranslateTo", &into.map(|(code, name)| (name, code))).filter(),
                ),
                row(
                    '\u{e950}',
                    "Translation engine",
                    "What translates the text.",
                    choice("TranslationModel", &[("Local model", 2), ("Argos Translate", 0), ("Google Translate", 1)]),
                ),
            ],
        ),
        engines,
    ]
}

fn stickers() -> Vec<Group> {
    const PROVIDER: &str = "StickerUploadSettings.Provider";
    const RUNS_ON: &str = "StickerUploadSettings.LocalExecutionProvider";
    const LOCAL: &[i64] = &[3];
    let engine = |key, name| {
        choice(
            key,
            &[
                ("BRIA RMBG", 0),
                ("BiRefNet Lite (High quality)", 3),
                ("ISNet General Use (Balanced)", 4),
                ("U2Netp (Fastest)", 1),
            ],
        )
        .unlisted(Unlisted::Nth(3))
        .name(name)
    };
    let key = |title, key, provider| {
        info(Some('\u{e8d7}'), title, "")
            .with(control(Secret, Setting::Key(key)).hint(uploads::HIDDEN))
            .shown(is(PROVIDER, provider))
    };
    let mut advanced = group(
        "",
        vec![info(None, "", "")
            .with(
                button("Open engine project", "open-sticker-engine")
                    .name("Open sticker engine project")
                    .hint("Open the selected sticker engine project"),
            )
            .with(
                button("Remove all models", "remove-sticker-models")
                    .name("Remove sticker models")
                    .hint("Remove all downloaded sticker models")
                    .shown(Rule::Fact(Fact::HasStickerModels))
                    .danger(&[question(
                        "Remove Models",
                        "Remove all downloaded local sticker models?\n\nDownload a model again before making more stickers.",
                        "Remove",
                    )]),
            )
            .with(
                button("Uninstall rembg", "uninstall-sticker-runtime")
                    .name("Uninstall sticker runtime")
                    .hint("Remove the local sticker runtime")
                    .shown(Rule::Fact(Fact::HasStickerRuntime))
                    .danger(&[question(
                        "Uninstall rembg",
                        "Uninstall the {0} runtime?\n\nDownloaded models stay available, but this runtime will need to be installed again before local sticker captures can use it.",
                        "Uninstall",
                    )]),
            )],
    )
    .shown(is(PROVIDER, LOCAL));
    advanced.fold = Some("Advanced model actions");
    vec![
        group(
            "Provider",
            vec![
                row(
                    '\u{e91b}',
                    "Sticker provider",
                    "What removes the background.",
                    counted(PROVIDER, &["None", "Remove.bg", "Photoroom", "Local model"]),
                ),
                key("remove.bg API key", "StickerUploadSettings.RemoveBgApiKey", &[1]),
                key("Photoroom API key", "StickerUploadSettings.PhotoroomApiKey", &[2]),
            ],
        ),
        group(
            "Local models",
            vec![
                row(
                    '\u{e950}',
                    "Run on",
                    "Use the processor, or an NVIDIA graphics card.",
                    counted(RUNS_ON, &["CPU", "GPU (CUDA)"]).name("Sticker execution mode"),
                )
                .shown(not(Rule::System(System::Mac))),
                row(
                    '\u{e964}',
                    "CPU model",
                    "The model used on the processor.",
                    engine("StickerUploadSettings.LocalCpuEngine", "Sticker CPU model"),
                )
                .shown(is(RUNS_ON, &[0])),
                row(
                    '\u{e950}',
                    "GPU model",
                    "The model used on the graphics card.",
                    engine("StickerUploadSettings.LocalGpuEngine", "Sticker GPU model"),
                )
                .shown(is(RUNS_ON, &[1])),
                row(
                    '\u{e896}',
                    "Local model",
                    "Download a model to create stickers. OddSnap also installs the required runtime.",
                    button("Copy details", "copy-sticker-error")
                        .name("Copy sticker setup details")
                        .hint("Copy sticker setup error details")
                        .shown(Rule::Fact(Fact::StickerSetupFailed)),
                )
                .with(
                    button("Download model", "download-sticker-model")
                        .name("Download sticker model")
                        .hint("Download the selected local sticker model")
                        .later(&["Set up model", "Cancel", "Remove model"])
                        .danger(&[question(
                            "Remove sticker model",
                            "Remove the downloaded {0} sticker model?\n\nIt will need to be downloaded again before local sticker captures can use it.",
                            "Remove",
                        )]),
                )
                .live("sticker-model"),
            ],
        )
        .shown(is(PROVIDER, LOCAL)),
        advanced,
        group(
            "Output",
            vec![
                row('\u{e790}', "Add drop shadow", "Give generated stickers a subtle shadow.", switch("StickerUploadSettings.AddShadow")),
                row('\u{e9a6}', "Add white outline", "Add a clean border around generated stickers.", switch("StickerUploadSettings.AddStroke")),
            ],
        ),
    ]
}

fn history() -> Vec<Group> {
    vec![
        group(
            "Captures",
            vec![
                row('\u{e81c}', "Save capture history", "Keep captures available in the History page.", switch("SaveHistory")),
                row(
                    '\u{e916}',
                    "Auto-clear history",
                    "Old captures leave History. Files you saved stay where they are.",
                    counted("HistoryRetention", &["Never", "1 day", "7 days", "30 days", "3 months"]),
                ),
                row(
                    '\u{e74d}',
                    "Also delete the saved files",
                    "Auto-clear and Clear all move them to the Recycle Bin.",
                    switch("HistoryRetentionRecyclesFiles"),
                ),
            ],
        ),
        group(
            "Search",
            vec![
                row(
                    '\u{e721}',
                    "Show image search bar",
                    "Display the search bar in the image browser.",
                    switch("ShowImageSearchBar"),
                ),
                row(
                    '\u{e8b9}',
                    "Find screenshots by their text",
                    "Windows reads the text in new screenshots, in the background on this PC.",
                    switch("AutoIndexImages"),
                ),
                row(
                    '\u{e8fd}',
                    "Search index",
                    "Manage or rebuild the search index cache.",
                    button("Reset cache", "reset-search-index")
                        .name("Reset image search cache")
                        .hint("Reset the image search index cache")
                        .danger(&[question(
                            "Reset Image Indexes",
                            "Reset the image OCR/search index?\n\nThis rebuilds screenshot search data in the background.",
                            "Reset",
                        )]),
                )
                .live("search-index"),
                row(
                    '\u{e946}',
                    "Show search diagnostics",
                    "Show diagnostics and performance info in search.",
                    switch("ShowImageSearchDiagnostics"),
                ),
            ],
        ),
    ]
}

fn about() -> Vec<Group> {
    let link = |icon: Icon, title, description, url| Row {
        icon: Some(icon),
        ..info(None, title, description).with(control(Link(url), Setting::None))
    };
    let needed = |icon, title, action, page, why, live| Row {
        web: Some(page),
        ..row(icon, title, "Checking...", button("Check now", action).hint(why).later(&["Install", "Update", "Cancel", "Checking..."]))
            .live(live)
    };
    vec![
        group(
            "Updates and dependencies",
            vec![
                row(
                    '\u{e9d5}',
                    "OddSnap",
                    "",
                    button("Check now", "check-for-updates")
                        .name("Check for updates")
                        .hint("Check for updates")
                        .later(&["Checking..."]),
                )
                .with(
                    button("Open release", "update")
                        .name("Open or install update")
                        .hint("Open or install the latest release")
                        .later(&["Update", "Cancel", "Updating..."])
                        .shown(Rule::Fact(Fact::NewVersion)),
                )
                .live("update"),
                needed(
                    '\u{e714}',
                    "FFmpeg",
                    "ffmpeg",
                    "https://ffmpeg.org/download.html",
                    "Needed to record MP4, WebM and MKV.",
                    "ffmpeg",
                ),
                needed(
                    '\u{e943}',
                    "Python",
                    "python",
                    "https://www.python.org/downloads/",
                    "Needed for stickers and offline translation.",
                    "python",
                ),
                row(
                    '\u{e895}',
                    "Automatically check for updates",
                    "Notify when a newer OddSnap release is available.",
                    switch("AutoCheckForUpdates"),
                )
                .shown(not(Rule::Fact(Fact::StoreVersion))),
            ],
        ),
        group(
            "Help",
            vec![
                // The whole row is the button.
                row('\u{e768}', "How it works", "Watch how to draw on the screen and capture it.", button("", "how-it-works")),
                link(
                    Icon::Glyph('\u{ebe8}'),
                    "Issues",
                    "Report bugs or request features",
                    "https://github.com/jasperdevs/odd-snap/issues",
                ),
                row(
                    '\u{e9f9}',
                    "Diagnostic logs",
                    "Keep a log file to help troubleshoot problems.",
                    switch("WriteDiagnosticLogs"),
                ),
            ],
        ),
        group(
            "Links",
            vec![
                link(GITHUB, "Source code", "GitHub repository", "https://github.com/jasperdevs/odd-snap"),
                link(
                    Icon::Glyph('\u{e896}'),
                    "Releases",
                    "Download the latest version",
                    "https://github.com/jasperdevs/odd-snap/releases/latest",
                )
                .shown(not(Rule::Fact(Fact::StoreVersion))),
                link(Icon::Glyph('\u{e8a5}'), "License", "GPL-3.0", "https://github.com/jasperdevs/odd-snap/blob/main/LICENSE"),
            ],
        ),
        group(
            "Support",
            vec![
                link(KO_FI, "Ko-fi", "Support development with Ko-fi", "https://ko-fi.com/T6T71X9ZAM"),
                link(PAYPAL, "PayPal", "Send a one-time donation", "https://www.paypal.com/paypalme/9KGFX"),
            ],
        ),
        group(
            "Uninstall",
            vec![row(
                '\u{e74d}',
                "Uninstall OddSnap",
                "Remove OddSnap and its settings. Your captures in Pictures stay.",
                button("Uninstall", "uninstall").hint("Start the OddSnap uninstall flow").danger(&[question(
                    "Confirm uninstall",
                    "Uninstall OddSnap? This will remove the app data and try to remove the app folder.",
                    "Uninstall",
                )]),
            )],
        ),
        // The logo is before it, and the version is before this text.
        group("", vec![info(None, "OddSnap", "Free and open source screenshot tool").live(crate::VERSION)]),
    ]
}
