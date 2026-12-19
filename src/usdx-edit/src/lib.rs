//! The usdx-edit library.
//!
//! About me: this crate holds the edit operations on top of the usdx-format document
//! model: undoable patches and the history stack, note and header operations, line
//! text planning, the collision pass and retiming algorithms (anchor stretch, block
//! transform, tap mapping, the #GAP shift), racing detection, the anchors.txt export, the format
//! upgrade planner, the syllable splitting of new-song lyrics and the new-song builder. It exists so that every user action is one invertible patch and
//! the file format invariants are enforced in one place, without Qt or GStreamer.
//!
//! Tasks P2-01 to P2-05 built the patches, history, operations and change
//! log, task P6-01 the line text module; phase 7 of Plan/IMPLEMENTATION_PLAN.md
//! adds the retiming, health, export and upgrade modules, phase 10 the
//! syllable splitting and the new-song builder.

pub mod anchors_export;
pub mod block;
pub mod changes;
pub mod collisions;
pub mod gap_shift;
pub mod header_ops;
pub mod health;
pub mod history;
pub mod new_song;
pub mod ops;
pub mod patch;
pub mod retime;
pub mod syllabify;
pub mod tap;
pub mod text;
pub mod upgrade;

pub use history::History;
pub use patch::{EditError, Patch, RowOp};
