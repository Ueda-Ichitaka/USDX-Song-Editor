// About me: build script of the usdx-song-editor application. It builds the QML
// module io.github.ueda_ichitaka.UsdxSongEditor (the shell QML files, with the
// shared format.js helper that is not a component and stays out of the qmldir),
// runs the cxx-qt code generation for the bridge files (including the painted
// SheetBackground and PitchOverlay items, QQuickPaintedItems from the Quick module,
// and the NewSong object of the new-song page), and compiles the small
// C++ helpers: the --self-test helpers, the relative-date formatter for the
// recent songs list, the screenshot harness helpers (UI_SPEC 8.1) and the
// text measuring helpers of the note sheet and the split highlighter of the
// new-song lyrics field, which the cxx-qt-lib bindings do not provide.

use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    let qml_module = QmlModule::new("io.github.ueda_ichitaka.UsdxSongEditor").qml_files([
        "qml/Main.qml",
        "qml/Metrics.qml",
        "qml/Palette.qml",
        "qml/MainMenu.qml",
        "qml/EditorPage.qml",
        "qml/LinesPane.qml",
        "qml/LineHeader.qml",
        "qml/NoteSheet.qml",
        "qml/NoteDelegate.qml",
        "qml/PhraseEndHandle.qml",
        "qml/RepairSheet.qml",
        "qml/RepairPage.qml",
        "qml/AnchorPanel.qml",
        "qml/BlockBar.qml",
        "qml/Inspector.qml",
        "qml/LineTextEditor.qml",
        "qml/KeyboardShortcutsPage.qml",
        "qml/SettingsPage.qml",
        "qml/PropertiesPage.qml",
        "qml/UpgradeDialog.qml",
        "qml/SettingSpinBox.qml",
        "qml/ShiftPanel.qml",
        "qml/TapAlongPage.qml",
        "qml/ExportAnchorsDialog.qml",
        "qml/CalibrationDialog.qml",
        "qml/StatusBar.qml",
        "qml/NewSongPage.qml",
        "qml/NewSongAudioStep.qml",
        "qml/NewSongInfoStep.qml",
        "qml/NewSongLyricsStep.qml",
        "qml/DiscardNewSongDialog.qml",
        "qml/NewSongTimingStep.qml",
        "qml/NewSongTapStep.qml",
        "qml/NewSongCreateStep.qml",
        "qml/format.js",
        "qml/syllables.js",
        "qml/shortcuts.js",
    ]);
    unsafe {
        CxxQtBuilder::new_qml_module(qml_module)
            // The screenshot helpers use QQuickWindow and QQuickItemGrabResult,
            // which live in the Quick module.
            .qt_module("Quick")
            .files([
                "src/bridge/selftest.rs",
                "src/bridge/song_document.rs",
                "src/bridge/screenshot.rs",
                "src/bridge/sheet_background.rs",
                "src/bridge/pitch_overlay.rs",
                "src/bridge/new_song.rs",
            ])
            .cpp_files([
                "cpp/selftest.cpp",
                "cpp/format.cpp",
                "cpp/screenshot.cpp",
                "cpp/textmetrics.cpp",
                "cpp/highlighter.cpp",
            ])
            .cc_builder(|cc| {
                cc.include("cpp");
                // The self-test input helpers send mouse events through
                // the qpa QWindowSystemInterface header, which Qt ships
                // in the versioned QtGui include directory.
                if let Ok(query) = std::process::Command::new("qmake6")
                    .args(["-query", "QT_INSTALL_HEADERS"])
                    .output()
                {
                    let headers = String::from_utf8_lossy(&query.stdout).trim().to_string();
                    let headers = std::path::PathBuf::from(headers).join("QtGui");
                    if let Ok(entries) = std::fs::read_dir(&headers) {
                        for entry in entries.flatten() {
                            let path = entry.path();
                            if path.join("QtGui/qpa/qwindowsysteminterface.h").exists() {
                                cc.include(path);
                            }
                        }
                    }
                }
            })
            .build();
    }
}
