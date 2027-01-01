//! What OddSnap does on every system. Nothing in here calls a system: a small part per system gives it pictures,
//! the pointer and the keyboard, and shows what it draws.
#![cfg_attr(test, allow(unused_must_use))]

pub mod area;
pub mod at_once;
pub mod bar;
pub mod beside;
pub mod canvas;
pub mod capture;
pub mod controls;
pub mod corners;
pub mod file_name;
pub mod flash;
pub mod geometry;
pub mod icons;
pub mod image;
pub mod jpeg_file;
pub mod key_names;
pub mod labels;
pub mod light;
pub mod log;
pub mod look;
pub mod message;
pub mod parts;
pub mod patient;
pub mod png_file;
pub mod prompt;
pub mod preview;
pub mod quick_bar;
pub mod read_text;
pub mod readable;
pub mod preview_buttons;
pub mod region;
pub mod settings;
pub mod shape;
pub mod sheets;
pub mod text;
pub mod tool_menu;
pub mod tools;
