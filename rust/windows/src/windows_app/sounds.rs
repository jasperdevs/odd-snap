//! The sounds of the app, and choosing them in the settings.

use super::*;
use oddsnap_sounds::{own, wave, windows::Windows, Pack};

/// A file chosen as the capture sound was tried. It brings a `Checked`.
pub(super) const CHECKED: u32 = WM_APP + 13;
/// The volume is heard once the slider rests, not at every step.
pub(super) const RESTS: usize = 4;
/// The setting with the user's own file.
pub(super) const OWN: &str = "CustomCaptureSoundPath";

pub(super) struct Checked {
    path: String,
    is_good: bool,
}

pub(super) fn new(values: &Values, log: &Arc<Log>) -> Arc<Sounds> {
    let log = log.clone();
    let sounds = Sounds::new(Windows, move |what| log.warning(&format!("sounds: {what}")));
    set(&sounds, values);
    Arc::new(sounds)
}

pub(super) fn set(sounds: &Sounds, values: &Values) {
    sounds.set_muted(values.is_on("MuteSounds"));
    sounds.set_volume(values.int("SoundVolume"));
    sounds.set_pack(pack(values));
    sounds.set_own_sound(values.text(OWN));
}

pub(super) fn pack(values: &Values) -> Pack {
    Pack::of(values.int("SoundPack"))
}

/// Whether a capture sounds different with these.
pub(super) fn are_other(old: &Values, new: &Values) -> bool {
    ["SoundPack", "SoundVolume", OWN].iter().any(|key| old.get(key) != new.get(key))
}

pub(super) fn preview_soon() {
    // SAFETY: the window belongs to this thread. Setting it again starts the wait anew.
    unsafe { SetTimer(TRAY_WINDOW.get(), RESTS, wave::VOLUME_RESTS.as_millis() as u32, None) };
}

pub(super) fn preview(app: &App) {
    // SAFETY: the window belongs to this thread.
    unsafe { KillTimer(TRAY_WINDOW.get(), RESTS) };
    let sounds = app.sounds.clone();
    app.sounds.show_capture(app.values.borrow().text(OWN), move |sound| sounds.preview(sound));
}

pub(super) fn choose(app: &App) {
    let endings = own::ENDINGS.map(|ending| format!("*.{ending}")).join(";");
    let types = format!("{}\0{endings}\0{}\0*.*\0", own::AUDIO_FILES, own::ALL_FILES);
    app.busy.set(true);
    let path = files::ask_to_open(settings::owner(), &app.text(own::CHOOSE), &types);
    app.busy.set(false);
    let Some(path) = path.map(|path| path.to_string_lossy().into_owned()) else { return };
    let window = TRAY_WINDOW.get() as isize;
    let chosen = path.clone();
    app.sounds.check_file(&path, move |sound| {
        let checked = Box::into_raw(Box::new(Checked { path: chosen, is_good: sound.is_ok() }));
        // SAFETY: as in `in_background`.
        unsafe {
            if PostMessageW(window as HWND, CHECKED, 0, checked as LPARAM) == 0 {
                drop(Box::from_raw(checked));
            }
        }
    });
}

pub(super) fn checked(app: &App, checked: Checked) {
    if !checked.is_good {
        let message = Message { kind: Kind::Error, title: app.text(own::NOT_SUPPORTED), body: app.text(own::TRY_ANOTHER), ..Default::default() };
        return app.show(message);
    }
    let mut new = app.values.borrow().clone();
    new.set(OWN, checked.path.into());
    // A file is only asked for with this pack, or to get to it.
    new.set("SoundPack", (Pack::ALL.len() as i64 - 1).into());
    if settings::replace(app, new) {
        preview_soon();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_of_the_sound_is_noticed_and_the_own_one_needs_a_file() {
        let old = Values::new(Usual { folder: PathBuf::new(), portable: false });
        let mut new = old.clone();
        new.set("MuteSounds", true.into());
        assert!(!are_other(&old, &new));
        new.set("SoundPack", 8.into());
        assert!(are_other(&old, &new) && pack(&new) == Pack::Custom);
        assert!(own::needs_file(pack(&new), new.text(OWN)));
        new.set(OWN, "a.wav".into());
        assert!(!own::needs_file(pack(&new), new.text(OWN)));
    }
}
