//! The editor controller: load, navigate and (in later tasks) edit.
//!
//! About me: this controller holds the loaded document with its song view,
//! undo history and load-time change log, plus the navigation state (the
//! current line as a global index across all voices) and the selection. It
//! exists as the plain-Rust core of the editor: every user action lands here
//! as a method, the cxx-qt bridge forwards it, and it is testable without
//! Qt. Line navigation is global - the lines pane numbers all lines of all
//! voices from 1, so moving past the last line of one voice continues into
//! the next voice - and clamps at both ends. While the whole song plays, the
//! playback follow moves the current line to the line being sung within the
//! current voice (`line_at_ms`, `follow_playback`). The loaded song keeps
//! the format facts of the file on disk (`DiskFormat`), which the "On save"
//! section compares with the document after a format upgrade, and the notes
//! marked for review after Create song (task P10-08): every step goes
//! through `LoadedSong::commit`, `undo` and `redo`, so the marks follow the
//! row ops, and Previous / Next marked note select a mark and go to its
//! line; the created song also shows the pitch overlay until another song
//! opens (`pitch_forced`).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use usdx_edit::changes::ChangeLog;
use usdx_edit::{EditError, History, Patch, RowOp};
use usdx_format::bytes::{Terminator, TextEncoding, decode};
use usdx_format::headers::Version;
use usdx_format::rows::{Document, RowId, classify};
use usdx_format::serialize::{dominant_terminator, serialize};
use usdx_format::song::{Line, Song};

use crate::controller::fingerprint::FileFingerprint;
use crate::controller::review_marks::ReviewMarks;

/// The default line padding of the autoplay play range in ms (plan 8.6:
/// 0.3 s, the same padding the Play line button uses); the settings'
/// "Time added before and after a played line" replaces it.
pub const PLAY_PADDING_MS: f64 = 300.0;

/// The format facts of a song file: encoding, BOM and the dominant line
/// ending.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiskFormat {
    pub encoding: TextEncoding,
    pub bom: bool,
    pub ending: Terminator,
}

impl DiskFormat {
    /// of reads the format facts the document writes.
    pub fn of(doc: &Document) -> DiskFormat {
        DiskFormat {
            encoding: doc.file.encoding,
            bom: doc.file.bom,
            ending: dominant_terminator(doc),
        }
    }
}

/// The song a session has loaded: the document, its views, the undo history
/// and the file facts the save service needs.
pub struct LoadedSong {
    pub path: PathBuf,
    pub fingerprint: FileFingerprint,
    pub document: Document,
    pub song: Song,
    pub history: History,
    /// The change log taken at load, compared against the current song for
    /// the anchors export.
    pub changes: ChangeLog,
    /// The song loads read-only when the format version is not editable or
    /// the serializer self-check fails.
    pub read_only: bool,
    /// The format facts of the file as read or last saved.
    pub disk_format: DiskFormat,
    /// The notes marked for review after Create song (task P10-08); they
    /// follow every step `commit`, `undo` and `redo` apply.
    pub marks: ReviewMarks,
    /// Whether the pitch overlay shows for this song whatever the setting
    /// says (Create song; user decision 2026-12-19, "This song only").
    pub pitch_forced: bool,
}

impl LoadedSong {
    /// commit applies a patch as one history step, lets the review marks
    /// follow its row ops and rebuilds the song view; it returns the row
    /// ops for the ids kept elsewhere (the editor's selection).
    pub fn commit(&mut self, patch: Patch) -> Result<Vec<RowOp>, EditError> {
        let ops = patch.ops.clone();
        self.history.commit(&mut self.document, patch)?;
        self.changed(&ops);
        Ok(ops)
    }

    /// undo takes the last step back (the marks follow its inverse) and
    /// returns its label and the row ops it applied.
    pub fn undo(&mut self) -> Option<(String, Vec<RowOp>)> {
        let ops = self.history.next_undo()?.inverse().ops;
        let label = self.history.undo(&mut self.document)?;
        self.changed(&ops);
        Some((label, ops))
    }

    /// redo applies the last undone step again and returns its label and
    /// the row ops it applied.
    pub fn redo(&mut self) -> Option<(String, Vec<RowOp>)> {
        let ops = self.history.next_redo()?.ops.clone();
        let label = self.history.redo(&mut self.document)?;
        self.changed(&ops);
        Some((label, ops))
    }

    /// changed follows one applied step: the marks move with its row ops
    /// and the song view is rebuilt.
    fn changed(&mut self, ops: &[RowOp]) {
        self.marks.follow(ops, &self.document);
        self.song = Song::from_document(&self.document);
    }
}

/// The state of one editing session.
pub struct EditorController {
    /// The loaded session or `None` of the start screen; the editing
    /// methods in controller/editing.rs read and write it.
    pub(crate) loaded: Option<LoadedSong>,
    /// The current line as a global index across all voices.
    current_line: usize,
    /// The selected row ids; the editing methods in controller/editing.rs
    /// read and write it.
    pub(crate) selection: BTreeSet<RowId>,
    /// The anchor of a Shift-extend selection: the last note a click or a
    /// rubber band selected (task P5-04). The selection and the anchor
    /// follow the row ops of every applied step (`follow_rows`).
    pub(crate) anchor: Option<RowId>,
    /// Whether autoplay is on: every line reached is handed to the player
    /// as a padded play range (the Shift+A key, plan 8.6, task P5-06).
    autoplay: bool,
    /// The play range the next bridge refresh hands to the player, set
    /// when autoplay is switched on and whenever the line changes while it
    /// is on. Taken once.
    pending_play_range: Option<(f64, f64)>,
    /// The padding in ms before and after an autoplay range (the
    /// settings' line padding).
    play_padding_ms: f64,
}

impl Default for EditorController {
    fn default() -> Self {
        Self::new()
    }
}

impl EditorController {
    /// new builds the empty controller of the start screen.
    pub fn new() -> EditorController {
        EditorController {
            loaded: None,
            current_line: 0,
            selection: BTreeSet::new(),
            anchor: None,
            autoplay: false,
            pending_play_range: None,
            play_padding_ms: PLAY_PADDING_MS,
        }
    }

    /// open loads the song at `path`. A failure leaves the previously loaded
    /// song in place, so the UI keeps showing what the user had. The failure
    /// texts are the UI_SPEC 6 open-failure texts, verbatim.
    pub fn open(&mut self, path: &Path) -> Result<(), String> {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
        let bytes =
            fs::read(path).map_err(|error| format!("\"{name}\" could not be read: {error}."))?;
        let decoded =
            decode(&bytes).map_err(|error| format!("\"{name}\" could not be read: {error}."))?;
        let document = classify(decoded);
        let song = Song::from_document(&document);
        // Without a usable #BPM the note sheet cannot place notes in time,
        // so the file is refused as not a song (UI_SPEC 6).
        if song.timing.is_none() {
            return Err(format!(
                "\"{name}\" is not an UltraStar song: it has no #BPM header."
            ));
        }
        // The serializer self-check: a file we cannot write back unchanged
        // is shown read-only (UI_SPEC 4.5).
        let round_trip = serialize(&document)
            .map(|written| written == bytes)
            .unwrap_or(false);
        let read_only = !version_is_editable(&song.version) || !round_trip;
        let metadata = fs::metadata(path).ok();
        let fingerprint = FileFingerprint::new(
            metadata.as_ref().map(|meta| meta.len()).unwrap_or(0),
            metadata.and_then(|meta| meta.modified().ok()),
            &bytes,
        );
        let changes = ChangeLog::snapshot(&document, &song);
        let disk_format = DiskFormat::of(&document);
        self.loaded = Some(LoadedSong {
            path: path.to_owned(),
            fingerprint,
            document,
            song,
            history: History::new(),
            changes,
            read_only,
            disk_format,
            marks: ReviewMarks::default(),
            pitch_forced: false,
        });
        self.current_line = 0;
        self.selection.clear();
        self.anchor = None;
        // Autoplay is one remembered value (task P8-03); a new song only
        // plays once a line is reached.
        self.pending_play_range = None;
        Ok(())
    }

    /// is_loaded tells whether a song is open.
    pub fn is_loaded(&self) -> bool {
        self.loaded.is_some()
    }

    /// loaded returns the loaded song.
    pub fn loaded(&self) -> Option<&LoadedSong> {
        self.loaded.as_ref()
    }

    /// loaded_mut returns the loaded song for editing and saving.
    pub fn loaded_mut(&mut self) -> Option<&mut LoadedSong> {
        self.loaded.as_mut()
    }

    /// path returns the path of the loaded song.
    pub fn path(&self) -> Option<&Path> {
        self.loaded.as_ref().map(|loaded| loaded.path.as_path())
    }

    /// line_count counts the lines of all voices; 0 without a loaded song.
    pub fn line_count(&self) -> usize {
        self.loaded
            .as_ref()
            .map(|loaded| {
                loaded
                    .song
                    .voices
                    .iter()
                    .map(|voice| voice.lines.len())
                    .sum()
            })
            .unwrap_or(0)
    }

    /// current_line returns the global line index, counting from 0.
    pub fn current_line(&self) -> usize {
        self.current_line
    }

    /// voice_count counts the voice entries of the loaded song.
    pub fn voice_count(&self) -> usize {
        self.loaded
            .as_ref()
            .map(|loaded| loaded.song.voices.len())
            .unwrap_or(0)
    }

    /// current_voice_index returns the index into the song's voices that owns
    /// the current line.
    pub fn current_voice_index(&self) -> Option<usize> {
        let loaded = self.loaded.as_ref()?;
        let mut offset = 0;
        for (index, voice) in loaded.song.voices.iter().enumerate() {
            if self.current_line < offset + voice.lines.len() {
                return Some(index);
            }
            offset += voice.lines.len();
        }
        None
    }

    /// next_line moves to the following line and clamps at the last one.
    pub fn next_line(&mut self) {
        self.go_to_line(self.current_line + 1);
    }

    /// previous_line moves to the preceding line and clamps at the first one.
    pub fn previous_line(&mut self) {
        self.go_to_line(self.current_line.saturating_sub(1));
    }

    /// go_to_line jumps to a global line index and clamps into range. The
    /// selection keeps across line changes (user decision 2026-11-14);
    /// reaching a different line with autoplay on hands its padded play
    /// range to the player.
    pub fn go_to_line(&mut self, index: usize) {
        let count = self.line_count();
        if count > 0 {
            let next = index.min(count - 1);
            if next != self.current_line {
                self.current_line = next;
                self.arm_autoplay();
            }
        }
    }

    /// line_at_ms returns the global index of the line being sung at `ms`
    /// in the current line's voice: the last line whose first note starts
    /// at or before `ms`. `None` before that voice's first line and without
    /// a song.
    pub fn line_at_ms(&self, ms: f64) -> Option<usize> {
        let loaded = self.loaded.as_ref()?;
        let voice_index = self.current_voice_index()?;
        let offset: usize = loaded.song.voices[..voice_index]
            .iter()
            .map(|voice| voice.lines.len())
            .sum();
        let to_ms = |beat: f64| {
            loaded
                .song
                .timing
                .map(|value| value.beat_to_ms(beat))
                .unwrap_or(beat)
        };
        let mut found = None;
        for (index, line) in loaded.song.voices[voice_index].lines.iter().enumerate() {
            let Some(first) = line
                .notes
                .first()
                .and_then(|id| loaded.song.note(&loaded.document, *id))
            else {
                continue;
            };
            if to_ms(first.start) <= ms {
                found = Some(offset + index);
            } else {
                break;
            }
        }
        found
    }

    /// follow_playback makes the line being sung at `ms` the current line
    /// (user decision 2026-11-15, "Follow line") and tells whether the line
    /// changed. It never arms the autoplay: the player already plays.
    pub fn follow_playback(&mut self, ms: f64) -> bool {
        match self.line_at_ms(ms) {
            Some(index) if index != self.current_line => {
                self.current_line = index;
                true
            }
            _ => false,
        }
    }

    /// autoplay tells whether autoplay is on.
    pub fn autoplay(&self) -> bool {
        self.autoplay
    }

    /// set_autoplay turns autoplay on or off (the Shift+A key). Switching
    /// it on plays the current line at once (user decision 2026-11-14);
    /// switching it off drops a still pending range.
    pub fn set_autoplay(&mut self, on: bool) {
        self.autoplay = on;
        if on {
            self.arm_autoplay();
        } else {
            self.pending_play_range = None;
        }
    }

    /// restore_autoplay sets autoplay from the settings without playing
    /// the current line at once.
    pub fn restore_autoplay(&mut self, on: bool) {
        self.autoplay = on;
        self.pending_play_range = None;
    }

    /// set_play_padding_ms sets the padding before and after an autoplay
    /// range (the settings' line padding).
    pub fn set_play_padding_ms(&mut self, ms: f64) {
        self.play_padding_ms = ms;
    }

    /// take_pending_play_range takes the play range a line change (or the
    /// autoplay switch itself) handed out, or `None`; the bridge emits it
    /// as the autoPlayRange signal for the player.
    pub fn take_pending_play_range(&mut self) -> Option<(f64, f64)> {
        self.pending_play_range.take()
    }

    /// arm_autoplay stores the padded play range of the current line while
    /// autoplay is on.
    fn arm_autoplay(&mut self) {
        if self.autoplay {
            self.pending_play_range = self.line_play_range();
        }
    }

    /// line_play_range computes the padded play range of the current line:
    /// the first note's start to the phrase end (or the last note's end),
    /// each widened by the line padding of the settings.
    fn line_play_range(&self) -> Option<(f64, f64)> {
        let loaded = self.loaded.as_ref()?;
        let to_ms = |beat: f64| {
            loaded
                .song
                .timing
                .map(|value| value.beat_to_ms(beat))
                .unwrap_or(beat)
        };
        let line = self.current_line_data()?;
        let first = loaded.song.note(&loaded.document, *line.notes.first()?)?;
        let end_beat = line
            .end
            .and_then(|id| loaded.song.phrase_end_beat(&loaded.document, id))
            .unwrap_or(first.start + first.length as f64);
        Some((
            to_ms(first.start) - self.play_padding_ms,
            to_ms(end_beat) + self.play_padding_ms,
        ))
    }

    /// read_only tells whether the loaded song may be shown but not changed.
    pub fn read_only(&self) -> bool {
        self.loaded.as_ref().is_some_and(|loaded| loaded.read_only)
    }

    /// is_dirty tells whether the song changed since the load or last save.
    pub fn is_dirty(&self) -> bool {
        self.loaded
            .as_ref()
            .is_some_and(|loaded| loaded.history.is_dirty())
    }

    /// selection returns the selected row ids.
    pub fn selection(&self) -> &BTreeSet<RowId> {
        &self.selection
    }

    /// current_line_data returns the song's line at the global index.
    pub fn current_line_data(&self) -> Option<&Line> {
        self.line_data(self.current_line)
    }

    /// line_data returns the song's line at a global index across all
    /// voices, or `None` past the ends or without a song.
    pub fn line_data(&self, index: usize) -> Option<&Line> {
        let loaded = self.loaded.as_ref()?;
        let mut offset = 0;
        for voice in &loaded.song.voices {
            if let Some(line) = voice.lines.get(index - offset) {
                return Some(line);
            }
            offset += voice.lines.len();
        }
        None
    }
}

impl EditorController {
    /// mark_for_review marks the notes at the borrowed indices (song order)
    /// of the loaded song (Create song, task P10-08).
    pub fn mark_for_review(&mut self, borrowed: &[usize]) {
        if let Some(loaded) = self.loaded.as_mut() {
            loaded.marks = ReviewMarks::from_borrowed(&loaded.document, borrowed);
        }
    }

    /// force_pitch shows the pitch overlay for the loaded song whatever
    /// the setting says, or ends that.
    pub fn force_pitch(&mut self, on: bool) {
        if let Some(loaded) = self.loaded.as_mut() {
            loaded.pitch_forced = on;
        }
    }

    /// pitch_forced tells whether the loaded song shows the pitch overlay
    /// whatever the setting says.
    pub fn pitch_forced(&self) -> bool {
        self.loaded
            .as_ref()
            .is_some_and(|loaded| loaded.pitch_forced)
    }

    /// clear_review_marks removes every mark (Clear marks).
    pub fn clear_review_marks(&mut self) {
        if let Some(loaded) = self.loaded.as_mut() {
            loaded.marks.clear();
        }
    }

    /// review_count is the number of marked notes.
    pub fn review_count(&self) -> usize {
        self.loaded.as_ref().map_or(0, |loaded| loaded.marks.len())
    }

    /// is_marked tells whether a note is marked for review.
    pub fn is_marked(&self, id: RowId) -> bool {
        self.loaded
            .as_ref()
            .is_some_and(|loaded| loaded.marks.contains(id))
    }

    /// line_review_counts counts the marks of every line in the lines
    /// pane's global order.
    pub fn line_review_counts(&self) -> Vec<usize> {
        let Some(loaded) = self.loaded.as_ref() else {
            return Vec::new();
        };
        loaded
            .song
            .voices
            .iter()
            .flat_map(|voice| voice.lines.iter())
            .map(|line| loaded.marks.count_in(line))
            .collect()
    }

    /// has_next_marked tells whether a mark follows the selection.
    pub fn has_next_marked(&self) -> bool {
        self.next_marked().is_some()
    }

    /// has_previous_marked tells whether a mark comes before the selection.
    pub fn has_previous_marked(&self) -> bool {
        self.previous_marked().is_some()
    }

    /// select_next_marked selects the next marked note and goes to its
    /// line; false at the last mark.
    pub fn select_next_marked(&mut self) -> bool {
        let next = self.next_marked();
        self.select_marked(next)
    }

    /// select_previous_marked selects the previous marked note and goes to
    /// its line; false at the first mark.
    pub fn select_previous_marked(&mut self) -> bool {
        let previous = self.previous_marked();
        self.select_marked(previous)
    }

    /// next_marked is the first mark after the last selected note.
    fn next_marked(&self) -> Option<RowId> {
        let loaded = self.loaded.as_ref()?;
        loaded.marks.next_after(self.selection.last().copied())
    }

    /// previous_marked is the last mark before the first selected note.
    fn previous_marked(&self) -> Option<RowId> {
        let loaded = self.loaded.as_ref()?;
        loaded
            .marks
            .previous_before(self.selection.first().copied())
    }

    /// select_marked makes the note the selection and its line current.
    fn select_marked(&mut self, id: Option<RowId>) -> bool {
        let Some(id) = id else {
            return false;
        };
        let line = self.loaded.as_ref().and_then(|loaded| {
            loaded
                .song
                .voices
                .iter()
                .flat_map(|voice| voice.lines.iter())
                .position(|line| line.notes.contains(&id))
        });
        self.selection.clear();
        self.selection.insert(id);
        self.anchor = Some(id);
        if let Some(line) = line {
            self.go_to_line(line);
        }
        true
    }
}

/// version_is_editable tells whether the format version may be edited: the
/// unversioned format and the published 1.x versions are, a major version
/// other than 1 and an unparsable value are shown read-only.
fn version_is_editable(version: &Version) -> bool {
    match version {
        Version::Unversioned => true,
        Version::V(major, _, _) => *major == 1,
        Version::Invalid(_) => false,
    }
}
