//! The tap session of the new-song tap step (plan section 8.9, UI_SPEC 4.13
//! step 5, task P10-05).
//!
//! About me: a NewSongTap turns the Space presses of the tap step into the
//! draft's taps, one per syllable in lyrics order. The draft holds the taps
//! (so Back, Next and Stop keep them); the session holds what one run needs:
//! the state for the status line, the press being held and the point the
//! recording resumes at. A key event carries the player's position in audio
//! milliseconds; the session subtracts the latency's audio span (the latency
//! times the playback rate, as in the tap-along). Space starts the playback
//! the pre-roll before the resume point (the song start, else the last tap's
//! release, never before 0) and the recording begins when the playback
//! reaches the resume point; a press starts the next syllable, its release
//! ends it. Backspace takes the held press back, else the last tap. The
//! session is a plain struct: the bridge forwards the player position and
//! the key events and seeks the player where `key_down` says.

use super::new_song::NewSongDraft;
use super::tap::audio_latency_ms;
use usdx_edit::new_song::DraftTap;

/// NewTapState is the session state shown in the status line (UI_SPEC 4.13
/// step 5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewTapState {
    /// No tap yet; Space starts at the song start.
    Ready,
    /// The pre-roll plays; presses record nothing.
    PreRoll,
    /// The playback reached the resume point; presses tap syllables.
    Recording,
    /// Stopped with taps kept; Space goes on.
    Stopped,
    /// Every syllable has its tap.
    Finished,
}

/// NewSongTap holds the state of the tap step's runs over one draft.
pub struct NewSongTap {
    /// The playback rate the step plays at.
    rate: f64,
    /// The key latency in real milliseconds.
    latency_ms: f64,
    /// The pre-roll before the resume point in audio milliseconds.
    preroll_ms: f64,
    state: NewTapState,
    /// The audio time the recording of the current run begins at.
    resume_ms: f64,
    /// The press of the syllable being held, latency removed.
    held_ms: Option<f64>,
}

impl NewSongTap {
    /// new builds a session for `draft`: ready without taps, stopped with
    /// some, finished when every syllable has one.
    pub fn new(draft: &NewSongDraft, rate: f64, latency_ms: f64, preroll_ms: f64) -> NewSongTap {
        NewSongTap {
            rate,
            latency_ms,
            preroll_ms,
            state: resting_state(draft),
            resume_ms: resume_point(draft),
            held_ms: None,
        }
    }

    /// The playback rate the step plays at.
    pub fn rate(&self) -> f64 {
        self.rate
    }

    /// The key latency in real milliseconds.
    pub fn latency_ms(&self) -> f64 {
        self.latency_ms
    }

    /// state returns the session state for the status line.
    pub fn state(&self) -> NewTapState {
        self.state
    }

    /// resume_ms is where the next run's recording begins: the last tap's
    /// release, or the song start without taps.
    pub fn resume_ms(&self, draft: &NewSongDraft) -> f64 {
        resume_point(draft)
    }

    /// held_ms is the start of the syllable held right now, for the lane.
    pub fn held_ms(&self) -> Option<f64> {
        self.held_ms
    }

    /// line_position is the (line, syllable in line) of the next syllable
    /// to tap, both from 0; `None` when every syllable has its tap.
    pub fn line_position(&self, draft: &NewSongDraft) -> Option<(usize, usize)> {
        let mut index = draft.next_untapped();
        for (line, syllables) in draft.syllables().iter().enumerate() {
            if index < syllables.len() {
                return Some((line, index));
            }
            index -= syllables.len();
        }
        None
    }

    /// key_down handles a Space press at the playback position. Ready or
    /// stopped, it starts a run and returns where the player seeks to: the
    /// pre-roll before the resume point, never before the song start.
    /// Recording, it starts the next syllable. Auto-repeat events, presses
    /// during the pre-roll, while a press is held and after the end are
    /// ignored.
    pub fn key_down(
        &mut self,
        draft: &mut NewSongDraft,
        position: f64,
        auto_repeat: bool,
    ) -> Option<f64> {
        if auto_repeat {
            return None;
        }
        match self.state {
            NewTapState::Ready | NewTapState::Stopped => {
                self.resume_ms = resume_point(draft);
                self.state = NewTapState::PreRoll;
                Some((self.resume_ms - self.preroll_ms).max(0.0))
            }
            NewTapState::Recording if self.held_ms.is_none() => {
                self.held_ms = Some(self.audio_time(position));
                None
            }
            _ => None,
        }
    }

    /// tick feeds the playback position: the pre-roll turns into recording
    /// at the resume point.
    pub fn tick(&mut self, position: f64) {
        if self.state == NewTapState::PreRoll && position >= self.resume_ms {
            self.state = NewTapState::Recording;
        }
    }

    /// key_up ends the held syllable at the release (never before its
    /// press) and stores the tap; the last syllable's tap finishes the
    /// session.
    pub fn key_up(&mut self, draft: &mut NewSongDraft, position: f64) {
        let up_ms = self.audio_time(position);
        self.release(draft, up_ms);
    }

    /// undo_tap takes the held press back, else the last tap; a finished
    /// session stops so Space goes on.
    pub fn undo_tap(&mut self, draft: &mut NewSongDraft) {
        if self.held_ms.take().is_some() {
            return;
        }
        draft.undo_tap();
        if self.state == NewTapState::Finished {
            self.state = resting_state(draft);
        }
    }

    /// stop ends the run and keeps the taps; a held syllable ends at the
    /// stop position.
    pub fn stop(&mut self, draft: &mut NewSongDraft, position: f64) {
        let up_ms = self.audio_time(position);
        self.release(draft, up_ms);
        self.state = resting_state(draft);
    }

    /// audio_time is the audio time the user heard at a key event.
    fn audio_time(&self, position: f64) -> f64 {
        position - audio_latency_ms(self.latency_ms, self.rate)
    }

    /// release stores the held press as a tap ending at `up_ms`.
    fn release(&mut self, draft: &mut NewSongDraft, up_ms: f64) {
        let Some(down_ms) = self.held_ms.take() else {
            return;
        };
        draft.push_tap(DraftTap {
            down_ms,
            up_ms: up_ms.max(down_ms),
        });
        if draft.next_untapped() >= draft.syllable_count() {
            self.state = NewTapState::Finished;
        }
    }
}

/// resting_state is the state outside a run: finished when every syllable
/// has its tap, stopped with some taps, ready without.
fn resting_state(draft: &NewSongDraft) -> NewTapState {
    let tapped = draft.next_untapped();
    if tapped > 0 && tapped >= draft.syllable_count() {
        NewTapState::Finished
    } else if tapped > 0 {
        NewTapState::Stopped
    } else {
        NewTapState::Ready
    }
}

/// resume_point is the last tap's release, or the song start.
fn resume_point(draft: &NewSongDraft) -> f64 {
    draft.taps().last().map_or(0.0, |tap| tap.up_ms)
}
