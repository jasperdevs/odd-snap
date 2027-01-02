use super::kit::{whole, why};
use super::rules::names::{self, is_right_to_left, words};
use objc2::rc::autoreleasepool;
use objc2::AnyThread;
use objc2_core_foundation::CGRect;
use objc2_foundation::{NSArray, NSDictionary, NSLocale, NSRange, NSString};
use objc2_vision::*;
use oddsnap_core::image::Image;
use oddsnap_core::look::Color;
use oddsnap_core::read_text::{best_size, put_together, Line, Word};
use std::sync::OnceLock;

/// What macOS can read. The same until the program ends.
fn known() -> &'static [String] {
    static KNOWN: OnceLock<Vec<String>> = OnceLock::new();
    KNOWN.get_or_init(|| {
        autoreleasepool(|_| {
            let request = VNRecognizeTextRequest::new();
            request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
            // SAFETY: only a question.
            let found = unsafe { request.supportedRecognitionLanguagesAndReturnError() };
            found.map(|all| all.iter().map(|tag| tag.to_string()).collect()).unwrap_or_default()
        })
    })
}

/// Its name in the history. With another one, pictures are read again.
pub const NAME: &str = "vision-v1";
const NO_LANGUAGE: &str = "macOS has no text recognition for this language.";

pub fn read(image: &Image, chosen: &str, own: &str) -> Result<String, String> {
    let tag = names::language(known(), chosen, own).ok_or(NO_LANGUAGE)?;
    let (w, h) = best_size(image.width, image.height, tag);
    let scaled = ((w, h) != (image.width, image.height)).then(|| image.scaled(w, h, Color::rgb(255, 255, 255)));
    let lines = recognize(scaled.as_ref().unwrap_or(image), tag)?;
    let all = lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>().join("\n");
    Ok(put_together(&lines, &all, tag, is_right_to_left(tag), "\n"))
}

pub fn lines(image: &Image, chosen: &str, own: &str) -> Result<Vec<Line>, String> {
    let tag = names::language(known(), chosen, own).ok_or(NO_LANGUAGE)?;
    recognize(image, tag)
}

pub fn language(chosen: &str, own: &str) -> Option<(String, bool)> {
    names::language(known(), chosen, own).map(|tag| (tag.to_owned(), is_right_to_left(tag)))
}

pub fn longest_side() -> i32 {
    16384
}

pub fn languages() -> Vec<(String, String)> {
    let here = NSLocale::currentLocale();
    let name = |tag: &String| {
        let name = here.localizedStringForLocaleIdentifier(&NSString::from_str(tag)).to_string();
        (tag.clone(), if name.is_empty() { tag.clone() } else { name })
    };
    known().iter().map(name).collect()
}

fn recognize(image: &Image, tag: &str) -> Result<Vec<Line>, String> {
    autoreleasepool(|_| {
        let request = VNRecognizeTextRequest::new();
        request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
        request.setUsesLanguageCorrection(true);
        // English too, because it is in pictures of every language.
        let english = known().iter().find(|other| *other != tag && other.starts_with("en")).map(String::as_str);
        let tags: Vec<_> = [tag].into_iter().chain(english).map(NSString::from_str).collect();
        request.setRecognitionLanguages(&NSArray::from_retained_slice(&tags));
        let picture = whole(image).ok_or("macOS cannot read this picture.")?;
        // SAFETY: a picture, and nothing more to say about it.
        let handler = unsafe { VNImageRequestHandler::initWithCGImage_options(VNImageRequestHandler::alloc(), &picture, &NSDictionary::new()) };
        handler.performRequests_error(&NSArray::from_slice(&[request.as_ref()])).map_err(|error| why(&error))?;
        let size = (f64::from(image.width), f64::from(image.height));
        Ok(request.results().map_or(Vec::new(), |found| found.iter().filter_map(|line| line_of(&line, size)).collect()))
    })
}

fn line_of(found: &VNRecognizedTextObservation, (width, height): (f64, f64)) -> Option<Line> {
    let best = found.topCandidates(1).firstObject()?;
    let text = best.string().to_string();
    let word = |(start, length, word): (usize, usize, &str)| {
        // SAFETY: the range is one of this text.
        let place = unsafe { best.boundingBoxForRange_error(NSRange::new(start, length)) };
        // SAFETY: a plain question.
        let place: CGRect = place.map_or_else(|_| unsafe { found.boundingBox() }, |place| unsafe { place.boundingBox() });
        // It counts from the bottom, and the whole picture is 1.
        let (x, y) = (place.origin.x * width, (1.0 - place.origin.y - place.size.height) * height);
        Word { text: word.to_owned(), x, y, w: place.size.width * width, h: place.size.height * height }
    };
    let words = words(&text).into_iter().map(word).collect();
    (!text.is_empty()).then_some(Line { text, words })
}
