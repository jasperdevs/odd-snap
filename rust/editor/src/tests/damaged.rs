//! Opens drawings whose numbers are anything at all, like those of a damaged file or another program. It may say that it
//! cannot read one, but it must not stop or take for ever.

use super::*;
use crate::anything::Dice;
use oddsnap_core::geometry::Point;
use oddsnap_core::look::Color;
use oddsnap_drawing::{Backdrop, Drawing, Picture, Text, TextBox};
use serde_json::{json, Value};
use std::io::Cursor;
use std::time::Instant;

const NUMBERS: [f64; 16] = [0.0, -1.0, 1.0, 3.0, 40.0, -500.0, 5000.0, 32768.0, -70000.0, 1e6, 1e9, 2147483647.0, -2147483648.0, 1e-30, 1e30, -1e30];

fn one_of_each() -> Vec<Kind> {
    let (rect, color) = (Rect::new(20, 30, 80, 50), Color::rgb(250, 90, 30));
    let (from, to) = (Point { x: 15, y: 20 }, Point { x: 120, y: 90 });
    let points = vec![from, Point { x: 60, y: 80 }, to, Point { x: 30, y: 100 }];
    let text = Text {
        at: from, text: "two lines\nof it".into(), size: 18.0, color, bold: true, italic: false, outline: true, shadow: true, background: true, family: "Segoe UI".into(),
        outline_width: 2.0, text_box: TextBox::Fill,
    };
    let own = Arc::new(Picture { image: picture(9, 7), per_meter: None });
    vec![
        Kind::Pen { points: points.clone(), color, exact: false },
        Kind::Pen { points: points.clone(), color, exact: true },
        Kind::Blur(rect),
        Kind::Blackout(rect),
        Kind::Spotlight(rect),
        Kind::Image { rect, picture: own, opacity: 0.8 },
        Kind::Arrow { from, to, color },
        Kind::CurvedArrow { points, color },
        Kind::Highlight { rect, color },
        Kind::Step { at: to, number: 3, color },
        Kind::Eraser { rect, color },
        Kind::Text(text),
        Kind::Magnifier { at: from, source: Rect::new(60, 60, 12, 12) },
        Kind::Emoji { at: to, emoji: "😀".into(), size: 24.0 },
        Kind::Line { from, to, color },
        Kind::Ruler { from, to },
        Kind::Rectangle { rect, color, filled: true },
        Kind::Circle { rect, color, filled: false },
    ]
}

/// Changes a few numbers somewhere in it.
fn damage(value: &mut Value, dice: &mut Dice, share: usize) {
    match value {
        Value::Array(all) => all.iter_mut().for_each(|one| damage(one, dice, share)),
        Value::Object(all) => all.iter_mut().for_each(|(_, one)| damage(one, dice, share)),
        Value::Number(number) if dice.one_in(share) => {
            let next = NUMBERS[dice.below(NUMBERS.len())];
            *value = if number.is_i64() || dice.one_in(3) { json!(next as i32) } else { json!(next) };
        }
        _ => {}
    }
}

#[test]
fn a_damaged_drawing_never_stops_the_editor() {
    let from = std::env::var("ODDSNAP_SEED").ok().and_then(|seed| seed.parse().ok()).unwrap_or(1_u64);
    let tries = std::env::var("ODDSNAP_TRIES").ok().and_then(|tries| tries.parse().ok()).unwrap_or(6_u64);
    // Without optimizing everything takes ten times as long, and more on a busy computer.
    let longest = if cfg!(debug_assertions) { 120.0 } else { 4.0 };
    let mut wrong = Vec::new();
    for (seed, only) in (from..from + tries).flat_map(|seed| (0..one_of_each().len()).map(move |only| (seed, only))) {
        let mut dice = Dice::new(seed * 100 + only as u64);
        let drawing = Drawing { hand_drawn: dice.one_in(2), rotation: 20.0, seed: 5, ..one_of_each().swap_remove(only).into() };
        let mut document = Document::new(picture(200, 150), vec![Arc::new(drawing)]);
        if dice.one_in(4) {
            document.backdrop = Some(Backdrop { picture: Arc::new(Picture { image: picture(160, 110), per_meter: None }), look: json!({ "Padding": 20 }), placement: Rect::new(20, 20, 160, 110), whole: (200, 150) });
        }
        let share = 2 + dice.below(12);
        let damaged = document.with_index(&mut |index| damage(index, &mut dice, share));
        let Ok(document) = Document::read(Cursor::new(damaged)) else { continue };
        let what = format!("seed {seed}, {} {:?} shown {:?} place {:?}", only, document.drawings, document.shown, document.backdrop.as_ref().map(|b| b.placement));
        // The last one tells what took all the memory, if it did.
        println!("{what}");
        let began = Instant::now();
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut on = Rig::open(document, (700, 500));
            on.drag((300, 250), (340, 280)).key(u32::from(b'A'), CTRL).key(keys::RIGHT, NONE).key(keys::R, CTRL).key(keys::DELETE, NONE).key(keys::Z, CTRL);
            on.editor.save(false).ask.is_some()
        }));
        if done.is_err() || began.elapsed().as_secs_f32() > longest {
            wrong.push(format!("{} s: {}", began.elapsed().as_secs(), what.chars().take(420).collect::<String>()));
        }
    }
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
}
