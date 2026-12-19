//! The review marks of a new song (plan section 8.9, UI_SPEC 4.13 "After
//! Create", task P10-08).
//!
//! About me: when Create song builds a note without a detected pitch under
//! it, the note borrows the pitch of the note before and is "marked for
//! review". ReviewMarks holds those notes for the editing session (never
//! written to the file; user decision 2026-12-19) with the pitch each one
//! borrowed. A mark goes away when its note leaves that pitch (an edit or
//! an undo), when the note goes, or with Clear marks; it never comes back.
//! Row ids are row indices, so the marks follow the row ops of every
//! applied step (user decision 2026-12-19, "Follow row ops"): an insert
//! shifts the rows from its place on, a removal drops its row and shifts
//! the rows after it back, a replace keeps the id. Previous and Next step
//! through the marks in song order (row order) and stop at the ends (user
//! decision 2026-12-19, "Stop at the ends"). The texts of the editor's
//! message and the line header's pill live here too.

use std::collections::BTreeMap;

use usdx_edit::RowOp;
use usdx_format::rows::{Document, RowId, RowKind};
use usdx_format::song::Line;

/// The notes marked for review with the pitch each one borrowed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReviewMarks {
    marks: BTreeMap<RowId, i64>,
}

impl ReviewMarks {
    /// from_borrowed marks the notes at the given indices of the song's
    /// notes in song order (what Create song reports), each with its
    /// current pitch; an index past the last note marks nothing.
    pub fn from_borrowed(doc: &Document, borrowed: &[usize]) -> ReviewMarks {
        let notes: Vec<(RowId, i64)> = doc
            .rows
            .iter()
            .enumerate()
            .filter_map(|(index, row)| match &row.kind {
                RowKind::Note(note) => Some((RowId(index as u32), note.pitch)),
                _ => None,
            })
            .collect();
        ReviewMarks {
            marks: borrowed
                .iter()
                .filter_map(|index| notes.get(*index).copied())
                .collect(),
        }
    }

    /// follow moves the marks through the row ops of one applied step and
    /// drops every mark whose row is no longer a note with the borrowed
    /// pitch; `doc` is the document after the step.
    pub fn follow(&mut self, ops: &[RowOp], doc: &Document) {
        for op in ops {
            match op {
                RowOp::Insert { after, .. } => {
                    let at = after.map_or(0, |row| row.0 + 1);
                    self.marks = std::mem::take(&mut self.marks)
                        .into_iter()
                        .map(|(id, pitch)| {
                            let id = if id.0 >= at { RowId(id.0 + 1) } else { id };
                            (id, pitch)
                        })
                        .collect();
                }
                RowOp::Remove { id: removed, .. } => {
                    self.marks = std::mem::take(&mut self.marks)
                        .into_iter()
                        .filter(|(id, _)| id != removed)
                        .map(|(id, pitch)| {
                            let id = if id.0 > removed.0 {
                                RowId(id.0 - 1)
                            } else {
                                id
                            };
                            (id, pitch)
                        })
                        .collect();
                }
                RowOp::Replace { .. } | RowOp::File { .. } => {}
            }
        }
        self.marks.retain(|id, pitch| {
            matches!(
                doc.rows.get(id.0 as usize).map(|row| &row.kind),
                Some(RowKind::Note(note)) if note.pitch == *pitch
            )
        });
    }

    /// clear removes every mark (Clear marks, another song).
    pub fn clear(&mut self) {
        self.marks.clear();
    }

    /// len is the number of marked notes.
    pub fn len(&self) -> usize {
        self.marks.len()
    }

    /// is_empty tells whether no note is marked.
    pub fn is_empty(&self) -> bool {
        self.marks.is_empty()
    }

    /// contains tells whether a note is marked.
    pub fn contains(&self, id: RowId) -> bool {
        self.marks.contains_key(&id)
    }

    /// count_in counts the marked notes of a line.
    pub fn count_in(&self, line: &Line) -> usize {
        line.notes.iter().filter(|id| self.contains(**id)).count()
    }

    /// next_after is the first mark after `from` in song order (the first
    /// mark without `from`); `None` past the last one.
    pub fn next_after(&self, from: Option<RowId>) -> Option<RowId> {
        match from {
            Some(from) => self.marks.range(RowId(from.0 + 1)..).next(),
            None => self.marks.iter().next(),
        }
        .map(|(id, _)| *id)
    }

    /// previous_before is the last mark before `from` in song order (the
    /// last mark without `from`); `None` before the first one.
    pub fn previous_before(&self, from: Option<RowId>) -> Option<RowId> {
        match from {
            Some(from) => self.marks.range(..from).next_back(),
            None => self.marks.iter().next_back(),
        }
        .map(|(id, _)| *id)
    }
}

/// review_message is the editor's Information message while marks exist.
pub fn review_message(count: usize) -> String {
    if count == 1 {
        String::from(
            "1 note got the pitch of a neighbour because no pitch was detected under it. \
             It is outlined until you change it.",
        )
    } else {
        format!(
            "{count} notes got the pitch of a neighbour because no pitch was detected under \
             them. They are outlined until you change them."
        )
    }
}

/// review_pill is the line header's pill ("2 notes to review").
pub fn review_pill(count: usize) -> String {
    if count == 1 {
        String::from("1 note to review")
    } else {
        format!("{count} notes to review")
    }
}
