//! About me: tests for the state of the new-song page around the draft
//! (task P10-06, UI_SPEC 4.13 steps 1 to 3): which files a media change
//! probes and which pitch detection it starts, how the probe result marks
//! the song audio playable and fills the song information (typed values
//! are never overwritten), how the Rules language follows #LANGUAGE until
//! the user picks one, how arriving lyrics are split while typing is not,
//! Split again and Load from file, the dropped-taps notice, the pitch job
//! with stale results ignored, the step bar and the JSON the page reads;
//! for steps 4 to 6 (task P10-07) the tempo detection once per song audio
//! (stale results ignored), the tempo choices and the grid, Tap tempo, the
//! tap session over the draft (closed by edited lyrics and another song
//! audio) and the Create error.

use std::path::{Path, PathBuf};

use usdx_audio::Pitch;
use usdx_audio::probe::AudioProbe;
use usdx_audio::tempo::Tempo;
use usdx_edit::new_song::{DraftTap, Grid};
use usdx_edit::syllabify::Lang;
use usdx_song_editor::controller::new_song::{MediaKind, Step};
use usdx_song_editor::controller::new_song_page::{InfoField, NewSongPage, StepMark};
use usdx_song_editor::controller::new_song_timing::TempoJob;
use usdx_song_editor::controller::new_song_view::PitchJob;

/// probe builds the probe of a tagged Opus file.
fn probe(artist: Option<&str>, title: Option<&str>, language: Option<&str>) -> AudioProbe {
    AudioProbe {
        format: "Opus".into(),
        duration_ms: 221_400.0,
        rate: 48000,
        channels: 2,
        artist: artist.map(Into::into),
        title: title.map(Into::into),
        language_code: language.map(Into::into),
    }
}

/// pitch builds a short detected pitch.
fn pitch() -> Pitch {
    Pitch {
        hop_ms: 10.0,
        midi: vec![Some(60.0); 4],
        probability: vec![1.0; 4],
    }
}

#[test]
fn a_song_audio_is_probed_and_starts_the_pitch_detection() {
    let mut page = NewSongPage::new(None);
    let change = page.set_media(MediaKind::Audio, Some("/a/song.opus".into()));
    assert_eq!(change.probe, Some(PathBuf::from("/a/song.opus")));
    let job = change.pitch.expect("the pitch detection starts");
    assert_eq!(job.path, PathBuf::from("/a/song.opus"));
    assert_eq!(page.pitch_job(), &PitchJob::Running(0.0));
    assert!(!page.vocals_pitch());
    assert!(!page.draft().complete(Step::Audio), "not probed yet");
    page.probe_finished(
        MediaKind::Audio,
        Path::new("/a/song.opus"),
        Ok(probe(None, None, None)),
    );
    assert!(page.draft().complete(Step::Audio));
    assert_eq!(
        page.media_line(MediaKind::Audio),
        "Opus · 3:41 · 48 kHz stereo · becomes #AUDIO and #MP3"
    );
    assert!(!page.media_failed(MediaKind::Audio));
}

#[test]
fn a_vocals_track_takes_over_the_pitch_detection() {
    let mut page = NewSongPage::new(None);
    let first = page
        .set_media(MediaKind::Audio, Some("/a/song.opus".into()))
        .pitch
        .expect("a job");
    let change = page.set_media(MediaKind::Vocals, Some("/a/v.opus".into()));
    assert_eq!(change.probe, Some(PathBuf::from("/a/v.opus")));
    let second = change.pitch.expect("the vocals restart the detection");
    assert_eq!(second.path, PathBuf::from("/a/v.opus"));
    assert_ne!(first.id, second.id);
    assert!(page.vocals_pitch());
    // The stale job's result is ignored.
    page.pitch_finished(first.id, Ok(pitch()));
    assert_eq!(page.pitch_job(), &PitchJob::Running(0.0));
    page.pitch_progress(second.id, 0.47);
    assert_eq!(page.pitch_job(), &PitchJob::Running(0.47));
    assert_eq!(
        page.job_line(),
        "Detecting the pitch of the vocals track… 47 %"
    );
    page.pitch_finished(second.id, Ok(pitch()));
    assert_eq!(page.pitch_job(), &PitchJob::Ready);
    assert!(page.draft().pitch_done());
    // An instrumental track changes nothing about the pitch.
    let change = page.set_media(MediaKind::Instrumental, Some("/a/i.opus".into()));
    assert!(change.pitch.is_none());
    assert_eq!(page.pitch_job(), &PitchJob::Ready);
    // Pictures are not probed.
    let change = page.set_media(MediaKind::Cover, Some("/a/c.jpg".into()));
    assert_eq!(change.probe, None);
}

#[test]
fn a_failed_detection_is_done_without_pitch() {
    let mut page = NewSongPage::new(None);
    let job = page
        .set_media(MediaKind::Audio, Some("/a/song.opus".into()))
        .pitch
        .expect("a job");
    page.pitch_finished(job.id, Err("no audio".into()));
    assert_eq!(page.pitch_job(), &PitchJob::Failed("no audio".into()));
    assert!(page.draft().pitch_done());
}

#[test]
fn a_file_that_cannot_be_played_is_marked() {
    let mut page = NewSongPage::new(None);
    page.set_media(MediaKind::Audio, Some("/a/notes.opus".into()));
    page.probe_finished(
        MediaKind::Audio,
        Path::new("/a/notes.opus"),
        Err("no audio".into()),
    );
    assert!(page.media_failed(MediaKind::Audio));
    assert_eq!(page.media_line(MediaKind::Audio), "");
    assert!(!page.draft().complete(Step::Audio));
    // A late result for a file no longer chosen is ignored.
    page.set_media(MediaKind::Audio, Some("/a/song.opus".into()));
    page.probe_finished(
        MediaKind::Audio,
        Path::new("/a/notes.opus"),
        Ok(probe(None, None, None)),
    );
    assert!(!page.draft().complete(Step::Audio));
    assert!(!page.media_failed(MediaKind::Audio));
}

#[test]
fn the_tags_fill_the_song_information_but_never_typed_values() {
    let mut page = NewSongPage::new(None);
    page.set_field(InfoField::Title, "My title");
    page.set_media(MediaKind::Audio, Some("/a/x.opus".into()));
    page.probe_finished(
        MediaKind::Audio,
        Path::new("/a/x.opus"),
        Ok(probe(
            Some("Lumen Harbor"),
            Some("Paper Lanterns"),
            Some("en"),
        )),
    );
    assert_eq!(page.field(InfoField::Artist), "Lumen Harbor");
    assert_eq!(page.field(InfoField::Title), "My title");
    assert_eq!(page.field(InfoField::Language), "English");
    assert_eq!(page.draft().language, "English");
    assert_eq!(page.rules(), Some(Lang::English));
    // A field the user empties stays theirs.
    page.set_field(InfoField::Artist, "");
    page.set_media(MediaKind::Audio, Some("/a/y.opus".into()));
    page.probe_finished(
        MediaKind::Audio,
        Path::new("/a/y.opus"),
        Ok(probe(Some("Other"), None, None)),
    );
    assert_eq!(page.field(InfoField::Artist), "");
}

#[test]
fn every_field_lands_in_the_draft() {
    let mut page = NewSongPage::new(None);
    for (field, value) in [
        (InfoField::Artist, "A"),
        (InfoField::Title, "T"),
        (InfoField::Language, "German"),
        (InfoField::Year, "2024"),
        (InfoField::Genre, "Pop"),
        (InfoField::Creator, "Me"),
    ] {
        page.set_field(field, value);
        assert_eq!(page.field(field), value);
    }
    let draft = page.draft();
    assert_eq!(
        (
            draft.artist.as_str(),
            draft.title.as_str(),
            draft.language.as_str(),
            draft.year.as_str(),
            draft.genre.as_str(),
            draft.creator.as_str()
        ),
        ("A", "T", "German", "2024", "Pop", "Me")
    );
}

#[test]
fn the_rules_follow_the_language_until_the_user_picks() {
    let mut page = NewSongPage::new(None);
    assert_eq!(page.rules(), None);
    page.set_field(InfoField::Language, "German");
    assert_eq!(page.rules(), Some(Lang::German));
    page.set_rules(Some(Lang::English));
    page.set_field(InfoField::Language, "French");
    assert_eq!(page.rules(), Some(Lang::English), "the pick stays");
    page.set_rules(None);
    assert_eq!(page.rules(), None, "None is a pick too");
}

#[test]
fn arriving_lyrics_are_split_and_typing_is_not() {
    let mut page = NewSongPage::new(None);
    page.set_field(InfoField::Language, "English");
    assert_eq!(
        page.edit_lyrics("floating past the harbor"),
        "float|ing past the har|bor"
    );
    assert_eq!(page.draft().lyrics(), "float|ing past the har|bor");
    // Typing on: no splitting.
    assert_eq!(
        page.edit_lyrics("float|ing past the har|bor showing"),
        "float|ing past the har|bor showing"
    );
    assert!(page.needs_split_confirmation());
    assert_eq!(page.split_again(), "float|ing past the har|bor show|ing");
}

#[test]
fn lyrics_load_from_a_file_in_either_encoding() {
    let mut page = NewSongPage::new(None);
    page.set_field(InfoField::Language, "German");
    let dir = tempfile::tempdir().expect("a temp dir");
    let utf8 = dir.path().join("utf8.txt");
    std::fs::write(&utf8, "Ich bin des Meisters Ruf gefolgt\r\nStimme,\n").expect("written");
    assert_eq!(
        page.load_lyrics(&utf8).expect("loads"),
        "Ich bin des Meis|ters Ruf ge|folgt\nStim|me,"
    );
    let cp1252 = dir.path().join("cp1252.txt");
    // "Schweißbenetzter Hand die Tür" in Windows-1252.
    let mut bytes = b"Schwei".to_vec();
    bytes.push(0xdf);
    bytes.extend_from_slice(b"benetzter Hand die T");
    bytes.push(0xfc);
    bytes.push(b'r');
    std::fs::write(&cp1252, bytes).expect("written");
    assert_eq!(
        page.load_lyrics(&cp1252).expect("loads"),
        "Schweiß|be|netz|ter Hand die Tür"
    );
    assert!(page.load_lyrics(&dir.path().join("missing.txt")).is_err());
}

#[test]
fn an_edit_that_drops_taps_shows_the_notice_until_one_drops_none() {
    let mut page = NewSongPage::new(None);
    page.edit_lyrics("a b c d");
    for index in 0..4 {
        page.push_tap(DraftTap {
            down_ms: f64::from(index),
            up_ms: f64::from(index) + 0.5,
        });
    }
    page.edit_lyrics("a b x d");
    assert_eq!(
        page.dropped_text().as_deref(),
        Some("This change dropped 2 taps. Tapping goes on from the first changed syllable.")
    );
    page.edit_lyrics("a b x d e");
    assert_eq!(page.dropped_text(), None);
}

#[test]
fn the_step_bar_marks_done_current_and_later_steps() {
    let mut page = NewSongPage::new(None);
    assert_eq!(
        page.step_marks(),
        [
            StepMark::Current,
            StepMark::Later,
            StepMark::Later,
            StepMark::Later,
            StepMark::Later,
            StepMark::Later
        ]
    );
    page.set_media(MediaKind::Audio, Some("/a/s.opus".into()));
    page.probe_finished(
        MediaKind::Audio,
        Path::new("/a/s.opus"),
        Ok(probe(None, None, None)),
    );
    assert!(page.go_next());
    assert_eq!(page.step_marks()[0], StepMark::Done);
    assert_eq!(page.step_marks()[1], StepMark::Current);
    assert!(page.go_to(Step::Audio));
    assert_eq!(page.step_marks()[1], StepMark::Later);
}

#[test]
fn the_page_lists_its_texts_as_json() {
    let songs = tempfile::tempdir().expect("a temp dir");
    let mut page = NewSongPage::new(None);
    page.set_media(MediaKind::Audio, Some("/a/s.opus".into()));
    page.set_field(InfoField::Artist, "A \"quoted\"");
    page.set_field(InfoField::Title, "T");
    page.set_songs_folder(Some(songs.path().to_path_buf()));
    assert_eq!(
        page.plan_json(),
        format!(
            "{{\"parent\":\"{}/\",\"folder\":\"A _quoted_ - T/\",\"files\":[{{\"name\":\"A _quoted_ - T.txt\",\"isNew\":true}},{{\"name\":\"A _quoted_ - T.opus\",\"isNew\":false}}],\"error\":\"\"}}",
            songs.path().display()
        )
    );
    page.edit_lyrics("Pa|per on ~\n\nx");
    assert_eq!(
        page.preview_json(Some(1)),
        "[{\"number\":1,\"count\":4,\"current\":false,\"syllables\":[{\"text\":\"Pa\",\"wordEnd\":false,\"held\":false},{\"text\":\"per\",\"wordEnd\":true,\"held\":false},{\"text\":\"on\",\"wordEnd\":true,\"held\":false},{\"text\":\"~\",\"wordEnd\":true,\"held\":true}]},{\"number\":2,\"count\":1,\"current\":true,\"syllables\":[{\"text\":\"x\",\"wordEnd\":true,\"held\":false}]}]"
    );
    assert_eq!(page.counts_label(), "NOTES TO TAP · 2 LINES · 5 SYLLABLES");
    assert!(
        page.languages_json()
            .starts_with("[\"Afrikaans\",\"Albanian\",")
    );
}

#[test]
fn reset_starts_a_new_draft_and_cancels_the_job() {
    let mut page = NewSongPage::new(None);
    page.set_media(MediaKind::Audio, Some("/a/s.opus".into()));
    page.edit_lyrics("a b");
    assert!(page.draft().has_input());
    page.reset();
    assert!(!page.draft().has_input());
    assert_eq!(page.draft().media(MediaKind::Audio), None);
    assert_eq!(page.pitch_job(), &PitchJob::Idle);
    assert_eq!(page.draft().step(), Step::Audio);
}

#[test]
fn the_pitch_job_can_be_held_for_the_demo_states() {
    let mut page = NewSongPage::new(None);
    let job = page
        .set_media(MediaKind::Audio, Some("/a/song.opus".into()))
        .pitch
        .expect("a job");
    page.hold_pitch(0.12);
    assert_eq!(page.pitch_job(), &PitchJob::Running(0.12));
    // The held job ignores the real one's progress and result.
    page.pitch_progress(job.id, 0.5);
    page.pitch_finished(job.id, Ok(pitch()));
    assert_eq!(page.pitch_job(), &PitchJob::Running(0.12));
    assert!(!page.draft().pitch_done());
}

/// with_audio is a page with a song audio and two syllables of lyrics.
fn with_audio() -> NewSongPage {
    let mut page = NewSongPage::new(None);
    page.set_media(MediaKind::Audio, Some("/a/song.opus".into()));
    page.edit_lyrics("Pa|per");
    page
}

#[test]
fn the_tempo_is_detected_once_per_song_audio() {
    let mut page = with_audio();
    let request = page.tempo_request().expect("a tempo detection");
    assert_eq!(request.path, PathBuf::from("/a/song.opus"));
    assert_eq!(page.timing().job(), TempoJob::Running(0.0));
    assert!(page.tempo_request().is_none());
    page.tempo_progress(request.id, 0.5);
    assert_eq!(page.timing().job(), TempoJob::Running(0.5));
    page.tempo_finished(
        request.id,
        vec![0.0; 10],
        Ok(Some(Tempo {
            bpm: 112.0,
            beats_ms: vec![250.0],
        })),
    );
    assert_eq!(page.draft().tempo, Some(112.0));
    assert!(page.tempo_request().is_none());
}

#[test]
fn without_song_audio_no_tempo_is_detected() {
    let mut page = NewSongPage::new(None);
    assert!(page.tempo_request().is_none());
}

#[test]
fn another_song_audio_detects_the_tempo_again_and_ignores_the_old_result() {
    let mut page = with_audio();
    let old = page.tempo_request().expect("a tempo detection");
    page.set_media(MediaKind::Audio, Some("/a/other.opus".into()));
    assert_eq!(page.timing().job(), TempoJob::Idle);
    page.tempo_finished(
        old.id,
        vec![0.0; 10],
        Ok(Some(Tempo {
            bpm: 90.0,
            beats_ms: vec![0.0],
        })),
    );
    assert_eq!(page.draft().tempo, None);
    let new = page.tempo_request().expect("a new detection");
    assert_eq!(new.path, PathBuf::from("/a/other.opus"));
    assert_ne!(new.id, old.id);
}

#[test]
fn the_page_chooses_and_types_the_tempo_and_the_grid() {
    let mut page = with_audio();
    page.choose_tempo(224.0);
    assert_eq!(page.draft().tempo, Some(224.0));
    assert!(page.type_tempo("98.25"));
    assert_eq!(page.draft().tempo, Some(98.3));
    assert!(!page.type_tempo("12"));
    page.set_grid(Grid::VeryFine);
    assert_eq!(page.draft().grid, Grid::VeryFine);
}

#[test]
fn tap_tempo_runs_through_the_page() {
    let mut page = with_audio();
    assert_eq!(page.start_tap_tempo(), 0.0);
    for press in 0..7 {
        assert!(!page.tap_tempo_press(f64::from(press) * 500.0));
    }
    assert!(page.tap_tempo_press(3500.0));
    assert_eq!(page.draft().tempo, Some(120.0));
}

#[test]
fn the_tap_session_records_taps_into_the_draft() {
    let mut page = with_audio();
    page.open_tap(0.5, 40.0, 2000.0);
    assert!(!page.tap_running());
    assert_eq!(page.tap_key_down(0.0, false), Some(0.0));
    assert!(page.tap_running());
    page.tap_tick(100.0);
    assert_eq!(page.tap_key_down(1000.0, false), None);
    page.tap_key_up(1300.0);
    assert_eq!(page.draft().taps().len(), 1);
    // 40 ms at 0.5x is 20 ms of audio.
    assert_eq!(page.draft().taps()[0].down_ms, 980.0);
    page.tap_undo();
    assert!(page.draft().taps().is_empty());
    page.tap_key_down(2000.0, false);
    page.tap_stop(2500.0);
    assert_eq!(page.draft().taps().len(), 1);
    assert!(!page.tap_running());
}

#[test]
fn edited_lyrics_and_another_song_audio_close_the_tap_session() {
    let mut page = with_audio();
    page.open_tap(1.0, 0.0, 0.0);
    page.edit_lyrics("Pa|per lan|terns");
    assert!(page.tap().is_none());
    page.open_tap(1.0, 0.0, 0.0);
    page.set_media(MediaKind::Audio, Some("/a/other.opus".into()));
    assert!(page.tap().is_none());
}

#[test]
fn a_create_error_stays_until_cleared() {
    let mut page = with_audio();
    assert_eq!(page.create_error(), None);
    page.set_create_error(Some("Could not create the song: x.".into()));
    assert_eq!(page.create_error(), Some("Could not create the song: x."));
    page.set_create_error(None);
    assert_eq!(page.create_error(), None);
}

#[test]
fn the_tempo_can_be_held_for_the_demo_states() {
    let mut page = with_audio();
    let request = page.tempo_request().expect("a tempo detection");
    page.tempo_finished(request.id, vec![0.5; 100], Ok(None));
    page.hold_tempo(112.0, 250.0);
    assert_eq!(page.timing().job(), TempoJob::Found);
    assert_eq!(page.timing().base(), Some(112.0));
    assert_eq!(page.timing().first_beat_ms(), 250.0);
    assert_eq!(page.draft().tempo, Some(112.0));
    // The samples of the detection stay for the strip.
    assert_eq!(page.timing().samples().len(), 100);
}

#[test]
fn the_timing_json_carries_the_tempo_the_buttons_and_the_strip() {
    let mut page = with_audio();
    assert!(
        page.timing_json(4)
            .starts_with("{\"job\":\"idle\",\"progress\":0,")
    );
    let request = page.tempo_request().expect("a tempo detection");
    page.tempo_progress(request.id, 0.42);
    assert!(
        page.timing_json(4)
            .starts_with("{\"job\":\"running\",\"progress\":0.42,")
    );
    page.tempo_finished(
        request.id,
        vec![0.5; 44_100 * 12],
        Ok(Some(Tempo {
            bpm: 120.0,
            beats_ms: vec![0.0],
        })),
    );
    let json = page.timing_json(4);
    for part in [
        "\"job\":\"found\"",
        "\"tempo\":\"120.0\"",
        "\"choices\":[60,120,240]",
        "\"choiceTexts\":[\"60.0\",\"120.0\",\"240.0\"]",
        "\"chosen\":1",
        "\"description\":\"Check the tempo with the clicks before you go on.\"",
        "\"peaks\":[0.5,0.5,0.5,0.5]",
        "{\"x\":0,\"full\":true},{\"x\":0.05,\"full\":false}",
        "{\"x\":0.2,\"text\":\"0:02.0\"}",
        "\"grid\":1",
        "\"grids\":[\"Coarse · 125.0 ms\",\"Fine · 62.5 ms\",\"Very fine · 31.3 ms\"]",
        "\"gridText\":\"Writes #BPM:240 (two grid beats per sixteenth note).",
        "\"tapping\":false",
    ] {
        assert!(json.contains(part), "{part} not in {json}");
    }
    page.choose_tempo(100.0);
    assert!(page.timing_json(4).contains("\"chosen\":-1"));
}

#[test]
fn the_tap_json_carries_the_line_the_status_and_the_lane() {
    let mut page = with_audio();
    page.open_tap(0.75, 0.0, 2000.0);
    let json = page.tap_json(0.0, 18_000.0);
    for part in [
        "\"status\":\"Line 1 of 1 · 0:00.0 · ready - press Space to start\"",
        "\"syllables\":[{\"text\":\"Pa\",\"wordEnd\":false},{\"text\":\"per\",\"wordEnd\":true}]",
        "\"tapped\":0",
        "\"next\":\"\"",
        "\"taps\":\"Taps 0 / 2\"",
        "\"playback\":\"Playback 0.75x, pitch kept\"",
        "\"running\":false",
        "\"playhead\":0.5",
    ] {
        assert!(json.contains(part), "{part} not in {json}");
    }
    assert_eq!(NewSongPage::new(None).tap_json(0.0, 18_000.0), "null");
}

#[test]
fn the_create_json_carries_the_summary_and_the_error() {
    let mut page = NewSongPage::new(None);
    assert_eq!(page.create_json(), "null");
    let dir = tempfile::tempdir().expect("dir");
    let audio = dir.path().join("song.opus");
    std::fs::write(&audio, vec![0_u8; 2000]).expect("audio");
    std::fs::create_dir(dir.path().join("Songs")).expect("songs");
    let draft = page.draft_mut();
    draft.set_media(MediaKind::Audio, Some(audio));
    draft.set_audio_playable(true);
    draft.artist = "A".into();
    draft.title = "T".into();
    draft.songs_folder = Some(dir.path().join("Songs"));
    draft.set_lyrics("la");
    draft.tempo = Some(120.0);
    draft.push_tap(DraftTap {
        down_ms: 1000.0,
        up_ms: 1500.0,
    });
    let json = page.create_json();
    for part in [
        "\"name\":\"A - T\"",
        "\"info\":\"1 line · 1 note · 0:01.00 to 0:01.50\"",
        "\"bpm\":\"240 (one beat = 62.5 ms)\"",
        "\"gap\":\"1000 ms (the first tap)\"",
        "\"pitchSource\":\"From the detected pitch of the song audio\"",
        "\"waiting\":\"Waiting for the pitch detection… 0 %\"",
        "\"pitch\":null",
        "\"files\":\"1 new song file (format 1.1.0, UTF-8, LF) and 1 copied file, ",
        "\"error\":\"\"",
    ] {
        assert!(json.contains(part), "{part} not in {json}");
    }
    page.set_create_error(Some("Could not create the song: x.".into()));
    assert!(
        page.create_json()
            .contains("\"error\":\"Could not create the song: x.\"")
    );
}
