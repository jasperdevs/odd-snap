use oddsnap_core::geometry::Point;
use oddsnap_core::image::Image;
use oddsnap_core::look::Look;

/// What drawings need to know about the settings and the screen.
#[derive(Clone, Copy, Debug)]
pub struct View {
    /// Rulers and magnifiers look like the bar, and handles are as large as elsewhere.
    pub look: Look,
    /// Only the size the user chose for the interface, without that of the monitor. Step numbers follow it.
    pub ui_scale: f32,
    /// Fonts of texts are in points. The C# app has the main monitor's number here, which is 96 at 100%.
    pub dpi: f32,
    /// The setting for a shadow and outline on lines and shapes.
    pub shadow: bool,
    /// How many pixels of the real picture one here stands for, when a large one is shown smaller. Rulers measure those.
    pub picture_scale: f32,
    /// Where moved drawings snap to. None is the middle of the picture.
    pub middle: Option<Point>,
    /// The setting for smooth pen strokes.
    pub smooth: bool,
    /// In the editor a cut makes the picture smaller. While capturing, what gets free turns black.
    pub cuts_shrink: bool,
}

/// How many pixels of the real picture one of its canvas stands for. The longer side says it: the other one can be only a
/// few pixels, and what rounding does to those would put drawings somewhere else at the end of a long picture.
pub fn shown_scale(real: &Image, canvas: &Image) -> f32 {
    let (real, canvas) = if real.width >= real.height { (real.width, canvas.width) } else { (real.height, canvas.height) };
    real.max(1) as f32 / canvas.max(1) as f32
}

impl View {
    pub fn new(look: Look) -> Self {
        Self { look, ui_scale: 1.0, dpi: 96.0, shadow: true, picture_scale: 1.0, middle: None, smooth: true, cuts_shrink: false }
    }

    /// The pixels of a font size in points.
    pub(crate) fn font(&self, points: f32) -> f32 {
        points * self.dpi / 72.0
    }

    pub(crate) fn scaled(&self, size: f32) -> f32 {
        size * self.look.scale
    }

    pub(crate) fn is_dark(&self) -> bool {
        self.look.text.r > 127
    }

    /// Whether finished drawings look the same with both.
    pub(crate) fn looks_like(&self, other: &Self) -> bool {
        let all = |v: &Self| (v.look.surface, v.look.text, v.look.accent, v.shadow, [v.look.scale, v.ui_scale, v.dpi, v.picture_scale]);
        all(self) == all(other)
    }
}
