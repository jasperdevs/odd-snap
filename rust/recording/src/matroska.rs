//! Hands pictures to FFmpeg together with the moment they belong to. Without those moments every picture that was
//! missed had to be sent again, and a computer that could not keep up only fell further behind.

use crate::Size;
use std::io::{Result, Write};
use std::time::Duration;

pub struct TimedFrameWriter<W>(W);

impl<W: Write> TimedFrameWriter<W> {
    pub fn new(mut output: W, size: Size, fps: i32, nv12: bool) -> Result<Self> {
        let header = [element(0x4282, b"matroska"), element(0x4287, &[4]), element(0x4285, &[2])].concat();
        output.write_all(&element(0x1A45_DFA3, &header))?;
        output.write_all(&[0x18, 0x53, 0x80, 0x67, 1, 255, 255, 255, 255, 255, 255, 255])?; // open until the recording stops
        output.write_all(&element(0x1549_A966, &element(0x2A_D7B1, &shortest(1_000_000))))?; // times are in milliseconds
        let picture = [
            element(0xB0, &shortest(size.w as u64)),
            element(0xBA, &shortest(size.h as u64)),
            element(0x2E_B524, if nv12 { b"NV12" } else { b"BGRA" }),
        ];
        let track = [
            element(0xD7, &[1]),
            element(0x73C5, &[1]),
            element(0x83, &[1]), // video
            element(0x23_E383, &shortest(1_000_000_000 / fps.max(1) as u64)), // how long a picture lasts, for the last one
            element(0x86, b"V_UNCOMPRESSED"),
            element(0xE0, &picture.concat()),
        ];
        output.write_all(&element(0x1654_AE6B, &element(0xAE, &track.concat())))?;
        Ok(Self(output))
    }

    pub fn write(&mut self, pixels: &[u8], time: Duration) -> Result<()> {
        let moment = element(0xE7, &shortest((time.as_secs_f64() * 1000.0).round_ties_even() as u64));
        // Track 1, at the time of the cluster, and complete in itself.
        let block = [&[0xA3][..], &length(pixels.len() + 4), &[0x81, 0, 0, 0x80]].concat();
        let start = [&[0x1F, 0x43, 0xB6, 0x75][..], &length(moment.len() + block.len() + pixels.len()), &moment, &block];
        self.0.write_all(&start.concat())?;
        self.0.write_all(pixels)
    }
}

fn element(id: u64, content: &[u8]) -> Vec<u8> {
    [&shortest(id)[..], &length(content.len()), content].concat()
}

/// Without zeros in front.
fn shortest(value: u64) -> Vec<u8> {
    let bytes = value.to_be_bytes();
    bytes[(value.leading_zeros() as usize / 8).min(7)..].to_vec()
}

fn length(bytes: usize) -> [u8; 8] {
    let mut length = (bytes as u64).to_be_bytes();
    length[0] = 1; // the length itself takes 8 bytes
    length
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_as_short_as_they_can_be() {
        assert_eq!([shortest(0), shortest(255), shortest(256), shortest(0x1A45_DFA3)], [vec![0], vec![255], vec![1, 0], vec![0x1A, 0x45, 0xDF, 0xA3]]);
        assert_eq!(length(300), [1, 0, 0, 0, 0, 0, 1, 44]);
    }

    #[test]
    fn a_picture_comes_with_its_time() {
        let mut file = Vec::new();
        let mut writer = TimedFrameWriter::new(&mut file, Size::new(2, 1), 60, false).unwrap();
        writer.write(&[7; 8], Duration::from_secs_f64(1.0 / 60.0)).unwrap();
        let cluster = [&[0x1F, 0x43, 0xB6, 0x75][..], &length(31), &[0xE7], &length(1), &[17, 0xA3], &length(12), &[0x81, 0, 0, 0x80], &[7; 8]].concat();
        assert!(file.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) && file.ends_with(&cluster));
        let colors = |nv12| {
            let mut file = Vec::new();
            TimedFrameWriter::new(&mut file, Size::new(2, 2), 60, nv12).unwrap();
            file[file.len() - 4..].to_vec()
        };
        assert_eq!([colors(false), colors(true)], [b"BGRA", b"NV12"]);
    }
}
