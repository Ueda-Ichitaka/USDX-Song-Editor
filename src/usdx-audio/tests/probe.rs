//! About me: tests for the audio probe of the new-song audio step (task
//! P10-06, plan section 8.9, UI_SPEC 4.13 step 1). The probe reads an audio
//! file's format, length, rate, channels and the artist, title and
//! language-code tags through GStreamer's Discoverer without playing it.
//! The format is a short name (user decision 2026-12-19, "Short names"):
//! Opus, Vorbis, MP3, AAC, FLAC, WAV for uncompressed PCM, else GStreamer's
//! codec description. The test media are generated per test.

use gstreamer as gst;
use usdx_audio::AudioError;
use usdx_audio::probe::{format_name, probe};
use usdx_audio::testmedia::{tagged_tone_opus, tagged_tone_opus_repeated, tone_mp3};

/// caps parses a caps string.
fn caps(text: &str) -> gst::Caps {
    gst::init().expect("gstreamer initializes");
    text.parse().expect("the caps parse")
}

#[test]
fn the_short_names_cover_the_common_codecs() {
    assert_eq!(format_name(&caps("audio/x-opus")), "Opus");
    assert_eq!(format_name(&caps("audio/x-vorbis")), "Vorbis");
    assert_eq!(
        format_name(&caps("audio/mpeg, mpegversion=(int)1, layer=(int)3")),
        "MP3"
    );
    assert_eq!(format_name(&caps("audio/mpeg, mpegversion=(int)4")), "AAC");
    assert_eq!(format_name(&caps("audio/mpeg, mpegversion=(int)2")), "AAC");
    assert_eq!(format_name(&caps("audio/x-flac")), "FLAC");
    assert_eq!(
        format_name(&caps("audio/x-raw, format=(string)F64LE")),
        "WAV"
    );
    assert_eq!(
        format_name(&caps("audio/x-raw, format=(string)S16LE")),
        "WAV"
    );
}

#[test]
fn other_codecs_keep_the_gstreamer_description() {
    let name = format_name(&caps("audio/x-wma, wmaversion=(int)2"));
    assert!(!name.is_empty());
    assert!(
        !["Opus", "Vorbis", "MP3", "AAC", "FLAC", "WAV"].contains(&name.as_str()),
        "{name}"
    );
}

#[test]
fn a_tagged_opus_file_gives_its_format_length_and_tags() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let path = dir.path().join("song.opus");
    tagged_tone_opus(&path, "Lumen Harbor", "Paper Lanterns", "en").expect("the media is made");
    let probe = probe(&path).expect("the probe reads the file");
    assert_eq!(probe.format, "Opus");
    assert!(
        (probe.duration_ms - 5000.0).abs() < 100.0,
        "{}",
        probe.duration_ms
    );
    assert_eq!(probe.rate, 48000);
    assert_eq!(probe.channels, 1);
    assert_eq!(probe.artist.as_deref(), Some("Lumen Harbor"));
    assert_eq!(probe.title.as_deref(), Some("Paper Lanterns"));
    assert_eq!(probe.language_code.as_deref(), Some("en"));
}

#[test]
fn a_repeated_tagged_tone_is_longer_and_keeps_its_tags() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let path = dir.path().join("song.opus");
    tagged_tone_opus_repeated(&path, "Lumen Harbor", "Paper Lanterns", "en", 3)
        .expect("the media is made");
    let probe = probe(&path).expect("the probe reads the file");
    assert!(
        (probe.duration_ms - 15000.0).abs() < 100.0,
        "{}",
        probe.duration_ms
    );
    assert_eq!(probe.artist.as_deref(), Some("Lumen Harbor"));
    assert_eq!(probe.language_code.as_deref(), Some("en"));
}

#[test]
fn an_untagged_mp3_has_no_tags() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let path = dir.path().join("song.mp3");
    tone_mp3(&path).expect("the media is made");
    let probe = probe(&path).expect("the probe reads the file");
    assert_eq!(probe.format, "MP3");
    assert_eq!(probe.rate, 44100);
    assert_eq!(probe.artist, None);
    assert_eq!(probe.title, None);
    assert_eq!(probe.language_code, None);
}

#[test]
fn a_missing_file_is_a_file_error() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let error = probe(&dir.path().join("missing.opus")).unwrap_err();
    assert!(matches!(error, AudioError::File(_)), "{error:?}");
}

#[test]
fn a_file_without_audio_is_refused() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let path = dir.path().join("notes.opus");
    std::fs::write(&path, "not audio at all").expect("the file is written");
    assert!(probe(&path).is_err());
}
