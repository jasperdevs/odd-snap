//! Making stickers from start to end. A server on this computer plays all services, programs are made up, and the model
//! is made by hand. The library is the one that the C# app was built with; without it those tests do nothing.

use crate::testing::{noise, tiny_model, Folder, Local};
use crate::*;
use oddsnap_core::image::Image;
use oddsnap_uploads::{english, Stop};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The package that the C# app gets the library from, if it was built here.
fn package() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    let folder = Path::new(&home).join(".nuget/packages/microsoft.ml.onnxruntime/1.32.0");
    if !folder.is_dir() {
        eprintln!("skipped: ONNX Runtime is not on this computer");
        return None;
    }
    Some(folder)
}

fn library_folder() -> Option<PathBuf> {
    let system = if cfg!(windows) { "win" } else if cfg!(target_os = "macos") { "osx" } else { "linux" };
    let processor = if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" };
    Some(package()?.join(format!("runtimes/{system}-{processor}/native"))).filter(|folder| folder.is_dir())
}

/// Programs that only write down how they were started.
struct Pretend<F>(F, Mutex<Vec<String>>);

impl<F: Fn(&str) -> Ran> Pretend<F> {
    fn new(answer: F) -> Self {
        Self(answer, Mutex::default())
    }
}

impl<F: Fn(&str) -> Ran> Programs for Pretend<F> {
    fn run(&self, program: &Path, arguments: &[&str], variables: &[(&str, &str)], _: &Stop) -> Result<Ran> {
        let name = program.file_stem().unwrap().to_string_lossy().into_owned();
        let line = [&[&*name], arguments].concat().join(" ");
        assert_eq!(variables.len(), if name == "python" { 2 } else { 0 });
        self.1.lock().unwrap().push(line.clone());
        Ok((self.0)(&line))
    }
}

fn failed(errors: &str) -> Ran {
    Ran { code: 1, output: String::new(), errors: errors.to_owned() }
}

#[cfg(windows)]
fn said(output: &str) -> Ran {
    Ran { output: output.to_owned(), ..Ran::default() }
}

fn nobody() -> Local {
    Local::new(|_| (500, String::new(), Vec::new()))
}

fn maker<'a>(places: &'a Places, client: &'a Local, programs: &'a dyn Programs) -> Maker<'a> {
    Maker { places, client, programs, translate: &english }
}

/// Bright on the left, so the model by hand takes that for the subject.
fn half() -> Image {
    Image { pixels: (0..64 * 48).map(|i| if i % 64 < 32 { 0xFFFF_F0E0 } else { 0xFF10_0800 }).collect(), width: 64, height: 48 }
}

#[test]
#[cfg_attr(target_arch = "x86", ignore = "32-bit OddSnap runs the model through rembg instead")]
fn a_model_someone_already_has_makes_a_sticker() {
    let Some(library) = library_folder() else { return };
    let folder = Folder::new();
    let places = Places { app: library, ..folder.places() };
    fs::create_dir_all(places.home.join(".u2net")).unwrap();
    let (client, programs) = (nobody(), Pretend::new(|_| failed("no card")));
    let maker = maker(&places, &client, &programs);
    let mut settings = Settings { outline: true, ..Settings::default() };
    assert_eq!(maker.missing(&settings), Some("Go to Settings > Stickers and select Download model."));
    assert_eq!(maker.make(&half(), &settings, &Stop::default()), Err(Error::new("The sticker model is not downloaded yet.")));

    fs::write(places.home.join(".u2net/u2netp.onnx"), tiny_model(320)).unwrap();
    assert_eq!(maker.missing(&settings), None);
    let sticker = maker.sticker(&half(), &settings, &Stop::default()).unwrap();
    assert_eq!((sticker.image.width, sticker.image.height, sticker.provider.as_str()), (72, 56, Engine::U2Netp.label()));
    let document = sticker.document.unwrap();
    assert_eq!((document.mask()[20 * 64 + 8], document.mask()[20 * 64 + 56]), (243, 8));
    assert_eq!((document.outline, document.shadow, document.source()), (true, false, &half()));
    // The sticker was copied once more, which changes see-through colors by a step, as in the C# app.
    let again = picture::copied(&document.render());
    let far = again.pixels.iter().zip(&sticker.image.pixels).flat_map(|(a, b)| a.to_le_bytes().into_iter().zip(b.to_le_bytes())).map(|(a, b)| a.abs_diff(b)).max();
    assert!(far <= Some(1), "{far:?}");

    // Without a card that works, the processor does it.
    settings.runs_on = RunsOn::Gpu;
    let made = maker.make(&half(), &settings, &Stop::default()).unwrap();
    assert_eq!((made.image, made.provider.as_str()), (sticker.image, "U2Netp (Fastest, Lowest quality) (CPU fallback)"));

    settings.cpu_engine = Engine::IsNet;
    let error = maker.make(&half(), &settings, &Stop::default()).unwrap_err().to_string();
    assert!(error.ends_with(" CPU fallback failed: The sticker model is not downloaded yet."), "{error}");
    fs::write(places.home.join(".u2net/isnet-general-use.onnx"), vec![7; 1 << 20]).unwrap();
    settings.runs_on = RunsOn::Cpu;
    let error = maker.make(&half(), &settings, &Stop::default()).unwrap_err().to_string();
    assert!(error.contains("isnet-general-use.onnx"), "{error}");
    let over = Stop::default();
    over.cancel();
    settings.cpu_engine = Engine::U2Netp;
    assert_eq!(maker.make(&half(), &settings, &over), Err(Error::Stopped));
}

#[test]
#[cfg_attr(target_arch = "x86", ignore = "32-bit OddSnap downloads models through rembg instead")]
fn downloads_a_model_once() {
    let Some(library) = library_folder() else { return };
    let folder = Folder::new();
    let places = Places { app: library, ..folder.places() };
    let client = Local::new(|_| (200, String::new(), tiny_model(320)));
    let programs = Pretend::new(|_| unreachable!());
    let maker = maker(&places, &client, &programs);
    let mut said = Vec::new();
    let model = maker.install_model(Engine::BriaRmbg, RunsOn::Cpu, &mut |text| said.push(text.to_owned()), &Stop::default()).unwrap();
    assert_eq!(model, places.data.join("rembg/models/bria-rmbg.onnx"));
    assert_eq!(fs::read(&model).unwrap(), tiny_model(320));
    let label = "BRIA RMBG (Recommended, Best quality)";
    assert_eq!((said[0].clone(), said.last().unwrap().clone()), (format!("Preparing {label}..."), format!("{label}: 100%")));
    assert!(client.asked.lock().unwrap()[0].head.starts_with("GET /github.com/danielgatis/rembg/releases/download/v0.0.0/bria-rmbg-2.0.onnx HTTP"));
    maker.install_model(Engine::BriaRmbg, RunsOn::Cpu, &mut |_| (), &Stop::default()).unwrap();
    assert_eq!(client.asked.lock().unwrap().len(), 1);

    // This is not the U2Netp that it should be.
    let wrong = maker.install_model(Engine::U2Netp, RunsOn::Cpu, &mut |_| (), &Stop::default());
    assert_eq!(wrong, Err(Error::new("The sticker model did not arrive complete. Try downloading it again.")));
    let stop = Stop::default();
    let stopped = maker.install_model(Engine::U2Net, RunsOn::Cpu, &mut |text| if text.ends_with('%') { stop.cancel() }, &stop);
    assert_eq!(stopped, Err(Error::Stopped));
    assert_eq!(fs::read_dir(places.data.join("rembg/models")).unwrap().count(), 1);
}

/// The server gives the same part of the same package as NuGet does.
#[cfg(windows)]
#[test]
#[cfg_attr(target_arch = "x86", ignore = "ONNX Runtime has no win-x86 library")]
fn the_library_comes_out_of_its_package() {
    use std::io::{Read, Seek, SeekFrom};
    let Some(package) = package() else { return };
    let folder = Folder::new();
    let places = folder.places();
    let package = package.join("microsoft.ml.onnxruntime.1.32.0.nupkg");
    let client = Local::new(move |_| {
        let (start, length) = if cfg!(target_arch = "aarch64") { (159_012_390, 6_884_614 + 1055) } else { (171_375_588, 7_192_376 + 1055) };
        let mut file = fs::File::open(&package).unwrap();
        file.seek(SeekFrom::Start(start)).unwrap();
        let mut part = Vec::new();
        file.take(length).read_to_end(&mut part).unwrap();
        (206, String::new(), part)
    });
    let programs = Pretend::new(|_| unreachable!());
    let path = maker(&places, &client, &programs).library(&Stop::default()).unwrap();
    assert_eq!(path, places.data.join("parts/onnxruntime-1.32.0/onnxruntime.dll"));
    assert_eq!(fs::read(&path).unwrap(), fs::read(library_folder().unwrap().join("onnxruntime.dll")).unwrap());
    let asked = client.asked.lock().unwrap()[0].head.to_lowercase();
    assert!(asked.starts_with("get /api.nuget.org/v3-flatcontainer/microsoft.ml.onnxruntime/1.32.0/microsoft.ml.onnxruntime.1.32.0.nupkg http"));
    assert!(cfg!(target_arch = "aarch64") || asked.contains("range: bytes=171375588-178569018\r\n"), "{asked}");
    // The second time it is there.
    assert_eq!(maker(&places, &nobody(), &programs).library(&Stop::default()).unwrap(), path);

    let bad = Local::new(|_| (206, String::new(), [b"PK\x03\x04".to_vec(), vec![0; 5000]].concat()));
    fs::remove_file(&path).unwrap();
    assert_eq!(maker(&places, &bad, &programs).library(&Stop::default()), Err(Error::new("The download was damaged. Try again.")));
    assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 0);
}

#[test]
fn online_services_get_the_picture_and_the_key() {
    let folder = Folder::new();
    let places = folder.places();
    let cutout = noise(64, 48, true);
    let answer = picture::png(&cutout).unwrap();
    let client = Local::new(move |_| (200, String::new(), answer.clone()));
    let programs = Pretend::new(|_| unreachable!());
    let maker = maker(&places, &client, &programs);
    let mut settings = Settings { provider: Provider::RemoveBg, outline: true, ..Settings::default() };
    assert_eq!(maker.missing(&settings), Some("Add your Remove.bg API key in Settings > Stickers."));
    assert_eq!(maker.make(&half(), &settings, &Stop::default()), Err(Error::new("remove.bg API key not configured")));
    settings.remove_bg_key = "first".into();
    settings.photoroom_key = "second".into();
    let sticker = maker.sticker(&half(), &settings, &Stop::default()).unwrap();
    assert_eq!((sticker.provider.as_str(), &sticker.image), ("Remove.bg", &picture::copied(&cutout)));
    // The outline is not added to these.
    assert!(!sticker.document.unwrap().outline);
    settings.provider = Provider::Photoroom;
    assert_eq!(maker.make(&half(), &settings, &Stop::default()).unwrap().provider, "Photoroom");

    let asked = client.asked.lock().unwrap();
    let picture = picture::png(&half()).unwrap();
    for (asked, address, key, has_size) in [
        (&asked[0], "/api.remove.bg/v1.0/removebg", "x-api-key: first\r\n", true),
        (&asked[1], "/sdk.photoroom.com/v1/segment", "x-api-key: second\r\n", false),
    ] {
        assert!(asked.head.starts_with(&format!("POST {address} HTTP")) && asked.head.to_lowercase().contains(key), "{}", asked.head);
        let border = asked.head.split("boundary=\"").nth(1).unwrap().split('"').next().unwrap();
        let text = String::from_utf8_lossy(&asked.body);
        assert_eq!(text.contains("name=\"size\"\r\n\r\nauto\r\n"), has_size);
        let name = text.split("name=\"image_file\"; filename=\"").nth(1).unwrap().split('"').next().unwrap();
        assert!(name.starts_with("oddsnap_sticker_") && !std::env::temp_dir().join(name).exists());
        let end = [&picture[..], format!("\r\n--{border}--\r\n").as_bytes()].concat();
        assert!(asked.body.ends_with(&end) && text.starts_with(&format!("--{border}\r\n")));
    }
}

#[test]
fn says_what_an_online_service_did_wrong() {
    let folder = Folder::new();
    let places = folder.places();
    let programs = Pretend::new(|_| unreachable!());
    let settings = Settings { provider: Provider::Photoroom, photoroom_key: "key".into(), ..Settings::default() };
    let error = |status: u16, body: Vec<u8>| {
        let client = Local::new(move |_| (status, String::new(), body.clone()));
        maker(&places, &client, &programs).make(&half(), &settings, &Stop::default()).unwrap_err().to_string()
    };
    assert_eq!(error(429, b"wait".to_vec()), "Photoroom rate limit reached");
    assert_eq!(error(402, "é".repeat(500).into_bytes()), "é".repeat(180));
    assert_eq!(error(500, Vec::new()), "Photoroom error: 500");
    assert_eq!(error(200, Vec::new()), "Photoroom returned an empty image");
    assert_eq!(error(400, vec![b'a'; 70_000]), "Response exceeded the 64 KB limit.");
    assert!(error(200, b"hello".to_vec()).starts_with("The picture cannot be read"));
}

#[cfg(windows)]
#[test]
fn installs_rembg_and_uses_it() {
    try_rembg(RunsOn::Gpu);
}

#[cfg(all(windows, target_arch = "x86"))]
#[test]
fn the_processor_uses_rembg_on_32_bit_windows() {
    assert!(!RunsOn::Cpu.is_inside());
    try_rembg(RunsOn::Cpu);
}

/// With programs that do nothing but what they would leave behind.
#[cfg(windows)]
fn try_rembg(runs_on: RunsOn) {
    let folder = Folder::new();
    let places = folder.places();
    let gpu = runs_on == RunsOn::Gpu;
    let runtime = places.data.join(if gpu { "rembg/runtime/gpu" } else { "rembg/runtime/cpu" });
    let cutout = noise(64, 48, true);
    let programs = Pretend::new(|line: &str| {
        let words: Vec<&str> = line.split(' ').collect();
        if line == "py --list-paths" {
            return said(" -V:3.9  C:\\old.exe\n -V:3.12 *  C:\\python.exe");
        }
        if line.contains("-m venv") {
            fs::create_dir_all(runtime.join("Scripts")).unwrap();
            fs::write(runtime.join("Scripts/python.exe"), b"").unwrap();
        } else if line.contains("onnxruntime-gpu") {
            return failed("no such package");
        } else if line.contains("print(\"ok\")") {
            fs::create_dir_all(places.data.join("rembg/models")).unwrap();
            fs::write(places.data.join("rembg/models/birefnet-general-lite.onnx"), vec![0; 1 << 20]).unwrap();
        } else if line.contains("remove(input_data") {
            let paths = &words[words.len() - 3..];
            assert_eq!((fs::read(paths[0]).unwrap(), paths[2]), (picture::png(&half()).unwrap(), "birefnet-general-lite"));
            fs::write(paths[1], picture::png(&cutout).unwrap()).unwrap();
        }
        Ran::default()
    });
    let client = nobody();
    let maker = maker(&places, &client, &programs);
    let settings = Settings { runs_on, cpu_engine: Engine::BiRefNetLite, ..Settings::default() };
    let mut steps = Vec::new();
    let model = maker.install_model(Engine::BiRefNetLite, runs_on, &mut |text| steps.push(text.to_owned()), &Stop::default()).unwrap();
    let mut expected = vec!["Creating isolated rembg runtime...", "Creating isolated Python environment...", "Installing rembg packages..."];
    if gpu {
        expected.extend(["Installing rembg packages with CUDA support...", "CUDA package unavailable. Falling back to CPU runtime..."]);
    }
    expected.push("Preparing BiRefNet Lite (High quality)...");
    assert_eq!(steps, expected);
    let again = maker.install_model(Engine::BiRefNetLite, runs_on, &mut |_| panic!("already installed"), &Stop::default()).unwrap();
    assert_eq!(model, again);
    let made = maker.make(&half(), &settings, &Stop::default()).unwrap();
    assert_eq!((made.provider.as_str(), made.image), ("BiRefNet Lite (High quality)", picture::copied(&picture::copied(&picture::copied(&cutout)))));
    assert_eq!(maker.missing(&settings), None);

    let ran = programs.1.lock().unwrap();
    assert!(ran[1].starts_with("py -3.12 -m venv "));
    assert_eq!(ran[2], "python -m pip install --disable-pip-version-check pip==26.1 setuptools==82.0.1 wheel==0.47.0");
    let packages = "python -m pip install --disable-pip-version-check --prefer-binary rembg==2.0.75 numpy==2.4.4 pillow==12.2.0";
    if gpu {
        assert_eq!(ran[3], format!("{packages} onnxruntime-gpu==1.25.1"));
    }
    assert_eq!(ran[if gpu { 4 } else { 3 }], format!("{packages} onnxruntime==1.25.1"));
    assert_eq!(ran.iter().filter(|line| line.contains("print(\"ok\")")).count(), 1);
    assert_eq!(fs::read_to_string(runtime.join(".oddsnap-runtime-version")).unwrap(), "4");
    assert!(places.has_runtime(runs_on) && places.remove_runtime(runs_on) && !places.is_ready(runs_on));
    assert!(!runtime.parent().unwrap().exists());
}

#[cfg(windows)]
#[test]
fn installs_python_only_when_there_is_none() {
    let folder = Folder::new();
    let places = folder.places();
    let client = nobody();
    let there = Mutex::new(false);
    let programs = Pretend::new(|line: &str| {
        if line.starts_with("winget install --id Python.Python.3.13 --exact") {
            *there.lock().unwrap() = true;
            return failed("winget often says this although it worked");
        }
        if line == "py --list-paths" && *there.lock().unwrap() { said(" -V:3.13 *  C:\\python.exe") } else { failed("stop here") }
    });
    let mut steps = Vec::new();
    let result = maker(&places, &client, &programs).install_runtime(RunsOn::Gpu, &mut |text| steps.push(text.to_owned()), &Stop::default());
    assert_eq!(result, Err(Error::new("stop here")));
    assert_eq!(steps[..2], ["Installing Python...", "This can take a minute. You can keep working."]);

    let never = Pretend::new(|line: &str| if line == "py --list-paths" { said(" -V:3.9  C:\\old.exe") } else { failed("") });
    let result = maker(&places, &client, &never).install_runtime(RunsOn::Gpu, &mut |_| (), &Stop::default());
    assert_eq!(result, Err(Error::new("Windows could not install Python. Get Python 3.13 from python.org and try again.")));
}
