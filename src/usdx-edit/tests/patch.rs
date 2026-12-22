//! About me: tests for the patch layer (task P2-01, plan section 6.1). They
//! assert that replace, insert and remove change the document exactly, that a
//! patch built for another document state fails cleanly and leaves the
//! document untouched, that every patch's inverse restores the original
//! document (including dirty flags and raw text), and the apply/inverse
//! identity proptest over generated documents and generated valid patches.
//! The file operation (task P8-01) swaps the encoding facts and the lines
//! after E and inverts exactly. follow_row tells where a row moves through a
//! patch's operations, so ids kept outside the document follow the edit.

use proptest::prelude::*;
use usdx_edit::patch::FileState;
use usdx_edit::patch::follow_row;
use usdx_edit::{EditError, Patch, RowOp};
use usdx_format::bytes::{
    DecodedFileMeta, EncodingSource, RawLine, Terminator, TextEncoding, decode,
};
use usdx_format::rows::{Document, NoteRow, NoteType, Row, RowId, RowKind, classify};

/// doc classifies a decoded text.
fn doc(text: &str) -> Document {
    classify(decode(text.as_bytes()).expect("the text decodes"))
}

/// note_row builds a note row kind.
fn note_row(start: i64, pitch: i64, text: &str) -> RowKind {
    RowKind::Note(NoteRow {
        kind: NoteType::Normal,
        start,
        length: 4,
        pitch,
        text: text.to_owned(),
    })
}

/// raw builds a raw line with the given text and an LF terminator.
fn raw(text: &str) -> RawLine {
    RawLine {
        text: text.to_owned(),
        terminator: Terminator::Lf,
    }
}

/// row builds a row for a patch.
fn row(id: u32, kind: RowKind, text: &str) -> Row {
    Row {
        id: RowId(id),
        raw: raw(text),
        kind,
        dirty: false,
    }
}

/// applied runs a patch on a copy of the document and returns the copy.
fn applied(patch: &Patch, doc: &Document) -> Document {
    let mut copy = doc.clone();
    patch
        .apply(&mut copy)
        .unwrap_or_else(|error| panic!("the patch does not apply: {error}"));
    copy
}

/// restored runs a patch and its inverse on a copy and returns the copy.
fn restored(patch: &Patch, doc: &Document) -> Document {
    let mut copy = doc.clone();
    patch
        .apply(&mut copy)
        .unwrap_or_else(|error| panic!("the patch does not apply: {error}"));
    patch
        .inverse()
        .apply(&mut copy)
        .unwrap_or_else(|error| panic!("the inverse does not apply: {error}"));
    copy
}

/// changed_row clones a document row with a changed start beat and dirty flag.
fn changed_row(doc: &Document, index: usize) -> Row {
    let mut after = doc.rows[index].clone();
    if let RowKind::Note(note) = &mut after.kind {
        note.start += 1;
    }
    after.dirty = true;
    after
}

// ---- Replace ----

#[test]
fn a_replace_changes_the_row_in_place() {
    let d = doc("#TITLE:T\n: 0 4 0 la\nE\n");
    let before = d.rows[1].clone();
    let after = changed_row(&d, 1);
    let patch = Patch {
        label: "move note".to_owned(),
        ops: vec![RowOp::Replace {
            id: RowId(1),
            before,
            after,
        }],
    };
    let out = applied(&patch, &d);
    assert!(out.rows[1].dirty);
    assert!(matches!(&out.rows[1].kind, RowKind::Note(note) if note.start == 1));
    assert_eq!(
        out.rows.len(),
        d.rows.len(),
        "a replace keeps the row count"
    );
}

#[test]
fn a_replace_with_a_mismatched_before_fails_cleanly() {
    let d = doc(": 0 4 0 la\nE\n");
    let patch = Patch {
        label: "stale".to_owned(),
        ops: vec![RowOp::Replace {
            id: RowId(0),
            before: row(0, note_row(9, 0, "other"), ": 9 4 0 other"),
            after: changed_row(&d, 0),
        }],
    };
    let mut copy = d.clone();
    let error = patch
        .apply(&mut copy)
        .expect_err("the stale patch is refused");
    assert!(matches!(error, EditError::StalePatch(_)));
    assert_eq!(copy, d, "a refused patch leaves the document unchanged");
}

#[test]
fn a_replace_for_an_unknown_row_fails_cleanly() {
    let d = doc(": 0 4 0 la\nE\n");
    let patch = Patch {
        label: "gone".to_owned(),
        ops: vec![RowOp::Replace {
            id: RowId(7),
            before: row(7, note_row(0, 0, "x"), ": 0 4 0 x"),
            after: row(7, note_row(1, 0, "x"), ": 1 4 0 x"),
        }],
    };
    let mut copy = d.clone();
    let error = patch.apply(&mut copy).expect_err("the row does not exist");
    assert_eq!(error, EditError::UnknownRow(RowId(7)));
    assert_eq!(copy, d);
}

// ---- Insert ----

#[test]
fn an_insert_without_a_predecessor_lands_at_the_start() {
    // after: None inserts at the start of the row list; the plan's comment
    // says "start of the body", which is the same position for a file whose
    // rows begin with the body.
    let d = doc(": 0 4 0 la\nE\n");
    let patch = Patch {
        label: "add first note".to_owned(),
        ops: vec![RowOp::Insert {
            after: None,
            row: row(0, note_row(0, 0, "new"), ": 0 4 0 new"),
        }],
    };
    let out = applied(&patch, &d);
    assert_eq!(out.rows.len(), 3);
    assert!(matches!(&out.rows[0].kind, RowKind::Note(note) if note.text == "new"));
    // The later rows are renumbered.
    assert_eq!(out.rows[1].id, RowId(1));
    assert_eq!(out.rows[1].raw.text, ": 0 4 0 la");
}

#[test]
fn an_insert_after_a_header_row_starts_the_body() {
    let d = doc("#TITLE:T\n: 0 4 0 la\nE\n");
    let patch = Patch {
        label: "add note".to_owned(),
        ops: vec![RowOp::Insert {
            after: Some(RowId(0)),
            row: row(1, note_row(4, 1, "new"), ": 4 4 1 new"),
        }],
    };
    let out = applied(&patch, &d);
    assert_eq!(out.rows[1].raw.text, ": 4 4 1 new");
    assert_eq!(out.rows[2].raw.text, ": 0 4 0 la");
    assert_eq!(out.rows[2].id, RowId(2));
}

#[test]
fn an_insert_with_a_mismatched_row_id_fails_cleanly() {
    // The row id names the index the inserted row will receive; a patch built
    // for another document state carries a stale id.
    let d = doc(": 0 4 0 la\nE\n");
    let patch = Patch {
        label: "stale".to_owned(),
        ops: vec![RowOp::Insert {
            after: None,
            row: row(1, note_row(0, 0, "new"), ": 0 4 0 new"),
        }],
    };
    let mut copy = d.clone();
    let error = patch.apply(&mut copy).expect_err("the id is stale");
    assert!(matches!(error, EditError::StalePatch(_)));
    assert_eq!(copy, d);
}

#[test]
fn an_insert_after_an_unknown_row_fails_cleanly() {
    let d = doc(": 0 4 0 la\nE\n");
    let patch = Patch {
        label: "gone".to_owned(),
        ops: vec![RowOp::Insert {
            after: Some(RowId(5)),
            row: row(6, note_row(0, 0, "new"), ": 0 4 0 new"),
        }],
    };
    let mut copy = d.clone();
    let error = patch.apply(&mut copy).expect_err("the row does not exist");
    assert_eq!(error, EditError::UnknownRow(RowId(5)));
    assert_eq!(copy, d);
}

// ---- Remove ----

#[test]
fn a_remove_takes_the_row_out_and_shifts_the_ids() {
    let d = doc("#TITLE:T\n: 0 4 0 la\n: 4 4 1 la\nE\n");
    let patch = Patch {
        label: "delete note".to_owned(),
        ops: vec![RowOp::Remove {
            id: RowId(1),
            row: d.rows[1].clone(),
            after: Some(RowId(0)),
        }],
    };
    let out = applied(&patch, &d);
    assert_eq!(out.rows.len(), 3);
    assert_eq!(out.rows[1].raw.text, ": 4 4 1 la");
    assert_eq!(out.rows[1].id, RowId(1));
}

#[test]
fn a_remove_of_the_first_row_carries_no_predecessor() {
    let d = doc(": 0 4 0 la\nE\n");
    let patch = Patch {
        label: "delete first".to_owned(),
        ops: vec![RowOp::Remove {
            id: RowId(0),
            row: d.rows[0].clone(),
            after: None,
        }],
    };
    let out = applied(&patch, &d);
    assert_eq!(out.rows[0].kind, RowKind::End);
}

#[test]
fn a_remove_for_an_unknown_row_fails_cleanly() {
    let d = doc(": 0 4 0 la\nE\n");
    let patch = Patch {
        label: "gone".to_owned(),
        ops: vec![RowOp::Remove {
            id: RowId(3),
            row: row(3, note_row(0, 0, "x"), ": 0 4 0 x"),
            after: Some(RowId(2)),
        }],
    };
    let mut copy = d.clone();
    let error = patch.apply(&mut copy).expect_err("the row does not exist");
    assert_eq!(error, EditError::UnknownRow(RowId(3)));
    assert_eq!(copy, d);
}

// ---- Inverse ----

#[test]
fn the_inverse_of_a_replace_restores_the_document() {
    let d = doc("#TITLE:T\n: 0 4 0 la\n- 4\n: 4 4 1 la\nE\n");
    let patch = Patch {
        label: "move note".to_owned(),
        ops: vec![RowOp::Replace {
            id: RowId(1),
            before: d.rows[1].clone(),
            after: changed_row(&d, 1),
        }],
    };
    assert_eq!(restored(&patch, &d), d);
}

#[test]
fn the_inverse_of_an_insert_removes_the_row_again() {
    let d = doc("#TITLE:T\n: 0 4 0 la\nE\n");
    let patch = Patch {
        label: "add note".to_owned(),
        ops: vec![RowOp::Insert {
            after: Some(RowId(0)),
            row: row(1, note_row(4, 1, "new"), ": 4 4 1 new"),
        }],
    };
    let inverse = patch.inverse();
    assert!(matches!(inverse.ops[0], RowOp::Remove { .. }));
    assert_eq!(inverse.label, "add note");
    assert_eq!(restored(&patch, &d), d);
}

#[test]
fn the_inverse_of_an_insert_at_the_start_restores_the_document() {
    let d = doc(": 0 4 0 la\nE\n");
    let patch = Patch {
        label: "add first".to_owned(),
        ops: vec![RowOp::Insert {
            after: None,
            row: row(0, note_row(0, 0, "new"), ": 0 4 0 new"),
        }],
    };
    assert_eq!(restored(&patch, &d), d);
}

#[test]
fn the_inverse_of_a_remove_inserts_the_row_again() {
    let d = doc("#TITLE:T\n: 0 4 0 la\n: 4 4 1 la\nE\n");
    let patch = Patch {
        label: "delete note".to_owned(),
        ops: vec![RowOp::Remove {
            id: RowId(1),
            row: d.rows[1].clone(),
            after: Some(RowId(0)),
        }],
    };
    let inverse = patch.inverse();
    assert!(matches!(inverse.ops[0], RowOp::Insert { .. }));
    assert_eq!(restored(&patch, &d), d);
}

#[test]
fn the_inverse_of_a_remove_of_the_first_row_restores_the_document() {
    let d = doc(": 0 4 0 la\nE\n");
    let patch = Patch {
        label: "delete first".to_owned(),
        ops: vec![RowOp::Remove {
            id: RowId(0),
            row: d.rows[0].clone(),
            after: None,
        }],
    };
    assert_eq!(restored(&patch, &d), d);
}

#[test]
fn a_dirty_flag_and_raw_text_survive_the_round_trip() {
    let d = doc("#TITLE:T\n: 0 4 0 la\nE\n");
    let before = d.rows[1].clone();
    let mut after = before.clone();
    after.dirty = true;
    if let RowKind::Note(note) = &mut after.kind {
        note.length = 8;
    }
    let patch = Patch {
        label: "stretch".to_owned(),
        ops: vec![RowOp::Replace {
            id: RowId(1),
            before,
            after,
        }],
    };
    assert_eq!(restored(&patch, &d), d);
}

#[test]
fn two_ops_undo_in_reverse_order() {
    let d = doc("#TITLE:T\n: 0 4 0 la\n: 4 4 1 la\nE\n");
    let insert = Patch {
        label: "insert".to_owned(),
        ops: vec![RowOp::Insert {
            after: Some(RowId(2)),
            row: row(3, note_row(8, 2, "new"), ": 8 4 2 new"),
        }],
    };
    let after_insert = applied(&insert, &d);
    let replace = Patch {
        label: "replace".to_owned(),
        ops: vec![RowOp::Replace {
            id: RowId(1),
            before: after_insert.rows[1].clone(),
            after: changed_row(&after_insert, 1),
        }],
    };
    let mut copy = after_insert.clone();
    replace.apply(&mut copy).expect("the replace applies");
    replace
        .inverse()
        .apply(&mut copy)
        .expect("the inverse applies");
    insert
        .inverse()
        .apply(&mut copy)
        .expect("the inverse applies");
    assert_eq!(copy, d);
}

// ---- A refused patch is all or nothing ----

#[test]
fn a_refused_later_op_rolls_the_earlier_ops_back() {
    let d = doc(": 0 4 0 la\n: 4 4 1 la\nE\n");
    let patch = Patch {
        label: "two".to_owned(),
        ops: vec![
            RowOp::Replace {
                id: RowId(0),
                before: d.rows[0].clone(),
                after: changed_row(&d, 0),
            },
            RowOp::Replace {
                id: RowId(1),
                before: row(1, note_row(9, 0, "other"), ": 9 4 0 other"),
                after: changed_row(&d, 1),
            },
        ],
    };
    let mut copy = d.clone();
    let error = patch
        .apply(&mut copy)
        .expect_err("the stale second op is refused");
    assert!(matches!(error, EditError::StalePatch(_)));
    assert_eq!(copy, d, "the first op is rolled back");
}

#[test]
fn a_refused_op_after_an_insert_and_a_remove_restores_the_rows_and_ids() {
    let d = doc("#TITLE:T\n: 0 4 0 la\n: 4 4 1 la\nE\n");
    let patch = Patch {
        label: "three".to_owned(),
        ops: vec![
            RowOp::Insert {
                after: Some(RowId(2)),
                row: row(3, note_row(8, 2, "new"), ": 8 4 2 new"),
            },
            RowOp::Remove {
                id: RowId(1),
                row: d.rows[1].clone(),
                after: Some(RowId(0)),
            },
            RowOp::Replace {
                id: RowId(7),
                before: row(7, note_row(9, 0, "other"), ": 9 4 0 other"),
                after: row(7, note_row(9, 1, "other"), ": 9 4 1 other"),
            },
        ],
    };
    let mut copy = d.clone();
    let error = patch
        .apply(&mut copy)
        .expect_err("the third op names an unknown row");
    assert_eq!(error, EditError::UnknownRow(RowId(7)));
    assert_eq!(copy, d, "the insert and the remove are rolled back");
}

// ---- Property test: apply/inverse identity ----

/// text_strategy generates line texts without CR and LF.
fn text_strategy() -> impl Strategy<Value = String> {
    proptest::string::string_regex("[^\r\n]*").expect("the text regex compiles")
}

/// document_strategy generates a decoded document from random lines.
fn document_strategy() -> impl Strategy<Value = Document> {
    (
        proptest::collection::vec((text_strategy(), 0..3usize), 0..12),
        any::<bool>(),
    )
        .prop_map(|(lines, bom)| {
            let mut bytes = Vec::new();
            if bom {
                bytes.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
            }
            for (text, terminator) in &lines {
                bytes.extend_from_slice(text.as_bytes());
                bytes.extend_from_slice(match terminator {
                    0 => b"\n",
                    1 => b"\r\n",
                    _ => b"\r",
                });
            }
            let file = decode(&bytes).expect("the generated bytes decode");
            classify(file)
        })
}

/// patch_choice picks the strategy inputs for a random valid patch.
type PatchChoice = (u8, usize, i64, bool);

/// patch_choice_strategy generates the choices of a random valid patch.
fn patch_choice_strategy() -> impl Strategy<Value = PatchChoice> {
    (0..3u8, 0..16usize, 0..60i64, any::<bool>())
}

/// build_patch builds a valid patch for the document from the choices.
fn build_patch(doc: &Document, choice: PatchChoice) -> Patch {
    let (kind, index, start, dirty) = choice;
    let len = doc.rows.len();
    let note = |id: u32| Row {
        id: RowId(id),
        raw: raw(&format!(": {start} 4 1 la")),
        kind: note_row(start, 1, "la"),
        dirty,
    };
    match kind {
        // Replace an existing row.
        0 if len > 0 => {
            let i = index % len;
            let mut after = doc.rows[i].clone();
            if let RowKind::Note(note_data) = &mut after.kind {
                note_data.start = start;
            }
            after.dirty = dirty;
            Patch {
                label: "replace".to_owned(),
                ops: vec![RowOp::Replace {
                    id: RowId(i as u32),
                    before: doc.rows[i].clone(),
                    after,
                }],
            }
        }
        // Remove an existing row.
        2 if len > 0 => {
            let i = index % len;
            Patch {
                label: "remove".to_owned(),
                ops: vec![RowOp::Remove {
                    id: RowId(i as u32),
                    row: doc.rows[i].clone(),
                    after: if i == 0 {
                        None
                    } else {
                        Some(RowId(i as u32 - 1))
                    },
                }],
            }
        }
        // Insert (the fallback for an empty document).
        _ => {
            let (after, id) = if len == 0 || index % 3 == 0 {
                (None, 0u32)
            } else {
                (Some(RowId((index % len) as u32)), (index % len) as u32 + 1)
            };
            Patch {
                label: "insert".to_owned(),
                ops: vec![RowOp::Insert {
                    after,
                    row: note(id),
                }],
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn generated_patches_invert_exactly(
        doc in document_strategy(),
        choice in patch_choice_strategy(),
    ) {
        let patch = build_patch(&doc, choice);
        let mut copy = doc.clone();
        patch
            .apply(&mut copy)
            .unwrap_or_else(|error| panic!("the valid patch does not apply: {error}"));
        patch
            .inverse()
            .apply(&mut copy)
            .unwrap_or_else(|error| panic!("the inverse does not apply: {error}"));
        prop_assert_eq!(copy, doc);
    }
}

// ---- File (task P8-01) ----

/// file_state reads the file-level state of a document.
fn file_state(doc: &Document) -> FileState {
    FileState {
        meta: doc.file,
        trailing: doc.trailing.clone(),
    }
}

/// utf8_lf is the upgraded file state: UTF-8 without BOM, no lines after E.
fn utf8_lf() -> FileState {
    FileState {
        meta: DecodedFileMeta {
            bom: false,
            encoding: TextEncoding::Utf8,
            encoding_source: EncodingSource::Valid,
        },
        trailing: Vec::new(),
    }
}

#[test]
fn a_file_operation_sets_the_encoding_facts_and_the_lines_after_e() {
    let original = doc("\u{feff}#TITLE:a\nE\n\nnotes\n");
    assert!(original.file.bom);
    assert_eq!(original.trailing.len(), 2);
    let patch = Patch {
        label: String::from("Upgrade"),
        ops: vec![RowOp::File {
            before: file_state(&original),
            after: utf8_lf(),
        }],
    };
    let changed = applied(&patch, &original);
    assert_eq!(file_state(&changed), utf8_lf());
    assert_eq!(changed.rows, original.rows);
    assert_eq!(restored(&patch, &original), original);
}

#[test]
fn a_file_operation_for_another_state_fails_cleanly() {
    let original = doc("#TITLE:a\nE\n");
    let patch = Patch {
        label: String::from("Upgrade"),
        ops: vec![RowOp::File {
            before: FileState {
                meta: DecodedFileMeta {
                    bom: true,
                    ..original.file
                },
                trailing: Vec::new(),
            },
            after: utf8_lf(),
        }],
    };
    let mut copy = original.clone();
    assert!(matches!(
        patch.apply(&mut copy),
        Err(EditError::StalePatch(_))
    ));
    assert_eq!(copy, original);
}

// ---- follow_row ----

/// insert_after builds an insert of a note after the row (None: at the
/// start).
fn insert_after(after: Option<u32>) -> RowOp {
    let at = after.map_or(0, |row| row + 1);
    RowOp::Insert {
        after: after.map(RowId),
        row: row(at, note_row(0, 0, "x"), ": 0 4 0 x"),
    }
}

/// remove builds a removal of the row.
fn remove(id: u32) -> RowOp {
    RowOp::Remove {
        id: RowId(id),
        row: row(id, note_row(0, 0, "x"), ": 0 4 0 x"),
        after: id.checked_sub(1).map(RowId),
    }
}

#[test]
fn an_insert_moves_the_rows_from_its_place_on() {
    let ops = [insert_after(Some(1))];
    assert_eq!(follow_row(RowId(1), &ops), Some(RowId(1)));
    assert_eq!(follow_row(RowId(2), &ops), Some(RowId(3)));
    assert_eq!(follow_row(RowId(0), &[insert_after(None)]), Some(RowId(1)));
}

#[test]
fn a_removal_drops_its_row_and_moves_the_later_rows_back() {
    let ops = [remove(3)];
    assert_eq!(follow_row(RowId(2), &ops), Some(RowId(2)));
    assert_eq!(follow_row(RowId(3), &ops), None);
    assert_eq!(follow_row(RowId(4), &ops), Some(RowId(3)));
}

#[test]
fn the_operations_apply_in_order_and_a_replace_keeps_the_row() {
    // An insert at 2, then the removal of the inserted row: the rows are
    // where they were.
    let ops = [insert_after(Some(1)), remove(2)];
    assert_eq!(follow_row(RowId(2), &ops), Some(RowId(2)));
    let replace = RowOp::Replace {
        id: RowId(2),
        before: row(2, note_row(0, 0, "a"), ": 0 4 0 a"),
        after: row(2, note_row(0, 1, "a"), ": 0 4 1 a"),
    };
    assert_eq!(follow_row(RowId(2), &[replace]), Some(RowId(2)));
}
