//! About me: the audio probe of the new-song audio step (plan section 8.9,
//! UI_SPEC 4.13 step 1, task P10-06). `probe` reads an audio file's format,
//! length, sample rate, channels and its artist, title and language-code
//! tags through GStreamer's Discoverer, without playing it; the page shows
//! the format line under the row, refuses a file without audio and fills
//! the song information from the tags. `format_name` gives the short format
//! name (user decision 2026-12-19, "Short names").

use std::path::Path;

use gstreamer as gst;
use gstreamer_pbutils as pbutils;
use pbutils::prelude::*;

use crate::player::AudioError;

/// How long the Discoverer may take for one file.
const PROBE_TIMEOUT: gst::ClockTime = gst::ClockTime::from_seconds(5);

/// What the probe found in an audio file.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioProbe {
    /// The short format name of the first audio stream.
    pub format: String,
    pub duration_ms: f64,
    pub rate: u32,
    pub channels: u32,
    pub artist: Option<String>,
    pub title: Option<String>,
    pub language_code: Option<String>,
}

/// probe reads the file at `path`. A missing file is `AudioError::File`; a
/// file GStreamer cannot read, without a length or without an audio stream
/// is `AudioError::Gst`.
pub fn probe(path: &Path) -> Result<AudioProbe, AudioError> {
    let absolute = path
        .canonicalize()
        .map_err(|_| AudioError::File(path.display().to_string()))?;
    gst::init().map_err(|error| AudioError::Gst(error.to_string()))?;
    let uri = gst::glib::filename_to_uri(&absolute, None)
        .map_err(|error| AudioError::Gst(error.to_string()))?;
    let discoverer = pbutils::Discoverer::new(PROBE_TIMEOUT)
        .map_err(|error| AudioError::Gst(error.to_string()))?;
    let info = discoverer
        .discover_uri(uri.as_str())
        .map_err(|error| AudioError::Gst(error.to_string()))?;
    let duration = info
        .duration()
        .ok_or_else(|| AudioError::Gst(format!("{} reports no length", path.display())))?;
    let streams = info.audio_streams();
    let stream = streams
        .first()
        .ok_or_else(|| AudioError::Gst(format!("{} holds no audio", path.display())))?;
    let format = stream
        .caps()
        .map(|caps| format_name(&caps))
        .unwrap_or_default();
    let tags = info.tags();
    let tag = |read: fn(&gst::TagListRef) -> Option<String>| {
        tags.as_ref()
            .and_then(|tags| read(tags))
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
    };
    Ok(AudioProbe {
        format,
        duration_ms: duration.nseconds() as f64 / 1_000_000.0,
        rate: stream.sample_rate(),
        channels: stream.channels(),
        artist: tag(|tags| tags.get::<gst::tags::Artist>().map(|v| v.get().to_owned())),
        title: tag(|tags| tags.get::<gst::tags::Title>().map(|v| v.get().to_owned())),
        language_code: tag(|tags| {
            tags.get::<gst::tags::LanguageCode>()
                .map(|v| v.get().to_owned())
        }),
    })
}

/// format_name gives the short name of an audio stream's caps: Opus,
/// Vorbis, MP3 (MPEG-1 layer 3), AAC (MPEG-2 and MPEG-4 audio), FLAC, WAV
/// for uncompressed PCM, else GStreamer's codec description (the caps'
/// media type when it has none).
pub fn format_name(caps: &gst::CapsRef) -> String {
    let Some(structure) = caps.structure(0) else {
        return String::new();
    };
    let int = |field: &str| structure.get::<i32>(field).ok();
    let short = match structure.name().as_str() {
        "audio/x-opus" => Some("Opus"),
        "audio/x-vorbis" => Some("Vorbis"),
        "audio/x-flac" => Some("FLAC"),
        "audio/x-raw" => Some("WAV"),
        "audio/mpeg" => match (int("mpegversion"), int("layer")) {
            (Some(1), Some(3)) => Some("MP3"),
            (Some(2 | 4), _) => Some("AAC"),
            _ => None,
        },
        _ => None,
    };
    match short {
        Some(name) => name.to_owned(),
        None => {
            let description = pbutils::pb_utils_get_codec_description(caps).to_string();
            if description.is_empty() {
                structure.name().to_string()
            } else {
                description
            }
        }
    }
}
