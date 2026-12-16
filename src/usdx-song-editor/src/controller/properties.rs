//! The song properties controller (UI_SPEC 4.9, task P8-02).
//!
//! About me: this module builds what the Song properties page shows and
//! applies its edits. The view holds the form values of the Song, Timing and
//! Media tags, the media files missing from the song folder, the length of
//! one beat, the other header tags (kept as they are), the checks list (the
//! validator's issues, a row issue prefixed with its line, then one entry per
//! run of unhealthy lines of the line health) and the facts of the "On save"
//! section (backup name, encoding, BOM, line ending, whether these are the
//! ones read from disk, changed rows), and the format upgrade's view for the
//! UPGRADE section and the upgrade dialog (controller/upgrade.rs). The
//! edits set or remove one tag as one undo step, check the number tags,
//! change the tempo with or without keeping the note times and set #GAP to
//! the playhead. It exists so the page stays a thin view over testable Rust.

use std::fs;
use std::path::Path;

use usdx_edit::upgrade::{encoding_name, terminator_name};
use usdx_edit::{EditError, header_ops};
use usdx_format::headers::parse_decimal;
use usdx_format::rows::{RowId, RowKind};
use usdx_format::serialize::dominant_terminator;
use usdx_format::validate::{Severity, validate};

use crate::controller::editor::{DiskFormat, EditorController, LoadedSong};
use crate::controller::line_health::LineMark;
use crate::controller::line_text::json_string;
use crate::controller::upgrade::{UpgradeView, upgrade_json, upgrade_view};

/// The tags of the form in the page's order: Song, Timing, Media.
pub const FORM_TAGS: [&str; 12] = [
    "ARTIST",
    "TITLE",
    "LANGUAGE",
    "GENRE",
    "BPM",
    "GAP",
    "START",
    "END",
    "MP3",
    "AUDIO",
    "VOCALS",
    "INSTRUMENTAL",
];

/// The tags that name a file in the song folder.
const MEDIA_TAGS: [&str; 4] = ["MP3", "AUDIO", "VOCALS", "INSTRUMENTAL"];

/// The number tags a plain edit accepts as format decimals; #BPM has its
/// own edit because it asks about the note times first.
const NUMBER_TAGS: [&str; 3] = ["GAP", "START", "END"];

/// The level of a check, shown as an Information, Warning or Error message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckLevel {
    Info,
    Warning,
    Error,
}

impl CheckLevel {
    /// code is the number the page reads: 0 Information, 1 Warning, 2 Error.
    fn code(self) -> i32 {
        match self {
            CheckLevel::Info => 0,
            CheckLevel::Warning => 1,
            CheckLevel::Error => 2,
        }
    }
}

/// One entry of the checks list; `line` is the global line a click jumps to.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub level: CheckLevel,
    pub text: String,
    pub line: Option<usize>,
}

/// The facts of the "On save" section: the save writes the file back in its
/// own encoding, BOM and line endings, after a backup once per session.
/// `as_read` tells whether these are the facts of the file on disk; a
/// format upgrade changes them.
#[derive(Clone, Debug, PartialEq)]
pub struct OnSave {
    pub backup: String,
    pub encoding: String,
    pub bom: bool,
    pub line_ending: String,
    pub as_read: bool,
    pub changed_rows: usize,
    pub file_lines: usize,
}

/// Everything the Song properties page shows.
#[derive(Clone, Debug, PartialEq)]
pub struct PropertiesView {
    /// The form tags with their values, empty when absent.
    pub values: Vec<(&'static str, String)>,
    /// The media tags whose file is not in the song folder.
    pub missing: Vec<&'static str>,
    /// The length of one beat in ms, `None` without a usable #BPM.
    pub beat_ms: Option<f64>,
    /// The other header tags in file order, as "#KEY".
    pub other_tags: Vec<String>,
    pub checks: Vec<Check>,
    pub on_save: OnSave,
    pub upgrade: UpgradeView,
}

/// properties_view builds the page's view of the loaded song; `marks` is the
/// line health in the lines pane's global order.
pub fn properties_view(loaded: &LoadedSong, marks: &[LineMark]) -> PropertiesView {
    let doc = &loaded.document;
    let song = &loaded.song;
    let folder = loaded.path.parent();
    let values = FORM_TAGS
        .iter()
        .map(|tag| (*tag, song.headers.get(tag).unwrap_or("").to_owned()))
        .collect();
    let missing = folder.map_or_else(Vec::new, |folder| {
        MEDIA_TAGS
            .iter()
            .copied()
            .filter(|tag| {
                song.headers
                    .get(tag)
                    .is_some_and(|name| !file_in_folder(folder, name))
            })
            .collect()
    });
    let mut other_tags: Vec<String> = Vec::new();
    for row in &doc.rows {
        if let RowKind::Header { key, .. } = &row.kind {
            let tag = format!("#{}", key.to_uppercase());
            if !FORM_TAGS.contains(&&tag[1..]) && !other_tags.contains(&tag) {
                other_tags.push(tag);
            }
        }
    }
    let mut checks = validator_checks(loaded, folder);
    checks.extend(health_checks(marks));
    PropertiesView {
        values,
        missing,
        beat_ms: song.timing.map(|timing| 15000.0 / timing.bpm),
        other_tags,
        checks,
        on_save: on_save(loaded),
        upgrade: upgrade_view(loaded),
    }
}

/// file_in_folder tells whether the folder holds the named file, ignoring
/// the letter case (the checks name a case mismatch on their own).
fn file_in_folder(folder: &Path, name: &str) -> bool {
    if folder.join(name).exists() {
        return true;
    }
    let wanted = name.to_lowercase();
    fs::read_dir(folder).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|entry| entry.file_name().to_string_lossy().to_lowercase() == wanted)
    })
}

/// validator_checks turns the validator's issues into checks; an issue with
/// a row names the line that row belongs to.
fn validator_checks(loaded: &LoadedSong, folder: Option<&Path>) -> Vec<Check> {
    // The first note row of every line, with the line's global index.
    let mut starts: Vec<(RowId, usize)> = Vec::new();
    let mut global = 0usize;
    for voice in &loaded.song.voices {
        for line in &voice.lines {
            if let Some(first) = line.notes.first() {
                starts.push((*first, global));
            }
            global += 1;
        }
    }
    validate(&loaded.document, &loaded.song, folder)
        .into_iter()
        .map(|issue| {
            let level = match issue.severity {
                Severity::Info => CheckLevel::Info,
                Severity::Warning => CheckLevel::Warning,
                Severity::Error => CheckLevel::Error,
            };
            let line = issue.row.and_then(|row| {
                starts
                    .iter()
                    .filter(|(first, _)| *first <= row)
                    .max_by_key(|(first, _)| *first)
                    .map(|(_, line)| *line)
            });
            let text = match line {
                Some(line) => format!("Line {}: {}", line + 1, issue.message),
                None => issue.message,
            };
            Check { level, text, line }
        })
        .collect()
}

/// health_checks makes one check per run of neighbouring lines with the
/// same unhealthy verdict, named after the run's first line.
fn health_checks(marks: &[LineMark]) -> Vec<Check> {
    let mut checks = Vec::new();
    let mut index = 0usize;
    while index < marks.len() {
        let mark = &marks[index];
        if mark.health == 0 {
            index += 1;
            continue;
        }
        let mut last = index;
        while last + 1 < marks.len() && marks[last + 1].health == mark.health {
            last += 1;
        }
        let lines = if last == index {
            format!("Line {}", index + 1)
        } else {
            format!("Lines {}-{}", index + 1, last + 1)
        };
        checks.push(Check {
            level: if mark.health >= 2 {
                CheckLevel::Error
            } else {
                CheckLevel::Warning
            },
            text: format!("{lines}: {}", mark.reason),
            line: Some(index),
        });
        index = last + 1;
    }
    checks
}

/// on_save gathers the facts of the "On save" section.
fn on_save(loaded: &LoadedSong) -> OnSave {
    let doc = &loaded.document;
    let mut backup = loaded
        .path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    backup.push_str(".bak");
    OnSave {
        backup,
        encoding: encoding_name(doc.file.encoding).to_owned(),
        bom: doc.file.bom,
        line_ending: terminator_name(dominant_terminator(doc)).to_owned(),
        as_read: DiskFormat::of(doc) == loaded.disk_format,
        changed_rows: doc.rows.iter().filter(|row| row.dirty).count(),
        file_lines: doc.rows.len() + doc.trailing.len(),
    }
}

/// properties_json writes the view as the JSON object the page reads:
/// values (tag to value), missing, beatMs (null without timing), otherTags,
/// checks (level 0-2, text, line or -1), onSave (backup, encoding, bom,
/// lineEnding, asRead, changedRows, fileLines) and upgrade (the object of
/// `upgrade_json`).
pub fn properties_json(view: &PropertiesView) -> String {
    let values: Vec<String> = view
        .values
        .iter()
        .map(|(tag, value)| format!("{}:{}", json_string(tag), json_string(value)))
        .collect();
    let strings = |items: &mut dyn Iterator<Item = &str>| -> String {
        items.map(json_string).collect::<Vec<_>>().join(",")
    };
    let checks: Vec<String> = view
        .checks
        .iter()
        .map(|check| {
            format!(
                "{{\"level\":{},\"text\":{},\"line\":{}}}",
                check.level.code(),
                json_string(&check.text),
                check.line.map_or(-1, |line| line as i64)
            )
        })
        .collect();
    let save = &view.on_save;
    format!(
        concat!(
            "{{\"values\":{{{}}},\"missing\":[{}],\"beatMs\":{},\"otherTags\":[{}],",
            "\"checks\":[{}],\"onSave\":{{\"backup\":{},\"encoding\":{},\"bom\":{},",
            "\"lineEnding\":{},\"asRead\":{},\"changedRows\":{},\"fileLines\":{}}},",
            "\"upgrade\":{}}}"
        ),
        values.join(","),
        strings(&mut view.missing.iter().copied()),
        view.beat_ms
            .map_or_else(|| String::from("null"), |ms| format!("{ms}")),
        strings(&mut view.other_tags.iter().map(String::as_str)),
        checks.join(","),
        json_string(&save.backup),
        json_string(&save.encoding),
        save.bom,
        json_string(&save.line_ending),
        save.as_read,
        save.changed_rows,
        save.file_lines,
        upgrade_json(&view.upgrade),
    )
}

impl EditorController {
    /// loaded_for_edit returns the loaded song or a stale-patch error.
    fn loaded_for_edit(&self) -> Result<&LoadedSong, EditError> {
        self.loaded
            .as_ref()
            .ok_or(EditError::StalePatch("no song is loaded"))
    }

    /// set_property sets a form tag to the trimmed value as one undo step;
    /// an empty value removes the tag. The number tags take format decimals
    /// only; #BPM goes through `set_bpm_text`. Returns whether the song
    /// changed (an unchanged value adds no step).
    pub fn set_property(&mut self, tag: &str, value: &str) -> Result<bool, EditError> {
        let tag = tag.to_uppercase();
        if !FORM_TAGS.contains(&tag.as_str()) || tag == "BPM" {
            return Err(EditError::InvalidHeaderValue);
        }
        let value = value.trim();
        if NUMBER_TAGS.contains(&tag.as_str())
            && !value.is_empty()
            && parse_decimal(value).is_none()
        {
            return Err(EditError::InvalidHeaderValue);
        }
        let loaded = self.loaded_for_edit()?;
        if loaded.song.headers.get(&tag).unwrap_or("") == value {
            return Ok(false);
        }
        let patch = if value.is_empty() {
            header_ops::remove_header(&loaded.document, &tag)?
        } else {
            header_ops::set_header(&loaded.document, &tag, value)?
        };
        self.commit(patch)?;
        Ok(true)
    }

    /// set_bpm_text sets #BPM from the typed text as one undo step: with
    /// `keep_times` the notes stay at their audio time, without it only the
    /// tempo changes. The value must be a format decimal above 0; the same
    /// tempo changes nothing.
    pub fn set_bpm_text(&mut self, value: &str, keep_times: bool) -> Result<bool, EditError> {
        let bpm = parse_decimal(value.trim())
            .filter(|bpm| *bpm > 0.0)
            .ok_or(EditError::InvalidHeaderValue)?;
        let loaded = self.loaded_for_edit()?;
        if loaded.song.timing.is_some_and(|timing| timing.bpm == bpm) {
            return Ok(false);
        }
        let patch = header_ops::set_bpm(&loaded.document, bpm, keep_times)?;
        self.commit(patch)?;
        Ok(true)
    }

    /// set_gap_to_ms sets #GAP to the time in whole ms (the "Set to
    /// playhead" button) as one undo step; the same #GAP changes nothing.
    pub fn set_gap_to_ms(&mut self, ms: f64) -> Result<bool, EditError> {
        if !ms.is_finite() || ms < 0.0 {
            return Err(EditError::InvalidHeaderValue);
        }
        let gap = ms.round();
        let loaded = self.loaded_for_edit()?;
        let current = loaded.song.headers.get("GAP").and_then(parse_decimal);
        if current == Some(gap) {
            return Ok(false);
        }
        let patch = header_ops::set_gap_ms(&loaded.document, gap)?;
        self.commit(patch)?;
        Ok(true)
    }
}
