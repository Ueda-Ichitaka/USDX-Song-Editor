//! About me: the plain logic of the detected pitch overlay (round R-13). The
//! overlay draws the pitch usdx-audio detected in the waveform lane's track
//! as a line over the notes. `curve_segments` turns the pitch frames inside
//! the view into line segments on the sheet's beat and pitch axes: each
//! voiced frame is folded by octaves to the note sung at that time (the
//! nearest note in time outside notes), so a singer an octave off the
//! notes still draws on them; unvoiced frames and jumps of more than three
//! semitones break the line; each point fades with its voiced probability
//! down to 30 %; a zoomed-out view keeps one point per step. `PitchLane`
//! is the detection state of the overlay item: one detection for the
//! waveform track while the switch is on, cancelled when the track changes
//! or the switch goes off, its progress for the "Detecting the pitch… N %"
//! badge and its result.

use std::path::PathBuf;

use usdx_audio::pitch::Pitch;

use crate::controller::notes::VisibleNote;

/// The opacity of a point with no voiced probability; a confident point is
/// fully opaque.
pub const MIN_ALPHA: f32 = 0.3;
/// The largest step in semitones between two points of one segment.
const MAX_STEP: f32 = 3.0;

/// A note the curve folds to: its beat span and MIDI pitch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoldNote {
    pub start_beat: f64,
    pub end_beat: f64,
    pub pitch: i32,
}

/// One point of the curve: the beat, the folded MIDI pitch and the opacity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurvePoint {
    pub beat: f64,
    pub pitch: f32,
    pub alpha: f32,
}

/// The view the curve is built for: the song timing, the visible beat range
/// and the smallest beat step between two kept points (0 keeps every frame).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveView {
    pub bpm: f64,
    pub gap_ms: f64,
    pub from_beat: f64,
    pub to_beat: f64,
    pub step_beats: f64,
}

/// fold_notes picks the notes the curve folds to: the sung notes (normal
/// and golden); freestyle and rap notes carry no meant pitch.
pub fn fold_notes(notes: &[VisibleNote]) -> Vec<FoldNote> {
    notes
        .iter()
        .filter(|note| matches!(note.kind, ":" | "*"))
        .map(|note| FoldNote {
            start_beat: note.start,
            end_beat: note.start + note.length as f64,
            pitch: note.pitch,
        })
        .collect()
}

/// fold_to moves a pitch by whole octaves to the copy nearest the
/// reference; exactly half an octave away the lower copy wins.
pub fn fold_to(midi: f32, reference: i32) -> f32 {
    let difference = reference as f32 - midi;
    let octaves = ((difference - 6.0) / 12.0).ceil();
    midi + 12.0 * octaves
}

/// reference_pitch returns the pitch of the note sung at the beat, or of the
/// note nearest in time; `notes` are sorted by start beat.
pub fn reference_pitch(notes: &[FoldNote], beat: f64) -> Option<i32> {
    let after = notes.partition_point(|note| note.start_beat <= beat);
    let before = after.checked_sub(1).map(|index| &notes[index]);
    if let Some(note) = before
        && beat <= note.end_beat
    {
        return Some(note.pitch);
    }
    let next = notes.get(after);
    match (before, next) {
        (Some(before), Some(next)) => {
            if beat - before.end_beat <= next.start_beat - beat {
                Some(before.pitch)
            } else {
                Some(next.pitch)
            }
        }
        (Some(note), None) | (None, Some(note)) => Some(note.pitch),
        (None, None) => None,
    }
}

/// curve_segments builds the line segments of the pitch frames inside the
/// view (and one frame beyond each side), folded to the notes; segments of
/// fewer than two points are dropped.
pub fn curve_segments(pitch: &Pitch, notes: &[FoldNote], view: &CurveView) -> Vec<Vec<CurvePoint>> {
    if view.bpm <= 0.0 || pitch.hop_ms <= 0.0 || pitch.midi.is_empty() {
        return Vec::new();
    }
    let mut sorted = notes.to_vec();
    sorted.sort_by(|a, b| a.start_beat.total_cmp(&b.start_beat));
    let beat_to_ms = |beat: f64| beat * 15000.0 / view.bpm + view.gap_ms;
    let last_frame = pitch.midi.len() - 1;
    let first = ((beat_to_ms(view.from_beat) / pitch.hop_ms).floor() - 1.0).max(0.0) as usize;
    let last = ((beat_to_ms(view.to_beat) / pitch.hop_ms).ceil() + 1.0).max(0.0) as usize;
    let last = last.min(last_frame);
    if first > last {
        return Vec::new();
    }
    let mut segments = Vec::new();
    let mut current: Vec<CurvePoint> = Vec::new();
    // The latest point thinned out since the last kept one; it closes its
    // segment, so the line reaches the segment's last frame.
    let mut pending: Option<CurvePoint> = None;
    let close = |current: &mut Vec<CurvePoint>,
                 pending: &mut Option<CurvePoint>,
                 segments: &mut Vec<Vec<CurvePoint>>| {
        if let Some(point) = pending.take() {
            current.push(point);
        }
        if current.len() >= 2 {
            segments.push(std::mem::take(current));
        } else {
            current.clear();
        }
    };
    for frame in first..=last {
        let beat = (frame as f64 * pitch.hop_ms - view.gap_ms) * view.bpm / 15000.0;
        let Some(midi) = pitch.midi[frame] else {
            close(&mut current, &mut pending, &mut segments);
            continue;
        };
        let folded = match reference_pitch(&sorted, beat) {
            Some(reference) => fold_to(midi, reference),
            None => midi,
        };
        let point = CurvePoint {
            beat,
            pitch: folded,
            alpha: pitch.probability[frame].clamp(MIN_ALPHA, 1.0),
        };
        let previous = pending.as_ref().or(current.last());
        if let Some(previous) = previous
            && (point.pitch - previous.pitch).abs() > MAX_STEP
        {
            close(&mut current, &mut pending, &mut segments);
        }
        match current.last() {
            Some(kept) if point.beat < kept.beat + view.step_beats - 1e-9 => {
                pending = Some(point);
            }
            _ => {
                pending = None;
                current.push(point);
            }
        }
    }
    close(&mut current, &mut pending, &mut segments);
    segments
}

/// A pitch detection to run: its id and the audio file.
#[derive(Debug, Clone, PartialEq)]
pub struct PitchJob {
    pub id: u64,
    pub path: PathBuf,
}

/// What a source change asks of the item: a detection to start and one to
/// cancel.
#[derive(Debug, Default, PartialEq)]
pub struct PitchChange {
    pub start: Option<PitchJob>,
    pub cancel: Option<u64>,
}

/// The detection state of the pitch overlay for the current song.
#[derive(Debug, Default)]
pub struct PitchLane {
    path: Option<PathBuf>,
    enabled: bool,
    result: Option<(PathBuf, Pitch)>,
    failed: Option<PathBuf>,
    running: Option<(PitchJob, f32)>,
    next_id: u64,
    /// The progress the screenshot harness pins the badge at, if any.
    held: Option<f32>,
}

impl PitchLane {
    /// new builds the state without a track.
    pub fn new() -> PitchLane {
        PitchLane::default()
    }

    /// set_source names the waveform track and whether the switch is on; it
    /// returns the detection to start and the one to cancel. A finished
    /// result stays while its track stays, so the switch shows it again.
    pub fn set_source(&mut self, path: Option<PathBuf>, enabled: bool) -> PitchChange {
        if self.path == path && self.enabled == enabled {
            return PitchChange::default();
        }
        self.path = path;
        self.enabled = enabled;
        let mut change = PitchChange::default();
        if let Some((job, _)) = &self.running
            && (!enabled || self.path.as_ref() != Some(&job.path))
        {
            change.cancel = Some(job.id);
            self.running = None;
        }
        if self.result.as_ref().map(|(path, _)| path) != self.path.as_ref() {
            self.result = None;
        }
        if self.failed.as_ref() != self.path.as_ref() {
            self.failed = None;
        }
        if let Some(path) = &self.path
            && enabled
            && self.result.is_none()
            && self.failed.is_none()
            && self.running.is_none()
            && self.held.is_none()
        {
            let job = PitchJob {
                id: self.next_id,
                path: path.clone(),
            };
            self.next_id += 1;
            self.running = Some((job.clone(), 0.0));
            change.start = Some(job);
        }
        change
    }

    /// job_progress records the fraction a running detection reached.
    pub fn job_progress(&mut self, id: u64, fraction: f32) {
        if let Some((job, progress)) = &mut self.running
            && job.id == id
        {
            *progress = fraction;
        }
    }

    /// job_finished takes the result of the running detection; results of
    /// cancelled jobs are ignored.
    pub fn job_finished(&mut self, id: u64, result: Result<Pitch, String>) {
        let Some((job, _)) = self.running.take_if(|(job, _)| job.id == id) else {
            return;
        };
        match result {
            Ok(pitch) => self.result = Some((job.path, pitch)),
            Err(_) => self.failed = Some(job.path),
        }
    }

    /// hold_detecting pins the badge at the fraction for the screenshot
    /// harness and returns the running detection to cancel.
    pub fn hold_detecting(&mut self, fraction: f32) -> Option<u64> {
        self.held = Some(fraction);
        self.running.take().map(|(job, _)| job.id)
    }

    /// detecting tells whether the badge shows.
    pub fn detecting(&self) -> bool {
        self.held.is_some() || self.running.is_some()
    }

    /// progress returns the fraction the detection reached.
    pub fn progress(&self) -> f32 {
        self.held
            .or(self.running.as_ref().map(|(_, progress)| *progress))
            .unwrap_or(0.0)
    }

    /// pitch returns the detected pitch of the track while the switch is on.
    pub fn pitch(&self) -> Option<&Pitch> {
        if !self.enabled || self.held.is_some() {
            return None;
        }
        self.result
            .as_ref()
            .filter(|(path, _)| self.path.as_ref() == Some(path))
            .map(|(_, pitch)| pitch)
    }
}
