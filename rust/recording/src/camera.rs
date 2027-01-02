//! The camera in a corner of the video.

use crate::ffmpeg::{command, Args, Running};
use crate::{Error, Result, Size};
use oddsnap_core::geometry::Rect;
use std::io::Read;
use std::path::Path;
use std::process::Stdio;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

/// In the order of the settings file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    BottomRight,
    BottomLeft,
    TopRight,
    TopLeft,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraSize {
    Small,
    Medium,
    Large,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CameraOptions {
    pub corner: Corner,
    pub size: CameraSize,
    pub mirror: bool,
}

/// Goes on by itself, until it is dropped.
pub trait Camera: Send {
    /// The newest picture, or nothing before the first.
    fn look(&self, see: &mut dyn FnMut(&[u32], Size));
}

pub fn place(frame: Size, camera: Size, options: CameraOptions) -> Rect {
    if frame.is_empty() || camera.is_empty() {
        return Rect::EMPTY;
    }
    let round = |value: f64| value.round_ties_even() as i32;
    let shape = f64::from(camera.w) / f64::from(camera.h);
    let margin = round(f64::from(frame.w.min(frame.h)) * 0.03).max(8);
    let share = match options.size {
        CameraSize::Small => 0.20,
        CameraSize::Medium => 0.28,
        CameraSize::Large => 0.36,
    };
    let mut h = round(f64::from(frame.h) * share);
    let mut w = round(f64::from(h) * shape);
    // Stays inside on small or narrow recordings.
    let widest = (frame.w / 2 - margin).max(1);
    if w > widest {
        w = widest;
        h = round(f64::from(w) * (f64::from(camera.h) / f64::from(camera.w)));
    }
    let (w, h) = (w.max(1), h.min(frame.h - margin * 2).max(1));
    let right = matches!(options.corner, Corner::BottomRight | Corner::TopRight);
    let bottom = matches!(options.corner, Corner::BottomRight | Corner::BottomLeft);
    let x = if right { frame.w - margin - w } else { margin };
    let y = if bottom { frame.h - margin - h } else { margin };
    Rect::new(x.max(0), y.max(0), w, h)
}

pub fn draw(frame: &mut [u32], size: Size, camera: &[u32], camera_size: Size, options: CameraOptions) {
    let place = place(size, camera_size, options);
    let w = place.w.min(size.w - place.x);
    if place.is_empty() || w <= 0 || frame.len() < size.pixels() || camera.len() < camera_size.pixels() {
        return;
    }
    let radius = place.w.min(place.h) as f32 * 0.08;
    let corner = radius.ceil() as i32;
    let from = |at: i32, all: i32, part: i32| ((f64::from(at) + 0.5) * (f64::from(all) / f64::from(part))) as i32;
    let columns: Vec<usize> = (0..w)
        .map(|x| from(x, camera_size.w, place.w).min(camera_size.w - 1))
        .map(|x| if options.mirror { camera_size.w - 1 - x } else { x } as usize)
        .collect();
    for y in 0..place.h.min(size.h - place.y) {
        let row = from(y, camera_size.h, place.h).min(camera_size.h - 1) as usize * camera_size.w as usize;
        let start = (place.y + y) as usize * size.w as usize + place.x as usize;
        let rounded = y < corner || y >= place.h - corner;
        for (x, (to, column)) in frame[start..][..w as usize].iter_mut().zip(&columns).enumerate() {
            let mut pixel = camera[row + column];
            let x = x as i32;
            // Only the corners are see-through anywhere.
            if rounded && (x < corner || x >= place.w - corner) {
                let covered = cover(x as f32 + 0.5, y as f32 + 0.5, place.w, place.h, radius);
                if covered <= 0.0 {
                    continue;
                }
                if covered < 1.0 {
                    pixel = blend(*to, pixel, covered);
                }
            }
            *to = pixel | 0xFF00_0000;
        }
    }
}

fn blend(under: u32, over: u32, amount: f32) -> u32 {
    [0, 8, 16].into_iter().fold(0, |all, shift| {
        let (under, over) = ((under >> shift & 255) as f32, (over >> shift & 255) as f32);
        all | ((under + (over - under) * amount).round_ties_even() as u32) << shift
    })
}

/// How much of a pixel lies inside a rounded rectangle.
fn cover(x: f32, y: f32, w: i32, h: i32, radius: f32) -> f32 {
    if radius <= 0.0 {
        return 1.0;
    }
    let near = |at: f32, end: f32| if at < radius { radius } else if at > end - radius { end - radius } else { at };
    let (dx, dy) = (x - near(x, w as f32), y - near(y, h as f32));
    if dx == 0.0 && dy == 0.0 {
        return 1.0;
    }
    (radius + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0)
}

/// Read through FFmpeg, on Mac and Linux. Always this size, so nobody has to ask the camera first.
const READ: Size = Size::new(1280, 720);

pub struct FfmpegCamera {
    newest: Arc<Mutex<Option<Vec<u32>>>>,
    _process: Running,
}

/// `device` is a name on a Mac, and a path like `/dev/video0` on Linux.
pub fn device_input(device: &str, mac: bool) -> Args {
    let input = if mac { "-f avfoundation -framerate 30 -i" } else { "-f v4l2 -i" };
    Args::new(input).one(device)
}

/// Some cameras need a few seconds to wake up.
pub(crate) const FIRST_PICTURE: Duration = Duration::from_secs(15);

impl FfmpegCamera {
    /// Waits for the first picture, for FFmpeg also starts when it cannot open the camera.
    pub fn start(ffmpeg: &Path, input: Args) -> Result<Self> {
        let Size { w, h } = READ;
        let args = Args::new("-hide_banner -loglevel error -nostdin -fflags nobuffer")
            .and(input)
            .words("-vf")
            .one(format!("scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h}"))
            .words("-r 30 -f rawvideo -pix_fmt bgra pipe:1");
        let mut process = Running::new(command(ffmpeg).args(args.0).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?);
        let newest = Arc::new(Mutex::new(None));
        let (tell, first) = mpsc::sync_channel(1);
        if let Some(mut output) = process.0.stdout.take() {
            let newest = newest.clone();
            std::thread::spawn(move || {
                let mut next = vec![0; READ.pixels()];
                while output.read_exact(crate::bytes_mut(&mut next)).is_ok() {
                    let old = newest.lock().unwrap().replace(next);
                    next = old.unwrap_or_else(|| vec![0; READ.pixels()]);
                    let _ = tell.try_send(());
                }
            });
        }
        match first.recv_timeout(FIRST_PICTURE) {
            Ok(()) => Ok(Self { newest, _process: process }),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(Error::new("FFmpeg could not open the camera.")),
            Err(mpsc::RecvTimeoutError::Timeout) => Err(Error::new("The camera gave no picture.")),
        }
    }
}

impl Camera for FfmpegCamera {
    fn look(&self, see: &mut dyn FnMut(&[u32], Size)) {
        if let Some(picture) = &*self.newest.lock().unwrap() {
            see(picture, READ);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HD: Size = Size::new(1920, 1080);
    const CAMERA: Size = Size::new(1280, 720);

    fn options(corner: Corner, size: CameraSize) -> CameraOptions {
        CameraOptions { corner, size, mirror: true }
    }

    #[test]
    fn it_sits_in_the_chosen_corner() {
        for (corner, right, bottom) in
            [(Corner::BottomRight, true, true), (Corner::BottomLeft, false, true), (Corner::TopRight, true, false), (Corner::TopLeft, false, false)]
        {
            let r = place(HD, CAMERA, options(corner, CameraSize::Medium));
            assert!(r.x >= 0 && r.y >= 0 && r.right() <= HD.w && r.bottom() <= HD.h);
            assert_eq!((r.x > 960, r.y > 540), (right, bottom));
            assert!((1.75..=1.80).contains(&(f64::from(r.w) / f64::from(r.h))));
        }
        let narrow = place(Size::new(300, 1000), CAMERA, options(Corner::BottomRight, CameraSize::Large));
        assert!(!narrow.is_empty() && narrow.right() <= 300 && narrow.bottom() <= 1000 && narrow.w <= 150);
    }

    #[test]
    fn it_is_mirrored_and_touches_nothing_else() {
        let (size, camera_size) = (Size::new(200, 100), Size::new(4, 2));
        let (red, blue) = (0xFFFF_0000, 0xFF00_00FF);
        let camera = [red, red, blue, blue, red, red, blue, blue];
        let options = options(Corner::TopLeft, CameraSize::Large);
        let mut frame = vec![0; size.pixels()];
        draw(&mut frame, size, &camera, camera_size, options);
        let r = place(size, camera_size, options);
        let row = &frame[((r.y + r.h / 2) * size.w) as usize..][..size.w as usize];
        assert_eq!((row[r.x as usize + 2], row[r.right() as usize - 3]), (blue, red));
        assert_eq!(frame.last(), Some(&0));
        // Smaller than the margin.
        for size in [Size::new(3, 2), Size::new(20, 12)] {
            draw(&mut vec![0; size.pixels()], size, &camera, camera_size, options);
        }
    }

    #[test]
    fn corners_are_round_and_the_middle_is_solid() {
        assert_eq!([cover(0.5, 0.5, 100, 60, 10.0), cover(50.0, 30.0, 100, 60, 10.0), cover(50.0, 0.5, 100, 60, 10.0)], [0.0, 1.0, 1.0]);
    }

    #[test]
    fn a_camera_that_cannot_start_is_an_error() {
        let Some(ffmpeg) = crate::ffmpeg::tests::installed() else { return };
        let began = std::time::Instant::now();
        assert!(FfmpegCamera::start(&ffmpeg, Args::new("-f lavfi -i nothing_like_this")).is_err());
        assert!(began.elapsed() < FIRST_PICTURE);
    }

    #[test]
    fn reads_pictures_through_ffmpeg() {
        let Some(ffmpeg) = crate::ffmpeg::tests::installed() else { return };
        let camera = FfmpegCamera::start(&ffmpeg, Args::new("-re -f lavfi -i color=red:size=320x240:rate=30")).unwrap();
        let start = std::time::Instant::now();
        let mut seen = None;
        while seen.is_none() && start.elapsed().as_secs() < 20 {
            camera.look(&mut |picture, size| seen = Some((picture[size.pixels() / 2], picture.len() == size.pixels())));
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let (pixel, whole) = seen.unwrap();
        assert!(whole && pixel >> 16 & 255 > 240 && pixel & 0xFFFF < 0x1010, "{pixel:x}");
    }
}
