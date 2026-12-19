//! What the new-song page shows in steps 1 to 3 (UI_SPEC 4.13, task
//! P10-06).
//!
//! About me: plain functions from the draft and the audio probe to the
//! page's texts and lists, so the NewSong bridge only converts them for
//! QML: paths with `~` for the home folder, the probe line under an audio
//! row (the short format name, user decision 2026-12-19), the row a dropped
//! file goes to, the song information filled from the tags or the file
//! name, the rules language of the lyrics, the folder preview with its
//! error line, the lyrics preview with its counts and the line under the
//! text cursor, the syllable splitting of arriving text and of Split again,
//! the notices of dropped taps and long lines, the texts of the discard and
//! audio swap dialogs and the background job line of the footer.

use std::path::Path;

use usdx_audio::probe::AudioProbe;
use usdx_edit::syllabify::{Lang, clear_splits, language_name, rules_for_language, split_words};
use usdx_edit::text::parse_line_text;

use super::new_song::{MediaKind, NewSongDraft, PlanError};

/// The extensions of the audio, image and video rows (UI_SPEC 4.13 step 1).
const AUDIO_EXTENSIONS: [&str; 6] = ["opus", "mp3", "ogg", "m4a", "flac", "wav"];
const IMAGE_EXTENSIONS: [&str; 3] = ["jpg", "jpeg", "png"];
const VIDEO_EXTENSIONS: [&str; 4] = ["mp4", "mkv", "webm", "avi"];

/// display_path writes a path with `~` for the home folder.
pub fn display_path(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// probe_line is the description under an audio row: format and length,
/// for the song audio also rate, channels and its headers, for the vocals
/// track its role.
pub fn probe_line(kind: MediaKind, probe: &AudioProbe) -> String {
    let seconds = (probe.duration_ms / 1000.0).floor() as u64;
    let base = format!("{} · {}:{:02}", probe.format, seconds / 60, seconds % 60);
    match kind {
        MediaKind::Audio => format!(
            "{base} · {} {} · becomes #AUDIO and #MP3",
            rate_text(probe.rate),
            channels_text(probe.channels)
        ),
        MediaKind::Vocals => format!("{base} · gives the notes their pitch"),
        _ => base,
    }
}

/// rate_text writes a sample rate in kHz without trailing zeros.
fn rate_text(rate: u32) -> String {
    let khz = format!("{:.3}", f64::from(rate) / 1000.0);
    format!("{} kHz", khz.trim_end_matches('0').trim_end_matches('.'))
}

/// channels_text names a channel count.
fn channels_text(channels: u32) -> String {
    match channels {
        1 => "mono".to_owned(),
        2 => "stereo".to_owned(),
        n => format!("{n} channels"),
    }
}

/// extension is a path's extension in lower case.
fn extension(path: &Path) -> String {
    path.extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// is_audio_file tells whether a file fits the audio rows (the start
/// screen opens the page for such a drop).
pub fn is_audio_file(path: &Path) -> bool {
    AUDIO_EXTENSIONS.contains(&extension(path).as_str())
}

/// drop_target is the row a dropped file fills: by its extension the first
/// empty row of its kind (audio: song audio, vocals, instrumental; images:
/// cover, background; videos: video); an audio file whose name holds
/// "[Vocals]" or "[Instrumental]" goes to that row. None for other files
/// and when every row of the kind is set.
pub fn drop_target(draft: &NewSongDraft, path: &Path) -> Option<MediaKind> {
    let extension = extension(path);
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let rows: &[MediaKind] = if AUDIO_EXTENSIONS.contains(&extension.as_str()) {
        if name.contains("[Vocals]") {
            return Some(MediaKind::Vocals);
        }
        if name.contains("[Instrumental]") {
            return Some(MediaKind::Instrumental);
        }
        &[MediaKind::Audio, MediaKind::Vocals, MediaKind::Instrumental]
    } else if IMAGE_EXTENSIONS.contains(&extension.as_str()) {
        &[MediaKind::Cover, MediaKind::Background]
    } else if VIDEO_EXTENSIONS.contains(&extension.as_str()) {
        &[MediaKind::Video]
    } else {
        return None;
    };
    rows.iter()
        .copied()
        .find(|kind| draft.media(*kind).is_none())
}

/// The song information the song audio suggests (UI_SPEC 4.13 step 2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InfoPrefill {
    pub artist: Option<String>,
    pub title: Option<String>,
    /// The ISO 639-2 English name of the language-code tag, when the
    /// language has hyphenation rules.
    pub language: Option<String>,
}

/// prefill takes artist and title from the tags, each else from the file
/// name split at the first " - ", and the language from the
/// language-code tag.
pub fn prefill(probe: Option<&AudioProbe>, audio: &Path) -> InfoPrefill {
    let stem = audio
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (name_artist, name_title) = match stem.split_once(" - ") {
        Some((artist, title)) => (non_empty(artist), non_empty(title)),
        None => (None, None),
    };
    InfoPrefill {
        artist: probe.and_then(|probe| probe.artist.clone()).or(name_artist),
        title: probe.and_then(|probe| probe.title.clone()).or(name_title),
        language: probe
            .and_then(|probe| probe.language_code.as_deref())
            .and_then(rules_for_language)
            .map(|lang| language_name(lang).to_owned()),
    }
}

/// non_empty trims a text; None when nothing is left.
fn non_empty(text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// rules_for is the Rules preset of the lyrics step for a #LANGUAGE value;
/// None when the language has no rules.
pub fn rules_for(language: &str) -> Option<Lang> {
    rules_for_language(language)
}

/// The folder preview of step 2: the songs folder (with `~` and a closing
/// slash), the new folder's name with a slash, every file with true when
/// it is new (the song file) and false when copied, and the error line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlanPreview {
    pub parent: String,
    pub folder: String,
    pub files: Vec<(String, bool)>,
    pub error: Option<String>,
}

/// plan_preview lists the new folder and its files; a name clash or a
/// taken folder gives the error line.
pub fn plan_preview(draft: &NewSongDraft, home: Option<&Path>) -> PlanPreview {
    let parent = draft
        .songs_folder
        .as_deref()
        .map(|folder| format!("{}/", display_path(folder, home).trim_end_matches('/')))
        .unwrap_or_default();
    let Some(name) = draft.folder_name() else {
        return PlanPreview::default();
    };
    let mut preview = PlanPreview {
        parent,
        folder: format!("{name}/"),
        ..PlanPreview::default()
    };
    match draft.file_plan() {
        Ok(plan) => {
            preview.files = plan
                .into_iter()
                .map(|file| (file.name, file.source.is_none()))
                .collect();
        }
        Err(PlanError::NameClash { first, second }) => {
            preview.error = Some(format!(
                "The {} and the {} would get the same file name.",
                kind_noun(first),
                kind_noun(second)
            ));
        }
        Err(PlanError::NoName) => {}
    }
    if preview.error.is_none()
        && draft.folder_exists()
        && let Some(songs) = draft.songs_folder.as_deref()
    {
        preview.error = Some(format!(
            "A folder with this name already exists in {}",
            display_path(songs, home)
        ));
    }
    preview
}

/// kind_noun names a media row in a sentence.
fn kind_noun(kind: MediaKind) -> &'static str {
    match kind {
        MediaKind::Audio => "song audio",
        MediaKind::Vocals => "vocals track",
        MediaKind::Instrumental => "instrumental track",
        MediaKind::Cover => "cover",
        MediaKind::Background => "background",
        MediaKind::Video => "video",
    }
}

/// One syllable chip of the lyrics preview.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewSyllable {
    /// The syllable without its word-end space.
    pub text: String,
    /// The syllable ends its word (the next chip keeps the word gap).
    pub word_end: bool,
    /// The syllable holds the vowel before it (`~`).
    pub held: bool,
}

/// One row of the lyrics preview: the sung line's number from 1 and its
/// syllables.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewLine {
    pub number: usize,
    pub syllables: Vec<PreviewSyllable>,
}

/// lyrics_preview gives one row per sung (non-empty) line.
pub fn lyrics_preview(text: &str) -> Vec<PreviewLine> {
    text.lines()
        .map(parse_line_text)
        .filter(|syllables| !syllables.is_empty())
        .enumerate()
        .map(|(index, syllables)| PreviewLine {
            number: index + 1,
            syllables: syllables
                .into_iter()
                .map(|syllable| PreviewSyllable {
                    word_end: syllable.text.ends_with(' '),
                    held: syllable.text.starts_with('~'),
                    text: syllable.text.trim_end().to_owned(),
                })
                .collect(),
        })
        .collect()
}

/// counts_label is the preview's section label.
pub fn counts_label(lines: usize, syllables: usize) -> String {
    let lines = if lines == 1 {
        "1 LINE".to_owned()
    } else {
        format!("{lines} LINES")
    };
    let syllables = if syllables == 1 {
        "1 SYLLABLE".to_owned()
    } else {
        format!("{syllables} SYLLABLES")
    };
    format!("NOTES TO TAP · {lines} · {syllables}")
}

/// line_at_cursor is the sung line (from 0, counting non-empty lines) that
/// holds the text cursor at character position `cursor`; None on an empty
/// line. A cursor past the end stands on the last line.
pub fn line_at_cursor(text: &str, cursor: usize) -> Option<usize> {
    let mut sung = 0;
    let mut start = 0;
    let lines: Vec<&str> = text.split('\n').collect();
    for (index, line) in lines.iter().enumerate() {
        let length = line.chars().count();
        let is_sung = !parse_line_text(line).is_empty();
        if cursor <= start + length || index + 1 == lines.len() {
            return is_sung.then_some(sung);
        }
        if is_sung {
            sung += 1;
        }
        start += length + 1;
    }
    None
}

/// is_arrival tells whether a text change brings text in (a paste into
/// the empty field) rather than one typed character.
pub fn is_arrival(old: &str, new: &str) -> bool {
    old.trim().is_empty() && new.trim().chars().count() > 1
}

/// arriving_lyrics splits the words of arriving text with the rules.
pub fn arriving_lyrics(text: &str, rules: Option<Lang>) -> String {
    match rules {
        Some(lang) => split_words(text, lang),
        None => text.to_owned(),
    }
}

/// split_again removes every `|` and splits the words anew.
pub fn split_again(text: &str, rules: Option<Lang>) -> String {
    arriving_lyrics(&clear_splits(text), rules)
}

/// dropped_taps_text is the notice after a lyrics edit that dropped taps.
pub fn dropped_taps_text(dropped: usize) -> Option<String> {
    let taps = match dropped {
        0 => return None,
        1 => "1 tap".to_owned(),
        n => format!("{n} taps"),
    };
    Some(format!(
        "This change dropped {taps}. Tapping goes on from the first changed syllable."
    ))
}

/// long_line_text warns about the first line with more syllables than
/// `limit`.
pub fn long_line_text(draft: &NewSongDraft, limit: usize) -> Option<String> {
    let (line, count) = draft.long_lines(limit).into_iter().next()?;
    Some(format!(
        "Line {line} has {count} syllables. Long lines are hard to read while singing; an Enter in the text splits it into two lines."
    ))
}

/// discard_text is the text of the Discard the new song? dialog.
pub fn discard_text(draft: &NewSongDraft) -> String {
    match draft.taps().len() {
        0 => "The lyrics will be lost. Nothing has been written to disk yet.".to_owned(),
        1 => "The lyrics and the 1 tap so far will be lost. Nothing has been written to disk yet."
            .to_owned(),
        n => format!(
            "The lyrics and the {n} taps so far will be lost. Nothing has been written to disk yet."
        ),
    }
}

/// The pitch detection of the page's background job.
#[derive(Clone, Debug, PartialEq)]
pub enum PitchJob {
    /// No pitch source yet.
    Idle,
    /// Running, with its progress from 0 to 1.
    Running(f64),
    Ready,
    /// The detection failed with the reason.
    Failed(String),
}

/// job_line is the footer's background job line; `vocals` tells whether
/// the pitch comes from the vocals track.
pub fn job_line(job: &PitchJob, vocals: bool) -> String {
    let source = if vocals {
        "the vocals track"
    } else {
        "the song audio"
    };
    let note = if vocals {
        ""
    } else {
        " (no vocals track: the pitches will be less reliable)"
    };
    match job {
        PitchJob::Idle => String::new(),
        PitchJob::Running(fraction) => format!(
            "Detecting the pitch of {source}… {} %{note}",
            (fraction * 100.0).floor() as i64
        ),
        PitchJob::Ready => format!("Pitch of {source} ready{note}"),
        PitchJob::Failed(reason) => {
            format!("The pitch of {source} could not be detected: {reason}")
        }
    }
}

/// audio_swap_text is the text of the Use another song audio? dialog.
pub fn audio_swap_text(taps: usize) -> String {
    let taps = if taps == 1 {
        "1 tap".to_owned()
    } else {
        format!("{taps} taps")
    };
    format!("The {taps} and the detected tempo belong to the current song audio and are dropped.")
}
