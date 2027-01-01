//! What Windows shows of the program file: its icon, name and version. Also the manifest, without which Windows does not
//! show its own controls in the settings.

use std::fs;
use std::path::Path;

const ICON: &str = "../../src/OddSnap/Assets/oddsnap.ico";

/// Libraries of Windows for what not every start needs: sound, recording, uploads, printing and choosing files. Windows
/// loads them with the first call, and not before the program begins.
const LATER: [&str; 15] = [
    "comdlg32.dll", "crypt32.dll", "d3d11.dll", "dxgi.dll", "mfplat.dll", "mfreadwrite.dll", "oleacc.dll", "propsys.dll", "secur32.dll", "userenv.dll",
    "usp10.dll", "winhttp.dll", "winmm.dll", "winspool.drv", "ws2_32.dll",
];

fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed={ICON}");
    println!("cargo:rerun-if-env-changed=ODDSNAP_VERSION");
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc") {
        let folder = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{folder}/app.manifest");
        let version = std::env::var("ODDSNAP_VERSION").unwrap_or_else(|_| std::env::var("CARGO_PKG_VERSION").unwrap());
        let file = Path::new(&std::env::var("OUT_DIR").unwrap()).join("oddsnap.res");
        fs::write(&file, resources(&fs::read(ICON).unwrap(), &version)).unwrap();
        println!("cargo:rustc-link-arg-bins={}", file.display());
        for library in LATER {
            println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{library}");
        }
        println!("cargo:rustc-link-arg-bins=delayimp.lib");
        // For when something is only in a part of them, such as a printer.
        println!("cargo:rustc-link-arg-bins=/IGNORE:4199");
    }
}

/// A file as `rc.exe` makes it, which not every PC has.
fn resources(icon: &[u8], version: &str) -> Vec<u8> {
    const ICON: u16 = 3;
    const GROUP: u16 = 14;
    const VERSION: u16 = 16;
    let mut file = Vec::new();
    // Every one of these files starts with an empty one.
    add(&mut file, 0, 0, 0, &[]);
    let count = u16::from_le_bytes([icon[4], icon[5]]);
    let mut group = icon[..6].to_vec();
    for (id, entry) in (1..=count).zip(icon[6..].chunks(16)) {
        let number = |at: usize| u32::from_le_bytes(entry[at..at + 4].try_into().unwrap()) as usize;
        let (length, at) = (number(8), number(12));
        add(&mut file, ICON, id, 0x1010, &icon[at..at + length]);
        // The same as in the file, but with a number instead of the place.
        group.extend(&entry[..12]);
        group.extend(id.to_le_bytes());
    }
    add(&mut file, GROUP, 1, 0x1030, &group);
    add(&mut file, VERSION, 1, 0x30, &about(version));
    file
}

fn add(file: &mut Vec<u8>, kind: u16, id: u16, flags: u16, data: &[u8]) {
    let language: u16 = if kind == 0 { 0 } else { 0x409 };
    file.extend((data.len() as u32).to_le_bytes());
    file.extend(32u32.to_le_bytes());
    for part in [0xffff, kind, 0xffff, id] {
        file.extend(part.to_le_bytes());
    }
    file.extend(0u32.to_le_bytes());
    file.extend(flags.to_le_bytes());
    file.extend(language.to_le_bytes());
    file.extend([0; 8]);
    file.extend(data);
    align(file);
}

fn align(data: &mut Vec<u8>) {
    data.resize(data.len().next_multiple_of(4), 0);
}

fn about(version: &str) -> Vec<u8> {
    let mut parts = version.split('.').map(|part| part.parse::<u16>().expect("the version has numbers"));
    let mut next = || u32::from(parts.next().unwrap_or(0));
    let (high, low) = (next() << 16 | next(), next() << 16 | next());
    let mut fixed = Vec::new();
    for number in [0xfeef_04bd, 0x1_0000, high, low, high, low, 0x3f, 0, 0x4_0004, 1, 0, 0, 0] {
        fixed.extend(number.to_le_bytes());
    }
    let full = format!("{}.{}.{}.{}", high >> 16, high & 0xffff, low >> 16, low & 0xffff);
    let texts = [
        ("CompanyName", "jasperdevs"),
        // The list of programs that start with Windows, and the Task Manager, show this one.
        ("FileDescription", "OddSnap"),
        ("FileVersion", &full),
        ("InternalName", "OddSnap"),
        ("OriginalFilename", "OddSnap.exe"),
        ("ProductName", "OddSnap"),
        ("ProductVersion", version),
    ];
    let texts = texts.map(|(name, text)| block(name, true, &wide(text), &[]));
    let table = block("040904b0", true, &[], &texts);
    let translation = block("Translation", false, &[0x09, 0x04, 0xb0, 0x04], &[]);
    block("VS_VERSION_INFO", false, &fixed, &[block("StringFileInfo", true, &[], &[table]), block("VarFileInfo", true, &[], &[translation])])
}

fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

/// Its length, that of its value (in letters for a text), what it is, its name, the value and what is inside.
fn block(name: &str, is_text: bool, value: &[u8], inside: &[Vec<u8>]) -> Vec<u8> {
    let mut data = vec![0; 6];
    data.extend(wide(name));
    align(&mut data);
    data.extend(value);
    for part in inside {
        align(&mut data);
        data.extend(part);
    }
    let length = if is_text { value.len() / 2 } else { value.len() };
    for (at, number) in [(0, data.len()), (2, length), (4, is_text.into())] {
        data[at..at + 2].copy_from_slice(&(number as u16).to_le_bytes());
    }
    data
}
