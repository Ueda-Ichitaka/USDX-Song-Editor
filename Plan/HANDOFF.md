# Handoff - USDX Song Editor (17 November 2026)

About me: the hand-over note for the next agent picking up this repository mid-phase 7. It
says where the work stands, what is uncommitted, what is open, and the working rules and
gotchas learned so far. `Plan/PROGRESS.md` stays the authoritative task record; this file is
the short entry point. Delete or replace it when the open items below are done.

## 1. Read first

1. `~/.claude/CLAUDE.md` (the user's rules) and `Plan/IMPLEMENTATION_PLAN.md` section 0
   (TDD red-green-refactor with a real RED run, ask on every open option, no guessing, NO git
   commands - the user commits, stay inside the repo except the paths in plan section 12,
   about-me header in every file, comments describe the present only, no emojis except
   U+2705/U+274C in tables, never the en dash, build/test only through `scripts/dev.sh`).
2. `Plan/PROGRESS.md` rows P7-01 to P7-07 and R-04/R-05 (the recent rounds, user decisions
   and gotchas of the timing-repair phase).
3. `Plan/UI_SPEC.md` (binding), sections 4.6-4.8, 5.5, 5.7 for the coming repair UI.

Paths the user allowed outside the repo: `/home/ueda/workspace/USDX-Song-Factory/` (test songs
in `stack/output/new` and `stack/output/repaired/{recreated,sync}`, plus the reference files of
plan section 12) and `/home/ueda/workspace/karaoke-dashboard/` (the Realize sample song). Open
songs only as copies; never write to the user's files.

## 2. State

- Phases 0-7 done; rounds R-02 to R-05 done. P7-10 (2026-11-18): tuned health defaults
  (factor 2.0, coverage racing off), the past-end check with the audio length probed at
  open (`usdx_audio::duration_ms`, new dependency gstreamer-pbutils), the user's labels in
  `src/usdx-edit/tests/health_labels.tsv` with an opt-in report (PROGRESS P7-10).
- P8-03 (2026-12-15): the Settings page and Follow Playhead are done (PROGRESS P8-03).
- Version 0.9.0 (2026-12-15, user request): all four crates, `CMakeLists.txt`, a new
  0.9.0 release in the AppStream metainfo (0.1.0 kept below it), README, manual and
  status.md. `scripts/tests/cmake_install_test.sh` checks the binary's `--version` and
  that the newest metainfo release names the same version; it needs `TMPDIR` set to an
  existing folder (its default is `/tmp/opencode`).
- R-11 (2026-12-15): the Shift #GAP repair mode is done (PROGRESS R-11, UI_SPEC 4.12,
  manual 5.5). Version 0.9.1: the user's rule is +0.0.1 per completed item.
- R-12 (2026-12-15): the toolbar's Waveform combo shows a track in the waveform lane apart
  from the one that plays (PROGRESS R-12). Version 0.9.2.
- R-13 (2026-12-15): the detected pitch (pyin) of the waveform track draws over the notes,
  behind a toolbar switch (PROGRESS R-13; P7-12 done with it). Version 0.9.3. Debug builds
  now optimise all dependencies (root `Cargo.toml`), so a clean debug build takes longer.
- P8-02 (2026-12-16): the Song properties page with Kirigami Addons FormCard (gate G-05)
  and the checks panel (validator + line health); the Upgrade button stays disabled until
  P8-01 (PROGRESS P8-02). Version 0.9.4. Kirigami Addons is a new runtime dependency; the
  self-test ignores ki18n's one KI18nContext warning.
- P8-01 (2026-12-16): the format upgrade (`usdx-edit/src/upgrade.rs`, new dependency
  `similar` 3.3.0), the Upgrade dialog (`qml/UpgradeDialog.qml`) and the properties page's
  Upgrade button and UPGRADE section (PROGRESS P8-01). The file-level part (encoding, BOM,
  lines after E) is `RowOp::File` in the same patch, so one undo step reverts everything.
  Version 0.9.5.
- Phase 10 (2026-12-19): the New song workflow (P10-01 to P10-08): the New song page in six
  steps and the review marks of the created song in the editor (PROGRESS P10-01 to P10-08).
  One version bump for the phase: 0.9.6.
- Last full `scripts/dev.sh check`: green, 931 passed, 0 failed, 11 ignored (2026-12-16).
- `scripts/dev.sh corpus` fails at its first step since 2026-12-16: the Factory folders now
  hold 87 song files and `usdx-format/tests/corpus.rs` wants at least 136 (the folders
  changed outside this repo; not fixed, a question for the user). The upgrade corpus check
  passes on the 87 songs and on the 53 of `karaoke-dashboard/songs-sample`.
- Last full corpus sweep: 133 of 136, the 3 failures fixed and re-run with 10 more songs
  (PROGRESS P7-08).
- `cargo` is not on the shell PATH: use `~/.cargo/bin/cargo fmt --all`; everything else runs
  through `scripts/dev.sh check | test <crate> [--test name] | build | corpus`.
- Corpus self-test sweep: copies of the 136 corpus songs (songs only, no audio) in
  `/tmp/claude-1000/-home-ueda-workspace-USDX-Song-Editior/4cda98e0-4448-4514-af0a-aa5e02519be4/scratchpad/sweep/<n>/song.txt`,
  script `.../scratchpad/sweep.sh <sweep dir> <binary>`, run under `systemd-run --user
  --scope -q -p MemoryMax=6G`; about 40 s per song now (1.5 h for all), so never rebuild the
  app binary while it runs (`cargo test -p usdx-song-editor` rebuilds it). If the scratchpad
  is gone, rebuild the copies from the three corpus folders.
- Demo states (UI_SPEC 8.1) in `scripts/ui-shots.sh`: start-screen, editor, line-text,
  repair-anchor, repair-block, tap-along, export-anchors, latency-calibration,
  song-properties, upgrade (opens `karaoke-dashboard/songs-sample/Aqua - Barbie
  Girl/BarbieGirl-484.txt`) and the three audio states.

### Uncommitted files (last commit `52f814a repair song pages`)

Everything under `git status`: the P7-08 bridges and QML (RepairPage, RepairSheet,
AnchorPanel, BlockBar, TapAlongPage, ExportAnchorsDialog, CalibrationDialog), the
controller modules calibration.rs and line_health.rs, usdx-edit's health signals and
ExportProblem, usdx-audio's `cached_activity`, the screenshot and self-test helpers, the
tests, PROGRESS and this file.

## 3. Open items, in order

- **R-10** done (2026-12-14): the first Play after opening a song plays (it only loaded
  the audio), the playhead stops at the audio end and Play there starts from 0:00, the
  ruler's End song here button is gone (main menu only), a seek after a range playback
  no longer keeps the range's stop, the self-test ignores the one Kirigami 6.33 PageRow
  warning.
- **R-09** done (2026-11-20): Shift+P plays the selected notes (nothing without a
  selection), A on the repair page pins the current line's start, the main menu's Export
  Anchors opens the window-owned export dialog over any page (`check_play_pin_export`).
- **R-08** done (2026-11-19): Keyboard Shortcuts page (F1, Ctrl+?, main menu) from
  `qml/shortcuts.js`; the self-test keeps the list equal to the code and catches ambiguous
  keys. Ctrl+? is not verified on a real desktop.
- **R-07** done (2026-11-18): Shift+drag / Shift+click / the toolbar's Add note place new
  notes (`insert_note_at`); the toolbar turns five buttons icon-only when narrow.
- **R-06** done (2026-11-18): the inspector's type buttons commit again, notes show their
  syllable, the line text is edited in the lyrics lane (LineTextEditor.qml, the dialog is
  gone).
- **Phase 7b (P7-11 to P7-16)** offset and missing-line detection from a vocal pitch track,
  drafted 2026-11-18 in the plan; deferred by the user (2026-11-18), questions at gate G-09.
- **P8-01** done (2026-12-16). **P8-04, P8-05** packaging, docs.

User decisions that bind the repair UI: the controllers are standalone structs taking
`&mut LoadedSong`; the Repair QObject's mode enum reads anchor/block/tap verbatim with the
TapSession inside the controller; the anchors export is pure (the dialog code reads
lyrics.txt and passes its lines); inline expected text instead of an insta dep; a repair's
collision pass reaches only the retimed lines and their neighbours.

## 4. Open questions for the user (never answered yet)

- Should the first save overwrite an existing `<song>.txt.bak` that the editor did not write?
  It currently does.
- Known, not fixed: stacked identical notes in Factory output (only the top one is
  clickable); the start-edge preview at beat 0 shows a length the op then refuses;
  notifications cover the waveform lane for 2-4 s.

## 5. Gotchas worth knowing

- Self-test (`cpp/selftest.cpp`, `src/lib.rs`): runs before the app event loop; synthesized
  input through `QWindowSystemInterface` with synchronous delivery plus `pump_events`; reach
  delegates through the Repeaters' `itemAt` (`live_delegate`); a check that cannot run on a
  real song prints "skipped ..." (never "ok"), and the multi-note test in
  `tests/self_test.rs` requires every "...: ok" line. Pick click targets inside the visible
  sheet (right of the gutter, inside the pitch rows): notes left of the view sit clipped
  under the lines pane. A later sibling delegate can cover a candidate note's centre, so a
  press lands on the covering note - the guide-drag step picks the first candidate no later
  delegate covers.
- Qt logs go to the journal when stderr is not a terminal: set `QT_FORCE_STDERR_LOGGING=1`
  to see `console.warn` output of a direct run.
- QML: inline components cannot see outer ids (pass values as properties); a hidden text
  field keeps the focus (hand it back, or Ctrl+Z and the arrows stay disabled); the desktop
  style draws a default button from `Accessible.defaultButton`, not `highlighted`.
- `f64::clamp` panics on NaN; a viewport without size can have a NaN zoom (guarded in
  `SheetViewport::clamp_start`).
- The 1280 px toolbar is full; new controls need another place.
- Screenshots: `scripts/ui-shots.sh [states]`, compare against `Plan/mockups/` (UI_SPEC 8.2);
  caret blink and the "Main menu" tooltip fade differ between runs.
- Never rebuild while a sweep runs: the sweep calls the binary per song.
- Kirigami's PageRow creates a pushed Component under a QtObject parent, which Qt warns
  about (and the self-test fails on warnings): push pages as items created once with an
  Item parent (Main.qml `pushPageItem`); a popped item page goes back hidden.
- The Repair bridge mirrors the document only when one of its invokables runs: call
  `repair.refresh()` after anything that changes the song outside the repair page.
- Rust: `f64::from(i64)` does not exist (`as f64`); `&RowId == RowId` needs a deref in
  closure finds; adding a dep that pulls glib/gstreamer makes bare `vec![]` comparisons
  ambiguous (`Vec::<T>::new()`); `StretchOptions` has no `Default` (build the explicit
  Keep/Keep/Keep/None literal); `FileFingerprint::new(size, modified, &bytes)` is the
  constructor; clippy wants `notes.clone()` over `.iter().copied().collect()` and elided
  lifetimes, and its doc-list lint reads a wrapped "+ neighbours" at a line start as a
  markdown list; `usize::from(voice)` is the voices index, `voice.number` is 1-based.
