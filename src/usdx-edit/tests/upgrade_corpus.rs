//! About me: the opt-in corpus check of the format upgrade (task P8-01).
//! For every real song in the `USDX_CORPUS` folders it plans the upgrade
//! and asserts that the patch applies, that the upgraded bytes decode as
//! UTF-8 without BOM and end with "E\n", that planning again finds nothing
//! left to upgrade, and that undo restores the original bytes. It is
//! ignored by default; `scripts/dev.sh corpus` runs it.

use std::path::{Path, PathBuf};

use usdx_edit::upgrade::plan_upgrade;
use usdx_format::bytes::{TextEncoding, decode};
use usdx_format::rows::{Document, RowKind, classify};
use usdx_format::serialize::serialize;
use usdx_format::song::Song;

/// song_files walks a corpus folder for the song files that carry a #BPM.
fn song_files(root: &Path) -> Vec<(PathBuf, Vec<u8>, Document)> {
    let helpers = ["lyrics.txt", "language.txt", "song_end.txt", "anchors.txt"];
    let mut songs = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = std::fs::read_dir(&dir)
            .unwrap_or_else(|error| panic!("{} is not readable: {error}", dir.display()));
        for entry in entries {
            let path = entry.expect("the corpus entry reads").path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default()
                .to_lowercase();
            if !name.ends_with(".txt") || helpers.contains(&name.as_str()) {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            let Ok(file) = decode(&bytes) else {
                continue;
            };
            let doc = classify(file);
            if doc.rows.iter().any(
                |row| matches!(&row.kind, RowKind::Header { key, value } if key == "BPM" && !value.is_empty()),
            ) {
                songs.push((path, bytes, doc));
            }
        }
    }
    songs.sort_by(|left, right| left.0.cmp(&right.0));
    songs
}

#[test]
#[ignore = "run by scripts/dev.sh corpus"]
fn every_corpus_song_upgrades_and_undoes_exactly() {
    let Some(corpus) = std::env::var_os("USDX_CORPUS") else {
        eprintln!("skipped: USDX_CORPUS is not set");
        return;
    };
    let (mut songs, mut upgraded) = (0, 0);
    for folder in std::env::split_paths(&corpus) {
        for (path, bytes, doc) in song_files(&folder) {
            songs += 1;
            let song = Song::from_document(&doc);
            let plan = plan_upgrade(&doc, &song);
            if plan.is_empty() {
                continue;
            }
            upgraded += 1;
            let mut work = doc.clone();
            plan.patch
                .apply(&mut work)
                .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            let written = serialize(&work).expect("UTF-8 encodes every text");
            assert_eq!(written, plan.bytes, "{}", path.display());
            let reread = decode(&written).expect("the upgraded bytes decode");
            assert_eq!(reread.encoding, TextEncoding::Utf8, "{}", path.display());
            assert!(!reread.bom, "{}", path.display());
            assert!(written.ends_with(b"E\n"), "{}", path.display());
            let again = classify(reread);
            assert!(
                plan_upgrade(&again, &Song::from_document(&again)).is_empty(),
                "{}: a second upgrade still finds changes",
                path.display()
            );
            plan.patch
                .inverse()
                .apply(&mut work)
                .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            assert_eq!(serialize(&work).ok(), Some(bytes), "{}", path.display());
        }
    }
    eprintln!("upgrade corpus: {songs} songs, {upgraded} with changes");
}
