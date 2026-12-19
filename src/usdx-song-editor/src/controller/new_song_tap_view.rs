//! About me: what the tap step of the new-song page shows (plan section 8.9,
//! UI_SPEC 4.13 step 5, task P10-07), worded from the draft and the tap
//! session: the current line (its syllables with their word ends, how many
//! are tapped, the next line's text), the status line "Line 3 of 42 ·
//! 0:18.4 · recording", the taps label (a held press counts, as the mock
//! shows), the playback label and the lane around the playhead (the tapped
//! notes and the held one as bars, the line breaks, time labels every 2 s).
//! Plain Rust; the bridge turns it into JSON for the QML.

use super::new_song::NewSongDraft;
use super::new_song_tap::{NewSongTap, NewTapState};
use super::new_song_timing::tenths_time;

/// The span between two lane labels in milliseconds.
const LABEL_STEP_MS: f64 = 2000.0;

/// The line the tap step shows.
#[derive(Clone, Debug, PartialEq)]
pub struct TapLineView {
    /// The line's number among the sung lines, from 1.
    pub number: usize,
    /// The syllable texts and whether each ends a word.
    pub syllables: Vec<(String, bool)>,
    /// How many of its syllables have a tap (the held one does not).
    pub tapped: usize,
    /// The next line's text, empty after the last line.
    pub next: String,
}

/// The lane around the playhead: places from 0 to 1 across the lane.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LaneView {
    /// The playhead.
    pub playhead: f64,
    /// The tapped notes and the held one, (start, end).
    pub bars: Vec<(f64, f64)>,
    /// The line breaks: halfway between a line's last tap and the next
    /// line's first.
    pub breaks: Vec<f64>,
    /// The time labels every 2 s.
    pub labels: Vec<(f64, String)>,
}

/// tap_line gives the line of the next syllable to tap, or the last line
/// when every syllable has its tap; None without syllables.
pub fn tap_line(draft: &NewSongDraft, tap: &NewSongTap) -> Option<TapLineView> {
    let lines = draft.syllables();
    let last = lines.len().checked_sub(1)?;
    let (line, tapped) = tap
        .line_position(draft)
        .unwrap_or((last, lines[last].len()));
    let syllables = &lines[line];
    Some(TapLineView {
        number: line + 1,
        syllables: syllables
            .iter()
            .enumerate()
            .map(|(index, text)| {
                (
                    text.trim_end().to_owned(),
                    text.ends_with(' ') || index + 1 == syllables.len(),
                )
            })
            .collect(),
        tapped,
        next: lines
            .get(line + 1)
            .map(|next| line_text(next))
            .unwrap_or_default(),
    })
}

/// tap_status is the status line above the current line.
pub fn tap_status(draft: &NewSongDraft, tap: &NewSongTap, position_ms: f64) -> String {
    let state = match tap.state() {
        NewTapState::Ready => "ready - press Space to start",
        NewTapState::PreRoll => "pre-roll",
        NewTapState::Recording => "recording",
        NewTapState::Stopped => "stopped - press Space to go on",
        NewTapState::Finished => "finished",
    };
    let lines = draft.syllables().len();
    match tap_line(draft, tap) {
        Some(line) => format!(
            "Line {} of {lines} · {} · {state}",
            line.number,
            tenths_time(position_ms.max(0.0))
        ),
        None => state.to_string(),
    }
}

/// taps_label counts the taps, the held press included.
pub fn taps_label(draft: &NewSongDraft, tap: &NewSongTap) -> String {
    let held = usize::from(tap.held_ms().is_some());
    format!(
        "Taps {} / {}",
        draft.next_untapped() + held,
        draft.syllable_count()
    )
}

/// playback_label names the playback speed.
pub fn playback_label(rate: f64) -> String {
    format!("Playback {rate}x, pitch kept")
}

/// tap_lane places the taps of the `span_ms` window centred on the
/// playhead.
pub fn tap_lane(
    draft: &NewSongDraft,
    tap: &NewSongTap,
    position_ms: f64,
    span_ms: f64,
) -> LaneView {
    let start = position_ms - span_ms / 2.0;
    let end = position_ms + span_ms / 2.0;
    let place = |ms: f64| (ms - start) / span_ms;
    let mut spans: Vec<(f64, f64)> = draft
        .taps()
        .iter()
        .map(|tap| (tap.down_ms, tap.up_ms))
        .collect();
    if let Some(held) = tap.held_ms() {
        spans.push((held, position_ms.max(held)));
    }
    let bars = spans
        .iter()
        .filter(|(down, up)| *up >= start && *down <= end)
        .map(|(down, up)| (place(down.max(start)), place(up.min(end))))
        .collect();
    let mut breaks = Vec::new();
    let mut first_of_line = 0;
    for line in draft.syllables() {
        if first_of_line > 0
            && let (Some(before), Some(after)) =
                (spans.get(first_of_line - 1), spans.get(first_of_line))
        {
            let at = (before.1 + after.0) / 2.0;
            if (start..=end).contains(&at) {
                breaks.push(place(at));
            }
        }
        first_of_line += line.len();
    }
    let mut labels = Vec::new();
    let mut at = (start.max(0.0) / LABEL_STEP_MS).ceil() * LABEL_STEP_MS;
    while at <= end {
        labels.push((place(at), tenths_time(at)));
        at += LABEL_STEP_MS;
    }
    LaneView {
        playhead: place(position_ms),
        bars,
        breaks,
        labels,
    }
}

/// line_text joins a line's syllables into its words.
fn line_text(syllables: &[String]) -> String {
    syllables.concat().trim_end().to_owned()
}
