//! The format upgrade controller (task P8-01, UI_SPEC 4.9 and 5.6).
//!
//! About me: this module turns usdx-edit's upgrade plan into what the Song
//! properties page and the upgrade dialog show: whether the upgrade is
//! possible and why not (the Upgrade button's tooltip), the summary of the
//! page's UPGRADE section, the dialog's file description, the planned
//! changes and the collapsed line diff, as a view and as JSON. The upgrade
//! itself is one undo step on the editor controller. It exists so the page
//! and the dialog stay thin views over testable Rust.

use usdx_edit::EditError;
use usdx_edit::upgrade::{DiffLine, describe_file, encoding_name, plan_upgrade, terminator_name};
use usdx_format::headers::Version;
use usdx_format::serialize::dominant_terminator;

use crate::controller::editor::{EditorController, LoadedSong};
use crate::controller::line_text::json_string;

/// The Upgrade button's tooltip when the plan is empty.
pub const NOTHING_TO_UPGRADE: &str = "Nothing to upgrade";

/// The Upgrade button's tooltip for a song the upgrade does not handle or
/// a read-only song.
pub const UPGRADE_UNAVAILABLE: &str = "The upgrade applies to format 1 songs that can be edited";

/// What the page and the dialog show of the upgrade.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpgradeView {
    /// The upgrade has changes and the song can be edited.
    pub possible: bool,
    /// Why the upgrade is not possible, empty when it is.
    pub blocked: String,
    /// The UPGRADE section's text when there is no change to list.
    pub summary: String,
    /// The dialog's file description.
    pub description: String,
    pub changes: Vec<String>,
    pub diff: Vec<DiffLine>,
}

/// upgrade_view plans the upgrade of the loaded song.
pub fn upgrade_view(loaded: &LoadedSong) -> UpgradeView {
    let doc = &loaded.document;
    let song = &loaded.song;
    let plan = plan_upgrade(doc, song);
    let format_one = match &song.version {
        Version::Unversioned => true,
        Version::V(major, _, _) => *major == 1,
        Version::Invalid(_) => false,
    };
    let summary = match (&song.version, plan.is_empty()) {
        (Version::V(major, minor, patch), true) if format_one => format!(
            "Nothing to upgrade: format {major}.{minor}.{patch}, {} without BOM, {} line endings, ends with E.",
            encoding_name(doc.file.encoding),
            terminator_name(dominant_terminator(doc))
        ),
        _ if !format_one => String::from("The upgrade applies to format 1 songs only."),
        _ => String::new(),
    };
    let blocked = if !format_one || loaded.read_only {
        UPGRADE_UNAVAILABLE.to_owned()
    } else if plan.is_empty() {
        NOTHING_TO_UPGRADE.to_owned()
    } else {
        String::new()
    };
    UpgradeView {
        possible: blocked.is_empty(),
        blocked,
        summary,
        description: describe_file(doc, song),
        changes: plan.changes,
        diff: plan.diff,
    }
}

/// diff_text writes the text of a diff line as the dialog shows it, the
/// collapsed run as "… 412 unchanged lines …".
fn diff_text(line: &DiffLine) -> (&'static str, String) {
    match line {
        DiffLine::Same(text) => ("same", text.clone()),
        DiffLine::Added(text) => ("added", text.clone()),
        DiffLine::Removed(text) => ("removed", text.clone()),
        DiffLine::Skipped(1) => (
            "skipped",
            String::from("\u{2026} 1 unchanged line \u{2026}"),
        ),
        DiffLine::Skipped(count) => (
            "skipped",
            format!("\u{2026} {count} unchanged lines \u{2026}"),
        ),
    }
}

/// upgrade_json writes the view as the JSON object the page and the dialog
/// read: possible, blocked, summary, description, changes and diff (kind
/// same, added, removed or skipped, and the text).
pub fn upgrade_json(view: &UpgradeView) -> String {
    let changes: Vec<String> = view
        .changes
        .iter()
        .map(|change| json_string(change))
        .collect();
    let diff: Vec<String> = view
        .diff
        .iter()
        .map(|line| {
            let (kind, text) = diff_text(line);
            format!("{{\"kind\":\"{kind}\",\"text\":{}}}", json_string(&text))
        })
        .collect();
    format!(
        concat!(
            "{{\"possible\":{},\"blocked\":{},\"summary\":{},\"description\":{},",
            "\"changes\":[{}],\"diff\":[{}]}}"
        ),
        view.possible,
        json_string(&view.blocked),
        json_string(&view.summary),
        json_string(&view.description),
        changes.join(","),
        diff.join(","),
    )
}

impl EditorController {
    /// upgrade_song upgrades the loaded song to format 1.1.0 as one undo
    /// step. Returns whether the song changed: an empty plan, a song of
    /// another major version and a read-only song change nothing.
    pub fn upgrade_song(&mut self) -> Result<bool, EditError> {
        let Some(loaded) = self.loaded() else {
            return Ok(false);
        };
        if !upgrade_view(loaded).possible {
            return Ok(false);
        }
        let patch = plan_upgrade(&loaded.document, &loaded.song).patch;
        self.commit(patch)?;
        Ok(true)
    }
}
