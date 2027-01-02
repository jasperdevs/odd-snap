//! Everything about drawings on a capture that is not a window: what they are, picking and changing them, undo, how
//! they look, and the file they are kept in.

pub mod document;
pub mod drawing;
pub mod drawings;
mod hit;
mod paint;
pub mod painter;
pub mod path;
mod random;
mod sketch;
pub mod surface;
#[cfg(test)]
mod tests;
pub mod turn;
pub mod view;

pub use surface::scaled as surface_scaled;
pub use surface::Surface;

pub use document::{Backdrop, Document, Picture};
pub use drawing::{Drawing, Kind, Text, TextBox};
pub use drawings::{Drawings, Modifiers, Pressed, Sight, Style, Tool, Typed};
pub use painter::Painter;
pub use view::{shown_scale, View};
