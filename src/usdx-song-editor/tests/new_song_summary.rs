//! About me: tests for the Create step's summary of the new-song page (task
//! P10-07, UI_SPEC 4.13 step 6): the song card (name, language, lines,
//! notes and the tapped span; #BPM with one beat's length; #GAP from the
//! first tap), the pitch card (its source, the detected and borrowed
//! shares, the waiting line), the files card (folder, file counts and the
//! size in SI units, user decision 2026-12-19) and the error message.

use std::fs;
use std::path::Path;

use usdx_audio::Pitch;
use usdx_edit::new_song::DraftTap;
use usdx_song_editor::controller::new_song::{CreateError, MediaKind, NewSongDraft};
use usdx_song_editor::controller::new_song_summary::{
    create_error_text, create_summary, pitch_waiting_text, size_text,
};

/// draft is a complete draft in `dir`: a 3000-byte song audio, a
/// 1500-byte vocals track, two lines of 2 syllables tapped from 12.48 s,
/// tempo 112 at the Fine grid.
fn draft(dir: &Path) -> NewSongDraft {
    let audio = dir.join("song.opus");
    let vocals = dir.join("vocals.opus");
    fs::write(&audio, vec![0_u8; 3000]).expect("audio");
    fs::write(&vocals, vec![0_u8; 1500]).expect("vocals");
    let songs = dir.join("Songs");
    fs::create_dir(&songs).expect("songs");
    let mut draft = NewSongDraft::default();
    draft.set_media(MediaKind::Audio, Some(audio));
    draft.set_audio_playable(true);
    draft.set_media(MediaKind::Vocals, Some(vocals));
    draft.artist = "Lumen Harbor".into();
    draft.title = "Paper Lanterns".into();
    draft.language = "English".into();
    draft.songs_folder = Some(songs);
    draft.set_lyrics("Pa|per lan|terns");
    draft.tempo = Some(112.0);
    for index in 0..4 {
        let down_ms = 12_480.0 + f64::from(index) * 1000.0;
        draft.push_tap(DraftTap {
            down_ms,
            up_ms: down_ms + 400.0,
        });
    }
    draft
}

/// pitch detects MIDI 60 from 12 s to 14 s and nothing after.
fn pitch() -> Pitch {
    Pitch {
        hop_ms: 10.0,
        midi: (0..2000)
            .map(|frame| (1200..1400).contains(&frame).then_some(60.0))
            .collect(),
        probability: vec![1.0; 2000],
    }
}

#[test]
fn the_song_card_names_the_song_and_its_timing() {
    let dir = tempfile::tempdir().expect("dir");
    let draft = draft(dir.path());
    let summary = create_summary(&draft, None).expect("a summary");
    assert_eq!(summary.name, "Lumen Harbor - Paper Lanterns");
    assert_eq!(
        summary.info,
        "English · 1 line · 4 notes · 0:12.48 to 0:15.88"
    );
    assert_eq!(summary.bpm, "224 (one beat = 67.0 ms)");
    assert_eq!(summary.gap, "12480 ms (the first tap)");
}

#[test]
fn the_info_leaves_out_an_empty_language() {
    let dir = tempfile::tempdir().expect("dir");
    let mut draft = draft(dir.path());
    draft.language = String::new();
    draft.set_lyrics("Pa|per\nlan|terns");
    let summary = create_summary(&draft, None).expect("a summary");
    assert_eq!(summary.info, "2 lines · 4 notes · 0:12.48 to 0:15.88");
}

#[test]
fn the_pitch_card_waits_for_the_detection() {
    let dir = tempfile::tempdir().expect("dir");
    let draft = draft(dir.path());
    let summary = create_summary(&draft, None).expect("a summary");
    assert_eq!(
        summary.pitch_source,
        "From the detected pitch of the vocals track"
    );
    assert_eq!(summary.pitch, None);
    assert_eq!(
        pitch_waiting_text(0.81),
        "Waiting for the pitch detection… 81 %"
    );
}

#[test]
fn the_pitch_card_splits_detected_and_borrowed() {
    let dir = tempfile::tempdir().expect("dir");
    let mut draft = draft(dir.path());
    draft.set_pitch(Some(pitch()));
    let summary = create_summary(&draft, None).expect("a summary");
    let pitch = summary.pitch.expect("the shares");
    assert_eq!((pitch.detected, pitch.borrowed), (2, 2));
    assert_eq!(
        pitch.detected_text,
        "2 notes: the median detected pitch under the note"
    );
    assert_eq!(
        pitch.borrowed_text,
        "2 notes: no pitch detected under them, the pitch of the note before; marked for review in the editor"
    );
}

#[test]
fn the_pitch_rows_have_singular_forms() {
    let dir = tempfile::tempdir().expect("dir");
    let mut draft = draft(dir.path());
    draft.set_lyrics("");
    draft.set_lyrics("Pa|per");
    for down_ms in [12_480.0, 13_480.0] {
        draft.push_tap(DraftTap {
            down_ms,
            up_ms: down_ms + 400.0,
        });
    }
    draft.set_pitch(Some(Pitch {
        hop_ms: 10.0,
        midi: (0..2000)
            .map(|frame| (1200..1300).contains(&frame).then_some(60.0))
            .collect(),
        probability: vec![1.0; 2000],
    }));
    let pitch = create_summary(&draft, None)
        .expect("a summary")
        .pitch
        .expect("the shares");
    assert_eq!(
        pitch.detected_text,
        "1 note: the median detected pitch under the note"
    );
    assert_eq!(
        pitch.borrowed_text,
        "1 note: no pitch detected under it, the pitch of the note before; marked for review in the editor"
    );
}

#[test]
fn without_vocals_the_pitch_comes_from_the_song_audio() {
    let dir = tempfile::tempdir().expect("dir");
    let mut draft = draft(dir.path());
    draft.set_media(MediaKind::Vocals, None);
    let summary = create_summary(&draft, None).expect("a summary");
    assert_eq!(
        summary.pitch_source,
        "From the detected pitch of the song audio"
    );
}

#[test]
fn the_files_card_counts_the_files_and_their_size() {
    let dir = tempfile::tempdir().expect("dir");
    let draft = draft(dir.path());
    let summary = create_summary(&draft, Some(dir.path())).expect("a summary");
    assert_eq!(summary.folder, "~/Songs/Lumen Harbor - Paper Lanterns/");
    // 3000 + 1500 bytes copied and the song file.
    let song = draft.build().expect("the song builds").bytes.len();
    assert_eq!(
        summary.files,
        format!(
            "1 new song file (format 1.1.0, UTF-8, LF) and 2 copied files, {}",
            size_text(4500 + song as u64)
        )
    );
}

#[test]
fn one_copied_file_is_singular() {
    let dir = tempfile::tempdir().expect("dir");
    let mut draft = draft(dir.path());
    draft.set_media(MediaKind::Vocals, None);
    let summary = create_summary(&draft, None).expect("a summary");
    assert!(
        summary
            .files
            .starts_with("1 new song file (format 1.1.0, UTF-8, LF) and 1 copied file, "),
        "{}",
        summary.files
    );
}

#[test]
fn an_incomplete_draft_has_no_summary() {
    let dir = tempfile::tempdir().expect("dir");
    let mut draft = draft(dir.path());
    draft.undo_tap();
    assert!(create_summary(&draft, None).is_none());
}

#[test]
fn sizes_are_written_in_si_units() {
    assert_eq!(size_text(0), "0.0 kB");
    assert_eq!(size_text(512_300), "512.3 kB");
    assert_eq!(size_text(999_949), "999.9 kB");
    assert_eq!(size_text(1_000_000), "1.0 MB");
    assert_eq!(size_text(9_800_000), "9.8 MB");
    assert_eq!(size_text(1_230_000_000), "1.2 GB");
}

#[test]
fn the_error_text_says_nothing_was_written() {
    let error = CreateError::Io {
        reason: "the disk is full".into(),
    };
    assert_eq!(
        create_error_text(&error),
        "Could not create the song: the disk is full. Nothing was written; your input is still here."
    );
}

#[test]
fn one_beat_rounds_a_tie_up() {
    let dir = tempfile::tempdir().expect("dir");
    let mut draft = draft(dir.path());
    draft.tempo = Some(240.0);
    let summary = create_summary(&draft, None).expect("a summary");
    assert_eq!(summary.bpm, "480 (one beat = 31.3 ms)");
}
