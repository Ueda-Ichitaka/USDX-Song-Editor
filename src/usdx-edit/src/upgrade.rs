//! The format upgrade to version 1.1.0 (task P8-01, plan section 6.12).
//!
//! About me: this module plans the upgrade of a song file to format 1.1.0
//! as one undoable patch: #VERSION (D-11), #AUDIO from #MP3, #ENCODING and
//! #RELATIVE removed (relative beats converted to absolute ones, gate G-01),
//! UTF-8 without BOM, LF line endings, an E row with a line break at the end
//! and no empty lines after it (lines with text after E stay, user decision
//! 2026-12-16). Besides the patch the plan carries the upgraded bytes, the
//! human-readable change list and the collapsed line diff the upgrade dialog
//! shows (UI_SPEC 5.6). It exists so the dialog, the properties page and
//! the history all share one description of the upgrade.

use similar::{Algorithm, DiffOp, capture_diff_slices};
use usdx_format::bytes::{DecodedFileMeta, EncodingSource, RawLine, Terminator, TextEncoding};
use usdx_format::headers::Version;
use usdx_format::rows::{Document, RowId, RowKind};
use usdx_format::serialize::{canonical_text, dominant_terminator, serialize};
use usdx_format::song::Song;

use crate::ops::new_row;
use crate::patch::{FileState, Patch, RowOp};

/// The format version the upgrade writes.
pub const TARGET_VERSION: &str = "1.1.0";

/// The undo label of the upgrade.
pub const UPGRADE_LABEL: &str = "Upgrade to format 1.1.0";

/// The unchanged lines the diff keeps around each change.
const CONTEXT_LINES: usize = 2;

/// One line of the upgrade diff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffLine {
    /// A line both versions carry.
    Same(String),
    /// A line the upgrade adds.
    Added(String),
    /// A line the upgrade removes.
    Removed(String),
    /// A run of this many unchanged lines, collapsed.
    Skipped(usize),
}

/// The planned upgrade: the patch, the upgraded file bytes, the changes in
/// the dialog's words and the collapsed line diff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpgradePlan {
    pub patch: Patch,
    pub bytes: Vec<u8>,
    pub changes: Vec<String>,
    pub diff: Vec<DiffLine>,
}

impl UpgradePlan {
    /// is_empty tells whether the song has nothing to upgrade.
    pub fn is_empty(&self) -> bool {
        self.patch.ops.is_empty()
    }
}

/// plan_upgrade plans the upgrade of the document to format 1.1.0. A song
/// of another major version or with an unreadable #VERSION is not
/// upgraded: its plan is empty.
pub fn plan_upgrade(doc: &Document, song: &Song) -> UpgradePlan {
    let mut builder = Builder {
        work: doc.clone(),
        ops: Vec::new(),
    };
    let mut changes = Vec::new();
    if upgradable(&song.version) {
        let added_end = plan_rows(doc, song, &mut builder, &mut changes);
        plan_file(doc, added_end, &mut builder, &mut changes);
    }
    // The upgraded document is UTF-8, which encodes every text; the
    // unchanged document of an empty plan writes back what was read.
    let bytes = serialize(&builder.work).unwrap_or_default();
    let diff = if builder.ops.is_empty() {
        Vec::new()
    } else {
        line_diff(doc, &builder.work)
    };
    UpgradePlan {
        patch: Patch {
            label: UPGRADE_LABEL.to_owned(),
            ops: builder.ops,
        },
        bytes,
        changes,
        diff,
    }
}

/// describe_file writes the dialog's file description, such as "An
/// unversioned song, Windows-1252, CRLF line endings."
pub fn describe_file(doc: &Document, song: &Song) -> String {
    let version = match &song.version {
        Version::Unversioned => String::from("An unversioned song"),
        Version::V(major, minor, patch) => format!("A format {major}.{minor}.{patch} song"),
        Version::Invalid(value) => format!("A song with the version \"{value}\""),
    };
    let bom = if doc.file.bom { " with BOM" } else { "" };
    format!(
        "{version}, {}{bom}, {} line endings.",
        encoding_name(doc.file.encoding),
        terminator_name(dominant_terminator(doc))
    )
}

/// encoding_name names a text encoding as the dialogs and the properties
/// page show it.
pub fn encoding_name(encoding: TextEncoding) -> &'static str {
    match encoding {
        TextEncoding::Utf8 => "UTF-8",
        TextEncoding::Windows1252 => "Windows-1252",
        TextEncoding::Windows1250 => "Windows-1250",
    }
}

/// terminator_name names a line ending; a missing one reads as LF.
pub fn terminator_name(terminator: Terminator) -> &'static str {
    match terminator {
        Terminator::CrLf => "CRLF",
        Terminator::Cr => "CR",
        Terminator::Lf | Terminator::None => "LF",
    }
}

/// upgradable tells whether the upgrade handles the version: unversioned
/// songs and every format 1 song.
fn upgradable(version: &Version) -> bool {
    match version {
        Version::Unversioned => true,
        Version::V(major, _, _) => *major == 1,
        Version::Invalid(_) => false,
    }
}

/// The patch under construction: every op is applied to the working copy
/// right away, so the next op is built against the state it will meet.
struct Builder {
    work: Document,
    ops: Vec<RowOp>,
}

impl Builder {
    /// push applies the op to the working copy and records it.
    fn push(&mut self, op: RowOp) {
        Patch {
            label: String::new(),
            ops: vec![op.clone()],
        }
        .apply(&mut self.work)
        .expect("an upgrade op fits the state it was built for");
        self.ops.push(op);
    }

    /// header_index finds the first header row with the key.
    fn header_index(&self, key: &str) -> Option<usize> {
        self.work
            .rows
            .iter()
            .position(|row| matches!(&row.kind, RowKind::Header { key: k, .. } if k == key))
    }
}

/// header_value returns the value of the first header row with the key,
/// empty values included.
fn header_value<'a>(doc: &'a Document, key: &str) -> Option<&'a str> {
    doc.rows.iter().find_map(|row| match &row.kind {
        RowKind::Header { key: k, value } if k == key => Some(value.as_str()),
        _ => None,
    })
}

/// plan_rows plans the row changes: the rewritten rows first (their ids
/// are still the original ones), then the removed rows from the back, then
/// the inserted rows. It tells whether it added the missing E row, whose
/// change plan_file lists after the line endings.
fn plan_rows(
    doc: &Document,
    song: &Song,
    builder: &mut Builder,
    changes: &mut Vec<String>,
) -> bool {
    let set_version = match &song.version {
        Version::Unversioned => true,
        Version::V(_, minor, patch) => (*minor, *patch) < (1, 0),
        Version::Invalid(_) => false,
    };
    if set_version {
        changes.push(
            match header_value(doc, "VERSION").filter(|v| !v.trim().is_empty()) {
                Some(old) => format!("Change #VERSION from {} to {TARGET_VERSION}", old.trim()),
                None => format!("Set #VERSION to {TARGET_VERSION}"),
            },
        );
    }
    let mp3 = song.headers.get("MP3").map(str::to_owned);
    let add_audio = song.headers.get("AUDIO").is_none() && mp3.is_some();
    if add_audio {
        changes.push(String::from(
            "Add #AUDIO with the value of #MP3 (#MP3 stays, format 1 still requires it)",
        ));
    }
    let relative = header_value(doc, "RELATIVE").map(str::to_owned);
    if let Some(value) = &relative {
        changes.push(if song.relative {
            String::from("Convert the relative beats to absolute beats and remove #RELATIVE:yes")
        } else {
            format!("Remove #RELATIVE:{value}")
        });
    }
    for row in &doc.rows {
        if let RowKind::Header { key, value } = &row.kind
            && key == "ENCODING"
        {
            changes.push(format!("Remove #ENCODING:{value}"));
        }
    }

    // Rewritten rows: version value, absolute beats, an empty #AUDIO
    // filled, and LF on every row.
    for (index, before) in doc.rows.iter().enumerate() {
        let mut after = before.clone();
        let mut edited = false;
        match &mut after.kind {
            RowKind::Header { key, value } if set_version && key == "VERSION" => {
                *value = TARGET_VERSION.to_owned();
                edited = true;
            }
            RowKind::Header { key, value } if add_audio && key == "AUDIO" => {
                *value = mp3.clone().unwrap_or_default();
                edited = true;
            }
            RowKind::Note(note) if song.relative => {
                let absolute = song
                    .note(doc, before.id)
                    .map(|abs| abs.start as i64)
                    .unwrap_or(note.start);
                if absolute != note.start {
                    note.start = absolute;
                    edited = true;
                }
            }
            RowKind::PhraseEnd { beat, rel_offset } if song.relative => {
                let absolute = song.phrase_end_beat(doc, before.id).map(|b| b as i64);
                if absolute != *beat || rel_offset.is_some() {
                    *beat = absolute;
                    *rel_offset = None;
                    edited = true;
                }
            }
            _ => {}
        }
        if edited {
            after.dirty = true;
            after.raw.text = canonical_text(&after);
        }
        after.raw.terminator = Terminator::Lf;
        if after != *before {
            builder.push(RowOp::Replace {
                id: RowId(index as u32),
                before: before.clone(),
                after,
            });
        }
    }

    // Removed rows, from the back so the earlier indexes stay valid.
    for index in (0..builder.work.rows.len()).rev() {
        let remove = matches!(
            &builder.work.rows[index].kind,
            RowKind::Header { key, .. } if key == "ENCODING" || key == "RELATIVE"
        );
        if remove {
            builder.push(RowOp::Remove {
                id: RowId(index as u32),
                row: builder.work.rows[index].clone(),
                after: index.checked_sub(1).map(|i| RowId(i as u32)),
            });
        }
    }

    // Inserted rows: #AUDIO after #MP3, #VERSION at the start, E at the end.
    if add_audio
        && builder.header_index("AUDIO").is_none()
        && let Some(at) = builder.header_index("MP3")
    {
        let row = new_row(
            at + 1,
            RowKind::Header {
                key: String::from("AUDIO"),
                value: mp3.clone().unwrap_or_default(),
            },
        );
        builder.push(RowOp::Insert {
            after: Some(RowId(at as u32)),
            row: with_text(row),
        });
    }
    if set_version && builder.header_index("VERSION").is_none() {
        let row = new_row(
            0,
            RowKind::Header {
                key: String::from("VERSION"),
                value: TARGET_VERSION.to_owned(),
            },
        );
        builder.push(RowOp::Insert {
            after: None,
            row: with_text(row),
        });
    }
    let has_end = builder
        .work
        .rows
        .iter()
        .any(|row| matches!(row.kind, RowKind::End));
    if !has_end {
        let len = builder.work.rows.len();
        builder.push(RowOp::Insert {
            after: len.checked_sub(1).map(|i| RowId(i as u32)),
            row: with_text(new_row(len, RowKind::End)),
        });
    }
    !has_end
}

/// with_text gives a new row its canonical text and an LF ending, so the
/// serializer writes it the way the diff shows it.
fn with_text(mut row: usdx_format::rows::Row) -> usdx_format::rows::Row {
    row.raw.text = canonical_text(&row);
    row.raw.terminator = Terminator::Lf;
    row
}

/// plan_file plans the file-level changes: the encoding, the BOM, the line
/// endings (their rows were rewritten by plan_rows), the E row's line break
/// and the lines after E.
fn plan_file(doc: &Document, added_end: bool, builder: &mut Builder, changes: &mut Vec<String>) {
    if doc.file.encoding != TextEncoding::Utf8 {
        changes.push(format!(
            "Convert the text from {} to UTF-8",
            encoding_name(doc.file.encoding)
        ));
    }
    if doc.file.bom {
        changes.push(String::from("Remove the byte order mark"));
    }
    let endings: Vec<Terminator> = doc
        .rows
        .iter()
        .map(|row| row.raw.terminator)
        .chain(doc.trailing.iter().map(|line| line.terminator))
        .filter(|terminator| matches!(terminator, Terminator::CrLf | Terminator::Cr))
        .collect();
    if !endings.is_empty() {
        changes.push(match dominant_terminator(doc) {
            Terminator::Lf | Terminator::None => {
                String::from("Change the mixed line endings to LF")
            }
            dominant => format!(
                "Change line endings from {} to LF",
                terminator_name(dominant)
            ),
        });
    }
    if added_end {
        changes.push(String::from("Add the missing E at the end"));
    }
    let end_without_break = doc.rows.last().is_some_and(|row| {
        matches!(row.kind, RowKind::End) && row.raw.terminator == Terminator::None
    });
    if end_without_break {
        changes.push(String::from("Add the line break after E"));
    }
    let trailing: Vec<RawLine> = doc
        .trailing
        .iter()
        .filter(|line| !line.text.trim().is_empty())
        .map(|line| RawLine {
            text: line.text.clone(),
            terminator: Terminator::Lf,
        })
        .collect();
    match doc.trailing.len() - trailing.len() {
        0 => {}
        1 => changes.push(String::from("Remove the empty line after E")),
        count => changes.push(format!("Remove the {count} empty lines after E")),
    }
    let after = FileState {
        meta: DecodedFileMeta {
            bom: false,
            encoding: TextEncoding::Utf8,
            encoding_source: EncodingSource::Valid,
        },
        trailing,
    };
    let before = FileState {
        meta: doc.file,
        trailing: doc.trailing.clone(),
    };
    if after != before {
        builder.push(RowOp::File { before, after });
    }
}

/// file_lines lists the text lines a document writes: its rows as the
/// serializer writes them, then the lines after E.
fn file_lines(doc: &Document) -> Vec<String> {
    doc.rows
        .iter()
        .map(|row| {
            if row.dirty {
                canonical_text(row)
            } else {
                row.raw.text.clone()
            }
        })
        .chain(doc.trailing.iter().map(|line| line.text.clone()))
        .collect()
}

/// line_diff compares the text lines of the two documents and collapses
/// unchanged runs to the context lines around each change.
fn line_diff(old: &Document, new: &Document) -> Vec<DiffLine> {
    let old_lines = file_lines(old);
    let new_lines = file_lines(new);
    let ops = capture_diff_slices(Algorithm::Myers, &old_lines, &new_lines);
    let count = ops.len();
    let mut diff = Vec::new();
    for (position, op) in ops.iter().enumerate() {
        match *op {
            DiffOp::Equal { old_index, len, .. } => {
                let same = |range: std::ops::Range<usize>| {
                    range.map(|index| DiffLine::Same(old_lines[index].clone()))
                };
                let first = position == 0;
                let last = position + 1 == count;
                let keep_head = if first { 0 } else { CONTEXT_LINES.min(len) };
                let keep_tail = if last {
                    0
                } else {
                    CONTEXT_LINES.min(len - keep_head)
                };
                let skipped = len - keep_head - keep_tail;
                if skipped <= 1 && !first && !last {
                    diff.extend(same(old_index..old_index + len));
                    continue;
                }
                diff.extend(same(old_index..old_index + keep_head));
                if skipped > 0 {
                    diff.push(DiffLine::Skipped(skipped));
                }
                diff.extend(same(old_index + len - keep_tail..old_index + len));
            }
            DiffOp::Delete {
                old_index, old_len, ..
            } => diff.extend(
                (old_index..old_index + old_len).map(|i| DiffLine::Removed(old_lines[i].clone())),
            ),
            DiffOp::Insert {
                new_index, new_len, ..
            } => diff.extend(
                (new_index..new_index + new_len).map(|i| DiffLine::Added(new_lines[i].clone())),
            ),
            DiffOp::Replace {
                old_index,
                old_len,
                new_index,
                new_len,
            } => {
                diff.extend(
                    (old_index..old_index + old_len)
                        .map(|i| DiffLine::Removed(old_lines[i].clone())),
                );
                diff.extend(
                    (new_index..new_index + new_len).map(|i| DiffLine::Added(new_lines[i].clone())),
                );
            }
        }
    }
    diff
}
