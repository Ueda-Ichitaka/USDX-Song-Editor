//! About me: tests for the repair controller of task P7-07 (plan
//! sections 8.2, 6.7, 6.8, 6.11). The controller holds the repair mode
//! (anchor, block, tap, shift #GAP), the anchors with their pinned times, the end
//! pin, the block range and times, the tap session of the tap mode and
//! the shift #GAP range and first-note time (round R-11);
//! `preview` computes the patch the UI ghosts, `apply` commits exactly
//! that patch as one history step (so preview equals what apply
//! commits), `cancel` clears the pending preview and leaves the document
//! unchanged, and `export_entries` builds the anchors.txt content
//! (decision D-12) from the applied changes, the pinned anchors and the
//! end pin. The fixture uses BPM 240 (one beat is 62.5 ms) and no #GAP,
//! so beat b sits at 62.5 b ms.

use tempfile::TempDir;
use usdx_edit::EditError;
use usdx_edit::anchors_export::{AnchorEntry, render};
use usdx_edit::block::{Follow, block_transform};
use usdx_edit::gap_shift::{plan_shift, shift_patch};
use usdx_edit::patch::{Patch, RowOp};
use usdx_edit::retime::{Anchor, Lengths, Outside, Pin, StretchOptions, anchor_stretch};
use usdx_format::bytes::decode;
use usdx_format::rows::{Document, RowKind, classify};
use usdx_format::song::Song;
use usdx_song_editor::bridge::repair::block_state;
use usdx_song_editor::controller::editor::{DiskFormat, LoadedSong};
use usdx_song_editor::controller::fingerprint::FileFingerprint;
use usdx_song_editor::controller::repair::{RepairController, RepairMode};
use usdx_song_editor::controller::tap::TapMode;

/// fixture writes a song text into a fresh temporary directory and
/// returns the directory (kept alive for the test) and the file path.
fn fixture(text: &str) -> (TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().expect("the temporary directory is created");
    let path = dir.path().join("song.txt");
    std::fs::write(&path, text).expect("the fixture is written");
    (dir, path)
}

/// Three lines of three notes each at beats 0/12/24; the phrase ends sit
/// at beats 12 and 24. The syllables carry trailing spaces, so each note
/// is its own word.
const SONG: &str = concat!(
    "#TITLE:T\n#BPM:240\n",
    ": 0 4 0 a \n: 4 4 2 b \n: 8 4 4 c \n- 12\n",
    ": 12 4 0 d \n: 16 4 2 e \n: 20 4 4 f \n- 24\n",
    ": 24 4 0 g \n: 28 4 2 h \n: 32 4 4 i \nE\n",
);

/// loaded builds a document and song from the fixture text.
fn loaded() -> (TempDir, Document, Song) {
    let (dir, path) = fixture(SONG);
    let doc = classify(
        decode(&std::fs::read(&path).expect("the fixture is read")).expect("the song decodes"),
    );
    let song = Song::from_document(&doc);
    (dir, doc, song)
}

/// Three lines with 24-beat gaps: line 0 at beats 0-11, line 1 at
/// 24-35, line 2 at 48-59; the phrase ends sit at beats 13 and 37. The
/// tap test moves single lines rigidly, which collides on the tight
/// fixture but not here.
const SPACED: &str = concat!(
    "#TITLE:T\n#BPM:240\n",
    ": 0 4 0 a \n: 4 4 2 b \n: 8 4 4 c \n- 13\n",
    ": 24 4 0 d \n: 28 4 2 e \n: 32 4 4 f \n- 37\n",
    ": 48 4 0 g \n: 52 4 2 h \n: 56 4 4 i \nE\n",
);

/// spaced builds a document and song from the wide-gapped fixture text.
fn spaced() -> (TempDir, Document, Song) {
    let (dir, path) = fixture(SPACED);
    let doc = classify(
        decode(&std::fs::read(&path).expect("the fixture is read")).expect("the song decodes"),
    );
    let song = Song::from_document(&doc);
    (dir, doc, song)
}

/// loaded_song builds a LoadedSong around a fresh fixture load, the way
/// the controller's open does: fingerprint from the file bytes, a change
/// log snapshot as loaded, an empty history.
fn loaded_song() -> (TempDir, LoadedSong) {
    let (dir, path) = fixture(SONG);
    let bytes = std::fs::read(&path).expect("the fixture is read");
    let doc = classify(decode(&bytes).expect("the song decodes"));
    let song = Song::from_document(&doc);
    let changes = usdx_edit::changes::ChangeLog::snapshot(&doc, &song);
    let loaded = LoadedSong {
        path,
        fingerprint: FileFingerprint::new(bytes.len() as u64, None, &bytes),
        disk_format: DiskFormat::of(&doc),
        document: doc,
        song,
        history: usdx_edit::history::History::new(),
        changes,
        read_only: false,
        marks: Default::default(),
        pitch_forced: false,
    };
    (dir, loaded)
}

/// options builds the controller's stretch options: the lines before and
/// after the anchors keep their times, the lengths keep their beat
/// count, no end pin.
fn options() -> StretchOptions {
    StretchOptions {
        before: Outside::Keep,
        after: Outside::Keep,
        lengths: Lengths::Keep,
        end_pin_ms: None,
    }
}

/// note_starts lists the current start beat of every note row in row
/// order.
fn note_starts(doc: &Document) -> Vec<i64> {
    doc.rows
        .iter()
        .filter_map(|row| match &row.kind {
            RowKind::Note(note) => Some(note.start),
            _ => None,
        })
        .collect()
}

#[test]
fn pin_current_line_creates_and_updates_one_anchor_per_line() {
    let mut repair = RepairController::new();
    assert_eq!(repair.mode(), RepairMode::Anchor);
    repair.pin_current_line_at(0, 500.0);
    assert_eq!(
        repair.anchors(),
        &[Anchor {
            line: 0,
            target_ms: 500.0,
            pin: Pin::Start,
        }]
    );
    // Pinning the same line again updates the target, it does not add a
    // second anchor.
    repair.pin_current_line_at(0, 600.0);
    assert_eq!(repair.anchors()[0].target_ms, 600.0);
    // A second anchor on another line.
    repair.pin_current_line_at(2, 2500.0);
    assert_eq!(repair.anchors().len(), 2);
    repair.set_anchor_ms(1, 2600.0);
    assert_eq!(repair.anchors()[1].target_ms, 2600.0);
    repair.remove_anchor(0);
    assert_eq!(repair.anchors().len(), 1);
    assert_eq!(repair.anchors()[0].line, 2);
}

#[test]
fn anchor_preview_equals_what_apply_commits() {
    let (_dir, doc, song) = loaded();
    let mut repair = RepairController::new();
    // Line 0 pinned at beat 8 (500 ms), line 2 at beat 32 (2000 ms): the
    // whole voice shifts rigidly by 8 beats.
    repair.pin_current_line_at(0, 500.0);
    repair.pin_current_line_at(2, 2000.0);
    let patch =
        anchor_stretch(&doc, &song, 0, repair.anchors(), &options()).expect("the stretch plans");
    assert_eq!(
        repair.preview(&doc, &song, 0).expect("the preview plans"),
        &patch
    );

    // The apply commits exactly this preview as one history step.
    let (_dir2, mut loaded_song) = loaded_song();
    let mut expected = loaded_song.document.clone();
    patch.apply(&mut expected).expect("the preview applies");
    repair
        .apply(&mut loaded_song, 0)
        .expect("the apply commits");
    assert_eq!(note_starts(&loaded_song.document), note_starts(&expected));
    assert_eq!(loaded_song.song, Song::from_document(&loaded_song.document));
    assert!(loaded_song.history.is_dirty(), "the apply is one undo step");
}

#[test]
fn anchor_apply_moves_the_lines_to_the_pinned_times() {
    let (_dir, doc, song) = loaded();
    let mut repair = RepairController::new();
    repair.pin_current_line_at(0, 500.0);
    repair.pin_current_line_at(2, 2000.0);
    repair.preview(&doc, &song, 0).expect("the preview plans");
    let (_dir2, mut loaded_song) = loaded_song();
    repair
        .apply(&mut loaded_song, 0)
        .expect("the apply commits");
    // The segment map is rigid (k = 1): every line shifts by 8 beats,
    // the lengths keep their 4 beats.
    assert_eq!(
        note_starts(&loaded_song.document),
        vec![8, 12, 16, 20, 24, 28, 32, 36, 40]
    );
}

#[test]
fn cancel_clears_the_preview_and_leaves_the_document_unchanged() {
    let (_dir, doc, song) = loaded();
    let mut repair = RepairController::new();
    repair.pin_current_line_at(0, 500.0);
    repair.preview(&doc, &song, 0).expect("the preview plans");
    repair.cancel();
    assert_eq!(note_starts(&doc), vec![0, 4, 8, 12, 16, 20, 24, 28, 32]);
    assert!(!repair.has_preview(), "the cancelled preview is gone");
}

#[test]
fn block_mode_previews_the_block_transform() {
    let (_dir, doc, song) = loaded();
    let mut repair = RepairController::new();
    repair.set_mode(RepairMode::Block);
    repair.set_block(0, 0, 0);
    repair.set_block_times(500.0, 1250.0);
    repair.set_follow(Follow::MoveAlong);
    let patch = block_transform(&doc, &song, 0, 0..1, 500.0, 1250.0, Follow::MoveAlong)
        .expect("the block plans");
    assert_eq!(
        repair.preview(&doc, &song, 0).expect("the preview plans"),
        &patch,
        "the block mode's preview is the block transform's patch"
    );
    // Applied, line 0 moves to beats 8..20 and the following lines shift
    // along by the block's end offset of 8 beats.
    let (_dir2, mut loaded_song) = loaded_song();
    repair
        .apply(&mut loaded_song, 0)
        .expect("the apply commits");
    assert_eq!(
        note_starts(&loaded_song.document),
        vec![8, 12, 16, 20, 24, 28, 32, 36, 40]
    );
}

#[test]
fn tap_mode_previews_the_session_result() {
    // The tap mapping shifts every tapped line rigidly onto its tap and
    // the collision pass resolves overlaps; this fixture spaces the
    // lines 24 beats apart, so the tapped lines' rigid shifts collide
    // with nothing and the expectations stay readable.
    let (_dir, doc, song) = spaced();
    let mut repair = RepairController::new();
    repair.set_mode(RepairMode::Tap);
    repair
        .start_tap_session(&doc, &song, 0, 0, 1, TapMode::Line, 1.0, 0.0, 2000.0)
        .expect("the session builds");
    {
        let session = repair.tap_session_mut().expect("the session exists");
        session.start();
        session.tick(0.0);
        session.tick(500.0);
        session.key_down(500.0, false);
        session.tick(2000.0);
        session.key_down(2000.0, false);
    }
    let patch = repair.preview(&doc, &song, 0).expect("the preview plans");
    let mut expected = doc.clone();
    patch.apply(&mut expected).expect("the patch applies");
    // Line 0 moves rigidly onto 500 ms (beat 8), line 1 onto 2000 ms
    // (beat 32); line 2 keeps its times.
    assert_eq!(
        note_starts(&expected),
        vec![8, 12, 16, 32, 36, 40, 48, 52, 56]
    );
}

#[test]
fn export_entries_lists_the_applied_changes_pins_and_end() {
    let (_dir, mut loaded_song) = loaded_song();
    let mut repair = RepairController::new();
    // One anchor (line 0 at 500 ms) and the end pin: the pin stretches
    // the lines after the anchor so the voice's last note ends at
    // 5000 ms (plan 6.7), so all three lines changed and are exported
    // (decision D-12); line 0's entry carries its pinned time.
    repair.pin_current_line_at(0, 500.0);
    repair.set_end_pin(Some(5000.0));
    repair
        .apply(&mut loaded_song, 0)
        .expect("the apply commits");
    let (entries, end) = repair.export_entries(&loaded_song);
    assert_eq!(
        entries,
        vec![
            AnchorEntry {
                time_ms: 500.0,
                text: "a b c".to_owned(),
                source_line: 0,
            },
            AnchorEntry {
                time_ms: 2000.0,
                text: "d e f".to_owned(),
                source_line: 1,
            },
            AnchorEntry {
                time_ms: 3500.0,
                text: "g h i".to_owned(),
                source_line: 2,
            },
        ]
    );
    assert_eq!(end, Some(5000.0));
    let file = render("T", "0.1.0", "2026-11-16", &entries, end).expect("the file renders");
    assert!(file.contains("0:00.50 | a b c\n"));
    assert!(file.ends_with("end 0:05.00\n"));
}

#[test]
fn an_anchor_below_beat_zero_surfaces_the_gap_shift() {
    let (_dir, doc, song) = loaded();
    let mut repair = RepairController::new();
    repair.pin_current_line_at(0, -500.0);
    assert!(matches!(
        repair.preview(&doc, &song, 0),
        Err(EditError::NeedsGapShift(_))
    ));
    // A refused preview leaves no patch to ghost.
    assert!(repair.preview_patch().is_none());
}

#[test]
fn preview_patch_exposes_the_pending_patch_for_the_ghost_notes() {
    let (_dir, doc, song) = loaded();
    let mut repair = RepairController::new();
    assert!(repair.preview_patch().is_none(), "nothing previewed yet");
    repair.pin_current_line_at(0, 500.0);
    repair.preview(&doc, &song, 0).expect("the preview plans");
    assert!(repair.preview_patch().is_some(), "the patch is pending");
    repair.cancel();
    assert!(repair.preview_patch().is_none(), "cancel clears it");
}

#[test]
fn set_block_remembers_the_block_voice_and_range() {
    let mut repair = RepairController::new();
    assert_eq!(repair.block_voice(), None, "no block yet");
    // The block's line range is voice-local and half open; the voice
    // the bridge derived the global lines from is kept for the UI's
    // span and global numbers.
    repair.set_block(4, 9, 1);
    assert_eq!(repair.block(), Some(&(4..10)));
    assert_eq!(repair.block_voice(), Some(1));
}

#[test]
fn block_state_reports_the_bar_numbers_with_the_new_times() {
    let (_dir, doc, song) = loaded();
    let mut repair = RepairController::new();
    // Without a block: no lines, no span, no scale, Move along (the
    // default, user decision 2026-11-17).
    assert_eq!(
        block_state(&doc, &song, &repair),
        (-1, -1, -1.0, -1.0, 0, 0.0, -1.0, -1.0, 1)
    );
    // The fixture's lines 0..=1: the notes span 0..1500 ms, 6 notes.
    // The bridge's setBlock initializes the new times to the old note
    // span (identity preview, user decision 2026-11-17); the
    // controller-level test mirrors that call.
    repair.set_block(0, 1, 0);
    repair.set_block_times(0.0, 1500.0);
    assert_eq!(
        block_state(&doc, &song, &repair),
        (0, 1, 0.0, 1500.0, 6, 1.0, 0.0, 1500.0, 1)
    );
    repair.set_block_times(0.0, 750.0);
    assert_eq!(
        block_state(&doc, &song, &repair),
        (0, 1, 0.0, 1500.0, 6, 0.5, 0.0, 750.0, 1)
    );
    // Stay after the Following lines toggle.
    repair.set_follow(Follow::Stay);
    assert_eq!(block_state(&doc, &song, &repair).8, 0);
}

#[test]
fn the_note_lengths_toggle_switches_the_planner() {
    let (_dir, doc, song) = loaded();
    let mut repair = RepairController::new();
    // Keep is the default (user decision 2026-11-17).
    assert_eq!(repair.note_lengths(), Lengths::Keep);
    // Line 0 stays, line 2 lands at beat 48 (3000 ms): the middle line
    // stretches by 3.5x.
    repair.pin_current_line_at(0, 0.0);
    repair.pin_current_line_at(2, 3000.0);
    let keep = repair
        .preview(&doc, &song, 0)
        .expect("the preview plans")
        .clone();
    repair.set_note_lengths(Lengths::Scale);
    let scale = repair
        .preview(&doc, &song, 0)
        .expect("the preview plans")
        .clone();
    // A note of the stretched middle line (row 4) keeps its 4-beat
    // length under Keep and stretches under Scale.
    let length_of = |patch: &Patch, row_id: u32| -> i64 {
        for op in &patch.ops {
            if let RowOp::Replace { id, after, .. } = op
                && id.0 == row_id
                && let RowKind::Note(note) = &after.kind
            {
                return note.length;
            }
        }
        panic!("row {row_id} is not in the patch");
    };
    assert_eq!(length_of(&keep, 4), 4);
    assert!(
        length_of(&scale, 4) > 4,
        "the stretched line's note lengths scale"
    );
    // Switching back restores the Keep patch.
    repair.set_note_lengths(Lengths::Keep);
    let keep_again = repair
        .preview(&doc, &song, 0)
        .expect("the preview plans")
        .clone();
    assert_eq!(length_of(&keep_again, 4), 4);
}

#[test]
fn a_preview_that_changes_nothing_is_no_preview() {
    // Without anchors, or with an anchor that pins a line where it already
    // starts, the planned patch changes nothing: nothing to ghost and
    // nothing for Apply.
    let (_dir, doc, song) = loaded();
    let mut repair = RepairController::new();
    repair
        .preview(&doc, &song, 0)
        .expect("the empty plan is no error");
    assert!(!repair.has_preview(), "no anchors, no preview");
    assert!(repair.preview_patch().is_none());
    repair.pin_current_line_at(1, 750.0);
    repair
        .preview(&doc, &song, 0)
        .expect("the plan is no error");
    assert!(!repair.has_preview(), "line 1 already starts at 750 ms");
    repair.pin_current_line_at(1, 1000.0);
    repair
        .preview(&doc, &song, 0)
        .expect("the plan is no error");
    assert!(repair.has_preview(), "a moved line previews");
}

#[test]
fn applying_a_plan_that_changes_nothing_adds_no_undo_step() {
    let (_dir, mut loaded) = loaded_song();
    let mut repair = RepairController::new();
    repair
        .apply(&mut loaded, 0)
        .expect("the empty plan is no error");
    assert!(!loaded.history.is_dirty());
    assert_eq!(loaded.history.undo_label(), None);
}

// ---- The shift #GAP mode (round R-11, UI_SPEC 4.12) ----

#[test]
fn shift_mode_previews_the_gap_shift() {
    let (_dir, doc, song) = loaded();
    let mut repair = RepairController::new();
    repair.set_mode(RepairMode::Shift);
    repair.set_shift_range(0, 2, 0);
    repair.set_shift_target(Some(100.0));
    let patch = shift_patch(&doc, &song, 0, 0..3, 100.0).expect("the shift plans");
    assert_eq!(
        repair.preview(&doc, &song, 0).expect("the preview plans"),
        &patch,
        "the shift mode's preview is the shift's patch"
    );
    assert!(repair.has_preview());
}

#[test]
fn shift_mode_without_a_first_note_time_has_no_preview() {
    let (_dir, doc, song) = loaded();
    let mut repair = RepairController::new();
    repair.set_mode(RepairMode::Shift);
    repair.set_shift_range(0, 2, 0);
    repair
        .preview(&doc, &song, 0)
        .expect("an unset anchor is no error");
    assert!(!repair.has_preview());
    assert_eq!(repair.shift_plan(&doc, &song), None);
}

#[test]
fn shift_mode_without_a_range_is_refused() {
    let (_dir, doc, song) = loaded();
    let mut repair = RepairController::new();
    repair.set_mode(RepairMode::Shift);
    repair.set_shift_target(Some(100.0));
    assert!(matches!(
        repair.preview(&doc, &song, 0),
        Err(EditError::StalePatch(_))
    ));
}

#[test]
fn a_new_first_line_clears_the_shift_anchor_and_a_new_last_line_keeps_it() {
    let mut repair = RepairController::new();
    repair.set_shift_range(0, 2, 0);
    repair.set_shift_target(Some(100.0));
    repair.set_shift_range(0, 1, 0);
    assert_eq!(repair.shift_target(), Some(100.0), "the anchor line stays");
    assert_eq!(repair.shift_range(), Some(&(0..2)));
    assert_eq!(repair.shift_voice(), Some(0));
    repair.set_shift_range(1, 1, 0);
    assert_eq!(repair.shift_target(), None, "the anchor line changed");
    repair.set_shift_target(Some(900.0));
    repair.set_shift_range(1, 2, 1);
    assert_eq!(repair.shift_target(), None, "another voice is another line");
}

#[test]
fn shift_plan_reports_the_planned_shift() {
    let (_dir, doc, song) = loaded();
    let mut repair = RepairController::new();
    repair.set_shift_range(0, 2, 0);
    repair.set_shift_target(Some(100.0));
    let expected = plan_shift(&doc, &song, 0, 0..3, 100.0).expect("the shift plans");
    assert_eq!(repair.shift_plan(&doc, &song), Some(Ok(expected)));
}

#[test]
fn shift_apply_commits_the_gap_as_one_undo_step() {
    let (_dir, mut loaded) = loaded_song();
    let mut repair = RepairController::new();
    repair.set_mode(RepairMode::Shift);
    repair.set_shift_range(0, 2, 0);
    repair.set_shift_target(Some(125.0));
    repair.apply(&mut loaded, 0).expect("the apply commits");
    assert_eq!(loaded.song.timing.expect("timed").gap_ms, 125.0);
    assert_eq!(
        note_starts(&loaded.document),
        vec![0, 4, 8, 12, 16, 20, 24, 28, 32]
    );
    assert_eq!(loaded.history.undo_label(), Some("Shift #GAP"));
}

#[test]
fn clearing_the_shift_anchor_clears_the_preview() {
    let (_dir, doc, song) = loaded();
    let mut repair = RepairController::new();
    repair.set_mode(RepairMode::Shift);
    repair.set_shift_range(0, 2, 0);
    repair.set_shift_target(Some(100.0));
    repair.preview(&doc, &song, 0).expect("the preview plans");
    repair.set_shift_target(None);
    assert!(!repair.has_preview());
    assert_eq!(repair.shift_target(), None);
}

#[test]
fn forget_shift_drops_the_range_and_the_first_note_time() {
    let mut repair = RepairController::new();
    repair.set_shift_range(0, 2, 0);
    repair.set_shift_target(Some(100.0));
    repair.forget_shift();
    assert_eq!(repair.shift_range(), None);
    assert_eq!(repair.shift_target(), None);
}
