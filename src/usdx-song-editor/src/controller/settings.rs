//! The application settings.
//!
//! About me: this module holds the persisted user preferences (plan section
//! 8.8): the recent songs, the playback and tap-along values, the track the
//! waveform lane shows, whether the detected pitch shows, the timing health
//! thresholds, the analysis thresholds and the new-song lyrics step's
//! syllable limit, as a plain-Rust struct with a TOML file backend. It exists so the QML settings page and the
//! controllers read one tested source of defaults: a missing or broken
//! settings file loads the defaults with a log warning, changes are written
//! back at once, and restoring the defaults keeps the recent songs and the
//! window size (UI_SPEC 4.10). The health thresholds' defaults are the values
//! tuned in task P7-10; a stored set equal to the untuned defaults loads as
//! the tuned ones. The Settings page (task P8-03) lists its values with
//! `values` and changes one by its key with `set_value`, which checks the
//! kind and the page's range.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The reverse-DNS application id, also the settings folder name.
pub const APP_ID: &str = "io.github.ueda_ichitaka.UsdxSongEditor";

/// How many songs the recent list keeps (plan section 8.8).
pub const RECENT_CAPACITY: usize = 10;

/// One entry of the recent songs list: the file and when it was last
/// opened, as Unix seconds (UI_SPEC 4.1 shows the relative date).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentFile {
    pub path: PathBuf,
    pub opened: u64,
}

/// The audio track the player picks when a song opens (UI_SPEC 4.10).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackDefault {
    /// Prefer a `#VOCALS` track, fall back to the mix.
    #[default]
    VocalsIfPresentElseMix,
    /// Always the mix.
    Mix,
    /// Prefer an instrumental track, fall back to the mix.
    InstrumentalIfPresentElseMix,
}

/// The audio track the waveform lane shows (user decision 2026-12-15): the
/// playing track, or a fixed one while the song has its file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaveformTrack {
    /// The track that plays.
    #[default]
    Playback,
    Mix,
    Vocals,
    Instrumental,
}

/// The timing health thresholds (plan section 6.10, UI_SPEC 4.10).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HealthThresholds {
    /// Syllables per second above which a line is suspicious.
    pub rate_warn: f64,
    /// Syllables per second above which a line races.
    pub rate_bad: f64,
    /// The factor against the neighbourhood median above which a line is
    /// suspicious.
    pub neighbour_factor_warn: f64,
    /// How many surrounding lines form the neighbourhood.
    pub neighbourhood: usize,
    /// Share of note time with active vocals below which a line is
    /// suspicious.
    pub coverage_warn: f64,
    /// Share of note time with active vocals below which a line races.
    pub coverage_bad: f64,
}

impl Default for HealthThresholds {
    /// default holds the values tuned against the user's labelled songs
    /// (task P7-10, user decision 2026-11-18).
    fn default() -> Self {
        HealthThresholds {
            rate_warn: 7.0,
            rate_bad: 10.0,
            neighbour_factor_warn: 2.0,
            neighbourhood: 6,
            coverage_warn: 0.40,
            coverage_bad: 0.0,
        }
    }
}

impl HealthThresholds {
    /// The defaults before the tuning (plan 6.10's first guesses). Every
    /// save writes the full settings, so a file from before the tuning
    /// holds exactly these; they load as the tuned defaults.
    const UNTUNED: HealthThresholds = HealthThresholds {
        rate_warn: 7.0,
        rate_bad: 10.0,
        neighbour_factor_warn: 2.5,
        neighbourhood: 6,
        coverage_warn: 0.40,
        coverage_bad: 0.20,
    };
}

/// The audio analysis thresholds. The first entry is the level in dB above
/// the noise floor at which the vocals track counts as heard; later tuning
/// (task P7-10, behind gate G-06) adds its values here.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AnalysisThresholds {
    pub activity_floor_db: f64,
}

impl Default for AnalysisThresholds {
    fn default() -> Self {
        AnalysisThresholds {
            activity_floor_db: 12.0,
        }
    }
}

/// The persisted user preferences. Every field not present in the file keeps
/// its default, so a settings file from an older version loads cleanly.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The recently opened songs, newest first.
    pub recent_files: Vec<RecentFile>,
    /// The tap latency in milliseconds (UI_SPEC 4.10: 0-300).
    pub latency_ms: u32,
    /// Seconds of pre-roll before the first line in tap-along (UI_SPEC 4.10:
    /// 0.0-10.0).
    pub preroll_s: f64,
    /// The playback speed when tap-along starts (0.5, 0.75 or 1.0).
    pub tap_speed: f64,
    /// Time in seconds added before and after a played line (UI_SPEC 4.10:
    /// 0.0-2.0).
    pub line_padding_s: f64,
    /// The track the player picks when a song opens.
    pub default_track: TrackDefault,
    /// Whether moving to a line plays it at once (the Settings page's
    /// switch and Shift+A share it).
    pub autoplay: bool,
    /// Whether the view scrolls with the playhead while the audio plays
    /// (UI_SPEC 3.4, user decision 2026-12-15).
    pub follow_playhead: bool,
    /// The track the waveform lane shows (the editor toolbar's Waveform
    /// combo, user decision 2026-12-15).
    pub waveform_track: WaveformTrack,
    /// Whether the detected pitch of the waveform lane's track draws over
    /// the notes (the editor toolbar's pitch switch, round R-13).
    pub show_pitch: bool,
    pub health: HealthThresholds,
    pub analysis: AnalysisThresholds,
    /// The new-song lyrics step warns about a line with more syllables
    /// than this (UI_SPEC 4.10, 4.13 step 3: 4-40).
    pub lyrics_warn_syllables: u32,
    /// The last window size; `None` leaves the 1280 x 800 default
    /// (UI_SPEC 2.6).
    pub window_size: Option<[i32; 2]>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            recent_files: Vec::new(),
            latency_ms: 35,
            preroll_s: 2.0,
            tap_speed: 0.5,
            line_padding_s: 0.3,
            default_track: TrackDefault::VocalsIfPresentElseMix,
            autoplay: false,
            follow_playhead: false,
            waveform_track: WaveformTrack::Playback,
            show_pitch: true,
            health: HealthThresholds::default(),
            analysis: AnalysisThresholds::default(),
            lyrics_warn_syllables: 12,
            window_size: None,
        }
    }
}

impl Settings {
    /// load reads the settings file; a missing or broken file gives the
    /// defaults and a log warning.
    pub fn load(path: &Path) -> Settings {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(_) => {
                log::warn!(
                    "No settings file at {}; using the defaults.",
                    path.display()
                );
                return Settings::default();
            }
        };
        match Self::from_toml(&String::from_utf8_lossy(&bytes)) {
            Ok(mut settings) => {
                if settings.health == HealthThresholds::UNTUNED {
                    settings.health = HealthThresholds::default();
                }
                settings
            }
            Err(error) => {
                log::warn!(
                    "The settings file at {} is broken ({error}); using the defaults.",
                    path.display()
                );
                Settings::default()
            }
        }
    }

    /// save writes the settings to the file, creating the folder when it is
    /// missing.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(path, self.to_toml())
    }

    /// from_toml parses the settings text; unknown fields are ignored and
    /// missing fields keep their defaults.
    pub fn from_toml(text: &str) -> Result<Settings, toml::de::Error> {
        toml::from_str(text)
    }

    /// to_toml renders the settings as TOML text.
    pub fn to_toml(&self) -> String {
        toml::to_string(self).unwrap_or_default()
    }

    /// remember_recent_file moves `path` to the front of the recent list
    /// with the `opened` timestamp, adding it when it is not there yet, and
    /// caps the list.
    pub fn remember_recent_file(&mut self, path: &Path, opened: u64) {
        self.recent_files
            .retain(|recent| recent.path.as_path() != path);
        self.recent_files.insert(
            0,
            RecentFile {
                path: path.to_owned(),
                opened,
            },
        );
        self.recent_files.truncate(RECENT_CAPACITY);
    }

    /// drop_missing_recent_files removes entries whose file no longer exists
    /// (UI_SPEC 4.1: a missing song is removed from the list on the next
    /// start) and tells whether anything was removed.
    pub fn drop_missing_recent_files(&mut self) -> bool {
        let before = self.recent_files.len();
        self.recent_files.retain(|recent| recent.path.exists());
        self.recent_files.len() != before
    }

    /// restore_defaults resets every preference to its default, keeping the
    /// recent songs and the window size (UI_SPEC 4.10).
    pub fn restore_defaults(&mut self) {
        let recent_files = std::mem::take(&mut self.recent_files);
        let window_size = self.window_size;
        *self = Settings {
            recent_files,
            window_size,
            ..Settings::default()
        };
    }
}

/// One value of the Settings page: a number, an on/off flag or a choice
/// written as text.
#[derive(Clone, Debug, PartialEq)]
pub enum SettingValue {
    Number(f64),
    Flag(bool),
    Text(String),
}

/// Why `set_value` refused a value; the settings stay unchanged.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum SettingError {
    #[error("there is no setting {0}")]
    UnknownKey(String),
    #[error("the setting {0} takes another kind of value")]
    WrongKind(String),
    #[error("{key} must lie between {min} and {max}")]
    OutOfRange { key: String, min: f64, max: f64 },
    #[error("{0} is no choice of this setting")]
    UnknownChoice(String),
}

/// The text of a track default, as the Settings page and set_value use it.
fn track_default_text(track: TrackDefault) -> &'static str {
    match track {
        TrackDefault::VocalsIfPresentElseMix => "vocals_if_present_else_mix",
        TrackDefault::Mix => "mix",
        TrackDefault::InstrumentalIfPresentElseMix => "instrumental_if_present_else_mix",
    }
}

/// The text of a waveform track choice, as the toolbar and set_value use it.
fn waveform_track_text(track: WaveformTrack) -> &'static str {
    match track {
        WaveformTrack::Playback => "playback",
        WaveformTrack::Mix => "mix",
        WaveformTrack::Vocals => "vocals",
        WaveformTrack::Instrumental => "instrumental",
    }
}

/// The playback speeds tap-along can start at.
const TAP_SPEEDS: [f64; 3] = [0.5, 0.75, 1.0];

impl Settings {
    /// values lists the Settings page's values under their keys, in page
    /// order (UI_SPEC 4.10).
    pub fn values(&self) -> Vec<(&'static str, SettingValue)> {
        use SettingValue::{Flag, Number, Text};
        vec![
            (
                "default_track",
                Text(track_default_text(self.default_track).to_owned()),
            ),
            ("line_padding_s", Number(self.line_padding_s)),
            ("autoplay", Flag(self.autoplay)),
            ("follow_playhead", Flag(self.follow_playhead)),
            (
                "waveform_track",
                Text(waveform_track_text(self.waveform_track).to_owned()),
            ),
            ("show_pitch", Flag(self.show_pitch)),
            ("latency_ms", Number(f64::from(self.latency_ms))),
            ("preroll_s", Number(self.preroll_s)),
            ("tap_speed", Number(self.tap_speed)),
            ("health.rate_warn", Number(self.health.rate_warn)),
            ("health.rate_bad", Number(self.health.rate_bad)),
            (
                "health.neighbour_factor_warn",
                Number(self.health.neighbour_factor_warn),
            ),
            ("health.coverage_warn", Number(self.health.coverage_warn)),
            ("health.coverage_bad", Number(self.health.coverage_bad)),
            (
                "analysis.activity_floor_db",
                Number(self.analysis.activity_floor_db),
            ),
            (
                "lyrics_warn_syllables",
                Number(f64::from(self.lyrics_warn_syllables)),
            ),
        ]
    }

    /// set_value changes the page value under `key` when the value has
    /// the right kind and lies in the page's range (UI_SPEC 4.10); a
    /// refused value changes nothing.
    pub fn set_value(&mut self, key: &str, value: SettingValue) -> Result<(), SettingError> {
        let flag = |value: &SettingValue| match value {
            SettingValue::Flag(on) => Ok(*on),
            _ => Err(SettingError::WrongKind(key.to_owned())),
        };
        let number = |value: &SettingValue, min: f64, max: f64| match value {
            SettingValue::Number(number) if (min..=max).contains(number) => Ok(*number),
            SettingValue::Number(_) => Err(SettingError::OutOfRange {
                key: key.to_owned(),
                min,
                max,
            }),
            _ => Err(SettingError::WrongKind(key.to_owned())),
        };
        // A whole number in the range; a fraction counts as out of range.
        let whole = |value: &SettingValue, min: f64, max: f64| {
            let whole = number(value, min, max)?;
            if whole.fract() != 0.0 {
                return Err(SettingError::OutOfRange {
                    key: key.to_owned(),
                    min,
                    max,
                });
            }
            Ok(whole as u32)
        };
        match key {
            "default_track" => {
                let SettingValue::Text(text) = &value else {
                    return Err(SettingError::WrongKind(key.to_owned()));
                };
                self.default_track = [
                    TrackDefault::VocalsIfPresentElseMix,
                    TrackDefault::Mix,
                    TrackDefault::InstrumentalIfPresentElseMix,
                ]
                .into_iter()
                .find(|track| track_default_text(*track) == text)
                .ok_or_else(|| SettingError::UnknownChoice(text.clone()))?;
            }
            "line_padding_s" => self.line_padding_s = number(&value, 0.0, 2.0)?,
            "autoplay" => self.autoplay = flag(&value)?,
            "follow_playhead" => self.follow_playhead = flag(&value)?,
            "waveform_track" => {
                let SettingValue::Text(text) = &value else {
                    return Err(SettingError::WrongKind(key.to_owned()));
                };
                self.waveform_track = [
                    WaveformTrack::Playback,
                    WaveformTrack::Mix,
                    WaveformTrack::Vocals,
                    WaveformTrack::Instrumental,
                ]
                .into_iter()
                .find(|track| waveform_track_text(*track) == text)
                .ok_or_else(|| SettingError::UnknownChoice(text.clone()))?;
            }
            "show_pitch" => self.show_pitch = flag(&value)?,
            "latency_ms" => self.latency_ms = whole(&value, 0.0, 300.0)?,
            "preroll_s" => self.preroll_s = number(&value, 0.0, 10.0)?,
            "tap_speed" => {
                let speed = number(&value, 0.5, 1.0)?;
                if !TAP_SPEEDS.contains(&speed) {
                    return Err(SettingError::OutOfRange {
                        key: key.to_owned(),
                        min: 0.5,
                        max: 1.0,
                    });
                }
                self.tap_speed = speed;
            }
            "health.rate_warn" => self.health.rate_warn = number(&value, 1.0, 30.0)?,
            "health.rate_bad" => self.health.rate_bad = number(&value, 1.0, 30.0)?,
            "health.neighbour_factor_warn" => {
                self.health.neighbour_factor_warn = number(&value, 1.0, 10.0)?;
            }
            "health.coverage_warn" => self.health.coverage_warn = number(&value, 0.0, 1.0)?,
            "health.coverage_bad" => self.health.coverage_bad = number(&value, 0.0, 1.0)?,
            "analysis.activity_floor_db" => {
                self.analysis.activity_floor_db = number(&value, 1.0, 40.0)?;
            }
            "lyrics_warn_syllables" => self.lyrics_warn_syllables = whole(&value, 4.0, 40.0)?,
            _ => return Err(SettingError::UnknownKey(key.to_owned())),
        }
        Ok(())
    }
}

/// settings_path returns the settings file location,
/// `config_dir()/APP_ID/settings.toml`; `None` when the platform has no
/// config directory.
pub fn settings_path() -> Option<PathBuf> {
    dirs::config_dir().map(|config| config.join(APP_ID).join("settings.toml"))
}
