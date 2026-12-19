//! About me: tests for the settings module (task P3-03, plan section 8.8,
//! UI_SPEC 4.10). They assert that the defaults match the spec's values,
//! that a missing or broken settings file loads the defaults, that a
//! partial file fills the rest with defaults, that a save and load round
//! trip preserves every field, that recent files are deduplicated and
//! capped at ten with the newest first, that restoring the defaults keeps
//! the recent songs and the window size, that the real settings path
//! lives in the application's config folder, and that the Settings page's
//! one way to change a value by its key (`set_value`) validates the type
//! and the range and lists every page value (`values`, task P8-03),
//! including the waveform lane's own track (`waveform_track`, which follows
//! the playback by default) and the detected pitch switch (`show_pitch`, on
//! by default, also for a settings file written before it existed) and the
//! syllable limit of the new-song lyrics step (`lyrics_warn_syllables`,
//! 4-40, default 12, task P10-06).

use std::fs;
use std::path::{Path, PathBuf};
use usdx_song_editor::controller::settings::{
    AnalysisThresholds, HealthThresholds, RecentFile, SettingError, SettingValue, Settings,
    TrackDefault, WaveformTrack,
};

/// a settings value with every field off its default.
fn non_default() -> Settings {
    Settings {
        latency_ms: 120,
        preroll_s: 1.5,
        tap_speed: 1.0,
        line_padding_s: 0.8,
        default_track: TrackDefault::Mix,
        autoplay: true,
        follow_playhead: true,
        waveform_track: WaveformTrack::Vocals,
        show_pitch: false,
        health: HealthThresholds {
            rate_warn: 8.0,
            rate_bad: 11.0,
            neighbour_factor_warn: 3.0,
            neighbourhood: 8,
            coverage_warn: 0.5,
            coverage_bad: 0.3,
        },
        analysis: AnalysisThresholds {
            activity_floor_db: 10.0,
        },
        lyrics_warn_syllables: 20,
        window_size: Some([1024, 768]),
        recent_files: vec![RecentFile {
            path: PathBuf::from("/music/a.txt"),
            opened: 1762900000,
        }],
    }
}

#[test]
fn the_defaults_match_the_ui_spec() {
    let settings = Settings::default();
    assert_eq!(settings.recent_files, Vec::<RecentFile>::new());
    assert_eq!(settings.latency_ms, 35);
    assert_eq!(settings.preroll_s, 2.0);
    assert_eq!(settings.tap_speed, 0.5);
    assert_eq!(settings.lyrics_warn_syllables, 12);
    assert_eq!(settings.line_padding_s, 0.3);
    assert_eq!(settings.default_track, TrackDefault::VocalsIfPresentElseMix);
    assert!(!settings.autoplay);
    assert!(
        !settings.follow_playhead,
        "Follow Playhead is off by default"
    );
    assert_eq!(
        settings.waveform_track,
        WaveformTrack::Playback,
        "the waveform lane follows the playback by default"
    );
    assert!(settings.show_pitch, "the detected pitch shows by default");
    assert_eq!(
        settings.health,
        HealthThresholds {
            rate_warn: 7.0,
            rate_bad: 10.0,
            // The tuned values (task P7-10, user decision 2026-11-18): the
            // neighbour factor races from 2.0, the coverage races only when
            // no vocals are heard at all.
            neighbour_factor_warn: 2.0,
            neighbourhood: 6,
            coverage_warn: 0.40,
            coverage_bad: 0.0,
        }
    );
    assert_eq!(settings.analysis.activity_floor_db, 12.0);
    assert_eq!(
        settings.window_size, None,
        "the window size is unset until saved"
    );
}

#[test]
fn stored_old_default_thresholds_load_as_the_tuned_ones() {
    // Every save writes the full settings, so a file from before the tuning
    // holds the old defaults; they load as the tuned defaults, while
    // thresholds the user set stay.
    let dir = tempfile::tempdir().expect("the temporary directory is created");
    let path = dir.path().join("settings.toml");
    let old = Settings {
        health: HealthThresholds {
            rate_warn: 7.0,
            rate_bad: 10.0,
            neighbour_factor_warn: 2.5,
            neighbourhood: 6,
            coverage_warn: 0.40,
            coverage_bad: 0.20,
        },
        latency_ms: 50,
        ..Settings::default()
    };
    old.save(&path).expect("the settings are written");
    let loaded = Settings::load(&path);
    assert_eq!(loaded.health, HealthThresholds::default());
    assert_eq!(loaded.latency_ms, 50, "the other fields stay");

    let custom = non_default();
    custom.save(&path).expect("the settings are written");
    assert_eq!(Settings::load(&path).health, custom.health);
}

#[test]
fn a_missing_file_loads_the_defaults() {
    let dir = tempfile::tempdir().expect("the temporary directory is created");
    let path = dir.path().join("settings.toml");
    assert_eq!(Settings::load(&path), Settings::default());
}

#[test]
fn a_broken_file_loads_the_defaults() {
    let dir = tempfile::tempdir().expect("the temporary directory is created");
    let path = dir.path().join("settings.toml");
    fs::write(&path, "not [valid toml").expect("the broken file is written");
    assert_eq!(Settings::load(&path), Settings::default());
}

#[test]
fn a_partial_file_fills_the_rest_with_defaults() {
    let dir = tempfile::tempdir().expect("the temporary directory is created");
    let path = dir.path().join("settings.toml");
    fs::write(&path, "latency_ms = 60\nautoplay = true\n").expect("the file is written");
    let settings = Settings::load(&path);
    assert_eq!(settings.latency_ms, 60);
    assert!(settings.autoplay);
    assert_eq!(settings.health, Settings::default().health);
    assert_eq!(settings.recent_files, Vec::<RecentFile>::new());
}

#[test]
fn save_and_load_round_trip_preserves_every_field() {
    let dir = tempfile::tempdir().expect("the temporary directory is created");
    let path = dir.path().join("settings.toml");
    let written = non_default();
    written.save(&path).expect("the settings are written");
    assert_eq!(Settings::load(&path), written);
}

#[test]
fn remember_recent_file_deduplicates_and_caps_at_ten() {
    let mut settings = Settings::default();
    for index in 0..12 {
        settings.remember_recent_file(Path::new(&format!("/music/song{index}.txt")), index);
    }
    assert_eq!(settings.recent_files.len(), 10);
    assert_eq!(
        settings.recent_files[0],
        RecentFile {
            path: PathBuf::from("/music/song11.txt"),
            opened: 11,
        },
        "the newest file is first"
    );
    // Re-adding an old entry moves it to the front with the new timestamp
    // instead of duplicating it.
    settings.remember_recent_file(Path::new("/music/song5.txt"), 50);
    assert_eq!(settings.recent_files.len(), 10);
    assert_eq!(
        settings.recent_files[0],
        RecentFile {
            path: PathBuf::from("/music/song5.txt"),
            opened: 50,
        }
    );
    assert_eq!(
        settings
            .recent_files
            .iter()
            .filter(|recent| recent.path.as_path() == Path::new("/music/song5.txt"))
            .count(),
        1
    );
}

#[test]
fn dropping_missing_recent_files_prunes_the_list_and_reports_a_change() {
    let dir = tempfile::tempdir().expect("the temporary directory is created");
    let existing = dir.path().join("a.txt");
    fs::write(&existing, b"x").expect("the existing file is written");
    let gone = dir.path().join("gone.txt");
    let mut settings = Settings {
        recent_files: vec![
            RecentFile {
                path: existing.clone(),
                opened: 1,
            },
            RecentFile {
                path: gone,
                opened: 2,
            },
        ],
        ..Settings::default()
    };
    let dropped = settings.drop_missing_recent_files();
    assert_eq!(
        settings.recent_files,
        vec![RecentFile {
            path: existing.clone(),
            opened: 1,
        }],
        "missing files are pruned, existing files stay"
    );
    assert!(dropped, "a pruned file reports a change");

    let mut all_present = Settings {
        recent_files: vec![RecentFile {
            path: existing,
            opened: 1,
        }],
        ..Settings::default()
    };
    assert!(!all_present.drop_missing_recent_files());

    let mut only_missing = Settings {
        recent_files: vec![RecentFile {
            path: dir.path().join("also-gone.txt"),
            opened: 1,
        }],
        ..Settings::default()
    };
    assert!(only_missing.drop_missing_recent_files());
    assert!(only_missing.recent_files.is_empty());
}

#[test]
fn restore_defaults_keeps_recent_files_and_window_size() {
    let mut settings = non_default();
    settings.restore_defaults();
    assert_eq!(
        settings.recent_files,
        vec![RecentFile {
            path: PathBuf::from("/music/a.txt"),
            opened: 1762900000,
        }]
    );
    assert_eq!(settings.window_size, Some([1024, 768]));
    assert_eq!(settings.latency_ms, 35);
    assert_eq!(settings.health, Settings::default().health);
    assert!(!settings.autoplay);
    assert_eq!(settings.default_track, TrackDefault::VocalsIfPresentElseMix);
}

#[test]
fn the_settings_path_lives_in_the_app_config_folder() {
    let Some(path) = usdx_song_editor::controller::settings::settings_path() else {
        eprintln!("config_dir is not available in this environment; skipping");
        return;
    };
    let segments: Vec<_> = path
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        segments.last().map(String::as_str),
        Some("settings.toml"),
        "the path is {path:?}"
    );
    assert!(
        segments
            .iter()
            .any(|segment| segment == "io.github.ueda_ichitaka.UsdxSongEditor"),
        "the path is {path:?}"
    );
}

// --- the Settings page's values (task P8-03) ---

/// Every key the Settings page changes, with a valid value off its
/// default, and the field it lands in.
#[test]
fn set_value_changes_every_page_value() {
    let mut settings = Settings::default();
    let changes = [
        ("default_track", SettingValue::Text("mix".into())),
        ("line_padding_s", SettingValue::Number(0.8)),
        ("autoplay", SettingValue::Flag(true)),
        ("follow_playhead", SettingValue::Flag(true)),
        ("waveform_track", SettingValue::Text("vocals".into())),
        ("show_pitch", SettingValue::Flag(false)),
        ("latency_ms", SettingValue::Number(120.0)),
        ("preroll_s", SettingValue::Number(4.5)),
        ("tap_speed", SettingValue::Number(0.75)),
        ("health.rate_warn", SettingValue::Number(8.0)),
        ("health.rate_bad", SettingValue::Number(12.5)),
        ("health.neighbour_factor_warn", SettingValue::Number(2.4)),
        ("health.coverage_warn", SettingValue::Number(0.5)),
        ("health.coverage_bad", SettingValue::Number(0.2)),
        ("analysis.activity_floor_db", SettingValue::Number(18.0)),
        ("lyrics_warn_syllables", SettingValue::Number(16.0)),
    ];
    for (key, value) in changes {
        assert_eq!(settings.set_value(key, value), Ok(()), "{key} is accepted");
    }
    assert_eq!(settings.default_track, TrackDefault::Mix);
    assert_eq!(settings.line_padding_s, 0.8);
    assert!(settings.autoplay);
    assert!(settings.follow_playhead);
    assert_eq!(settings.waveform_track, WaveformTrack::Vocals);
    assert!(!settings.show_pitch);
    assert_eq!(settings.latency_ms, 120);
    assert_eq!(settings.preroll_s, 4.5);
    assert_eq!(settings.tap_speed, 0.75);
    assert_eq!(settings.health.rate_warn, 8.0);
    assert_eq!(settings.health.rate_bad, 12.5);
    assert_eq!(settings.health.neighbour_factor_warn, 2.4);
    assert_eq!(settings.health.coverage_warn, 0.5);
    assert_eq!(settings.health.coverage_bad, 0.2);
    assert_eq!(settings.analysis.activity_floor_db, 18.0);
    assert_eq!(settings.lyrics_warn_syllables, 16);
}

/// Values outside the page's ranges are refused and change nothing.
#[test]
fn set_value_refuses_values_out_of_range() {
    let refused = [
        ("line_padding_s", 2.5),
        ("line_padding_s", -0.1),
        ("latency_ms", 301.0),
        ("latency_ms", 12.5),
        ("preroll_s", 10.5),
        ("tap_speed", 0.6),
        ("health.rate_warn", 0.5),
        ("health.rate_bad", 31.0),
        ("health.neighbour_factor_warn", 0.9),
        ("health.coverage_warn", 1.1),
        ("health.coverage_bad", -0.1),
        ("analysis.activity_floor_db", 0.5),
        ("analysis.activity_floor_db", 41.0),
        ("line_padding_s", f64::NAN),
        ("lyrics_warn_syllables", 3.0),
        ("lyrics_warn_syllables", 41.0),
        ("lyrics_warn_syllables", 12.5),
    ];
    for (key, number) in refused {
        let mut settings = Settings::default();
        let result = settings.set_value(key, SettingValue::Number(number));
        assert!(
            matches!(result, Err(SettingError::OutOfRange { .. })),
            "{key} = {number} is refused, got {result:?}"
        );
        assert_eq!(
            settings,
            Settings::default(),
            "{key} = {number} changes nothing"
        );
    }
}

/// An unknown key, a value of the wrong kind and an unknown track choice
/// are refused.
#[test]
fn set_value_refuses_unknown_keys_and_wrong_kinds() {
    let mut settings = Settings::default();
    assert_eq!(
        settings.set_value("window_size", SettingValue::Number(1.0)),
        Err(SettingError::UnknownKey("window_size".into()))
    );
    assert_eq!(
        settings.set_value("autoplay", SettingValue::Number(1.0)),
        Err(SettingError::WrongKind("autoplay".into()))
    );
    assert_eq!(
        settings.set_value("latency_ms", SettingValue::Flag(true)),
        Err(SettingError::WrongKind("latency_ms".into()))
    );
    assert_eq!(
        settings.set_value("default_track", SettingValue::Text("drums".into())),
        Err(SettingError::UnknownChoice("drums".into()))
    );
    assert_eq!(settings, Settings::default());
}

/// values lists every page value under its key, and each listed value is
/// accepted back by set_value unchanged, so the page and the store agree.
#[test]
fn values_lists_every_page_value_and_round_trips() {
    let settings = non_default();
    let values = settings.values();
    let keys: Vec<&str> = values.iter().map(|(key, _)| *key).collect();
    assert_eq!(
        keys,
        vec![
            "default_track",
            "line_padding_s",
            "autoplay",
            "follow_playhead",
            "waveform_track",
            "show_pitch",
            "latency_ms",
            "preroll_s",
            "tap_speed",
            "health.rate_warn",
            "health.rate_bad",
            "health.neighbour_factor_warn",
            "health.coverage_warn",
            "health.coverage_bad",
            "analysis.activity_floor_db",
            "lyrics_warn_syllables",
        ]
    );
    assert!(values.contains(&("default_track", SettingValue::Text("mix".into()))));
    assert!(values.contains(&("latency_ms", SettingValue::Number(120.0))));
    assert!(values.contains(&("follow_playhead", SettingValue::Flag(true))));
    assert!(values.contains(&("waveform_track", SettingValue::Text("vocals".into()))));
    assert!(values.contains(&("show_pitch", SettingValue::Flag(false))));
    // The values outside the page come over as they are.
    let mut copy = Settings {
        recent_files: settings.recent_files.clone(),
        window_size: settings.window_size,
        ..Settings::default()
    };
    copy.health.neighbourhood = settings.health.neighbourhood;
    for (key, value) in values {
        assert_eq!(copy.set_value(key, value), Ok(()), "{key} round trips");
    }
    assert_eq!(copy, settings);
}

/// Restoring the defaults also turns Follow Playhead off.
#[test]
fn restore_defaults_turns_follow_playhead_off() {
    let mut settings = non_default();
    settings.restore_defaults();
    assert!(!settings.follow_playhead);
}

/// The waveform lane's track takes the four choices by their text and
/// refuses others; restoring the defaults makes it follow the playback
/// again (user decision 2026-12-15).
#[test]
fn the_waveform_track_takes_its_four_choices() {
    let mut settings = Settings::default();
    for (text, track) in [
        ("mix", WaveformTrack::Mix),
        ("vocals", WaveformTrack::Vocals),
        ("instrumental", WaveformTrack::Instrumental),
        ("playback", WaveformTrack::Playback),
    ] {
        assert_eq!(
            settings.set_value("waveform_track", SettingValue::Text(text.into())),
            Ok(())
        );
        assert_eq!(settings.waveform_track, track, "{text}");
    }
    assert_eq!(
        settings.set_value("waveform_track", SettingValue::Text("drums".into())),
        Err(SettingError::UnknownChoice("drums".into()))
    );
    assert_eq!(
        settings.set_value("waveform_track", SettingValue::Flag(true)),
        Err(SettingError::WrongKind("waveform_track".into()))
    );
    settings.waveform_track = WaveformTrack::Vocals;
    settings.restore_defaults();
    assert_eq!(settings.waveform_track, WaveformTrack::Playback);
}

/// A stored waveform track survives the save and load round trip.
#[test]
fn the_waveform_track_round_trips_through_toml() {
    let settings = Settings {
        waveform_track: WaveformTrack::Instrumental,
        ..Settings::default()
    };
    let loaded = Settings::from_toml(&settings.to_toml()).expect("the text parses");
    assert_eq!(loaded.waveform_track, WaveformTrack::Instrumental);
}

/// The detected pitch switch is on in a settings file written before it
/// existed, stays off once turned off, and refuses a non-flag value.
#[test]
fn the_pitch_switch_defaults_on_and_round_trips() {
    let old = "latency_ms = 50\n";
    let loaded = Settings::from_toml(old).expect("the old file parses");
    assert!(loaded.show_pitch);
    let off = Settings {
        show_pitch: false,
        ..Settings::default()
    };
    let loaded = Settings::from_toml(&off.to_toml()).expect("the text parses");
    assert!(!loaded.show_pitch);
    let mut settings = Settings::default();
    assert_eq!(
        settings.set_value("show_pitch", SettingValue::Number(1.0)),
        Err(SettingError::WrongKind("show_pitch".into()))
    );
}
