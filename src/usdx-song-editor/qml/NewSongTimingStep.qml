// About me: step 4 "Timing" of the New song page (UI_SPEC 4.13, task
// P10-07). The "Tempo" card shows the detected tempo in 20 pt with "Play
// with clicks" and "Tap tempo", the half / detected / double buttons with
// the typed field, the description line and the 60 px strip: the song
// audio's first 10 s from the first beat with a tick per beat (every
// fourth full height) and time labels. While the tempo is detected a
// LoadingPlaceholder with its progress replaces the card; without a tempo
// the card says so and Tap tempo or the typed field set one. The "Note
// grid" card picks how finely the taps snap and names the #BPM written;
// the #GAP row says the next step sets it. Space during Tap tempo goes to
// the bridge with the settings' latency; Esc stops it (the page asks
// `stopTapTempo`).

import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard
import io.github.ueda_ichitaka.UsdxSongEditor as Usdx

QQC2.ScrollView {
    id: step

    // The NewSong bridge and the song document (for the latency).
    property Usdx.NewSong newSong
    property Usdx.SongDocument document

    // The strip's peak columns: one per 2 px of its width.
    readonly property int columns: Math.max(1, Math.floor(stripArea.width / 2))
    // The step's state, parsed from the bridge's JSON.
    readonly property var timing: step.newSong && step.newSong.revision >= 0
        ? (JSON.parse(step.newSong.timingJson(step.columns))) : null
    readonly property bool detecting: step.timing !== null
        && (step.timing.job === "idle" || step.timing.job === "running")
    readonly property bool hasTempo: step.timing !== null && step.timing.tempo.length > 0
    // The key latency of the settings in milliseconds.
    readonly property real latencyMs: step.document
        && step.document.settingValues.latency_ms !== undefined
        ? step.document.settingValues.latency_ms : 0

    objectName: "newSongTimingStep"
    contentWidth: step.availableWidth

    // Space presses during Tap tempo; auto-repeat presses are ignored.
    Keys.onPressed: (event) => {
        if (event.key === Qt.Key_Space && step.timing && step.timing.tapping) {
            if (!event.isAutoRepeat) {
                step.newSong.tapTempoPress(step.latencyMs);
            }
            event.accepted = true;
        }
    }

    Usdx.Metrics {
        id: metrics
    }

    ColumnLayout {
        width: step.availableWidth
        spacing: 0

        FormCard.FormHeader {
            title: qsTr("Tempo")
        }

        FormCard.FormCard {
            FormCard.AbstractFormDelegate {
                background: null
                contentItem: Item {
                    implicitHeight: step.detecting ? loading.implicitHeight + 2 * Kirigami.Units.gridUnit
                                                   : tempoColumn.implicitHeight

                    Kirigami.LoadingPlaceholder {
                        id: loading

                        objectName: "tempoLoading"
                        visible: step.detecting
                        anchors.centerIn: parent
                        width: parent.width
                        text: qsTr("Detecting the tempo…")
                        determinate: true
                        progressBar.value: step.timing ? step.timing.progress : 0
                    }

                    ColumnLayout {
                        id: tempoColumn

                        visible: !step.detecting
                        width: parent.width
                        spacing: Kirigami.Units.smallSpacing

                        QQC2.Label {
                            objectName: "detectedTempoLabel"
                            text: step.timing && step.timing.job === "none"
                                  ? qsTr("No tempo found in the song audio.") : qsTr("Detected tempo")
                            color: step.timing && step.timing.job === "none"
                                   ? Kirigami.Theme.disabledTextColor : Kirigami.Theme.textColor
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: Kirigami.Units.smallSpacing

                            QQC2.Label {
                                objectName: "tempoValue"
                                visible: step.hasTempo
                                text: step.timing ? step.timing.tempo : ""
                                font.pointSize: metrics.newSongTempoPointSize
                                font.weight: Font.DemiBold
                            }

                            QQC2.Label {
                                visible: step.hasTempo
                                Layout.alignment: Qt.AlignBaseline
                                text: qsTr("beats per minute")
                            }

                            Item {
                                Layout.fillWidth: true
                            }

                            QQC2.Button {
                                objectName: "playClicksButton"
                                icon.name: "media-playback-start"
                                text: qsTr("Play with clicks")
                                checkable: true
                                checked: step.newSong && step.newSong.clicksPlaying
                                enabled: step.hasTempo
                                focusPolicy: Qt.NoFocus
                                onClicked: {
                                    step.newSong.playClicks(!step.newSong.clicksPlaying);
                                    step.forceActiveFocus();
                                }
                            }

                            QQC2.Button {
                                objectName: "tapTempoButton"
                                icon.name: "input-keyboard"
                                text: qsTr("Tap tempo")
                                checkable: true
                                checked: step.timing !== null && step.timing.tapping
                                focusPolicy: Qt.NoFocus
                                onClicked: {
                                    if (step.timing.tapping) {
                                        step.newSong.stopTapTempo();
                                    } else {
                                        step.newSong.startTapTempo();
                                    }
                                    step.forceActiveFocus();
                                }
                            }
                        }

                        RowLayout {
                            spacing: Kirigami.Units.smallSpacing

                            QQC2.Label {
                                text: qsTr("Half or double:")
                                font.pointSize: Kirigami.Theme.smallFont.pointSize
                                color: Kirigami.Theme.disabledTextColor
                            }

                            RowLayout {
                                spacing: 0

                                Repeater {
                                    model: 3

                                    QQC2.Button {
                                        required property int index

                                        objectName: "tempoChoice" + index
                                        implicitWidth: Kirigami.Units.gridUnit * 3.5
                                        text: step.timing && step.timing.choiceTexts.length === 3
                                              ? step.timing.choiceTexts[index] : ""
                                        enabled: step.timing !== null && step.timing.choices.length === 3
                                        checkable: true
                                        checked: step.timing !== null && step.timing.chosen === index
                                        focusPolicy: Qt.NoFocus
                                        onClicked: {
                                            step.newSong.chooseTempo(step.timing.choices[index]);
                                            checked = Qt.binding(() => step.timing !== null
                                                                 && step.timing.chosen === index);
                                        }
                                    }
                                }
                            }

                            QQC2.Label {
                                text: qsTr("or type")
                                font.pointSize: Kirigami.Theme.smallFont.pointSize
                                color: Kirigami.Theme.disabledTextColor
                            }

                            QQC2.TextField {
                                id: typedField

                                objectName: "typedTempoField"
                                implicitWidth: Kirigami.Units.gridUnit * 5
                                text: step.timing ? step.timing.tempo : ""
                                onEditingFinished: {
                                    if (!step.newSong.typeTempo(typedField.text)) {
                                        typedField.text = Qt.binding(() => step.timing ? step.timing.tempo : "");
                                    }
                                }
                            }
                        }

                        QQC2.Label {
                            objectName: "tempoDescription"
                            Layout.fillWidth: true
                            text: step.timing ? step.timing.description : ""
                            wrapMode: Text.WordWrap
                            font.pointSize: Kirigami.Theme.smallFont.pointSize
                            color: Kirigami.Theme.disabledTextColor
                        }

                        // The strip: the waveform of 10 s from the first
                        // beat, a tick per beat, labels every 2 s.
                        Item {
                            id: stripArea

                            objectName: "tempoStrip"
                            Layout.fillWidth: true
                            implicitHeight: metrics.newSongStripHeight

                            Repeater {
                                model: step.timing ? step.timing.peaks : []

                                Rectangle {
                                    required property real modelData
                                    required property int index

                                    readonly property real columnWidth: stripArea.width
                                        / Math.max(1, step.timing.peaks.length)

                                    x: index * columnWidth
                                    width: Math.max(1, columnWidth - 0.5)
                                    height: Math.max(1, modelData * stripArea.height)
                                    y: (stripArea.height - height) / 2
                                    color: Qt.alpha(Kirigami.Theme.highlightColor, 0.5)
                                }
                            }

                            Repeater {
                                model: step.timing ? step.timing.ticks : []

                                Rectangle {
                                    required property var modelData

                                    x: modelData.x * stripArea.width
                                    width: metrics.newSongTickWidth
                                    height: modelData.full ? stripArea.height : stripArea.height / 2
                                    y: (stripArea.height - height) / 2
                                    color: modelData.full ? Kirigami.Theme.textColor
                                                          : Kirigami.Theme.disabledTextColor
                                }
                            }
                        }

                        Item {
                            Layout.fillWidth: true
                            implicitHeight: labelMetrics.height

                            Repeater {
                                model: step.timing ? step.timing.labels : []

                                QQC2.Label {
                                    required property var modelData

                                    visible: x + width <= parent.width
                                    x: modelData.x * parent.width
                                    text: modelData.text
                                    font.pointSize: Kirigami.Theme.smallFont.pointSize
                                    color: Kirigami.Theme.disabledTextColor
                                }
                            }

                            TextMetrics {
                                id: labelMetrics

                                font.pointSize: Kirigami.Theme.smallFont.pointSize
                                text: "0:00.0"
                            }
                        }
                    }
                }
            }
        }

        FormCard.FormHeader {
            title: qsTr("Note grid")
        }

        FormCard.FormCard {
            FormCard.AbstractFormDelegate {
                background: null
                contentItem: ColumnLayout {
                    spacing: Kirigami.Units.smallSpacing

                    QQC2.Label {
                        text: qsTr("How finely the tapped notes snap")
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 0

                        Repeater {
                            model: 3

                            QQC2.Button {
                                required property int index

                                objectName: "gridButton" + index
                                Layout.fillWidth: index === 2
                                text: step.timing ? step.timing.grids[index] : ""
                                checkable: true
                                checked: step.timing !== null && step.timing.grid === index
                                focusPolicy: Qt.NoFocus
                                onClicked: {
                                    step.newSong.setGrid(index);
                                    checked = Qt.binding(() => step.timing !== null
                                                         && step.timing.grid === index);
                                }
                            }
                        }
                    }

                    QQC2.Label {
                        objectName: "gridText"
                        Layout.fillWidth: true
                        text: step.timing ? step.timing.gridText : ""
                        wrapMode: Text.WordWrap
                        font.pointSize: Kirigami.Theme.smallFont.pointSize
                        color: Kirigami.Theme.disabledTextColor
                    }
                }
            }

            FormCard.FormDelegateSeparator {}

            FormCard.FormTextDelegate {
                text: "#GAP"
                description: qsTr("Set from the first tapped syllable in the next step.")
            }
        }
    }
}
