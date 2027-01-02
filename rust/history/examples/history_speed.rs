//! How long history takes with 10,000 made-up captures: `history_speed [part of a name] [folder]`. Least and middle in
//! milliseconds. The folder is new and is deleted at the end.

use oddsnap_history::{History, Host, Kind, Now, Places, SearchIndex, Sources};
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime};

const COUNT: usize = 10_000;
const MONTHS: usize = 24;

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn roll(dice: &mut u32, most: usize) -> usize {
    *dice ^= *dice << 13;
    *dice ^= *dice >> 17;
    *dice ^= *dice << 5;
    *dice as usize % most
}

/// What text recognition finds on a screen: a few hundred words, most of them common.
fn text(dice: &mut u32) -> String {
    let count = 60 + roll(dice, 500);
    let mut all = String::new();
    for _ in 0..count {
        let n = roll(dice, 20_000) * roll(dice, 20_000) / 20_000;
        for (i, size) in [26, 5, 26, 5, 26].into_iter().enumerate().take(3 + n % 3) {
            let letter = n / [1, 26, 130, 3380, 16_900][i] % size;
            all.push(if size == 5 { b"aeiou"[letter] } else { b'a' + letter as u8 } as char);
        }
        all.push(' ');
    }
    all
}

fn time<T>(wanted: &str, name: &str, runs: usize, mut run: impl FnMut() -> T) {
    if !name.contains(wanted) {
        return;
    }
    let mut times: Vec<f64> = (0..runs)
        .map(|_| {
            let began = Instant::now();
            black_box(run());
            began.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    println!("{name:<44} {:>9.3} {:>9.3}", times[0], times[times.len() / 2]);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let wanted = args.first().map_or("", |s| s.as_str());
    let folder = Folder(args.get(1).map_or_else(std::env::temp_dir, PathBuf::from).join(format!("oddsnap-history-speed-{}", std::process::id())));
    let home = folder.0.join("history");
    for month in 0..MONTHS {
        std::fs::create_dir_all(home.join(format!("month-{month:02}"))).unwrap();
    }
    let open = || {
        let places = Places { folder: home.clone(), drawings: folder.0.join("drawings"), earlier: vec![] };
        let now = || Now { utc: SystemTime::now(), offset_minutes: 60 };
        History::new(places, Host { now: Box::new(now), recycle: Box::new(|_: &Path| Ok(false)), log: Box::new(|what| println!("log: {what}")) })
    };
    let database = home.join("history.db");
    let history = open();
    history.load().unwrap();
    for i in 0..COUNT {
        let path = home.join(format!("month-{:02}", i * MONTHS / COUNT)).join(format!("oddsnap_20250101_{i:06}_000.png"));
        std::fs::write(&path, format!("picture {i}")).unwrap();
        history.track(&path.to_string_lossy(), 2560, 1440, Kind::Image, None).unwrap();
    }
    let began = Instant::now();
    history.flush().unwrap();
    println!("{:<44} {:>9.3}", "write all at once", began.elapsed().as_secs_f64() * 1000.0);

    let index = SearchIndex::new(database.clone(), "engine", Box::new(|what| println!("log: {what}")));
    index.load(None).unwrap();
    let entries = history.entries();
    let mut dice = 99;
    let texts: Vec<String> = entries.iter().map(|_| text(&mut dice)).collect();
    let began = Instant::now();
    let now = SystemTime::now();
    for (entry, text) in entries.iter().zip(&texts) {
        index.save_reading(&entry.path, "en-US", Ok(text), now).unwrap();
    }
    println!("{:<44} {:>9.3}", "index all, for each", began.elapsed().as_secs_f64() * 1000.0 / COUNT as f64);

    time(wanted, "start: history load", 7, || {
        let history = open();
        history.load().unwrap();
        history.abandon();
    });
    time(wanted, "start: index load", 7, || SearchIndex::new(database.clone(), "engine", Box::new(|_| {})).load(None).unwrap());
    time(wanted, "has older readings", 7, || SearchIndex::has_older_readings(&database, "engine").unwrap());
    time(wanted, "sync: to read, all", 7, || assert!(index.to_read(&entries, "en-US", false, now).is_empty()));
    time(wanted, "sync: to read, only changed", 15, || assert!(index.to_read(&entries, "en-US", true, now).is_empty()));
    time(wanted, "disk fingerprint", 7, || history.disk_fingerprint());
    time(wanted, "prune missing", 7, || history.prune_missing());
    time(wanted, "entries", 15, || history.entries());

    let long = &texts[7].split(' ').take(4).collect::<Vec<_>>().join(" ");
    let both = Sources { name: true, text: true };
    for (name, query, exact) in [("one letter", "a", false), ("a word", "kab", false), ("typo", "kabexu", false), ("words", long, false), ("exact", long, true), ("name", "oddsnap 20250101", false)] {
        let name = format!("search: {name}");
        if !name.contains(wanted) {
            continue;
        }
        let found = index.search(&entries, query, both, exact).unwrap();
        let print = found.iter().fold(0u64, |all, entry| all.wrapping_mul(31).wrapping_add(entry.path.bytes().map(u64::from).sum()));
        time(wanted, &format!("{name} ({}, {print:x})", found.len()), 9, || index.search(&entries, query, both, exact).unwrap());
    }
    let mut n = 0;
    time(wanted, "search: after a new capture", 9, || {
        n += 1;
        index.save_reading(&entries[n].path, "en-US", Ok(&texts[n]), now).unwrap();
        index.search(&entries, "kab", both, false).unwrap()
    });
    time(wanted, "save a reading again", 15, || index.save_reading(&entries[3].path, "en-US", Ok(&texts[3]), now).unwrap());
    let mut n = 0;
    time(wanted, "new capture: reading", 15, || {
        n += 1;
        index.save_reading(&format!("{}.{n}.png", entries[3].path), "en-US", Ok(&texts[3]), now).unwrap();
    });
    let shown: Arc<_> = entries[0].clone();
    time(wanted, "new capture: track and flush", 15, || {
        history.track(&shown.path, 100, 100, Kind::Image, None).unwrap();
        history.flush().unwrap();
    });
    time(wanted, "text of one", 15, || index.text(&entries[5].path).unwrap());
    time(wanted, "thumbnail names of 100", 15, || entries[..100].iter().filter_map(|entry| history.thumbnail(entry)).count());
    let mut n = 100;
    time(wanted, "delete 50 and flush", 7, || {
        let picked = &history.entries()[n..n + 50];
        n += 50;
        history.delete(picked);
        history.flush().unwrap();
    });
}
