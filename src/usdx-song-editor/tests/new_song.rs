//! About me: tests for the new-song draft (task P10-04, plan section 8.9,
//! UI_SPEC 4.13): the input of the six steps, when each step is complete,
//! the folder and file names of the new song (Factory suffixes, forbidden
//! characters, a source used twice copied once, a clash blocked), the taps
//! kept up to the first changed syllable when the lyrics change, the taps
//! and tempo dropped when the song audio changes, and create: the folder is
//! built hidden and renamed into place, and a failure leaves nothing behind.
//! User decisions 2026-12-19: "Keep up to the change", "Drop taps and
//! tempo", "Use one file".

use std::fs;
use std::path::{Path, PathBuf};

use usdx_audio::Pitch;
use usdx_edit::new_song::{DraftTap, Grid};
use usdx_format::bytes::decode;
use usdx_format::rows::classify;
use usdx_format::song::Song;
use usdx_song_editor::controller::new_song::*;

/// media writes a small file standing in for a media file.
fn media(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, name.as_bytes()).expect("the media file is written");
    path
}

/// tap builds a tap of 200 ms at `down_ms`.
fn tap(down_ms: f64) -> DraftTap {
    DraftTap {
        down_ms,
        up_ms: down_ms + 200.0,
    }
}

/// ready_draft builds a draft with every step complete: audio and cover in
/// `sources`, the songs folder `songs`, two lines of lyrics, all tapped.
fn ready_draft(sources: &Path, songs: &Path) -> NewSongDraft {
    let mut draft = NewSongDraft::default();
    draft.set_media(
        MediaKind::Audio,
        Some(media(sources, "Paper Lanterns (Official Audio).opus")),
    );
    draft.set_audio_playable(true);
    draft.set_media(MediaKind::Cover, Some(media(sources, "cover.jpg")));
    draft.title = "Paper Lanterns".into();
    draft.artist = "Lumen Harbor".into();
    draft.language = "English".into();
    draft.songs_folder = Some(songs.to_path_buf());
    draft.set_lyrics("Pa|per lan|terns\non the ri|ver");
    draft.tempo = Some(112.0);
    for index in 0..draft.syllable_count() {
        assert!(draft.push_tap(tap(1000.0 + index as f64 * 400.0)));
    }
    draft.set_pitch(None);
    draft
}

#[test]
fn a_new_draft_starts_on_step_1_with_nothing_complete() {
    let draft = NewSongDraft::default();
    assert_eq!(draft.step(), Step::Audio);
    assert_eq!(draft.grid, Grid::Fine);
    for step in Step::ALL {
        assert!(!draft.complete(step), "{step:?}");
    }
    assert!(!draft.has_input());
}

#[test]
fn step_1_needs_a_playable_song_audio() {
    let dir = tempfile::tempdir().unwrap();
    let mut draft = NewSongDraft::default();
    draft.set_media(MediaKind::Audio, Some(media(dir.path(), "song.opus")));
    assert!(!draft.complete(Step::Audio));
    draft.set_audio_playable(true);
    assert!(draft.complete(Step::Audio));
    draft.set_media(MediaKind::Audio, None);
    assert!(!draft.complete(Step::Audio));
}

#[test]
fn step_2_needs_artist_title_and_a_songs_folder_without_the_new_folder() {
    let sources = tempfile::tempdir().unwrap();
    let songs = tempfile::tempdir().unwrap();
    let mut draft = ready_draft(sources.path(), songs.path());
    assert!(draft.complete(Step::Info));
    draft.title = "  ".into();
    assert!(!draft.complete(Step::Info));
    draft.title = "Paper Lanterns".into();
    draft.songs_folder = None;
    assert!(!draft.complete(Step::Info));
    draft.songs_folder = Some(songs.path().join("missing"));
    assert!(!draft.complete(Step::Info));
    draft.songs_folder = Some(songs.path().to_path_buf());
    fs::create_dir(songs.path().join("Lumen Harbor - Paper Lanterns")).unwrap();
    assert!(draft.folder_exists());
    assert!(!draft.complete(Step::Info));
}

#[test]
fn steps_3_to_6_need_syllables_a_tempo_every_tap_and_the_pitch() {
    let sources = tempfile::tempdir().unwrap();
    let songs = tempfile::tempdir().unwrap();
    let mut draft = ready_draft(sources.path(), songs.path());
    assert!(draft.complete(Step::Lyrics));
    assert!(draft.complete(Step::Timing));
    assert!(draft.complete(Step::Tap));
    assert!(draft.complete(Step::Create));
    assert!(draft.can_open(Step::Create));
    draft.undo_tap();
    assert!(!draft.complete(Step::Tap));
    // Step 6 needs only the pitch itself; the missing tap keeps it closed.
    assert!(draft.complete(Step::Create));
    assert!(!draft.can_open(Step::Create));
    draft.tempo = Some(0.0);
    assert!(!draft.complete(Step::Timing));
    draft.set_lyrics(" \n ");
    assert!(!draft.complete(Step::Lyrics));
}

#[test]
fn create_waits_for_the_pitch_detection() {
    let sources = tempfile::tempdir().unwrap();
    let songs = tempfile::tempdir().unwrap();
    let mut draft = ready_draft(sources.path(), songs.path());
    draft.set_media(
        MediaKind::Vocals,
        Some(media(sources.path(), "vocals.opus")),
    );
    assert!(!draft.pitch_done());
    assert!(!draft.complete(Step::Create));
    let pitch = Pitch {
        hop_ms: 10.0,
        midi: vec![Some(60.0); 10],
        probability: vec![0.9; 10],
    };
    draft.set_pitch(Some(pitch));
    assert!(draft.complete(Step::Create));
}

#[test]
fn the_steps_open_in_order_and_back_keeps_the_input() {
    let sources = tempfile::tempdir().unwrap();
    let songs = tempfile::tempdir().unwrap();
    let mut draft = NewSongDraft::default();
    assert!(!draft.go_next());
    assert!(!draft.go_to(Step::Lyrics));
    let ready = ready_draft(sources.path(), songs.path());
    draft = ready;
    assert!(draft.go_to(Step::Create));
    assert!(draft.go_back());
    assert_eq!(draft.step(), Step::Tap);
    assert!(draft.go_to(Step::Audio));
    assert!(!draft.go_back());
    assert!(draft.go_next());
    assert_eq!(draft.step(), Step::Info);
    assert_eq!(draft.syllable_count(), 8);
}

#[test]
fn a_step_after_an_incomplete_one_cannot_be_opened() {
    let sources = tempfile::tempdir().unwrap();
    let songs = tempfile::tempdir().unwrap();
    let mut draft = ready_draft(sources.path(), songs.path());
    draft.tempo = None;
    assert!(draft.go_to(Step::Timing));
    assert!(!draft.go_to(Step::Tap));
    assert!(!draft.go_next());
}

#[test]
fn the_folder_is_named_artist_dash_title_with_forbidden_characters_replaced() {
    let mut draft = NewSongDraft::default();
    draft.artist = " AC/DC ".into();
    draft.title = "What?: \"Live\" <1979> | Part*2\\3".into();
    assert_eq!(
        draft.folder_name().as_deref(),
        Some("AC_DC - What__ _Live_ _1979_ _ Part_2_3")
    );
    draft.artist = "..Artist".into();
    draft.title = "Title. ".into();
    assert_eq!(draft.folder_name().as_deref(), Some("Artist - Title"));
    draft.title = "Tab\there".into();
    assert_eq!(draft.folder_name().as_deref(), Some("Artist - Tab_here"));
    draft.title = String::new();
    assert_eq!(draft.folder_name(), None);
}

#[test]
fn the_file_plan_uses_the_factory_suffixes_and_keeps_the_extensions() {
    let dir = tempfile::tempdir().unwrap();
    let mut draft = NewSongDraft::default();
    draft.artist = "Lumen Harbor".into();
    draft.title = "Paper Lanterns".into();
    draft.set_media(MediaKind::Audio, Some(media(dir.path(), "a.opus")));
    draft.set_media(MediaKind::Vocals, Some(media(dir.path(), "v.OPUS")));
    draft.set_media(MediaKind::Instrumental, Some(media(dir.path(), "i.m4a")));
    draft.set_media(MediaKind::Cover, Some(media(dir.path(), "c.jpg")));
    draft.set_media(MediaKind::Background, Some(media(dir.path(), "b.png")));
    draft.set_media(MediaKind::Video, Some(media(dir.path(), "video.mp4")));
    let plan = draft.file_plan().expect("the names do not clash");
    let names: Vec<(&str, Option<MediaKind>)> = plan
        .iter()
        .map(|file| (file.name.as_str(), file.kind))
        .collect();
    assert_eq!(
        names,
        [
            ("Lumen Harbor - Paper Lanterns.txt", None),
            ("Lumen Harbor - Paper Lanterns.opus", Some(MediaKind::Audio)),
            (
                "Lumen Harbor - Paper Lanterns [Vocals].OPUS",
                Some(MediaKind::Vocals)
            ),
            (
                "Lumen Harbor - Paper Lanterns [Instrumental].m4a",
                Some(MediaKind::Instrumental)
            ),
            (
                "Lumen Harbor - Paper Lanterns [CO].jpg",
                Some(MediaKind::Cover)
            ),
            (
                "Lumen Harbor - Paper Lanterns [BG].png",
                Some(MediaKind::Background)
            ),
            ("Lumen Harbor - Paper Lanterns.mp4", Some(MediaKind::Video)),
        ]
    );
    assert!(plan[0].source.is_none());
    assert_eq!(
        plan[1].source.as_deref(),
        Some(dir.path().join("a.opus").as_path())
    );
}

#[test]
fn a_file_used_twice_is_copied_once_under_its_first_name() {
    let dir = tempfile::tempdir().unwrap();
    let mut draft = NewSongDraft::default();
    draft.artist = "A".into();
    draft.title = "T".into();
    let clip = media(dir.path(), "clip.mp4");
    draft.set_media(MediaKind::Audio, Some(clip.clone()));
    draft.set_media(MediaKind::Video, Some(clip));
    let plan = draft.file_plan().expect("one file twice is no clash");
    assert_eq!(plan.len(), 2);
    assert_eq!(plan[1].name, "A - T.mp4");
    assert_eq!(
        draft.header_name(MediaKind::Video).as_deref(),
        Some("A - T.mp4")
    );
    assert_eq!(
        draft.header_name(MediaKind::Audio).as_deref(),
        Some("A - T.mp4")
    );
}

#[test]
fn two_files_with_the_same_name_clash() {
    let dir = tempfile::tempdir().unwrap();
    let mut draft = NewSongDraft::default();
    draft.artist = "A".into();
    draft.title = "T".into();
    draft.set_media(MediaKind::Audio, Some(media(dir.path(), "audio.mp4")));
    draft.set_media(MediaKind::Video, Some(media(dir.path(), "video.mp4")));
    assert_eq!(
        draft.file_plan(),
        Err(PlanError::NameClash {
            first: MediaKind::Audio,
            second: MediaKind::Video
        })
    );
}

#[test]
fn changed_lyrics_keep_the_taps_up_to_the_first_changed_syllable() {
    let sources = tempfile::tempdir().unwrap();
    let songs = tempfile::tempdir().unwrap();
    let mut draft = ready_draft(sources.path(), songs.path());
    assert_eq!(draft.taps().len(), 8);
    // A new line break changes no syllable.
    assert_eq!(draft.taps_dropped_by("Pa|per\nlan|terns\non the ri|ver"), 0);
    assert_eq!(draft.set_lyrics("Pa|per\nlan|terns\non the ri|ver"), 0);
    assert_eq!(draft.taps().len(), 8);
    // "the" becomes "a": the taps of "the", "ri", "ver" go.
    assert_eq!(draft.taps_dropped_by("Pa|per lan|terns\non a ri|ver"), 3);
    assert_eq!(draft.set_lyrics("Pa|per lan|terns\non a ri|ver"), 3);
    assert_eq!(draft.taps().len(), 5);
    assert!(!draft.complete(Step::Tap));
    assert_eq!(draft.next_untapped(), 5);
}

#[test]
fn a_new_song_audio_drops_the_taps_and_the_tempo() {
    let sources = tempfile::tempdir().unwrap();
    let songs = tempfile::tempdir().unwrap();
    let mut draft = ready_draft(sources.path(), songs.path());
    let same = draft.media(MediaKind::Audio).map(Path::to_path_buf);
    draft.set_media(MediaKind::Audio, same);
    assert_eq!(draft.taps().len(), 8);
    assert_eq!(draft.tempo, Some(112.0));
    draft.set_media(MediaKind::Audio, Some(media(sources.path(), "other.opus")));
    assert!(draft.taps().is_empty());
    assert_eq!(draft.tempo, None);
    assert!(
        !draft.complete(Step::Audio),
        "the new file is not probed yet"
    );
}

#[test]
fn a_new_pitch_source_waits_for_its_detection() {
    let sources = tempfile::tempdir().unwrap();
    let songs = tempfile::tempdir().unwrap();
    let mut draft = ready_draft(sources.path(), songs.path());
    assert!(draft.pitch_done());
    draft.set_media(MediaKind::Vocals, Some(media(sources.path(), "v.opus")));
    assert!(!draft.pitch_done());
    assert_eq!(
        draft.pitch_source(),
        draft.media(MediaKind::Vocals).map(Path::to_path_buf)
    );
    draft.set_pitch(None);
    draft.set_media(MediaKind::Cover, None);
    assert!(draft.pitch_done(), "a picture is no pitch source");
}

#[test]
fn tapping_stops_after_the_last_syllable() {
    let sources = tempfile::tempdir().unwrap();
    let songs = tempfile::tempdir().unwrap();
    let mut draft = ready_draft(sources.path(), songs.path());
    assert!(!draft.push_tap(tap(9000.0)));
    assert_eq!(draft.next_untapped(), 8);
    draft.undo_tap();
    assert_eq!(draft.next_untapped(), 7);
}

#[test]
fn long_lines_are_counted_against_the_limit() {
    let mut draft = NewSongDraft::default();
    draft.set_lyrics("one two three\n\nfour five six se|ven eight\nnine");
    assert_eq!(draft.syllables().len(), 3);
    assert_eq!(draft.long_lines(4), [(2, 6)]);
    assert_eq!(draft.long_lines(12), []);
    assert!(draft.has_input());
}

#[test]
fn create_writes_the_folder_and_returns_the_song_file() {
    let sources = tempfile::tempdir().unwrap();
    let songs = tempfile::tempdir().unwrap();
    let draft = ready_draft(sources.path(), songs.path());
    let created = draft.create().expect("the song is created");
    let folder = songs.path().join("Lumen Harbor - Paper Lanterns");
    assert_eq!(
        created.song_file,
        folder.join("Lumen Harbor - Paper Lanterns.txt")
    );
    let mut names: Vec<String> = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "Lumen Harbor - Paper Lanterns [CO].jpg",
            "Lumen Harbor - Paper Lanterns.opus",
            "Lumen Harbor - Paper Lanterns.txt",
        ]
    );
    assert_eq!(
        fs::read(folder.join("Lumen Harbor - Paper Lanterns [CO].jpg")).unwrap(),
        b"cover.jpg"
    );
    let doc = classify(decode(&fs::read(&created.song_file).unwrap()).unwrap());
    let song = Song::from_document(&doc);
    assert_eq!(
        song.headers.get("AUDIO"),
        Some("Lumen Harbor - Paper Lanterns.opus")
    );
    assert_eq!(
        song.headers.get("COVER"),
        Some("Lumen Harbor - Paper Lanterns [CO].jpg")
    );
    assert_eq!(song.headers.get("BPM"), Some("224"));
    assert_eq!(song.headers.get("LANGUAGE"), Some("English"));
    assert_eq!(created.borrowed.len(), 8, "no pitch: every note borrowed");
    // No hidden partial folder is left.
    let entries: Vec<_> = fs::read_dir(songs.path()).unwrap().collect();
    assert_eq!(entries.len(), 1);
}

#[test]
fn create_uses_the_grid() {
    let sources = tempfile::tempdir().unwrap();
    let songs = tempfile::tempdir().unwrap();
    let mut draft = ready_draft(sources.path(), songs.path());
    draft.grid = Grid::VeryFine;
    let created = draft.create().expect("the song is created");
    let doc = classify(decode(&fs::read(&created.song_file).unwrap()).unwrap());
    assert_eq!(Song::from_document(&doc).headers.get("BPM"), Some("448"));
}

#[test]
fn create_refuses_an_existing_folder() {
    let sources = tempfile::tempdir().unwrap();
    let songs = tempfile::tempdir().unwrap();
    let draft = ready_draft(sources.path(), songs.path());
    let folder = songs.path().join("Lumen Harbor - Paper Lanterns");
    fs::create_dir(&folder).unwrap();
    assert!(matches!(draft.create(), Err(CreateError::Exists(_))));
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
}

#[test]
fn create_refuses_an_incomplete_draft() {
    let sources = tempfile::tempdir().unwrap();
    let songs = tempfile::tempdir().unwrap();
    let mut draft = ready_draft(sources.path(), songs.path());
    draft.undo_tap();
    assert!(matches!(
        draft.create(),
        Err(CreateError::Incomplete(Step::Tap))
    ));
}

#[test]
fn a_failed_copy_leaves_nothing_behind() {
    let sources = tempfile::tempdir().unwrap();
    let songs = tempfile::tempdir().unwrap();
    let draft = ready_draft(sources.path(), songs.path());
    fs::remove_file(sources.path().join("cover.jpg")).unwrap();
    let result = draft.create();
    assert!(matches!(result, Err(CreateError::Io { .. })), "{result:?}");
    assert_eq!(fs::read_dir(songs.path()).unwrap().count(), 0);
}

#[test]
fn a_read_only_songs_folder_is_reported_and_left_unchanged() {
    use std::os::unix::fs::PermissionsExt;
    let sources = tempfile::tempdir().unwrap();
    let songs = tempfile::tempdir().unwrap();
    let draft = ready_draft(sources.path(), songs.path());
    fs::set_permissions(songs.path(), fs::Permissions::from_mode(0o555)).unwrap();
    let result = draft.create();
    fs::set_permissions(songs.path(), fs::Permissions::from_mode(0o755)).unwrap();
    let error = result.expect_err("the folder is read-only");
    assert!(
        error.to_string().contains("no permission to write in"),
        "{error}"
    );
    assert_eq!(fs::read_dir(songs.path()).unwrap().count(), 0);
}

#[test]
fn a_stale_partial_folder_is_replaced() {
    let sources = tempfile::tempdir().unwrap();
    let songs = tempfile::tempdir().unwrap();
    let draft = ready_draft(sources.path(), songs.path());
    let stale = songs.path().join(".Lumen Harbor - Paper Lanterns.partial");
    fs::create_dir(&stale).unwrap();
    fs::write(stale.join("leftover"), b"x").unwrap();
    draft.create().expect("the song is created");
    assert!(!stale.exists());
    assert!(
        !songs
            .path()
            .join("Lumen Harbor - Paper Lanterns/leftover")
            .exists()
    );
}
