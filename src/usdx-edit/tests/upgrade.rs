//! About me: tests for the format upgrade planner (task P8-01, plan section
//! 6.12, UI_SPEC 5.6). The fixtures cover the plan's cases: an unversioned
//! Windows-1252 song with CRLF endings, #ENCODING, #RELATIVE:no and no E; a
//! UTF-8 song with BOM, CRLF and #VERSION:1.0.0; a 1.2.0 song whose version
//! stays; a missing #AUDIO; #RELATIVE:yes converted to absolute beats; empty
//! and text lines after E; an E without a line break; a song of a foreign
//! major version. They pin the output bytes and the change list (inline
//! expected text, user decision 2026-12-16), the file description of the
//! dialog, the collapsed line diff, and that undo restores the file exactly.

use usdx_edit::upgrade::{DiffLine, describe_file, plan_upgrade};
use usdx_format::bytes::decode;
use usdx_format::rows::{Document, classify};
use usdx_format::serialize::serialize;
use usdx_format::song::Song;

/// load decodes and classifies the bytes and builds the song view.
fn load(bytes: &[u8]) -> (Document, Song) {
    let doc = classify(decode(bytes).expect("the fixture decodes"));
    let song = Song::from_document(&doc);
    (doc, song)
}

/// upgraded applies the plan's patch to a copy and returns the file bytes.
fn upgraded(doc: &Document, song: &Song) -> (Vec<u8>, Vec<String>) {
    let plan = plan_upgrade(doc, song);
    let mut copy = doc.clone();
    plan.patch.apply(&mut copy).expect("the upgrade applies");
    let bytes = serialize(&copy).expect("the upgraded song serializes");
    assert_eq!(bytes, plan.bytes, "the plan carries the same bytes");
    (bytes, plan.changes)
}

/// The unversioned Windows-1252 song of the UI_SPEC 5.6 mockup.
fn cp1252_unversioned() -> Vec<u8> {
    let text = concat!(
        "#ENCODING:CP1252\r\n#TITLE:Example Song\r\n#ARTIST:Example Artist\r\n",
        "#MP3:Example Artist - Example Song.mp3\r\n#RELATIVE:no\r\n#BPM:300\r\n#GAP:12000\r\n",
        ": 0 4 5 Sch\u{f6}\r\n: 6 6 7 ne\r\n- 14\r\n: 16 4 5 Nacht\r\n",
    );
    // Windows-1252 writes the o umlaut as the one byte 0xF6.
    text.chars()
        .flat_map(|ch| match ch {
            '\u{f6}' => vec![0xf6],
            ch => ch.to_string().into_bytes(),
        })
        .collect()
}

#[test]
fn an_unversioned_windows_1252_song_becomes_utf_8_format_1_1_0() {
    let (doc, song) = load(&cp1252_unversioned());
    let (bytes, changes) = upgraded(&doc, &song);
    assert_eq!(
        String::from_utf8(bytes).unwrap(),
        concat!(
            "#VERSION:1.1.0\n#TITLE:Example Song\n#ARTIST:Example Artist\n",
            "#MP3:Example Artist - Example Song.mp3\n#AUDIO:Example Artist - Example Song.mp3\n",
            "#BPM:300\n#GAP:12000\n",
            ": 0 4 5 Sch\u{f6}\n: 6 6 7 ne\n- 14\n: 16 4 5 Nacht\nE\n",
        )
    );
    assert_eq!(
        changes,
        [
            "Set #VERSION to 1.1.0",
            "Add #AUDIO with the value of #MP3 (#MP3 stays, format 1 still requires it)",
            "Remove #RELATIVE:no",
            "Remove #ENCODING:CP1252",
            "Convert the text from Windows-1252 to UTF-8",
            "Change line endings from CRLF to LF",
            "Add the missing E at the end",
        ]
    );
    assert_eq!(
        describe_file(&doc, &song),
        "An unversioned song, Windows-1252, CRLF line endings."
    );
}

#[test]
fn a_utf_8_song_with_bom_and_crlf_loses_both() {
    let text =
        "\u{feff}#VERSION:1.0.0\r\n#TITLE:a\r\n#AUDIO:a.ogg\r\n#BPM:100\r\n: 0 4 0 x\r\nE\r\n";
    let (doc, song) = load(text.as_bytes());
    let (bytes, changes) = upgraded(&doc, &song);
    assert_eq!(
        String::from_utf8(bytes).unwrap(),
        "#VERSION:1.1.0\n#TITLE:a\n#AUDIO:a.ogg\n#BPM:100\n: 0 4 0 x\nE\n"
    );
    assert_eq!(
        changes,
        [
            "Change #VERSION from 1.0.0 to 1.1.0",
            "Remove the byte order mark",
            "Change line endings from CRLF to LF",
        ]
    );
    assert_eq!(
        describe_file(&doc, &song),
        "A format 1.0.0 song, UTF-8 with BOM, CRLF line endings."
    );
}

#[test]
fn a_clean_1_2_0_song_has_nothing_to_upgrade() {
    let text = "#VERSION:1.2.0\n#TITLE:a\n#MP3:a.ogg\n#AUDIO:a.ogg\n#BPM:100\n: 0 4 0 x\nE\n";
    let (doc, song) = load(text.as_bytes());
    let plan = plan_upgrade(&doc, &song);
    assert!(plan.is_empty());
    assert!(plan.patch.ops.is_empty());
    assert!(plan.changes.is_empty());
    assert!(plan.diff.is_empty());
    assert_eq!(plan.bytes, text.as_bytes());
    assert_eq!(
        describe_file(&doc, &song),
        "A format 1.2.0 song, UTF-8, LF line endings."
    );
}

#[test]
fn a_missing_audio_is_added_after_mp3_and_1_1_0_stays() {
    let text = "#VERSION:1.1.0\n#TITLE:a\n#MP3:a.ogg\n#BPM:100\n: 0 4 0 x\nE\n";
    let (doc, song) = load(text.as_bytes());
    let (bytes, changes) = upgraded(&doc, &song);
    assert_eq!(
        String::from_utf8(bytes).unwrap(),
        "#VERSION:1.1.0\n#TITLE:a\n#MP3:a.ogg\n#AUDIO:a.ogg\n#BPM:100\n: 0 4 0 x\nE\n"
    );
    assert_eq!(
        changes,
        ["Add #AUDIO with the value of #MP3 (#MP3 stays, format 1 still requires it)"]
    );
}

#[test]
fn relative_beats_become_absolute() {
    // USDX relative mode (gate G-01): the phrase end's second number moves
    // the base of the next line, so "c" starts at beat 6.
    let text = "#TITLE:a\n#BPM:100\n#RELATIVE:yes\n: 0 2 0 a\n: 2 2 0 b\n- 4 6\n: 0 2 0 c\nE\n";
    let (doc, song) = load(text.as_bytes());
    let (bytes, changes) = upgraded(&doc, &song);
    assert_eq!(
        String::from_utf8(bytes).unwrap(),
        "#VERSION:1.1.0\n#TITLE:a\n#BPM:100\n: 0 2 0 a\n: 2 2 0 b\n- 4\n: 6 2 0 c\nE\n"
    );
    assert_eq!(
        changes,
        [
            "Set #VERSION to 1.1.0",
            "Convert the relative beats to absolute beats and remove #RELATIVE:yes",
        ]
    );
}

#[test]
fn empty_lines_after_e_go_and_text_lines_stay() {
    let text = "#VERSION:1.1.0\n#TITLE:a\n#BPM:100\n: 0 4 0 x\nE\n\n\nnotes by hand\n\n";
    let (doc, song) = load(text.as_bytes());
    let (bytes, changes) = upgraded(&doc, &song);
    assert_eq!(
        String::from_utf8(bytes).unwrap(),
        "#VERSION:1.1.0\n#TITLE:a\n#BPM:100\n: 0 4 0 x\nE\nnotes by hand\n"
    );
    assert_eq!(changes, ["Remove the 3 empty lines after E"]);
    let one = "#VERSION:1.1.0\n#TITLE:a\n#BPM:100\n: 0 4 0 x\nE\n\n";
    let (doc, song) = load(one.as_bytes());
    assert_eq!(
        plan_upgrade(&doc, &song).changes,
        ["Remove the empty line after E"]
    );
}

#[test]
fn an_e_without_a_line_break_gets_one() {
    let text = "#VERSION:1.1.0\n#TITLE:a\n#BPM:100\n: 0 4 0 x\nE";
    let (doc, song) = load(text.as_bytes());
    let (bytes, changes) = upgraded(&doc, &song);
    assert_eq!(
        String::from_utf8(bytes).unwrap(),
        "#VERSION:1.1.0\n#TITLE:a\n#BPM:100\n: 0 4 0 x\nE\n"
    );
    assert_eq!(changes, ["Add the line break after E"]);
}

#[test]
fn a_foreign_major_version_is_not_upgraded() {
    let text = "#VERSION:2.0.0\r\n#TITLE:a\r\n#BPM:100\r\n: 0 4 0 x\r\n";
    let (doc, song) = load(text.as_bytes());
    assert!(plan_upgrade(&doc, &song).is_empty());
}

#[test]
fn undo_restores_the_file_exactly() {
    let original = cp1252_unversioned();
    let (doc, song) = load(&original);
    let plan = plan_upgrade(&doc, &song);
    let mut copy = doc.clone();
    plan.patch.apply(&mut copy).unwrap();
    plan.patch.inverse().apply(&mut copy).unwrap();
    assert_eq!(copy, doc);
    assert_eq!(serialize(&copy).unwrap(), original);
    assert_eq!(plan.patch.label, "Upgrade to format 1.1.0");
}

#[test]
fn the_diff_keeps_two_lines_of_context_and_collapses_the_rest() {
    let mut text = String::from("#TITLE:a\n#ARTIST:b\n#BPM:100\n");
    for beat in 0..20 {
        text.push_str(&format!(": {} 4 0 x\n", beat * 4));
    }
    text.push_str("E\n");
    let (doc, song) = load(text.as_bytes());
    let plan = plan_upgrade(&doc, &song);
    assert_eq!(
        plan.diff,
        [
            DiffLine::Added(String::from("#VERSION:1.1.0")),
            DiffLine::Same(String::from("#TITLE:a")),
            DiffLine::Same(String::from("#ARTIST:b")),
            DiffLine::Skipped(22),
        ]
    );
}

#[test]
fn the_diff_shows_removed_lines_and_the_gap_between_two_changes() {
    let (doc, song) = load(&cp1252_unversioned());
    let diff = plan_upgrade(&doc, &song).diff;
    for line in [
        DiffLine::Removed(String::from("#ENCODING:CP1252")),
        DiffLine::Added(String::from("#VERSION:1.1.0")),
        DiffLine::Added(String::from("#AUDIO:Example Artist - Example Song.mp3")),
        DiffLine::Removed(String::from("#RELATIVE:no")),
        DiffLine::Skipped(2),
        DiffLine::Added(String::from("E")),
    ] {
        assert!(diff.contains(&line), "{line:?} missing in {diff:?}");
    }
    assert_eq!(diff.last(), Some(&DiffLine::Added(String::from("E"))));
}

#[test]
fn mixed_line_endings_become_lf() {
    let text = "#VERSION:1.1.0\n#TITLE:a\r\n#BPM:100\n: 0 4 0 x\rE\n";
    let (doc, song) = load(text.as_bytes());
    let (bytes, changes) = upgraded(&doc, &song);
    assert_eq!(
        String::from_utf8(bytes).unwrap(),
        "#VERSION:1.1.0\n#TITLE:a\n#BPM:100\n: 0 4 0 x\nE\n"
    );
    assert_eq!(changes, ["Change the mixed line endings to LF"]);
    // The text lines stay the same, so the diff shows no line.
    assert!(
        plan_upgrade(&doc, &song)
            .diff
            .iter()
            .all(|line| matches!(line, DiffLine::Same(_) | DiffLine::Skipped(_)))
    );
}
