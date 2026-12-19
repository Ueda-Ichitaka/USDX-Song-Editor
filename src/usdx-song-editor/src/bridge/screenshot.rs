//! About me: cxx bridge for the screenshot harness helpers in
//! cpp/screenshot.{h,cpp} (UI_SPEC 8.1, task P3-06). The cxx-qt-lib bindings
//! do not include QQuickWindow, QQuickItemGrabResult or QImage, so the
//! screenshot mode of the application and the screenshot tests reach them
//! through these small extern functions; two more drive the waveform lane of
//! the audio demo states (pin it loading, wait for it and describe it), and
//! the rest set up the editor demo state (select a note, place the playhead),
//! the line-text demo state (open the line text editor), the shortcuts demo
//! state (open the Keyboard Shortcuts page), the settings demo state (open
//! the Settings page), the song-properties demo state (open the Song
//! properties page), the upgrade demo state (its upgrade dialog), the repair and tap-along
//! demo states on the synthetic fault, the shift #GAP demo states on a
//! #GAP fault and the New song demo states on a fixture draft.

#[cxx::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qqmlapplicationengine.h");
        type QQmlApplicationEngine = cxx_qt_lib::QQmlApplicationEngine;

        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("screenshot.h");
        fn usdx_resize_window(engine: &QQmlApplicationEngine, width: i32, height: i32) -> bool;
        fn usdx_screenshot_window(engine: &QQmlApplicationEngine, path: &QString) -> bool;
        fn usdx_png_size(path: &QString) -> QString;
        fn usdx_png_pixel(path: &QString, x: i32, y: i32) -> QString;
        fn usdx_hold_lane_loading(engine: &QQmlApplicationEngine, fraction: f64) -> bool;
        fn usdx_settle_lanes(engine: &QQmlApplicationEngine, timeout_ms: i32) -> QString;
        fn usdx_select_demo_note(engine: &QQmlApplicationEngine, position: i32) -> bool;
        fn usdx_seek_demo_playhead(engine: &QQmlApplicationEngine, fraction: f64) -> bool;
        fn usdx_open_demo_line_text(
            engine: &QQmlApplicationEngine,
            line: i32,
            text: &QString,
        ) -> bool;
        fn usdx_open_demo_repair_fault(engine: &QQmlApplicationEngine, block_mode: bool)
        -> QString;
        fn usdx_open_demo_tap_along(engine: &QQmlApplicationEngine) -> QString;
        fn usdx_open_demo_gap_shift(engine: &QQmlApplicationEngine, variant: i32) -> QString;
        fn usdx_open_demo_pitch(engine: &QQmlApplicationEngine, variant: i32) -> QString;
        fn usdx_open_demo_export_anchors(engine: &QQmlApplicationEngine) -> QString;
        fn usdx_open_demo_latency_calibration(engine: &QQmlApplicationEngine) -> QString;
        fn usdx_open_demo_shortcuts(engine: &QQmlApplicationEngine) -> QString;
        fn usdx_open_demo_settings(engine: &QQmlApplicationEngine) -> QString;
        fn usdx_open_demo_properties(engine: &QQmlApplicationEngine) -> QString;
        fn usdx_open_demo_upgrade(engine: &QQmlApplicationEngine) -> QString;
        fn usdx_open_demo_new_song(
            engine: &QQmlApplicationEngine,
            variant: i32,
            home: &QString,
        ) -> QString;
        fn usdx_open_demo_repair_block(
            engine: &QQmlApplicationEngine,
            first: i32,
            last: i32,
        ) -> bool;
    }
}

pub use ffi::{
    usdx_hold_lane_loading, usdx_open_demo_export_anchors, usdx_open_demo_gap_shift,
    usdx_open_demo_latency_calibration, usdx_open_demo_line_text, usdx_open_demo_new_song,
    usdx_open_demo_pitch, usdx_open_demo_properties, usdx_open_demo_repair_block,
    usdx_open_demo_repair_fault, usdx_open_demo_settings, usdx_open_demo_shortcuts,
    usdx_open_demo_tap_along, usdx_open_demo_upgrade, usdx_png_pixel, usdx_png_size,
    usdx_resize_window, usdx_screenshot_window, usdx_seek_demo_playhead, usdx_select_demo_note,
    usdx_settle_lanes,
};
