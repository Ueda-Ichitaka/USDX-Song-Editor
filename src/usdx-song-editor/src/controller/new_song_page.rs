//! The state of the new-song page around its draft (UI_SPEC 4.13, task
//! P10-06).
//!
//! About me: a NewSongPage holds the draft and what the page needs beyond
//! it: the probe result of each audio row, which song information the user
//! typed (the tags never overwrite it), the Rules language of the lyrics
//! (it follows #LANGUAGE until the user picks one), the background pitch
//! detection with its job id (a stale result is ignored) and the notice of
//! dropped taps. A media change returns what the bridge starts on worker
//! threads: the probe of an audio file and the pitch detection of a new
//! pitch source (the vocals track, else the song audio). Arriving lyrics (a
//! paste into the empty field, Load from file) are split with the rules,
//! typing is not; Split again splits the whole text anew. The page's lists
//! go to QML as JSON. For steps 4 to 6 (task P10-07) it holds the timing
//! (the tempo detection, run once per song audio with its job id, and Tap
//! tempo), the tap session of step 5 (closed by edited lyrics and another
//! song audio, since both change what is tapped) and the Create error. The
//! bridge only converts and runs the jobs.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use usdx_audio::Pitch;
use usdx_audio::probe::AudioProbe;
use usdx_audio::tempo::Tempo;
use usdx_edit::new_song::{DraftTap, Grid};
use usdx_edit::syllabify::{Lang, has_splits, languages};
use usdx_format::bytes::decode;

use super::line_text::json_string;
use super::new_song::{MediaKind, NewSongDraft, Step};
use super::new_song_summary::{create_summary, pitch_waiting_text};
use super::new_song_tap::{NewSongTap, NewTapState};
use super::new_song_tap_view::{playback_label, tap_lane, tap_line, tap_status, taps_label};
use super::new_song_timing::{GRIDS, TempoJob, Timing, grid_label, grid_text, tempo_text};
use super::new_song_view::{
    PitchJob, arriving_lyrics, counts_label, dropped_taps_text, is_arrival, job_line,
    lyrics_preview, plan_preview, prefill, probe_line, rules_for, split_again,
};

/// One field of the song information (step 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InfoField {
    Artist,
    Title,
    Language,
    Year,
    Genre,
    Creator,
}

/// How the step bar draws a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepMark {
    /// Before the current step: filled, a link back.
    Done,
    Current,
    /// After the current step: not clickable.
    Later,
}

/// A pitch detection for the bridge to run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PitchRequest {
    pub id: u64,
    pub path: PathBuf,
}

/// A tempo detection for the bridge to run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TempoRequest {
    pub id: u64,
    pub path: PathBuf,
}

/// What a media change asks the bridge to start.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MediaChange {
    /// The audio file to probe.
    pub probe: Option<PathBuf>,
    /// The pitch detection of a new pitch source; the running one is
    /// stale from now on.
    pub pitch: Option<PitchRequest>,
}

/// The probe state of one audio row.
#[derive(Clone, Debug, PartialEq)]
enum ProbeState {
    Pending,
    Done(AudioProbe),
    Failed,
}

/// The new-song page's state; see the module comment.
pub struct NewSongPage {
    draft: NewSongDraft,
    home: Option<PathBuf>,
    probes: HashMap<MediaKind, (PathBuf, ProbeState)>,
    typed: Vec<InfoField>,
    rules: Option<Lang>,
    rules_chosen: bool,
    pitch_job: PitchJob,
    pitch_id: u64,
    pitch_path: Option<PathBuf>,
    dropped: usize,
    timing: Timing,
    tempo_id: u64,
    tap: Option<NewSongTap>,
    create_error: Option<String>,
}

impl NewSongPage {
    /// new starts an empty page; `home` writes paths with `~`.
    pub fn new(home: Option<PathBuf>) -> NewSongPage {
        NewSongPage {
            draft: NewSongDraft::default(),
            home,
            probes: HashMap::new(),
            typed: Vec::new(),
            rules: None,
            rules_chosen: false,
            pitch_job: PitchJob::Idle,
            pitch_id: 0,
            pitch_path: None,
            dropped: 0,
            timing: Timing::default(),
            tempo_id: 0,
            tap: None,
            create_error: None,
        }
    }

    /// reset starts a new draft; a running pitch or tempo detection
    /// becomes stale.
    pub fn reset(&mut self) {
        let home = self.home.take();
        let next_pitch = self.pitch_id + 1;
        let next_tempo = self.tempo_id + 1;
        *self = NewSongPage::new(home);
        self.pitch_id = next_pitch;
        self.tempo_id = next_tempo;
    }

    /// The draft.
    pub fn draft(&self) -> &NewSongDraft {
        &self.draft
    }

    /// The draft for the tap session and the tempo of the later steps.
    pub fn draft_mut(&mut self) -> &mut NewSongDraft {
        &mut self.draft
    }

    /// The home folder paths are written against.
    pub fn home(&self) -> Option<&Path> {
        self.home.as_deref()
    }

    /// set_media sets or clears a media row and says what to start: the
    /// probe of an audio file and, when the pitch source changed, its
    /// detection.
    pub fn set_media(&mut self, kind: MediaKind, path: Option<PathBuf>) -> MediaChange {
        if kind == MediaKind::Audio && self.draft.media(kind) != path.as_deref() {
            self.timing.reset();
            self.tempo_id += 1;
            self.tap = None;
        }
        self.draft.set_media(kind, path.clone());
        let audio_row = matches!(
            kind,
            MediaKind::Audio | MediaKind::Vocals | MediaKind::Instrumental
        );
        let mut change = MediaChange::default();
        match path {
            Some(path) if audio_row => {
                self.probes
                    .insert(kind, (path.clone(), ProbeState::Pending));
                change.probe = Some(path);
            }
            _ => {
                self.probes.remove(&kind);
            }
        }
        let source = self.draft.pitch_source();
        if source != self.pitch_path {
            self.pitch_id += 1;
            self.pitch_path = source.clone();
            match source {
                Some(path) => {
                    self.pitch_job = PitchJob::Running(0.0);
                    change.pitch = Some(PitchRequest {
                        id: self.pitch_id,
                        path,
                    });
                }
                None => self.pitch_job = PitchJob::Idle,
            }
        }
        change
    }

    /// probe_finished takes a probe result for the file of a row; a result
    /// for a file the row no longer holds is ignored. The song audio's
    /// result decides whether it plays and fills the untyped song
    /// information.
    pub fn probe_finished(
        &mut self,
        kind: MediaKind,
        path: &Path,
        result: Result<AudioProbe, String>,
    ) {
        match self.probes.get(&kind) {
            Some((current, _)) if current == path => {}
            _ => return,
        }
        let state = match &result {
            Ok(probe) => ProbeState::Done(probe.clone()),
            Err(_) => ProbeState::Failed,
        };
        self.probes.insert(kind, (path.to_path_buf(), state));
        if kind != MediaKind::Audio {
            return;
        }
        self.draft.set_audio_playable(result.is_ok());
        let filled = prefill(result.as_ref().ok(), path);
        for (field, value) in [
            (InfoField::Artist, filled.artist),
            (InfoField::Title, filled.title),
            (InfoField::Language, filled.language),
        ] {
            if let Some(value) = value
                && !self.typed.contains(&field)
            {
                self.store_field(field, &value);
            }
        }
    }

    /// media_text is a row's path with `~`, or empty.
    pub fn media_text(&self, kind: MediaKind) -> String {
        self.draft
            .media(kind)
            .map(|path| super::new_song_view::display_path(path, self.home.as_deref()))
            .unwrap_or_default()
    }

    /// media_line is the probe line under an audio row, empty while the
    /// probe runs, after it failed and for the other rows.
    pub fn media_line(&self, kind: MediaKind) -> String {
        match self.probes.get(&kind) {
            Some((_, ProbeState::Done(probe))) => probe_line(kind, probe),
            _ => String::new(),
        }
    }

    /// media_failed tells whether the row's file cannot be played.
    pub fn media_failed(&self, kind: MediaKind) -> bool {
        matches!(self.probes.get(&kind), Some((_, ProbeState::Failed)))
    }

    /// set_field stores a typed value; the tags never overwrite it again.
    pub fn set_field(&mut self, field: InfoField, value: &str) {
        if !self.typed.contains(&field) {
            self.typed.push(field);
        }
        self.store_field(field, value);
    }

    /// store_field writes a field into the draft; the language moves the
    /// Rules preset until the user picks the rules.
    fn store_field(&mut self, field: InfoField, value: &str) {
        let value = value.to_owned();
        match field {
            InfoField::Artist => self.draft.artist = value,
            InfoField::Title => self.draft.title = value,
            InfoField::Language => {
                if !self.rules_chosen {
                    self.rules = rules_for(&value);
                }
                self.draft.language = value;
            }
            InfoField::Year => self.draft.year = value,
            InfoField::Genre => self.draft.genre = value,
            InfoField::Creator => self.draft.creator = value,
        }
    }

    /// field reads a field.
    pub fn field(&self, field: InfoField) -> &str {
        match field {
            InfoField::Artist => &self.draft.artist,
            InfoField::Title => &self.draft.title,
            InfoField::Language => &self.draft.language,
            InfoField::Year => &self.draft.year,
            InfoField::Genre => &self.draft.genre,
            InfoField::Creator => &self.draft.creator,
        }
    }

    /// set_songs_folder sets the songs folder of step 2.
    pub fn set_songs_folder(&mut self, folder: Option<PathBuf>) {
        self.draft.songs_folder = folder;
    }

    /// The Rules language of the lyrics; None splits nothing.
    pub fn rules(&self) -> Option<Lang> {
        self.rules
    }

    /// set_rules is the user's pick of the Rules combo.
    pub fn set_rules(&mut self, rules: Option<Lang>) {
        self.rules = rules;
        self.rules_chosen = true;
    }

    /// edit_lyrics takes the text field's new text and returns the text the
    /// field shows: arriving text is split with the rules.
    pub fn edit_lyrics(&mut self, text: &str) -> String {
        let text = if is_arrival(self.draft.lyrics(), text) {
            arriving_lyrics(text, self.rules)
        } else {
            text.to_owned()
        };
        self.store_lyrics(&text);
        text
    }

    /// store_lyrics stores the text and remembers the taps it dropped.
    fn store_lyrics(&mut self, text: &str) {
        if text != self.draft.lyrics() {
            self.tap = None;
        }
        self.dropped = self.draft.set_lyrics(text);
    }

    /// needs_split_confirmation tells whether Split again replaces splits
    /// and asks first.
    pub fn needs_split_confirmation(&self) -> bool {
        has_splits(self.draft.lyrics())
    }

    /// split_again removes every `|` and splits the text anew.
    pub fn split_again(&mut self) -> String {
        let text = split_again(self.draft.lyrics(), self.rules);
        self.store_lyrics(&text);
        text
    }

    /// load_lyrics replaces the text with a text file (UTF-8 or
    /// Windows-1252, as the byte layer decides), split with the rules.
    pub fn load_lyrics(&mut self, path: &Path) -> Result<String, String> {
        let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
        let decoded = decode(&bytes).map_err(|error| error.to_string())?;
        let lines: Vec<&str> = decoded
            .lines
            .iter()
            .map(|line| line.text.as_str())
            .collect();
        let text = arriving_lyrics(lines.join("\n").trim_end_matches('\n'), self.rules);
        self.store_lyrics(&text);
        Ok(text)
    }

    /// dropped_text is the notice of the last lyrics edit's dropped taps.
    pub fn dropped_text(&self) -> Option<String> {
        dropped_taps_text(self.dropped)
    }

    /// push_tap records a tap for the next syllable.
    pub fn push_tap(&mut self, tap: DraftTap) -> bool {
        self.draft.push_tap(tap)
    }

    /// The background pitch detection.
    pub fn pitch_job(&self) -> &PitchJob {
        &self.pitch_job
    }

    /// vocals_pitch tells whether the pitch comes from the vocals track.
    pub fn vocals_pitch(&self) -> bool {
        self.draft.media(MediaKind::Vocals).is_some()
    }

    /// pitch_progress moves the running job's progress.
    pub fn pitch_progress(&mut self, id: u64, fraction: f64) {
        if id == self.pitch_id && matches!(self.pitch_job, PitchJob::Running(_)) {
            self.pitch_job = PitchJob::Running(fraction);
        }
    }

    /// pitch_finished takes the running job's result; a failure leaves the
    /// draft without pitch, done.
    pub fn pitch_finished(&mut self, id: u64, result: Result<Pitch, String>) {
        if id != self.pitch_id {
            return;
        }
        match result {
            Ok(pitch) => {
                self.draft.set_pitch(Some(pitch));
                self.pitch_job = PitchJob::Ready;
            }
            Err(reason) => {
                self.draft.set_pitch(None);
                self.pitch_job = PitchJob::Failed(reason);
            }
        }
    }

    /// hold_pitch pins the job line at a running fraction and makes the
    /// running detection stale (the screenshot demo states).
    pub fn hold_pitch(&mut self, fraction: f64) {
        self.pitch_id += 1;
        self.pitch_job = PitchJob::Running(fraction);
    }

    /// job_line is the footer's background job line.
    pub fn job_line(&self) -> String {
        job_line(&self.pitch_job, self.vocals_pitch())
    }

    /// The timing step's state.
    pub fn timing(&self) -> &Timing {
        &self.timing
    }

    /// tempo_request starts the tempo detection of the song audio unless it
    /// ran (or runs) for it already.
    pub fn tempo_request(&mut self) -> Option<TempoRequest> {
        let path = self.draft.media(MediaKind::Audio)?.to_path_buf();
        if !self.timing.needs_detection() {
            return None;
        }
        self.timing.begin();
        self.tempo_id += 1;
        Some(TempoRequest {
            id: self.tempo_id,
            path,
        })
    }

    /// tempo_progress moves the running detection's progress.
    pub fn tempo_progress(&mut self, id: u64, fraction: f64) {
        if id == self.tempo_id {
            self.timing.progress(fraction);
        }
    }

    /// tempo_finished takes the running detection's samples and result.
    pub fn tempo_finished(
        &mut self,
        id: u64,
        samples: Vec<f32>,
        result: Result<Option<Tempo>, String>,
    ) {
        if id == self.tempo_id {
            self.timing.finish(&mut self.draft, samples, result);
        }
    }

    /// hold_tempo pins a found tempo on the detection's samples and makes
    /// the running detection stale (the screenshot demo states).
    pub fn hold_tempo(&mut self, bpm: f64, first_beat_ms: f64) {
        self.tempo_id += 1;
        let samples = self.timing.samples().as_ref().clone();
        self.draft.tempo = None;
        self.timing.finish(
            &mut self.draft,
            samples,
            Ok(Some(Tempo {
                bpm,
                beats_ms: vec![first_beat_ms],
            })),
        );
    }

    /// choose_tempo sets the tempo from a half / detected / double button.
    pub fn choose_tempo(&mut self, tempo: f64) {
        self.timing.choose(&mut self.draft, tempo);
    }

    /// type_tempo takes the typed tempo (30.0 to 300.0).
    pub fn type_tempo(&mut self, text: &str) -> bool {
        self.timing.type_tempo(&mut self.draft, text)
    }

    /// set_grid sets the note grid.
    pub fn set_grid(&mut self, grid: Grid) {
        self.draft.grid = grid;
    }

    /// start_tap_tempo begins Tap tempo; it returns where the playback
    /// starts.
    pub fn start_tap_tempo(&mut self) -> f64 {
        self.timing.start_tap_tempo()
    }

    /// tap_tempo_press records a Tap tempo press; true when it ended.
    pub fn tap_tempo_press(&mut self, position_ms: f64) -> bool {
        self.timing.tap_press(&mut self.draft, position_ms)
    }

    /// cancel_tap_tempo ends Tap tempo without a change.
    pub fn cancel_tap_tempo(&mut self) {
        self.timing.cancel_tap_tempo();
    }

    /// open_tap starts the tap session of step 5 at a speed; the taps stay
    /// in the draft, so a new session goes on where the last one stopped.
    pub fn open_tap(&mut self, rate: f64, latency_ms: f64, preroll_ms: f64) {
        self.tap = Some(NewSongTap::new(&self.draft, rate, latency_ms, preroll_ms));
    }

    /// The tap session, while step 5 holds one.
    pub fn tap(&self) -> Option<&NewSongTap> {
        self.tap.as_ref()
    }

    /// tap_running tells whether a run plays (pre-roll or recording).
    pub fn tap_running(&self) -> bool {
        self.tap
            .as_ref()
            .is_some_and(|tap| matches!(tap.state(), NewTapState::PreRoll | NewTapState::Recording))
    }

    /// tap_key_down forwards a Space press; Some is where the player seeks
    /// to start a run.
    pub fn tap_key_down(&mut self, position: f64, auto_repeat: bool) -> Option<f64> {
        let tap = self.tap.as_mut()?;
        tap.key_down(&mut self.draft, position, auto_repeat)
    }

    /// tap_key_up forwards a Space release.
    pub fn tap_key_up(&mut self, position: f64) {
        if let Some(tap) = self.tap.as_mut() {
            tap.key_up(&mut self.draft, position);
        }
    }

    /// tap_tick forwards the playback position.
    pub fn tap_tick(&mut self, position: f64) {
        if let Some(tap) = self.tap.as_mut() {
            tap.tick(position);
        }
    }

    /// tap_undo takes the held press back, else the last tap.
    pub fn tap_undo(&mut self) {
        if let Some(tap) = self.tap.as_mut() {
            tap.undo_tap(&mut self.draft);
        }
    }

    /// tap_stop ends the run and keeps the taps.
    pub fn tap_stop(&mut self, position: f64) {
        if let Some(tap) = self.tap.as_mut() {
            tap.stop(&mut self.draft, position);
        }
    }

    /// The error of the last failed Create, until the next try.
    pub fn create_error(&self) -> Option<&str> {
        self.create_error.as_deref()
    }

    /// set_create_error shows or clears the Create error.
    pub fn set_create_error(&mut self, error: Option<String>) {
        self.create_error = error;
    }

    /// step_marks draws the step bar: the steps before the current one are
    /// done.
    pub fn step_marks(&self) -> [StepMark; 6] {
        let current = self.draft.step().index();
        std::array::from_fn(|index| match index.cmp(&current) {
            std::cmp::Ordering::Less => StepMark::Done,
            std::cmp::Ordering::Equal => StepMark::Current,
            std::cmp::Ordering::Greater => StepMark::Later,
        })
    }

    /// go_to opens a step whose steps before are complete.
    pub fn go_to(&mut self, step: Step) -> bool {
        self.draft.go_to(step)
    }

    /// go_next opens the next step when the current one is complete.
    pub fn go_next(&mut self) -> bool {
        self.draft.go_next()
    }

    /// go_back opens the step before.
    pub fn go_back(&mut self) -> bool {
        self.draft.go_back()
    }

    /// plan_json is the folder preview for QML: parent, folder, files
    /// (name, isNew) and the error line (empty without one).
    pub fn plan_json(&self) -> String {
        let preview = plan_preview(&self.draft, self.home.as_deref());
        let files: Vec<String> = preview
            .files
            .iter()
            .map(|(name, is_new)| format!("{{\"name\":{},\"isNew\":{is_new}}}", json_string(name)))
            .collect();
        format!(
            "{{\"parent\":{},\"folder\":{},\"files\":[{}],\"error\":{}}}",
            json_string(&preview.parent),
            json_string(&preview.folder),
            files.join(","),
            json_string(preview.error.as_deref().unwrap_or(""))
        )
    }

    /// timing_json is the timing step for QML: the detection, the tempo
    /// and its buttons, the description, the strip in `columns` peaks and
    /// the note grid.
    pub fn timing_json(&self, columns: usize) -> String {
        let timing = &self.timing;
        let (job, progress) = match timing.job() {
            TempoJob::Idle => ("idle", 0.0),
            TempoJob::Running(fraction) => ("running", fraction),
            TempoJob::Found => ("found", 1.0),
            TempoJob::NotFound => ("none", 1.0),
        };
        let tempo = self.draft.tempo;
        let choices = timing.choices().unwrap_or_default();
        let has_choices = timing.choices().is_some();
        let chosen = tempo
            .filter(|_| has_choices)
            .and_then(|tempo| {
                choices
                    .iter()
                    .position(|choice| (choice - tempo).abs() < 1e-9)
            })
            .map_or(-1, |index| index as i64);
        let numbers = |values: &[f64]| {
            values
                .iter()
                .map(|value| format!("{value}"))
                .collect::<Vec<_>>()
                .join(",")
        };
        let choice_list: &[f64] = if has_choices { &choices } else { &[] };
        let strip = timing.strip(&self.draft, columns);
        let peaks: Vec<String> = strip
            .peaks
            .iter()
            .map(|peak| format!("{}", (f64::from(*peak) * 1000.0).round() / 1000.0))
            .collect();
        let ticks: Vec<String> = strip
            .ticks
            .iter()
            .map(|tick| format!("{{\"x\":{},\"full\":{}}}", tick.x, tick.full))
            .collect();
        let grid = GRIDS
            .iter()
            .position(|grid| *grid == self.draft.grid)
            .unwrap_or(1);
        format!(
            "{{\"job\":\"{job}\",\"progress\":{progress},\"tempo\":{},\"choices\":[{}],\"choiceTexts\":[{}],\"chosen\":{chosen},\"description\":{},\"peaks\":[{}],\"ticks\":[{}],\"labels\":[{}],\"grid\":{grid},\"grids\":[{}],\"gridText\":{},\"tapping\":{}}}",
            json_string(&tempo.map(tempo_text).unwrap_or_default()),
            numbers(choice_list),
            choice_list
                .iter()
                .map(|choice| json_string(&tempo_text(*choice)))
                .collect::<Vec<_>>()
                .join(","),
            json_string(&timing.description(&self.draft)),
            peaks.join(","),
            ticks.join(","),
            labels_json(&strip.labels),
            GRIDS
                .iter()
                .map(|grid| json_string(&grid_label(tempo, *grid)))
                .collect::<Vec<_>>()
                .join(","),
            json_string(&grid_text(tempo, self.draft.grid)),
            timing.tapping()
        )
    }

    /// tap_json is the tap step for QML at the playback position: the
    /// status line, the current line, the next line, the labels and the
    /// lane over `span_ms`; "null" without a tap session or syllables.
    pub fn tap_json(&self, position_ms: f64, span_ms: f64) -> String {
        let Some(tap) = self.tap.as_ref() else {
            return String::from("null");
        };
        let Some(line) = tap_line(&self.draft, tap) else {
            return String::from("null");
        };
        let syllables: Vec<String> = line
            .syllables
            .iter()
            .map(|(text, word_end)| {
                format!("{{\"text\":{},\"wordEnd\":{word_end}}}", json_string(text))
            })
            .collect();
        let lane = tap_lane(&self.draft, tap, position_ms, span_ms);
        let bars: Vec<String> = lane
            .bars
            .iter()
            .map(|(start, end)| format!("[{start},{end}]"))
            .collect();
        let breaks: Vec<String> = lane.breaks.iter().map(|at| format!("{at}")).collect();
        format!(
            "{{\"status\":{},\"number\":{},\"syllables\":[{}],\"tapped\":{},\"held\":{},\"next\":{},\"taps\":{},\"playback\":{},\"running\":{},\"finished\":{},\"lane\":{{\"playhead\":{},\"bars\":[{}],\"breaks\":[{}],\"labels\":[{}]}}}}",
            json_string(&tap_status(&self.draft, tap, position_ms)),
            line.number,
            syllables.join(","),
            line.tapped,
            tap.held_ms().is_some(),
            json_string(&line.next),
            json_string(&taps_label(&self.draft, tap)),
            json_string(&playback_label(tap.rate())),
            self.tap_running(),
            tap.state() == NewTapState::Finished,
            lane.playhead,
            bars.join(","),
            breaks.join(","),
            labels_json(&lane.labels)
        )
    }

    /// create_json is the Create step for QML; "null" while the song
    /// cannot be built.
    pub fn create_json(&self) -> String {
        let Some(summary) = create_summary(&self.draft, self.home.as_deref()) else {
            return String::from("null");
        };
        let waiting = if self.draft.pitch_done() {
            String::new()
        } else {
            let fraction = match self.pitch_job {
                PitchJob::Running(fraction) => fraction,
                _ => 0.0,
            };
            pitch_waiting_text(fraction)
        };
        let pitch = summary.pitch.map_or_else(
            || String::from("null"),
            |shares| {
                format!(
                    "{{\"detected\":{},\"borrowed\":{},\"detectedText\":{},\"borrowedText\":{}}}",
                    shares.detected,
                    shares.borrowed,
                    json_string(&shares.detected_text),
                    json_string(&shares.borrowed_text)
                )
            },
        );
        format!(
            "{{\"name\":{},\"info\":{},\"bpm\":{},\"gap\":{},\"pitchSource\":{},\"waiting\":{},\"pitch\":{pitch},\"folder\":{},\"files\":{},\"error\":{}}}",
            json_string(&summary.name),
            json_string(&summary.info),
            json_string(&summary.bpm),
            json_string(&summary.gap),
            json_string(&summary.pitch_source),
            json_string(&waiting),
            json_string(&summary.folder),
            json_string(&summary.files),
            json_string(self.create_error.as_deref().unwrap_or(""))
        )
    }

    /// preview_json is the lyrics preview for QML, one entry per sung line
    /// with its number, syllable count, whether the text cursor stands in
    /// it (`cursor_line`, from 0) and its syllables.
    pub fn preview_json(&self, cursor_line: Option<usize>) -> String {
        let lines: Vec<String> = lyrics_preview(self.draft.lyrics())
            .iter()
            .enumerate()
            .map(|(index, line)| {
                let syllables: Vec<String> = line
                    .syllables
                    .iter()
                    .map(|syllable| {
                        format!(
                            "{{\"text\":{},\"wordEnd\":{},\"held\":{}}}",
                            json_string(&syllable.text),
                            syllable.word_end,
                            syllable.held
                        )
                    })
                    .collect();
                format!(
                    "{{\"number\":{},\"count\":{},\"current\":{},\"syllables\":[{}]}}",
                    line.number,
                    line.syllables.len(),
                    cursor_line == Some(index),
                    syllables.join(",")
                )
            })
            .collect();
        format!("[{}]", lines.join(","))
    }

    /// counts_label is the preview's section label.
    pub fn counts_label(&self) -> String {
        counts_label(self.draft.syllables().len(), self.draft.syllable_count())
    }

    /// languages_json lists the names of the languages with rules, for the
    /// #LANGUAGE and Rules combos.
    pub fn languages_json(&self) -> String {
        let names: Vec<String> = languages()
            .iter()
            .map(|language| json_string(language.name))
            .collect();
        format!("[{}]", names.join(","))
    }

    /// The step the page shows.
    pub fn step(&self) -> Step {
        self.draft.step()
    }
}

/// labels_json writes time labels as `{"x":..,"text":..}` entries.
fn labels_json(labels: &[(f64, String)]) -> String {
    labels
        .iter()
        .map(|(x, text)| format!("{{\"x\":{x},\"text\":{}}}", json_string(text)))
        .collect::<Vec<_>>()
        .join(",")
}
