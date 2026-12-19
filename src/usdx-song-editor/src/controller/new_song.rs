//! About me: the state of the new-song page (plan section 8.9, task P10-04,
//! UI_SPEC 4.13). `NewSongDraft` holds the input of the six steps (the media
//! files, the song information, the songs folder, the lyrics, the tempo and
//! note grid, the taps and the detected pitch), says when each step is
//! complete and which steps may open, names the new folder and its files,
//! builds the song file (`build`, also for the Create step's summary) and
//! creates the song: the files are copied into a hidden sibling folder
//! that is renamed into place at the end, so a failure leaves nothing
//! behind. Nothing is written before `create`.
//!
//! User decisions 2026-12-19: the folder is "Artist - Title" with the
//! Factory's suffixes and `[BG]` for the background; a file used for two
//! roles is copied once, two different files that would get one name block
//! step 2 ("Use one file"); changed lyrics keep the taps up to the first
//! changed syllable ("Keep up to the change"); another song audio drops the
//! taps and the tempo ("Drop taps and tempo").

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use usdx_audio::Pitch;
use usdx_edit::new_song::{
    BuildError, BuiltSong, DraftHeaders, DraftTap, Grid, build_song, grid_bpm,
};
use usdx_edit::text::parse_line_text;

/// The six steps of the page, in order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    #[default]
    Audio,
    Info,
    Lyrics,
    Timing,
    Tap,
    Create,
}

impl Step {
    pub const ALL: [Step; 6] = [
        Step::Audio,
        Step::Info,
        Step::Lyrics,
        Step::Timing,
        Step::Tap,
        Step::Create,
    ];

    /// index gives the step's place, 0 for Audio.
    pub fn index(self) -> usize {
        Step::ALL.iter().position(|step| *step == self).unwrap_or(0)
    }
}

/// The media files of step 1, in the order their names are planned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MediaKind {
    Audio,
    Vocals,
    Instrumental,
    Cover,
    Background,
    Video,
}

impl MediaKind {
    pub const ALL: [MediaKind; 6] = [
        MediaKind::Audio,
        MediaKind::Vocals,
        MediaKind::Instrumental,
        MediaKind::Cover,
        MediaKind::Background,
        MediaKind::Video,
    ];

    /// suffix is the Factory's name suffix of the kind.
    fn suffix(self) -> &'static str {
        match self {
            MediaKind::Audio | MediaKind::Video => "",
            MediaKind::Vocals => " [Vocals]",
            MediaKind::Instrumental => " [Instrumental]",
            MediaKind::Cover => " [CO]",
            MediaKind::Background => " [BG]",
        }
    }
}

/// One file of the new folder: its name, the file it is copied from (None
/// for the song file) and the media kind it serves first (None for the
/// song file).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedFile {
    pub name: String,
    pub source: Option<PathBuf>,
    pub kind: Option<MediaKind>,
}

/// Why the files cannot be named.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PlanError {
    #[error("the artist or the title is empty")]
    NoName,
    #[error("two different files would get the same name")]
    NameClash { first: MediaKind, second: MediaKind },
}

/// Why the song was not created; the message completes "Could not create
/// the song: ".
#[derive(Debug, thiserror::Error)]
pub enum CreateError {
    #[error("step {} is not complete", .0.index() + 1)]
    Incomplete(Step),
    #[error("{0}")]
    Plan(#[from] PlanError),
    #[error("{0}")]
    Build(#[from] BuildError),
    #[error("a folder with this name already exists in \"{}\"", .0.display())]
    Exists(PathBuf),
    #[error("{reason}")]
    Io { reason: String },
}

/// The result of `create`: the song file and the indices (song order) of
/// the notes whose pitch was borrowed, for the review marks.
#[derive(Clone, Debug, PartialEq)]
pub struct CreatedSong {
    pub song_file: PathBuf,
    pub borrowed: Vec<usize>,
}

/// One tap with the syllable it was made for.
#[derive(Clone, Debug, PartialEq)]
struct TappedSyllable {
    text: String,
    tap: DraftTap,
}

/// The input of the new-song page.
#[derive(Clone, Debug, Default)]
pub struct NewSongDraft {
    media: [Option<PathBuf>; 6],
    audio_playable: bool,
    pub title: String,
    pub artist: String,
    pub language: String,
    pub year: String,
    pub genre: String,
    pub creator: String,
    pub songs_folder: Option<PathBuf>,
    lyrics: String,
    pub tempo: Option<f64>,
    pub grid: Grid,
    taps: Vec<TappedSyllable>,
    pitch: Option<Pitch>,
    pitch_done: bool,
    step: Step,
}

impl NewSongDraft {
    /// media gives the file of a kind.
    pub fn media(&self, kind: MediaKind) -> Option<&Path> {
        self.media[kind as usize].as_deref()
    }

    /// set_media sets or clears the file of a kind. Another song audio is
    /// not probed yet and drops the taps and the tempo; another pitch
    /// source (the vocals, else the song audio) waits for its detection.
    pub fn set_media(&mut self, kind: MediaKind, path: Option<PathBuf>) {
        if self.media[kind as usize] == path {
            return;
        }
        let pitch_source = self.pitch_source();
        self.media[kind as usize] = path;
        if kind == MediaKind::Audio {
            self.audio_playable = false;
            self.taps.clear();
            self.tempo = None;
        }
        if self.pitch_source() != pitch_source {
            self.pitch = None;
            self.pitch_done = false;
        }
    }

    /// set_audio_playable records the probe result of the song audio.
    pub fn set_audio_playable(&mut self, playable: bool) {
        self.audio_playable = playable;
    }

    /// pitch_source is the file whose pitch gives the notes their pitch.
    pub fn pitch_source(&self) -> Option<PathBuf> {
        self.media(MediaKind::Vocals)
            .or(self.media(MediaKind::Audio))
            .map(Path::to_path_buf)
    }

    /// set_pitch stores the finished detection (None when it found nothing
    /// or failed).
    pub fn set_pitch(&mut self, pitch: Option<Pitch>) {
        self.pitch = pitch;
        self.pitch_done = true;
    }

    /// pitch_done tells whether the pitch detection of the current source
    /// has finished.
    pub fn pitch_done(&self) -> bool {
        self.pitch_done
    }

    /// lyrics gives the lyrics text of step 3.
    pub fn lyrics(&self) -> &str {
        &self.lyrics
    }

    /// set_lyrics stores the lyrics text and drops the taps from the first
    /// changed syllable on; it returns how many taps went.
    pub fn set_lyrics(&mut self, text: &str) -> usize {
        let kept = self.kept_taps(text);
        let dropped = self.taps.len() - kept;
        self.taps.truncate(kept);
        self.lyrics = text.to_string();
        dropped
    }

    /// taps_dropped_by tells how many taps `set_lyrics(text)` would drop.
    pub fn taps_dropped_by(&self, text: &str) -> usize {
        self.taps.len() - self.kept_taps(text)
    }

    /// kept_taps counts the taps whose syllables lead the new text unchanged.
    fn kept_taps(&self, text: &str) -> usize {
        let syllables = flat_syllables(text);
        self.taps
            .iter()
            .zip(&syllables)
            .take_while(|(tapped, syllable)| tapped.text == **syllable)
            .count()
    }

    /// syllables gives the syllable texts of every non-empty lyrics line.
    pub fn syllables(&self) -> Vec<Vec<String>> {
        line_syllables(&self.lyrics)
    }

    /// syllable_count counts the syllables to tap.
    pub fn syllable_count(&self) -> usize {
        self.syllables().iter().map(Vec::len).sum()
    }

    /// long_lines lists the lines (numbered from 1 among the non-empty
    /// lines) with more syllables than `limit`, with their counts.
    pub fn long_lines(&self, limit: usize) -> Vec<(usize, usize)> {
        self.syllables()
            .iter()
            .enumerate()
            .filter(|(_, line)| line.len() > limit)
            .map(|(index, line)| (index + 1, line.len()))
            .collect()
    }

    /// taps gives the taps in syllable order.
    pub fn taps(&self) -> Vec<DraftTap> {
        self.taps.iter().map(|tapped| tapped.tap).collect()
    }

    /// next_untapped is the index of the next syllable to tap.
    pub fn next_untapped(&self) -> usize {
        self.taps.len()
    }

    /// push_tap records the tap of the next syllable; false when every
    /// syllable has its tap.
    pub fn push_tap(&mut self, tap: DraftTap) -> bool {
        let syllables = flat_syllables(&self.lyrics);
        let Some(text) = syllables.get(self.taps.len()) else {
            return false;
        };
        self.taps.push(TappedSyllable {
            text: text.clone(),
            tap,
        });
        true
    }

    /// undo_tap takes the last tap back.
    pub fn undo_tap(&mut self) {
        self.taps.pop();
    }

    /// has_input tells whether discarding the draft loses lyrics or taps.
    pub fn has_input(&self) -> bool {
        !self.lyrics.trim().is_empty() || !self.taps.is_empty()
    }

    /// complete tells whether a step has everything it needs (UI_SPEC 4.13).
    pub fn complete(&self, step: Step) -> bool {
        match step {
            Step::Audio => self.media(MediaKind::Audio).is_some() && self.audio_playable,
            Step::Info => {
                self.songs_folder.as_deref().is_some_and(Path::is_dir)
                    && self.file_plan().is_ok()
                    && !self.folder_exists()
            }
            Step::Lyrics => self.syllable_count() > 0,
            Step::Timing => self
                .tempo
                .is_some_and(|tempo| tempo.is_finite() && tempo > 0.0),
            Step::Tap => {
                let count = self.syllable_count();
                count > 0 && self.taps.len() == count
            }
            Step::Create => self.pitch_done,
        }
    }

    /// step is the step on screen.
    pub fn step(&self) -> Step {
        self.step
    }

    /// can_open tells whether every step before `step` is complete.
    pub fn can_open(&self, step: Step) -> bool {
        Step::ALL[..step.index()]
            .iter()
            .all(|before| self.complete(*before))
    }

    /// go_to opens a step when every step before it is complete.
    pub fn go_to(&mut self, step: Step) -> bool {
        if !self.can_open(step) {
            return false;
        }
        self.step = step;
        true
    }

    /// go_next opens the following step when the current one is complete.
    pub fn go_next(&mut self) -> bool {
        match Step::ALL.get(self.step.index() + 1) {
            Some(next) => self.go_to(*next),
            None => false,
        }
    }

    /// go_back opens the step before; false on step 1.
    pub fn go_back(&mut self) -> bool {
        match self.step.index().checked_sub(1) {
            Some(before) => {
                self.step = Step::ALL[before];
                true
            }
            None => false,
        }
    }

    /// folder_name is "Artist - Title" made safe for a file name; None
    /// while the artist or the title is empty.
    pub fn folder_name(&self) -> Option<String> {
        let artist = self.artist.trim();
        let title = self.title.trim();
        if artist.is_empty() || title.is_empty() {
            return None;
        }
        let name = safe_file_name(&format!("{artist} - {title}"));
        (!name.is_empty()).then_some(name)
    }

    /// target_folder is the new song folder inside the songs folder.
    pub fn target_folder(&self) -> Option<PathBuf> {
        Some(self.songs_folder.as_ref()?.join(self.folder_name()?))
    }

    /// folder_exists tells whether the new folder's name is taken.
    pub fn folder_exists(&self) -> bool {
        self.target_folder().is_some_and(|folder| folder.exists())
    }

    /// file_plan names every file of the new folder: the song file first,
    /// then one copy per media file in kind order. A file used for several
    /// kinds is copied once under the name of its first kind; two different
    /// files with one name clash.
    pub fn file_plan(&self) -> Result<Vec<PlannedFile>, PlanError> {
        let base = self.folder_name().ok_or(PlanError::NoName)?;
        let mut plan = vec![PlannedFile {
            name: format!("{base}.txt"),
            source: None,
            kind: None,
        }];
        for kind in MediaKind::ALL {
            let Some(source) = self.media(kind) else {
                continue;
            };
            if plan
                .iter()
                .any(|file| file.source.as_deref() == Some(source))
            {
                continue;
            }
            let extension = source
                .extension()
                .map(|extension| format!(".{}", extension.to_string_lossy()))
                .unwrap_or_default();
            let name = format!("{base}{}{extension}", kind.suffix());
            if let Some(taken) = plan.iter().find(|file| file.name == name) {
                return Err(PlanError::NameClash {
                    first: taken.kind.unwrap_or(MediaKind::Audio),
                    second: kind,
                });
            }
            plan.push(PlannedFile {
                name,
                source: Some(source.to_path_buf()),
                kind: Some(kind),
            });
        }
        Ok(plan)
    }

    /// header_name is the name the song file's header gives a media file:
    /// the name of the copy of its source.
    pub fn header_name(&self, kind: MediaKind) -> Option<String> {
        let source = self.media(kind)?;
        self.file_plan()
            .ok()?
            .into_iter()
            .find(|file| file.source.as_deref() == Some(source))
            .map(|file| file.name)
    }

    /// create writes the new song folder and returns the song file. The
    /// files go into the hidden folder ".<name>.partial" next to the target
    /// (a stale one from an earlier failure is removed first), every copy
    /// and the song file are synced, and the folder is renamed into place;
    /// any failure removes the hidden folder.
    pub fn create(&self) -> Result<CreatedSong, CreateError> {
        if let Some(step) = Step::ALL.into_iter().find(|step| !self.complete(*step)) {
            if step == Step::Info && self.folder_exists() {
                return Err(CreateError::Exists(
                    self.songs_folder.clone().unwrap_or_default(),
                ));
            }
            return Err(CreateError::Incomplete(step));
        }
        let plan = self.file_plan()?;
        let songs = self.songs_folder.clone().unwrap_or_default();
        let name = self.folder_name().ok_or(PlanError::NoName)?;
        let built = self.build()?;
        let partial = songs.join(format!(".{name}.partial"));
        let target = songs.join(&name);
        if partial.exists() {
            fs::remove_dir_all(&partial).map_err(|error| io_error(&error, &songs))?;
        }
        fs::create_dir(&partial).map_err(|error| io_error(&error, &songs))?;
        let written = write_files(&partial, &plan, &built.bytes).and_then(|()| {
            if target.exists() {
                return Err(CreateError::Exists(songs.clone()));
            }
            fs::rename(&partial, &target).map_err(|error| io_error(&error, &songs))
        });
        if let Err(error) = written {
            let _ = fs::remove_dir_all(&partial);
            return Err(error);
        }
        Ok(CreatedSong {
            song_file: target.join(&plan[0].name),
            borrowed: built.borrowed,
        })
    }

    /// build builds the song file from the draft as create writes it (the
    /// Create step's summary reads it before anything is written).
    pub fn build(&self) -> Result<BuiltSong, BuildError> {
        build_song(
            &self.headers(),
            &self.syllables(),
            &self.taps(),
            grid_bpm(self.tempo.unwrap_or_default(), self.grid),
            self.pitch.as_ref(),
        )
    }

    /// headers gives the song information with the planned file names.
    fn headers(&self) -> DraftHeaders {
        let optional = |value: &str| Some(value.to_string()).filter(|v| !v.trim().is_empty());
        DraftHeaders {
            title: self.title.clone(),
            artist: self.artist.clone(),
            language: optional(&self.language),
            year: optional(&self.year),
            genre: optional(&self.genre),
            creator: optional(&self.creator),
            audio: self.header_name(MediaKind::Audio).unwrap_or_default(),
            vocals: self.header_name(MediaKind::Vocals),
            instrumental: self.header_name(MediaKind::Instrumental),
            cover: self.header_name(MediaKind::Cover),
            background: self.header_name(MediaKind::Background),
            video: self.header_name(MediaKind::Video),
        }
    }
}

/// write_files copies the media and writes the song file into `folder`,
/// each synced to disk.
fn write_files(folder: &Path, plan: &[PlannedFile], song: &[u8]) -> Result<(), CreateError> {
    for file in plan {
        let target = folder.join(&file.name);
        match &file.source {
            Some(source) => {
                fs::copy(source, &target).map_err(|error| io_error(&error, source))?;
            }
            None => fs::write(&target, song).map_err(|error| io_error(&error, folder))?,
        }
        fs::File::open(&target)
            .and_then(|written| written.sync_all())
            .map_err(|error| io_error(&error, folder))?;
    }
    Ok(())
}

/// io_error words a file error for "Could not create the song: ".
fn io_error(error: &io::Error, path: &Path) -> CreateError {
    let reason = match error.kind() {
        io::ErrorKind::PermissionDenied => {
            format!("no permission to write in \"{}\"", path.display())
        }
        io::ErrorKind::StorageFull => String::from("the disk is full"),
        io::ErrorKind::NotFound => format!("\"{}\" was not found", path.display()),
        _ => format!("{error} (\"{}\")", path.display()),
    };
    CreateError::Io { reason }
}

/// safe_file_name replaces the characters a file name cannot hold on the
/// usual file systems (`/ \ : * ? " < > |` and control characters) with
/// `_` and trims dots and spaces from both ends.
fn safe_file_name(name: &str) -> String {
    let replaced: String = name
        .chars()
        .map(|ch| match ch {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            ch if ch.is_control() => '_',
            ch => ch,
        })
        .collect();
    replaced
        .trim_matches(|ch| ch == '.' || ch == ' ')
        .to_string()
}

/// line_syllables parses every non-empty lyrics line into its syllables.
fn line_syllables(text: &str) -> Vec<Vec<String>> {
    text.lines()
        .map(|line| {
            parse_line_text(line)
                .into_iter()
                .map(|syllable| syllable.text)
                .collect()
        })
        .filter(|line: &Vec<String>| !line.is_empty())
        .collect()
}

/// flat_syllables lists the syllables of every line in order.
fn flat_syllables(text: &str) -> Vec<String> {
    line_syllables(text).into_iter().flatten().collect()
}
