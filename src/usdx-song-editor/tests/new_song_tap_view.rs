//! About me: tests for what the tap step of the new-song page shows (task
//! P10-07, UI_SPEC 4.13 step 5): the current line with its tapped count and
//! the next line, the status line in each session state, the taps label
//! (a held press counts), the playback label and the lane around the
//! playhead (tapped bars, the held bar, line breaks, labels every 2 s).

use usdx_edit::new_song::DraftTap;
use usdx_song_editor::controller::new_song::NewSongDraft;
use usdx_song_editor::controller::new_song_tap::NewSongTap;
use usdx_song_editor::controller::new_song_tap_view::{
    playback_label, tap_lane, tap_line, tap_status, taps_label,
};

/// draft holds two lines of 4 syllables each and `taps` taps of 300 ms,
/// one every 500 ms from 1 s.
fn draft(taps: usize) -> NewSongDraft {
    let mut draft = NewSongDraft::default();
    draft.set_lyrics("Pa|per lan|terns\n\ncar|ry wish ~\n");
    for index in 0..taps {
        let down_ms = 1000.0 + index as f64 * 500.0;
        draft.push_tap(DraftTap {
            down_ms,
            up_ms: down_ms + 300.0,
        });
    }
    draft
}

#[test]
fn the_line_shows_its_syllables_and_how_many_are_tapped() {
    let draft = draft(1);
    let tap = NewSongTap::new(&draft, 0.75, 0.0, 2000.0);
    let line = tap_line(&draft, &tap).expect("a line");
    assert_eq!(line.number, 1);
    let texts: Vec<(&str, bool)> = line
        .syllables
        .iter()
        .map(|(text, end)| (text.as_str(), *end))
        .collect();
    assert_eq!(
        texts,
        [
            ("Pa", false),
            ("per", true),
            ("lan", false),
            ("terns", true)
        ]
    );
    assert_eq!(line.tapped, 1);
    assert_eq!(line.next, "carry wish ~");
}

#[test]
fn the_second_line_has_no_next_line() {
    let draft = draft(5);
    let tap = NewSongTap::new(&draft, 1.0, 0.0, 2000.0);
    let line = tap_line(&draft, &tap).expect("a line");
    assert_eq!(line.number, 2);
    assert_eq!(line.tapped, 1);
    assert_eq!(line.next, "");
}

#[test]
fn a_finished_session_shows_the_last_line_fully_tapped() {
    let draft = draft(8);
    let tap = NewSongTap::new(&draft, 1.0, 0.0, 2000.0);
    let line = tap_line(&draft, &tap).expect("a line");
    assert_eq!(line.number, 2);
    assert_eq!(line.tapped, 4);
}

#[test]
fn without_syllables_there_is_no_line() {
    let draft = NewSongDraft::default();
    let tap = NewSongTap::new(&draft, 1.0, 0.0, 2000.0);
    assert!(tap_line(&draft, &tap).is_none());
}

#[test]
fn the_status_line_names_the_line_the_time_and_the_state() {
    let mut draft = draft(0);
    let mut tap = NewSongTap::new(&draft, 1.0, 0.0, 2000.0);
    assert_eq!(
        tap_status(&draft, &tap, 0.0),
        "Line 1 of 2 · 0:00.0 · ready - press Space to start"
    );
    tap.key_down(&mut draft, 0.0, false);
    assert_eq!(
        tap_status(&draft, &tap, 0.0),
        "Line 1 of 2 · 0:00.0 · pre-roll"
    );
    tap.tick(18_440.0);
    assert_eq!(
        tap_status(&draft, &tap, 18_440.0),
        "Line 1 of 2 · 0:18.4 · recording"
    );
    tap.stop(&mut draft, 18_500.0);
    assert_eq!(
        tap_status(&draft, &tap, 18_500.0),
        "Line 1 of 2 · 0:18.5 · ready - press Space to start"
    );
    let draft = self::draft(2);
    let tap = NewSongTap::new(&draft, 1.0, 0.0, 2000.0);
    assert_eq!(
        tap_status(&draft, &tap, 62_000.0),
        "Line 1 of 2 · 1:02.0 · stopped - press Space to go on"
    );
    let draft = self::draft(8);
    let tap = NewSongTap::new(&draft, 1.0, 0.0, 2000.0);
    assert_eq!(
        tap_status(&draft, &tap, 4000.0),
        "Line 2 of 2 · 0:04.0 · finished"
    );
}

#[test]
fn a_held_press_counts_as_a_tap() {
    let mut draft = draft(2);
    let mut tap = NewSongTap::new(&draft, 1.0, 0.0, 0.0);
    assert_eq!(taps_label(&draft, &tap), "Taps 2 / 8");
    tap.key_down(&mut draft, 1800.0, false);
    tap.tick(1800.0);
    tap.key_down(&mut draft, 2100.0, false);
    assert_eq!(taps_label(&draft, &tap), "Taps 3 / 8");
}

#[test]
fn the_playback_label_names_the_speed() {
    assert_eq!(playback_label(0.75), "Playback 0.75x, pitch kept");
    assert_eq!(playback_label(1.0), "Playback 1x, pitch kept");
    assert_eq!(playback_label(0.5), "Playback 0.5x, pitch kept");
}

#[test]
fn the_lane_shows_the_taps_around_the_playhead() {
    let draft = draft(5);
    let tap = NewSongTap::new(&draft, 1.0, 0.0, 2000.0);
    // The window: 10 s centred on 4 s, so 0 s to 9 s... from -1 s to 9 s.
    let lane = tap_lane(&draft, &tap, 4000.0, 10_000.0);
    assert_eq!(lane.playhead, 0.5);
    assert_eq!(lane.bars.len(), 5);
    assert!((lane.bars[0].0 - 0.2).abs() < 1e-9);
    assert!((lane.bars[0].1 - 0.23).abs() < 1e-9);
    // The line break between tap 4 (up 2.8 s) and tap 5 (down 3 s).
    assert_eq!(lane.breaks.len(), 1);
    assert!((lane.breaks[0] - 0.39).abs() < 1e-9);
    let labels: Vec<&str> = lane.labels.iter().map(|(_, text)| text.as_str()).collect();
    assert_eq!(labels, ["0:00.0", "0:02.0", "0:04.0", "0:06.0", "0:08.0"]);
    assert!((lane.labels[0].0 - 0.1).abs() < 1e-9);
}

#[test]
fn the_lane_leaves_out_taps_outside_and_grows_the_held_bar() {
    let mut draft = draft(5);
    let mut tap = NewSongTap::new(&draft, 1.0, 0.0, 0.0);
    tap.key_down(&mut draft, 3300.0, false);
    tap.tick(3300.0);
    tap.key_down(&mut draft, 20_000.0, false);
    let lane = tap_lane(&draft, &tap, 20_400.0, 10_000.0);
    assert_eq!(lane.bars.len(), 1);
    assert!((lane.bars[0].0 - 0.46).abs() < 1e-9);
    assert!((lane.bars[0].1 - 0.5).abs() < 1e-9);
    assert!(lane.breaks.is_empty());
}
