//! Every sound of the app. Each pack is one instrument, built from the way the real thing vibrates, and plays every
//! event on it in a small shared room. They are heard a hundred times a day, so they are short, clear and quiet, a touch
//! more than a tune, and no two in a row are quite the same. What rings lies between 400 and 2000 Hz where it can: button
//! sounds are most pleasant and confirm best there (Altinsoy 2020, doi 10.1250/ast.41.173). Below it they are muddy,
//! above it only a short edge is welcome. Only the shutter is recorded: a real camera, and pieces of it for other events.

use crate::random::Random;
use crate::sound::{Sound, RATE};
use crate::track::{fade, Mode, Track};
use crate::{Event, Pack};
use std::f64::consts::PI;

/// A recording starts 260 ms after its sound does. Longer than this, a microphone would hear the end of it.
const RECORD_START: f64 = 0.22;

const SHUTTER: &[u8] = include_bytes!("../../../src/OddSnap/Assets/shutter.wav");
const SHUTTER_OPEN: &[u8] = include_bytes!("../../../src/OddSnap/Assets/shutter-open.wav");
const SHUTTER_CLOSE: &[u8] = include_bytes!("../../../src/OddSnap/Assets/shutter-close.wav");

/// One strike: when, how high (semitones above the pack's own pitch) and how hard.
#[derive(Clone, Copy)]
struct Hit(f64, f64, f64);

struct Instrument {
    /// Seconds, including the room.
    length: f64,
    /// How much of the room is heard.
    room: f64,
    loudness: f64,
    strike: fn(&mut Track, Hit),
}

/// `take` is the same sound played once more: a hair higher or lower, harder or softer. Take 0 is as written.
pub fn render(pack: Pack, event: Event, take: u8) -> Sound {
    let mut hand = Random::new(i32::from(take));
    let mut vary = |amount: f64| if take == 0 { 0.0 } else { hand.either_side() * amount };
    let Instrument { length, room, loudness, mut strike } = instrument(pack);
    let mut track = Track::new(if event == Event::RecordStart { RECORD_START } else { length });
    let speed = 1.0 + vary(0.06);
    if let (Pack::Shutter, Some(recording)) = (pack, recording(event)) {
        track.recording(&load(recording), 0.0, speed, 1.0);
        strike = camera_body;
    }
    for Hit(time, pitch, force) in hits(pack, event) {
        let pitch = pitch + vary(0.35);
        strike(&mut track, Hit(time / speed, pitch, force * (1.0 + vary(0.1))));
    }
    track.room(room);
    // What is heard most is a little quieter, and an upload that starts is only a hint.
    track.finish(
        loudness
            * match event {
                Event::Capture => 0.845,
                Event::UploadStart => 0.72,
                _ => 1.0,
            },
    )
}

/// Starting to record opens the shutter, stopping closes it.
fn recording(event: Event) -> Option<&'static [u8]> {
    match event {
        Event::Capture => Some(SHUTTER),
        Event::RecordStart => Some(SHUTTER_OPEN),
        Event::RecordStop => Some(SHUTTER_CLOSE),
        _ => None,
    }
}

fn load(file: &[u8]) -> Vec<f32> {
    let sound = Sound::from_wav(file).expect("a file of ours");
    let both = |frame: &[i16]| {
        let sum: f64 = frame.iter().map(|sample| f64::from(f32::from(*sample) / 32768.0)).sum();
        (sum / frame.len() as f64) as f32
    };
    let samples: Vec<f32> = sound.samples.chunks_exact(sound.channels.into()).map(both).collect();

    // The camera is silent for a moment before it clicks.
    let peak = samples.iter().fold(0.0f32, |peak, sample| peak.max(sample.abs()));
    let click = samples.iter().position(|sample| sample.abs() > peak * 0.15).unwrap_or(0);
    samples[click.saturating_sub(RATE as usize / 1000)..].iter().map(|sample| sample / peak).collect()
}

fn instrument(pack: Pack) -> Instrument {
    let made = |length, room, loudness, strike| Instrument { length, room, loudness, strike };
    match pack {
        Pack::Default | Pack::Custom => made(0.20, 0.0, 1.0, tap),
        Pack::Soft => made(0.42, 0.08, 0.8, marimba),
        Pack::Retro => made(0.42, 0.06, 0.95, electric_piano),
        Pack::Shutter => made(0.30, 0.04, 1.0, shutter),
        Pack::Chime => made(0.48, 0.11, 0.9, glass),
        Pack::Pop => made(0.28, 0.06, 1.0, droplet),
        Pack::Click => made(0.24, 0.04, 1.0, key),
        Pack::Arcade => made(0.32, 0.04, 1.05, chip),
    }
}

fn hits(pack: Pack, event: Event) -> Vec<Hit> {
    use Event::*;
    use Pack::{Arcade, Click, Custom, Default, Pop, Shutter};
    match (pack, event) {
        // Under the recording: the weight of the camera body, higher when it opens than when it closes, and exactly on
        // its clicks.
        (Shutter, Capture) => vec![Hit(0.0, 1.0, 0.10), Hit(0.022, 0.0, 0.16), Hit(0.082, -3.0, 0.34)],
        (Shutter, RecordStart) => vec![Hit(0.0, 0.0, 0.12), Hit(0.024, 4.0, 0.36)],
        (Shutter, RecordStop) => vec![Hit(0.0, -1.0, 0.12), Hit(0.042, -7.0, 0.4)],
        // The other events are the camera's small parts: a dial, a lever, a button.
        (Shutter, Color) => vec![Hit(0.0, 5.0, 0.8)],
        (Shutter, Text) => vec![Hit(0.0, 0.0, 0.7), Hit(0.07, 4.0, 0.9)],
        (Shutter, Scan) => vec![Hit(0.0, 2.0, 0.6), Hit(0.06, 4.0, 0.75), Hit(0.12, 7.0, 0.9)],
        (Shutter, UploadStart) => vec![Hit(0.0, 0.0, 0.7)],
        (Shutter, UploadDone) => vec![Hit(0.0, 0.0, 0.7), Hit(0.09, 5.0, 0.9)],
        (Shutter, Error) => vec![Hit(0.0, -6.0, 0.9), Hit(0.12, -9.0, 0.9)],

        // A key going down and coming back up.
        (Click, Capture) => vec![Hit(0.0, 0.0, 1.0), Hit(0.062, 5.0, 0.28)],
        (Click, RecordStart) => vec![Hit(0.0, 0.0, 0.8), Hit(0.07, 5.0, 1.0)],
        (Click, RecordStop) => vec![Hit(0.0, 5.0, 0.8), Hit(0.085, 0.0, 1.0)],
        (Click, Scan) => vec![Hit(0.0, 3.0, 0.6), Hit(0.055, 5.0, 0.7), Hit(0.11, 8.0, 0.9)],
        (Click, Error) => vec![Hit(0.0, -5.0, 1.0), Hit(0.1, -6.0, 0.9)],

        (Pop, Capture) => vec![Hit(0.0, 0.0, 1.0), Hit(0.055, 5.0, 0.28)],
        (Pop, Scan) => vec![Hit(0.0, 0.0, 0.7), Hit(0.05, 4.0, 0.8), Hit(0.1, 9.0, 0.9)],

        (Arcade, Capture) => vec![Hit(0.0, 0.0, 1.0), Hit(0.045, 7.0, 0.55)],
        (Arcade, UploadDone) => vec![Hit(0.0, 0.0, 0.8), Hit(0.05, 4.0, 0.85), Hit(0.1, 7.0, 0.9), Hit(0.15, 12.0, 1.0)],

        (Default | Custom, Capture) => vec![Hit(0.0, 0.0, 1.0)],
        (Default | Custom, RecordStart) => vec![Hit(0.0, -5.0, 0.8), Hit(0.07, 2.0, 1.0)],
        (Default | Custom, RecordStop) => vec![Hit(0.0, 2.0, 0.8), Hit(0.1, -5.0, 1.0)],
        (Default | Custom, UploadStart) => vec![Hit(0.0, 4.0, 0.6)],
        (Default | Custom, UploadDone) => vec![Hit(0.0, 4.0, 0.7), Hit(0.085, 9.0, 1.0)],
        (Default | Custom, Error) => vec![Hit(0.0, -4.0, 0.9), Hit(0.11, -7.0, 1.0)],

        // One touch, not a tune: the octave only brightens the first.
        (_, Capture) => vec![Hit(0.0, 0.0, 1.0), Hit(0.01, 12.0, 0.25)],

        (_, Color) => vec![Hit(0.0, 7.0, 0.8)],
        (_, Text) => vec![Hit(0.0, 0.0, 0.7), Hit(0.055, 5.0, 0.75)],
        (_, Scan) => vec![Hit(0.0, 0.0, 0.6), Hit(0.055, 5.0, 0.7), Hit(0.11, 9.0, 0.75)],
        (_, RecordStart) => vec![Hit(0.0, 0.0, 0.8), Hit(0.07, 7.0, 1.0)],
        (_, RecordStop) => vec![Hit(0.0, 7.0, 0.8), Hit(0.1, 0.0, 1.0)],
        // The note an upload starts with is where its end begins.
        (_, UploadStart) => vec![Hit(0.0, 7.0, 0.6)],
        (_, UploadDone) => vec![Hit(0.0, 7.0, 0.7), Hit(0.085, 12.0, 1.0)],
        (_, Error) => vec![Hit(0.0, -2.0, 0.9), Hit(0.11, -5.0, 1.0)],
    }
}

fn higher(frequency: f64, semitones: f64) -> f64 {
    frequency * 2f64.powf(semitones / 12.0)
}

/// Default: a soft tap with a tiny tick on its edge. Its note settles a hair lower, over an octave above and a short
/// hollow below.
fn tap(track: &mut Track, Hit(time, pitch, force): Hit) {
    let rise = |t: f64, attack: f64| if t < attack { (PI / 2.0 * t / attack).sin() } else { 1.0 };
    let size = higher(1.0, pitch);
    let mut tick = Random::new(42);
    track.sides.add(time, 0.2, |t, _| {
        if t == 0.0 {
            tick = Random::new(42); // the same on both sides
        }
        let f = (720.0 + 20.0 * (-t * 80.0).exp()) * size;
        let sample = tick.either_side() * (-t * 400.0).exp() * 0.06
            + (2.0 * PI * f * t).sin() * rise(t, 0.004) * (-t * 32.0).exp() * 0.30
            + (4.0 * PI * f * t).sin() * rise(t, 0.004) * (-t * 55.0).exp() * 0.107
            + (2.0 * PI * 260.0 * size * t).sin() * rise(t, 0.006) * (-t * 25.0).exp() * 0.12;
        force * (sample * 1.2).tanh()
    });
}

/// Soft: a wooden marimba bar (tuned 1 : 3.9 : 9.2) and a felt mallet. Harder hits are brighter.
fn marimba(track: &mut Track, Hit(time, pitch, force): Hit) {
    let f = higher(523.25, pitch);
    let modes = [Mode(f, 1.0, 0.075), Mode(f * 3.93, 0.18 * force, 0.028), Mode(f * 9.2, 0.05 * force, 0.010)];
    track.ring(time, force, 0.002, 0.08, 0.08, &modes);
    track.noise(time, force * 0.2, 0.004, 900.0, 6000.0);
}

/// Retro: an 80s electric piano. A sine bends the phase of another, with a short bell on the attack.
fn electric_piano(track: &mut Track, Hit(time, pitch, force): Hit) {
    let f = higher(466.0, pitch);
    track.sides.add(time, 0.40, |t, side| {
        let phase = 2.0 * PI * f * (1.0 + side * 0.0016) * t; // two sides slightly apart: a chorus
        let body = (phase + phase.sin() * (0.25 + 1.2 * force * (-t / 0.07).exp())).sin();
        let bell = (phase + (phase * 14.0).sin() * 0.45 * (-t / 0.03).exp()).sin() - phase.sin();
        force * fade(t, 0.002) * (-t / 0.10).exp() * (body + bell * 0.6)
    });
}

/// Chime: a glass bar. Every part of it is a close pair, so it shimmers instead of standing still.
fn glass(track: &mut Track, Hit(time, pitch, force): Hit) {
    let f = higher(880.0, pitch);
    let modes = [
        Mode(f * 0.9993, 0.6, 0.13),
        Mode(f * 1.0007, 0.6, 0.12),
        Mode(f * 0.5, 0.1, 0.03),
        Mode(f * 2.756, 0.17, 0.06),
        Mode(f * 2.761, 0.14, 0.055),
        Mode(f * 5.404, 0.06, 0.022),
    ];
    track.ring(time, force, 0.0015, 0.2, 0.0, &modes);
    track.noise(time, force * 0.12, 0.002, 2500.0, 9000.0);
}

/// Pop: an air bubble closing in water. Its note rises as it shrinks.
fn droplet(track: &mut Track, Hit(time, pitch, force): Hit) {
    let f = higher(480.0, pitch);
    track.sides.add(time, 0.16, |t, _| {
        let phase = 2.0 * PI * f * (t + 4.5 * t * t);
        let tone = phase.sin() + 0.12 * (2.0 * phase).sin() * (-t / 0.01).exp();
        force * fade(t, 0.0012) * (-t / 0.026).exp() * tone
    });
    track.noise(time, force * 0.2, 0.0025, 1500.0, 7000.0);
}

/// Click: a keyboard key. The case gives the low "thock", the cap and switch the ticks above it.
fn key(track: &mut Track, Hit(time, pitch, force): Hit) {
    let size = higher(1.0, pitch * 0.6);
    let modes = [
        Mode(168.0 * size, 0.4, 0.018),
        Mode(391.0 * size, 0.5, 0.012),
        Mode(742.0 * size, 0.55, 0.010),
        Mode(1580.0 * size, 0.4, 0.007),
        Mode(2870.0 * size, 0.3, 0.005),
        Mode(4630.0 * size, 0.14, 0.003),
    ];
    track.ring(time, force, 0.0006, 0.1, 0.3, &modes);
    track.noise(time, force * 0.45, 0.003, 1200.0, 8000.0);
}

/// Shutter: one click of the recorded camera, played slower for a larger part and faster for a smaller one.
fn shutter(track: &mut Track, Hit(time, pitch, force): Hit) {
    let click = &load(SHUTTER_OPEN)[(0.0217 * f64::from(RATE)) as usize..];
    track.recording(click, time, higher(1.0, pitch * 0.6), force);
    camera_body(track, Hit(time, pitch, force * 0.3));
}

fn camera_body(track: &mut Track, Hit(time, pitch, force): Hit) {
    let size = higher(1.0, pitch * 0.5);
    let modes = [
        Mode(137.0 * size, 0.12, 0.018),
        Mode(286.0 * size, 0.2, 0.012),
        Mode(655.0 * size, 0.6, 0.010),
        Mode(1180.0 * size, 0.45, 0.007),
    ];
    track.ring(time, force, 0.0008, 0.08, 0.4, &modes);
}

/// Arcade: a console's pulse wave with its stepped volume, built from harmonics so it never squeals.
fn chip(track: &mut Track, Hit(time, pitch, force): Hit) {
    let f = higher(659.26, pitch);
    let harmonics = ((10_000.0 / f) as i32).min(16);
    track.sides.take_over(time, 0.28, |t, _| {
        let step = (t * 60.0).floor() / 60.0;
        let volume = (15.0 * (-step / 0.055).exp()).round_ties_even() / 15.0;
        let duty = if step < 0.03 { 0.5 } else { 0.25 };
        let mut wave = 0.0;
        for n in (1..=harmonics).map(f64::from) {
            wave += (PI * n * duty).sin() / n.powf(1.2) * (2.0 * PI * n * f * t).cos();
        }
        force * fade(t, 0.001) * volume * wave
    });
}
