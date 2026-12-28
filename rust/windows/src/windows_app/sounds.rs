//! The sounds of the app, and choosing them in the settings.

use super::*;
use oddsnap_sounds::{own, wave, windows::Windows, Pack};

/// The volume is heard once the slider rests, not at every step.
pub(super) const RESTS: usize = 4;
/// The setting with the user's own file.
pub(super) const OWN: &str = "CustomCaptureSoundPath";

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
    events::timer(RESTS, wave::VOLUME_RESTS.as_millis() as u32);
}

pub(super) fn preview(app: &App) {
    events::stop_timer(RESTS);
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
    let chosen = path.clone();
    app.sounds.check_file(&path, move |sound| {
        let is_good = sound.is_ok();
        run_here(move |app| checked(app, chosen, is_good));
    });
}

/// The file was tried.
fn checked(app: &App, path: String, is_good: bool) {
    if !is_good {
        let message = Message { kind: Kind::Error, title: app.text(own::NOT_SUPPORTED), body: app.text(own::TRY_ANOTHER), ..Default::default() };
        return app.show(message);
    }
    let mut new = app.values.borrow().clone();
    new.set(OWN, path.into());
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
