//! About me: tests for what the new-song page shows in steps 1 to 3 (task
//! P10-06, UI_SPEC 4.13): the paths with `~`, the probe line under an audio
//! row (user decision 2026-12-19, "Short names" for the format), where a
//! dropped file goes, the song information filled from the tags or the file
//! name, the folder preview with its error lines, the lyrics preview with
//! its counts, the line under the text cursor, the syllable splitting when
//! text arrives and on Split again, the notices of dropped taps and long
//! lines, the discard dialog's text and the background job line.

use std::path::Path;

use usdx_audio::probe::AudioProbe;
use usdx_edit::new_song::DraftTap;
use usdx_edit::syllabify::Lang;
use usdx_song_editor::controller::new_song::{MediaKind, NewSongDraft};
use usdx_song_editor::controller::new_song_view::*;

/// opus builds the probe of a 3:41 Opus file with the given tags.
fn opus(artist: Option<&str>, title: Option<&str>, language: Option<&str>) -> AudioProbe {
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

#[test]
fn paths_under_the_home_folder_start_with_a_tilde() {
    let home = Path::new("/home/someone");
    assert_eq!(
        display_path(Path::new("/home/someone/Downloads/a.opus"), Some(home)),
        "~/Downloads/a.opus"
    );
    assert_eq!(display_path(home, Some(home)), "~");
    assert_eq!(
        display_path(Path::new("/home/someone2/a.opus"), Some(home)),
        "/home/someone2/a.opus"
    );
    assert_eq!(
        display_path(Path::new("/music/a.opus"), None),
        "/music/a.opus"
    );
}

#[test]
fn the_probe_line_names_format_length_rate_channels_and_the_role() {
    let probe = opus(None, None, None);
    assert_eq!(
        probe_line(MediaKind::Audio, &probe),
        "Opus · 3:41 · 48 kHz stereo · becomes #AUDIO and #MP3"
    );
    assert_eq!(
        probe_line(MediaKind::Vocals, &probe),
        "Opus · 3:41 · gives the notes their pitch"
    );
    assert_eq!(probe_line(MediaKind::Instrumental, &probe), "Opus · 3:41");
    let mono = AudioProbe {
        format: "MP3".into(),
        duration_ms: 59_999.0,
        rate: 44100,
        channels: 1,
        ..probe.clone()
    };
    assert_eq!(
        probe_line(MediaKind::Audio, &mono),
        "MP3 · 0:59 · 44.1 kHz mono · becomes #AUDIO and #MP3"
    );
    let surround = AudioProbe {
        rate: 22050,
        channels: 6,
        duration_ms: 3_600_000.0,
        ..probe
    };
    assert_eq!(
        probe_line(MediaKind::Audio, &surround),
        "Opus · 60:00 · 22.05 kHz 6 channels · becomes #AUDIO and #MP3"
    );
}

#[test]
fn a_dropped_file_fills_the_first_empty_row_of_its_kind() {
    let mut draft = NewSongDraft::default();
    let target = |draft: &NewSongDraft, name: &str| drop_target(draft, Path::new(name));
    assert_eq!(target(&draft, "/a/song.OPUS"), Some(MediaKind::Audio));
    assert_eq!(target(&draft, "/a/cover.jpeg"), Some(MediaKind::Cover));
    assert_eq!(target(&draft, "/a/clip.webm"), Some(MediaKind::Video));
    assert_eq!(target(&draft, "/a/lyrics.txt"), None);
    assert_eq!(target(&draft, "/a/noextension"), None);
    draft.set_media(MediaKind::Audio, Some("/a/song.opus".into()));
    draft.set_media(MediaKind::Cover, Some("/a/cover.jpg".into()));
    assert_eq!(target(&draft, "/a/other.mp3"), Some(MediaKind::Vocals));
    assert_eq!(target(&draft, "/a/bg.png"), Some(MediaKind::Background));
    draft.set_media(MediaKind::Vocals, Some("/a/v.opus".into()));
    assert_eq!(
        target(&draft, "/a/other.mp3"),
        Some(MediaKind::Instrumental)
    );
    draft.set_media(MediaKind::Instrumental, Some("/a/i.opus".into()));
    assert_eq!(
        target(&draft, "/a/other.mp3"),
        None,
        "every audio row is set"
    );
}

#[test]
fn a_factory_suffix_in_the_name_picks_its_row() {
    let draft = NewSongDraft::default();
    assert_eq!(
        drop_target(&draft, Path::new("/a/Song [Vocals].opus")),
        Some(MediaKind::Vocals)
    );
    assert_eq!(
        drop_target(&draft, Path::new("/a/Song [Instrumental].flac")),
        Some(MediaKind::Instrumental)
    );
    assert!(is_audio_file(Path::new("/a/Song [Vocals].opus")));
    assert!(is_audio_file(Path::new("/a/x.M4A")));
    assert!(!is_audio_file(Path::new("/a/x.txt")));
}

#[test]
fn artist_title_and_language_come_from_the_tags() {
    let probe = opus(Some("Lumen Harbor"), Some("Paper Lanterns"), Some("en"));
    assert_eq!(
        prefill(Some(&probe), Path::new("/a/x - y.opus")),
        InfoPrefill {
            artist: Some("Lumen Harbor".into()),
            title: Some("Paper Lanterns".into()),
            language: Some("English".into()),
        }
    );
}

#[test]
fn without_tags_the_file_name_splits_at_the_first_dash() {
    let probe = opus(None, None, Some("xx"));
    assert_eq!(
        prefill(
            Some(&probe),
            Path::new("/a/Lumen Harbor - Paper Lanterns - Live.opus")
        ),
        InfoPrefill {
            artist: Some("Lumen Harbor".into()),
            title: Some("Paper Lanterns - Live".into()),
            language: None,
        }
    );
    // A tag wins for its own field only.
    let only_title = opus(None, Some("Tagged"), None);
    let filled = prefill(Some(&only_title), Path::new("/a/Artist - Name.opus"));
    assert_eq!(filled.artist.as_deref(), Some("Artist"));
    assert_eq!(filled.title.as_deref(), Some("Tagged"));
    // Without a dash nothing comes from the name.
    assert_eq!(
        prefill(None, Path::new("/a/Paper Lanterns (Official Audio).opus")),
        InfoPrefill::default()
    );
}

#[test]
fn the_preset_rules_follow_the_language() {
    assert_eq!(rules_for("English"), Some(Lang::English));
    assert_eq!(rules_for("german"), Some(Lang::German));
    assert_eq!(rules_for("Japanese"), None);
    assert_eq!(rules_for(""), None);
}

/// info_draft builds a draft with audio, vocals and cover, the songs
/// folder `songs`, artist and title.
fn info_draft(songs: &Path) -> NewSongDraft {
    let mut draft = NewSongDraft::default();
    draft.set_media(MediaKind::Audio, Some("/src/Paper.opus".into()));
    draft.set_media(MediaKind::Vocals, Some("/src/Paper [Vocals].opus".into()));
    draft.set_media(MediaKind::Cover, Some("/src/cover.jpg".into()));
    draft.artist = "Lumen Harbor".into();
    draft.title = "Paper Lanterns".into();
    draft.songs_folder = Some(songs.to_path_buf());
    draft
}

#[test]
fn the_folder_preview_lists_the_new_folder_and_its_files() {
    let songs = tempfile::tempdir().expect("a temp dir");
    let draft = info_draft(songs.path());
    let preview = plan_preview(&draft, songs.path().parent());
    let parent = format!("~/{}/", songs.path().file_name().unwrap().to_string_lossy());
    assert_eq!(preview.parent, parent);
    assert_eq!(preview.folder, "Lumen Harbor - Paper Lanterns/");
    assert_eq!(
        preview.files,
        vec![
            ("Lumen Harbor - Paper Lanterns.txt".to_owned(), true),
            ("Lumen Harbor - Paper Lanterns.opus".to_owned(), false),
            (
                "Lumen Harbor - Paper Lanterns [Vocals].opus".to_owned(),
                false
            ),
            ("Lumen Harbor - Paper Lanterns [CO].jpg".to_owned(), false),
        ]
    );
    assert_eq!(preview.error, None);
}

#[test]
fn the_folder_preview_reports_a_clash_and_a_taken_folder() {
    let songs = tempfile::tempdir().expect("a temp dir");
    let mut draft = info_draft(songs.path());
    draft.set_media(MediaKind::Audio, Some("/src/a.mp4".into()));
    draft.set_media(MediaKind::Video, Some("/src/b.mp4".into()));
    assert_eq!(
        plan_preview(&draft, None).error.as_deref(),
        Some("The song audio and the video would get the same file name.")
    );
    draft.set_media(MediaKind::Video, None);
    std::fs::create_dir(songs.path().join("Lumen Harbor - Paper Lanterns"))
        .expect("the folder is made");
    assert_eq!(
        plan_preview(&draft, None).error,
        Some(format!(
            "A folder with this name already exists in {}",
            songs.path().display()
        ))
    );
}

#[test]
fn the_folder_preview_without_a_name_or_songs_folder_is_empty() {
    let mut draft = NewSongDraft::default();
    draft.set_media(MediaKind::Audio, Some("/src/a.opus".into()));
    let preview = plan_preview(&draft, None);
    assert_eq!(preview.folder, "");
    assert!(preview.files.is_empty());
    assert_eq!(preview.error, None);
    draft.artist = "A".into();
    draft.title = "B".into();
    let preview = plan_preview(&draft, None);
    assert_eq!(preview.parent, "");
    assert_eq!(preview.folder, "A - B/");
    assert_eq!(preview.files.len(), 2);
}

#[test]
fn the_lyrics_preview_numbers_the_sung_lines_and_marks_word_ends_and_holds() {
    let lines = lyrics_preview("Pa|per lan|terns\n\n  \nHold on ~\n");
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].number, 1);
    let texts: Vec<(&str, bool, bool)> = lines[0]
        .syllables
        .iter()
        .map(|syllable| (syllable.text.as_str(), syllable.word_end, syllable.held))
        .collect();
    assert_eq!(
        texts,
        vec![
            ("Pa", false, false),
            ("per", true, false),
            ("lan", false, false),
            ("terns", true, false),
        ]
    );
    assert_eq!(lines[1].number, 2);
    let held: Vec<(&str, bool)> = lines[1]
        .syllables
        .iter()
        .map(|syllable| (syllable.text.as_str(), syllable.held))
        .collect();
    assert_eq!(held, vec![("Hold", false), ("on", false), ("~", true)]);
}

#[test]
fn the_counts_label_names_lines_and_syllables() {
    assert_eq!(
        counts_label(42, 318),
        "NOTES TO TAP · 42 LINES · 318 SYLLABLES"
    );
    assert_eq!(counts_label(1, 1), "NOTES TO TAP · 1 LINE · 1 SYLLABLE");
    assert_eq!(counts_label(0, 0), "NOTES TO TAP · 0 LINES · 0 SYLLABLES");
}

#[test]
fn the_cursor_line_counts_only_sung_lines() {
    let text = "ab cd\n\nef\ngh";
    assert_eq!(line_at_cursor(text, 0), Some(0));
    assert_eq!(line_at_cursor(text, 5), Some(0), "the end of line 1");
    assert_eq!(line_at_cursor(text, 6), None, "the empty line");
    assert_eq!(line_at_cursor(text, 7), Some(1));
    assert_eq!(line_at_cursor(text, 10), Some(2));
    assert_eq!(line_at_cursor(text, 99), Some(2), "past the end");
    // Character positions, not bytes.
    assert_eq!(line_at_cursor("ä\nb", 2), Some(1));
}

#[test]
fn arriving_text_is_split_and_split_again_replaces_the_splits() {
    assert!(is_arrival("", "Paper lanterns"));
    assert!(is_arrival("  \n", "Paper lanterns"));
    assert!(!is_arrival("", "P"), "one typed character");
    assert!(!is_arrival("Pa", "Pap"));
    assert_eq!(
        arriving_lyrics("floating past the harbor", Some(Lang::English)),
        "float|ing past the har|bor"
    );
    assert_eq!(arriving_lyrics("Paper lanterns", None), "Paper lanterns");
    assert_eq!(
        split_again("floa|ting past the harb|or", Some(Lang::English)),
        "float|ing past the har|bor"
    );
    assert_eq!(split_again("Pap|er", None), "Paper");
}

#[test]
fn the_dropped_taps_notice_counts_the_taps() {
    assert_eq!(dropped_taps_text(0), None);
    assert_eq!(
        dropped_taps_text(1).as_deref(),
        Some("This change dropped 1 tap. Tapping goes on from the first changed syllable.")
    );
    assert_eq!(
        dropped_taps_text(3).as_deref(),
        Some("This change dropped 3 taps. Tapping goes on from the first changed syllable.")
    );
}

#[test]
fn the_long_line_warning_names_the_first_long_line() {
    let mut draft = NewSongDraft::default();
    draft.set_lyrics("a b c\na b c d e\na b c d e f");
    assert_eq!(
        long_line_text(&draft, 4).as_deref(),
        Some(
            "Line 2 has 5 syllables. Long lines are hard to read while singing; an Enter in the text splits it into two lines."
        )
    );
    assert_eq!(long_line_text(&draft, 12), None);
}

#[test]
fn the_discard_text_names_the_taps() {
    let mut draft = NewSongDraft::default();
    draft.set_lyrics("a b c");
    assert_eq!(
        discard_text(&draft),
        "The lyrics will be lost. Nothing has been written to disk yet."
    );
    draft.push_tap(DraftTap {
        down_ms: 0.0,
        up_ms: 1.0,
    });
    assert_eq!(
        discard_text(&draft),
        "The lyrics and the 1 tap so far will be lost. Nothing has been written to disk yet."
    );
    draft.push_tap(DraftTap {
        down_ms: 2.0,
        up_ms: 3.0,
    });
    assert_eq!(
        discard_text(&draft),
        "The lyrics and the 2 taps so far will be lost. Nothing has been written to disk yet."
    );
}

#[test]
fn the_job_line_follows_the_pitch_detection() {
    assert_eq!(
        job_line(&PitchJob::Running(0.47), true),
        "Detecting the pitch of the vocals track… 47 %"
    );
    assert_eq!(
        job_line(&PitchJob::Ready, true),
        "Pitch of the vocals track ready"
    );
    assert_eq!(
        job_line(&PitchJob::Running(0.12), false),
        "Detecting the pitch of the song audio… 12 % (no vocals track: the pitches will be less reliable)"
    );
    assert_eq!(
        job_line(&PitchJob::Ready, false),
        "Pitch of the song audio ready (no vocals track: the pitches will be less reliable)"
    );
    assert_eq!(
        job_line(&PitchJob::Failed("no audio".into()), true),
        "The pitch of the vocals track could not be detected: no audio"
    );
    assert_eq!(job_line(&PitchJob::Idle, true), "");
}

#[test]
fn the_audio_swap_text_names_the_taps() {
    assert_eq!(
        audio_swap_text(112),
        "The 112 taps and the detected tempo belong to the current song audio and are dropped."
    );
    assert_eq!(
        audio_swap_text(1),
        "The 1 tap and the detected tempo belong to the current song audio and are dropped."
    );
}
