//! How long the work on finished pictures takes: `speed [part of a name] [runs]`. Least and middle in milliseconds, the
//! size of the result, and a number that only changes with its pixels.

mod made_up;

use made_up::{print_of, screenshot, time, KINDS};
use oddsnap_core::image::{Format, Image};
use oddsnap_pictures::backdrop::{render, Style};
use oddsnap_pictures::{open, read, save, scale, scroll, smaller};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let wanted = args.first().map_or("", |s| s.as_str());
    let runs = args.get(1).and_then(|n| n.parse().ok()).unwrap_or(7);
    let done = |bytes: usize, print: u64| println!("  {bytes:>10}  {print:016x}");
    for (width, height) in [(2560, 1440), (3840, 2160)] {
        for kind in KINDS {
            let image = screenshot(kind, width, height);
            let name = |what: &str| format!("{what} {kind} {height}");
            let is_wanted = |what: &str| name(what).contains(wanted);
            for (what, format) in [("save-png", Format::Png), ("save-jpeg", Format::Jpeg), ("save-webp", Format::Webp), ("save-bmp", Format::Bmp)] {
                let read_name = what.replace("save", "open");
                if !is_wanted(what) && !is_wanted(&read_name) {
                    continue;
                }
                let file = time(&name(what), runs, || save::file(&image, format, 85).unwrap());
                let back = open::read(&file).unwrap();
                done(file.len(), print_of(back.pixels.iter().copied()));
                if is_wanted(&read_name) {
                    let back = time(&name(&read_name), runs, || open::read(&file).unwrap());
                    done(back.pixels.len() * 4, print_of(back.pixels));
                }
            }
            if is_wanted("tight-png") {
                let file = time(&name("tight-png"), runs.min(3), || image.tight_png().unwrap());
                done(file.len(), print_of(open::read(&file).unwrap().pixels));
            }
            if is_wanted("fit-8mb") {
                let (file, _) = time(&name("fit-8mb"), runs.min(3), || smaller::fit(&image, 2_000_000).unwrap());
                done(file.len(), print_of(open::read(&file).unwrap().pixels));
            }
            let picture = |what: &str, make: &dyn Fn() -> Image| {
                if is_wanted(what) {
                    let made = time(&name(what), runs, make);
                    done(made.pixels.len() * 4, print_of(made.pixels));
                }
            };
            picture("dib", &|| Image { pixels: image.dib().chunks_exact(4).map(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]])).collect(), width, height });
            picture("thumbnail", &|| scale::resized(&image, 336, 189));
            picture("half", &|| scale::resized(&image, width / 2, height / 2));
            picture("most-1920", &|| smaller::with_longest_side(&image, 1920).unwrap());
            picture("core-preview", &|| image.scaled(415, 233, oddsnap_core::look::Color::rgb(20, 20, 20)));
            picture("backdrop-sunset", &|| render(&image, &Style::of("sunset"), None).unwrap());
            picture("backdrop-blur", &|| render(&image, &Style::of(Style::BLUR), None).unwrap());
            picture("for-reading", &|| {
                let mut all = Image { pixels: vec![], width: 1, height: 0 };
                let mut take = |strip: &Image| {
                    all.pixels.extend(strip.pixels.iter().step_by(101));
                    Ok(Vec::new())
                };
                read::Reader { longest_side: 10_000, read: &mut take }.words(&image, 2.0, false).unwrap();
                all
            });
        }
        if "scrolling".contains(wanted) {
            let page = screenshot("document", width, height * 3);
            let views: Vec<Image> = (0..8)
                .map(|i| Image { pixels: page.pixels[(i * 250 * width) as usize..((i * 250 + height) * width) as usize].to_vec(), width, height })
                .collect();
            let made = time(&format!("scrolling 8 views {height}"), runs.min(4), || {
                let mut all = scroll::Stitcher::new(views[0].clone());
                views[1..].iter().for_each(|view| assert_eq!(all.add(view.clone()), scroll::Added::Yes));
                all.finish()
            });
            done(made.pixels.len() * 4, print_of(made.pixels));
        }
    }
}
