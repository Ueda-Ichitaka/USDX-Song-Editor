//! About me: tests for the format upgrade in the editor (task P8-01, UI_SPEC
//! 4.9 and 5.6): the upgrade view the properties page and the dialog read
//! (file description, changes, collapsed diff, why the button is disabled),
//! its JSON, the upgrade as one undo step that the save writes as UTF-8
//! with LF endings, the "as read" fact of the "On save" section, and that a
//! relative-mode song becomes editable once upgraded.

use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;
use usdx_song_editor::controller::EditorController;
use usdx_song_editor::controller::properties::properties_view;
use usdx_song_editor::controller::save::SaveService;
use usdx_song_editor::controller::upgrade::{UPGRADE_UNAVAILABLE, upgrade_json, upgrade_view};

/// An unversioned Windows-1252 song with CRLF endings and #RELATIVE:no.
fn cp1252_song() -> Vec<u8> {
    let mut bytes = b"#ENCODING:CP1252\r\n#TITLE:Sch".to_vec();
    bytes.push(0xf6);
    bytes.extend_from_slice(
        b"n\r\n#ARTIST:a\r\n#MP3:song.ogg\r\n#RELATIVE:no\r\n#BPM:300\r\n: 0 4 0 x\r\n- 6\r\n: 8 4 0 y\r\nE\r\n",
    );
    bytes
}

/// writes the bytes and the audio file into a temp folder and opens them.
fn open(bytes: &[u8]) -> (TempDir, PathBuf, EditorController) {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("song.txt");
    fs::write(&path, bytes).unwrap();
    fs::write(dir.path().join("song.ogg"), b"").unwrap();
    let mut controller = EditorController::new();
    controller.open(&path).unwrap();
    (dir, path, controller)
}

#[test]
fn the_view_describes_the_file_and_lists_the_changes() {
    let (_dir, _path, controller) = open(&cp1252_song());
    let view = upgrade_view(controller.loaded().unwrap());
    assert!(view.possible);
    assert_eq!(view.blocked, "");
    assert_eq!(
        view.description,
        "An unversioned song, Windows-1252, CRLF line endings."
    );
    assert_eq!(
        view.changes,
        [
            "Set #VERSION to 1.1.0",
            "Add #AUDIO with the value of #MP3 (#MP3 stays, format 1 still requires it)",
            "Remove #RELATIVE:no",
            "Remove #ENCODING:CP1252",
            "Convert the text from Windows-1252 to UTF-8",
            "Change line endings from CRLF to LF",
        ]
    );
    let json = upgrade_json(&view);
    for part in [
        "\"possible\":true",
        "\"blocked\":\"\"",
        "\"description\":\"An unversioned song, Windows-1252, CRLF line endings.\"",
        "\"changes\":[\"Set #VERSION to 1.1.0\",",
        "\"diff\":[{\"kind\":\"removed\",\"text\":\"#ENCODING:CP1252\"},{\"kind\":\"added\",\"text\":\"#VERSION:1.1.0\"},",
        "{\"kind\":\"skipped\",\"text\":\"\u{2026} 3 unchanged lines \u{2026}\"}",
    ] {
        assert!(json.contains(part), "{part} missing in {json}");
    }
}

#[test]
fn the_upgrade_is_one_undo_step_and_saves_as_utf_8_with_lf() {
    let (_dir, path, mut controller) = open(&cp1252_song());
    assert!(controller.upgrade_song().unwrap());
    let loaded = controller.loaded().unwrap();
    assert_eq!(loaded.song.headers.get("VERSION"), Some("1.1.0"));
    assert_eq!(loaded.song.headers.get("AUDIO"), Some("song.ogg"));
    let view = upgrade_view(loaded);
    assert!(!view.possible);
    assert_eq!(view.blocked, "Nothing to upgrade");
    assert_eq!(
        view.summary,
        "Nothing to upgrade: format 1.1.0, UTF-8 without BOM, LF line endings, ends with E."
    );
    let on_save = properties_view(loaded, &[]).on_save;
    assert_eq!(on_save.encoding, "UTF-8");
    assert!(!on_save.as_read);

    let mut saver = SaveService::new();
    saver.save(controller.loaded_mut().unwrap(), &path).unwrap();
    assert_eq!(
        String::from_utf8(fs::read(&path).unwrap()).unwrap(),
        concat!(
            "#VERSION:1.1.0\n#TITLE:Sch\u{f6}n\n#ARTIST:a\n#MP3:song.ogg\n#AUDIO:song.ogg\n",
            "#BPM:300\n: 0 4 0 x\n- 6\n: 8 4 0 y\nE\n",
        )
    );
    assert!(
        properties_view(controller.loaded().unwrap(), &[])
            .on_save
            .as_read
    );

    assert_eq!(
        controller.undo().as_deref(),
        Some("Upgrade to format 1.1.0")
    );
    let loaded = controller.loaded().unwrap();
    assert_eq!(loaded.song.headers.get("VERSION"), None);
    assert!(upgrade_view(loaded).possible);
}

#[test]
fn a_song_without_changes_is_not_upgraded_again() {
    let text = "#VERSION:1.2.0\n#TITLE:a\n#MP3:song.ogg\n#AUDIO:song.ogg\n#BPM:300\n: 0 4 0 x\nE\n";
    let (_dir, _path, mut controller) = open(text.as_bytes());
    let view = upgrade_view(controller.loaded().unwrap());
    assert!(!view.possible);
    assert!(view.changes.is_empty());
    assert!(view.diff.is_empty());
    assert_eq!(
        view.summary,
        "Nothing to upgrade: format 1.2.0, UTF-8 without BOM, LF line endings, ends with E."
    );
    assert!(
        properties_view(controller.loaded().unwrap(), &[])
            .on_save
            .as_read
    );
    assert!(!controller.upgrade_song().unwrap());
    assert!(controller.undo().is_none());
}

#[test]
fn a_song_of_another_major_version_is_not_upgradable() {
    let text = "#VERSION:2.0.0\n#TITLE:a\n#BPM:300\n: 0 4 0 x\nE\n";
    let (_dir, _path, controller) = open(text.as_bytes());
    let view = upgrade_view(controller.loaded().unwrap());
    assert!(!view.possible);
    assert_eq!(view.blocked, UPGRADE_UNAVAILABLE);
    assert_eq!(view.summary, "The upgrade applies to format 1 songs only.");
}

#[test]
fn a_relative_song_becomes_editable_once_upgraded() {
    let text = "#TITLE:a\n#BPM:300\n#MP3:song.ogg\n#RELATIVE:yes\n: 0 2 0 a\n- 4 6\n: 0 2 0 b\nE\n";
    let (_dir, _path, mut controller) = open(text.as_bytes());
    assert!(controller.loaded().unwrap().song.relative);
    assert!(controller.upgrade_song().unwrap());
    let loaded = controller.loaded().unwrap();
    assert!(!loaded.song.relative);
    assert!(controller.set_property("GENRE", "Pop").unwrap());
}
