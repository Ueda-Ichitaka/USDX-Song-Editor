// About me: the Settings page (UI_SPEC 4.10, task P8-03). A form in five
// sections (Playback, Tap-along, Timing health, New songs, Saving) shows the document's
// settingValues and hands every change to setSetting, which saves it at once
// and applies it: the track a song opens with, the line padding, autoplay
// (the value Shift+A toggles), Follow Playhead (the main menu's entry), the
// tap latency with its Calibrate button (the Measure tap latency dialog),
// the pre-roll, the tap-along start speed, the timing health thresholds,
// the noise-floor margin of the vocal activity and the new-song lyrics
// step's syllable limit. The header's back button and
// Esc return to the editor; Restore defaults asks first.

import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import io.github.ueda_ichitaka.UsdxSongEditor as Usdx

Kirigami.ScrollablePage {
    id: page

    property Usdx.SongDocument document

    // The stored values under their keys.
    readonly property var values: page.document ? page.document.settingValues : ({})

    // The track choices of "Track when a song opens", in combo order.
    readonly property var trackChoices: ["vocals_if_present_else_mix", "mix", "instrumental_if_present_else_mix"]
    readonly property var tapSpeeds: [0.5, 0.75, 1.0]

    objectName: "settingsPage"
    title: qsTr("Settings")

    header: QQC2.ToolBar {
        RowLayout {
            anchors.fill: parent

            QQC2.ToolButton {
                icon.name: "go-previous"
                text: qsTr("Editor")
                display: QQC2.AbstractButton.TextBesideIcon
                onClicked: applicationWindow().pageStack.pop()
            }

            Kirigami.Heading {
                Layout.fillWidth: true
                level: 2
                text: page.title
            }

            QQC2.ToolButton {
                objectName: "restoreDefaultsButton"
                icon.name: "view-refresh"
                text: qsTr("Restore defaults")
                display: QQC2.AbstractButton.TextBesideIcon
                onClicked: restoreDialog.open()
            }
        }
    }

    // Esc returns to the editor while this page is on top of the page
    // stack and no dialog of the page is open.
    Shortcut {
        sequence: "Esc"
        enabled: applicationWindow().pageStack.currentItem === page
                 && !restoreDialog.visible && !calibrationDialog.visible
        onActivated: applicationWindow().pageStack.pop()
    }

    Usdx.Metrics {
        id: metrics
    }

    Kirigami.FormLayout {
        Kirigami.Separator {
            Kirigami.FormData.isSection: true
            Kirigami.FormData.label: qsTr("Playback")
        }

        QQC2.ComboBox {
            objectName: "setting_default_track"
            Kirigami.FormData.label: qsTr("Track when a song opens:")
            Layout.preferredWidth: metrics.settingsComboWidth
            model: [qsTr("Vocals if present, else Mix"), qsTr("Mix"), qsTr("Instrumental if present, else Mix")]
            currentIndex: Math.max(0, page.trackChoices.indexOf(page.values.default_track))
            onActivated: index => {
                page.document.setSetting("default_track", page.trackChoices[index]);
                currentIndex = Qt.binding(() => Math.max(0, page.trackChoices.indexOf(page.values.default_track)));
            }
        }

        Usdx.SettingSpinBox {
            Kirigami.FormData.label: qsTr("Time added before and after a played line:")
            document: page.document
            key: "line_padding_s"
            from: 0
            to: 2
            step: 0.1
            unit: qsTr("s")
        }

        QQC2.Switch {
            objectName: "setting_autoplay"
            Kirigami.FormData.label: qsTr("Play each line you move to:")
            checked: page.values.autoplay === true
            onToggled: {
                page.document.setSetting("autoplay", checked);
                checked = Qt.binding(() => page.values.autoplay === true);
            }
        }

        QQC2.Switch {
            objectName: "setting_follow_playhead"
            Kirigami.FormData.label: qsTr("Follow the playhead while playing:")
            checked: page.values.follow_playhead === true
            onToggled: {
                page.document.setSetting("follow_playhead", checked);
                checked = Qt.binding(() => page.values.follow_playhead === true);
            }
        }

        Kirigami.Separator {
            Kirigami.FormData.isSection: true
            Kirigami.FormData.label: qsTr("Tap-along")
        }

        RowLayout {
            Kirigami.FormData.label: qsTr("Tap latency:")
            spacing: Kirigami.Units.largeSpacing

            Usdx.SettingSpinBox {
                document: page.document
                key: "latency_ms"
                from: 0
                to: 300
                step: 1
                unit: qsTr("ms")
            }

            QQC2.Button {
                objectName: "calibrateButton"
                icon.name: "input-keyboard"
                text: qsTr("Calibrate…")
                onClicked: calibrationDialog.open()
            }
        }

        Usdx.SettingSpinBox {
            Kirigami.FormData.label: qsTr("Pre-roll before the first line:")
            document: page.document
            key: "preroll_s"
            from: 0
            to: 10
            step: 0.5
            unit: qsTr("s")
        }

        RowLayout {
            Kirigami.FormData.label: qsTr("Speed when tap-along starts:")
            spacing: 0

            QQC2.ButtonGroup {
                id: speedGroup
            }

            Repeater {
                model: page.tapSpeeds

                QQC2.Button {
                    required property real modelData

                    objectName: "setting_tap_speed_" + modelData
                    QQC2.ButtonGroup.group: speedGroup
                    checkable: true
                    checked: page.values.tap_speed === modelData
                    text: qsTr("%1x").arg(modelData)
                    onClicked: {
                        page.document.setSetting("tap_speed", modelData);
                        checked = Qt.binding(() => page.values.tap_speed === modelData);
                    }
                }
            }
        }

        Kirigami.Separator {
            Kirigami.FormData.isSection: true
            Kirigami.FormData.label: qsTr("Timing health")
        }

        Usdx.SettingSpinBox {
            Kirigami.FormData.label: qsTr("Suspicious above:")
            document: page.document
            key: "health.rate_warn"
            from: 1
            to: 30
            step: 0.5
            unit: qsTr("syllables per second")
        }

        Usdx.SettingSpinBox {
            Kirigami.FormData.label: qsTr("Racing above:")
            document: page.document
            key: "health.rate_bad"
            from: 1
            to: 30
            step: 0.5
            unit: qsTr("syllables per second")
        }

        Usdx.SettingSpinBox {
            Kirigami.FormData.label: qsTr("Suspicious when faster than neighbours by:")
            document: page.document
            key: "health.neighbour_factor_warn"
            from: 1
            to: 10
            step: 0.1
            unit: qsTr("times")
        }

        Usdx.SettingSpinBox {
            Kirigami.FormData.label: qsTr("Suspicious when vocals are heard less than:")
            document: page.document
            key: "health.coverage_warn"
            from: 0
            to: 100
            step: 1
            factor: 100
            unit: qsTr("% of the note time")
        }

        Usdx.SettingSpinBox {
            Kirigami.FormData.label: qsTr("Racing when vocals are heard less than:")
            document: page.document
            key: "health.coverage_bad"
            from: 0
            to: 100
            step: 1
            factor: 100
            unit: qsTr("% of the note time (0 turns it off)")
        }

        Usdx.SettingSpinBox {
            Kirigami.FormData.label: qsTr("Vocals count as heard above the noise floor by:")
            document: page.document
            key: "analysis.activity_floor_db"
            from: 1
            to: 40
            step: 1
            unit: qsTr("dB")
        }

        Kirigami.Separator {
            Kirigami.FormData.isSection: true
            Kirigami.FormData.label: qsTr("New songs")
        }

        Usdx.SettingSpinBox {
            Kirigami.FormData.label: qsTr("Warn when a lyrics line has more than:")
            document: page.document
            key: "lyrics_warn_syllables"
            from: 4
            to: 40
            step: 1
            unit: qsTr("syllables")
        }

        Kirigami.Separator {
            Kirigami.FormData.isSection: true
            Kirigami.FormData.label: qsTr("Saving")
        }

        QQC2.Label {
            Kirigami.FormData.label: qsTr("Backup:")
            Layout.maximumWidth: metrics.settingsComboWidth * 2
            wrapMode: Text.WordWrap
            text: qsTr("The first save of each session copies the song to \"<song>.txt.bak\" first.")
        }
    }

    Kirigami.PromptDialog {
        id: restoreDialog

        objectName: "restoreDefaultsDialog"
        title: qsTr("Restore defaults")
        subtitle: qsTr("Restore all settings to their defaults?")
        standardButtons: Kirigami.Dialog.NoButton
        customFooterActions: [
            Kirigami.Action {
                icon.name: "view-refresh"
                text: qsTr("Restore")
                onTriggered: {
                    restoreDialog.close();
                    page.document.restoreDefaultSettings();
                }
            },
            Kirigami.Action {
                icon.name: "dialog-cancel"
                text: qsTr("Cancel")
                onTriggered: restoreDialog.close()
            }
        ]
    }

    // The Measure tap latency dialog (UI_SPEC 5.7); its Use button stores
    // the latency, which the spin box above shows.
    Usdx.Calibration {
        id: calibration

        document: page.document
    }

    Usdx.CalibrationDialog {
        id: calibrationDialog

        objectName: "settingsCalibrationDialog"
        calibration: calibration
    }
}
