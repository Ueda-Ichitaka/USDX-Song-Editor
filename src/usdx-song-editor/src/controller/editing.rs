//! The mouse-editing controller: selection and drag commits (plan 8.3,
//! 8.4, task P5-04), the note actions (P5-05) and the keyboard navigation
//! (P5-06).
//!
//! About me: this module holds the selection commands the note sheet's
//! delegates call (click selects, Ctrl adds, Shift extends from the anchor
//! to the click, the rubber band selects every note intersecting the band)
//! and the drag commits (move the selection, shift the following notes,
//! resize an edge), each as exactly one history step so one drag undoes as
//! one step. The pure snapping functions place a dragged note edge onto a
//! neighbour's edge when the edge lands within 8 px of it (Alt turns the
//! snapping off); they exist so the ghost preview and the committed delta
//! agree, and because the notes sit on integer beats the rounding of the
//! committed delta happens after the snap. It also holds the note actions
//! (insert, delete, split, merge, type keys, text, phrase ends,
//! transposition) and the Left/Right note navigation with the whole-line
//! state (Left at the first note selects the whole line; the steps stay in
//! the line). The methods live on the EditorController because they own
//! its selection and history state; the selection and the anchor follow
//! the row ops of every applied step, so they stay on the same notes.

use usdx_edit::ops;
use usdx_edit::patch::{RowOp, follow_row};
use usdx_edit::{EditError, Patch};
use usdx_format::rows::{RowId, RowKind};
use usdx_format::song::Song;

use crate::controller::editor::{EditorController, LoadedSong};
use crate::controller::notes::PITCH_C4_MIDI;

/// How a click on a note changes the selection (plan 8.4: a click selects,
/// Ctrl adds, Shift extends in time).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionMode {
    /// The clicked note becomes the whole selection.
    Set,
    /// The clicked note joins the selection.
    Add,
    /// The notes between the anchor (the last selected note) and the
    /// clicked note join the selection, in row order. Without an anchor
    /// the clicked note becomes the whole selection.
    Extend,
}

/// The edge of a note a drag or resize works on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    /// The note's start beat.
    Start,
    /// The note's end beat (start + length).
    End,
}

/// The snap threshold in pixels (user decision 2026-11-14): a dragged edge
/// that lands within this distance of a neighbour edge snaps onto it.
const SNAP_PX: f64 = 8.0;

/// snapped_move rounds a body-drag delta into committed whole beats and,
/// when snapping is on, places the note's start edge onto the previous
/// note's end or its end edge onto the next note's start, whichever edge
/// lands closer to its neighbour edge. The pitch delta passes through. An
/// unknown id rounds plainly.
pub fn snapped_move(
    doc: &usdx_format::rows::Document,
    song: &Song,
    id: RowId,
    d_beat: f64,
    d_pitch: i64,
    snap: bool,
    px_per_beat: f64,
) -> (i64, i64) {
    let Some((index, start, length)) = note_data(doc, song, id) else {
        return (d_beat.round() as i64, d_pitch);
    };
    let threshold = SNAP_PX / px_per_beat;
    // Each candidate names the committed delta that would place one edge
    // exactly onto its neighbour edge: the start edge onto the previous
    // note's end, the end edge onto the next note's start. A candidate
    // fires when the dragged edge lands within the threshold of that
    // neighbour edge, and the closer one wins (ties go to the start,
    // evaluated first).
    let start_candidate = index
        .checked_sub(1)
        .and_then(|previous| doc.rows.get(previous))
        .and_then(|row| song.note(doc, row.id))
        .map(|note| note.start + note.length as f64 - start)
        .map(|adjustment| ((d_beat - adjustment).abs(), adjustment as i64));
    let end_candidate = doc
        .rows
        .get(index + 1)
        .and_then(|row| song.note(doc, row.id))
        .map(|note| note.start - start - length as f64)
        .map(|adjustment| ((d_beat - adjustment).abs(), adjustment as i64));
    let mut best: Option<(f64, i64)> = None;
    if snap {
        for (distance, adjustment) in [start_candidate, end_candidate].into_iter().flatten() {
            if distance <= threshold
                && best.is_none_or(|(best_distance, _)| distance < best_distance)
            {
                best = Some((distance, adjustment));
            }
        }
    }
    let committed = best.map_or_else(|| d_beat.round() as i64, |(_, adjustment)| adjustment);
    (committed, d_pitch)
}

/// snapped_resize rounds an edge-drag delta into committed whole beats
/// and, when snapping is on, places the resized edge onto the neighbour
/// edge (the start edge onto the previous note's end, the end edge onto
/// the next note's start). An unknown id rounds plainly.
pub fn snapped_resize(
    doc: &usdx_format::rows::Document,
    song: &Song,
    id: RowId,
    edge: Edge,
    d_beat: f64,
    snap: bool,
    px_per_beat: f64,
) -> i64 {
    let Some((index, start, length)) = note_data(doc, song, id) else {
        return d_beat.round() as i64;
    };
    let threshold = SNAP_PX / px_per_beat;
    let (edge_position, target) = match edge {
        Edge::Start => {
            let target = index
                .checked_sub(1)
                .and_then(|previous| doc.rows.get(previous))
                .and_then(|row| song.note(doc, row.id))
                .map(|note| note.start + note.length as f64);
            (start + d_beat, target)
        }
        Edge::End => {
            let target = doc
                .rows
                .get(index + 1)
                .and_then(|row| song.note(doc, row.id))
                .map(|note| note.start);
            (start + length as f64 + d_beat, target)
        }
    };
    if snap
        && let Some(target) = target
        && (edge_position - target).abs() <= threshold
    {
        // The committed delta places the edge exactly onto the neighbour.
        return (target - edge_position + d_beat).round() as i64;
    }
    d_beat.round() as i64
}

/// note_data locates a note: its document index, absolute start and
/// length, or `None` when the id is unknown or not a note.
fn note_data(
    doc: &usdx_format::rows::Document,
    song: &Song,
    id: RowId,
) -> Option<(usize, f64, i64)> {
    let note = song.note(doc, id)?;
    Some((id.0 as usize, note.start, note.length))
}

impl EditorController {
    /// select_note applies one click's selection change (plan 8.4).
    pub fn select_note(&mut self, id: RowId, mode: SelectionMode) {
        match mode {
            SelectionMode::Set => {
                self.selection.clear();
                self.selection.insert(id);
                self.anchor = Some(id);
            }
            SelectionMode::Add => {
                self.selection.insert(id);
                self.anchor = Some(id);
            }
            SelectionMode::Extend => match self.anchor {
                Some(anchor) => self.extend_between(anchor, id),
                None => {
                    self.selection.clear();
                    self.selection.insert(id);
                    self.anchor = Some(id);
                }
            },
        }
    }

    /// clear_selection empties the selection and drops the anchor.
    pub fn clear_selection(&mut self) {
        self.selection.clear();
        self.anchor = None;
    }

    /// select_range replaces the selection with every note intersecting
    /// the band rectangle (plan 8.4, user decision 2026-11-14): the band
    /// covers beats and MIDI pitches, the bounds may arrive swapped. The
    /// anchor moves to the last selected note in row order, so a
    /// Shift+click extends from the band.
    pub fn select_range(
        &mut self,
        start_beat: f64,
        end_beat: f64,
        low_pitch: i32,
        high_pitch: i32,
    ) {
        self.selection.clear();
        self.anchor = None;
        let Some(loaded) = self.loaded.as_ref() else {
            return;
        };
        let (from_beat, to_beat) = ordered(start_beat, end_beat);
        let (from_pitch, to_pitch) = ordered(low_pitch as f64, high_pitch as f64);
        for row in &loaded.document.rows {
            let RowKind::Note(_) = &row.kind else {
                continue;
            };
            let Some(note) = loaded.song.note(&loaded.document, row.id) else {
                continue;
            };
            let midi = note.pitch as i32 + PITCH_C4_MIDI;
            let overlaps = note.start < to_beat
                && note.start + note.length as f64 > from_beat
                && midi as f64 >= from_pitch
                && midi as f64 <= to_pitch;
            if overlaps {
                self.selection.insert(row.id);
            }
        }
        self.anchor = self.selection.last().copied();
    }

    /// extend_between selects the note rows between the anchor and the
    /// clicked note, inclusive, in row order (row order is time order
    /// within a voice, user decision 2026-11-14).
    fn extend_between(&mut self, anchor: RowId, clicked: RowId) {
        let Some(loaded) = self.loaded.as_ref() else {
            return;
        };
        let (from, to) = if anchor <= clicked {
            (anchor, clicked)
        } else {
            (clicked, anchor)
        };
        self.selection.clear();
        for row in &loaded.document.rows[from.0 as usize..=to.0 as usize] {
            if matches!(row.kind, RowKind::Note(_)) {
                self.selection.insert(row.id);
            }
        }
        self.anchor = Some(clicked);
    }

    /// move_selection moves every selected note by the committed drag
    /// deltas (plan 8.4: one undo step per drag). An empty selection is a
    /// no-op; a refused move changes nothing.
    pub fn move_selection(&mut self, d_beat: i64, d_pitch: i64) -> Result<(), EditError> {
        if self.selection.is_empty() {
            return Ok(());
        }
        let ids: Vec<RowId> = self.selection.iter().copied().collect();
        let patch = {
            let loaded = self.require_loaded()?;
            ops::move_notes(&loaded.document, &loaded.song, &ids, d_beat, d_pitch)?
        };
        self.commit(patch)
    }

    /// move_selection_and_following shifts the selected notes and every
    /// later note and phrase end of their voice as a block (the Ctrl+Shift
    /// arrow keys and the block semantics of plan 8.4).
    pub fn move_selection_and_following(&mut self, d_beat: i64) -> Result<(), EditError> {
        if self.selection.is_empty() {
            return Ok(());
        }
        let ids: Vec<RowId> = self.selection.iter().copied().collect();
        let patch = {
            let loaded = self.require_loaded()?;
            ops::move_notes_and_following(&loaded.document, &loaded.song, &ids, d_beat)?
        };
        self.commit(patch)
    }

    /// resize_note moves one note's edge by the committed drag delta
    /// (plan 8.4: at least 1 beat, enforced by the operation).
    pub fn resize_note(&mut self, id: RowId, edge: Edge, d_beat: i64) -> Result<(), EditError> {
        let patch = {
            let loaded = self.require_loaded()?;
            match edge {
                Edge::Start => ops::resize_start(&loaded.document, &loaded.song, id, d_beat)?,
                Edge::End => ops::resize_end(&loaded.document, &loaded.song, id, d_beat)?,
            }
        };
        self.commit(patch)
    }

    /// undo takes the last edit step back, moves the review marks and the
    /// selection and rebuilds the song view.
    pub fn undo(&mut self) -> Option<String> {
        let (label, ops) = self.loaded.as_mut()?.undo()?;
        self.follow_rows(&ops);
        Some(label)
    }

    /// redo re-applies the last undone edit step, moves the review marks
    /// and the selection and rebuilds the song view.
    pub fn redo(&mut self) -> Option<String> {
        let (label, ops) = self.loaded.as_mut()?.redo()?;
        self.follow_rows(&ops);
        Some(label)
    }

    /// commit applies a built patch as one history step, moves the review
    /// marks and the selection and rebuilds the song view, so the lines,
    /// notes and times follow the edit.
    pub(crate) fn commit(&mut self, patch: Patch) -> Result<(), EditError> {
        let Some(loaded) = self.loaded.as_mut() else {
            return Ok(());
        };
        let ops = loaded.commit(patch)?;
        self.follow_rows(&ops);
        Ok(())
    }

    /// follow_rows moves the selection and the anchor through the row ops
    /// of an applied step (user decision 2026-12-22, "Follow row ops"): a
    /// selected row that the step removed, or that is no longer a note,
    /// leaves the selection, and such an anchor drops.
    pub fn follow_rows(&mut self, ops: &[RowOp]) {
        let Some(loaded) = self.loaded.as_ref() else {
            return;
        };
        let is_note = |id: &RowId| {
            matches!(
                loaded.document.rows.get(id.0 as usize).map(|row| &row.kind),
                Some(RowKind::Note(_))
            )
        };
        self.selection = std::mem::take(&mut self.selection)
            .into_iter()
            .filter_map(|id| follow_row(id, ops))
            .filter(is_note)
            .collect();
        self.anchor = self
            .anchor
            .and_then(|id| follow_row(id, ops))
            .filter(is_note);
    }

    /// require_loaded returns the loaded song or a stale-patch error, so
    /// the edit methods can use `?` without unwrapping.
    fn require_loaded(&self) -> Result<&LoadedSong, EditError> {
        self.loaded
            .as_ref()
            .ok_or(EditError::StalePatch("no song is loaded"))
    }

    /// insert_note_after inserts one note after the last selected note, or
    /// after the last note of the current line without a selection (the
    /// Insert key, user decision 2026-11-14): it inherits the length and
    /// the pitch of its predecessor, starts at the predecessor's end and
    /// carries the default text "~". The new note becomes the selection,
    /// so pressing Insert again chains notes.
    pub fn insert_note_after(&mut self) -> Result<(), EditError> {
        let (after, start, length, pitch) = {
            let loaded = self.require_loaded()?;
            let predecessor = match self.selection.last() {
                Some(id) => *id,
                None => current_line_last_note(loaded, self.current_line())?,
            };
            let note = loaded
                .song
                .note(&loaded.document, predecessor)
                .ok_or(EditError::UnknownRow(predecessor))?;
            (
                Some(predecessor),
                note.start + note.length as f64,
                note.length,
                note.pitch,
            )
        };
        let patch = {
            let loaded = self.require_loaded()?;
            ops::insert_note(
                &loaded.document,
                &loaded.song,
                after,
                start.round() as i64,
                length,
                pitch,
                None,
            )?
        };
        self.commit(patch)?;
        // The inserted row sits one after the predecessor, which keeps its
        // id. The new note becomes the whole selection, so pressing Insert
        // again chains notes.
        if let Some(predecessor) = after {
            let inserted = RowId(predecessor.0 + 1);
            self.selection.clear();
            self.selection.insert(inserted);
            self.anchor = Some(inserted);
        }
        Ok(())
    }

    /// insert_note_at inserts a note at the beat with the length and the
    /// pitch (USDX-relative) into the current line's voice: the add-note
    /// gestures of the sheet (Shift+drag on empty space and the Add note
    /// button, round R-07, user decision 2026-11-18). The note joins the
    /// first line of the voice whose phrase end lies after the beat (the
    /// last line when none does) and follows the line's last note starting
    /// at or before the beat, or goes right before the line's first note.
    /// It carries the default text "~", becomes the selection and makes its
    /// line current; one undo step ("Insert note").
    pub fn insert_note_at(&mut self, beat: i64, length: i64, pitch: i64) -> Result<(), EditError> {
        let (after, global_line) = {
            let loaded = self.require_loaded()?;
            insertion_point(loaded, self.current_line(), beat as f64)?
        };
        let patch = {
            let loaded = self.require_loaded()?;
            ops::insert_note(
                &loaded.document,
                &loaded.song,
                Some(after),
                beat,
                length,
                pitch,
                None,
            )?
        };
        self.commit(patch)?;
        let inserted = RowId(after.0 + 1);
        self.go_to_line(global_line);
        self.selection.clear();
        self.selection.insert(inserted);
        self.anchor = Some(inserted);
        Ok(())
    }

    /// delete_selection removes every selected note (the Delete key);
    /// a phrase end whose line loses all its notes goes away too. The
    /// selection empties because its ids no longer name notes.
    pub fn delete_selection(&mut self) -> Result<(), EditError> {
        if self.selection.is_empty() {
            return Ok(());
        }
        let ids: Vec<RowId> = self.selection.iter().copied().collect();
        let patch = {
            let loaded = self.require_loaded()?;
            ops::delete_notes(&loaded.document, &loaded.song, &ids)?
        };
        self.commit(patch)?;
        self.selection.clear();
        self.anchor = None;
        Ok(())
    }

    /// split_selection_at splits the single selected note at the beat
    /// (the S key at the playhead). With no note or several selected it is
    /// a no-op; a beat outside the note is refused by the operation.
    pub fn split_selection_at(&mut self, at_beat: i64) -> Result<(), EditError> {
        let Some(id) = self.single_selection() else {
            return Ok(());
        };
        let patch = {
            let loaded = self.require_loaded()?;
            ops::split_note(&loaded.document, &loaded.song, id, at_beat)?
        };
        self.commit(patch)
    }

    /// merge_selection_with_next joins the single selected note with the
    /// note after it (the M key). With no note or several selected it is a
    /// no-op; a phrase end between the notes is refused by the operation.
    pub fn merge_selection_with_next(&mut self) -> Result<(), EditError> {
        let Some(id) = self.single_selection() else {
            return Ok(());
        };
        let patch = {
            let loaded = self.require_loaded()?;
            ops::merge_with_next(&loaded.document, &loaded.song, id)?
        };
        self.commit(patch)
    }

    /// set_selection_type sets the type of every selected note (the N, R
    /// and Shift+R keys and the inspector's type buttons). The code is one
    /// of the type characters `:`, `*`, `R`, `G`; the freestyle key uses
    /// `toggle_freestyle_selection` instead (it toggles).
    pub fn set_selection_type(&mut self, code: char) -> Result<(), EditError> {
        let Some(note_type) = type_of_code(code) else {
            return Ok(());
        };
        if self.selection.is_empty() {
            return Ok(());
        }
        let ids: Vec<RowId> = self.selection.iter().copied().collect();
        let patch = {
            let loaded = self.require_loaded()?;
            ops::set_type(&loaded.document, &loaded.song, &ids, note_type)?
        };
        self.commit(patch)
    }

    /// toggle_freestyle_selection turns every selected note freestyle, or
    /// every one of them back to normal when all are freestyle already
    /// (the F key, the Factory behaviour of the operation).
    pub fn toggle_freestyle_selection(&mut self) -> Result<(), EditError> {
        if self.selection.is_empty() {
            return Ok(());
        }
        let ids: Vec<RowId> = self.selection.iter().copied().collect();
        let patch = {
            let loaded = self.require_loaded()?;
            ops::toggle_freestyle(&loaded.document, &loaded.song, &ids)?
        };
        self.commit(patch)
    }

    /// set_current_line_type sets every note of the current line to the
    /// type with the chip code (the line header's type combo, user decision
    /// 2026-11-15): ':', '*', 'F', 'R' or 'G'; 'F' sets freestyle instead of
    /// toggling. One history step; an unknown code or an empty line changes
    /// nothing, and the selection stays.
    pub fn set_current_line_type(&mut self, code: char) -> Result<(), EditError> {
        let note_type = match code {
            'F' => Some(usdx_format::rows::NoteType::Freestyle),
            other => type_of_code(other),
        };
        let Some(note_type) = note_type else {
            return Ok(());
        };
        let ids: Vec<RowId> = match self.current_line_data() {
            Some(line) if !line.notes.is_empty() => line.notes.clone(),
            _ => return Ok(()),
        };
        let patch = {
            let loaded = self.require_loaded()?;
            ops::set_type(&loaded.document, &loaded.song, &ids, note_type)?
        };
        self.commit(patch)
    }

    /// set_note_text sets one note's syllable (the inspector's Text field,
    /// a double-click on a note or label). One history step.
    pub fn set_note_text(&mut self, id: RowId, text: &str) -> Result<(), EditError> {
        let patch = {
            let loaded = self.require_loaded()?;
            ops::set_text(&loaded.document, &loaded.song, id, text)?
        };
        self.commit(patch)
    }

    /// toggle_phrase_end_before_selection inserts an end-of-phrase marker
    /// before the selected note carrying the previous note's end beat, or
    /// removes the marker that stands there (the B key). The selected
    /// note keeps being selected: the marker insert or remove shifts its
    /// row id, so the selection follows it. One history step.
    pub fn toggle_phrase_end_before_selection(&mut self) -> Result<(), EditError> {
        let Some(id) = self.single_selection() else {
            return Ok(());
        };
        let patch = {
            let loaded = self.require_loaded()?;
            ops::toggle_phrase_end_before(&loaded.document, &loaded.song, id)?
        };
        // The op inserts or removes the marker row before the note; the
        // selection follows its note past it and the note is the anchor.
        self.commit(patch)?;
        self.anchor = self.selection.first().copied();
        Ok(())
    }

    /// move_phrase_end moves one end-of-phrase marker to the beat (the
    /// phrase end handle's drag commit); it stays between the previous
    /// note's end and the next note's start. One history step.
    pub fn move_phrase_end(&mut self, id: RowId, beat: i64) -> Result<(), EditError> {
        let patch = {
            let loaded = self.require_loaded()?;
            ops::move_phrase_end(&loaded.document, &loaded.song, id, beat)?
        };
        self.commit(patch)
    }

    /// transpose_selection shifts the pitch of every selected note by
    /// semitone steps (the inspector's Pitch field on a multi selection).
    /// One history step.
    pub fn transpose_selection(&mut self, semitones: i64) -> Result<(), EditError> {
        if self.selection.is_empty() {
            return Ok(());
        }
        let ids: Vec<RowId> = self.selection.iter().copied().collect();
        let patch = {
            let loaded = self.require_loaded()?;
            ops::transpose(&loaded.document, &loaded.song, &ids, semitones)?
        };
        self.commit(patch)
    }

    /// single_selection returns the one selected note, or `None` when the
    /// selection is empty or holds several notes (S, M and B need exactly
    /// one, user decision 2026-11-14).
    fn single_selection(&self) -> Option<RowId> {
        if self.selection.len() == 1 {
            self.selection.iter().copied().next()
        } else {
            None
        }
    }

    /// navigate_right selects the note after the selection's focus in the
    /// current line (the Right key, plan 8.6). The steps stay in the line
    /// (user decision 2026-11-14): from an empty selection Right picks the
    /// first note, past the last note it stops, from the whole-line
    /// selection it picks the first note again, and with a stale anchor (a
    /// kept selection from another line) it enters the line at its first
    /// note. Selection only, no history step.
    pub fn navigate_right(&mut self) {
        self.navigate(1);
    }

    /// navigate_left selects the note before the selection's focus in the
    /// current line (the Left key). Left at the first note selects the
    /// whole line, and Left on the whole-line selection stops; from an
    /// empty selection it does nothing, with a stale anchor it enters the
    /// line at its last note.
    pub fn navigate_left(&mut self) {
        self.navigate(-1);
    }

    /// navigate steps one note in the line (see navigate_left/right).
    fn navigate(&mut self, direction: i64) {
        let Some(line) = self.current_line_data() else {
            return;
        };
        let notes: Vec<RowId> = line.notes.to_vec();
        if notes.is_empty() {
            return;
        }
        // The whole line is selected: Right restarts at the first note,
        // Left has no earlier state to go to.
        if self.whole_line_selected() {
            if direction > 0 {
                self.select_single(notes[0]);
            }
            return;
        }
        // From an empty selection Right picks the first note, Left does
        // nothing.
        if self.selection.is_empty() {
            if direction > 0 {
                self.select_single(notes[0]);
            }
            return;
        }
        // The anchor is the focus when it is a note of the current line;
        // with a stale anchor Right enters at the first note, Left at the
        // last.
        let focus = self
            .anchor
            .and_then(|anchor| notes.iter().position(|note| *note == anchor));
        let target = match focus {
            Some(index) => {
                let next = index as i64 + direction;
                if next < 0 {
                    // Left at the first note selects the whole line.
                    self.select_current_line();
                    return;
                }
                usize::try_from(next)
                    .ok()
                    .filter(|next| *next < notes.len())
            }
            None => {
                if direction > 0 {
                    Some(0)
                } else {
                    Some(notes.len() - 1)
                }
            }
        };
        if let Some(index) = target {
            self.select_single(notes[index]);
        }
    }

    /// select_single makes one note the whole selection and the anchor.
    fn select_single(&mut self, id: RowId) {
        self.selection.clear();
        self.selection.insert(id);
        self.anchor = Some(id);
    }

    /// select_current_line makes every note of the current line the
    /// selection (the whole-line state); the anchor follows the first
    /// note.
    fn select_current_line(&mut self) {
        let notes: Vec<RowId> = match self.current_line_data() {
            Some(line) => line.notes.to_vec(),
            None => return,
        };
        self.selection = notes.iter().copied().collect();
        self.anchor = notes.first().copied();
    }

    /// whole_line_selected tells whether the selection is exactly every
    /// note of the current line; the header says "Whole line selected"
    /// then (UI_SPEC 4.3).
    pub fn whole_line_selected(&self) -> bool {
        match self.current_line_data() {
            Some(line) if !line.notes.is_empty() => {
                self.selection.len() == line.notes.len()
                    && line.notes.iter().all(|note| self.selection.contains(note))
            }
            _ => false,
        }
    }

    /// selection_span_ms returns the time span of the selection (the
    /// Shift+P key, plan 8.6): the earliest selected note's start to the
    /// latest selected note's end, in ms. `None` without a selection.
    pub fn selection_span_ms(&self) -> Option<(f64, f64)> {
        let loaded = self.loaded.as_ref()?;
        let to_ms = |beat: f64| {
            loaded
                .song
                .timing
                .map(|value| value.beat_to_ms(beat))
                .unwrap_or(beat)
        };
        let notes: Vec<_> = self
            .selection
            .iter()
            .filter_map(|id| loaded.song.note(&loaded.document, *id))
            .collect();
        let start = notes.iter().map(|note| note.start).reduce(f64::min)?;
        let end = notes
            .iter()
            .map(|note| note.start + note.length as f64)
            .reduce(f64::max)?;
        Some((to_ms(start), to_ms(end)))
    }

    /// resize_selection_end changes the length of every selected note by
    /// d_beat beats (the Alt+Left/Right keys, plan 8.6) in ONE history
    /// step; a length below 1 is refused and changes nothing.
    pub fn resize_selection_end(&mut self, d_beat: i64) -> Result<(), EditError> {
        if self.selection.is_empty() {
            return Ok(());
        }
        let ids: Vec<RowId> = self.selection.iter().copied().collect();
        let patch = {
            let loaded = self.require_loaded()?;
            let mut edits = Vec::with_capacity(ids.len());
            for id in ids {
                let resized = ops::resize_end(&loaded.document, &loaded.song, id, d_beat)?;
                edits.extend(resized.ops);
            }
            Patch {
                label: "Length".to_owned(),
                ops: edits,
            }
        };
        self.commit(patch)
    }
}

/// type_of_code maps a type character onto its note type; the freestyle
/// key toggles instead of setting, so `F` names no type here.
fn type_of_code(code: char) -> Option<usdx_format::rows::NoteType> {
    use usdx_format::rows::NoteType;
    match code {
        ':' => Some(NoteType::Normal),
        '*' => Some(NoteType::Golden),
        'R' => Some(NoteType::Rap),
        'G' => Some(NoteType::RapGolden),
        _ => None,
    }
}

/// current_line_last_note returns the last note of the global line at
/// `current_line`, for the insert without a selection.
fn current_line_last_note(loaded: &LoadedSong, current_line: usize) -> Result<RowId, EditError> {
    let mut offset = 0;
    for voice in &loaded.song.voices {
        if current_line < offset + voice.lines.len() {
            return voice.lines[current_line - offset]
                .notes
                .last()
                .copied()
                .ok_or(EditError::StalePatch("the current line has no notes"));
        }
        offset += voice.lines.len();
    }
    Err(EditError::StalePatch("the current line is out of range"))
}

/// insertion_point finds where insert_note_at puts a note at `beat` in the
/// voice of the global line `current_line`: the row it follows and the
/// global index of the line it joins.
fn insertion_point(
    loaded: &LoadedSong,
    current_line: usize,
    beat: f64,
) -> Result<(RowId, usize), EditError> {
    let mut offset = 0;
    for voice in &loaded.song.voices {
        if current_line >= offset + voice.lines.len() {
            offset += voice.lines.len();
            continue;
        }
        // The first line whose phrase end lies after the beat, else the
        // last line.
        let index = voice
            .lines
            .iter()
            .position(|line| {
                line.end
                    .and_then(|end| loaded.song.phrase_end_beat(&loaded.document, end))
                    .is_none_or(|end_beat| beat < end_beat)
            })
            .unwrap_or(voice.lines.len().saturating_sub(1));
        let line = voice
            .lines
            .get(index)
            .ok_or(EditError::StalePatch("the voice has no lines"))?;
        let before = line.notes.iter().rev().find(|id| {
            loaded
                .song
                .note(&loaded.document, **id)
                .is_some_and(|note| note.start <= beat)
        });
        // Without such a note: right before the line's first row (its
        // first note, or its phrase end in a line without notes).
        let first_row = line.notes.first().copied().or(line.end);
        let after = match (before, first_row) {
            (Some(id), _) => *id,
            (None, Some(first)) if first.0 > 0 => RowId(first.0 - 1),
            _ => return Err(EditError::StalePatch("the line has no place for a note")),
        };
        return Ok((after, offset + index));
    }
    Err(EditError::StalePatch("the current line is out of range"))
}

/// ordered returns its two arguments as (smaller, larger); the band bounds
/// may arrive swapped.
fn ordered(a: f64, b: f64) -> (f64, f64) {
    if a <= b { (a, b) } else { (b, a) }
}
