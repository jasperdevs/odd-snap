//! Makes a GIF of what FFmpeg reads. Its own way goes over everything twice, on one thread.

use super::many::Many;
use super::{frame_delay, END};
use crate::ffmpeg::{command, Args, Running, Said};
use crate::{Error, Result, Size};
use std::io::{BufWriter, Read, Write};
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// `input` is everything up to the output, with pictures of this size and at this rate. `folder` is where it runs, and
/// `progress` gets how much was made.
#[allow(clippy::too_many_arguments)]
pub fn make(ffmpeg: &Path, input: &Args, folder: Option<&Path>, output: &Path, size: Size, fps: f64, progress: &mut dyn FnMut(Duration), cancel: &AtomicBool) -> Result<()> {
    let mut command = command(ffmpeg);
    command.args(["-hide_banner", "-loglevel", "error", "-nostdin"]).args(&input.0).args(["-an", "-sn", "-f", "rawvideo", "-pix_fmt", "bgra", "pipe:1"]);
    if let Some(folder) = folder {
        command.current_dir(folder);
    }
    let mut process = Running::new(command.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?);
    let mut said = process.0.stderr.take().map(Said::listen).unwrap_or_default();
    let mut pictures = process.0.stdout.take().ok_or_else(|| Error::new("FFmpeg did not start."))?;
    let mut many = Many::new(size, false, Box::new(BufWriter::with_capacity(1 << 18, std::fs::File::create(output)?)))?;
    let mut count = 0;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let Some(mut pixels) = many.buffer(Duration::from_millis(200)) else { continue };
        if pictures.read_exact(crate::bytes_mut(&mut pixels)).is_err() {
            break;
        }
        if !many.add(pixels, frame_delay(count, fps), false) {
            break;
        }
        count += 1;
        progress(Duration::from_secs_f64(f64::from(count) / fps));
    }
    drop(pictures);
    if let Some(error) = many.finish().failure {
        return Err(error.into());
    }
    let has_ended = process.wait_for_exit();
    if !has_ended || process.code() != 0 || count == 0 {
        let said = said.finish();
        return Err(Error::new(said.lines().last().filter(|reason| !reason.is_empty()).unwrap_or("FFmpeg failed.")));
    }
    std::fs::File::options().append(true).open(output)?.write_all(&[END])?;
    Ok(())
}
