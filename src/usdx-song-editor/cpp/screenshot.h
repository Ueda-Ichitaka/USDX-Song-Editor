// About me: helpers of the screenshot harness (UI_SPEC 8.1, task P3-06). They
// exist because cxx-qt-lib does not bind QQuickWindow, QQuickItemGrabResult or
// QImage: one helper resizes the window of a loaded scene, one grabs the
// window content offscreen with grabToImage, waits for the result (at most
// 10 s) and saves it as a PNG, two read the size and a pixel colour back
// from a PNG so the tests can assert what was rendered without adding an
// image-decoding crate, and two drive the waveform lane of the audio demo
// states: one pins it at a loading fraction, one waits for its analysis and
// describes what it shows; the rest set up the other demo states (the
// editor, the detected pitch, the line text editor, the repair page with
// its shift #GAP mode, tap-along, the export and calibration dialogs, the
// Keyboard Shortcuts, the Settings, the Song properties page and its
// upgrade dialog, and the New song page with a fixture draft).

#pragma once

#include <cxx-qt-lib/qqmlapplicationengine.h>
#include <cxx-qt-lib/qstring.h>

// Resizes the window of the loaded scene to the given size; false when no
// window root object was created.
bool usdx_resize_window(const QQmlApplicationEngine &engine, int width, int height);

// Grabs the content of the loaded window with grabToImage, waits for the
// grab result (at most 10 s) and saves it as a PNG at the path; false when
// no window exists, the grab failed or it timed out.
bool usdx_screenshot_window(const QQmlApplicationEngine &engine, const QString &path);

// Reads a PNG and reports its size as "widthxheight", or an empty string
// when the file cannot be read as an image.
QString usdx_png_size(const QString &path);

// Reads a PNG and reports the colour of the pixel at (x, y) as "#rrggbb",
// or an empty string when the file cannot be read or the point is outside.
QString usdx_png_pixel(const QString &path, int x, int y);

// Pins the waveform lane of the sheet background in the loading state at the
// fraction (the audio-states-loading demo state); false without the item.
bool usdx_hold_lane_loading(const QQmlApplicationEngine &engine, double fraction);

// Waits up to timeoutMs while the waveform lane loads, then describes it:
// "no audio", "loading N %", "ready" or "ready, no vocals"; an empty string
// without the item.
QString usdx_settle_lanes(const QQmlApplicationEngine &engine, int timeoutMs);

// Selects the note at the given position among the current line's notes of
// the notes model (0-based, counting only the current line's rows) through
// selectRange with a band inside the note; false without a document, model
// or row. The editor demo state uses it so the screenshot shows the
// selection and the populated inspector like the mockup.
bool usdx_select_demo_note(const QQmlApplicationEngine &engine, int position);

// Seeks the player to the given fraction of the current line's time span,
// so the editor screenshot shows the playhead inside the view like the
// mockup; false without a document or player.
bool usdx_seek_demo_playhead(const QQmlApplicationEngine &engine, double fraction);

// Makes the global line current and opens the line text editor in the
// lyrics lane for it with the given text (the line-text demo state, UI_SPEC
// 5.4); false without the document or the note sheet.
bool usdx_open_demo_line_text(const QQmlApplicationEngine &engine, int line, const QString &text);

// Pushes the repair page, switches the repair bridge to the block mode
// and seeds the block over the global lines first..=last (the block demo
// state, task P7-08); false when the seed does not land in the bridge
// (the blockFirst/blockLast/mode properties are read back).
bool usdx_open_demo_repair_block(const QQmlApplicationEngine &engine, int first, int last);

// Sets up the repair demo states on the synthetic fault of plan 6.7 (UI_SPEC
// 8.1): opens the repair page, compresses a run of lines to a quarter of its
// duration with a block transform (lines 15-22 on a song of at least 24
// lines, else the first line), and then either pins the first compressed
// line and the line after the run at their original starts in the anchor
// mode (the fault moves the following lines along, so the line after the
// run leaves its place), or selects the compressed lines in the block mode
// with their old end as the new end (the fault keeps the following lines
// in place). Returns the summary line
// the harness prints ("repair demo: lines 15-22 compressed to a quarter,
// anchors 2, preview yes"), empty when a step failed.
QString usdx_open_demo_repair_fault(const QQmlApplicationEngine &engine, bool blockMode);

// Sets up the tap-along demo state (UI_SPEC 8.1): the synthetic fault of the
// anchor demo, then the tap-along page over the compressed lines in the
// syllable mode, the session recording with up to 12 taps at the note
// starts (fed as positions, no playback). Returns the summary line the
// harness prints ("tap demo: lines 15-22, taps 12 / 57, state recording"),
// empty when a step failed.
// Opens the repair page's shift #GAP mode on a #GAP fault of 817 ms
// (UI_SPEC 4.12): variant 0 with the first note's time unset, 1 with the
// whole song previewed back, 2 with the first lines as the range and its
// end handle shown mid-drag. Returns a summary, empty on failure.
QString usdx_open_demo_gap_shift(const QQmlApplicationEngine &engine, int variant);

// Shows the detected pitch over the notes (round R-13): variant 0 waits for
// the detection of the waveform lane's track, 1 pins the badge at 42 %, 2
// sets the Waveform combo to the mix first and waits. Returns a summary
// ("pitch demo: detected, lane vocals, curve yes"), empty on failure.
QString usdx_open_demo_pitch(const QQmlApplicationEngine &engine, int variant);
QString usdx_open_demo_tap_along(const QQmlApplicationEngine &engine);

// Sets up the export-anchors demo state (UI_SPEC 8.1): the anchor demo on
// the synthetic fault, the stretch applied, then the Export anchors dialog
// open. Returns the summary line the harness prints ("export demo: 9 lines,
// 7 changed, 2 pinned"), empty when a step failed.
QString usdx_open_demo_export_anchors(const QQmlApplicationEngine &engine);

// Sets up the latency-calibration demo state (UI_SPEC 8.1, 5.7): the
// tap-along demo's page with the Measure tap latency dialog open, the clicks
// stopped and five taps fed at 34, 38, 36, 31 and 37 ms after clicks 1 to 5.
// Returns the summary line the harness prints ("calibration demo: 5 taps,
// median 36 ms"), empty when a step failed.
QString usdx_open_demo_latency_calibration(const QQmlApplicationEngine &engine);

// Opens the Keyboard Shortcuts page (the shortcuts demo state, UI_SPEC 4.11)
// and returns "shortcuts demo: N groups, M entries", or an empty string
// when the page could not be opened.
QString usdx_open_demo_shortcuts(const QQmlApplicationEngine &engine);

// Opens the Settings page (UI_SPEC 4.10) and describes it: the number of
// values it shows. Empty when the page does not open.
QString usdx_open_demo_settings(const QQmlApplicationEngine &engine);

// Opens the Song properties page (UI_SPEC 4.9, task P8-02) and describes
// it: "properties demo: <artist> - <title>, checks N" from the page's view.
// Empty when the page does not open or shows no view.
QString usdx_open_demo_properties(const QQmlApplicationEngine &engine);

// Opens the Song properties page and its Upgrade to format 1.1.0 dialog
// (UI_SPEC 5.6, task P8-01) and describes the plan: "upgrade demo: N
// changes, diff of M lines". Empty when the dialog does not open or the
// song has nothing to upgrade.
QString usdx_open_demo_upgrade(const QQmlApplicationEngine &engine);

// The New song demo states (UI_SPEC 4.13, 8.1, tasks P10-06 to P10-08):
// variant 0 opens the main menu over the start screen; 1 to 3 open the New
// song page on steps 1 to 3 with the fixture draft from `home` (its
// Downloads and Songs folders), the pitch job pinned at 12, 47 and 81 %; 4
// adds a tap per syllable and opens the Discard the new song? dialog. 5 to
// 7 let the tempo and pitch detections run for real: 5 shows step 4 with
// the tempo pinned at 112.0 from 0:12.0, 6 step 5 recording at 0.75x with
// 18 taps and a held press, 7 step 6 with every syllable tapped once the
// pitch is ready; 8 presses Create song and shows the editor with the new
// song's review marks (task P10-08), the first mark's line current.
// Returns a summary, empty on failure.
QString usdx_open_demo_new_song(const QQmlApplicationEngine &engine, int variant,
                                const QString &home);
