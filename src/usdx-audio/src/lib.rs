//! The usdx-audio library.
//!
//! About me: this crate holds the audio side of the editor: the playbin3-based player
//! with play range and rate control over GStreamer, the waveform peak extraction and
//! vocal activity analysis, the pitch and tempo detection, the tempo clicks and the WAV
//! writer of the generated sounds, the analysis cache, the audio length probe and the
//! new-song audio probe (format, length and tags). It exists so that the editor can
//! play the song at any position and speed and show the waveform the notes are
//! aligned to, independent of Qt.
//!
//! Tasks P4-01 to P4-03, P7-10, P10-02, P10-05 and P10-06 of Plan/IMPLEMENTATION_PLAN.md and round R-13
//! fill it.

pub mod testmedia;

pub mod analysis;
pub mod cache;
pub mod duration;
pub mod pitch;
pub mod player;
pub mod probe;
pub mod tempo;
pub mod wav;

pub use analysis::{Activity, DEFAULT_ACTIVE_OVER_FLOOR_DB, Peaks, activity_from_peaks, analyze};
pub use duration::duration_ms;
pub use pitch::{Pitch, analyze_pitch};
pub use player::{AudioError, PlayState, Player, PlayerEvent, Track};
