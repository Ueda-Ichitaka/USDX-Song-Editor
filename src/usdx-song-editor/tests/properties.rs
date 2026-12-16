//! About me: tests for the song properties controller (UI_SPEC 4.9, task
//! P8-02): the form values of the Song, Timing and Media tags, the media
//! files missing from the song folder, the other header tags kept as they
//! are, the checks list (validator issues with their line, then the line
//! health runs), the facts the "On save" section shows, the JSON the page
//! reads, and the header edits (one undo step each, empty removes the tag,
//! numbers checked, BPM with or without keeping the note times, #GAP set to
//! the playhead). The JSON carries the upgrade view (task P8-01).

use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;
use usdx_song_editor::controller::EditorController;
use usdx_song_editor::controller::line_health::LineMark;
use usdx_song_editor::controller::properties::{
    CheckLevel, FORM_TAGS, properties_json, properties_view,
};

/// A song with two lines, an unknown tag and a #VOCALS file that is not in
/// the folder. BPM 300: one beat is 50 ms.
const SONG: &str = concat!(
    "#TITLE:Title\n#ARTIST:Artist\n#COVER:cover.jpg\n#BPM:300\n#GAP:1000\n",
    "#MP3:song.ogg\n#AUDIO:Song.OGG\n#VOCALS:vocals.ogg\n#CREATOR:someone\n",
    ": 0 4 0 a \n: 4 4 0 b \n- 10\n",
    ": 12 4 0 c \n: 14 4 0 d \nE\n",
);

/// writes the song and the audio file into a temp folder and opens it.
fn open(text: &str) -> (TempDir, PathBuf, EditorController) {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("song.txt");
    fs::write(&path, text).unwrap();
    fs::write(dir.path().join("song.ogg"), b"").unwrap();
    let mut controller = EditorController::new();
    controller.open(&path).unwrap();
    (dir, path, controller)
}

/// value returns the form value of a tag.
fn value(controller: &EditorController, tag: &str) -> String {
    let loaded = controller.loaded().unwrap();
    let view = properties_view(loaded, &[]);
    view.values
        .iter()
        .find(|(key, _)| *key == tag)
        .map(|(_, value)| value.clone())
        .unwrap()
}

fn header(controller: &EditorController, tag: &str) -> Option<String> {
    controller
        .loaded()
        .unwrap()
        .song
        .headers
        .get(tag)
        .map(str::to_owned)
}

#[test]
fn the_form_lists_the_song_timing_and_media_tags_in_order() {
    assert_eq!(
        FORM_TAGS,
        [
            "ARTIST",
            "TITLE",
            "LANGUAGE",
            "GENRE",
            "BPM",
            "GAP",
            "START",
            "END",
            "MP3",
            "AUDIO",
            "VOCALS",
            "INSTRUMENTAL"
        ]
    );
    let (_dir, _path, controller) = open(SONG);
    let view = properties_view(controller.loaded().unwrap(), &[]);
    let keys: Vec<&str> = view.values.iter().map(|(key, _)| *key).collect();
    assert_eq!(keys, FORM_TAGS);
    assert_eq!(value(&controller, "TITLE"), "Title");
    assert_eq!(value(&controller, "BPM"), "300");
    // An absent tag shows as empty.
    assert_eq!(value(&controller, "GENRE"), "");
}

#[test]
fn one_beat_lasts_15000_divided_by_the_bpm_ms() {
    let (_dir, _path, controller) = open(SONG);
    let view = properties_view(controller.loaded().unwrap(), &[]);
    assert_eq!(view.beat_ms, Some(50.0));
}

#[test]
fn a_media_file_missing_from_the_folder_is_flagged() {
    let (_dir, _path, controller) = open(SONG);
    let view = properties_view(controller.loaded().unwrap(), &[]);
    // song.ogg exists; Song.OGG matches it apart from the letter case, so
    // it counts as found (the checks name the case mismatch); vocals.ogg
    // is missing; an absent tag is not flagged.
    assert_eq!(view.missing, vec!["VOCALS"]);
}

#[test]
fn the_other_tags_are_listed_in_file_order() {
    let (_dir, _path, controller) = open(SONG);
    let view = properties_view(controller.loaded().unwrap(), &[]);
    assert_eq!(view.other_tags, vec!["#COVER", "#CREATOR"]);
}

#[test]
fn the_checks_carry_the_validator_issues_with_their_line() {
    // The second line's notes overlap: 12 + 4 > 14.
    let (_dir, _path, controller) = open(SONG);
    let view = properties_view(controller.loaded().unwrap(), &[]);
    let overlap = view
        .checks
        .iter()
        .find(|check| check.text.contains("overlap"))
        .expect("an overlap check");
    assert_eq!(overlap.level, CheckLevel::Warning);
    assert_eq!(overlap.line, Some(1));
    assert!(overlap.text.starts_with("Line 2: "), "{}", overlap.text);
    // A header issue has no line and no prefix.
    let missing = view
        .checks
        .iter()
        .find(|check| check.text.contains("vocals.ogg"));
    assert!(missing.is_none(), "#VOCALS is not a validator file tag");
    let version = view
        .checks
        .iter()
        .find(|check| check.text.contains("VERSION"))
        .expect("a missing #VERSION check");
    assert_eq!(version.line, None);
    assert!(!version.text.starts_with("Line"), "{}", version.text);
}

#[test]
fn the_unhealthy_line_runs_follow_the_validator_issues() {
    let (_dir, _path, controller) = open(SONG);
    let ok = || LineMark {
        health: 0,
        reason: String::from("Timing looks plausible"),
    };
    let racing = |reason: &str| LineMark {
        health: 2,
        reason: reason.to_owned(),
    };
    let suspicious = LineMark {
        health: 1,
        reason: String::from("Suspicious: vocals heard during 34 % of the note time"),
    };
    let marks = vec![
        ok(),
        racing("Racing: 11.9 syllables per second"),
        racing("Racing: 9.0 syllables per second"),
        suspicious,
        ok(),
    ];
    let view = properties_view(controller.loaded().unwrap(), &marks);
    let health: Vec<_> = view
        .checks
        .iter()
        .skip_while(|check| !check.text.starts_with("Lines 2-3"))
        .collect();
    assert_eq!(health.len(), 2, "{:?}", view.checks);
    assert_eq!(
        health[0].text,
        "Lines 2-3: Racing: 11.9 syllables per second"
    );
    assert_eq!(health[0].level, CheckLevel::Error);
    assert_eq!(health[0].line, Some(1));
    assert_eq!(
        health[1].text,
        "Line 4: Suspicious: vocals heard during 34 % of the note time"
    );
    assert_eq!(health[1].level, CheckLevel::Warning);
    assert_eq!(health[1].line, Some(3));
}

#[test]
fn on_save_names_the_backup_the_file_format_and_the_changed_rows() {
    let crlf = SONG.replace('\n', "\r\n");
    let (_dir, _path, mut controller) = open(&crlf);
    let view = properties_view(controller.loaded().unwrap(), &[]);
    assert_eq!(view.on_save.backup, "song.txt.bak");
    assert_eq!(view.on_save.encoding, "UTF-8");
    assert!(!view.on_save.bom);
    assert_eq!(view.on_save.line_ending, "CRLF");
    assert_eq!(view.on_save.changed_rows, 0);
    // 9 headers, 5 body rows and E.
    assert_eq!(view.on_save.file_lines, 15);
    controller.set_property("GENRE", "Rock").unwrap();
    controller.set_property("TITLE", "New").unwrap();
    let view = properties_view(controller.loaded().unwrap(), &[]);
    assert_eq!(view.on_save.changed_rows, 2);
    assert_eq!(view.on_save.file_lines, 16);
}

#[test]
fn setting_a_tag_is_one_undo_step() {
    let (_dir, _path, mut controller) = open(SONG);
    assert_eq!(controller.set_property("TITLE", "  Other  "), Ok(true));
    assert_eq!(header(&controller, "TITLE").as_deref(), Some("Other"));
    controller.undo();
    assert_eq!(header(&controller, "TITLE").as_deref(), Some("Title"));
}

#[test]
fn an_unchanged_value_adds_no_undo_step() {
    let (_dir, _path, mut controller) = open(SONG);
    assert_eq!(controller.set_property("TITLE", "Title"), Ok(false));
    assert_eq!(controller.set_property("GENRE", ""), Ok(false));
    assert!(!controller.is_dirty());
}

#[test]
fn a_new_tag_is_added_and_an_emptied_one_removed() {
    let (_dir, _path, mut controller) = open(SONG);
    controller.set_property("LANGUAGE", "English").unwrap();
    assert_eq!(header(&controller, "LANGUAGE").as_deref(), Some("English"));
    controller.set_property("ARTIST", " ").unwrap();
    assert_eq!(header(&controller, "ARTIST"), None);
    let text = controller.loaded().unwrap().document.rows.len();
    assert_eq!(text, 15, "one row added, one removed");
}

#[test]
fn the_number_tags_take_format_decimals_only() {
    let (_dir, _path, mut controller) = open(SONG);
    assert!(controller.set_property("GAP", "abc").is_err());
    assert!(controller.set_property("GAP", "-5").is_err());
    assert!(controller.set_property("START", "1.5s").is_err());
    assert_eq!(controller.set_property("GAP", "1200,5"), Ok(true));
    assert_eq!(header(&controller, "GAP").as_deref(), Some("1200,5"));
    assert_eq!(controller.set_property("END", ""), Ok(false));
    assert_eq!(controller.set_property("START", "12.5"), Ok(true));
    assert_eq!(controller.set_property("START", ""), Ok(true));
    assert_eq!(header(&controller, "START"), None);
}

#[test]
fn bpm_goes_through_the_tempo_choice_and_cannot_be_emptied() {
    let (_dir, _path, mut controller) = open(SONG);
    // BPM is not a plain tag edit: the page asks first.
    assert!(controller.set_property("BPM", "600").is_err());
    assert!(controller.set_bpm_text("", true).is_err());
    assert!(controller.set_bpm_text("0", true).is_err());
    assert_eq!(controller.set_bpm_text("300", true), Ok(false));
    // Keep times: the beats double with the tempo.
    assert_eq!(controller.set_bpm_text("600", true), Ok(true));
    let loaded = controller.loaded().unwrap();
    let first = loaded.song.voices[0].lines[1].notes[0];
    assert_eq!(
        loaded.song.note(&loaded.document, first).unwrap().start,
        24.0
    );
    assert_eq!(header(&controller, "BPM").as_deref(), Some("600"));
    controller.undo();
    // Change tempo only: the beats stay.
    assert_eq!(controller.set_bpm_text("600", false), Ok(true));
    let loaded = controller.loaded().unwrap();
    let first = loaded.song.voices[0].lines[1].notes[0];
    assert_eq!(
        loaded.song.note(&loaded.document, first).unwrap().start,
        12.0
    );
}

#[test]
fn set_to_playhead_writes_the_gap_in_whole_ms() {
    let (_dir, _path, mut controller) = open(SONG);
    assert_eq!(controller.set_gap_to_ms(14937.4), Ok(true));
    assert_eq!(header(&controller, "GAP").as_deref(), Some("14937"));
    assert_eq!(controller.set_gap_to_ms(14937.2), Ok(false));
    assert!(controller.set_gap_to_ms(-1.0).is_err());
}

#[test]
fn the_json_carries_everything_the_page_reads() {
    let (_dir, _path, controller) = open(SONG);
    let view = properties_view(controller.loaded().unwrap(), &[]);
    let json = properties_json(&view);
    for part in [
        "\"values\":{\"ARTIST\":\"Artist\",\"TITLE\":\"Title\"",
        "\"missing\":[\"VOCALS\"]",
        "\"beatMs\":50",
        "\"otherTags\":[\"#COVER\",\"#CREATOR\"]",
        "\"checks\":[{\"level\":1,",
        "\"line\":-1",
        "\"backup\":\"song.txt.bak\"",
        "\"encoding\":\"UTF-8\"",
        "\"bom\":false",
        "\"lineEnding\":\"LF\"",
        "\"asRead\":true",
        "\"changedRows\":0",
        "\"fileLines\":15",
        "\"upgrade\":{\"possible\":true,",
        "\"changes\":[\"Set #VERSION to 1.1.0\"]",
    ] {
        assert!(json.contains(part), "{part} missing in {json}");
    }
}
