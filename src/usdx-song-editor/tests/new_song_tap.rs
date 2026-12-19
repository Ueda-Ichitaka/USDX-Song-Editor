//! About me: tests for the tap session of the new-song tap step (task
//! P10-05, plan section 8.9, UI_SPEC 4.13 step 5). The session taps the
//! draft's syllables in order: a Space press starts the highlighted
//! syllable, the release ends it; a key event carries the player's position
//! in audio milliseconds and the session subtracts the latency scaled by the
//! playback rate (user decision 2026-12-19, "Scale by speed, both"). Space
//! starts the playback the pre-roll before the resume point (the song start,
//! else the last tap's release); presses during the pre-roll record nothing.
//! Backspace takes the last tap back, also across a line start; Stop keeps
//! the taps and the next Space goes on. The fixture's lyrics have two lines
//! of four syllables.

use usdx_edit::new_song::DraftTap;
use usdx_song_editor::controller::new_song::NewSongDraft;
use usdx_song_editor::controller::new_song_tap::{NewSongTap, NewTapState};

/// draft builds a draft with two lines of four syllables and no taps.
fn draft() -> NewSongDraft {
    let mut draft = NewSongDraft::default();
    draft.set_lyrics("Pa|per lan|terns\non the ri|ver");
    assert_eq!(draft.syllable_count(), 8);
    draft
}

/// tap presses and releases Space at the two positions.
fn tap(session: &mut NewSongTap, draft: &mut NewSongDraft, down: f64, up: f64) {
    session.tick(down);
    assert_eq!(session.key_down(draft, down, false), None);
    session.tick(up);
    session.key_up(draft, up);
}

#[test]
fn a_draft_without_taps_is_ready_and_starts_at_the_song_start() {
    let mut draft = draft();
    let mut session = NewSongTap::new(&draft, 1.0, 0.0, 2000.0);
    assert_eq!(session.state(), NewTapState::Ready);
    assert_eq!(session.resume_ms(&draft), 0.0);
    // The first press starts the playback; it taps nothing.
    assert_eq!(session.key_down(&mut draft, 0.0, false), Some(0.0));
    assert_eq!(session.state(), NewTapState::PreRoll);
    session.key_up(&mut draft, 0.0);
    assert!(draft.taps().is_empty());
    session.tick(0.0);
    assert_eq!(session.state(), NewTapState::Recording);
}

#[test]
fn presses_tap_the_syllables_in_order() {
    let mut draft = draft();
    let mut session = NewSongTap::new(&draft, 1.0, 0.0, 2000.0);
    session.key_down(&mut draft, 0.0, false);
    session.tick(0.0);
    tap(&mut session, &mut draft, 1000.0, 1300.0);
    tap(&mut session, &mut draft, 1400.0, 1600.0);
    assert_eq!(
        draft.taps(),
        vec![
            DraftTap {
                down_ms: 1000.0,
                up_ms: 1300.0
            },
            DraftTap {
                down_ms: 1400.0,
                up_ms: 1600.0
            },
        ]
    );
    assert_eq!(session.line_position(&draft), Some((0, 2)));
}

#[test]
fn a_held_press_is_shown_until_its_release() {
    let mut draft = draft();
    let mut session = NewSongTap::new(&draft, 1.0, 0.0, 2000.0);
    session.key_down(&mut draft, 0.0, false);
    session.tick(0.0);
    session.tick(1000.0);
    session.key_down(&mut draft, 1000.0, false);
    assert_eq!(session.held_ms(), Some(1000.0));
    assert!(draft.taps().is_empty(), "the tap is stored on release");
    session.key_up(&mut draft, 1250.0);
    assert_eq!(session.held_ms(), None);
    assert_eq!(draft.taps().len(), 1);
}

#[test]
fn auto_repeat_and_presses_while_held_are_ignored() {
    let mut draft = draft();
    let mut session = NewSongTap::new(&draft, 1.0, 0.0, 2000.0);
    session.key_down(&mut draft, 0.0, false);
    session.tick(0.0);
    session.key_down(&mut draft, 1000.0, false);
    session.key_down(&mut draft, 1030.0, true);
    session.key_down(&mut draft, 1060.0, false);
    session.key_up(&mut draft, 1200.0);
    assert_eq!(
        draft.taps(),
        vec![DraftTap {
            down_ms: 1000.0,
            up_ms: 1200.0
        }]
    );
    // An auto-repeat press does not start the playback either.
    let mut other = NewSongTap::new(&draft, 1.0, 0.0, 2000.0);
    assert_eq!(other.key_down(&mut draft, 0.0, true), None);
}

#[test]
fn the_latency_scaled_by_the_rate_is_subtracted() {
    let mut draft = draft();
    // 40 ms of latency at 0.5x is 20 ms of audio.
    let mut session = NewSongTap::new(&draft, 0.5, 40.0, 2000.0);
    session.key_down(&mut draft, 0.0, false);
    session.tick(0.0);
    tap(&mut session, &mut draft, 1020.0, 1220.0);
    assert_eq!(
        draft.taps(),
        vec![DraftTap {
            down_ms: 1000.0,
            up_ms: 1200.0
        }]
    );
}

#[test]
fn a_release_never_lies_before_its_press() {
    let mut draft = draft();
    let mut session = NewSongTap::new(&draft, 1.0, 0.0, 2000.0);
    session.key_down(&mut draft, 0.0, false);
    session.tick(0.0);
    session.key_down(&mut draft, 1000.0, false);
    session.key_up(&mut draft, 990.0);
    assert_eq!(
        draft.taps(),
        vec![DraftTap {
            down_ms: 1000.0,
            up_ms: 1000.0
        }]
    );
}

#[test]
fn backspace_steps_back_across_a_line_start() {
    let mut draft = draft();
    let mut session = NewSongTap::new(&draft, 1.0, 0.0, 2000.0);
    session.key_down(&mut draft, 0.0, false);
    session.tick(0.0);
    for index in 0..5 {
        let down = 1000.0 + f64::from(index) * 500.0;
        tap(&mut session, &mut draft, down, down + 200.0);
    }
    assert_eq!(session.line_position(&draft), Some((1, 1)));
    session.undo_tap(&mut draft);
    assert_eq!(session.line_position(&draft), Some((1, 0)));
    session.undo_tap(&mut draft);
    assert_eq!(session.line_position(&draft), Some((0, 3)));
    assert_eq!(draft.taps().len(), 3);
    assert_eq!(session.state(), NewTapState::Recording);
}

#[test]
fn backspace_while_held_drops_the_held_press_first() {
    let mut draft = draft();
    let mut session = NewSongTap::new(&draft, 1.0, 0.0, 2000.0);
    session.key_down(&mut draft, 0.0, false);
    session.tick(0.0);
    tap(&mut session, &mut draft, 1000.0, 1200.0);
    session.key_down(&mut draft, 1500.0, false);
    session.undo_tap(&mut draft);
    assert_eq!(session.held_ms(), None);
    assert_eq!(draft.taps().len(), 1);
    session.key_up(&mut draft, 1700.0);
    assert_eq!(draft.taps().len(), 1, "the dropped press stores nothing");
}

#[test]
fn stop_keeps_the_taps_and_space_resumes_the_pre_roll_before_the_last_release() {
    let mut draft = draft();
    let mut session = NewSongTap::new(&draft, 1.0, 35.0, 2000.0);
    session.key_down(&mut draft, 0.0, false);
    session.tick(0.0);
    tap(&mut session, &mut draft, 5035.0, 5335.0);
    session.stop(&mut draft, 6000.0);
    assert_eq!(session.state(), NewTapState::Stopped);
    assert_eq!(draft.taps().len(), 1);
    assert_eq!(session.resume_ms(&draft), 5300.0);
    // Space goes on 2 s before the last tap's release.
    assert_eq!(session.key_down(&mut draft, 6000.0, false), Some(3300.0));
    assert_eq!(session.state(), NewTapState::PreRoll);
    session.key_up(&mut draft, 6000.0);
    session.tick(3300.0);
    // A press during the pre-roll records nothing.
    session.tick(4000.0);
    assert_eq!(session.key_down(&mut draft, 4000.0, false), None);
    session.key_up(&mut draft, 4100.0);
    assert_eq!(draft.taps().len(), 1);
    session.tick(5300.0);
    assert_eq!(session.state(), NewTapState::Recording);
    tap(&mut session, &mut draft, 5535.0, 5735.0);
    assert_eq!(draft.taps().len(), 2);
}

#[test]
fn stop_while_held_ends_the_held_syllable_at_the_stop() {
    let mut draft = draft();
    let mut session = NewSongTap::new(&draft, 1.0, 0.0, 2000.0);
    session.key_down(&mut draft, 0.0, false);
    session.tick(0.0);
    session.key_down(&mut draft, 1000.0, false);
    session.stop(&mut draft, 1400.0);
    assert_eq!(
        draft.taps(),
        vec![DraftTap {
            down_ms: 1000.0,
            up_ms: 1400.0
        }]
    );
    assert_eq!(session.held_ms(), None);
}

#[test]
fn stop_without_taps_is_ready_again() {
    let mut draft = draft();
    let mut session = NewSongTap::new(&draft, 1.0, 0.0, 2000.0);
    session.key_down(&mut draft, 0.0, false);
    session.stop(&mut draft, 500.0);
    assert_eq!(session.state(), NewTapState::Ready);
}

#[test]
fn the_pre_roll_starts_no_earlier_than_the_song_start() {
    let mut draft = draft();
    draft.push_tap(DraftTap {
        down_ms: 500.0,
        up_ms: 800.0,
    });
    let mut session = NewSongTap::new(&draft, 1.0, 0.0, 2000.0);
    assert_eq!(session.state(), NewTapState::Stopped, "taps exist");
    assert_eq!(session.key_down(&mut draft, 0.0, false), Some(0.0));
}

#[test]
fn the_last_release_finishes_and_backspace_reopens() {
    let mut draft = draft();
    let mut session = NewSongTap::new(&draft, 1.0, 0.0, 2000.0);
    session.key_down(&mut draft, 0.0, false);
    session.tick(0.0);
    for index in 0..8 {
        let down = 1000.0 + f64::from(index) * 500.0;
        tap(&mut session, &mut draft, down, down + 200.0);
    }
    assert_eq!(session.state(), NewTapState::Finished);
    assert_eq!(session.line_position(&draft), None);
    // Space after the end starts nothing.
    assert_eq!(session.key_down(&mut draft, 6000.0, false), None);
    session.undo_tap(&mut draft);
    assert_eq!(session.state(), NewTapState::Stopped);
    assert_eq!(session.line_position(&draft), Some((1, 3)));
    // A complete draft opens finished.
    let mut complete = self::draft();
    for index in 0..8 {
        complete.push_tap(DraftTap {
            down_ms: f64::from(index) * 500.0,
            up_ms: f64::from(index) * 500.0 + 200.0,
        });
    }
    assert_eq!(
        NewSongTap::new(&complete, 1.0, 0.0, 2000.0).state(),
        NewTapState::Finished
    );
}

#[test]
fn the_session_reports_its_rate_and_latency() {
    let draft = draft();
    let session = NewSongTap::new(&draft, 0.75, 35.0, 2000.0);
    assert_eq!(session.rate(), 0.75);
    assert_eq!(session.latency_ms(), 35.0);
}
