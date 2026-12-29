//! Pictures of the screen with the colors of a video already. What cannot be converted on the graphics card, for example
//! while the PC is locked or after the driver crashed, is copied and converted the slow way, so the video never notices.

use super::on_card::{Converter, SLOTS};
use super::screen::{Card, Screen};
use crate::nv12::{convert, even_areas, length, with_edge};
use crate::source::{ConvertedFrames, FrameSource, Marks, Preview};
use crate::{Error, Event, Result, Size};
use oddsnap_core::geometry::Rect;
use std::collections::VecDeque;
use std::rc::Rc;
use windows::Win32::Graphics::Direct3D11::{ID3D11Device, ID3D11Texture2D};

struct Taken {
    frame: i64,
    /// None when it is still on the graphics card.
    pixels: Option<Vec<u8>>,
    /// What is drawn on it when it is read.
    marks: Option<Box<dyn Marks>>,
}

#[derive(Default)]
pub(super) struct Converting {
    taken: VecDeque<Taken>,
    converter: Option<Converter>,
    /// Not tried again.
    broken: Option<ID3D11Device>,
    /// The newest picture, when it was lost on the card.
    lost: Option<i64>,
    /// How the last marks looked, if there were any.
    last_look: Option<Option<u64>>,
    /// The original colors, of the whole picture or only of what is drawn on.
    pixels: Vec<u32>,
    /// Lets a test make a step on the card fail.
    #[cfg(test)]
    pub before_step: Option<Box<dyn FnMut() -> Result<()>>>,
}

impl Converting {
    fn step(&mut self) -> Result<()> {
        #[cfg(test)]
        if let Some(before) = &mut self.before_step {
            return before();
        }
        Ok(())
    }

    fn make_converter(&mut self, card: &Rc<Card>, size: Size) -> Result<()> {
        self.step()?;
        self.converter = Some(Converter::new(card, size)?);
        Ok(())
    }

    fn add(&mut self, card: &Rc<Card>, picture: &ID3D11Texture2D, size: Size, marks: Option<&dyn Marks>) -> Result<()> {
        if self.converter.as_ref().is_some_and(|converter| *converter.device() != card.device) {
            self.drop_converter();
        }
        if self.converter.is_none() {
            self.make_converter(card, size)?;
        }
        self.step()?;
        let areas = marks.map_or(Vec::new(), |marks| even_areas(marks.areas(), size));
        let converter = self.converter.as_mut().ok_or_else(|| Error::new("There is no graphics card."))?;
        converter.add(picture, areas.into_iter().map(|area| with_edge(area, size)).collect())
    }

    /// The pictures on the card are lost. From here on they are converted the slow way.
    fn give_up(&mut self, device: ID3D11Device) {
        self.broken = Some(device);
        self.drop_converter();
    }

    fn drop_converter(&mut self) {
        self.converter = None;
        // An older one is not missed: what came after it is still there.
        if let Some(last) = self.taken.back() {
            self.lost = last.pixels.is_none().then_some(last.frame);
        }
        self.taken.retain(|picture| picture.pixels.is_some());
    }

    /// False when the oldest one is not ready.
    fn read_from_card(&mut self, nv12: &mut [u8], wait: bool, size: Size) -> Result<bool> {
        self.step()?;
        let converter = self.converter.as_mut().ok_or_else(|| Error::new("There is no graphics card."))?;
        if !converter.read(nv12, wait, &mut self.pixels)? {
            return Ok(false);
        }
        if let Some(marks) = self.taken.front().and_then(|picture| picture.marks.as_ref()) {
            let areas = even_areas(marks.areas(), size);
            if !areas.is_empty() {
                // Only these areas have a picture, and nothing outside of them is looked at.
                marks.draw(&mut self.pixels);
                areas.into_iter().for_each(|area| convert(&self.pixels, size, area, nv12));
            }
        }
        Ok(true)
    }
}

impl Screen {
    fn size(&self) -> Size {
        Size::new(self.area.w, self.area.h)
    }

    /// Makes everything ready before the recording starts, so the first picture does not wait for it.
    pub(super) fn prepare_to_convert(&mut self) {
        self.converting = Some(Converting::default());
        self.keep_on_card();
        let size = self.size();
        let (Some((card, _)), Some(converting)) = (self.picture_on_card(), &mut self.converting) else { return };
        if let Err(error) = converting.make_converter(&card, size) {
            self.give_up_on(card.device.clone(), &error);
        }
    }

    fn give_up_on(&mut self, device: ID3D11Device, error: &Error) {
        (self.report)(Event::Log("recording.convert", &error.to_string()));
        if let Some(converting) = &mut self.converting {
            converting.give_up(device);
        }
    }

    fn take_on_card(&mut self, marks: Option<&dyn Marks>) -> bool {
        let size = self.size();
        let (Some((card, picture)), Some(converting)) = (self.picture_on_card(), &mut self.converting) else { return false };
        if converting.broken.as_ref() == Some(&card.device) {
            return false;
        }
        let result = converting.add(&card, &picture, size, marks);
        if let Err(error) = &result {
            self.give_up_on(card.device.clone(), error);
        }
        result.is_ok()
    }

    fn take_slowly(&mut self, covered: bool, marks: Option<&dyn Marks>, preview: Preview) -> Result<Vec<u8>> {
        let size = self.size();
        let mut pixels = self.converting.as_mut().map(|converting| std::mem::take(&mut converting.pixels)).unwrap_or_default();
        pixels.resize(size.pixels(), 0);
        let mut nv12 = vec![0; length(size)];
        let result = self.copy(covered, &mut pixels);
        if result.is_ok() {
            if let Some(marks) = marks {
                marks.draw(&mut pixels);
            }
            if let Some(preview) = preview {
                preview(&pixels);
            }
            convert(&pixels, size, Rect::new(0, 0, size.w, size.h), &mut nv12);
        }
        if let Some(converting) = &mut self.converting {
            converting.pixels = pixels;
        }
        result.map(|()| nv12)
    }
}

impl ConvertedFrames for Screen {
    fn has_room(&mut self) -> bool {
        self.converting.as_ref().is_none_or(|converting| converting.taken.len() < SLOTS)
    }

    fn keep_up(&mut self) {
        FrameSource::keep_up(self);
    }

    fn take(&mut self, frame: i64, always: bool, marks: Option<Box<dyn Marks>>, preview: Preview) -> Result<bool> {
        let covered = self.update();
        let is_unseen = std::mem::take(&mut self.is_unseen);
        let look = marks.as_ref().map(|marks| marks.look());
        let Some(converting) = &self.converting else { return Ok(false) };
        // A click or key looks different every time.
        let is_same = covered && !is_unseen && !self.has_changed() && look != Some(None) && look == converting.last_look;
        if !always && converting.lost.is_none() && is_same {
            return Ok(false);
        }
        let is_on_card = preview.is_none() && covered && self.take_on_card(marks.as_deref());
        let pixels = if is_on_card { None } else { Some(self.take_slowly(covered, marks.as_deref(), preview)?) };
        if let Some(converting) = &mut self.converting {
            converting.taken.push_back(Taken { frame, pixels, marks });
            (converting.lost, converting.last_look) = (None, look);
        }
        Ok(true)
    }

    fn read(&mut self, nv12: &mut [u8], wait: bool) -> Option<i64> {
        let size = self.size();
        loop {
            let converting = self.converting.as_mut()?;
            let oldest = converting.taken.front()?;
            if let Some(pixels) = &oldest.pixels {
                nv12.copy_from_slice(pixels);
            } else {
                match converting.read_from_card(nv12, wait, size) {
                    Ok(true) => {}
                    Ok(false) => return None,
                    Err(error) => {
                        let device = converting.converter.as_ref()?.device().clone();
                        self.give_up_on(device, &error);
                        continue;
                    }
                }
            }
            return converting.taken.pop_front().map(|picture| picture.frame);
        }
    }

    fn take_lost(&mut self, marks: Option<Box<dyn Marks>>) -> Result<()> {
        match self.converting.as_ref().and_then(|converting| converting.lost) {
            Some(frame) => ConvertedFrames::take(self, frame, true, marks, None).map(|_| ()),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests;
