//! Makes stickers with what the user chose.

use crate::cut::{cut, mask, prepare};
use crate::document::{Document, Sticker};
use crate::effects::with_effects;
use crate::models::Places;
use crate::onnx::{self, Runner};
use crate::picture::copied;
use crate::programs::Programs;
use crate::settings::{Engine, Provider, RunsOn, Settings};
use crate::{Error, Result};
use oddsnap_core::image::Image;
use oddsnap_uploads::{Client, Stop, Translate};

pub struct Maker<'a> {
    pub places: &'a Places,
    pub client: &'a dyn Client,
    pub programs: &'a dyn Programs,
    pub translate: &'a Translate,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    pub image: Image,
    /// The subject before an outline or shadow was added, when there is one.
    pub cutout: Option<Image>,
    /// What made it.
    pub provider: String,
}

impl Maker<'_> {
    /// What the user still has to do before a sticker can be made. It belongs under "Sticker setup needed".
    pub fn missing(&self, settings: &Settings) -> Option<&'static str> {
        let blank = |key: &str| key.trim().is_empty();
        match settings.provider {
            Provider::None => Some("Choose a sticker provider in Settings > Stickers."),
            Provider::RemoveBg if blank(&settings.remove_bg_key) => Some("Add your Remove.bg API key in Settings > Stickers."),
            Provider::Photoroom if blank(&settings.photoroom_key) => Some("Add your Photoroom API key in Settings > Stickers."),
            Provider::Local if self.places.model(settings.active_engine()).is_none() => Some("Go to Settings > Stickers and select Download model."),
            Provider::Local if !self.places.is_ready(settings.runs_on) => Some("Go to Settings > Stickers and select Set up model."),
            _ => None,
        }
    }

    /// A sticker, and what to keep so it can be changed later.
    pub fn sticker(&self, picture: &Image, settings: &Settings, stop: &Stop) -> Result<Sticker> {
        let Made { image, cutout, provider } = self.make(picture, settings, stop)?;
        // Online services give no outline or shadow, so there is none to change either.
        let has_effects = cutout.is_some();
        let document = Document::new(picture, cutout.as_ref().unwrap_or(&image), has_effects && settings.outline, has_effects && settings.shadow);
        Ok(Sticker { image, document, provider })
    }

    pub fn make(&self, picture: &Image, settings: &Settings, stop: &Stop) -> Result<Made> {
        let on_cpu = |engine| self.make_here(picture, engine, RunsOn::Cpu, settings, stop);
        match (settings.provider, settings.runs_on) {
            (Provider::None, _) => Err(Error::new("No sticker provider configured")),
            (Provider::RemoveBg | Provider::Photoroom, _) => {
                let image = self.cut_online(picture, settings, stop)?;
                Ok(Made { image, cutout: None, provider: settings.provider.name().to_owned() })
            }
            (Provider::Local, RunsOn::Cpu) => on_cpu(settings.cpu_engine),
            (Provider::Local, RunsOn::Gpu) => match self.make_here(picture, settings.gpu_engine, RunsOn::Gpu, settings, stop) {
                Err(Error::Other(card)) => match on_cpu(settings.cpu_engine) {
                    Ok(made) => Ok(Made { provider: format!("{} (CPU fallback)", made.provider), ..made }),
                    Err(Error::Other(processor)) => Err(Error::new(format!("{card} CPU fallback failed: {processor}"))),
                    Err(Error::Stopped) => Err(Error::Stopped),
                },
                done => done,
            },
        }
    }

    fn make_here(&self, picture: &Image, engine: Engine, runs_on: RunsOn, settings: &Settings, stop: &Stop) -> Result<Made> {
        let subject = if runs_on.is_inside() { self.cut_inside(picture, engine, stop)? } else { self.cut_outside(picture, engine, runs_on, stop)? };
        let image = copied(&with_effects(&subject, settings.outline, settings.shadow));
        let cutout = (settings.outline || settings.shadow).then(|| copied(&subject));
        Ok(Made { image, cutout, provider: engine.label().to_owned() })
    }

    fn cut_inside(&self, picture: &Image, engine: Engine, stop: &Stop) -> Result<Image> {
        let model = self.places.model(engine).ok_or_else(|| Error::new("The sticker model is not downloaded yet."))?;
        let recipe = engine.recipe();
        let answer = self.runner(stop)?.run(&model, prepare(picture, &recipe), recipe.size)?;
        // The model can't be stopped while it works.
        if stop.is_over() {
            return Err(Error::Stopped);
        }
        Ok(cut(picture, &mask(&answer.values, recipe.squash), (answer.width, answer.height)))
    }

    /// The library that runs models. It is downloaded the first time.
    pub(crate) fn runner(&self, stop: &Stop) -> Result<&'static Runner> {
        onnx::runner(|| self.library(stop))
    }
}
