//! About me: tests for the new-song builder (task P10-03, plan section 6.14):
//! the taps of the tap step become notes and phrase ends on the chosen grid,
//! the detected pitch becomes the note pitches, and the song file is written
//! in format 1.1.0. User decisions 2026-12-19: #GAP is the first tap, the
//! phrase end lies halfway into the pause, a note without detected pitch
//! borrows the pitch of the note before (the leading ones the first detected
//! pitch after them) and is listed for review. The built bytes always parse
//! into a song the validation passes without warnings.

use proptest::prelude::*;
use usdx_audio::Pitch;
use usdx_edit::new_song::*;
use usdx_format::bytes::decode;
use usdx_format::rows::{Document, NoteRow, RowKind, classify};
use usdx_format::song::Song;
use usdx_format::validate::{Severity, validate};

/// tap builds one tap from milliseconds.
fn tap(down_ms: f64, up_ms: f64) -> DraftTap {
    DraftTap { down_ms, up_ms }
}

/// lines builds draft lines from syllable texts.
fn lines(texts: &[&[&str]]) -> Vec<Vec<String>> {
    texts
        .iter()
        .map(|line| line.iter().map(|text| text.to_string()).collect())
        .collect()
}

fn headers() -> DraftHeaders {
    DraftHeaders {
        title: "Paper Lanterns".into(),
        artist: "Lumen Harbor".into(),
        language: Some("English".into()),
        year: Some("2024".into()),
        genre: None,
        creator: None,
        audio: "Lumen Harbor - Paper Lanterns.opus".into(),
        vocals: Some("Lumen Harbor - Paper Lanterns [Vocals].opus".into()),
        instrumental: None,
        cover: Some("Lumen Harbor - Paper Lanterns [CO].jpg".into()),
        background: None,
        video: None,
    }
}

/// parse reads built bytes back into a document and its song.
fn parse(bytes: &[u8]) -> (Document, Song) {
    let doc = classify(decode(bytes).expect("the built bytes decode"));
    let song = Song::from_document(&doc);
    (doc, song)
}

/// notes lists the note rows of a document in file order.
fn notes(doc: &Document) -> Vec<NoteRow> {
    doc.rows
        .iter()
        .filter_map(|row| match &row.kind {
            RowKind::Note(note) => Some(note.clone()),
            _ => None,
        })
        .collect()
}

/// phrase_ends lists the phrase end beats of a document.
fn phrase_ends(doc: &Document) -> Vec<i64> {
    doc.rows
        .iter()
        .filter_map(|row| match row.kind {
            RowKind::PhraseEnd { beat, .. } => beat,
            _ => None,
        })
        .collect()
}

/// pitch_track builds a detected pitch with 10 ms frames over `ms`
/// milliseconds; `voiced` gives the MIDI value of a frame time.
fn pitch_track(ms: f64, voiced: impl Fn(f64) -> Option<f32>) -> Pitch {
    let count = (ms / 10.0) as usize + 1;
    let midi: Vec<Option<f32>> = (0..count).map(|i| voiced(i as f64 * 10.0)).collect();
    let probability = midi
        .iter()
        .map(|m| if m.is_some() { 0.9 } else { 0.0 })
        .collect();
    Pitch {
        hop_ms: 10.0,
        midi,
        probability,
    }
}

/// build_plain builds with #BPM 300 (one beat = 50 ms) and no pitch.
fn build_plain(texts: &[&[&str]], taps: &[DraftTap]) -> BuiltSong {
    build_song(&headers(), &lines(texts), taps, 300.0, None).expect("the song builds")
}

#[test]
fn the_grid_multiplies_the_tempo() {
    assert_eq!(grid_bpm(112.0, Grid::Coarse), 112.0);
    assert_eq!(grid_bpm(112.0, Grid::Fine), 224.0);
    assert_eq!(grid_bpm(112.0, Grid::VeryFine), 448.0);
    assert_eq!(Grid::default(), Grid::Fine);
}

#[test]
fn the_bpm_text_has_at_most_two_decimals() {
    assert_eq!(bpm_text(224.0), "224");
    assert_eq!(bpm_text(241.5), "241.5");
    assert_eq!(bpm_text(254.6625), "254.66");
    assert_eq!(bpm_text(99.999), "100");
}

#[test]
fn the_gap_is_the_first_tap_and_notes_snap_to_beats() {
    // #BPM 300: one beat = 50 ms.
    let built = build_plain(
        &[&["Pa", "per "]],
        &[tap(12480.4, 12580.0), tap(12610.0, 12790.0)],
    );
    let (doc, song) = parse(&built.bytes);
    assert_eq!(song.headers.get("GAP"), Some("12480"));
    assert_eq!(song.headers.get("BPM"), Some("300"));
    let notes = notes(&doc);
    assert_eq!((notes[0].start, notes[0].length), (0, 2));
    // 12610 - 12480 = 130 ms = 2.6 beats -> 3; ends at 310 ms = 6.2 -> 6.
    assert_eq!((notes[1].start, notes[1].length), (3, 3));
}

#[test]
fn a_very_short_tap_is_one_beat_long() {
    let built = build_plain(&[&["a "]], &[tap(1000.0, 1005.0)]);
    let (doc, _) = parse(&built.bytes);
    assert_eq!(notes(&doc)[0].length, 1);
}

#[test]
fn a_note_starting_on_the_previous_start_moves_one_beat_later() {
    // Both taps round to beat 0.
    let built = build_plain(&[&["a", "b "]], &[tap(1000.0, 1010.0), tap(1020.0, 1200.0)]);
    let (doc, _) = parse(&built.bytes);
    let notes = notes(&doc);
    assert_eq!((notes[0].start, notes[0].length), (0, 1));
    assert_eq!(notes[1].start, 1);
}

#[test]
fn a_note_reaching_into_the_next_one_is_shortened() {
    // The first note's release rounds past the next start.
    let built = build_plain(&[&["a", "b "]], &[tap(1000.0, 1290.0), tap(1210.0, 1400.0)]);
    let (doc, _) = parse(&built.bytes);
    let notes = notes(&doc);
    // starts 0 and 4 (210 ms = 4.2 beats); the first ends at 6 -> shortened to 4.
    assert_eq!((notes[0].start, notes[0].length), (0, 4));
    assert_eq!((notes[1].start, notes[1].length), (4, 4));
}

#[test]
fn the_phrase_end_lies_halfway_into_the_pause() {
    // Line 1 ends at beat 4, line 2 starts at beat 20: halfway is beat 12.
    let built = build_plain(
        &[&["one "], &["two "]],
        &[tap(1000.0, 1200.0), tap(2000.0, 2200.0)],
    );
    let (doc, _) = parse(&built.bytes);
    assert_eq!(phrase_ends(&doc), [12]);
}

#[test]
fn an_odd_pause_rounds_the_phrase_end_down() {
    // Line 1 ends at beat 4, line 2 starts at beat 9: 4 + 5 / 2 = 6.
    let built = build_plain(
        &[&["one "], &["two "]],
        &[tap(1000.0, 1200.0), tap(1450.0, 1600.0)],
    );
    let (doc, _) = parse(&built.bytes);
    assert_eq!(phrase_ends(&doc), [6]);
}

#[test]
fn touching_lines_shorten_the_last_note_to_make_room() {
    // Line 1's note ends on line 2's start (beat 6).
    let built = build_plain(
        &[&["one "], &["two "]],
        &[tap(1000.0, 1300.0), tap(1300.0, 1500.0)],
    );
    let (doc, _) = parse(&built.bytes);
    let notes = notes(&doc);
    assert_eq!((notes[0].start, notes[0].length), (0, 5));
    assert_eq!(notes[1].start, 6);
    assert_eq!(phrase_ends(&doc), [5]);
}

#[test]
fn lines_one_beat_apart_move_the_next_line_one_beat_later() {
    // Line 1 starts at beat 0, line 2 at beat 1: no room for a phrase end.
    let built = build_plain(
        &[&["one "], &["two ", "three "]],
        &[
            tap(1000.0, 1040.0),
            tap(1050.0, 1090.0),
            tap(1100.0, 1300.0),
        ],
    );
    let (doc, _) = parse(&built.bytes);
    let notes = notes(&doc);
    assert_eq!((notes[0].start, notes[0].length), (0, 1));
    assert_eq!(notes[1].start, 2);
    assert_eq!(phrase_ends(&doc), [1]);
    // The note after keeps its own place (beat 2 from its tap would collide).
    assert!(notes[2].start > notes[1].start);
}

#[test]
fn notes_take_the_median_detected_pitch_under_the_tap() {
    // MIDI 64 (E4) from 1000 to 1200 ms with one stray 76, MIDI 57 later.
    let pitch = pitch_track(3000.0, |t| match t {
        t if (1000.0..=1200.0).contains(&t) => Some(if t == 1100.0 { 76.0 } else { 64.2 }),
        t if (1500.0..=1700.0).contains(&t) => Some(56.6),
        _ => None,
    });
    let built = build_song(
        &headers(),
        &lines(&[&["a", "b "]]),
        &[tap(1000.0, 1200.0), tap(1500.0, 1700.0)],
        300.0,
        Some(&pitch),
    )
    .expect("the song builds");
    let (doc, _) = parse(&built.bytes);
    let notes = notes(&doc);
    assert_eq!(notes[0].pitch, 4);
    assert_eq!(notes[1].pitch, -3);
    assert_eq!(built.borrowed, Vec::<usize>::new());
    assert_eq!(built.detected, 2);
}

#[test]
fn a_note_without_pitch_borrows_the_pitch_of_the_note_before() {
    let pitch = pitch_track(3000.0, |t| (1000.0..=1200.0).contains(&t).then_some(67.0));
    let built = build_song(
        &headers(),
        &lines(&[&["a", "b", "c "]]),
        &[
            tap(1000.0, 1200.0),
            tap(1500.0, 1700.0),
            tap(2000.0, 2200.0),
        ],
        300.0,
        Some(&pitch),
    )
    .expect("the song builds");
    let (doc, _) = parse(&built.bytes);
    let pitches: Vec<i64> = notes(&doc).iter().map(|n| n.pitch).collect();
    assert_eq!(pitches, [7, 7, 7]);
    assert_eq!(built.borrowed, [1, 2]);
    assert_eq!(built.detected, 1);
}

#[test]
fn leading_notes_without_pitch_take_the_first_detected_pitch_after_them() {
    let pitch = pitch_track(3000.0, |t| (2000.0..=2200.0).contains(&t).then_some(62.0));
    let built = build_song(
        &headers(),
        &lines(&[&["a", "b", "c "]]),
        &[
            tap(1000.0, 1200.0),
            tap(1500.0, 1700.0),
            tap(2000.0, 2200.0),
        ],
        300.0,
        Some(&pitch),
    )
    .expect("the song builds");
    let (doc, _) = parse(&built.bytes);
    let pitches: Vec<i64> = notes(&doc).iter().map(|n| n.pitch).collect();
    assert_eq!(pitches, [2, 2, 2]);
    assert_eq!(built.borrowed, [0, 1]);
}

#[test]
fn without_any_detected_pitch_every_note_is_c4_and_borrowed() {
    let built = build_plain(&[&["a", "b "]], &[tap(1000.0, 1200.0), tap(1500.0, 1700.0)]);
    let (doc, _) = parse(&built.bytes);
    assert!(notes(&doc).iter().all(|n| n.pitch == 0));
    assert_eq!(built.borrowed, [0, 1]);
    assert_eq!(built.detected, 0);
}

#[test]
fn every_note_is_normal_with_its_syllable_text() {
    let built = build_plain(
        &[&["Hold ", "on, ", "~ "]],
        &[
            tap(1000.0, 1200.0),
            tap(1300.0, 1500.0),
            tap(1500.0, 1700.0),
        ],
    );
    let (doc, _) = parse(&built.bytes);
    let notes = notes(&doc);
    let texts: Vec<&str> = notes.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(texts, ["Hold ", "on, ", "~ "]);
    assert!(
        notes
            .iter()
            .all(|n| n.kind == usdx_format::rows::NoteType::Normal)
    );
}

#[test]
fn the_file_is_written_in_format_1_1_0() {
    let built = build_song(
        &headers(),
        &lines(&[&["Pa", "per "], &["lan", "terns "]]),
        &[
            tap(12480.0, 12580.0),
            tap(12630.0, 12780.0),
            tap(13480.0, 13530.0),
            tap(13580.0, 13780.0),
        ],
        300.0,
        None,
    )
    .expect("the song builds");
    // The last syllable of a word keeps its trailing space (plan 6.5).
    let expected = concat!(
        "#VERSION:1.1.0\n",
        "#TITLE:Paper Lanterns\n",
        "#ARTIST:Lumen Harbor\n",
        "#LANGUAGE:English\n",
        "#YEAR:2024\n",
        "#MP3:Lumen Harbor - Paper Lanterns.opus\n",
        "#AUDIO:Lumen Harbor - Paper Lanterns.opus\n",
        "#VOCALS:Lumen Harbor - Paper Lanterns [Vocals].opus\n",
        "#COVER:Lumen Harbor - Paper Lanterns [CO].jpg\n",
        "#BPM:300\n",
        "#GAP:12480\n",
        ": 0 2 0 Pa\n",
        ": 3 3 0 per \n",
        "- 13\n",
        ": 20 1 0 lan\n",
        ": 22 4 0 terns \n",
        "E\n",
    );
    assert_eq!(String::from_utf8(built.bytes).expect("UTF-8"), expected);
}

#[test]
fn optional_headers_follow_the_fixed_order() {
    let mut all = headers();
    all.genre = Some("Indie Pop".into());
    all.creator = Some("someone".into());
    all.instrumental = Some("x [Instrumental].opus".into());
    all.background = Some("x [BG].jpg".into());
    all.video = Some("x.mp4".into());
    let built = build_song(&all, &lines(&[&["a "]]), &[tap(0.0, 100.0)], 300.0, None)
        .expect("the song builds");
    let text = String::from_utf8(built.bytes).expect("UTF-8");
    let keys: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix('#'))
        .map(|line| line.split(':').next().unwrap_or_default())
        .collect();
    assert_eq!(
        keys,
        [
            "VERSION",
            "TITLE",
            "ARTIST",
            "LANGUAGE",
            "GENRE",
            "YEAR",
            "CREATOR",
            "MP3",
            "AUDIO",
            "VOCALS",
            "INSTRUMENTAL",
            "COVER",
            "BACKGROUND",
            "VIDEO",
            "BPM",
            "GAP"
        ]
    );
}

#[test]
fn header_values_are_trimmed_and_empty_ones_left_out() {
    let mut spaced = headers();
    spaced.title = "  Paper Lanterns ".into();
    spaced.genre = Some("   ".into());
    spaced.language = Some("".into());
    let built = build_song(&spaced, &lines(&[&["a "]]), &[tap(0.0, 100.0)], 300.0, None)
        .expect("the song builds");
    let text = String::from_utf8(built.bytes).expect("UTF-8");
    assert!(text.contains("#TITLE:Paper Lanterns\n"));
    assert!(!text.contains("#GENRE"));
    assert!(!text.contains("#LANGUAGE"));
}

#[test]
fn line_breaks_in_header_values_become_spaces() {
    let mut broken = headers();
    broken.title = "Paper\nLanterns".into();
    let built = build_song(&broken, &lines(&[&["a "]]), &[tap(0.0, 100.0)], 300.0, None)
        .expect("the song builds");
    let text = String::from_utf8(built.bytes).expect("UTF-8");
    assert!(text.contains("#TITLE:Paper Lanterns\n"));
}

#[test]
fn the_input_is_checked() {
    let one = lines(&[&["a "]]);
    let taps = [tap(0.0, 100.0)];
    assert_eq!(
        build_song(&headers(), &one, &[], 300.0, None).err(),
        Some(BuildError::TapCount {
            syllables: 1,
            taps: 0
        })
    );
    assert_eq!(
        build_song(&headers(), &[], &[], 300.0, None).err(),
        Some(BuildError::NoSyllables)
    );
    assert_eq!(
        build_song(&headers(), &one, &taps, 0.0, None).err(),
        Some(BuildError::Bpm)
    );
    assert_eq!(
        build_song(&headers(), &one, &taps, f64::NAN, None).err(),
        Some(BuildError::Bpm)
    );
    let mut untitled = headers();
    untitled.title = " ".into();
    assert_eq!(
        build_song(&untitled, &one, &taps, 300.0, None).err(),
        Some(BuildError::Missing("TITLE"))
    );
    let mut no_artist = headers();
    no_artist.artist = String::new();
    assert_eq!(
        build_song(&no_artist, &one, &taps, 300.0, None).err(),
        Some(BuildError::Missing("ARTIST"))
    );
    let mut no_audio = headers();
    no_audio.audio = String::new();
    assert_eq!(
        build_song(&no_audio, &one, &taps, 300.0, None).err(),
        Some(BuildError::Missing("AUDIO"))
    );
}

#[test]
fn empty_lines_are_skipped() {
    let built = build_plain(
        &[&["a "], &[], &["b "]],
        &[tap(0.0, 100.0), tap(1000.0, 1100.0)],
    );
    let (doc, _) = parse(&built.bytes);
    assert_eq!(notes(&doc).len(), 2);
    assert_eq!(phrase_ends(&doc).len(), 1);
}

#[test]
fn the_notes_read_back_at_the_tapped_times() {
    let downs = [12480.0, 12900.0, 13350.0, 14800.0, 15230.0];
    let taps: Vec<DraftTap> = downs.iter().map(|d| tap(*d, d + 300.0)).collect();
    let built = build_song(
        &headers(),
        &lines(&[&["a", "b", "c "], &["d", "e "]]),
        &taps,
        224.0,
        None,
    )
    .expect("the song builds");
    let (doc, song) = parse(&built.bytes);
    let timing = song.timing.expect("the song has a timing");
    let half_beat = timing.ms_per_beat() / 2.0;
    let starts: Vec<f64> = song.voices[0]
        .lines
        .iter()
        .flat_map(|line| line.notes.iter())
        .map(|id| timing.beat_to_ms(song.note(&doc, *id).expect("a note").start))
        .collect();
    assert_eq!(starts.len(), downs.len());
    for (start, down) in starts.iter().zip(downs) {
        assert!((start - down).abs() <= half_beat + 0.5, "{start} vs {down}");
    }
}

/// draft_strategy generates lines of syllables with increasing taps: each
/// tap lasts 1 to 800 ms and the next starts 0 to 1500 ms after its release.
fn draft_strategy() -> impl Strategy<Value = (Vec<Vec<String>>, Vec<DraftTap>, f64)> {
    let line = prop::collection::vec("[a-z]{1,4} ?", 1..6);
    (
        prop::collection::vec(line, 1..6),
        prop::collection::vec((1.0f64..800.0, 0.0f64..1500.0), 30),
        30.0f64..600.0,
    )
        .prop_map(|(lines, steps, bpm)| {
            let count: usize = lines.iter().map(Vec::len).sum();
            let mut taps = Vec::with_capacity(count);
            let mut time = 500.0;
            for (length, pause) in steps.into_iter().cycle().take(count) {
                taps.push(DraftTap {
                    down_ms: time,
                    up_ms: time + length,
                });
                time += length + pause;
            }
            (lines, taps, bpm)
        })
}

proptest! {
    #[test]
    fn any_increasing_taps_give_a_valid_song((lines, taps, bpm) in draft_strategy()) {
        let built = build_song(&headers(), &lines, &taps, bpm, None).expect("the song builds");
        let (doc, song) = parse(&built.bytes);
        let issues: Vec<_> = validate(&doc, &song, None)
            .into_iter()
            .filter(|issue| issue.severity != Severity::Info)
            .collect();
        prop_assert!(issues.is_empty(), "{issues:?}\n{}", String::from_utf8_lossy(&built.bytes));
        let syllables: usize = lines.iter().map(Vec::len).sum();
        prop_assert_eq!(notes(&doc).len(), syllables);
        prop_assert_eq!(song.voices[0].lines.len(), lines.len());
    }
}
