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
//! go to QML as JSON. The bridge only converts and runs the jobs.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use usdx_audio::Pitch;
use usdx_audio::probe::AudioProbe;
use usdx_edit::new_song::DraftTap;
use usdx_edit::syllabify::{Lang, has_splits, languages};
use usdx_format::bytes::decode;

use super::line_text::json_string;
use super::new_song::{MediaKind, NewSongDraft, Step};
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
        }
    }

    /// reset starts a new draft; a running pitch detection becomes stale.
    pub fn reset(&mut self) {
        let home = self.home.take();
        let next_id = self.pitch_id + 1;
        *self = NewSongPage::new(home);
        self.pitch_id = next_id;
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
