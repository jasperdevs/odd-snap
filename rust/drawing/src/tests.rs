use crate::document::{bake, Backdrop, Document, Picture};
use crate::drawing::{close_gap, Drawing, Kind, Text, TextBox};
use crate::drawings::{Drawings, Modifiers, Pressed, Sight, Style, Tool, WEIGHTS};
use crate::paint::describe_ruler;
use crate::painter::Painter;
use crate::random::Random;
use crate::surface::Surface;
use crate::view::View;
use oddsnap_core::geometry::{Point, Rect};
use oddsnap_core::image::Image;
use oddsnap_core::look::{Color, Look};
use oddsnap_core::text::Boxes;
use serde_json::{json, Value};
use std::io::Cursor;
use std::sync::Arc;

const RED: Color = Color::rgb(255, 0, 0);
const YELLOW: Color = Color::rgb(255, 220, 0);
const NONE: Modifiers = Modifiers { shift: false, ctrl: false, alt: false };
const SHIFT: Modifiers = Modifiers { shift: true, ..NONE };

fn p(x: i32, y: i32) -> Point {
    Point { x, y }
}

fn view() -> View {
    View::new(Look::new(true, Color::rgb(76, 194, 255), 1.0))
}

fn noise(width: i32, height: i32) -> Image {
    let mut random = Random::new(3);
    Image { pixels: (0..width * height).map(|_| 0xFF00_0000 | random.next() as u32 & 0xFF_FFFF).collect(), width, height }
}

fn open(width: i32, height: i32) -> Drawings {
    Drawings::new(Arc::new(noise(width, height)), 1)
}

fn drag(on: &mut Drawings, tool: Tool, from: Point, to: Point, held: Modifiers) {
    on.set_tool(tool);
    on.press(from, held, 1, &view(), &mut Boxes);
    on.drag(to, held, &view(), &mut Boxes);
    on.release(to, held, &view(), &mut Boxes);
}

fn kinds(on: &Drawings) -> Vec<Kind> {
    on.list().iter().map(|drawing| drawing.kind.clone()).collect()
}

fn text(at: Point, words: &str) -> Text {
    Text { at, text: words.into(), ..Style::default().text }
}

fn picture(image: Image) -> Arc<Picture> {
    Arc::new(Picture { image, per_meter: None })
}

fn one_of_each(on_top: Arc<Picture>) -> Vec<Drawing> {
    let rect = Rect::new(1, 2, 30, 40);
    let light = Text { outline_width: 3.3, text_box: TextBox::Light, background: true, ..text(p(5, 5), "Hi \"there\"") };
    let kinds = vec![
        Kind::CurvedArrow { points: vec![p(1, 1), p(5, 9), p(20, 4)], color: Color::argb(90, 0, 0, 255) },
        Kind::Line { from: p(3, 3), to: p(9, 9), color: RED },
        Kind::Ruler { from: p(3, 3), to: p(9, 9) },
        Kind::Pen { points: vec![p(1, 1), p(-2, 2)], color: RED, exact: true },
        Kind::Spotlight(rect),
        Kind::Highlight { rect, color: YELLOW },
        Kind::Rectangle { rect, color: RED, filled: true },
        Kind::Circle { rect, color: RED, filled: false },
        Kind::Eraser { rect, color: RED },
        Kind::Step { at: p(5, 5), number: 3, color: RED },
        Kind::Emoji { at: p(5, 5), emoji: "\u{1F345}".into(), size: 32.5 },
        Kind::Magnifier { at: p(5, 5), source: Rect::new(1, 1, 41, 41) },
        Kind::Text(light),
        Kind::Image { rect, picture: on_top, opacity: 0.3 },
    ];
    let mut all: Vec<Drawing> = kinds.into_iter().map(Drawing::from).collect();
    all.push(Drawing { weight: 0.25, hand_drawn: true, seed: 7, rotation: -12.7, ..Kind::Arrow { from: p(1, 2), to: p(30, 40), color: RED }.into() });
    all.push(Drawing { scale: 1.1, ..Kind::Blur(rect).into() });
    all
}

// Files

#[test]
fn every_drawing_survives_saving() {
    let mut document = Document::new(noise(60, 50), one_of_each(picture(noise(8, 8))).into_iter().map(Arc::new).collect());
    // See-through pixels keep the color below them.
    document.picture.image.pixels[5] = 0x0012_3456;
    document.picture.per_meter = Some((5669, 4724));
    document.shown = Rect::new(10, 20, 60, 50);
    document.next_step = 4;
    document.backdrop = Some(Backdrop { picture: picture(noise(20, 10)), look: json!({ "Background": "ocean" }), placement: Rect::new(1, 2, 20, 10), whole: (60, 50) });
    document.original = Some((vec![1, 2, 3], ".jpg".into()));
    document.saved_as = Some("C:\\a.png".into());
    let mut file = Cursor::new(Vec::new());
    document.write(&mut file).unwrap();
    assert_eq!(Document::read_saved_as(&mut file).unwrap().as_deref(), Some("C:\\a.png"));
    assert_eq!(Document::read(&mut file).unwrap(), document);
}

/// A file with this in it, as the C# app would write it.
fn stored(drawings: Value) -> Cursor<Vec<u8>> {
    use std::io::Write;
    let mut file = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let how = zip::write::SimpleFileOptions::default();
    file.start_file("picture.png", how.compression_method(zip::CompressionMethod::Stored)).unwrap();
    file.write_all(&picture(noise(9, 9)).png().unwrap()).unwrap();
    file.start_file("drawing.json", how).unwrap();
    let all = json!({ "Drawings": drawings, "Shown": [0, 0, 9, 9], "NextStepNumber": 0, "Look": null, "Placement": [0, 0, 0, 0], "OriginalExtension": null, "SavedAs": null, "Later": [1] });
    file.write_all(all.to_string().as_bytes()).unwrap();
    file.finish().unwrap()
}

#[test]
fn reads_what_the_csharp_app_wrote_and_keeps_what_it_does_not_know() {
    let mut document = Document::read(stored(json!([
        { "$type": "rectshape", "Rect": [1, 2, 3, 4], "Color": -65536, "Filled": true, "Weight": 0.5, "Scale": 1, "HandDrawn": false, "Seed": -5, "Rotation": 1.5, "Glow": 3 },
        { "$type": "hologram", "Depth": [1, 2] },
        { "$type": "text", "Pos": [1, 2], "Text": "a", "FontSize": 24, "Color": -1, "BackgroundStyle": 9 },
    ])))
    .unwrap();
    assert_eq!(document.next_step, 1);
    let first = &document.drawings[0];
    assert_eq!(first.kind, Kind::Rectangle { rect: Rect::new(1, 2, 3, 4), color: RED, filled: true });
    assert_eq!((first.weight, first.seed, first.rotation), (0.5, -5, 1.5));
    assert_eq!(document.drawings[1].kind, Kind::Unknown("hologram".into()));
    let Kind::Text(text) = &document.drawings[2].kind else { panic!() };
    assert_eq!((text.outline_width, text.text_box), (2.0, TextBox::Other(9)));

    // Also after it was opened.
    let open = Drawings::open(&document, None, 1, &view(), &mut Boxes);
    document.drawings = open.document(None, &view(), &mut Boxes).drawings;
    let mut file = Cursor::new(Vec::new());
    document.write(&mut file).unwrap();
    let mut json = String::new();
    std::io::Read::read_to_string(&mut zip::ZipArchive::new(&mut file).unwrap().by_name("drawing.json").unwrap(), &mut json).unwrap();
    // .NET needs the kind in front.
    assert!(json.contains(r#"{"$type":"rectshape""#), "{json}");
    let json: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(json["Drawings"][0]["Glow"], 3);
    assert_eq!(json["Drawings"][1], json!({ "$type": "hologram", "Depth": [1, 2] }));
    assert_eq!((&json["Drawings"][2]["BackgroundStyle"], &json["Later"]), (&json!(9), &json!([1])));
}

#[test]
fn a_broken_file_is_an_error() {
    assert!(Document::read(Cursor::new(b"no".to_vec())).is_err());
    for drawing in [
        json!({ "$type": "arrow", "From": [1] }),
        json!({ "$type": "arrow", "From": [1, 2], "Color": "red" }),
        json!({ "$type": "image", "Rect": [1, 2, 3, 4], "Picture": 0 }),
        json!({ "Rect": [1, 2, 3, 4] }),
        json!(3),
    ] {
        assert!(Document::read(stored(json!([drawing]))).is_err(), "{drawing}");
    }
}

#[test]
fn blacked_out_pixels_are_not_kept() {
    let secret = Image { pixels: vec![0xFFFF_00FF; 8000], width: 100, height: 80 };
    let step = |number| Arc::new(Drawing::from(Kind::Step { at: p(15, 15), number, color: RED }));
    let list = [step(1), Arc::new(Kind::Blackout(Rect::new(5, 5, 20, 20)).into()), step(2)];
    // Shown at half size, like large pictures are.
    let (picture, others) = bake(&secret, Rect::new(0, 0, 50, 40), None, &list, |_, _| None);
    for y in 0..80 {
        for x in 0..100 {
            let black = (10..50).contains(&x) && (10..50).contains(&y);
            assert_eq!(picture.pixels[(y * 100 + x) as usize], if black { 0xFF00_0000 } else { 0xFFFF_00FF }, "{x} {y}");
        }
    }
    // What was behind it is gone too, what is in front of it stays.
    assert_eq!(others, [step(2)]);
}

#[test]
fn a_document_of_a_part_looks_like_that_part() {
    let mut on = open(300, 200);
    on.add(Kind::Arrow { from: p(60, 60), to: p(200, 150), color: RED });
    on.add(Kind::Blackout(Rect::new(90, 90, 30, 30)));
    on.add(Kind::Rectangle { rect: Rect::new(100, 70, 90, 60), color: YELLOW, filled: false });
    on.add(Kind::Blur(Rect::new(80, 100, 70, 50)));
    on.add(Kind::Magnifier { at: p(130, 60), source: Rect::new(70, 80, 41, 41) });
    on.add(Kind::Arrow { from: p(2, 2), to: p(20, 12), color: RED });
    let part = Rect::new(50, 50, 220, 140);
    let expected = on.rendered(part, &view(), &mut Boxes).unwrap();
    let document = on.document_of(part, &view(), &mut Boxes).unwrap();
    assert_eq!(document.drawings.len(), 4);
    let again = Drawings::open(&document, None, 1, &view(), &mut Boxes).rendered(Rect::new(0, 0, 220, 140), &view(), &mut Boxes).unwrap();
    // Soft edges are rounded differently from another corner.
    let differs = |a: u32, b: u32| (0..32).step_by(8).any(|shift| (a >> shift & 255).abs_diff(b >> shift & 255) > 2);
    // The arrow is under the black, and does not come back there.
    let different = expected.pixels.iter().zip(&again.pixels).position(|(a, b)| differs(*a, *b));
    assert_eq!(different.map(|i| (i % 220 + 50, i / 220 + 50)), None);
    assert!(on.document_of(Rect::new(250, 10, 40, 30), &view(), &mut Boxes).is_none());
}

// Pictures that change

#[test]
fn covers_never_shrink_when_the_picture_changes() {
    for step in 0..13 {
        let scale = 0.3 + step as f32 * 0.17;
        let map = |p: (f32, f32)| (p.0 * scale - 2.4, p.1 * scale + 1.3);
        let moved = Drawing::from(Kind::Blackout(Rect::new(13, 7, 31, 11))).taken_along(&map, scale, Rect::EMPTY).unwrap().rect().unwrap();
        assert!(moved.x as f32 <= 13.0 * scale - 2.4 + 0.01 && moved.right() as f32 >= 44.0 * scale - 2.4 - 0.01, "{scale}");
        assert!(moved.y as f32 <= 7.0 * scale + 1.3 + 0.01 && moved.bottom() as f32 >= 18.0 * scale + 1.3 - 0.01, "{scale}");
    }
}

#[test]
fn cutting_out_moves_what_comes_after_it() {
    let band = Rect::new(0, 100, 500, 50);
    assert_eq!([80.0, 120.0, 200.0].map(|y| close_gap((10.0, y), band, true)), [(10.0, 80.0), (10.0, 100.0), (10.0, 150.0)]);
    assert!(Drawing::from(Kind::Blur(Rect::new(10, 110, 30, 20))).taken_along(&|p| close_gap(p, band, true), 1.0, Rect::EMPTY).is_none());

    for shrinks in [false, true] {
        let mut on = open(200, 300);
        let before = on.picture().clone();
        on.add(Kind::Line { from: p(20, 200), to: p(90, 240), color: RED });
        on.add(Kind::Rectangle { rect: Rect::new(20, 110, 30, 20), color: RED, filled: false });
        on.set_tool(Tool::CutOut);
        let view = View { cuts_shrink: shrinks, ..view() };
        on.press(p(100, 100), NONE, 1, &view, &mut Boxes);
        on.release(p(105, 150), NONE, &view, &mut Boxes);
        assert_eq!(kinds(&on), [Kind::Line { from: p(20, 150), to: p(90, 190), color: RED }]);
        assert_eq!(on.picture().height, if shrinks { 250 } else { 300 });
        assert_eq!(on.picture().pixels[99 * 200..101 * 200], [&before.pixels[99 * 200..100 * 200], &before.pixels[150 * 200..151 * 200]].concat());
        if !shrinks {
            assert!(on.picture().pixels[250 * 200..].iter().all(|pixel| *pixel == 0xFF00_0000));
        }
        on.undo();
        assert!(Arc::ptr_eq(on.picture(), &before) && on.list().len() == 2);
    }
}

#[test]
fn a_mirrored_picture_turns_drawings_the_other_way() {
    let mut on = open(100, 100);
    on.add(Kind::Rectangle { rect: Rect::new(10, 20, 30, 10), color: RED, filled: false });
    let turned = Drawing { rotation: 20.0, ..Drawing::clone(&on.list()[0]) };
    on.replace_selected(turned, None);
    on.change_picture(on.picture().clone(), Rect::new(0, 0, 100, 100), &|p| (100.0 - p.0, p.1), 1.0, None, None, &view(), &mut Boxes);
    assert_eq!((on.list()[0].rotation, on.list()[0].rect()), (-20.0, Some(Rect::new(60, 20, 30, 10))));
}

#[test]
fn a_large_picture_gets_large_drawings() {
    let mut on = open(100, 80);
    on.add(Kind::Rectangle { rect: Rect::new(20, 20, 50, 30), color: RED, filled: true });
    let large = Arc::new(Image { pixels: vec![0xFFFF_FFFF; 300 * 240], width: 300, height: 240 });
    let view = View { picture_scale: 3.0, ..view() };
    let image = on.rendered_on(large, p(0, 0), &view, &mut Boxes);
    assert_eq!((image.pixels[100 * 300 + 100], image.pixels[20 * 300 + 20]), (0xFFFF_0000, 0xFFFF_FFFF));
}

#[test]
fn a_spotlight_leaves_the_background_as_it_is() {
    let white = |width: i32, height: i32| Image { pixels: vec![0xFFFF_FFFF; (width * height) as usize], width, height };
    let mut document = Document::new(white(140, 120), vec![Arc::new(Drawing::from(Kind::Spotlight(Rect::new(40, 40, 30, 30))))]);
    document.backdrop = Some(Backdrop { picture: picture(white(100, 80)), look: json!({}), placement: Rect::new(20, 20, 100, 80), whole: (140, 120) });
    for scale in [1, 2] {
        let on = Drawings::open(&document, None, 1, &view(), &mut Boxes);
        let view = View { picture_scale: scale as f32, ..view() };
        let image = on.rendered_on(Arc::new(white(140 * scale, 120 * scale)), p(0, 0), &view, &mut Boxes);
        let at = |x: i32, y: i32| image.pixels[(y * scale * image.width + x * scale) as usize];
        assert_eq!((at(5, 5), at(55, 55), at(130, 110)), (0xFFFF_FFFF, 0xFFFF_FFFF, 0xFFFF_FFFF));
        assert_ne!(at(100, 90), 0xFFFF_FFFF);
    }
}

// The mouse

#[test]
fn tools_make_their_drawing() {
    let color = RED;
    let (from, to) = (p(20, 30), p(90, 70));
    let rect = Rect::new(20, 30, 70, 40);
    for (tool, kind) in [
        (Tool::Arrow, Kind::Arrow { from, to, color }),
        (Tool::Line, Kind::Line { from, to, color }),
        (Tool::Ruler, Kind::Ruler { from, to }),
        (Tool::Rectangle, Kind::Rectangle { rect, color, filled: false }),
        (Tool::Circle, Kind::Circle { rect, color, filled: false }),
        (Tool::Highlight, Kind::Highlight { rect, color: YELLOW }),
        (Tool::Blur, Kind::Blur(rect)),
        (Tool::Blackout, Kind::Blackout(rect)),
        (Tool::Spotlight, Kind::Spotlight(rect)),
        (Tool::Draw, Kind::Pen { points: vec![from, to], color, exact: false }),
        (Tool::CurvedArrow, Kind::CurvedArrow { points: vec![from, to], color }),
    ] {
        let mut on = open(300, 200);
        drag(&mut on, tool, from, to, NONE);
        assert_eq!(kinds(&on), [kind], "{tool:?}");
        // It is at hand, but was not picked: another color is for the next one.
        assert_eq!((on.selected().is_some(), on.picked().is_some()), (tool != Tool::Draw, false), "{tool:?}");
        // A click makes nothing.
        let mut on = open(300, 200);
        drag(&mut on, tool, from, from, NONE);
        assert!(tool == Tool::Draw || on.list().is_empty(), "{tool:?}");
        assert!(tool == Tool::Draw || !on.can_undo(), "{tool:?}");
    }

    let mut on = open(300, 200);
    let pixel = on.picture().pixels[30 * 300 + 20];
    drag(&mut on, Tool::Eraser, from, to, NONE);
    assert_eq!(kinds(&on), [Kind::Eraser { rect, color: Color::rgb((pixel >> 16) as u8, (pixel >> 8) as u8, pixel as u8) }]);
    let mut on = open(600, 400);
    drag(&mut on, Tool::Magnifier, p(100, 380), p(100, 380), NONE);
    // To the right and above, where there is room.
    assert_eq!(kinds(&on), [Kind::Magnifier { at: p(120, 380 - 20 - 123), source: Rect::new(80, 360, 41, 41) }]);
}

#[test]
fn shift_makes_things_straight() {
    let color = RED;
    let from = p(100, 100);
    for (tool, to, kind) in [
        (Tool::Line, p(150, 105), Kind::Line { from, to: p(150, 100), color }),
        (Tool::Arrow, p(140, 150), Kind::Arrow { from, to: p(145, 145), color }),
        (Tool::Ruler, p(110, 150), Kind::Ruler { from, to: p(100, 150) }),
        (Tool::Draw, p(150, 110), Kind::Pen { points: vec![from, p(150, 100)], color, exact: false }),
        (Tool::Rectangle, p(60, 120), Kind::Rectangle { rect: Rect::new(60, 100, 40, 40), color, filled: false }),
    ] {
        let mut on = open(300, 200);
        drag(&mut on, tool, from, to, SHIFT);
        assert_eq!(kinds(&on), [kind], "{tool:?}");
    }
}

#[test]
fn a_drawing_can_be_moved_resized_and_turned() {
    let mut on = open(600, 400);
    drag(&mut on, Tool::Rectangle, p(100, 100), p(200, 150), NONE);
    let rect = |on: &Drawings| on.list()[0].rect().unwrap();
    // By its edge, with the tool that made it. A click is not a move.
    drag(&mut on, Tool::Rectangle, p(100, 120), p(102, 121), NONE);
    assert_eq!((rect(&on), on.list().len()), (Rect::new(100, 100, 100, 50), 1));
    drag(&mut on, Tool::Rectangle, p(100, 120), p(110, 125), NONE);
    assert_eq!((rect(&on), on.list().len()), (Rect::new(110, 105, 100, 50), 1));
    // The handles are 4 pixels outside.
    drag(&mut on, Tool::Select, p(213, 158), p(233, 168), NONE);
    assert_eq!(rect(&on), Rect::new(110, 105, 120, 60));
    drag(&mut on, Tool::Select, p(233, 168), p(233, 228), SHIFT);
    assert_eq!(rect(&on), Rect::new(110, 105, 240, 120));
    drag(&mut on, Tool::Select, p(230, 77), p(400, 165), NONE);
    assert_eq!((on.list()[0].rotation, on.list().len()), (90.0, 1));
    for _ in 0..4 {
        assert!(on.undo());
    }
    assert_eq!((rect(&on), on.list()[0].rotation), (Rect::new(100, 100, 100, 50), 0.0));
    assert!(on.undo() && on.list().is_empty() && !on.undo());
    for _ in 0..5 {
        assert!(on.redo());
    }
    assert!(on.list()[0].rotation == 90.0 && !on.redo());
}

#[test]
fn a_moved_drawing_snaps_to_the_middle() {
    let mut on = open(600, 400);
    drag(&mut on, Tool::Select, p(0, 0), p(0, 0), NONE);
    on.add(Kind::Blur(Rect::new(10, 10, 100, 60)));
    on.press(p(50, 40), NONE, 1, &view(), &mut Boxes);
    on.drag(p(295, 90), NONE, &view(), &mut Boxes);
    on.release(p(295, 90), NONE, &view(), &mut Boxes);
    assert_eq!(on.list()[0].rect(), Some(Rect::new(250, 60, 100, 60)));
}

#[test]
fn other_tools_pick_only_what_is_right_under_the_mouse() {
    let mut on = open(600, 400);
    on.add(Kind::Rectangle { rect: Rect::new(100, 100, 200, 150), color: RED, filled: false });
    on.add(Kind::Rectangle { rect: Rect::new(150, 150, 50, 50), color: RED, filled: false });
    on.add(Kind::Step { at: p(400, 100), number: 1, color: RED });
    on.set_tool(Tool::Arrow);
    let mut pick = |tool, x, y, held| {
        on.set_tool(tool);
        on.would_pick(p(x, y), held, &view(), &mut Boxes)
    };
    let (ctrl, alt) = (Modifiers { ctrl: true, ..NONE }, Modifiers { alt: true, ..NONE });
    assert_eq!(pick(Tool::Arrow, 103, 200, NONE), Some(0));
    assert_eq!(pick(Tool::Arrow, 103, 200, alt), None);
    // Inside, only the Select tool does, and it takes the smallest.
    assert_eq!(pick(Tool::Arrow, 170, 170, NONE), None);
    assert_eq!(pick(Tool::Arrow, 170, 170, ctrl), Some(1));
    assert_eq!(pick(Tool::Select, 170, 170, NONE), Some(1));
    assert_eq!(pick(Tool::Select, 250, 220, NONE), Some(0));
    // Stamps are put on edges, but not on each other.
    assert_eq!(pick(Tool::Step, 103, 200, NONE), None);
    assert_eq!(pick(Tool::Emoji, 400, 100, NONE), Some(2));
    assert_eq!(pick(Tool::Draw, 400, 100, NONE), None);
    assert_eq!(pick(Tool::Capture, 400, 100, NONE), None);
}

#[test]
fn a_curve_follows_the_end_that_is_dragged() {
    let curve = Drawing::from(Kind::CurvedArrow { points: vec![p(0, 0), p(50, 40), p(100, 0)], color: RED });
    assert_eq!(curve.with_end(1, p(0, 200), false).kind, Kind::CurvedArrow { points: vec![p(0, 0), p(-80, 100), p(0, 200)], color: RED });
}

#[test]
fn picking_shows_and_changes_the_style() {
    let mut on = open(300, 200);
    on.add(Kind::Circle { rect: Rect::new(20, 20, 60, 60), color: YELLOW, filled: true });
    on.set_color(RED, 0);
    assert_eq!(on.list()[0].color(), Some(YELLOW));
    on.pick(0);
    assert!(on.color() == YELLOW && on.style().filled);
    let undos = |on: &mut Drawings| {
        let mut count = 0;
        while on.undo() {
            count += 1;
        }
        count
    };
    // Dragging through colors is one step, until there is a pause.
    for (at, green) in [(0, 1), (900, 2), (1800, 3), (2900, 4)] {
        on.set_color(Color::rgb(0, green, 0), at);
    }
    on.set_weight(2.0);
    on.set_hand_drawn(true);
    on.set_filled(false);
    let drawing = &on.list()[0];
    assert_eq!((drawing.weight, drawing.hand_drawn, drawing.color()), (2.0, true, Some(Color::rgb(0, 4, 0))));
    assert_eq!(undos(&mut on), 1 + 2 + 3);
    on.add(Kind::Highlight { rect: Rect::new(20, 20, 60, 60), color: YELLOW });
    on.pick(0);
    assert_ne!(on.color(), YELLOW);
    for now in 0..5 {
        on.nudge(1, 0, now);
    }
    assert_eq!((on.list()[0].rect().unwrap().x, undos(&mut on)), (25, 2));
}

#[test]
fn deleting_a_step_closes_the_gap() {
    let mut on = open(600, 200);
    on.set_tool(Tool::Step);
    for i in 0..4 {
        assert_eq!(on.press(p(50 + i * 100, 50), NONE, 1, &view(), &mut Boxes), Pressed::Done);
    }
    let numbers = |on: &Drawings| on.list().iter().map(|d| if let Kind::Step { number, .. } = d.kind { number } else { 0 }).collect::<Vec<_>>();
    on.pick(1);
    on.duplicate_selected();
    on.delete_selected();
    assert_eq!((numbers(&on), on.next_step()), (vec![1, 2, 3, 4], 5));
    on.pick(1);
    on.delete_selected();
    assert_eq!((numbers(&on), on.next_step()), (vec![1, 2, 3], 4));
    on.pick(0);
    on.set_step_number(9);
    assert_eq!((numbers(&on), on.next_step()), (vec![9, 2, 3], 10));
    on.bring_to_front();
    assert_eq!(numbers(&on), [2, 3, 9]);
    on.send_to_back();
    assert_eq!(numbers(&on), [9, 2, 3]);
    on.undo();
    on.undo();
    on.undo();
    on.undo();
    assert_eq!((numbers(&on), on.next_step()), (vec![1, 2, 3, 4], 5));
}

#[test]
fn a_copy_is_beside_it_and_wobbles_differently() {
    let mut on = open(300, 200);
    on.add(Kind::Line { from: p(10, 10), to: p(90, 60), color: RED });
    on.duplicate_selected();
    assert_eq!(kinds(&on)[1], Kind::Line { from: p(26, 26), to: p(106, 76), color: RED });
    assert!(on.list()[0].seed != on.list()[1].seed && on.picked().is_some());
}

#[test]
fn typing_makes_and_changes_a_text() {
    let mut on = open(600, 400);
    on.set_tool(Tool::Text);
    assert_eq!(on.press(p(100, 100), NONE, 1, &view(), &mut Boxes), Pressed::Typing);
    on.release(p(100, 100), NONE, &view(), &mut Boxes);
    on.finish_text();
    assert!(on.list().is_empty() && !on.can_undo());

    on.press(p(100, 100), NONE, 1, &view(), &mut Boxes);
    on.release(p(100, 100), NONE, &view(), &mut Boxes);
    on.typing_mut().unwrap().text = "Hello".into();
    let area = on.typing_bounds(&view(), &mut Boxes).unwrap();
    assert_eq!(on.press(p(area.x + 30, area.y + 20), NONE, 1, &view(), &mut Boxes), Pressed::InText);
    // The frame around it moves it.
    assert_eq!(on.press(p(area.x + 40, area.y - 5), NONE, 1, &view(), &mut Boxes), Pressed::Started);
    on.drag(p(area.x + 60, area.y - 5), NONE, &view(), &mut Boxes);
    on.release(p(area.x + 60, area.y - 5), NONE, &view(), &mut Boxes);
    assert_eq!(on.press(p(500, 350), NONE, 1, &view(), &mut Boxes), Pressed::Done);
    assert_eq!(kinds(&on), [Kind::Text(text(p(120, 100), "Hello"))]);

    // Changing one is a single step, and it stays below what is above it.
    on.add(Kind::Blur(Rect::new(300, 300, 50, 50)));
    on.set_tool(Tool::Select);
    assert_eq!(on.press(p(area.x + 40, area.y + 20), NONE, 2, &view(), &mut Boxes), Pressed::Typing);
    on.typing_mut().unwrap().text = "Bye".into();
    on.set_color(YELLOW, 0);
    on.finish_text();
    assert_eq!(kinds(&on)[0], Kind::Text(Text { color: YELLOW, ..text(p(120, 100), "Bye") }));
    assert_eq!(on.list().len(), 2);
    on.undo();
    assert_eq!(kinds(&on)[0], Kind::Text(text(p(120, 100), "Hello")));
    on.edit_text(0);
    on.typing_mut().unwrap().text.clear();
    on.finish_text();
    assert_eq!(on.list().len(), 1);
}

#[test]
fn cancelling_changes_nothing() {
    let mut on = open(300, 200);
    on.add(Kind::Blur(Rect::new(20, 20, 60, 60)));
    let before = on.list().to_vec();
    on.set_tool(Tool::Select);
    on.press(p(50, 50), NONE, 1, &view(), &mut Boxes);
    on.drag(p(90, 90), NONE, &view(), &mut Boxes);
    on.cancel();
    on.release(p(90, 90), NONE, &view(), &mut Boxes);
    assert_eq!(on.list(), before);
}

#[test]
fn a_ruler_says_how_long_it_is() {
    assert_eq!(describe_ruler(p(0, 0), p(100, 0), 1.5), ("150 px".into(), String::new()));
    assert_eq!(describe_ruler(p(0, 0), p(30, -40), 1.0), ("50 px".into(), "30 \u{d7} 40   53.1\u{b0}".into()));
    assert_eq!(describe_ruler(p(30, -40), p(0, 0), 1.0).1, "30 \u{d7} 40   53.1\u{b0}");
}

// How it looks

#[test]
fn the_shadow_does_not_show_through_an_arrow() {
    // Everything on the middle line is the color of the arrow.
    let mut on = Drawings::new(Arc::new(Image { pixels: vec![0xFFFF_FFFF; 60_000], width: 300, height: 200 }), 1);
    for weight in WEIGHTS {
        on.set_weight(weight);
        on.add(Kind::Arrow { from: p(40, 100), to: p(240, 100), color: RED });
        let image = on.rendered(Rect::new(0, 0, 300, 200), &view(), &mut Boxes).unwrap();
        for x in 42..238 {
            assert_eq!(image.pixels[100 * 300 + x], 0xFFFF_0000, "{weight} {x}");
        }
        on.undo();
    }
}

#[test]
fn nothing_that_is_blacked_out_can_be_seen() {
    let mut image = noise(200, 150);
    let secret = Rect::new(50, 40, 60, 50);
    for y in secret.y..secret.bottom() {
        image.pixels[(y * 200 + secret.x) as usize..(y * 200 + secret.right()) as usize].fill(0xFFFF_00FF);
    }
    let mut on = Drawings::new(Arc::new(image), 1);
    on.add(Kind::Blackout(secret));
    on.add(Kind::Blur(Rect::new(40, 30, 90, 80)));
    on.add(Kind::Magnifier { at: p(60, 10), source: Rect::new(60, 50, 41, 41) });
    let image = on.rendered(Rect::new(0, 0, 200, 150), &view(), &mut Boxes).unwrap();
    assert!(!image.pixels.contains(&0xFFFF_00FF));
}

/// With the picture as large as it is shown, and twice as large.
#[test]
fn what_is_partly_blacked_out_does_not_come_back() {
    let secret = picture(Image { pixels: vec![0xFFFF_00FF; 60 * 40], width: 60, height: 40 });
    let white = |scale: i32| Image { pixels: vec![0xFFFF_FFFF; (200 * 150 * scale * scale) as usize], width: 200 * scale, height: 150 * scale };
    let black = Rect::new(70, 20, 40, 100);
    for (scale, turned) in [(1, 0.0), (1, 30.0), (2, 0.0), (2, 30.0)] {
        let view = View { picture_scale: scale as f32, ..view() };
        let image = Kind::Image { rect: Rect::new(40, 40, 60, 40), picture: secret.clone(), opacity: 1.0 };
        let list = [Drawing { rotation: turned, ..image.into() }, Kind::Rectangle { rect: Rect::new(120, 20, 30, 30), color: RED, filled: false }.into(), Kind::Blackout(black).into()];
        let (real, whole) = (white(scale), Rect::new(0, 0, 200, 150));
        let made = Document { shown: whole, ..Document::new(real.clone(), list.map(Arc::new).to_vec()) };
        let on = Drawings::open(&made, Some((Arc::new(white(1)), whole)), 1, &view, &mut Boxes);
        let document = on.document(Some(&real), &view, &mut Boxes);
        assert_eq!(document.drawings.len(), 2);
        // Only its shadow was under the black.
        assert!(matches!(document.drawings[1].kind, Kind::Rectangle { .. }));
        let Kind::Image { rect, picture, .. } = &document.drawings[0].kind else { panic!("{:?}", document.drawings[0]) };
        assert_eq!(picture.image.width, rect.w * scale);
        assert!(picture.image.pixels.contains(&0xFFFF_00FF), "the rest is still there");
        for (i, pixel) in picture.image.pixels.iter().enumerate() {
            let at = p(i as i32 % picture.image.width / scale + rect.x, i as i32 / picture.image.width / scale + rect.y);
            assert!(*pixel == 0 || !black.contains(at), "{scale} {turned} {at:?}");
        }
    }
}

#[test]
fn a_highlight_does_not_color_the_black_that_was_put_on_it() {
    let white = Image { pixels: vec![0xFFFF_FFFF; 200 * 150], width: 200, height: 150 };
    let mut on = Drawings::new(Arc::new(white), 1);
    on.add(Kind::Highlight { rect: Rect::new(20, 20, 100, 60), color: YELLOW });
    on.add(Kind::Blackout(Rect::new(60, 10, 40, 90)));
    let whole = Rect::new(0, 0, 200, 150);
    let expected = on.rendered(whole, &view(), &mut Boxes).unwrap();
    let document = on.document_of(whole, &view(), &mut Boxes).unwrap();
    let again = Drawings::open(&document, None, 1, &view(), &mut Boxes).rendered(whole, &view(), &mut Boxes).unwrap();
    assert_eq!(again.pixels[40 * 200 + 80], 0xFF00_0000);
    assert!(again.pixels.iter().zip(&expected.pixels).all(|(a, b)| a.to_le_bytes().iter().zip(b.to_le_bytes()).all(|(a, b)| a.abs_diff(b) < 4)));
}

// Only what changed is drawn again

struct Edits {
    random: Random,
    sticker: Arc<Picture>,
    size: (i32, i32),
}

impl Edits {
    fn new(seed: i32, size: (i32, i32)) -> Self {
        let pixels = (0..5400).map(|i| (if i % 90 < 60 { 255u32 } else { 120 }) << 24 | ((i as u32 * 7919) & 0xFF_FFFF)).collect();
        Self { random: Random::new(seed), sticker: picture(Image { pixels, width: 90, height: 60 }), size }
    }

    fn from(&mut self, low: i32, high: i32) -> i32 {
        low + self.random.next() % (high - low)
    }

    fn maybe(&mut self, one_in: i32) -> bool {
        self.from(0, one_in) == 0
    }

    fn anywhere(&mut self) -> Point {
        p(self.from(-60, self.size.0 + 60), self.from(-60, self.size.1 + 60))
    }

    fn near(&mut self, at: Point, reach: i32) -> Point {
        p(at.x + self.from(-reach, reach), at.y + self.from(-reach, reach))
    }

    fn area(&mut self, most: i32) -> Rect {
        let at = self.anywhere();
        Rect::new(at.x, at.y, self.from(3, most), self.from(3, most))
    }

    fn color(&mut self) -> Color {
        [RED, YELLOW, Color::rgb(255, 255, 255), Color::argb(120, 0, 136, 255)][self.from(0, 4) as usize]
    }

    fn points(&mut self) -> Vec<Point> {
        let mut points = vec![self.anywhere()];
        let quick = self.maybe(3);
        for _ in 0..self.from(2, if quick { 8 } else { 60 }) {
            let next = self.near(points[points.len() - 1], if quick { 260 } else { 25 });
            points.push(next);
        }
        points
    }

    fn make(&mut self) -> Kind {
        let (from, color) = (self.anywhere(), self.color());
        match self.from(0, 17) {
            0 => Kind::Arrow { from, to: self.near(from, 300), color },
            1 => Kind::CurvedArrow { points: self.points(), color },
            2 => Kind::Line { from, to: self.near(from, 400), color },
            3 => Kind::Ruler { from, to: self.near(from, 400) },
            4 => Kind::Pen { points: self.points(), color, exact: self.maybe(2) },
            5 => Kind::Blur(self.area(260)),
            6 => Kind::Blackout(self.area(120)),
            7 => Kind::Spotlight(self.area(500)),
            8 => Kind::Image { rect: self.area(260), picture: self.sticker.clone(), opacity: if self.maybe(2) { 1.0 } else { 0.5 } },
            9 => Kind::Highlight { rect: self.area(260), color },
            10 => Kind::Rectangle { rect: self.area(260), color, filled: self.maybe(3) },
            11 => Kind::Circle { rect: self.area(260), color, filled: self.maybe(3) },
            12 => Kind::Eraser { rect: self.area(260), color },
            13 => Kind::Step { at: from, number: self.from(1, 14), color },
            14 => Kind::Text(Text {
                size: self.from(9, 60) as f32,
                color,
                outline: self.maybe(2),
                shadow: self.maybe(2),
                background: self.maybe(3),
                outline_width: self.from(1, 9) as f32,
                text_box: [TextBox::Fill, TextBox::Dark, TextBox::Light][self.from(0, 3) as usize],
                ..text(from, if self.maybe(2) { "Look" } else { "Two lines\nof it" })
            }),
            15 => {
                let at = self.near(from, 200);
                Kind::Magnifier { at: from, source: Rect::new(at.x - 20, at.y - 20, 41, 41) }
            }
            _ => Kind::Emoji { at: from, emoji: "x".into(), size: self.from(12, 130) as f32 },
        }
    }

    fn changed(&mut self, drawing: &Drawing) -> Drawing {
        let bounds = Rect::new(0, 0, 100, 100);
        match self.from(0, 4) {
            0 if drawing.can_turn() => drawing.turned(bounds, self.from(-179, 180) as f32),
            1 => drawing.stretched(bounds, Rect::new(5, 5, self.from(40, 180), self.from(40, 180))),
            2 => drawing.with_color(self.color()),
            _ => drawing.moved(self.from(-40, 40), self.from(-40, 40)),
        }
    }

    /// One change, or one move of the mouse. Says what it was.
    fn step(&mut self, on: &mut Drawings, view: &mut View) -> String {
        let at = self.anywhere();
        let held = Modifiers { shift: self.maybe(6), ctrl: self.maybe(6), alt: false };
        if on.is_busy() {
            if self.maybe(4) {
                on.release(at, held, view, &mut Boxes);
                return "release".into();
            }
            if self.maybe(12) {
                on.cancel();
                return "cancel".into();
            }
            on.drag(at, held, view, &mut Boxes);
            return format!("drag {:?}", on.tool());
        }
        let what = self.from(0, 100);
        if what < 30 {
            let kind = self.make();
            let name = format!("add {kind:?}");
            on.style_mut().weight = WEIGHTS[self.from(0, 4) as usize];
            on.style_mut().hand_drawn = self.maybe(3);
            on.add(kind);
            return name;
        }
        if what < 40 {
            on.undo();
            return "undo".into();
        }
        if what < 46 {
            on.redo();
            return "redo".into();
        }
        if what == 46 {
            view.shadow = !view.shadow;
            return "shadow".into();
        }
        if what < 65 {
            use Tool::*;
            let tools = [Select, Select, Arrow, CurvedArrow, Line, Ruler, Rectangle, Circle, Draw, Highlight, Blur, Blackout, Spotlight, Eraser, Magnifier, Step, Emoji, Text];
            on.style_mut().emoji = Some("x".into());
            on.set_tool(tools[self.from(0, tools.len() as i32) as usize]);
            on.press(at, held, 1, view, &mut Boxes);
            if let Some(text) = on.typing_mut() {
                text.text = "Typed".into();
            }
            return format!("press {:?}", on.tool());
        }
        if what < 70 {
            on.drag(at, held, view, &mut Boxes);
            return "move".into();
        }
        if on.list().is_empty() {
            return "nothing".into();
        }
        on.set_tool(Tool::Select);
        let index = self.from(0, on.list().len() as i32) as usize;
        on.pick(index);
        if what < 84 {
            let changed = self.changed(&on.list()[index].clone());
            on.replace_selected(changed, Some(("nudge", 0)));
            return "change".into();
        }
        if what < 90 {
            on.delete_selected();
            return "delete".into();
        }
        if what < 94 {
            on.duplicate_selected();
            return "duplicate".into();
        }
        on.move_selected_to(self.from(0, on.list().len() as i32) as usize);
        "reorder".into()
    }
}

fn difference(a: &Image, b: &Image) -> Option<(Point, u32, u32)> {
    let i = a.pixels.iter().zip(&b.pixels).position(|(a, b)| a != b)?;
    Some((p(i as i32 % a.width, i as i32 / a.width), a.pixels[i], b.pixels[i]))
}

#[test]
fn any_changes_look_as_if_everything_was_drawn_again() {
    for seed in 1..=6 {
        let mut edits = Edits::new(seed, (560, 420));
        let (mut on, mut view, mut painter) = (open(560, 420), view(), Painter::default());
        for step in 0..60 {
            let what = edits.step(&mut on, &mut view);
            let before = painter.picture().clone();
            painter.paint(&on, &view, &mut Boxes);
            let changed = painter.changed().rows();
            let mut all = Painter::default();
            all.paint(&on, &view, &mut Boxes);
            let different = difference(all.picture(), painter.picture());
            assert_eq!(different, None, "seed {seed}, step {step}, {what}");
            // The window only shows what it is told about.
            if before.width > 0 {
                for (i, _) in before.pixels.iter().zip(&painter.picture().pixels).enumerate().filter(|(_, (a, b))| a != b) {
                    assert!(changed.meets(Rect::new(i as i32 % 560, i as i32 / 560, 1, 1)), "seed {seed}, step {step}, {what}");
                }
            }
        }
    }
}

#[test]
fn a_part_looks_like_that_part_of_everything() {
    let whole = Rect::new(0, 0, 560, 420);
    for seed in 20..26 {
        let mut edits = Edits::new(seed, (560, 420));
        let mut on = open(560, 420);
        for _ in 0..12 {
            let kind = edits.make();
            on.add(kind);
            if on.list()[on.list().len() - 1].can_turn() {
                on.pick(on.list().len() - 1);
                let turned = on.list()[on.list().len() - 1].turned(Rect::new(0, 0, 100, 100), 33.0);
                on.replace_selected(turned, None);
            }
        }
        let all = on.rendered(whole, &view(), &mut Boxes).unwrap();
        for part in [Rect::new(0, 0, 100, 420), Rect::new(133, 77, 200, 150), Rect::new(300, 200, 1, 1)] {
            let cut = crate::drawings::cut(&all, part);
            assert_eq!(difference(&cut, &on.rendered(part, &view(), &mut Boxes).unwrap()), None, "{seed} {part:?}");
        }
    }
}

#[test]
fn a_small_change_draws_little() {
    let mut on = open(1920, 1080);
    let mut painter = Painter::default();
    on.add(Kind::Arrow { from: p(1500, 800), to: p(1700, 900), color: RED });
    painter.paint(&on, &view(), &mut Boxes);
    let mut little = |on: &mut Drawings, change: &dyn Fn(&mut Drawings), most: i64| {
        change(on);
        let part = painter.paint(on, &view(), &mut Boxes);
        let size = i64::from(part.w) * i64::from(part.h);
        assert!((1..=most).contains(&size), "{part:?}");
        assert!(painter.paint(on, &view(), &mut Boxes).is_empty());
    };
    on.deselect();
    little(&mut on, &|on| on.add(Kind::Rectangle { rect: Rect::new(1400, 700, 150, 100), color: RED, filled: false }), 250_000);
    little(&mut on, &|on| on.nudge(1, 0, 0), 100_000);
    little(&mut on, &|on| assert!(on.undo()), 100_000);
    little(&mut on, &|on| assert!(on.redo()), 100_000);
    little(&mut on, &|on| on.pick(1), 100_000);
    little(&mut on, &|on| on.delete_selected(), 100_000);
}

#[test]
fn a_long_stroke_stays_as_fast_as_a_short_one() {
    let mut on = open(1600, 900);
    let mut painter = Painter::default();
    on.set_tool(Tool::Draw);
    on.press(p(50, 450), NONE, 1, &view(), &mut Boxes);
    let mut sizes = Vec::new();
    for i in 0..1500 {
        let angle = f64::from(i) * 0.05;
        on.drag(p(50 + i, 450 + (angle.sin() * 300.0) as i32), NONE, &view(), &mut Boxes);
        let part = painter.paint(&on, &view(), &mut Boxes);
        sizes.push(i64::from(part.w) * i64::from(part.h));
        if i % 100 == 99 {
            let mut all = Painter::default();
            all.paint(&on, &view(), &mut Boxes);
            assert_eq!(difference(all.picture(), painter.picture()), None, "{i}");
        }
    }
    let average = |sizes: &[i64]| sizes.iter().sum::<i64>() / sizes.len() as i64;
    let (early, late) = (average(&sizes[100..400]), average(&sizes[1200..]));
    assert!(late < early * 2 && late < 60_000, "{early} {late}");
}

#[test]
fn the_real_picture_shows_the_same_changes() {
    for seed in 41..=46 {
        let mut edits = Edits::new(seed, (280, 210));
        let mut on = Drawings::new(Arc::new(noise(280, 210)), 1);
        let real = Arc::new(noise(560, 420));
        let (mut view, mut painter) = (View { picture_scale: 2.0, ..view() }, Painter::default());
        for step in 0..50 {
            let what = edits.step(&mut on, &mut view);
            let before = painter.picture().clone();
            painter.paint_real(&on, &real, &view, &mut Boxes);
            let changed = painter.changed().rows();
            let mut all = Painter::default();
            all.paint_real(&on, &real, &view, &mut Boxes);
            assert_eq!(difference(all.picture(), painter.picture()), None, "seed {seed}, step {step}, {what}");
            for (i, _) in before.pixels.iter().zip(&painter.picture().pixels).enumerate().filter(|(_, (a, b))| a != b) {
                assert!(changed.meets(Rect::new(i as i32 % 560, i as i32 / 560, 1, 1)), "seed {seed}, step {step}, {what}");
            }
        }
        // What is saved looks like what was shown.
        on.finish_text();
        on.cancel();
        on.set_tool(Tool::Select);
        painter.paint_real(&on, &real, &view, &mut Boxes);
        let saved = on.rendered_on(real.clone(), Point::default(), &view, &mut Boxes);
        assert_eq!(difference(&saved, painter.picture()), None, "seed {seed}");
    }
}

#[test]
fn frames_and_typed_text_are_drawn_over_the_window() {
    let (mut on, view) = (open(200, 150), view());
    let sight = Sight { zoom: 2.0, at: (30.0, -10.0) };
    let mut window = Image { pixels: vec![0xFF00_0000; 500 * 300], width: 500, height: 300 };
    let empty = window.clone();
    on.set_tool(Tool::Text);
    on.press(p(50, 40), NONE, 1, &view, &mut Boxes);
    on.typing_mut().unwrap().text = "Hi".into();
    let typed = on.typed(sight, &view, &mut Boxes).unwrap();
    // Twice as large as on the canvas, which is 32 pixels for 24 points.
    assert_eq!(typed.style.size, 64.0);
    assert!(typed.frame.contains(Point { x: typed.start.x + 5, y: typed.start.y + 5 }));
    on.paint_over(&mut Surface::part(&mut window, (0, 0), Rect::new(0, 0, 500, 300)), sight, &view, &mut Boxes);
    let areas = on.over(sight, &view, &mut Boxes);
    assert_eq!(areas.len(), 1);
    for (i, _) in window.pixels.iter().zip(&empty.pixels).enumerate().filter(|(_, (a, b))| a != b) {
        assert!(areas[0].0.rows().meets(Rect::new(i as i32 % 500, i as i32 / 500, 1, 1)));
    }
    // A part of the window gets the same pixels as all of it.
    let mut part = Image { pixels: vec![0xFF00_0000; 100 * 80], width: 100, height: 80 };
    on.paint_over(&mut Surface::part(&mut part, (100, 60), Rect::new(100, 60, 100, 80)), sight, &view, &mut Boxes);
    for y in 0..80 {
        for x in 0..100 {
            assert_eq!(part.pixels[(y * 100 + x) as usize], window.pixels[((y + 60) * 500 + x + 100) as usize]);
        }
    }
    // It is no part of the picture until it is finished.
    let mut painter = Painter::default();
    let picture = on.picture().clone();
    painter.paint_real(&on, &picture, &view, &mut Boxes);
    assert_eq!(painter.picture(), &*picture);
    assert_eq!(sight.to_canvas(crate::path::whole(sight.to_window((12.0, 34.0)))), p(12, 34));
}

/// It is shown 28 pixels wide, which says nothing exact about where something is from top to bottom.
#[test]
fn a_long_picture_on_a_background_keeps_its_drawings_where_they_are() {
    let white = |width: i32, height: i32| Image { pixels: vec![0xFFFF_FFFF; (width * height) as usize], width, height };
    let mut document = Document::new(white(460, 9000), vec![Arc::new(Drawing::from(Kind::Rectangle { rect: Rect::new(5, 500, 15, 20), color: RED, filled: true }))]);
    document.shown = Rect::new(0, 0, 28, 550);
    // One of the C# app says no scale.
    for scale in [None, Some(9000.0 / 550.0)] {
        document.scale = scale;
        it_stays(&document);
    }
}

fn it_stays(document: &Document) {
    let white = |width: i32, height: i32| Image { pixels: vec![0xFFFF_FFFF; (width * height) as usize], width, height };
    let first_red = |document: &Document| {
        let image = Drawings::open(document, None, 1, &view(), &mut Boxes).rendered_on(Arc::new(document.picture.image.clone()), p(0, 0), &view(), &mut Boxes);
        image.pixels.iter().position(|pixel| *pixel == 0xFFFF_0000).unwrap() as i32 / image.width
    };
    let before = first_red(document);
    let after = first_red(&document.clone().on_backdrop(json!({}), white(560, 9100), Rect::new(50, 50, 460, 9000)));
    assert!((after - 50 - before).abs() <= 8, "{before} {after}");
}
