//! The picture of the sound for captures, in the button that plays it.

use crate::controls::Piece;
use crate::later::Timer;
use crate::look::Look;
use crate::window::{with, Window};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::Bool;
use objc2_app_kit::*;
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use oddsnap_pages::{Kind, PLAY_SOUND};

const FRAME: f64 = 1.0 / 60.0;
const TALLEST: f64 = 20.0;
/// The room for the sign that says play.
const SIGN: f64 = 24.0;

/// How high each bar is, and how much of it was heard.
pub type Bars = Vec<(f64, f64)>;

/// One picture, because a button has only one. Always from left to right, as the sound goes on.
fn picture(look: Look, bars: Bars) -> Retained<NSImage> {
    let scale = look.scale;
    let size = NSSize::new((SIGN + bars.len() as f64 * 4.0) * scale, TALLEST * scale);
    let sign = NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str("play.fill"), None);
    let draw = RcBlock::new(move |_: NSRect| {
        if let Some(sign) = &sign {
            let look = NSImageSymbolConfiguration::configurationWithPointSize_weight(13.0 * scale, weight())
                .configurationByApplyingConfiguration(&NSImageSymbolConfiguration::configurationWithHierarchicalColor(&NSColor::labelColor()));
            if let Some(sign) = sign.imageWithSymbolConfiguration(&look) {
                let has = sign.size();
                sign.drawInRect(NSRect::new(NSPoint::new(0.0, (size.height - has.height) / 2.0), has));
            }
        }
        for (n, (height, heard)) in bars.iter().enumerate() {
            let high = height * scale;
            let area = NSRect::new(NSPoint::new((SIGN + n as f64 * 4.0) * scale, (size.height - high) / 2.0), NSSize::new(2.0 * scale, high));
            let bar = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(area, scale, scale);
            NSColor::secondaryLabelColor().setFill();
            bar.fill();
            NSColor::controlAccentColor().colorWithAlphaComponent(*heard).setFill();
            bar.fill();
        }
        Bool::YES
    });
    let image = NSImage::imageWithSize_flipped_drawingHandler(size, false, &draw);
    // Its colors are other ones in the dark.
    image.setCacheMode(NSImageCacheMode::Never);
    image
}

fn weight() -> NSFontWeight {
    // SAFETY: the weight is one of the system.
    unsafe { NSFontWeightRegular }
}

impl Window {
    /// Again and again while it moves.
    pub fn draw_wave(&self) {
        self.wave_timer.take();
        let Some(built) = self.shown_page() else { return };
        let button = built.controls().find_map(|view| match (&view.control.kind, &view.piece) {
            (Kind::Button { action, .. }, Piece::Button(button)) if *action == PLAY_SOUND => Some(button.clone()),
            _ => None,
        });
        let Some(button) = button else { return };
        let Some((bars, moves)) = self.start.app.wave() else { return };
        let is_new = self.wave.borrow().as_ref() != Some(&bars);
        if is_new {
            button.setImage(Some(&picture(self.look.get(), bars.clone())));
            self.wave.replace(Some(bars));
        }
        if moves {
            self.wave_timer.replace(Some(Timer::after(FRAME, || with(Self::draw_wave))));
        }
    }
}
