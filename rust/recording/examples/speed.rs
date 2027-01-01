//! How long recording and editing take, with pictures that are made up. Nothing of the screen, and no sound is played.
//!
//! `speed record <mp4|webm|mkv|gif> <width> <height> <fps> <quiet|scroll|film> <seconds> <file> [sound] [alone]`
//! `speed compare <file.gif> <scene>`: how near a GIF comes to the pictures it was made of.
//! `speed raw <width> <height> <scene> <count>`: the pictures themselves, for another program.
//! `speed edit <file> <what>`: what the editor does.

#[cfg(windows)]
mod here {
    use oddsnap_recording::captions::{Caption, Letters};
    use oddsnap_recording::clock::SystemClock;
    use oddsnap_recording::export::{self, Plan};
    use oddsnap_recording::ffmpeg::Finder;
    use oddsnap_recording::session::{Session, What};
    use oddsnap_recording::settings::RecordingSettings;
    use oddsnap_recording::sound::SoundFormat;
    use oddsnap_recording::source::{FrameSource, Heard, SoundSource, Sources};
    use oddsnap_recording::timeline::Timeline;
    use oddsnap_recording::{player, trim, Event, Format, Result, Size};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::JobObjects::*;
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

    /// A page with text, and a film on it.
    pub struct Scene {
        size: Size,
        what: String,
        page: Vec<u32>,
        film: Vec<u32>,
        pub number: usize,
    }

    fn random(n: &mut u32) -> u32 {
        *n ^= *n << 13;
        *n ^= *n >> 17;
        *n ^= *n << 5;
        *n
    }

    impl Scene {
        pub fn new(size: Size, what: &str) -> Self {
            let (w, h) = (size.w as usize, size.h as usize * 2);
            let mut page = vec![0xFFF8_F9FA; w * h];
            let mut n = 77;
            // Letters with soft edges, in lines of words, and now and then a colored box.
            let mut y = 20;
            while y + 20 < h {
                let mut x = 30;
                let color = if y / 22 % 7 == 0 { [180, 90, 20] } else { [40, 36, 33] };
                while x + 12 < w - 30 {
                    if random(&mut n).is_multiple_of(6) {
                        x += 7;
                        continue;
                    }
                    for dy in 0..12 {
                        for dx in 0..6 {
                            let dark = [0, 0, 60, 140, 255, 255][random(&mut n) as usize % 6];
                            let back = page[(y + dy) * w + x + dx];
                            let mix = |i: u32, c: u32| ((back >> (i * 8) & 255) * (255 - dark) + c * dark) / 255;
                            page[(y + dy) * w + x + dx] = 0xFF00_0000 | mix(0, color[0]) | mix(1, color[1]) << 8 | mix(2, color[2]) << 16;
                        }
                    }
                    x += 8;
                }
                y += 22;
            }
            let (fw, fh) = (w, size.h as usize + 64);
            let mut film = vec![0; fw * fh];
            for y in 0..fh {
                for x in 0..fw {
                    let (a, b) = (x as f32 * 0.011, y as f32 * 0.017);
                    let wave = |p: f32| ((a + p).sin() * (b * 1.3 - p).cos() * 90.0 + (a * 7.0 + b * 5.0 + p).sin() * 25.0 + 128.0) as u32;
                    let noise = random(&mut n) % 9;
                    film[y * fw + x] = 0xFF00_0000 | (wave(0.0) + noise).min(255) | (wave(1.7) + noise).min(255) << 8 | (wave(3.1) + noise).min(255) << 16;
                }
            }
            Self { size, what: what.to_owned(), page, film, number: 0 }
        }

        pub fn draw(&self, number: usize, pixels: &mut [u32]) {
            let (w, h) = (self.size.w as usize, self.size.h as usize);
            let top = if self.what == "scroll" { number * 6 % h } else { 0 };
            pixels.copy_from_slice(&self.page[top * w..][..w * h]);
            if self.what == "film" {
                let (x0, y0, fw, fh) = (w / 5, h / 5, w * 3 / 5, h * 3 / 5);
                for y in 0..fh {
                    let from = (y + number % 64) * w + number * 3 % (w - fw);
                    pixels[(y + y0) * w + x0..][..fw].copy_from_slice(&self.film[from..][..fw]);
                }
            }
            // A pointer that goes round, and something that is typed.
            let (x, y) = ((w / 2) as f64 + (number as f64 * 0.05).sin() * w as f64 * 0.3, (h / 2) as f64 + (number as f64 * 0.05).cos() * h as f64 * 0.3);
            for dy in 0..20 {
                pixels[(y as usize + dy) * w + x as usize..][..dy / 2 + 1].fill(0xFF10_1010);
            }
            for dy in 0..14 {
                pixels[(60 + dy) * w + 60..][..number / 4 % 60 * 9].fill(0xFF20_60C0);
            }
        }
    }

    struct Pictures {
        scene: Scene,
        first: Arc<Mutex<Option<Instant>>>,
    }

    impl FrameSource for Pictures {
        fn take(&mut self, pixels: &mut [u32]) -> Result<()> {
            self.first.lock().unwrap().get_or_insert_with(Instant::now);
            self.scene.draw(self.scene.number, pixels);
            self.scene.number += 1;
            Ok(())
        }
    }

    /// A tone that is never played.
    struct Tone(Arc<AtomicBool>, Option<std::thread::JoinHandle<()>>);

    impl SoundSource for Tone {
        fn start(&mut self, format: SoundFormat, mut hear: Box<dyn FnMut(Heard) + Send>) -> Result<()> {
            let stop = self.0.clone();
            self.1 = Some(std::thread::spawn(move || {
                let (start, mut sent) = (Instant::now(), 0u64);
                while !stop.load(Relaxed) {
                    std::thread::sleep(Duration::from_millis(10));
                    let until = (start.elapsed().as_secs_f64() * f64::from(format.rate)) as u64;
                    let mut piece = Vec::new();
                    for i in sent..until {
                        let value = ((i as f64 * 0.0576).sin() * (i as f64 * 0.0001).sin() * 9000.0) as i16;
                        (0..format.channels).for_each(|_| piece.extend(value.to_le_bytes()));
                    }
                    sent = until;
                    hear(Heard::Piece(&piece));
                }
            }));
            Ok(())
        }

        fn stop(&mut self) {
            self.0.store(true, Relaxed);
            if let Some(thread) = self.1.take() {
                let _ = thread.join();
            }
        }
    }

    struct Narrow;

    impl Letters for Narrow {
        fn width(&mut self, text: &str, size: f32) -> f32 {
            text.chars().count() as f32 * size * 0.6
        }
    }

    /// Processor time of this program, and of all that it starts.
    pub struct Used(windows::Win32::Foundation::HANDLE);

    impl Used {
        pub fn new() -> Self {
            // SAFETY: plain calls.
            unsafe {
                let job = CreateJobObjectW(None, None).unwrap();
                AssignProcessToJobObject(job, GetCurrentProcess()).unwrap();
                Self(job)
            }
        }

        /// Seconds: this one, and the others.
        fn now(&self) -> (f64, f64) {
            let mut all = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
            let [mut a, mut b, mut system, mut user] = [FILETIME::default(); 4];
            // SAFETY: every result has a place.
            unsafe {
                QueryInformationJobObject(Some(self.0), JobObjectBasicAccountingInformation, (&raw mut all).cast(), size_of_val(&all) as u32, None).unwrap();
                GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut system, &mut user).unwrap();
            }
            let time = |time: FILETIME| (u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime)) as f64 / 1e7;
            let own = time(system) + time(user);
            (own, (all.TotalUserTime + all.TotalKernelTime) as f64 / 1e7 - own)
        }

        /// Megabytes at most, of all together.
        fn memory(&self) -> usize {
            let mut all = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            // SAFETY: as above.
            unsafe {
                QueryInformationJobObject(Some(self.0), JobObjectExtendedLimitInformation, (&raw mut all).cast(), size_of_val(&all) as u32, None).unwrap();
            }
            all.PeakJobMemoryUsed >> 20
        }
    }

    fn ffmpeg() -> PathBuf {
        Finder::new(Vec::new()).find().expect("no FFmpeg")
    }

    fn record(args: &[String], used: &Used) {
        let number = |i: usize| args[i].parse::<i32>().unwrap();
        let (size, fps, seconds) = (Size::new(number(1), number(2)), number(3), args[5].parse::<f64>().unwrap());
        let path = PathBuf::from(&args[6]);
        let has = |word: &str| args[7..].iter().any(|arg| arg == word);
        let _ = std::fs::remove_file(&path);
        let mut settings = RecordingSettings::from(&serde_json::json!({ "RecordingFps": fps, "GifFps": fps }));
        settings.max_height = args[7..].iter().find_map(|arg| arg.strip_prefix("height=")?.parse().ok()).unwrap_or(0);
        let first = Arc::new(Mutex::new(None));
        let pictures = Pictures { scene: Scene::new(size, &args[4]), first: first.clone() };
        struct Moves<T>(T);
        // SAFETY: the scene is only used by the thread it goes to.
        unsafe impl<T> Send for Moves<T> {}
        let pictures = Moves(pictures);
        let mut sources = Sources::silent(Box::new(move || {
            let pictures = pictures;
            Ok(Box::new(pictures.0))
        }));
        if has("sound") {
            sources.desktop = Some(Box::new(Tone(Arc::default(), None)));
            sources.microphone = Some(Box::new(Tone(Arc::default(), None)));
        }
        let said = Arc::new(Mutex::new(Vec::new()));
        let hear = said.clone();
        let report: oddsnap_recording::Report = Arc::new(move |event| {
            hear.lock().unwrap().push(match event {
                Event::Lost(what) => format!("LOST {what}"),
                Event::Log(name, what) => format!("{name}: {what}"),
            })
        });
        let ffmpeg = (!has("alone")).then(ffmpeg);
        if has("card") {
            oddsnap_recording::encode::prepare(ffmpeg.as_deref().unwrap());
        }
        let before = used.now();
        let start = Instant::now();
        let session = Session::start(ffmpeg, What { path: path.clone(), format: Format::of(&path), size }, &settings, sources, SystemClock::shared(), report).unwrap();
        let started = start.elapsed();
        std::thread::sleep(Duration::from_secs_f64(seconds));
        let live = used.now();
        let stop = Instant::now();
        let done = session.finish().unwrap();
        let (finished, after) = (stop.elapsed(), used.now());
        let first = first.lock().unwrap().unwrap() - start;
        println!(
            "{} start {:.0} ms, first picture {:.0} ms | while recording: own {:.1}% ffmpeg {:.1}% of a core | stop to file {:.0} ms, processor {:.2} s | {} MB memory | {} KB{}",
            args[0..6].join(" "),
            started.as_secs_f64() * 1e3,
            first.as_secs_f64() * 1e3,
            (live.0 - before.0) / seconds * 100.0,
            (live.1 - before.1) / seconds * 100.0,
            finished.as_secs_f64() * 1e3,
            after.0 + after.1 - live.0 - live.1,
            used.memory(),
            std::fs::metadata(&done.path).unwrap().len() / 1000,
            if done.ended_early { " ENDED EARLY" } else { "" },
        );
        said.lock().unwrap().iter().for_each(|line| println!("    {line}"));
    }

    fn raw(args: &[String]) {
        let size = Size::new(args[0].parse().unwrap(), args[1].parse().unwrap());
        let (scene, mut output, mut pixels) = (Scene::new(size, &args[2]), std::io::stdout().lock(), vec![0u32; size.pixels()]);
        for number in 0..args[3].parse().unwrap() {
            scene.draw(number, &mut pixels);
            let bytes: Vec<u8> = pixels.iter().flat_map(|pixel| pixel.to_le_bytes()).collect();
            std::io::Write::write_all(&mut output, &bytes).unwrap();
        }
    }

    /// The pictures of a GIF are those of the scene, one after the other.
    #[allow(clippy::zombie_processes)]
    fn compare(args: &[String]) {
        let (path, ffmpeg) = (Path::new(&args[0]), ffmpeg());
        let size = export::read(&ffmpeg, path).unwrap().size;
        let scene = Scene::new(size, &args[1]);
        let mut child = std::process::Command::new(ffmpeg)
            .args(["-v", "error", "-i", &args[0], "-fps_mode", "passthrough", "-f", "rawvideo", "-pix_fmt", "bgra", "-"])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut output = child.stdout.take().unwrap();
        let (mut wanted, mut bytes) = (vec![0u32; size.pixels()], vec![0u8; size.pixels() * 4]);
        let (mut all, mut worst, mut count) = (0.0, f64::MAX, 0);
        while std::io::Read::read_exact(&mut output, &mut bytes).is_ok() {
            scene.draw(count, &mut wanted);
            let sum: u64 = wanted.iter().zip(bytes.chunks_exact(4)).map(|(a, b)| (0..3).map(|i| u64::from((a >> (i * 8) & 255).abs_diff(u32::from(b[i])).pow(2))).sum::<u64>()).sum();
            let psnr = 10.0 * (255.0 * 255.0 * size.pixels() as f64 * 3.0 / (sum as f64).max(1.0)).log10();
            (all, worst, count) = (all + psnr, worst.min(psnr), count + 1);
        }
        println!("{} {count} pictures, PSNR {:.2} dB, at least {worst:.2}", args[0], all / count as f64);
    }

    fn edit(args: &[String], used: &Used) {
        static NUMBER: AtomicU64 = AtomicU64::new(0);
        let (path, ffmpeg, go_on) = (Path::new(&args[0]), ffmpeg(), AtomicBool::new(false));
        let info = export::read(&ffmpeg, path).unwrap();
        let s = Duration::from_secs_f64;
        let whole = Timeline::whole(info.duration);
        let length = info.duration.as_secs_f64();
        let output = path.with_file_name(format!("edited-{}.{}", NUMBER.fetch_add(1, Relaxed), path.extension().unwrap().to_string_lossy()));
        let before = used.now();
        let start = Instant::now();
        let save = |timeline: Timeline, captions: Vec<Caption>, max_bytes| {
            let plan = Plan { timeline, captions, max_bytes };
            export::save(&ffmpeg, path, &output, &plan, &mut Narrow, &mut |_| (), &go_on).unwrap();
        };
        match args[1].as_str() {
            "info" => _ = export::read(&ffmpeg, path).unwrap(),
            "seek" => {
                for i in 0..10 {
                    player::read_one(&ffmpeg, path, s(length * (0.05 + f64::from(i) * 0.093)), player::fit_into(info.size, 1280.0, 720.0)).unwrap();
                }
            }
            "play" => {
                let mut film = player::Player::new(&ffmpeg, path, info.fps);
                film.play(s(length * 0.55), 1.0, player::fit_into(info.size, 1280.0, 720.0));
                while film.take(Duration::MAX).is_none() {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
            "pictures" => {
                let folder = path.with_file_name("pictures");
                let _ = std::fs::remove_dir_all(&folder);
                std::fs::create_dir(&folder).unwrap();
                let per_second = args[2].parse().unwrap();
                trim::make_pictures(&ffmpeg, path, &folder, per_second, 960, &go_on).unwrap();
                println!("    {} pictures", std::fs::read_dir(&folder).unwrap().count());
            }
            "start" => save(whole.with_start(s(1.234)), Vec::new(), None),
            "end" => save(whole.with_end(s(length - 1.234)), Vec::new(), None),
            "cuts" => save(whole.split_at(s(length * 0.3)).split_at(s(length * 0.5)).with_removed(1, true).with_start(s(0.7)), Vec::new(), None),
            "speed" => save(whole.split_at(s(length * 0.3)).split_at(s(length * 0.5)).with_speed(1, 2.0), Vec::new(), None),
            "captions" => save(whole, vec![Caption { from: s(1.0), to: s(3.0), text: "What is said here".into() }], None),
            "smaller" => save(whole, Vec::new(), Some(std::fs::metadata(path).unwrap().len() / 3)),
            other => panic!("{other}?"),
        }
        let (took, after) = (start.elapsed(), used.now());
        let made = export::read(&ffmpeg, &output);
        println!(
            "edit {} {} {:.0} ms, processor {:.2} s, {} MB memory{}",
            args[0].rsplit(['/', '\\']).next().unwrap(),
            args[1..].join(" "),
            took.as_secs_f64() * 1e3,
            after.0 + after.1 - before.0 - before.1,
            used.memory(),
            made.map_or(String::new(), |made| format!(", {} KB, {:.3} s, sound: {}", std::fs::metadata(&output).unwrap().len() / 1000, made.duration.as_secs_f64(), made.has_sound)),
        );
        if std::env::var_os("KEEP").is_none() {
            let _ = std::fs::remove_file(&output);
        }
    }

    pub fn main() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let used = Used::new();
        match args[0].as_str() {
            "record" => record(&args[1..], &used),
            "raw" => raw(&args[1..]),
            "compare" => compare(&args[1..]),
            _ => edit(&args[1..], &used),
        }
    }
}

fn main() {
    #[cfg(windows)]
    here::main();
}
