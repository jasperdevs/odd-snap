//! Shows a recording and changes it: both ends, cuts in the middle, speed, captions and the size of the file. As in
//! `RecordingEditorWindow.cs` and `CaptionPanel.cs`.
//!
//! It opens no files. A [`Film`] gives it the pictures and plays the sound, and [`RecordingAsk`] says what else it needs.

mod caption_list;
mod timeline_bar;
#[cfg(test)]
mod tests;

pub use timeline_bar::{wants as strip_wants, PICTURE_WIDTH as STRIP_WIDTH};

use crate::board::{Cursor, Mouse, MouseButton, What};
use crate::form::{Control, Event, Form, Id, Paint, Skin, Step, ABOVE, EDGE, HEIGHT};
use crate::ink::{body, faded, floats, secondary, Icons, Ink, Side};
use crate::keys;
use crate::line;
use crate::menu::{Entry, Menu};
use crate::pane::{Pane, Reaction, Want};
use crate::questions::file_size;
use caption_list::{CaptionList, Then};
use oddsnap_core::canvas::Canvas;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::look::{Color, Look};
use oddsnap_core::readable::{Readable, Role};
use oddsnap_core::text::Style;
use oddsnap_drawing::Modifiers;
use oddsnap_pictures::scale;
use oddsnap_recording::captions::{arrange, for_result, Caption, LettersOf};
use oddsnap_recording::export::{Plan, RecordingInfo, LIMITS};
use oddsnap_recording::player::{fit_into, Frame};
use oddsnap_recording::timeline::{Timeline, SPEEDS};
use oddsnap_recording::{Error, Size};
use std::time::Duration;
use timeline_bar::{format_speed, format_time, TimelineBar};

const BAR: i32 = 64;
const CAPTIONS_WIDTH: i32 = 300;
const NARROWEST: i32 = 760;
const GAP: i32 = 8;
/// How long the position rests until the sharp picture is read.
const SHARPEN_AFTER: u64 = 150;
const PLAY_TICK: u64 = 10;
/// Most screens have no room for more, and it is enough to follow the mouse.
const PICTURES_PER_SECOND: f64 = 12.0;
const MOST_PICTURES: f64 = 600.0;
const MEGABYTE: u64 = 1_000_000;

const PLAY: Id = ("play", 0);
const SPLIT: Id = ("split", 0);
const REMOVE: Id = ("remove", 0);
const SPEED: Id = ("speed", 0);
const CAPTIONS: Id = ("captions", 0);
const UNDO: Id = ("undo", 0);
const REDO: Id = ("redo", 0);
const LIST: Id = ("list", 0);
const DOWNLOAD: Id = ("download", 0);
const AGAIN: Id = ("again", 0);
const SAVE_CAPTIONS: Id = ("save captions", 0);
const SAVE: Id = ("save", 0);
const SAVE_AS_NEW: Id = ("save as new", 0);
const CANCEL: Id = ("cancel", 0);
const DELETE: Id = ("delete", 0);
const SIZE: Id = ("size", 0);
const TOOLS: [Id; 5] = [PLAY, SPLIT, REMOVE, SPEED, CAPTIONS];
const ANSWERS: [Id; 3] = [SAVE, SAVE_AS_NEW, CANCEL];

const SPEED_IDS: [&str; SPEEDS.len()] = ["speed 0", "speed 1", "speed 2", "speed 3", "speed 4", "speed 5", "speed 6"];
/// The first one is any size.
const SIZE_IDS: [&str; LIMITS.len() + 1] = ["size 0", "size 1", "size 2", "size 3", "size 4", "size 5", "size 6", "size 7"];

/// The pictures and the sound of the recording. Nothing here may take long: what has to be read comes back later.
pub trait Film {
    /// Starts to read pictures for playing, from a moment on.
    fn play(&mut self, from: Duration, speed: f64, size: Size);
    /// How far they reach that were read so far.
    fn read_until(&self) -> Duration;
    /// Where they ended, once there are no more.
    fn ended_at(&self) -> Option<Duration>;
    /// The one for a moment, when there is a newer one than before.
    fn take(&mut self, time: Duration) -> Option<Frame>;
    /// Its memory can be used again.
    fn give_back(&mut self, frame: Frame);
    fn stop(&mut self);
    /// The sound plays where the picture is. Without `plays` it waits.
    fn follow_sound(&mut self, time: Duration, plays: bool);
    fn stop_sound(&mut self);
    /// Wants a small picture that is ready soon. It goes to `small`. Only the newest one counts.
    fn look(&mut self, number: u64, time: Duration);
    /// Wants a sharp picture. It goes to `sharp`. Only the newest one counts.
    fn sharpen(&mut self, number: u64, time: Duration, size: Size);
    /// The sharp picture is not needed anymore.
    fn stop_sharpening(&mut self);
}

/// What only the one who opened the window can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordingAsk {
    /// They were opened or closed, so `smallest` is another one. After opening, call `start_captions`.
    Captions { are_open: bool },
    /// Download the model if it is missing, and listen. Then `captions_written` or `captions_failed`.
    WriteCaptions,
    /// Save `captions_for_result` in a file of their own.
    SaveCaptions,
    /// Save `plan`. Then close the window, or call `failed`.
    Save { as_new: bool },
    Delete,
    Close,
}

pub struct RecordingSetup {
    pub info: RecordingInfo,
    /// Of the file.
    pub bytes: u64,
    /// It was just made, so closing the window keeps it as it is.
    pub is_new: bool,
    pub max_bytes: Option<u64>,
    /// Of the model for the captions.
    pub model_megabytes: u64,
    /// Between a number and its decimals.
    pub decimal: char,
    /// The window never has to be wider.
    pub screen_width: i32,
    pub film: Box<dyn Film>,
}

/// How many small pictures there are of each second.
pub fn pictures_per_second(duration: Duration) -> f64 {
    PICTURES_PER_SECOND.min(MOST_PICTURES / duration.as_secs_f64().max(1.0))
}

/// How many small pictures there will be.
pub fn picture_count(duration: Duration) -> usize {
    ((duration.as_secs_f64() * pictures_per_second(duration)).round_ties_even() as usize).max(1)
}

#[derive(Clone, Debug, PartialEq)]
enum Notice {
    None,
    NeedsModel,
    Downloading(f64),
    Listening(f64),
    Written,
    Failed(String),
}

struct Playing {
    speed: f64,
    /// When the position was moved last.
    at: u64,
}

/// A caption as it is on the picture now.
struct Shown {
    text: String,
    size: (i32, i32),
    area: Rect,
    /// Middle of each line.
    lines: Vec<(String, i32)>,
    font_size: f32,
    radius: f32,
}

pub struct RecordingEditor {
    form: Form,
    icons: Icons,
    info: RecordingInfo,
    bytes: u64,
    max_bytes: Option<u64>,
    decimal: char,
    screen_width: i32,
    film: Box<dyn Film>,
    bar: TimelineBar,
    past: Vec<Timeline>,
    future: Vec<Timeline>,

    stage: Rect,
    /// The picture as it was read, and as it is shown.
    picture: Option<Image>,
    fitted: Option<Image>,
    cannot_show: bool,
    /// Each picture that is wanted has a number, so an old one never replaces a newer one.
    wanted: u64,
    has_shown: u64,
    sharpen_at: Option<u64>,
    playing: Option<Playing>,
    now: u64,

    list: CaptionList,
    list_area: Rect,
    captions_are_open: bool,
    notice: Notice,
    progress_area: Rect,
    caption: Option<Shown>,

    /// How much of it is saved, once that is known.
    saving: Option<Option<f64>>,
    failure: Option<String>,
}

/// Over what is there. As large as its place.
fn put(to: &mut Canvas, image: &Image, at: Rect) {
    to.fill_round_with(at, 0.0, |x, y| {
        let [b, g, r, a] = image.pixels[((y - at.y) * image.width + x - at.x) as usize].to_le_bytes();
        Color::argb(a, r, g, b)
    });
}

fn is_blank(caption: &&Caption) -> bool {
    caption.text.trim().is_empty()
}

impl RecordingEditor {
    pub fn new(skin: Skin, setup: RecordingSetup) -> Self {
        let RecordingSetup { info, bytes, is_new, max_bytes, model_megabytes, decimal, screen_width, film } = setup;
        let mut form = Form::new(skin);
        form.tool(PLAY, "Play", "play", "Space", false);
        form.tool(SPLIT, "Split", "splitPart", "S", true);
        form.tool(REMOVE, "Remove part", "trash", "Del", true);
        let button = |icon| Control::Button { paint: Paint::Plain, icon: Some(icon), shows_name: true };
        form.add(SPEED, "Speed", button("speed"));
        let no_sound = form.skin.word("This recording has no sound");
        let captions = form.add(CAPTIONS, "Captions", button("captions"));
        if !info.has_sound {
            (captions.is_enabled, captions.tip_when_off, captions.tip) = (false, true, Some(no_sound));
        }
        form.tool(UNDO, "Undo", "undo", "Ctrl+Z", false);
        form.tool(REDO, "Redo", "redo", "Ctrl+Y", false);
        let download = form.skin.word("Download, {0} MB").replace("{0}", &model_megabytes.to_string());
        form.add_named(DOWNLOAD, download, Control::Button { paint: Paint::Accent, icon: None, shows_name: true });
        form.button(AGAIN, "Try again", Paint::Plain);
        form.add(LIST, "Captions", Control::Own);
        form.button(SAVE_CAPTIONS, "Save as .srt file", Paint::Plain);
        form.button(SAVE, "Save", Paint::Accent).tip = Some(keys::shown("Ctrl+S"));
        form.button(SAVE_AS_NEW, "Save as new", Paint::Plain).tip = Some(keys::shown("Ctrl+Shift+S"));
        form.button(CANCEL, if is_new { "Keep as is" } else { "Cancel" }, Paint::Plain);
        let [delete, size] = ["Move this recording to the Recycle Bin", "How large the file may get"].map(|tip| form.skin.word(tip));
        form.add(DELETE, "Delete", button("trash")).tip = Some(delete);
        form.add(SIZE, "Any size", button("smaller")).tip = Some(size);
        let mut window = Self {
            form,
            icons: Icons::default(),
            bar: TimelineBar::new(info.duration),
            info,
            bytes,
            max_bytes,
            decimal,
            screen_width,
            film,
            past: Vec::new(),
            future: Vec::new(),
            stage: Rect::EMPTY,
            picture: None,
            fitted: None,
            cannot_show: false,
            wanted: 0,
            has_shown: 0,
            sharpen_at: None,
            playing: None,
            now: 0,
            list: CaptionList::default(),
            list_area: Rect::EMPTY,
            captions_are_open: false,
            notice: Notice::None,
            progress_area: Rect::EMPTY,
            caption: None,
            saving: None,
            failure: None,
        };
        window.look_at_position();
        window.update();
        window
    }

    // What the one who opened it tells

    /// A small picture, as `Film::look` wanted it.
    pub fn small(&mut self, number: u64, picture: Image) -> Reaction<RecordingAsk> {
        if number <= self.has_shown {
            return Reaction::default();
        }
        self.has_shown = number;
        self.show_picture(picture)
    }

    /// A sharp picture, as `Film::sharpen` wanted it.
    pub fn sharp(&mut self, number: u64, frame: Frame) -> Reaction<RecordingAsk> {
        if number != self.wanted || self.playing.is_some() {
            return Reaction::default();
        }
        self.has_shown = number;
        self.show_picture(Image { pixels: frame.pixels, width: frame.size.w, height: frame.size.h })
    }

    /// One for the strip, when `strip_wants` it. `STRIP_WIDTH` pixels wide.
    pub fn strip_picture(&mut self, index: usize, picture: Image) -> Reaction<RecordingAsk> {
        self.bar.add_picture(index, picture_count(self.info.duration), picture);
        Reaction::redraw(self.bar.around(&self.form.skin.look))
    }

    /// There are no pictures of it.
    pub fn cannot_show(&mut self) -> Reaction<RecordingAsk> {
        self.cannot_show = true;
        Reaction::redraw(self.stage)
    }

    /// The captions were opened. `is_ready` when the model is there already.
    pub fn start_captions(&mut self, is_ready: bool) -> Reaction<RecordingAsk> {
        if self.is_writing() || !self.list.captions().is_empty() || !self.captions_are_open {
            return Reaction::default();
        }
        if is_ready {
            return self.write_captions();
        }
        self.notice = Notice::NeedsModel;
        self.everything()
    }

    /// How far it is with the captions, up to 1.
    pub fn captions_progress(&mut self, is_download: bool, done: f64) -> Reaction<RecordingAsk> {
        let is_same_step = matches!((&self.notice, is_download), (Notice::Downloading(_), true) | (Notice::Listening(_), false));
        self.notice = if is_download { Notice::Downloading(done) } else { Notice::Listening(done) };
        if is_same_step { Reaction::redraw(self.progress_area) } else { self.everything() }
    }

    pub fn captions_written(&mut self, captions: Vec<Caption>) -> Reaction<RecordingAsk> {
        self.notice = Notice::Written;
        self.list.show(captions, &self.form.skin);
        self.everything()
    }

    /// `why` is in the language of the user.
    pub fn captions_failed(&mut self, why: &str) -> Reaction<RecordingAsk> {
        self.notice = Notice::Failed(why.to_owned());
        self.everything()
    }

    /// How much is saved, up to 1.
    pub fn progress(&mut self, done: f64) -> Reaction<RecordingAsk> {
        if self.saving.is_none() {
            return Reaction::default();
        }
        self.saving = Some(Some(done));
        self.everything()
    }

    /// The recording is as it was, and the window can be used again.
    pub fn failed(&mut self, error: &Error) -> Reaction<RecordingAsk> {
        self.saving = None;
        let skin = &self.form.skin;
        self.failure = match error {
            Error::Cancelled => None,
            Error::TooLong | Error::OtherFfmpeg => Some(skin.word(&error.to_string())),
            Error::Other(_) => Some(skin.word("Saving failed. The recording is unchanged.")),
        };
        self.sharpen_soon();
        self.everything()
    }

    // What the one who opened it asks

    pub fn plan(&self) -> Plan {
        let captions = self.used_captions().iter().filter(|caption| !is_blank(caption)).cloned().collect();
        Plan { timeline: self.bar.timeline.clone(), captions, max_bytes: self.max_bytes }
    }

    pub fn captions_for_result(&self) -> Vec<Caption> {
        for_result(self.used_captions(), &self.bar.timeline)
    }

    pub fn has_changes(&self) -> bool {
        !self.bar.timeline.is_whole() || self.used_captions().iter().any(|caption| !is_blank(&caption))
    }

    pub fn is_saving(&self) -> bool {
        self.saving.is_some()
    }

    pub fn is_writing(&self) -> bool {
        matches!(self.notice, Notice::Downloading(_) | Notice::Listening(_))
    }

    fn used_captions(&self) -> &[Caption] {
        if self.captions_are_open { self.list.captions() } else { &[] }
    }

    // The picture

    fn everything(&mut self) -> Reaction<RecordingAsk> {
        self.update();
        Reaction { taken: true, ..Reaction::redraw(self.form.all()) }
    }

    /// Where the picture is. A small one is shown larger.
    fn place(&self) -> Rect {
        let (video, room) = (self.info.size, self.stage);
        if video.is_empty() || room.is_empty() {
            return Rect::EMPTY;
        }
        let (across, down) = (f64::from(room.w) / f64::from(video.w), f64::from(room.h) / f64::from(video.h));
        let scale = across.min(down);
        // As the player reads it, so it does not have to be scaled again.
        let read = self.read_size();
        let side = |side: i32, room: i32| ((f64::from(side) * scale).round() as i32).clamp(1, room);
        let near = |a: i32, b: i32| (a - b).abs() <= 2;
        let (w, h) = (side(video.w, room.w), side(video.h, room.h));
        let (w, h) = if near(w, read.w) && near(h, read.h) && read.w <= room.w && read.h <= room.h { (read.w, read.h) } else { (w, h) };
        Rect::new(room.x + (room.w - w) / 2, room.y + (room.h - h) / 2, w, h)
    }

    fn read_size(&self) -> Size {
        fit_into(self.info.size, f64::from(self.stage.w), f64::from(self.stage.h))
    }

    fn show_picture(&mut self, mut picture: Image) -> Reaction<RecordingAsk> {
        oddsnap_core::canvas::make_opaque(&mut picture.pixels);
        (self.picture, self.fitted) = (Some(picture), None);
        Reaction::redraw(self.stage)
    }

    /// The small pictures keep up with the mouse. Where it stops, the sharp one is shown.
    fn look_at_position(&mut self) {
        self.wanted += 1;
        self.film.look(self.wanted, self.bar.position);
        self.sharpen_soon();
    }

    fn sharpen_soon(&mut self) {
        self.film.stop_sharpening();
        // While it is saved nothing else may have the file open, or the result can't take its place.
        let can_sharpen = self.saving.is_none() && self.playing.is_none();
        self.sharpen_at = can_sharpen.then_some(self.now + SHARPEN_AFTER);
    }

    fn sharpen(&mut self) {
        self.sharpen_at = None;
        let size = self.read_size();
        if size.is_empty() {
            return;
        }
        // The very end has no picture of its own.
        let last = self.info.duration.saturating_sub(Duration::from_secs_f64(1.5 / self.info.fps.max(1.0)));
        let time = if last.is_zero() { self.bar.position } else { self.bar.position.min(last) };
        // A small one that is still on its way does not replace it.
        self.film.sharpen(self.wanted, time, size);
    }

    // Playing

    fn toggle_playing(&mut self) -> Reaction<RecordingAsk> {
        if self.playing.is_some() {
            self.pause();
            return self.everything();
        }
        let timeline = &self.bar.timeline;
        if timeline.next_kept(self.bar.position + Duration::from_millis(60)).is_none() {
            if let Some((first, _)) = timeline.next_kept(Duration::ZERO) {
                self.bar.move_to(first);
            }
        }
        if let Some((time, speed)) = self.bar.timeline.next_kept(self.bar.position) {
            self.sharpen_at = None;
            self.film.stop_sharpening();
            self.play_from(time, speed);
        }
        self.everything()
    }

    fn play_from(&mut self, time: Duration, speed: f64) {
        self.playing = Some(Playing { speed, at: self.now });
        self.bar.move_to(time);
        let size = self.read_size();
        self.film.play(time, speed, size);
    }

    fn stop_playing(&mut self) {
        if self.playing.take().is_some() {
            self.film.stop_sound();
            self.film.stop();
        }
    }

    /// The next picture. Returns what looks different.
    fn play_on(&mut self) -> Rect {
        let Some(playing) = &mut self.playing else { return Rect::EMPTY };
        let passed = Duration::from_millis(self.now.saturating_sub(playing.at));
        playing.at = self.now;
        let (speed, position) = (playing.speed, self.bar.position);
        let mut reached = position + passed.mul_f64(speed);
        // On a slow PC it takes longer instead of leaving the sound without its picture.
        let read = self.film.read_until();
        let waits = reached >= read;
        if waits {
            reached = read.max(position);
        }
        let Some((time, next_speed)) = self.bar.timeline.next_kept(reached) else {
            self.stop_playing();
            self.sharpen_soon();
            self.update();
            return self.form.all();
        };
        if time > reached || next_speed != speed {
            // Over a cut, or into a part with another speed.
            self.film.stop_sound();
            self.play_from(time, next_speed);
            return self.moved_on();
        }
        self.bar.move_to(time);
        // Only at normal speed: faster speech is hard to follow without changing its pitch, which the result does.
        self.film.follow_sound(time, speed == 1.0 && !waits);
        let moved = self.moved_on();
        if let Some(mut frame) = self.film.take(time) {
            // A small one that was wanted before is too late.
            self.wanted += 1;
            self.has_shown = self.wanted;
            let old = self.picture.take();
            let size = frame.size;
            let shown = self.show_picture(Image { pixels: std::mem::take(&mut frame.pixels), width: size.w, height: size.h });
            if let Some(old) = old {
                self.film.give_back(Frame { pixels: old.pixels, ..frame });
            }
            return moved.union(shown.redraw);
        }
        // Better than nothing until it has begun, and when the recording can't be read further.
        let has_no_more = self.film.ended_at().is_some_and(|end| time > end + Duration::from_millis(500));
        if self.picture.is_none() || has_no_more {
            self.wanted += 1;
            self.film.look(self.wanted, time);
        }
        moved
    }

    /// The position is another one while it plays. Only a little looks different then.
    fn moved_on(&mut self) -> Rect {
        let mut redraw = self.bar.around(&self.form.skin.look);
        let can_split = self.bar.timeline.can_split_at(self.bar.position);
        let split = self.form.item_mut(SPLIT);
        if split.is_enabled != can_split {
            split.is_enabled = can_split;
            redraw = redraw.union(self.form.area(SPLIT));
        }
        if self.show_caption() {
            redraw = redraw.union(self.stage);
        }
        redraw
    }

    fn go_to(&mut self, time: Duration) -> Reaction<RecordingAsk> {
        self.stop_playing();
        self.bar.move_to(time);
        self.bar.selected = self.bar.timeline.index_at(self.bar.position);
        self.look_at_position();
        self.everything()
    }

    // Changes

    fn change(&mut self, timeline: Timeline) -> Reaction<RecordingAsk> {
        if timeline != self.bar.timeline {
            self.remember(self.bar.timeline.clone());
            self.bar.set_timeline(timeline);
        }
        self.everything()
    }

    fn remember(&mut self, before: Timeline) {
        self.past.push(before);
        self.changed();
    }

    fn changed(&mut self) {
        self.future.clear();
        self.failure = None;
    }

    fn travel(&mut self, forward: bool) -> Reaction<RecordingAsk> {
        let (from, to) = if forward { (&mut self.future, &mut self.past) } else { (&mut self.past, &mut self.future) };
        // A drag that is not over yet would start from what is gone.
        if self.bar.is_held() {
            return Reaction { taken: true, ..Reaction::default() };
        }
        let Some(timeline) = from.pop() else { return Reaction { taken: true, ..Reaction::default() } };
        to.push(self.bar.timeline.clone());
        self.failure = None;
        self.stop_playing();
        self.bar.set_timeline(timeline);
        self.look_at_position();
        self.everything()
    }

    fn split(&mut self) -> Reaction<RecordingAsk> {
        let position = self.bar.position;
        if !self.bar.timeline.can_split_at(position) || self.bar.is_held() {
            return Reaction { taken: true, ..Reaction::default() };
        }
        self.pause();
        let _ = self.change(self.bar.timeline.split_at(position));
        self.bar.selected = self.bar.timeline.index_at(position);
        self.everything()
    }

    fn remove_or_restore(&mut self) -> Reaction<RecordingAsk> {
        if !self.form.item(REMOVE).is_enabled || self.bar.is_held() {
            return Reaction { taken: true, ..Reaction::default() };
        }
        self.pause();
        let part = self.bar.selected;
        self.change(self.bar.timeline.with_removed(part, !self.bar.timeline.parts[part].removed))
    }

    /// Stops playing where it is, and shows that sharp.
    fn pause(&mut self) {
        if self.playing.is_some() {
            self.stop_playing();
            self.sharpen_soon();
        }
    }

    fn set_end(&mut self, is_start: bool) -> Reaction<RecordingAsk> {
        if self.bar.is_held() {
            return Reaction { taken: true, ..Reaction::default() };
        }
        let (timeline, position) = (&self.bar.timeline, self.bar.position);
        self.change(if is_start { timeline.with_start(position) } else { timeline.with_end(position) })
    }

    fn toggle_captions(&mut self) -> Reaction<RecordingAsk> {
        self.captions_are_open = !self.captions_are_open;
        self.failure = None;
        self.list.leave();
        self.sharpen_soon();
        let are_open = self.captions_are_open;
        Reaction { want: Some(Want::Own(RecordingAsk::Captions { are_open })), ..self.everything() }
    }

    fn write_captions(&mut self) -> Reaction<RecordingAsk> {
        self.notice = if self.notice == Notice::NeedsModel { Notice::Downloading(0.0) } else { Notice::Listening(0.0) };
        Reaction { want: Some(Want::Own(RecordingAsk::WriteCaptions)), ..self.everything() }
    }

    fn save(&mut self, as_new: bool) -> Reaction<RecordingAsk> {
        if !self.form.item(SAVE).is_enabled {
            return Reaction { taken: true, ..Reaction::default() };
        }
        self.list.leave();
        // Its last letters may have been the only change.
        self.update();
        if !self.form.item(SAVE).is_enabled {
            return self.everything();
        }
        self.bar.release();
        self.stop_playing();
        (self.saving, self.failure) = (Some(None), None);
        self.sharpen_soon();
        Reaction { want: Some(Want::Own(RecordingAsk::Save { as_new })), ..self.everything() }
    }

    // Menus

    fn open(&self, button: Id, entries: Vec<Entry>) -> Reaction<RecordingAsk> {
        let area = self.form.area(button);
        let x = if self.form.skin.right_to_left { area.right() } else { area.x };
        Reaction { want: Some(Want::Menu(Menu { at: Point { x, y: area.y }, is_above: true, entries })), taken: true, ..Reaction::default() }
    }

    fn speeds(&self) -> Reaction<RecordingAsk> {
        let now = self.bar.timeline.parts[self.bar.selected].speed;
        let label = |speed| if speed == 1.0 { self.form.skin.word("Normal") } else { format_speed(speed, self.decimal) };
        let entry = |(id, speed)| Entry { is_chosen: speed == now, ..Entry::new(id, label(speed), "") };
        self.open(SPEED, SPEED_IDS.into_iter().zip(SPEEDS).map(entry).collect())
    }

    fn sizes(&self) -> Reaction<RecordingAsk> {
        let all = std::iter::once(None).chain(LIMITS.map(|megabytes| Some(megabytes * MEGABYTE)));
        let entry = |(id, size)| Entry { is_chosen: size == self.max_bytes, ..Entry::new(id, self.size_name(size), "") };
        self.open(SIZE, SIZE_IDS.into_iter().zip(all).map(entry).collect())
    }

    fn size_name(&self, bytes: Option<u64>) -> String {
        match bytes {
            None => self.form.skin.word("Any size"),
            Some(bytes) => self.form.skin.word("Up to {0} MB").replace("{0}", &(bytes / MEGABYTE).to_string()),
        }
    }

    // What everything looks like

    fn update(&mut self) {
        let is_free = self.saving.is_none();
        let (timeline, position, selected) = (&self.bar.timeline, self.bar.position, self.bar.selected);
        let part = timeline.parts[selected];
        let can_split = is_free && timeline.can_split_at(position);
        // Without a split, the only part is everything.
        let can_remove = is_free && timeline.parts.len() > 1 && (part.removed || timeline.with_removed(selected, true) != *timeline);
        let can_save = is_free && (self.has_changes() || self.max_bytes.is_some_and(|most| self.bytes > most));
        let has_captions = !self.list.captions().is_empty();
        let (is_open, notice) = (self.captions_are_open, &self.notice);
        let (needs_model, has_failed) = (*notice == Notice::NeedsModel, matches!(notice, Notice::Failed(_)));
        let is_playing = self.playing.is_some();

        let form = &mut self.form;
        let enabled = [
            (PLAY, is_free),
            (SPLIT, can_split),
            (REMOVE, can_remove),
            (SPEED, is_free),
            (CAPTIONS, is_free && self.info.has_sound),
            (UNDO, is_free && !self.past.is_empty()),
            (REDO, is_free && !self.future.is_empty()),
            (DOWNLOAD, is_free),
            (AGAIN, is_free),
            (LIST, is_free),
            (SAVE_CAPTIONS, is_free),
            (SAVE, can_save),
            (SAVE_AS_NEW, can_save),
            (DELETE, is_free),
            (SIZE, is_free),
        ];
        for (id, is_enabled) in enabled {
            form.item_mut(id).is_enabled = is_enabled;
        }
        for (id, is_shown) in [(DOWNLOAD, needs_model), (AGAIN, has_failed), (LIST, has_captions), (SAVE_CAPTIONS, has_captions)] {
            form.item_mut(id).is_shown = is_open && is_shown;
        }
        form.set_paint(CAPTIONS, if is_open { Paint::Accent } else { Paint::Plain });
        let (name, new_icon) = if is_playing { ("Pause", "pause") } else { ("Play", "play") };
        rename(form, PLAY, name, "Space");
        if let Control::Button { icon, .. } = &mut form.item_mut(PLAY).control {
            *icon = Some(new_icon);
        }
        rename(form, REMOVE, if part.removed { "Put part back" } else { "Remove part" }, "Del");
        let size = self.size_name(self.max_bytes);
        self.form.item_mut(SIZE).name = size;
        self.layout();
    }

    fn layout(&mut self) {
        let size = (self.form.all().w, self.form.all().h);
        self.form.start_layout(size);
        let look = self.form.skin.look;
        let (edge, high, gap) = (look.px(EDGE), look.px(HEIGHT), look.px(GAP));
        let below = size.1 - self.form.footer();
        let side = if self.captions_are_open { look.px(CAPTIONS_WIDTH) } else { 0 };
        let right = (size.0 - side - edge).max(edge + 1);

        let strip = Rect::new(edge, below - look.px(BAR), right - edge, look.px(BAR));
        let tools = strip.y - gap - high;
        let stage = Rect::edges(edge, look.px(ABOVE), right, (tools - look.px(12)).max(look.px(ABOVE)));
        let (strip, stage) = (self.form.mirrored(strip), self.form.mirrored(stage));
        if strip != self.bar.area {
            self.bar.place(strip);
        }
        if stage != self.stage {
            let is_other_size = (stage.w, stage.h) != (self.stage.w, self.stage.h);
            self.stage = stage;
            self.fitted = None;
            if is_other_size && self.playing.is_none() {
                self.sharpen_soon();
            }
        }

        let mut x = edge;
        for id in TOOLS {
            let wide = self.form.needed(id);
            self.form.place(id, Rect::new(x, tools, wide, high));
            x += wide + gap;
        }
        let mut x = right;
        for id in [REDO, UNDO] {
            let wide = self.form.needed(id);
            self.form.place(id, Rect::new(x - wide, tools, wide, high));
            x -= wide + gap;
        }

        let mut x = edge;
        for id in [DELETE, SIZE] {
            let wide = self.form.needed(id);
            self.form.place(id, Rect::new(x, below + look.px(ABOVE), wide, high));
            x += wide + gap;
        }
        self.form.place_answers(&ANSWERS);
        let room = size.0 - edge - self.form.answers_width(&ANSWERS) - look.px(16) - x;
        self.say_status(Rect::new(x, below, room.max(1), size.1 - below));
        if self.captions_are_open {
            self.layout_captions(Rect::edges(size.0 - side, look.px(ABOVE), size.0 - edge, below));
        }
        self.show_caption();
    }

    fn status(&self) -> String {
        let word = |text| self.form.skin.word(text);
        match (self.saving, &self.failure) {
            (Some(None), _) => word("Saving..."),
            (Some(Some(done)), _) => word("Saving, {0}%").replace("{0}", &oddsnap_recording::percent(done).to_string()),
            (None, Some(failure)) => failure.clone(),
            (None, None) => self.lengths(self.bar.timeline.result_length()),
        }
    }

    fn lengths(&self, result: Duration) -> String {
        let all = self.form.skin.word("{0} of {1}").replace("{0}", &format_time(result)).replace("{1}", &format_time(self.info.duration));
        format!("{all} \u{b7} {}", file_size(self.bytes, self.decimal))
    }

    /// One that is long gets several lines.
    fn say_status(&mut self, area: Rect) {
        let (look, status) = (self.form.skin.look, self.status());
        let color = secondary(&look);
        let is_long = self.form.skin.measure(&status, &body(&look)).0 > area.w;
        let (style, line) = if is_long { (Style::plain(12.0 * look.scale), look.px(16)) } else { (body(&look), look.px(19)) };
        let lines = if is_long { self.form.skin.wrapped(&status, &style, area.w) } else { vec![status] };
        let y = area.y + (area.h - lines.len() as i32 * line) / 2;
        self.form.say(&lines, &style, color, Rect { y, ..area }, line, false);
    }

    fn layout_captions(&mut self, area: Rect) {
        let look = self.form.skin.look;
        let (high, room) = (look.px(HEIGHT), look.px(12));
        let (title, heading) = (self.form.skin.word("Captions"), self.form.skin.heading());
        let y = self.form.say(&[title], &heading, look.text, area, look.px(19), false) + look.px(12);
        let word = |text: &str| self.form.skin.word(text);
        let notice = match &self.notice {
            Notice::None => String::new(),
            Notice::NeedsModel => word("OddSnap writes down what is said, on this PC. Nothing is uploaded. It needs a speech model, which is downloaded once."),
            Notice::Downloading(_) => word("Downloading the speech model..."),
            Notice::Listening(_) => word("Listening..."),
            Notice::Written if self.list.captions().is_empty() => word("No one is speaking in this recording."),
            Notice::Written => word("Click a text to correct it. Empty ones are left out."),
            Notice::Failed(why) => format!("{}\n{why}", word("Captions could not be made.")),
        };
        let small = Style::plain(12.0 * look.scale);
        let lines = self.form.skin.wrapped(&notice, &small, area.w);
        let mut y = self.form.say(&lines, &small, secondary(&look), Rect { y, ..area }, look.px(16), false);
        self.progress_area = Rect::EMPTY;
        if self.is_writing() {
            self.progress_area = self.form.mirrored(Rect::new(area.x, y + room, area.w, look.px(4)));
        }
        for id in [DOWNLOAD, AGAIN] {
            self.form.place(id, Rect::new(area.x, y + room, area.w, high));
            if self.form.item(id).is_shown {
                y += room + high;
            }
        }
        self.form.place(SAVE_CAPTIONS, Rect::new(area.x, area.bottom() - high, area.w, high));
        // The bar of the list is in the space beside it.
        self.list_area = self.form.mirrored(Rect::edges(area.x, y, area.right(), (area.bottom() - high - room).max(y)));
        self.form.place(LIST, Rect::EMPTY);
        self.list.place(self.list_area, &self.form.skin);
    }

    /// The caption of this moment. True when it is another one.
    fn show_caption(&mut self) -> bool {
        let (time, place) = (self.bar.position, self.place());
        let now = self.used_captions().iter().rfind(|caption| caption.from <= time && time < caption.to).filter(|caption| !is_blank(caption));
        let Some(now) = now.filter(|_| !place.is_empty()) else { return self.caption.take().is_some() };
        let size = (place.w, place.h);
        if self.caption.as_ref().is_some_and(|shown| shown.text == now.text && shown.size == size) {
            return false;
        }
        let text = now.text.clone();
        let layout = self.form.skin.with_fonts(|fonts| arrange(&text, self.info.size, &mut LettersOf(fonts)));
        let scale = place.w as f32 / self.info.size.w as f32;
        let on = |v: f32| (v * scale).round() as i32;
        let lines = layout.lines.iter().enumerate().map(|(i, line)| (line.clone(), on(layout.middle(i)))).collect();
        self.caption = Some(Shown {
            text,
            size,
            area: Rect::edges(on(layout.x), on(layout.y), on(layout.x + layout.w), on(layout.y + layout.h)),
            lines,
            font_size: layout.font_size * scale,
            radius: layout.font_size * 0.35 * scale,
        });
        true
    }

    /// How wide the inside has to be, so nothing in a row lies on something else.
    fn needed(&self) -> i32 {
        let (form, skin) = (&self.form, &self.form.skin);
        let sum = |ids: &[Id]| ids.iter().map(|id| form.needed(*id) + skin.px(GAP)).sum::<i32>();
        let name = |text| skin.measure(&skin.word(text), &body(&skin.look)).0;
        // The width stays the same when the name of a button changes.
        let remove = name("Put part back").max(name("Remove part")) - skin.measure(&form.item(REMOVE).name, &body(&skin.look)).0;
        let sizes = LIMITS.map(|megabytes| Some(megabytes * MEGABYTE)).into_iter().chain([None]);
        let widest = sizes.map(|size| skin.measure(&self.size_name(size), &body(&skin.look)).0).max().unwrap_or(0);
        let size = widest - skin.measure(&form.item(SIZE).name, &body(&skin.look)).0;
        let status = skin.measure(&self.lengths(self.info.duration), &body(&skin.look)).0 + 1;
        let around = skin.px(EDGE) * 2 + skin.px(16);
        let side = if self.captions_are_open { skin.px(CAPTIONS_WIDTH) } else { 0 };
        let tools = sum(&TOOLS) + remove + sum(&[UNDO, REDO]) + around + side;
        let footer = sum(&[DELETE, SIZE]) + size + status + form.answers_width(&ANSWERS) + around;
        tools.max(footer)
    }

    // Input

    fn after_form(&mut self, step: Step) -> Reaction<RecordingAsk> {
        // What the keyboard is on now is not a caption anymore.
        if !self.form.is_focused(LIST) && self.list.current().is_some() {
            self.list.leave();
            let mut reaction = self.follow(step);
            let all = self.everything();
            reaction.redraw = all.redraw;
            return reaction;
        }
        self.follow(step)
    }

    fn follow(&mut self, step: Step) -> Reaction<RecordingAsk> {
        let mut reaction = match step.event {
            Some(event) => self.happened(event),
            None => Reaction::default(),
        };
        reaction.redraw = reaction.redraw.union(step.redraw).intersect(self.form.all());
        reaction.taken |= step.taken;
        reaction
    }

    fn happened(&mut self, event: Event) -> Reaction<RecordingAsk> {
        match event {
            Event::Clicked(PLAY) => self.toggle_playing(),
            Event::Clicked(SPLIT) => self.split(),
            Event::Clicked(REMOVE) => self.remove_or_restore(),
            Event::Clicked(SPEED) => self.speeds(),
            Event::Clicked(CAPTIONS) => self.toggle_captions(),
            Event::Clicked(UNDO) => self.travel(false),
            Event::Clicked(REDO) => self.travel(true),
            Event::Clicked(DOWNLOAD | AGAIN) => self.write_captions(),
            Event::Clicked(SAVE_CAPTIONS) => Reaction::own(RecordingAsk::SaveCaptions),
            Event::Clicked(SAVE) => self.save(false),
            Event::Clicked(SAVE_AS_NEW) => self.save(true),
            Event::Clicked(SIZE) => self.sizes(),
            Event::Clicked(DELETE) => {
                self.stop_playing();
                Reaction::own(RecordingAsk::Delete)
            }
            Event::Clicked(CANCEL) | Event::Cancelled => self.close(),
            _ => Reaction::default(),
        }
    }

    /// What was done in the list of captions.
    fn after_list(&mut self, then: Then) -> Reaction<RecordingAsk> {
        let mut want = None;
        match then {
            Then::Nothing => {
                let redraw = self.list.whole(&self.form.skin);
                return Reaction { taken: true, ..Reaction::redraw(redraw) };
            }
            Then::Entered(index) => {
                self.form.focus(LIST);
                self.stop_playing();
                self.bar.move_to(self.list.captions()[index].from + Duration::from_millis(50));
                self.look_at_position();
            }
            Then::Edited => self.failure = None,
            Then::Copy(text) => want = Some(Want::CopyText(text)),
            Then::CutOut(text) => {
                want = Some(Want::CopyText(text));
                self.failure = None;
            }
            Then::Paste => want = Some(Want::PasteText),
            Then::Menu { menu, entered } => {
                if let Some(index) = entered {
                    let _ = self.after_list(Then::Entered(index)); // everything is drawn again below
                }
                want = Some(Want::Menu(menu));
            }
            Then::Leave { back } => {
                self.form.focus(LIST);
                let step = self.form.key(keys::TAB, Modifiers { shift: back, ctrl: false, alt: false }, self.now);
                let reaction = self.follow(step);
                return Reaction { want: reaction.want, ..self.everything() };
            }
        }
        Reaction { want, ..self.everything() }
    }

    /// None when it is not on the strip.
    fn bar_mouse(&mut self, mouse: Mouse) -> Option<Reaction<RecordingAsk>> {
        let look = self.form.skin.look;
        let x = mouse.at.x;
        match mouse.what {
            What::Press(MouseButton::Left, _) if self.bar.area.contains(mouse.at) => {
                self.list.leave();
                self.form.forget_focus();
                if self.bar.press(x, &look) {
                    self.stop_playing();
                    self.look_at_position();
                }
                Some(self.everything())
            }
            What::Move if self.bar.is_held() => {
                let dragged = self.bar.drag(x, &look)?;
                match dragged.changed {
                    // A drag is one step to undo, however far it goes.
                    Some(Some(before)) => self.remember(before),
                    Some(None) => self.changed(),
                    None => {}
                }
                self.stop_playing();
                self.look_at_position();
                Some(self.everything())
            }
            What::Release(MouseButton::Left) if self.bar.is_held() => {
                self.bar.release();
                Some(self.everything())
            }
            _ => None,
        }
    }

    fn list_mouse(&mut self, mouse: Mouse) -> Option<Reaction<RecordingAsk>> {
        let is_inside = self.captions_are_open && self.list.whole(&self.form.skin).contains(mouse.at);
        if !self.list.is_held() && (!is_inside || self.list.captions().is_empty()) {
            return None;
        }
        // Moving over it changes nothing, but a button beside it does not stay lit.
        if let (What::Move, false) = (mouse.what, self.list.is_held()) {
            let step = self.form.mouse(mouse).unwrap_or_default();
            return Some(self.follow(step));
        }
        let then = self.list.mouse(mouse, &self.form.skin);
        Some(self.after_list(then))
    }

    /// Keys of the window itself.
    fn own_key(&mut self, code: u32, held: Modifiers) -> Option<Reaction<RecordingAsk>> {
        // Both together write a letter on many keyboards.
        let ctrl = held.ctrl && !held.alt;
        let is_plain = !held.ctrl && !held.alt;
        let step = if held.shift { Duration::from_secs(1) } else { Duration::from_secs_f64(1.0 / pictures_per_second(self.info.duration)) };
        let position = self.bar.position;
        Some(match code {
            keys::Z if ctrl => self.travel(held.shift),
            keys::Y if ctrl => self.travel(true),
            keys::SPACE if is_plain && self.form.focused().is_none_or(|id| id == PLAY) => self.toggle_playing(),
            keys::S if is_plain => self.split(),
            keys::DELETE | keys::BACKSPACE if is_plain => self.remove_or_restore(),
            keys::LEFT if is_plain => self.go_to(position.saturating_sub(step)),
            keys::RIGHT if is_plain => self.go_to(position + step),
            keys::HOME if is_plain => self.go_to(self.bar.timeline.start),
            keys::END if is_plain => self.go_to(self.bar.timeline.end),
            I if is_plain => self.set_end(true),
            O if is_plain => self.set_end(false),
            _ => return None,
        })
    }

    // Drawing

    fn draw_picture(&mut self, to: &mut [u32], clip: Rect) {
        let (all, place) = (self.form.all(), self.place());
        let Some(picture) = &self.picture else {
            self.draw_no_picture(to, clip);
            return;
        };
        if place.is_empty() {
            return;
        }
        let is_exact = (picture.width, picture.height) == (place.w, place.h);
        if !is_exact && self.fitted.is_none() {
            self.fitted = Some(scale::resized(picture, place.w, place.h));
        }
        let shown = if is_exact { picture } else { self.fitted.as_ref().unwrap_or(picture) };
        let part = place.intersect(clip);
        for y in part.y..part.bottom() {
            let from = ((y - place.y) * shown.width + part.x - place.x) as usize;
            let at = (y * all.w + part.x) as usize;
            to[at..at + part.w as usize].copy_from_slice(&shown.pixels[from..from + part.w as usize]);
        }
        let Some(caption) = &self.caption else { return };
        let look = self.form.skin.look;
        let mut canvas = Canvas::new(to, all.w, all.h, part);
        let fonts = self.form.skin.fonts.clone();
        let mut ink = Ink { to: &mut canvas, look: &look, fonts: &mut *fonts.borrow_mut(), icons: &mut self.icons };
        let area = Rect { x: place.x + caption.area.x, y: place.y + caption.area.y, ..caption.area };
        ink.to.fill_round(area, caption.radius, Color::argb(199, 15, 15, 16));
        let style = Style { family: Some("Segoe UI Semibold".into()), ..Style::plain(caption.font_size) };
        for (line, middle) in &caption.lines {
            ink.text(line, &style, Rect::new(area.x, place.y + middle, area.w, 0), Side::Middle, Color::rgb(255, 255, 255));
        }
    }

    fn draw_no_picture(&mut self, to: &mut [u32], clip: Rect) {
        if !self.cannot_show {
            return;
        }
        let (all, skin, look) = (self.form.all(), self.form.skin.clone(), self.form.skin.look);
        let text = skin.word("This recording can't be shown, but it can still be edited.");
        let lines = skin.wrapped(&text, &body(&look), self.stage.w);
        let mut canvas = Canvas::new(to, all.w, all.h, clip.intersect(self.stage));
        let mut fonts = skin.fonts.borrow_mut();
        let mut ink = Ink { to: &mut canvas, look: &look, fonts: &mut *fonts, icons: &mut self.icons };
        let high = look.px(20);
        let top = self.stage.y + (self.stage.h - high * lines.len() as i32) / 2;
        for (i, line) in (0..).zip(&lines) {
            ink.text(line, &body(&look), Rect { y: top + i * high, h: high, ..self.stage }, Side::Middle, secondary(&look));
        }
    }

    fn draw_captions(&mut self, to: &mut [u32], clip: Rect) {
        let (all, skin) = (self.form.all(), self.form.skin.clone());
        let is_free = self.saving.is_none();
        let inside = clip.intersect(self.list.whole(&skin));
        if !inside.is_empty() {
            let mut canvas = Canvas::new(to, all.w, all.h, inside);
            self.list.draw(&mut canvas, &mut self.icons, &skin, is_free);
        }
        if let Notice::Downloading(done) | Notice::Listening(done) = self.notice {
            let mut canvas = Canvas::new(to, all.w, all.h, clip.intersect(self.progress_area));
            let mut fonts = skin.fonts.borrow_mut();
            let mut ink = Ink { to: &mut canvas, look: &skin.look, fonts: &mut *fonts, icons: &mut self.icons };
            let (x, y, w, h) = floats(self.progress_area);
            let part = w * done.clamp(0.0, 1.0) as f32;
            ink.round((x, y, w, h), h / 2.0, faded(skin.look.text, 36));
            if part > 0.0 {
                let part = part.max(h);
                ink.round((if skin.right_to_left { x + w - part } else { x }, y, part, h), h / 2.0, skin.look.accent);
            }
        }
    }
}

fn rename(form: &mut Form, id: Id, name: &str, shortcut: &str) {
    let name = form.skin.word(name);
    let item = form.item_mut(id);
    if item.name != name {
        item.tip = Some(format!("{name} ({})", keys::shown(shortcut)));
        item.name = name;
    }
}

const I: u32 = 0x49;
const O: u32 = 0x4F;

impl Pane for RecordingEditor {
    type Ask = RecordingAsk;

    fn title(&self) -> &'static str {
        "Edit recording"
    }

    fn smallest(&self) -> Option<(i32, i32)> {
        let skin = &self.form.skin;
        Some((skin.px(NARROWEST).max(self.needed()).min(self.screen_width), skin.px(480)))
    }

    fn opening_size(&self) -> (i32, i32) {
        let smallest = self.smallest().map_or(0, |size| size.0);
        (self.form.skin.px(1000).max(smallest), self.form.skin.px(700))
    }

    fn resize(&mut self, width: i32, height: i32) -> Reaction<RecordingAsk> {
        self.form.start_layout((width.max(1), height.max(1)));
        self.layout();
        Reaction::redraw(self.form.all())
    }

    fn set_look(&mut self, look: Look, has_contrast: bool) -> Reaction<RecordingAsk> {
        (self.form.skin.look, self.form.skin.has_contrast) = (look, has_contrast);
        self.caption = None;
        self.bar.place(Rect::EMPTY);
        self.list.look_changed(&self.form.skin);
        self.layout();
        Reaction::redraw(self.form.all())
    }

    fn draw(&mut self, to: &mut [u32], clip: Rect) {
        let all = self.form.all();
        let clip = clip.intersect(all);
        if clip.is_empty() {
            return;
        }
        let (skin, decimal) = (self.form.skin.clone(), self.decimal);
        Canvas::new(to, all.w, all.h, clip).fill(clip, skin.back());
        self.draw_picture(to, clip);
        let around = self.bar.around(&skin.look).intersect(clip);
        if !around.is_empty() {
            let mut canvas = Canvas::new(to, all.w, all.h, around);
            let mut fonts = skin.fonts.borrow_mut();
            let mut ink = Ink { to: &mut canvas, look: &skin.look, fonts: &mut *fonts, icons: &mut self.icons };
            self.bar.draw(&mut ink, decimal);
        }
        if self.captions_are_open {
            self.draw_captions(to, clip);
        }
        self.form.draw(to, clip);
        self.form.draw_tip(to, clip);
    }

    fn mouse(&mut self, mouse: Mouse) -> Reaction<RecordingAsk> {
        self.now = mouse.now;
        if self.saving.is_none() {
            if let Some(reaction) = self.bar_mouse(mouse) {
                return reaction;
            }
            if let Some(reaction) = self.list_mouse(mouse) {
                return reaction;
            }
        }
        let step = self.form.mouse(mouse).unwrap_or_default();
        self.after_form(step)
    }

    fn key(&mut self, code: u32, held: Modifiers, now: u64) -> Reaction<RecordingAsk> {
        self.now = now;
        // Only Cancel can be used then.
        if self.saving.is_none() {
            if code == keys::S && held.ctrl && !held.alt {
                return self.save(held.shift);
            }
            if self.list.current().is_some() && code != keys::ESCAPE {
                let then = self.list.key(code, held, &self.form.skin);
                return then.map_or_else(Reaction::default, |then| self.after_list(then));
            }
            if let Some(reaction) = self.own_key(code, held) {
                return reaction;
            }
        }
        let step = self.form.key(code, held, now);
        if self.form.is_focused(LIST) && code == keys::TAB {
            let then = self.list.enter_from(held.shift, &self.form.skin);
            let mut reaction = self.after_list(then);
            reaction.redraw = reaction.redraw.union(step.redraw);
            return reaction;
        }
        self.after_form(step)
    }

    fn readable(&self) -> Vec<Readable> {
        let skin = &self.form.skin;
        let timeline = Readable::new(Role::Picture, &skin.word("Timeline"), "", self.bar.area);
        let captions = if self.captions_are_open { self.list.readable(skin) } else { Vec::new() };
        std::iter::once(timeline).chain(captions).chain(self.form.readable()).collect()
    }

    fn text(&mut self, text: &str) -> Reaction<RecordingAsk> {
        if self.list.current().is_none() || self.saving.is_some() {
            return Reaction::default();
        }
        let then = self.list.text(text, &self.form.skin);
        self.after_list(then)
    }

    fn compose(&mut self, text: &str, caret: usize) -> Reaction<RecordingAsk> {
        if self.list.current().is_none() || self.saving.is_some() {
            return Reaction::default();
        }
        self.list.compose(text, caret, &self.form.skin);
        self.after_list(Then::Nothing)
    }

    fn menu_chosen(&mut self, id: &str) -> Reaction<RecordingAsk> {
        if self.saving.is_some() {
            return Reaction::default();
        }
        if line::is_of_text(id) {
            let then = self.list.menu_chosen(id, &self.form.skin);
            return self.after_list(then);
        }
        if let Some(index) = SPEED_IDS.iter().position(|speed| *speed == id) {
            let part = self.bar.selected;
            let mut timeline = self.bar.timeline.with_speed(part, SPEEDS[index]);
            timeline.parts[part].removed = false;
            return self.change(timeline);
        }
        let Some(index) = SIZE_IDS.iter().position(|size| *size == id) else { return Reaction::default() };
        self.max_bytes = index.checked_sub(1).map(|index| LIMITS[index] * MEGABYTE);
        self.failure = None;
        self.everything()
    }

    fn tick(&mut self, now: u64) -> Reaction<RecordingAsk> {
        self.now = now;
        let mut redraw = self.form.tick(now);
        if self.playing.is_some() {
            redraw = redraw.union(self.play_on());
        }
        if self.sharpen_at.is_some_and(|at| now >= at) {
            self.sharpen();
        }
        Reaction::redraw(redraw.intersect(self.form.all()))
    }

    fn next_tick(&self) -> Option<u64> {
        let play = self.playing.as_ref().map(|_| PLAY_TICK);
        let sharpen = self.sharpen_at.map(|at| at.saturating_sub(self.now).max(1));
        [self.form.next_tick(), play, sharpen].into_iter().flatten().min()
    }

    fn cursor(&self) -> Option<Cursor> {
        let (pointer, skin) = (self.form.pointer(), &self.form.skin);
        let is_free = self.saving.is_none();
        if is_free && (self.bar.is_held() || self.bar.area.contains(pointer)) {
            return Some(self.bar.cursor(pointer.x, &skin.look));
        }
        let is_over_list = self.captions_are_open && self.list_area.contains(pointer);
        if is_free && (is_over_list || self.list.is_held()) {
            return Some(self.list.cursor(pointer, skin));
        }
        Some(self.form.cursor())
    }

    fn caret_area(&self) -> Option<Rect> {
        if self.saving.is_some() { None } else { self.list.caret_area(&self.form.skin) }
    }

    fn close(&mut self) -> Reaction<RecordingAsk> {
        self.stop_playing();
        self.film.stop_sharpening();
        Reaction::own(RecordingAsk::Close)
    }
}
