//! About me: tests for the review marks of a new song (task P10-08, plan
//! section 8.9, UI_SPEC 4.13 "After Create"). A mark sits on a note whose
//! pitch was borrowed when the song was created; it goes away when the note
//! leaves that pitch (an edit or an undo), with Clear marks, or with the
//! note. Row ids are row indices, so the marks follow the row ops of every
//! applied step: an insert shifts the rows after it, a removal drops its
//! row and shifts the rows after it back. Previous and Next step through
//! the marks in song order and stop at the ends (user decision 2026-12-19,
//! "Stop at the ends"). The editor controller keeps the marks with the
//! loaded song: every commit, undo and redo moves them (also the repair
//! page's apply, through `LoadedSong::commit`), Previous and Next select
//! the marked note and go to its line, and the lines count their marks.
//! The pitch overlay shows for the created song without changing the
//! setting (user decision 2026-12-19, "This song only").

use usdx_edit::history::History;
use usdx_edit::ops;
use usdx_format::bytes::decode;
use usdx_format::rows::{Document, RowId, RowKind, classify};
use usdx_format::song::Song;
use usdx_song_editor::controller::EditorController;
use usdx_song_editor::controller::review_marks::{ReviewMarks, review_message, review_pill};

/// SONG has two lines: notes a, b, c, then d, e (pitches 0, 2, 4, 5, 7).
const SONG: &str = "#TITLE:T\n#ARTIST:A\n#BPM:100\n#GAP:0\n\
: 0 2 0 a\n: 2 2 2 b\n: 4 2 4 c\n- 7\n: 8 2 5 d\n: 10 2 7 e\nE\n";

/// doc classifies the song text.
fn doc() -> Document {
    classify(decode(SONG.as_bytes()).expect("the text decodes"))
}

/// notes lists the note row ids in song order.
fn notes(doc: &Document) -> Vec<RowId> {
    doc.rows
        .iter()
        .enumerate()
        .filter(|(_, row)| matches!(row.kind, RowKind::Note(_)))
        .map(|(index, _)| RowId(index as u32))
        .collect()
}

/// commit applies a patch through the history and lets the marks follow it.
fn commit(
    doc: &mut Document,
    history: &mut History,
    marks: &mut ReviewMarks,
    build: impl FnOnce(&Document, &Song) -> usdx_edit::Patch,
) {
    let song = Song::from_document(doc);
    let patch = build(doc, &song);
    let ops = patch.ops.clone();
    history.commit(doc, patch).expect("the patch applies");
    marks.follow(&ops, doc);
}

/// undo takes the last step back and lets the marks follow its inverse.
fn undo(doc: &mut Document, history: &mut History, marks: &mut ReviewMarks) {
    let ops = history.next_undo().expect("a step").inverse().ops;
    history.undo(doc).expect("undone");
    marks.follow(&ops, doc);
}

#[test]
fn the_borrowed_notes_in_song_order_are_marked() {
    let doc = doc();
    let ids = notes(&doc);
    let marks = ReviewMarks::from_borrowed(&doc, &[1, 3]);
    assert_eq!(marks.len(), 2);
    assert!(marks.contains(ids[1]));
    assert!(marks.contains(ids[3]));
    assert!(!marks.contains(ids[0]));
}

#[test]
fn indices_past_the_last_note_mark_nothing() {
    let doc = doc();
    let marks = ReviewMarks::from_borrowed(&doc, &[4, 9]);
    assert_eq!(marks.len(), 1);
}

#[test]
fn a_pitch_change_removes_the_mark() {
    let mut doc = doc();
    let ids = notes(&doc);
    let mut history = History::new();
    let mut marks = ReviewMarks::from_borrowed(&doc, &[1, 3]);
    commit(&mut doc, &mut history, &mut marks, |doc, song| {
        ops::transpose(doc, song, &[ids[1]], 1).expect("a patch")
    });
    assert!(!marks.contains(ids[1]));
    assert!(marks.contains(ids[3]));
    // Going back to the borrowed pitch does not bring the mark back.
    undo(&mut doc, &mut history, &mut marks);
    assert!(!marks.contains(ids[1]));
}

#[test]
fn an_edit_that_keeps_the_pitch_keeps_the_mark() {
    let mut doc = doc();
    let ids = notes(&doc);
    let mut history = History::new();
    let mut marks = ReviewMarks::from_borrowed(&doc, &[1]);
    commit(&mut doc, &mut history, &mut marks, |doc, song| {
        ops::set_text(doc, song, ids[1], "bee").expect("a patch")
    });
    commit(&mut doc, &mut history, &mut marks, |doc, song| {
        ops::set_pitch(doc, song, &[ids[1]], 2).expect("a patch")
    });
    assert!(marks.contains(ids[1]));
}

#[test]
fn an_undo_that_leaves_another_pitch_removes_the_mark() {
    let mut doc = doc();
    let ids = notes(&doc);
    let mut history = History::new();
    let mut marks = ReviewMarks::default();
    commit(&mut doc, &mut history, &mut marks, |doc, song| {
        ops::set_pitch(doc, song, &[ids[1]], 9).expect("a patch")
    });
    // Marked at pitch 9; the undo gives the note its pitch 2 back.
    let mut marks = ReviewMarks::from_borrowed(&doc, &[1]);
    undo(&mut doc, &mut history, &mut marks);
    assert!(marks.is_empty());
}

#[test]
fn an_insert_before_a_mark_moves_it_with_its_note() {
    let mut doc = doc();
    let ids = notes(&doc);
    let mut history = History::new();
    let mut marks = ReviewMarks::from_borrowed(&doc, &[1, 3]);
    commit(&mut doc, &mut history, &mut marks, |doc, song| {
        ops::insert_note(doc, song, Some(ids[0]), 1, 1, 9, None).expect("a patch")
    });
    let moved = notes(&doc);
    assert_eq!(marks.len(), 2);
    assert!(marks.contains(moved[2]), "b is the third note now");
    assert!(marks.contains(moved[4]), "d is the fifth note now");
    undo(&mut doc, &mut history, &mut marks);
    assert!(marks.contains(ids[1]));
    assert!(marks.contains(ids[3]));
}

#[test]
fn deleting_a_marked_note_drops_its_mark_and_moves_the_others() {
    let mut doc = doc();
    let ids = notes(&doc);
    let mut history = History::new();
    let mut marks = ReviewMarks::from_borrowed(&doc, &[1, 3]);
    commit(&mut doc, &mut history, &mut marks, |doc, song| {
        ops::delete_notes(doc, song, &[ids[1]]).expect("a patch")
    });
    let left = notes(&doc);
    assert_eq!(marks.len(), 1);
    assert!(marks.contains(left[2]), "d is the third note now");
}

#[test]
fn a_split_keeps_the_mark_on_the_left_part() {
    let mut doc = doc();
    let ids = notes(&doc);
    let mut history = History::new();
    let mut marks = ReviewMarks::from_borrowed(&doc, &[1, 3]);
    commit(&mut doc, &mut history, &mut marks, |doc, song| {
        ops::split_note(doc, song, ids[1], 3).expect("a patch")
    });
    let split = notes(&doc);
    assert!(marks.contains(split[1]));
    assert!(!marks.contains(split[2]), "the right part is a new note");
    assert!(marks.contains(split[4]), "d moved by the inserted part");
}

#[test]
fn clear_removes_every_mark() {
    let doc = doc();
    let mut marks = ReviewMarks::from_borrowed(&doc, &[0, 1, 3]);
    marks.clear();
    assert!(marks.is_empty());
}

#[test]
fn next_and_previous_follow_song_order_and_stop_at_the_ends() {
    let doc = doc();
    let ids = notes(&doc);
    let marks = ReviewMarks::from_borrowed(&doc, &[1, 3, 4]);
    // Nothing selected: Next starts at the first mark, Previous at the last.
    assert_eq!(marks.next_after(None), Some(ids[1]));
    assert_eq!(marks.previous_before(None), Some(ids[4]));
    assert_eq!(marks.next_after(Some(ids[1])), Some(ids[3]));
    assert_eq!(marks.previous_before(Some(ids[3])), Some(ids[1]));
    assert_eq!(marks.next_after(Some(ids[4])), None);
    assert_eq!(marks.previous_before(Some(ids[1])), None);
    // From an unmarked note: the marks around it.
    assert_eq!(marks.next_after(Some(ids[2])), Some(ids[3]));
    assert_eq!(marks.previous_before(Some(ids[2])), Some(ids[1]));
    assert_eq!(marks.previous_before(Some(ids[0])), None);
}

#[test]
fn a_line_counts_its_marks() {
    let doc = doc();
    let song = Song::from_document(&doc);
    let marks = ReviewMarks::from_borrowed(&doc, &[0, 1, 3]);
    let lines = &song.voices[0].lines;
    assert_eq!(marks.count_in(&lines[0]), 2);
    assert_eq!(marks.count_in(&lines[1]), 1);
}

#[test]
fn the_texts_name_the_count() {
    assert_eq!(
        review_message(27),
        "27 notes got the pitch of a neighbour because no pitch was detected under them. \
         They are outlined until you change them."
    );
    assert_eq!(
        review_message(1),
        "1 note got the pitch of a neighbour because no pitch was detected under it. \
         It is outlined until you change it."
    );
    assert_eq!(review_pill(2), "2 notes to review");
    assert_eq!(review_pill(1), "1 note to review");
}

// ---- The editor controller ----

/// opened loads SONG into an editor controller.
fn opened() -> (tempfile::TempDir, EditorController) {
    let dir = tempfile::tempdir().expect("a temp dir");
    let path = dir.path().join("song.txt");
    std::fs::write(&path, SONG).expect("written");
    let mut controller = EditorController::new();
    controller.open(&path).expect("the song loads");
    (dir, controller)
}

/// note_ids lists the loaded song's note rows in song order.
fn note_ids(controller: &EditorController) -> Vec<RowId> {
    notes(&controller.loaded().expect("loaded").document)
}

#[test]
fn the_controller_marks_the_borrowed_notes_and_counts_them_per_line() {
    let (_dir, mut controller) = opened();
    assert_eq!(controller.review_count(), 0);
    controller.mark_for_review(&[1, 3, 4]);
    assert_eq!(controller.review_count(), 3);
    assert_eq!(controller.line_review_counts(), [1, 2]);
    let ids = note_ids(&controller);
    assert!(controller.is_marked(ids[1]));
    assert!(!controller.is_marked(ids[0]));
}

#[test]
fn the_controllers_edits_undo_and_redo_move_the_marks() {
    let (_dir, mut controller) = opened();
    controller.mark_for_review(&[1, 3]);
    let ids = note_ids(&controller);
    controller.select_note(
        ids[0],
        usdx_song_editor::controller::editing::SelectionMode::Set,
    );
    controller.insert_note_after().expect("inserted");
    let moved = note_ids(&controller);
    assert!(controller.is_marked(moved[2]));
    assert!(controller.is_marked(moved[4]));
    controller.undo().expect("undone");
    assert!(controller.is_marked(ids[1]) && controller.is_marked(ids[3]));
    controller.redo().expect("redone");
    assert!(controller.is_marked(moved[2]) && controller.is_marked(moved[4]));
}

#[test]
fn a_transposed_marked_note_loses_its_mark_for_good() {
    let (_dir, mut controller) = opened();
    controller.mark_for_review(&[1]);
    let ids = note_ids(&controller);
    controller.select_note(
        ids[1],
        usdx_song_editor::controller::editing::SelectionMode::Set,
    );
    controller.transpose_selection(1).expect("transposed");
    assert_eq!(controller.review_count(), 0);
    controller.undo().expect("undone");
    assert_eq!(controller.review_count(), 0);
}

#[test]
fn a_loaded_songs_commit_moves_the_marks() {
    let (_dir, mut controller) = opened();
    controller.mark_for_review(&[1]);
    let ids = note_ids(&controller);
    let loaded = controller.loaded_mut().expect("loaded");
    let patch = ops::delete_notes(&loaded.document, &loaded.song, &[ids[0]]).expect("a patch");
    loaded.commit(patch).expect("committed");
    assert!(loaded.marks.contains(ids[0]), "b moved up into a's row");
}

#[test]
fn next_and_previous_select_the_marked_note_and_go_to_its_line() {
    let (_dir, mut controller) = opened();
    controller.mark_for_review(&[1, 3]);
    let ids = note_ids(&controller);
    assert!(controller.has_next_marked());
    assert!(controller.select_next_marked());
    assert_eq!(
        controller.selection().iter().copied().collect::<Vec<_>>(),
        [ids[1]]
    );
    assert_eq!(controller.current_line(), 0);
    assert!(controller.select_next_marked());
    assert_eq!(
        controller.selection().iter().copied().collect::<Vec<_>>(),
        [ids[3]]
    );
    assert_eq!(controller.current_line(), 1);
    // The last mark: Next stops, Previous goes back.
    assert!(!controller.has_next_marked());
    assert!(!controller.select_next_marked());
    assert!(controller.has_previous_marked());
    assert!(controller.select_previous_marked());
    assert_eq!(
        controller.selection().iter().copied().collect::<Vec<_>>(),
        [ids[1]]
    );
    assert!(!controller.has_previous_marked());
}

#[test]
fn clear_marks_and_another_song_remove_the_marks() {
    let (dir, mut controller) = opened();
    controller.mark_for_review(&[1, 3]);
    controller.clear_review_marks();
    assert_eq!(controller.review_count(), 0);
    controller.mark_for_review(&[1]);
    controller
        .open(&dir.path().join("song.txt"))
        .expect("reloads");
    assert_eq!(controller.review_count(), 0);
}

#[test]
fn the_pitch_overlay_override_lasts_for_this_song_only() {
    // User decision 2026-12-19, "This song only": Create shows the pitch
    // overlay for the new song without changing the setting.
    let (dir, mut controller) = opened();
    assert!(!controller.pitch_forced());
    controller.force_pitch(true);
    assert!(controller.pitch_forced());
    controller.force_pitch(false);
    assert!(!controller.pitch_forced());
    controller.force_pitch(true);
    controller
        .open(&dir.path().join("song.txt"))
        .expect("reloads");
    assert!(!controller.pitch_forced());
}
