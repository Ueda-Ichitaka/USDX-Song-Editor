// About me: step 6 "Create" of the New song page (UI_SPEC 4.13, task
// P10-07): three cards from the NewSong bridge's summary. "Song": the
// name, the language, lines, notes and the tapped span, #BPM with one
// beat's length and #GAP from the first tap. "Pitch": where the pitch
// comes from and, once the detection is done, a 10 px bar split into the
// notes with a detected pitch (positive colour) and the borrowed ones
// (neutral colour) with a row for each; while it runs, the waiting line.
// "Files": the new folder and the file counts with their size. A failed
// Create shows its Error message at the top until the next try; the
// page's footer holds Create song.

import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard
import io.github.ueda_ichitaka.UsdxSongEditor as Usdx

QQC2.ScrollView {
    id: step

    // The NewSong bridge.
    property Usdx.NewSong newSong

    // The summary, parsed from the bridge's JSON; null while incomplete.
    readonly property var summary: step.newSong && step.newSong.revision >= 0
        ? JSON.parse(step.newSong.createJson()) : null
    readonly property var pitch: step.summary ? step.summary.pitch : null

    objectName: "newSongCreateStep"
    contentWidth: step.availableWidth

    // A label with a value under it, one of the two song card columns.
    component Fact: ColumnLayout {
        id: fact

        required property string label
        required property string value

        Layout.fillWidth: true
        Layout.preferredWidth: 1
        spacing: Kirigami.Units.smallSpacing

        QQC2.Label {
            text: fact.label
            font.pointSize: Kirigami.Theme.smallFont.pointSize
            color: Kirigami.Theme.disabledTextColor
        }

        QQC2.Label {
            Layout.fillWidth: true
            text: fact.value
            wrapMode: Text.WordWrap
        }
    }

    // A legend row of the pitch card: a swatch and its text.
    component ShareRow: RowLayout {
        id: share

        required property color swatch
        required property string text

        Layout.fillWidth: true
        spacing: Kirigami.Units.smallSpacing

        Rectangle {
            Layout.alignment: Qt.AlignTop
            Layout.topMargin: 4
            implicitWidth: metrics.newSongSwatchWidth
            implicitHeight: metrics.newSongSwatchHeight
            radius: 2
            color: share.swatch
        }

        QQC2.Label {
            id: shareLabel

            Layout.fillWidth: true
            text: share.text
            wrapMode: Text.WordWrap
            font.pointSize: Kirigami.Theme.smallFont.pointSize
        }
    }

    Usdx.Metrics {
        id: metrics
    }

    ColumnLayout {
        width: step.availableWidth
        spacing: 0

        Kirigami.InlineMessage {
            objectName: "createErrorMessage"
            Layout.fillWidth: true
            Layout.margins: Kirigami.Units.largeSpacing
            type: Kirigami.MessageType.Error
            text: step.summary ? step.summary.error : ""
            visible: step.summary !== null && step.summary.error.length > 0
        }

        FormCard.FormHeader {
            title: qsTr("Song")
        }

        FormCard.FormCard {
            FormCard.AbstractFormDelegate {
                background: null
                contentItem: ColumnLayout {
                    spacing: Kirigami.Units.smallSpacing

                    QQC2.Label {
                        objectName: "createSongName"
                        Layout.fillWidth: true
                        text: step.summary ? step.summary.name : ""
                        font.weight: Font.DemiBold
                        elide: Text.ElideRight
                    }

                    QQC2.Label {
                        objectName: "createSongInfo"
                        Layout.fillWidth: true
                        text: step.summary ? step.summary.info : ""
                        wrapMode: Text.WordWrap
                        font.pointSize: Kirigami.Theme.smallFont.pointSize
                        color: Kirigami.Theme.disabledTextColor
                    }
                }
            }

            FormCard.FormDelegateSeparator {}

            FormCard.AbstractFormDelegate {
                background: null
                contentItem: RowLayout {
                    spacing: Kirigami.Units.gridUnit

                    Fact {
                        label: "#BPM"
                        value: step.summary ? step.summary.bpm : ""
                    }

                    Fact {
                        label: "#GAP"
                        value: step.summary ? step.summary.gap : ""
                    }
                }
            }
        }

        FormCard.FormHeader {
            title: qsTr("Pitch")
        }

        FormCard.FormCard {
            FormCard.AbstractFormDelegate {
                background: null
                contentItem: ColumnLayout {
                    spacing: Kirigami.Units.smallSpacing

                    QQC2.Label {
                        objectName: "createPitchSource"
                        Layout.fillWidth: true
                        text: step.summary ? step.summary.pitchSource : ""
                    }

                    QQC2.Label {
                        objectName: "createPitchWaiting"
                        Layout.fillWidth: true
                        visible: step.summary !== null && step.summary.waiting.length > 0
                        text: step.summary ? step.summary.waiting : ""
                        font.pointSize: Kirigami.Theme.smallFont.pointSize
                        color: Kirigami.Theme.disabledTextColor
                    }

                    // The share bar: detected, then borrowed.
                    Item {
                        id: shareBar

                        readonly property int total: step.pitch
                            ? step.pitch.detected + step.pitch.borrowed : 0

                        objectName: "createShareBar"
                        visible: step.pitch !== null && shareBar.total > 0
                        Layout.fillWidth: true
                        implicitHeight: metrics.newSongShareBarHeight

                        Rectangle {
                            anchors.fill: parent
                            radius: height / 2
                            color: Kirigami.Theme.neutralTextColor
                        }

                        Rectangle {
                            width: shareBar.total > 0
                                   ? parent.width * step.pitch.detected / shareBar.total : 0
                            height: parent.height
                            radius: height / 2
                            color: Kirigami.Theme.positiveTextColor
                        }
                    }

                    ShareRow {
                        visible: step.pitch !== null && step.pitch.detected > 0
                        swatch: Kirigami.Theme.positiveTextColor
                        text: step.pitch ? step.pitch.detectedText : ""
                    }

                    ShareRow {
                        visible: step.pitch !== null && step.pitch.borrowed > 0
                        swatch: Kirigami.Theme.neutralTextColor
                        text: step.pitch ? step.pitch.borrowedText : ""
                    }
                }
            }
        }

        FormCard.FormHeader {
            title: qsTr("Files")
        }

        FormCard.FormCard {
            FormCard.AbstractFormDelegate {
                background: null
                contentItem: ColumnLayout {
                    spacing: Kirigami.Units.smallSpacing

                    QQC2.Label {
                        objectName: "createFolder"
                        Layout.fillWidth: true
                        text: step.summary ? step.summary.folder : ""
                        font.family: Kirigami.Theme.fixedWidthFont.family
                        elide: Text.ElideMiddle
                    }

                    QQC2.Label {
                        objectName: "createFiles"
                        Layout.fillWidth: true
                        text: step.summary ? step.summary.files : ""
                        wrapMode: Text.WordWrap
                        font.pointSize: Kirigami.Theme.smallFont.pointSize
                        color: Kirigami.Theme.disabledTextColor
                    }
                }
            }
        }
    }
}
