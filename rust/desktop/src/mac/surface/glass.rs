//! Glass behind a surface that OddSnap draws: Liquid Glass since macOS 26, and before that the blur of menus. macOS draws it,
//! so it also follows what the user chose about how see-through things are.

use super::{appearance, find, Own};
use crate::events::Handle;
use crate::system::rules::glass::{Glass, VEIL};
use crate::system::kit::{main_thread, place_of, space};
use crate::system::rules::places::Area;
use objc2::rc::Retained;
use objc2::runtime::AnyClass;
use objc2_app_kit::*;
use oddsnap_core::geometry::Rect;
use oddsnap_core::look::{Look, SURFACE_RADIUS};
use std::cell::{Cell, RefCell};

#[derive(Default)]
pub struct Behind {
    glass: RefCell<Option<(Glass, Retained<NSView>)>>,
    /// All of the picture has to be made anew for it.
    is_new: Cell<bool>,
}

fn is_liquid() -> bool {
    AnyClass::get(c"NSGlassEffectView").is_some()
}

fn make(radius: f64) -> Retained<NSView> {
    let main = main_thread();
    if is_liquid() {
        let view = NSGlassEffectView::new(main);
        view.setCornerRadius(radius);
        return Retained::into_super(view);
    }
    let view = NSVisualEffectView::new(main);
    view.setMaterial(NSVisualEffectMaterial::Popover);
    view.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
    view.setState(NSVisualEffectState::Active);
    view.setWantsLayer(true);
    if let Some(layer) = view.layer() {
        layer.setCornerRadius(radius);
        layer.setMasksToBounds(true);
    }
    Retained::into_super(view)
}

impl Behind {
    /// Whether the whole picture has to be drawn, once.
    pub fn is_new(&self) -> bool {
        self.is_new.take()
    }

    pub fn seen_through(&self, pixels: &[u32], width: i32, part: Rect) -> Option<Vec<u32>> {
        self.glass.borrow().as_ref().map(|(glass, _)| glass.seen_through(pixels, width, part))
    }

    /// The glass goes where the window has it now.
    pub fn lay_out(&self, own: &Own) {
        let glass = self.glass.borrow();
        let Some((Glass { area, .. }, view)) = &*glass else { return };
        let (space, inside) = (space(), own.view.frame());
        let (w, h) = (space.length(area.w), space.length(area.h));
        let (x, y) = (inside.origin.x + space.length(area.x), inside.origin.y + inside.size.height - space.length(area.bottom()));
        view.setFrame(place_of(Area { x, y, w, h }));
    }

    fn set(&self, own: &Own, look: &Look, area: Rect, solid: &[Rect]) {
        let mut kept = self.glass.borrow_mut();
        let is_same = match &*kept {
            Some((glass, _)) => (glass.area, glass.surface, &*glass.solid) == (area, look.surface, solid),
            None => area.is_empty(),
        };
        if is_same {
            return;
        }
        self.is_new.set(true);
        if let Some((_, view)) = kept.take() {
            view.removeFromSuperview();
        }
        let content = own.window.contentView().filter(|_| !area.is_empty());
        if let Some(content) = content {
            let view = make(space().length(look.px(SURFACE_RADIUS)));
            view.setAppearance(appearance(look.is_dark()).as_deref());
            content.setWantsLayer(true);
            content.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Below, Some(&own.view));
            let veil = if is_liquid() { VEIL } else { 0 };
            *kept = Some((Glass { area, solid: solid.to_vec(), surface: look.surface, veil }, view));
        }
        drop(kept);
        self.lay_out(own);
        own.window.invalidateShadow();
    }
}

pub fn set_glass(window: Handle, look: &Look, area: Rect, solid: &[Rect]) {
    if let Some(own) = find(window).filter(|own| own.start.blends) {
        own.glass.set(&own, look, area, solid);
    }
}
