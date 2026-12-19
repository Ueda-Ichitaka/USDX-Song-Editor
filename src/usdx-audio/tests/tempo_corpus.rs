//! About me: opt-in corpus report of the tempo detection (task P10-02, plan
//! section 7.3). It runs `detect_tempo` on the songs of the Factory's
//! `repaired/sync` folder, whose `#BPM` was set by hand, prints one row per
//! song and checks that at least 8 of the 11 songs read within 2 % of the
//! hand-set tempo (`#BPM` is a multiple of the tempo, so 1x, 2x, 4x and 8x
//! count, and half the tempo too) - the result measured on 2026-12-19. Run it
//! with `cargo test -p usdx-audio --test tempo_corpus -- --ignored
//! --nocapture`; the corpus is read-only, the songs are only decoded.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use usdx_audio::tempo::detect_tempo;

/// The approved folder with hand-set tempos (plan section 9.5).
const SYNC: &str = "/home/ueda/workspace/USDX-Song-Factory/stack/output/repaired/sync";

/// header reads one header value of a song text, the first non-empty one.
fn header(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        (name.trim().eq_ignore_ascii_case(key) && !value.trim().is_empty())
            .then(|| value.trim().to_string())
    })
}

/// songs lists the song files of the folder with their #BPM and audio path.
fn songs(folder: &Path) -> Vec<(PathBuf, f64, PathBuf)> {
    let mut found = Vec::new();
    let Ok(entries) = std::fs::read_dir(folder) else {
        return found;
    };
    let mut dirs: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    dirs.sort();
    for dir in dirs.into_iter().filter(|path| path.is_dir()) {
        let Ok(files) = std::fs::read_dir(&dir) else {
            continue;
        };
        for file in files.flatten().map(|entry| entry.path()) {
            if file.extension().is_none_or(|extension| extension != "txt") {
                continue;
            }
            let Ok(bytes) = std::fs::read(&file) else {
                continue;
            };
            let text = String::from_utf8_lossy(&bytes);
            let bpm = header(&text, "#BPM").and_then(|value| value.replace(',', ".").parse().ok());
            let audio = header(&text, "#AUDIO").or_else(|| header(&text, "#MP3"));
            if let (Some(bpm), Some(audio)) = (bpm, audio) {
                found.push((file.clone(), bpm, dir.join(audio)));
            }
        }
    }
    found
}

#[test]
#[ignore = "opt-in: needs the USDX Song Factory corpus; run with --ignored --nocapture"]
fn the_detected_tempo_matches_most_hand_set_tempos() {
    let list = songs(Path::new(SYNC));
    assert_eq!(list.len(), 11, "the sync folder holds 11 songs");
    let mut matched = 0;
    for (song, header_bpm, audio) in &list {
        let cancel = AtomicBool::new(false);
        let detected = detect_tempo(audio, &cancel, &|_| {})
            .ok()
            .flatten()
            .map_or(0.0, |tempo| tempo.bpm);
        let (error, factor) = [0.5, 1.0, 2.0, 4.0, 8.0]
            .into_iter()
            .map(|factor| ((detected * factor - header_bpm).abs() / header_bpm, factor))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .expect("five factors");
        let ok = error < 0.02;
        matched += usize::from(ok);
        println!(
            "{} {:50} #BPM {:9.3}  detected {:8.3}  x{factor}  {:5.1} %",
            if ok { "ok " } else { "off" },
            song.file_stem().unwrap_or_default().to_string_lossy(),
            header_bpm,
            detected,
            error * 100.0
        );
    }
    println!("{matched} of {} within 2 %", list.len());
    assert!(matched >= 8, "{matched} of {} within 2 %", list.len());
}
