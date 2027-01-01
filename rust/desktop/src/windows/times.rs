//! How long the parts of a capture take on this computer. Reads the real screen, but keeps nothing of it:
//! `cargo test -p oddsnap-desktop --profile trial times -- --ignored --nocapture --test-threads 1`

use super::graphics_card::GraphicsCard;
use super::{screen, this_pc};
use crate::screen::{grab_quickly, monitors};
use std::hint::black_box;
use std::time::{Duration, Instant};

const ROUNDS: usize = 15;

/// Prints the shortest, the middle and the longest.
fn time(name: &str, rest: Duration, mut act: impl FnMut()) {
    let mut all: Vec<f64> = (0..ROUNDS)
        .map(|_| {
            std::thread::sleep(rest);
            let start = Instant::now();
            act();
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    all.sort_by(f64::total_cmp);
    println!("{name:<44} {:7.2} {:7.2} {:7.2} ms", all[0], all[ROUNDS / 2], all[ROUNDS - 1]);
}

#[test]
#[ignore]
fn parts_of_a_capture() {
    this_pc::use_real_pixels();
    let monitor = monitors()[0];
    let area = monitor.area;
    let rest = Duration::from_millis(100);
    println!("{area:?} {} Hz", monitor.refresh_rate);
    time("monitors", rest, || drop(black_box(monitors())));
    time("has hdr", rest, || {
        black_box(screen::is_mixing_light(monitor.id));
    });
    time("is full", rest, || {
        black_box(screen::is_full(area));
    });
    time("has game", rest, || {
        black_box(this_pc::has_game());
    });
    let mut picture = grab_quickly(area, false).unwrap();
    time("pointer", rest, || super::pointer::draw(&mut picture.pixels, area));
    time("copy from the screen", rest, || drop(black_box(screen::copy_from_screen(area))));
    time("grab quickly", rest, || drop(black_box(grab_quickly(area, false))));
    time("grab quickly after memory was given back", rest, || {
        this_pc::give_memory_back();
        drop(black_box(grab_quickly(area, false)));
    });
    time("new card", rest, || drop(black_box(GraphicsCard::new())));
    let mut card = GraphicsCard::new().unwrap();
    time("card: is gone", rest, || {
        black_box(card.is_gone());
    });
    time("card: read", rest, || {
        black_box(card.read(monitor.id as usize as _, area.w as u32, area.h as u32).is_some());
    });
    screen::stay_ready(true);
    std::thread::sleep(Duration::from_secs(1));
    time("grab quickly with the card open", rest, || drop(black_box(grab_quickly(area, false))));
}

/// From the shortcut until the picture is there, without the bar. The window is on a desktop that nobody sees.
#[test]
#[ignore]
fn a_whole_capture() {
    use crate::screen::Coming;
    use crate::surface::{self, InCaptures, Kind, Start};
    use oddsnap_core::geometry::Rect;
    use windows_sys::Win32::System::StationsAndDesktops::{CreateDesktopW, SetThreadDesktop};
    let work = || {
        this_pc::use_real_pixels();
        // SAFETY: the thread has no windows yet, and Windows cleans up after it.
        unsafe {
            let desktop = CreateDesktopW(super::wide("OddSnap times").as_ptr(), std::ptr::null(), std::ptr::null(), 0, 0x1000_0000, std::ptr::null());
            assert!(!desktop.is_null() && SetThreadDesktop(desktop) != 0);
        }
        let area = monitors()[0].area;
        let all = Rect::new(0, 0, area.w, area.h);
        let start = Start { kind: Kind::Cover, area: Rect::new(0, 0, 1, 1), blends: false, is_click_through: false, in_captures: InCaptures::Usually, right_to_left: false };
        let window = surface::open(start, std::rc::Rc::new(|_, _| false)).unwrap();
        for with_card in [false, true] {
            screen::stay_ready(with_card);
            std::thread::sleep(Duration::from_secs(1));
            println!("with the card open: {with_card}");
            let mut spare = vec![0; (area.w * area.h) as usize];
            let names = ["window at the same time", "window after", "window long before"];
            let mut all_times = [const { Vec::new() }; 3];
            for round in 0..ROUNDS * 3 {
                if round % 3 == 2 {
                    surface::get_ready(window, area);
                }
                std::thread::sleep(Duration::from_millis(200));
                let (way, began) = (round % 3, Instant::now());
                let mut last = began;
                let mut part = || std::mem::replace(&mut last, Instant::now()).elapsed().as_secs_f64() * 1000.0;
                let coming = Coming::start(area, true);
                if way != 1 {
                    surface::get_ready(window, area);
                }
                let ready = part();
                let picture = coming.wait().unwrap();
                let waited = part();
                spare.copy_from_slice(&picture.pixels);
                let copied = part();
                surface::draw(window, &spare, (area.w, area.h), all);
                surface::show(window, true);
                let shown = part();
                all_times[way].push([ready, waited, copied, shown, began.elapsed().as_secs_f64() * 1000.0]);
                surface::hide(window);
                super::events::handle_waiting();
            }
            for (name, times) in names.into_iter().zip(all_times) {
                println!("  {name}");
                for (i, part) in ["get ready", "wait for the picture", "copy", "draw and show", "all"].into_iter().enumerate() {
                    let mut times: Vec<f64> = times.iter().map(|times| times[i]).collect();
                    times.sort_by(f64::total_cmp);
                    println!("    {part:<22} {:7.2} {:7.2} {:7.2} ms", times[0], times[ROUNDS / 2], times[ROUNDS - 1]);
                }
            }
        }
        surface::close(window);
    };
    std::thread::spawn(work).join().unwrap();
}
