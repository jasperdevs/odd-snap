//! What the History page and the window with the recent captures show and do, on every system. Nothing in here opens a
//! window: a part per system shows it, tells what the user did, and does what the app is asked for.
//!
//! `Page` is the list with its filters, search and selection, `layout` says where its cards go, `Thumbnails` makes the
//! small pictures on threads of its own, `Indexer` reads the text of screenshots for the search, and `Recent` is the
//! small window. Texts are those of the C# app, because they are the keys of the translations.

mod cards;
mod dates;
mod indexer;
mod layout;
mod notes;
mod page;
mod recent;
mod say;
mod tabs;
#[cfg(test)]
mod testing;
mod thumbnails;

pub use cards::{badge_of, info, kind_name, lines_of, menu, Action, Ai, Info, Line, Menu, MenuItem};
pub use dates::{ago, day_title, size, Dates, English};
pub use indexer::{diagnostics, match_text, Indexer, Progress, Reads, Status};
pub use layout::{arrange, text_lines, Heights, Layout, Place, Placed, HEADING};
pub use notes::{code_name, code_shape, color_of, color_text, link_in, long_text, Code, LongText};
pub use page::{Buttons, Data, Empty, Item, Page, Question, Search, SearchButton, State};
pub use recent::{Hit, Key, Recent, RecentAction, Shown};
pub use say::{after_upload, copied, copy_failed, delete_failed, missing, note_copied, open_failed, Opens, Said, Upload};
pub use tabs::{Tab, Uploads, Words};
pub use thumbnails::{make, too_dark, Small, Source, Thumbnails, WIDTH};
