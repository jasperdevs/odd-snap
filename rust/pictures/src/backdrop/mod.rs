//! Puts a screenshot in a frame, on a background.

mod balance;
mod colors;
mod frames;
mod render;
mod style;
mod waves;

pub use render::{place, render, render_background};
pub use style::{backgrounds, remember, Frame, Placement, Shape, Style, FRAMES, OWN_COLORS_AT_FIRST, PLACEMENTS, SHAPES};
