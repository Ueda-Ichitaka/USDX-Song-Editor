//! About me: the timing step of the new-song page (plan section 8.9, UI_SPEC
//! 4.13 step 4, task P10-07). A Timing holds the tempo detection of the
//! song audio (the job state, the decoded mono samples at the tempo rate,
//! the found tempo rounded to one decimal and the first beat) and Tap tempo
//! (the presses so far). The tempo the song uses lives in the draft: the
//! detection chooses it only while none is chosen, the buttons, the typed
//! field and Tap tempo choose it. A finished Tap tempo also becomes the
//! middle button and moves the first beat to its first press (user
//! decision 2026-12-19, "Follow the tap"). The module also words the step:
//! the description line, the note grid's labels and text, the 10 s strip
//! under the tempo (peaks, beat ticks, time labels) and the clicks excerpt.
//! Plain Rust; the NewSong bridge runs the detection and the playback.

use std::sync::Arc;

use usdx_audio::tempo::{
    CLICK_EXCERPT_MS, TAP_TEMPO_PRESSES, TEMPO_RATE, Tempo, click_excerpt, tap_tempo,
};
use usdx_edit::new_song::{Grid, bpm_text, grid_bpm};

use super::new_song::NewSongDraft;

/// The lowest and highest tempo the typed field takes.
pub const TYPED_MIN: f64 = 30.0;
pub const TYPED_MAX: f64 = 300.0;

/// The note grids in the order of the step's buttons.
pub const GRIDS: [Grid; 3] = [Grid::Coarse, Grid::Fine, Grid::VeryFine];

/// The span between two time labels of the strip in milliseconds.
const LABEL_STEP_MS: f64 = 2000.0;

/// The state of the tempo detection.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TempoJob {
    /// Not started for the current song audio.
    Idle,
    /// Running, with its progress from 0 to 1.
    Running(f64),
    /// A tempo was found.
    Found,
    /// The detection found none or refused the audio.
    NotFound,
}

/// One beat tick of the strip: its place from 0 to 1 and whether it is a
/// full-height tick (every fourth beat).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripTick {
    pub x: f64,
    pub full: bool,
}

/// The strip under the tempo: one peak per column, the beat ticks and the
/// time labels (place from 0 to 1, text).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Strip {
    pub peaks: Vec<f32>,
    pub ticks: Vec<StripTick>,
    pub labels: Vec<(f64, String)>,
}

/// The timing step's state beside the draft.
#[derive(Clone, Debug)]
pub struct Timing {
    job: TempoJob,
    samples: Arc<Vec<f32>>,
    base: Option<f64>,
    first_beat_ms: f64,
    presses: Option<Vec<f64>>,
}

impl Default for Timing {
    fn default() -> Timing {
        Timing {
            job: TempoJob::Idle,
            samples: Arc::new(Vec::new()),
            base: None,
            first_beat_ms: 0.0,
            presses: None,
        }
    }
}

impl Timing {
    /// job is the detection state.
    pub fn job(&self) -> TempoJob {
        self.job
    }

    /// needs_detection tells whether the detection has not run for the
    /// current song audio.
    pub fn needs_detection(&self) -> bool {
        self.job == TempoJob::Idle
    }

    /// begin marks the detection as running.
    pub fn begin(&mut self) {
        self.job = TempoJob::Running(0.0);
    }

    /// progress moves the running detection.
    pub fn progress(&mut self, fraction: f64) {
        if let TempoJob::Running(_) = self.job {
            self.job = TempoJob::Running(fraction.clamp(0.0, 1.0));
        }
    }

    /// finish takes the detection's samples and result; a found tempo is
    /// chosen when the draft has none yet.
    pub fn finish(
        &mut self,
        draft: &mut NewSongDraft,
        samples: Vec<f32>,
        result: Result<Option<Tempo>, String>,
    ) {
        self.samples = Arc::new(samples);
        match result {
            Ok(Some(tempo)) => {
                let bpm = one_decimal(tempo.bpm);
                self.job = TempoJob::Found;
                self.base = Some(bpm);
                self.first_beat_ms = tempo.beats_ms.first().copied().unwrap_or(0.0).max(0.0);
                if draft.tempo.is_none() {
                    draft.tempo = Some(bpm);
                }
            }
            Ok(None) | Err(_) => {
                self.job = TempoJob::NotFound;
                self.base = None;
                self.first_beat_ms = 0.0;
            }
        }
    }

    /// reset forgets the detection (another song audio).
    pub fn reset(&mut self) {
        *self = Timing::default();
    }

    /// base is the tempo of the middle button: the detected or tapped one.
    pub fn base(&self) -> Option<f64> {
        self.base
    }

    /// first_beat_ms is where the strip, the clicks and Tap tempo start.
    pub fn first_beat_ms(&self) -> f64 {
        self.first_beat_ms
    }

    /// samples are the decoded song audio at the tempo rate.
    pub fn samples(&self) -> Arc<Vec<f32>> {
        Arc::clone(&self.samples)
    }

    /// choices are the half, base and double tempos of the buttons.
    pub fn choices(&self) -> Option<[f64; 3]> {
        self.base
            .map(|base| [one_decimal(base / 2.0), base, one_decimal(base * 2.0)])
    }

    /// choose sets the song's tempo (a button).
    pub fn choose(&mut self, draft: &mut NewSongDraft, tempo: f64) {
        if tempo.is_finite() && tempo > 0.0 {
            draft.tempo = Some(one_decimal(tempo));
        }
    }

    /// type_tempo takes the typed field's text: a number from 30.0 to
    /// 300.0, kept to one decimal.
    pub fn type_tempo(&mut self, draft: &mut NewSongDraft, text: &str) -> bool {
        match text.trim().parse::<f64>() {
            Ok(tempo) if (TYPED_MIN..=TYPED_MAX).contains(&tempo) => {
                draft.tempo = Some(one_decimal(tempo));
                true
            }
            _ => false,
        }
    }

    /// start_tap_tempo begins Tap tempo and returns where the playback
    /// starts: the first beat.
    pub fn start_tap_tempo(&mut self) -> f64 {
        self.presses = Some(Vec::new());
        self.first_beat_ms
    }

    /// tapping tells whether Tap tempo runs.
    pub fn tapping(&self) -> bool {
        self.presses.is_some()
    }

    /// tap_press records a press (audio milliseconds, latency removed);
    /// the eighth sets the tempo, the middle button and the first beat and
    /// ends Tap tempo (true).
    pub fn tap_press(&mut self, draft: &mut NewSongDraft, position_ms: f64) -> bool {
        let Some(presses) = self.presses.as_mut() else {
            return false;
        };
        presses.push(position_ms);
        if presses.len() < TAP_TEMPO_PRESSES {
            return false;
        }
        let presses = self.presses.take().unwrap_or_default();
        let Some(tempo) = tap_tempo(&presses) else {
            return true;
        };
        let tempo = one_decimal(tempo);
        self.base = Some(tempo);
        self.first_beat_ms = presses[0].max(0.0);
        draft.tempo = Some(tempo);
        true
    }

    /// cancel_tap_tempo ends Tap tempo without a change.
    pub fn cancel_tap_tempo(&mut self) {
        self.presses = None;
    }

    /// description is the line under the tempo.
    pub fn description(&self, draft: &NewSongDraft) -> String {
        if let Some(presses) = &self.presses {
            return format!(
                "Tap tempo: press Space on every beat · {} of {TAP_TEMPO_PRESSES}",
                presses.len()
            );
        }
        if draft.tempo.is_some() {
            String::from("Check the tempo with the clicks before you go on.")
        } else {
            String::from("Tap the tempo or type it.")
        }
    }

    /// strip gives the 10 s from the first beat in `columns` peaks, the
    /// ticks of the chosen tempo and the labels every 2 s.
    pub fn strip(&self, draft: &NewSongDraft, columns: usize) -> Strip {
        let start = self.first_beat_ms;
        let per_ms = f64::from(TEMPO_RATE) / 1000.0;
        let peaks = (0..columns)
            .map(|column| {
                let from = start + CLICK_EXCERPT_MS * column as f64 / columns as f64;
                let to = start + CLICK_EXCERPT_MS * (column + 1) as f64 / columns as f64;
                let from = ((from * per_ms) as usize).min(self.samples.len());
                let to = ((to * per_ms) as usize).min(self.samples.len());
                self.samples[from..to]
                    .iter()
                    .fold(0.0_f32, |peak, sample| peak.max(sample.abs()))
            })
            .collect();
        let mut ticks = Vec::new();
        if let Some(tempo) = draft.tempo.filter(|tempo| *tempo > 0.0) {
            let beat_ms = 60000.0 / tempo;
            let mut index = 0_usize;
            loop {
                let offset = index as f64 * beat_ms;
                if offset >= CLICK_EXCERPT_MS - 1e-9 {
                    break;
                }
                ticks.push(StripTick {
                    x: offset / CLICK_EXCERPT_MS,
                    full: index.is_multiple_of(4),
                });
                index += 1;
            }
        }
        let mut labels = Vec::new();
        let mut at = (start / LABEL_STEP_MS).ceil() * LABEL_STEP_MS;
        while at <= start + CLICK_EXCERPT_MS + 1e-9 {
            labels.push(((at - start) / CLICK_EXCERPT_MS, tenths_time(at)));
            at += LABEL_STEP_MS;
        }
        Strip {
            peaks,
            ticks,
            labels,
        }
    }

    /// click_samples mixes the clicks excerpt at the chosen tempo (UI_SPEC
    /// 4.13: the song at half level, the click at half level).
    pub fn click_samples(&self, draft: &NewSongDraft) -> Vec<f32> {
        click_excerpt(
            &self.samples,
            self.first_beat_ms,
            draft.tempo.unwrap_or_default(),
        )
    }
}

/// tempo_text writes a tempo with one decimal ("112.0").
pub fn tempo_text(tempo: f64) -> String {
    format!("{tempo:.1}")
}

/// grid_beat_ms is the length of one UltraStar beat at the tempo and grid.
pub fn grid_beat_ms(tempo: f64, grid: Grid) -> f64 {
    15000.0 / grid_bpm(tempo, grid)
}

/// grid_label is a note grid button's text ("Fine · 67.0 ms"); without a
/// tempo the name only.
pub fn grid_label(tempo: Option<f64>, grid: Grid) -> String {
    let name = match grid {
        Grid::Coarse => "Coarse",
        Grid::Fine => "Fine",
        Grid::VeryFine => "Very fine",
    };
    match tempo.filter(|tempo| *tempo > 0.0) {
        Some(tempo) => format!("{name} · {:.1} ms", one_decimal(grid_beat_ms(tempo, grid))),
        None => name.to_string(),
    }
}

/// grid_text is the note grid card's text under the buttons.
pub fn grid_text(tempo: Option<f64>, grid: Grid) -> String {
    const ADVICE: &str = "Fine suits most songs; very fine keeps fast syllables apart.";
    let Some(tempo) = tempo.filter(|tempo| *tempo > 0.0) else {
        return ADVICE.to_string();
    };
    let per = match grid {
        Grid::Coarse => "one grid beat",
        Grid::Fine => "two grid beats",
        Grid::VeryFine => "four grid beats",
    };
    format!(
        "Writes #BPM:{} ({per} per sixteenth note). {ADVICE}",
        bpm_text(grid_bpm(tempo, grid))
    )
}

/// one_decimal rounds to one decimal, a tie away from zero (31.25 gives
/// 31.3, where the formatter alone would give 31.2).
fn one_decimal(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

/// tenths_time writes a time to the tenth of a second ("0:12.0"), as the
/// strip labels, the tap lane's labels and the tap status line show it.
pub fn tenths_time(ms: f64) -> String {
    let tenths = (ms / 100.0).round() as i64;
    format!("{}:{:02}.{}", tenths / 600, (tenths / 10) % 60, tenths % 10)
}
