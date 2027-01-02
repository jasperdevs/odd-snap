//! Hands pictures and sound to FFmpeg together with the moment they belong to. Without those moments every picture that
//! was missed had to be sent again, and a computer that could not keep up only fell further behind.

use crate::sound::SoundFormat;
use crate::Size;
use std::io::{Result, Write};
use std::time::Duration;

pub struct StreamWriter<W>(W);

impl<W: Write> StreamWriter<W> {
    /// Pictures are as `nv12` describes them.
    pub fn new(mut output: W, size: Size, fps: i32, sounds: &[SoundFormat]) -> Result<Self> {
        let header = [element(0x4282, b"matroska"), element(0x4287, &[4]), element(0x4285, &[2])].concat();
        output.write_all(&element(0x1A45_DFA3, &header))?;
        output.write_all(&[0x18, 0x53, 0x80, 0x67, 1, 255, 255, 255, 255, 255, 255, 255])?; // open until the recording stops
        output.write_all(&element(0x1549_A966, &element(0x2A_D7B1, &shortest(1_000_000))))?; // times are in milliseconds
        let picture = [element(0xB0, &shortest(size.w as u64)), element(0xBA, &shortest(size.h as u64)), element(0x2E_B524, b"NV12")];
        let track = [
            element(0xD7, &[1]),
            element(0x73C5, &[1]),
            element(0x83, &[1]), // video
            element(0x23_E383, &shortest(1_000_000_000 / fps.max(1) as u64)), // how long a picture lasts, for the last one
            element(0x86, b"V_UNCOMPRESSED"),
            element(0xE0, &picture.concat()),
        ];
        let mut tracks = element(0xAE, &track.concat());
        for (number, sound) in (2..).zip(sounds) {
            let format = [
                element(0xB5, &f64::from(sound.rate).to_be_bytes()),
                element(0x9F, &[sound.channels as u8]),
                element(0x6264, &[16]), // bits
            ];
            let track = [
                element(0xD7, &[number]),
                element(0x73C5, &[number]),
                element(0x83, &[2]), // sound
                element(0x86, b"A_PCM/INT/LIT"),
                element(0xE1, &format.concat()),
            ];
            tracks.extend(element(0xAE, &track.concat()));
        }
        output.write_all(&element(0x1654_AE6B, &tracks))?;
        Ok(Self(output))
    }

    pub fn picture(&mut self, pixels: &[u8], time: Duration) -> Result<()> {
        self.block(1, pixels, time)
    }

    /// For the sounds in their order, from 0.
    pub fn sound(&mut self, number: usize, samples: &[u8], time: Duration) -> Result<()> {
        self.block(number as u8 + 2, samples, time)
    }

    fn block(&mut self, track: u8, data: &[u8], time: Duration) -> Result<()> {
        let moment = element(0xE7, &shortest((time.as_secs_f64() * 1000.0).round_ties_even() as u64));
        // At the time of the cluster, and complete in itself.
        let block = [&[0xA3][..], &length(data.len() + 4), &[0x80 | track, 0, 0, 0x80]].concat();
        let start = [&[0x1F, 0x43, 0xB6, 0x75][..], &length(moment.len() + block.len() + data.len()), &moment, &block];
        self.0.write_all(&start.concat())?;
        self.0.write_all(data)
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
    fn pictures_and_sound_come_with_their_time() {
        let mut file = Vec::new();
        let sounds = [crate::sound::DESKTOP, crate::sound::MICROPHONE];
        let mut writer = StreamWriter::new(&mut file, Size::new(2, 2), 60, &sounds).unwrap();
        writer.picture(&[7; 6], Duration::from_secs_f64(1.0 / 60.0)).unwrap();
        writer.sound(1, &[5; 4], Duration::from_millis(300)).unwrap();
        let cluster = |bytes: usize, time: &[u8], track, data: &[u8]| {
            let moment = [&[0xE7], &length(time.len())[..], time].concat();
            [&[0x1F, 0x43, 0xB6, 0x75], &length(bytes)[..], &moment, &[0xA3], &length(data.len() + 4), &[track, 0, 0, 0x80], data].concat()
        };
        assert!(file.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]));
        assert!(file.ends_with(&[cluster(29, &[17], 0x81, &[7; 6]), cluster(28, &[1, 44], 0x83, &[5; 4])].concat()));
        let has = |text: &[u8]| file.windows(text.len()).filter(|part| *part == text).count();
        assert_eq!([has(b"NV12"), has(b"A_PCM/INT/LIT")], [1, 2]);
    }
}
