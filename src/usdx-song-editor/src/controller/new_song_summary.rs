//! About me: the Create step's summary of the new-song page (plan section
//! 8.9, UI_SPEC 4.13 step 6, task P10-07), worded from a dry build of the
//! draft: the song card (name; language, lines, notes and the tapped span;
//! #BPM with one beat's length; #GAP from the first tap), the pitch card
//! (where the pitch comes from and, once the detection is done, how many
//! notes got a detected pitch and how many borrowed one) and the files card
//! (the new folder, the file counts and the total size in SI units, user
//! decision 2026-12-19). It also words the waiting line and the error of a
//! failed Create. Plain Rust; nothing here writes to disk.

use std::fs;
use std::path::Path;

use usdx_edit::new_song::{bpm_text, grid_bpm};

use super::new_song::{CreateError, MediaKind, NewSongDraft};
use super::new_song_view::display_path;

/// The pitch card's shares, once the detection is done.
#[derive(Clone, Debug, PartialEq)]
pub struct PitchShares {
    pub detected: usize,
    pub borrowed: usize,
    pub detected_text: String,
    pub borrowed_text: String,
}

/// The texts of the Create step.
#[derive(Clone, Debug, PartialEq)]
pub struct CreateSummary {
    pub name: String,
    pub info: String,
    pub bpm: String,
    pub gap: String,
    pub pitch_source: String,
    pub pitch: Option<PitchShares>,
    pub folder: String,
    pub files: String,
}

/// create_summary words the Create step; None while the song cannot be
/// built (a step before is not complete).
pub fn create_summary(draft: &NewSongDraft, home: Option<&Path>) -> Option<CreateSummary> {
    let built = draft.build().ok()?;
    let taps = draft.taps();
    let first = taps.first()?;
    let last = taps.last()?;
    let lines = draft.syllables().len();
    let notes = draft.syllable_count();
    let mut info = Vec::new();
    if !draft.language.trim().is_empty() {
        info.push(draft.language.trim().to_owned());
    }
    info.push(counted(lines, "line", "lines"));
    info.push(counted(notes, "note", "notes"));
    info.push(format!(
        "{} to {}",
        hundredths_time(first.down_ms),
        hundredths_time(last.up_ms)
    ));
    let bpm = grid_bpm(draft.tempo.unwrap_or_default(), draft.grid);
    let written: f64 = bpm_text(bpm).parse().unwrap_or(bpm);
    let source = if draft.media(MediaKind::Vocals).is_some() {
        "the vocals track"
    } else {
        "the song audio"
    };
    let pitch = draft.pitch_done().then(|| {
        let detected = built.detected;
        let borrowed = built.borrowed.len();
        PitchShares {
            detected,
            borrowed,
            detected_text: format!(
                "{}: the median detected pitch under the note",
                counted(detected, "note", "notes")
            ),
            borrowed_text: format!(
                "{}: no pitch detected under {}, the pitch of the note before; marked for review in the editor",
                counted(borrowed, "note", "notes"),
                if borrowed == 1 { "it" } else { "them" }
            ),
        }
    });
    let plan = draft.file_plan().ok()?;
    let copied: Vec<_> = plan
        .iter()
        .filter_map(|file| file.source.as_ref())
        .collect();
    let size: u64 = copied
        .iter()
        .map(|source| fs::metadata(source).map(|meta| meta.len()).unwrap_or(0))
        .sum::<u64>()
        + built.bytes.len() as u64;
    let folder = draft
        .target_folder()
        .map(|folder| format!("{}/", display_path(&folder, home)))
        .unwrap_or_default();
    Some(CreateSummary {
        name: format!("{} - {}", draft.artist.trim(), draft.title.trim()),
        info: info.join(" · "),
        bpm: format!(
            "{} (one beat = {:.1} ms)",
            bpm_text(bpm),
            (15000.0 / written * 10.0).round() / 10.0
        ),
        gap: format!("{} ms (the first tap)", first.down_ms.round().max(0.0)),
        pitch_source: format!("From the detected pitch of {source}"),
        pitch,
        folder,
        files: format!(
            "1 new song file (format 1.1.0, UTF-8, LF) and {}, {}",
            counted(copied.len(), "copied file", "copied files"),
            size_text(size)
        ),
    })
}

/// pitch_waiting_text is the pitch card's line while the detection runs.
pub fn pitch_waiting_text(fraction: f64) -> String {
    format!(
        "Waiting for the pitch detection… {} %",
        (fraction.clamp(0.0, 1.0) * 100.0).floor()
    )
}

/// size_text writes a size in SI units with one decimal: kB below 1 MB,
/// MB below 1 GB, else GB.
pub fn size_text(bytes: u64) -> String {
    let bytes = bytes as f64;
    if bytes < 1e6 {
        format!("{:.1} kB", floor_tenth(bytes / 1e3))
    } else if bytes < 1e9 {
        format!("{:.1} MB", floor_tenth(bytes / 1e6))
    } else {
        format!("{:.1} GB", floor_tenth(bytes / 1e9))
    }
}

/// create_error_text is the Error message of a failed Create.
pub fn create_error_text(error: &CreateError) -> String {
    format!("Could not create the song: {error}. Nothing was written; your input is still here.")
}

/// counted writes a count with its noun.
fn counted(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {many}")
    }
}

/// floor_tenth cuts a value to its tenths, so a size never reads larger
/// than it is (999 949 bytes stay "999.9 kB").
fn floor_tenth(value: f64) -> f64 {
    (value * 10.0).floor() / 10.0
}

/// hundredths_time writes a time to the hundredth of a second ("0:12.48").
fn hundredths_time(ms: f64) -> String {
    let hundredths = (ms.max(0.0) / 10.0).round() as i64;
    format!(
        "{}:{:02}.{:02}",
        hundredths / 6000,
        (hundredths / 100) % 60,
        hundredths % 100
    )
}
