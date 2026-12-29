use super::super::on_card::Normal;
use super::super::screen::tests::MadeUp;
use super::*;
use crate::clock::SystemClock;
use crate::ffmpeg::{self, tests::installed};
use crate::nv12::tests::{assert_near, exactly, noise};
use crate::overlay::{ClickMark, Moment};
use crate::source::{Drawn, FrameSource, Sources};
use crate::video::{VideoOptions, VideoRecorder};
use crate::{Folder, Format};
use oddsnap_core::geometry::Point;
use oddsnap_core::light::Mapper;
use oddsnap_core::text::Boxes;
use std::cell::Cell;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Arc;
use std::time::Duration;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;

const SIZE: Size = Size::new(64, 48);
/// Nothing of the real screen is there.
const PLACE: Rect = Rect::new(-31000, -31000, SIZE.w, SIZE.h);

fn warp() -> Rc<Card> {
    Rc::new(Card::new(D3D_DRIVER_TYPE_WARP).unwrap())
}

fn upload<T>(card: &Card, pixels: &[T], size: Size, format: DXGI_FORMAT) -> ID3D11Texture2D {
    assert_eq!(pixels.len(), size.pixels());
    let texture = card.texture(format, size, D3D11_BIND_SHADER_RESOURCE).unwrap();
    let row = size.w as u32 * size_of::<T>() as u32;
    // SAFETY: there are as many pixels as the texture has.
    unsafe { card.context.UpdateSubresource(&texture, 0, None, pixels.as_ptr().cast(), row, 0) };
    texture
}

fn upload_bgra(card: &Card, pixels: &[u32], size: Size) -> ID3D11Texture2D {
    upload(card, pixels, size, DXGI_FORMAT_B8G8R8A8_UNORM)
}

#[test]
fn the_card_gives_the_colors_of_the_book() {
    // The second one is that of this PC, if it has one. It only gets pictures that are made here.
    let hardware = Card::new(D3D_DRIVER_TYPE_HARDWARE).ok().map(Rc::new);
    for (card, is_exact) in [(Some(warp()), true), (hardware, false)].into_iter().filter_map(|(card, is_exact)| Some((card?, is_exact))) {
        // Rows of 18 and 642 bytes lie further apart in the memory of the card than they are long.
        for (w, h) in [(2, 2), (18, 6), (642, 358)] {
            let size = Size::new(w, h);
            let pixels = noise(size, 3);
            let mut converter = Converter::new(&card, size).unwrap();
            converter.add(&upload_bgra(&card, &pixels, size), Vec::new()).unwrap();
            let mut nv12 = vec![0; length(size)];
            assert!(converter.read(&mut nv12, true, &mut Vec::new()).unwrap());
            let expected = exactly(&pixels, size);
            if is_exact {
                assert_near(&expected, &nv12);
            } else {
                // A real one may round a little differently.
                let others = expected.iter().zip(&nv12).filter(|(a, b)| a != b).count();
                assert!(expected.iter().zip(&nv12).all(|(a, b)| a.abs_diff(*b) <= 1) && others <= nv12.len() / 10, "{others} of {}", nv12.len());
            }
        }
    }
}

#[test]
fn hdr_becomes_the_same_as_without_the_card() {
    let card = warp();
    let (whole, part) = (Size::new(80, 40), Rect::new(10, 6, 64, 32));
    // Light from 0 to 8, and some that is negative.
    let light: Vec<[u16; 4]> = noise(whole, 4).iter().map(|n| [n & 1023, n >> 10 & 1023, n >> 14 & 1023].map(|n| n as u16 * 18 + if n > 1000 { 0x8000 } else { 0 })).map(|[r, g, b]| [r, g, b, 0]).collect();
    let picture = card.texture(DXGI_FORMAT_B8G8R8A8_UNORM, Size::new(64, 32), D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).unwrap();
    let hdr = upload(&card, &light, whole, DXGI_FORMAT_R16G16B16A16_FLOAT);
    Normal::new(&card).unwrap().paint(&hdr, (part.x, part.y), 2.5, &picture, Size::new(64, 32)).unwrap();

    let readable = card.readable(DXGI_FORMAT_B8G8R8A8_UNORM, Size::new(64, 32)).unwrap();
    // SAFETY: both have the same size and kind.
    unsafe { card.context.CopyResource(&readable, &picture) };
    let mapper = Mapper::new(2.5);
    let memory = card.map(&readable, true).unwrap().unwrap();
    for y in 0..32 {
        for x in 0..64 {
            let expected = mapper.map(light[((y + part.y) * whole.w + x + part.x) as usize]).to_le_bytes();
            let actual = memory.row(y as usize, x as usize * 4, 4);
            assert!(expected.iter().zip(actual).all(|(a, b)| a.abs_diff(*b) <= 1), "{x} {y}: {expected:?} {actual:?}");
        }
    }
}

#[test]
fn pictures_come_out_in_order() {
    let card = warp();
    let mut converter = Converter::new(&card, SIZE).unwrap();
    let mut nv12 = vec![0; length(SIZE)];
    assert!(!converter.read(&mut nv12, true, &mut Vec::new()).unwrap());
    for round in 0..3 {
        let pictures: Vec<_> = (0..SLOTS as u32).map(|i| noise(SIZE, round * 10 + i)).collect();
        for picture in &pictures {
            converter.add(&upload_bgra(&card, picture, SIZE), Vec::new()).unwrap();
        }
        assert!(converter.add(&upload_bgra(&card, &pictures[0], SIZE), Vec::new()).is_err());
        for picture in &pictures {
            assert!(converter.read(&mut nv12, true, &mut Vec::new()).unwrap());
            assert_near(&exactly(picture, SIZE), &nv12);
        }
    }
}

/// `draw` gives the picture for each number, from 0 on, or none when it is the same.
fn screen(place: Rect, is_hdr: bool, draw: impl Fn(&Card, i32) -> Option<ID3D11Texture2D> + 'static) -> Screen {
    let count = Cell::new(0);
    let next = Rc::new(move |card: &Card| draw(card, count.replace(count.get() + 1)));
    let mut screen = Screen::new(place, false, |_| 2.5, Arc::new(|event| println!("{event:?}")));
    screen.made_up = Some(MadeUp { place, is_hdr, next });
    screen.refresh();
    screen
}

fn read(screen: &mut dyn ConvertedFrames) -> Option<(i64, Vec<u8>)> {
    let mut nv12 = vec![0; length(SIZE)];
    screen.read(&mut nv12, true).map(|frame| (frame, nv12))
}

struct Clicks(Moment, Option<u64>);

impl Marks for Clicks {
    fn areas(&self) -> Vec<Rect> {
        self.0.areas()
    }

    fn look(&self) -> Option<u64> {
        self.1
    }

    fn draw(&self, pixels: &mut [u32]) {
        self.0.paint(pixels, &mut Boxes);
    }
}

#[test]
fn clicks_and_keys_look_as_if_drawn_before() {
    let size = Size::new(640, 360);
    let place = Rect::new(PLACE.x, PLACE.y, size.w, size.h);
    // In the middle, at two edges, and on top of the keys.
    for (x, y) in [(300, 200), (1, 1), (639, 359), (320, 330)] {
        let click = |x, y, left, held, progress| ClickMark { at: Point { x, y }, left, held, progress };
        let moment = Moment {
            picture: size,
            clicks: vec![click(x, y, true, true, 0.4), click(500, 90, false, false, 0.7)],
            keys: "Ctrl + Shift + S".into(),
            keys_opacity: 0.8,
        };
        let mut pixels = noise(size, 8);
        let plain = exactly(&pixels, size);
        let before = pixels.clone();
        let mut screen = screen(place, false, move |card, _| Some(upload_bgra(card, &before, size)));
        let seen = moment.clone();
        assert!(screen.converted().is_some() && screen.converting.as_ref().unwrap().converter.is_some());
        let mut drawn = Drawn { frames: Box::new(screen), see: move || Some(Box::new(Clicks(seen.clone(), None)) as Box<dyn Marks>) };
        let frames = drawn.converted().unwrap();
        frames.take(7, false, None, None).unwrap();
        let mut actual = vec![0; length(size)];
        assert_eq!(frames.read(&mut actual, true), Some(7));

        moment.paint(&mut pixels, &mut Boxes);
        let expected = exactly(&pixels, size);
        assert!(expected.iter().zip(&plain).filter(|(a, b)| a.abs_diff(**b) > 10).count() > 1000);
        assert_near(&expected, &actual);
    }
}

#[test]
fn a_picture_that_stays_the_same_is_not_taken_again() {
    let mut screen = screen(PLACE, false, |card, i| (i < 3).then(|| upload_bgra(card, &noise(SIZE, i as u32), SIZE)));
    let frames = screen.converted().unwrap();
    let mark = |look| Some(Box::new(Clicks(Moment { picture: SIZE, clicks: Vec::new(), keys: String::new(), keys_opacity: 0.0 }, look)) as Box<dyn Marks>);
    // The first was already read while starting.
    let steps = [
        (false, None, true), (false, None, true), (false, None, false), (true, None, true), (false, None, false), (false, Some(Some(1)), true),
        (false, Some(Some(1)), false), (false, Some(Some(2)), true), (false, Some(None), true), (false, Some(None), true), (false, None, true), (false, None, false),
    ];
    for (frame, (always, look, is_taken)) in (0..).zip(steps) {
        assert_eq!(frames.take(frame, always, look.and_then(mark), None).unwrap(), is_taken, "{frame}");
        assert_eq!(read(frames).map(|(number, _)| number), is_taken.then_some(frame));
    }
}

#[test]
fn what_changed_in_a_pause_is_there_after_it() {
    let mut screen = screen(PLACE, false, |card, i| (i < 3).then(|| upload_bgra(card, &noise(SIZE, i as u32), SIZE)));
    let frames = screen.converted().unwrap();
    assert!(frames.take(0, false, None, None).unwrap());
    read(frames).unwrap();
    // The last change is seen in the pause, and nothing moves after it.
    frames.keep_up();
    frames.keep_up();
    assert!(frames.take(1, false, None, None).unwrap());
    assert_near(&exactly(&noise(SIZE, 2), SIZE), &read(frames).unwrap().1);
    assert!(!frames.take(2, false, None, None).unwrap());
}

fn fail_at(screen: &mut Screen, step: i32, once: bool) -> Rc<Cell<i32>> {
    let steps = Rc::new(Cell::new(0));
    let count = steps.clone();
    let before = move || {
        count.set(count.get() + 1);
        let fails = if once { count.get() == step } else { count.get() >= step };
        if fails { Err(Error::new("The graphics card is gone.")) } else { Ok(()) }
    };
    screen.converting = Some(Converting { before_step: Some(Box::new(before)), ..Default::default() });
    screen.keep_on_card();
    steps
}

#[test]
fn a_card_that_fails_only_makes_it_slower() {
    // Before the first, while handing over the first, while reading one, and with others on their way.
    for step in [1, 2, 5, 6] {
        let mut screen = screen(PLACE, false, |card, i| Some(upload_bgra(card, &noise(SIZE, i as u32), SIZE)));
        let steps = fail_at(&mut screen, step, false);
        let mut seen = Vec::new();
        for frame in 0..9 {
            assert!(screen.has_room());
            assert!(ConvertedFrames::take(&mut screen, frame, false, None, None).unwrap());
            if frame % 2 == 1 {
                while let Some((number, nv12)) = read(&mut screen) {
                    assert_near(&exactly(&noise(SIZE, number as u32 + 1), SIZE), &nv12);
                    seen.push(number);
                }
            }
        }
        // Those that were on the card are lost.
        assert!(seen.is_sorted() && (5..=8).contains(&seen.len()) && seen.contains(&7), "{step}: {seen:?}");
        assert_eq!(steps.get(), step); // it is not tried again
    }
}

#[test]
fn the_newest_picture_is_taken_again_when_the_card_loses_it() {
    for ends in [false, true] {
        let mut screen = screen(PLACE, false, |card, i| (i < 3).then(|| upload_bgra(card, &noise(SIZE, i as u32), SIZE)));
        fail_at(&mut screen, 4, true);
        let take = |screen: &mut Screen, frame, always| ConvertedFrames::take(screen, frame, always, None, None).unwrap();
        assert!(take(&mut screen, 0, true) && take(&mut screen, 1, false));
        assert_eq!(read(&mut screen), None); // both are lost
        if ends {
            screen.take_lost(None).unwrap();
        } else {
            assert!(take(&mut screen, 2, false));
        }
        let (frame, nv12) = read(&mut screen).unwrap();
        assert_eq!(frame, if ends { 1 } else { 2 });
        assert_near(&exactly(&noise(SIZE, 2), SIZE), &nv12);
        assert!(!take(&mut screen, 3, false));
        screen.take_lost(None).unwrap(); // nothing is
        assert_eq!(read(&mut screen), None);
    }
}

#[test]
fn hdr_and_a_monitor_that_changes_give_the_right_pictures() {
    let light = |i: i32| -> Vec<[u16; 4]> { noise(SIZE, i as u32).iter().map(|n| [n & 0x3FFF, n >> 7 & 0x3FFF, n >> 10 & 0x3FFF, 0].map(|n| n as u16 + 0x0800)).collect() };
    let mut screen = screen(PLACE, true, move |card, i| Some(upload(card, &light(i), SIZE, DXGI_FORMAT_R16G16B16A16_FLOAT)));
    let mapper = Mapper::new(2.5);
    // One way after the other: the card, the preview, and the pixels as a GIF gets them.
    screen.converted().unwrap();
    let pixels = |i| light(i).iter().map(|pixel| mapper.map(*pixel)).collect::<Vec<_>>();
    let near = |a: &[u8], b: &[u8]| a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) <= 2);
    assert!(ConvertedFrames::take(&mut screen, 0, false, None, None).unwrap());
    assert!(near(&exactly(&pixels(1), SIZE), &read(&mut screen).unwrap().1));
    let mut seen = Vec::new();
    assert!(ConvertedFrames::take(&mut screen, 1, false, None, Some(&mut |pixels| seen = pixels.to_vec())).unwrap());
    assert!(near(crate::bytes(&pixels(2)), crate::bytes(&seen)));
    assert!(near(&exactly(&pixels(2), SIZE), &read(&mut screen).unwrap().1));
    let mut plain = vec![0; SIZE.pixels()];
    FrameSource::take(&mut screen, &mut plain).unwrap();
    assert!(near(crate::bytes(&pixels(3)), crate::bytes(&plain)));
    // Half of it is gone, so the screen would be copied. For a test that is black.
    screen.made_up.as_mut().unwrap().place.w /= 2;
    screen.refresh();
    assert!(ConvertedFrames::take(&mut screen, 2, false, None, None).unwrap());
    let black = exactly(&vec![0xFF00_0000; SIZE.pixels()], SIZE);
    assert_eq!(read(&mut screen), Some((2, black)));
}

/// Gray, with a red and a blue block close to every edge.
fn blocks(size: Size, level: i32) -> Vec<u32> {
    let level = level as u32;
    let gray = 0xFF00_0000 | level << 16 | level << 8 | level;
    let color = |i: i32| match (i % size.w, i / size.w) {
        (0..80, 0..60) => 0xFFFF_0000,
        (80..160, 0..60) => 0xFF00_00FF,
        _ => gray,
    };
    (0..size.pixels() as i32).map(color).collect()
}

#[test]
fn a_recording_shows_what_was_there() {
    let Some(ffmpeg) = installed() else { return };
    let size = Size::new(322, 182);
    let folder = Folder::new("oddsnap_test_").unwrap();
    // Also with a card that fails before the end.
    for (format, fails) in [(Format::Mp4, false), (Format::Mp4, true), (Format::Mkv, false), (Format::WebM, false)] {
        let path = folder.0.join(format!("converted.{}", format.ending()));
        let level = Arc::new(AtomicI32::new(40));
        let now = level.clone();
        let place = Rect::new(PLACE.x, PLACE.y, size.w, size.h);
        let frames = Box::new(move || -> Result<Box<dyn FrameSource>> {
            let (last, count) = (Cell::new(0), now.clone());
            let mut screen = screen(place, false, move |card, _| {
                let level = now.load(Ordering::Relaxed);
                (last.replace(level) != level).then(|| upload_bgra(card, &blocks(size, level), size))
            });
            if fails {
                fail_at(&mut screen, 0, true);
                let before = move || if count.load(Ordering::Relaxed) == 200 { Err(Error::new("The graphics card is gone.")) } else { Ok(()) };
                screen.converting.as_mut().unwrap().before_step = Some(Box::new(before));
            }
            Ok(Box::new(screen))
        });
        let options = VideoOptions { size, format, fps: 30, longest: Duration::from_secs(60), max_height: 0, warm_up: Duration::ZERO };
        let sources = Sources { converts: true, ..Sources::silent(frames) };
        let recorder = VideoRecorder::start(&ffmpeg, &path, options, sources, SystemClock::shared(), Arc::new(|event| println!("{event:?}"))).unwrap();
        let wait = || std::thread::sleep(Duration::from_millis(700));
        wait();
        recorder.set_paused(true);
        level.store(120, Ordering::Relaxed);
        wait();
        recorder.set_paused(false);
        wait();
        level.store(200, Ordering::Relaxed);
        wait();
        let expected = recorder.elapsed().as_secs_f64() * 30.0;
        let video = recorder.finish().unwrap();
        assert!(!video.ended_early);
        assert_eq!(video.first.unwrap().pixels, blocks(size, 40));

        let said = ffmpeg::describe(&ffmpeg, &path).unwrap();
        assert!(said.contains("(tv, bt709") && !said.contains("bt709/"), "{said}");
        let raw = folder.0.join("raw");
        let args = ffmpeg::Args::new("-y -i").one(&path).words("-f rawvideo -pix_fmt yuv420p").one(&raw);
        assert!(ffmpeg::run(&ffmpeg, &args, None).unwrap().is_good());
        let raw = std::fs::read(&raw).unwrap();
        let frames: Vec<&[u8]> = raw.chunks(length(size)).collect();
        // Without the pause of 21 or more. It counts from before the screen is opened.
        assert!((expected - 15.0..expected + 5.0).contains(&(frames.len() as f64)), "{} of {expected}", frames.len());
        let levels: Vec<u8> = frames.iter().map(|frame| frame[90 * 322 + 20]).collect();
        println!("{format:?} {fails}: {levels:?}");
        assert!((48..=53).contains(&levels[0]) && (186..=190).contains(levels.last().unwrap())); // 16 + 40 * 219 / 255
        assert!(levels.iter().any(|level| (117..=121).contains(level)) && levels.windows(2).all(|two| two[0] <= two[1] + 1));
        for frame in [frames[0], frames[frames.len() - 1]] {
            for (x, y, u, v) in [(1, 1, 102, 240), (38, 28, 102, 240), (41, 1, 240, 118), (78, 28, 240, 118), (20, 32, 128, 128), (120, 1, 128, 128)] {
                let at = size.pixels() + y * 161 + x;
                assert!(frame[at].abs_diff(u) <= 8 && frame[at + 161 * 91].abs_diff(v) <= 8, "{format:?} {x} {y}: {} {}", frame[at], frame[at + 161 * 91]);
            }
        }
    }
}

#[test]
fn a_discarded_recording_ends_with_pictures_on_their_way() {
    let Some(ffmpeg) = installed() else { return };
    let folder = Folder::new("oddsnap_test_").unwrap();
    let path = folder.0.join("gone.mp4");
    let frames = Box::new(|| -> Result<Box<dyn FrameSource>> { Ok(Box::new(screen(PLACE, false, |card, i| Some(upload_bgra(card, &noise(SIZE, i as u32), SIZE))))) });
    let options = VideoOptions { size: SIZE, format: Format::Mp4, fps: 60, longest: Duration::from_secs(60), max_height: 0, warm_up: Duration::ZERO };
    let sources = Sources { converts: true, ..Sources::silent(frames) };
    let recorder = VideoRecorder::start(&ffmpeg, &path, options, sources, SystemClock::shared(), Arc::new(|event| println!("{event:?}"))).unwrap();
    std::thread::sleep(Duration::from_millis(400));
    recorder.discard();
    assert!(!path.exists());
}

/// How FFmpeg itself does it, for the same picture.
#[test]
fn ffmpeg_gives_nearly_the_same_colors() {
    let Some(ffmpeg) = installed() else { return };
    let size = Size::new(322, 182);
    let folder = Folder::new("oddsnap_test_").unwrap();
    // Soft, because each has its own way at a hard edge.
    let pixels: Vec<u32> = (0..size.pixels() as u32).map(|i| (i % 322, i / 322)).map(|(x, y)| 0xFF00_0000 | (x * 255 / 321) << 16 | (y * 255 / 181) << 8 | (255 - x * 255 / 321)).collect();
    let (from, to) = (folder.0.join("bgra"), folder.0.join("nv12"));
    std::fs::write(&from, crate::bytes(&pixels)).unwrap();
    let args = ffmpeg::Args::new("-y -f rawvideo -pix_fmt bgra -s 322x182 -i").one(&from);
    let args = args.words("-vf scale=out_color_matrix=bt709:out_range=tv:flags=accurate_rnd+full_chroma_int,format=nv12 -f rawvideo").one(&to);
    assert!(ffmpeg::run(&ffmpeg, &args, None).unwrap().is_good());
    let mut screen = screen(Rect::new(PLACE.x, PLACE.y, size.w, size.h), false, move |card, _| Some(upload_bgra(card, &pixels, size)));
    let frames = screen.converted().unwrap();
    frames.take(0, true, None, None).unwrap();
    let mut actual = vec![0; length(size)];
    frames.read(&mut actual, true).unwrap();
    let most = std::fs::read(&to).unwrap().iter().zip(&actual).map(|(a, b)| a.abs_diff(*b)).max();
    println!("up to {most:?}");
    assert!(most.unwrap() <= 2);
}

/// How long each way takes. For looking at.
#[test]
#[ignore]
fn how_long_a_picture_takes() {
    let size = Size::new(3840, 2160);
    let pixels = noise(size, 1);
    let card = Rc::new(Card::new(D3D_DRIVER_TYPE_HARDWARE).unwrap());
    let texture = upload_bgra(&card, &pixels, size);
    let (mut converter, mut nv12, mut scratch) = (Converter::new(&card, size).unwrap(), vec![0; length(size)], Vec::new());
    let start = std::time::Instant::now();
    for _ in 0..30 {
        converter.add(&texture, Vec::new()).unwrap();
        converter.read(&mut nv12, true, &mut scratch).unwrap();
    }
    println!("card: {:?}", start.elapsed() / 30);
    let start = std::time::Instant::now();
    convert(&pixels, size, Rect::new(0, 0, size.w, size.h), &mut nv12);
    println!("processor: {:?}", start.elapsed());
}
