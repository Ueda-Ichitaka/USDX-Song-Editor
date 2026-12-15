//! The #GAP shift of the timing repair (round R-11, UI_SPEC 4.12).
//!
//! About me: the user sets the true time of the first note of a range of
//! lines; the distance between the old and the new time moves every line
//! of the range by the same amount. The whole voice of a one-voice song
//! moves through `#GAP` alone: the new value is the old one plus the
//! distance rounded to a whole millisecond, and the notes keep their
//! beats. A part of a voice, or a duet voice, moves its notes and phrase
//! ends by the distance rounded to whole beats while `#GAP` and the other
//! lines stay; the move is a block transform with an unchanged length,
//! so the phrase ends at the range borders keep their place as a fraction
//! of their gap. `plan_shift` reports what Apply would write (the old
//! first note, the wanted and the applied distance, the `#GAP` or beat
//! change and the nearest staying line with its distance, negative for
//! an overlap); `shift_patch` builds the undoable patch and refuses an
//! overlap with a staying line.

use std::ops::Range;

use crate::block::{Follow, block_transform};
use crate::header_ops::set_gap_ms;
use crate::patch::{EditError, Patch};
use usdx_format::rows::Document;
use usdx_format::song::Song;

/// ShiftKind says how Apply writes the shift.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShiftKind {
    /// Only `#GAP` changes; the notes keep their beats.
    Gap { old_gap_ms: f64, new_gap_ms: f64 },
    /// The range's notes and phrase ends move by whole beats.
    Notes { beats: i64 },
}

/// Neighbour is the nearest staying line after the move: its voice line
/// index and the distance between it and the moved range in milliseconds
/// (0 when they touch, negative when they overlap).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Neighbour {
    pub line: usize,
    pub gap_ms: f64,
}

/// ShiftPlan is what Apply would write for one anchor time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShiftPlan {
    /// The old start of the range's first note in audio milliseconds.
    pub old_first_ms: f64,
    /// The distance the anchor asks for: its time minus the old start.
    pub wanted_ms: f64,
    /// The distance Apply moves the range by after rounding.
    pub applied_ms: f64,
    pub kind: ShiftKind,
    /// The nearest staying line, `None` when no line with notes stays.
    pub neighbour: Option<Neighbour>,
}

/// Span is the range's first note start and last note end in beats.
struct Span {
    first_start: f64,
    last_end: f64,
}

/// plan_shift plans the shift of `voice`'s lines in `lines` so the first
/// note of the range starts at `target_ms`.
pub fn plan_shift(
    doc: &Document,
    song: &Song,
    voice: u8,
    lines: Range<usize>,
    target_ms: f64,
) -> Result<ShiftPlan, EditError> {
    if !target_ms.is_finite() {
        return Err(EditError::InvalidHeaderValue);
    }
    if song.relative {
        return Err(EditError::RelativeModeIsReadOnly);
    }
    let timing = song.timing.ok_or(EditError::NoTiming)?;
    let voice_lines = &song
        .voices
        .get(usize::from(voice))
        .ok_or(EditError::StalePatch("the voice does not exist"))?
        .lines;
    if lines.start >= lines.end || lines.end > voice_lines.len() {
        return Err(EditError::StalePatch(
            "the range names lines the voice does not have",
        ));
    }
    let span = |range: Range<usize>| -> Option<Span> {
        let notes: Vec<_> = voice_lines[range]
            .iter()
            .flat_map(|line| &line.notes)
            .filter_map(|id| song.note(doc, *id))
            .collect();
        Some(Span {
            first_start: notes.first()?.start,
            last_end: notes
                .iter()
                .map(|note| note.start + note.length as f64)
                .fold(f64::MIN, f64::max),
        })
    };
    let range_span = span(lines.clone()).ok_or(EditError::StalePatch("the range has no notes"))?;
    let old_first_ms = timing.beat_to_ms(range_span.first_start);
    let wanted_ms = target_ms - old_first_ms;

    let whole_song = song.voices.len() == 1 && lines.start == 0 && lines.end == voice_lines.len();
    if whole_song {
        let applied_ms = wanted_ms.round();
        return Ok(ShiftPlan {
            old_first_ms,
            wanted_ms,
            applied_ms,
            kind: ShiftKind::Gap {
                old_gap_ms: timing.gap_ms,
                new_gap_ms: timing.gap_ms + applied_ms,
            },
            neighbour: None,
        });
    }

    let ms_per_beat = timing.ms_per_beat();
    let beats = (wanted_ms / ms_per_beat).round() as i64;
    let moved = beats as f64;
    // The nearest line with notes before and after the range stays.
    let before = (0..lines.start).rev().find_map(|line| {
        span(line..line + 1).map(|neighbour| Neighbour {
            line,
            gap_ms: (range_span.first_start + moved - neighbour.last_end) * ms_per_beat,
        })
    });
    let after = (lines.end..voice_lines.len()).find_map(|line| {
        span(line..line + 1).map(|neighbour| Neighbour {
            line,
            gap_ms: (neighbour.first_start - (range_span.last_end + moved)) * ms_per_beat,
        })
    });
    let neighbour = match (before, after) {
        (Some(before), Some(after)) if after.gap_ms < before.gap_ms => Some(after),
        (Some(before), _) => Some(before),
        (None, after) => after,
    };
    Ok(ShiftPlan {
        old_first_ms,
        wanted_ms,
        applied_ms: moved * ms_per_beat,
        kind: ShiftKind::Notes { beats },
        neighbour,
    })
}

/// shift_patch builds the undoable patch of the shift `plan_shift`
/// plans. A distance that rounds to nothing gives an empty patch; an
/// overlap with a staying line is refused with that line's index.
pub fn shift_patch(
    doc: &Document,
    song: &Song,
    voice: u8,
    lines: Range<usize>,
    target_ms: f64,
) -> Result<Patch, EditError> {
    let plan = plan_shift(doc, song, voice, lines.clone(), target_ms)?;
    let empty = || Patch {
        label: "Shift #GAP".to_owned(),
        ops: Vec::new(),
    };
    match plan.kind {
        ShiftKind::Gap { new_gap_ms, .. } => {
            if plan.applied_ms == 0.0 {
                return Ok(empty());
            }
            let mut patch = set_gap_ms(doc, new_gap_ms)?;
            patch.label = "Shift #GAP".to_owned();
            Ok(patch)
        }
        ShiftKind::Notes { beats } => {
            if beats == 0 {
                return Ok(empty());
            }
            if let Some(neighbour) = plan.neighbour
                && neighbour.gap_ms < 0.0
            {
                return Err(EditError::ShiftOverlaps(neighbour.line));
            }
            let timing = song.timing.ok_or(EditError::NoTiming)?;
            let voice_lines = &song.voices[usize::from(voice)].lines;
            let last_end = voice_lines[lines.clone()]
                .iter()
                .flat_map(|line| &line.notes)
                .filter_map(|id| song.note(doc, *id))
                .map(|note| note.start + note.length as f64)
                .fold(f64::MIN, f64::max);
            let first_start = timing.ms_to_beat(plan.old_first_ms);
            let moved = beats as f64;
            let mut patch = block_transform(
                doc,
                song,
                voice,
                lines,
                timing.beat_to_ms(first_start + moved),
                timing.beat_to_ms(last_end + moved),
                Follow::Stay,
            )?;
            patch.label = "Shift lines".to_owned();
            Ok(patch)
        }
    }
}
