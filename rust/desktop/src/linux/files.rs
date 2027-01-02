//! Files and folders, and the clock.

use super::{data_home, events, portal, programs, this_pc, translate, window_list, x};
use crate::events::Handle;
use crate::files::Types;
use crate::plain::trash;
use gtk4::prelude::*;
use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;
use zbus::zvariant::{OwnedValue, Value};

type Options = HashMap<&'static str, OwnedValue>;

fn add(options: &mut Options, name: &'static str, value: impl Into<Value<'static>>) {
    if let Ok(value) = value.into().try_into() {
        options.insert(name, value);
    }
}

/// Every file is allowed when there are no endings. The portal wants patterns, and they count for large letters too.
fn patterns(types: Types) -> Vec<(String, Vec<(u32, String)>)> {
    let either = |ending: &str| ending.chars().map(|letter| if letter.is_ascii_alphabetic() { format!("[{}{}]", letter.to_ascii_lowercase(), letter.to_ascii_uppercase()) } else { letter.to_string() }).collect::<String>();
    let one = |(name, endings): &(&str, &[&str])| {
        let all = if endings.is_empty() { vec![(0, "*".to_owned())] } else { endings.iter().map(|ending| (0, format!("*.{}", either(ending)))).collect() };
        ((*name).to_owned(), all)
    };
    types.iter().map(one).collect()
}

enum Wish<'a> {
    Save { name: &'a str, folder: Option<&'a Path> },
    Open,
}

fn ask(owner: Handle, title: &str, wish: Wish, types: Types) -> Option<PathBuf> {
    let mut options = Options::new();
    add(&mut options, "modal", true);
    let filters = patterns(types);
    if !filters.is_empty() {
        add(&mut options, "filters", filters);
    }
    if let Wish::Save { name, folder } = &wish {
        add(&mut options, "current_name", (*name).to_owned());
        if let Some(folder) = folder {
            // It wants the end that texts have in C.
            let bytes: Vec<u8> = folder.as_os_str().as_bytes().iter().copied().chain([0]).collect();
            add(&mut options, "current_folder", bytes);
        }
    }
    let parent = if owner.is_null() { String::new() } else { format!("x11:{:x}", owner.0) };
    let method = if matches!(wish, Wish::Open) { "OpenFile" } else { "SaveFile" };
    portal::choose_files(method, parent, title.to_owned(), options).unwrap_or_else(|| ask_gtk(title, wish, types))
}

/// Where there is no portal, that of GTK is enough.
fn ask_gtk(title: &str, wish: Wish, types: Types) -> Option<PathBuf> {
    if !gtk4::is_initialized() {
        return None;
    }
    let action = if matches!(wish, Wish::Open) { gtk4::FileChooserAction::Open } else { gtk4::FileChooserAction::Save };
    let dialog = gtk4::FileChooserNative::new(Some(title), gtk4::Window::NONE, action, None, None);
    if let Wish::Save { name, folder } = wish {
        dialog.set_current_name(name);
        if let Some(folder) = folder {
            let _ = dialog.set_current_folder(Some(&gtk4::gio::File::for_path(folder)));
        }
    }
    for (name, all) in patterns(types) {
        let filter = gtk4::FileFilter::new();
        filter.set_name(Some(&name));
        all.iter().for_each(|(_, pattern)| filter.add_pattern(pattern));
        dialog.add_filter(&filter);
    }
    let answer: Rc<Cell<Option<bool>>> = Rc::default();
    let said = answer.clone();
    dialog.connect_response(move |_, response| said.set(Some(response == gtk4::ResponseType::Accept)));
    dialog.show();
    events::wait_until(&|| answer.get().is_some());
    let path = dialog.file().and_then(|file| file.path()).filter(|_| answer.get() == Some(true));
    dialog.destroy();
    path
}

pub fn ask_where_to_save(owner: Handle, now: Option<&Path>, is_new: bool) -> Option<PathBuf> {
    const TYPES: Types = &[("PNG", &["png"]), ("JPEG", &["jpg", "jpeg"]), ("WebP", &["webp"]), ("BMP", &["bmp"]), ("PDF", &["pdf"])];
    let name = now.and_then(Path::file_name).map_or("screenshot.png".into(), OsStr::to_string_lossy);
    // The type of the picture comes first, because that is the one that is chosen.
    let ending = now.and_then(Path::extension).map(|ending| ending.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mut types = TYPES[..if is_new { 4 } else { 5 }].to_vec();
    types.sort_by_key(|(_, endings)| !endings.contains(&ending.as_str()));
    save(owner, &name, now.and_then(Path::parent), &types, "png")
}

pub fn ask_to_save(owner: Handle, name: &str, types: Types, ending: &str) -> Option<PathBuf> {
    // With a folder in it, that is where the dialog begins. The name alone goes in the field.
    let path = Path::new(name);
    let own = path.file_name().map_or(name.into(), OsStr::to_string_lossy);
    save(owner, &own, path.parent(), types, ending)
}

fn save(owner: Handle, name: &str, folder: Option<&Path>, types: Types, ending: &str) -> Option<PathBuf> {
    let path = ask(owner, &translate("Save"), Wish::Save { name, folder: folder.filter(|folder| folder.is_dir()) }, types)?;
    // The desktops do not add one themselves. With it, the name can be one that is there already, and nobody was asked.
    // In "shot 10.30" the last part is not one.
    let has_one = path.extension().is_some_and(|own| {
        let own = own.to_string_lossy().to_lowercase();
        own == ending || types.iter().any(|(_, endings)| endings.contains(&"*") || endings.contains(&own.as_str()))
    });
    if has_one || ending.is_empty() {
        return Some(path);
    }
    let whole = path.with_file_name(format!("{}.{ending}", path.file_name()?.to_string_lossy()));
    if whole.exists() {
        let stem = path.file_name()?.to_string_lossy().into_owned();
        return Some(oddsnap_core::file_name::available(path.parent()?, &stem, ending));
    }
    Some(whole)
}

pub fn ask_to_open(owner: Handle, title: &str, types: Types) -> Option<PathBuf> {
    let title = if title.is_empty() { translate("Open") } else { title.to_owned() };
    ask(owner, &title, Wish::Open, types)
}

pub fn open(what: &str) -> bool {
    // They end soon when nothing opens this. One that goes on has opened something.
    let opens = |program, arguments: &[&OsStr]| programs::start_and_look(program, arguments, std::time::Duration::from_secs(1));
    opens("xdg-open", &[OsStr::new(what)]) || opens("gio", &[OsStr::new("open"), OsStr::new(what)])
}

pub fn show_in_folder(path: &Path) {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    std::thread::spawn(move || {
        if !portal::show_in_folder(&path) {
            if let Some(folder) = path.parent() {
                open(&folder.to_string_lossy());
            }
        }
    });
}

pub fn recycle(path: &Path) -> std::io::Result<bool> {
    let now = this_pc::local(SystemTime::now()).and_then(|time| time.format("%Y-%m-%dT%H:%M:%S").ok()).map(String::from).unwrap_or_default();
    trash::take(path, &data_home().join("Trash"), &now).map(|()| true)
}

pub fn process_in_front() -> String {
    let of = || {
        let (x, window) = (x::any()?, window_list::active()?);
        let process = x.number(window, "_NET_WM_PID");
        let program = process.and_then(|process| std::fs::read_link(format!("/proc/{process}/exe")).ok());
        let name = program.and_then(|program| Some(program.file_name()?.to_string_lossy().into_owned()));
        // The program of another user, or one in a box of its own, is not known.
        name.or_else(|| x.text(window, "WM_CLASS")?.split('\0').nth(1).map(str::to_owned))
    };
    of().unwrap_or_default()
}

pub fn seconds_here(moment: SystemTime) -> (i64, i32) {
    let seconds = moment.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
    (seconds, this_pc::local(moment).map_or(0, |time| time.utc_offset().as_seconds() as i32))
}

pub fn delete_asked(path: &Path) -> Result<bool, i32> {
    let gone = recycle(path).and_then(|is_recycled| if is_recycled { Ok(()) } else { std::fs::remove_file(path) });
    gone.map(|()| true).map_err(|error| error.raw_os_error().unwrap_or(0))
}

pub fn is_in_use(_path: &Path) -> bool {
    false
}
