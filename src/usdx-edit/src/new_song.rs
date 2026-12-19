//! The new-song builder.
//!
//! About me: the last step of the new-song page (plan section 6.14, task
//! P10-03) turns its input into a song file: the syllables of the lyrics,
//! one tap per syllable from the tap step, the tempo and note grid of the
//! timing step, the song information and the detected vocal pitch. The taps
//! become notes on the beat grid, the line breaks become phrase ends, the
//! pitch under each tap becomes the note's pitch, and the file is written in
//! format 1.1.0 (UTF-8 without BOM, LF, ending with `E`).
//!
//! User decisions 2026-12-19: `#GAP` is the first tap; a phrase end lies
//! halfway into the pause between two lines; a note without detected pitch
//! takes the pitch of the note before it (leading notes the first detected
//! pitch after them) and is listed in `borrowed` for the review marks. The
//! format's rules (v1 4.1, 4.2) shape the rest: a note starts after the one
//! before and lasts at least one beat, and a phrase end lies outside every
//! note, so two lines keep at least one beat between them.

use usdx_audio::Pitch;

/// The song information of the new-song page; file names are relative to
/// the new song folder. Empty optional values are left out of the file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DraftHeaders {
    pub title: String,
    pub artist: String,
    pub language: Option<String>,
    pub year: Option<String>,
    pub genre: Option<String>,
    pub creator: Option<String>,
    pub audio: String,
    pub vocals: Option<String>,
    pub instrumental: Option<String>,
    pub cover: Option<String>,
    pub background: Option<String>,
    pub video: Option<String>,
}

/// One tap of the tap step in audio milliseconds, latency already removed:
/// the press starts the syllable, the release ends it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DraftTap {
    pub down_ms: f64,
    pub up_ms: f64,
}

/// The note grid of the timing step: how many UltraStar beats one sixteenth
/// note of the tempo spans.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Grid {
    Coarse,
    #[default]
    Fine,
    VeryFine,
}

/// The built song: the file bytes, the indices (in song order) of the notes
/// whose pitch was borrowed, and how many notes got a detected pitch.
#[derive(Clone, Debug, PartialEq)]
pub struct BuiltSong {
    pub bytes: Vec<u8>,
    pub borrowed: Vec<usize>,
    pub detected: usize,
}

/// Why a song cannot be built.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum BuildError {
    #[error("the required header #{0} is empty")]
    Missing(&'static str),
    #[error("the lyrics hold no syllable")]
    NoSyllables,
    #[error("{taps} taps for {syllables} syllables")]
    TapCount { syllables: usize, taps: usize },
    #[error("the tempo must be a number above 0")]
    Bpm,
}

/// grid_bpm gives the `#BPM` for a tempo and a note grid: one UltraStar beat
/// is a sixteenth note at the tempo (5.5), so the grid multiplies it.
pub fn grid_bpm(tempo: f64, grid: Grid) -> f64 {
    match grid {
        Grid::Coarse => tempo,
        Grid::Fine => tempo * 2.0,
        Grid::VeryFine => tempo * 4.0,
    }
}

/// bpm_text writes a `#BPM` value with at most two decimals and a period.
pub fn bpm_text(bpm: f64) -> String {
    let text = format!("{bpm:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    text.to_string()
}

/// One placed note: its beats and the index of its (non-empty) line.
struct Placed {
    start: i64,
    length: i64,
    line: usize,
}

/// build_song builds the song file from the new-song input (plan 6.14).
/// `lines` holds the syllable texts of each lyrics line (empty lines are
/// skipped), `taps` one tap per syllable in order, `bpm` the `#BPM` to write
/// and `pitch` the detected pitch of the vocals (else the song audio).
pub fn build_song(
    headers: &DraftHeaders,
    lines: &[Vec<String>],
    taps: &[DraftTap],
    bpm: f64,
    pitch: Option<&Pitch>,
) -> Result<BuiltSong, BuildError> {
    let title = required(&headers.title, "TITLE")?;
    let artist = required(&headers.artist, "ARTIST")?;
    let audio = required(&headers.audio, "AUDIO")?;
    let syllables: Vec<(usize, &str)> = lines
        .iter()
        .filter(|line| !line.is_empty())
        .enumerate()
        .flat_map(|(index, line)| line.iter().map(move |text| (index, text.as_str())))
        .collect();
    if syllables.is_empty() {
        return Err(BuildError::NoSyllables);
    }
    if taps.len() != syllables.len() {
        return Err(BuildError::TapCount {
            syllables: syllables.len(),
            taps: taps.len(),
        });
    }
    if !bpm.is_finite() || bpm <= 0.0 {
        return Err(BuildError::Bpm);
    }
    let bpm_value = bpm_text(bpm);
    let written_bpm: f64 = bpm_value.parse().map_err(|_| BuildError::Bpm)?;
    if written_bpm <= 0.0 {
        return Err(BuildError::Bpm);
    }
    let ms_per_beat = 60000.0 / (written_bpm * 4.0);
    let gap = taps[0].down_ms.round().max(0.0);

    let placed = place_notes(&syllables, taps, gap, ms_per_beat);
    let detected_pitches: Vec<Option<i64>> = taps
        .iter()
        .map(|tap| pitch.and_then(|pitch| median_pitch(pitch, tap)))
        .collect();
    let (pitches, borrowed) = fill_pitches(&detected_pitches);

    let mut text = String::new();
    let mut header = |key: &str, value: &str| text.push_str(&format!("#{key}:{value}\n"));
    header("VERSION", "1.1.0");
    header("TITLE", &title);
    header("ARTIST", &artist);
    let optional = |value: &Option<String>| value.as_deref().map(clean).filter(|v| !v.is_empty());
    for (key, value) in [("LANGUAGE", &headers.language), ("GENRE", &headers.genre)]
        .into_iter()
        .chain([("YEAR", &headers.year), ("CREATOR", &headers.creator)])
    {
        if let Some(value) = optional(value) {
            header(key, &value);
        }
    }
    header("MP3", &audio);
    header("AUDIO", &audio);
    for (key, value) in [
        ("VOCALS", &headers.vocals),
        ("INSTRUMENTAL", &headers.instrumental),
        ("COVER", &headers.cover),
        ("BACKGROUND", &headers.background),
        ("VIDEO", &headers.video),
    ] {
        if let Some(value) = optional(value) {
            header(key, &value);
        }
    }
    header("BPM", &bpm_value);
    header("GAP", &format!("{gap}"));

    for (index, note) in placed.iter().enumerate() {
        if let Some(before) = index.checked_sub(1).map(|before| &placed[before])
            && before.line != note.line
        {
            let end = before.start + before.length;
            text.push_str(&format!("- {}\n", end + (note.start - end) / 2));
        }
        text.push_str(&format!(
            ": {} {} {} {}\n",
            note.start, note.length, pitches[index], syllables[index].1
        ));
    }
    text.push_str("E\n");

    Ok(BuiltSong {
        bytes: text.into_bytes(),
        borrowed,
        detected: detected_pitches
            .iter()
            .filter(|pitch| pitch.is_some())
            .count(),
    })
}

/// clean turns a header value into one trimmed line.
fn clean(value: &str) -> String {
    value.replace(['\r', '\n'], " ").trim().to_string()
}

/// required cleans a required header value; empty is an error.
fn required(value: &str, key: &'static str) -> Result<String, BuildError> {
    let value = clean(value);
    if value.is_empty() {
        Err(BuildError::Missing(key))
    } else {
        Ok(value)
    }
}

/// place_notes puts every tap on the beat grid: the start and end round to
/// the nearest beat, a note starts at least one beat after the one before
/// and is at least one beat long, a note reaching into the next one ends
/// where the next starts, and a new line starts at least one beat after the
/// previous line's last note ends (that note is shortened first; when the
/// two starts are only one beat apart, the new line moves one beat later).
fn place_notes(
    syllables: &[(usize, &str)],
    taps: &[DraftTap],
    gap: f64,
    ms_per_beat: f64,
) -> Vec<Placed> {
    let beat = |ms: f64| ((ms - gap) / ms_per_beat).round() as i64;
    let mut placed: Vec<Placed> = Vec::with_capacity(taps.len());
    for (&(line, _), tap) in syllables.iter().zip(taps) {
        let mut start = beat(tap.down_ms).max(0);
        if let Some(before) = placed.last_mut() {
            start = start.max(before.start + 1);
            if before.line != line {
                let room = start - 1 - before.start;
                if room >= 1 {
                    before.length = before.length.min(room);
                } else {
                    before.length = 1;
                    start = before.start + 2;
                }
            } else {
                before.length = before.length.min(start - before.start);
            }
        }
        let length = (beat(tap.up_ms) - start).max(1);
        placed.push(Placed {
            start,
            length,
            line,
        });
    }
    placed
}

/// median_pitch gives the UltraStar pitch (MIDI - 60, C4 = 0) of the median
/// voiced frame whose time lies within the tap; None without one.
fn median_pitch(pitch: &Pitch, tap: &DraftTap) -> Option<i64> {
    if pitch.hop_ms <= 0.0 || pitch.midi.is_empty() {
        return None;
    }
    let first = (tap.down_ms / pitch.hop_ms).ceil().max(0.0) as usize;
    let last = ((tap.up_ms / pitch.hop_ms).floor().max(0.0) as usize).min(pitch.midi.len() - 1);
    if first > last {
        return None;
    }
    let mut voiced: Vec<f32> = pitch.midi[first..=last].iter().flatten().copied().collect();
    if voiced.is_empty() {
        return None;
    }
    voiced.sort_by(f32::total_cmp);
    let middle = voiced.len() / 2;
    let median = if voiced.len() % 2 == 1 {
        voiced[middle]
    } else {
        (voiced[middle - 1] + voiced[middle]) / 2.0
    };
    Some(median.round() as i64 - 60)
}

/// fill_pitches gives every note a pitch: its own, else the pitch of the
/// note before, the leading notes the first detected pitch, and 0 without
/// any; the second list holds the notes that borrowed.
fn fill_pitches(detected: &[Option<i64>]) -> (Vec<i64>, Vec<usize>) {
    let mut last = detected.iter().flatten().copied().next().unwrap_or(0);
    let mut pitches = Vec::with_capacity(detected.len());
    let mut borrowed = Vec::new();
    for (index, pitch) in detected.iter().enumerate() {
        match pitch {
            Some(pitch) => last = *pitch,
            None => borrowed.push(index),
        }
        pitches.push(last);
    }
    (pitches, borrowed)
}
