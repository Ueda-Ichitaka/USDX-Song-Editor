// About me: the New song page (UI_SPEC 4.13, task P10-06), pushed onto the
// page stack from the main menu, the toolbars' New button, the start
// screen and an audio file dropped on the start screen. It is the frame of
// the six steps: the header toolbar (Cancel, the lyrics step's own tools,
// "Step 3 of 6"), the step bar (done steps are links back), the step's
// body and the footer (the background job line, Back and Next; Next is
// enabled when the step is complete). The steps read and change the
// NewSong bridge, whose `revision` moves after every change; a binding
// tests `revision >= 0` in its condition to depend on it. Cancel and
// Esc ask the window to close the page, which asks with the Discard the
// new song? dialog while the page holds lyrics or taps. Steps 4 to 6 are
// task P10-07.

import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import io.github.ueda_ichitaka.UsdxSongEditor as Usdx

Kirigami.Page {
    id: page

    // The NewSong bridge, the song document (for the settings) and the
    // application window; Main.qml binds them.
    property Usdx.NewSong newSong
    property Usdx.SongDocument document
    property QtObject shell

    // The step names of the step bar.
    readonly property var stepNames: [qsTr("Audio"), qsTr("Song info"), qsTr("Lyrics"),
        qsTr("Timing"), qsTr("Tap"), qsTr("Create")]
    readonly property int step: page.newSong ? page.newSong.step : 0
    // The strong grid colour (UI_SPEC 2.3) of the rings and lines.
    readonly property color strongGrid: Kirigami.ColorUtils.linearInterpolation(
        Kirigami.Theme.backgroundColor, Kirigami.Theme.textColor, 0.20)

    objectName: "newSongPage"

    // dropFile fills the row a dropped file belongs to (step 1's rule).
    function dropFile(url: url): bool {
        return audioStep.dropFile(url);
    }
    title: qsTr("New song")
    padding: 0

    // Esc asks to close the page (UI_SPEC 5.8) while no dialog is open.
    Shortcut {
        sequence: "Esc"
        enabled: page.visible && !lyricsStep.dialogOpen && !audioStep.dialogOpen
        onActivated: page.shell && page.shell.requestNewSongCancel()
    }

    Usdx.Metrics {
        id: metrics
    }

    header: QQC2.ToolBar {
        RowLayout {
            anchors.fill: parent
            spacing: Kirigami.Units.smallSpacing

            QQC2.ToolButton {
                objectName: "newSongCancelButton"
                icon.name: "go-previous"
                text: qsTr("Cancel")
                display: QQC2.AbstractButton.TextBesideIcon
                onClicked: page.shell && page.shell.requestNewSongCancel()
            }

            // The lyrics step's own items (UI_SPEC 4.13 step 3).
            Kirigami.Separator {
                visible: page.step === 2
                Layout.fillHeight: true
                Layout.topMargin: Kirigami.Units.smallSpacing
                Layout.bottomMargin: Kirigami.Units.smallSpacing
            }

            QQC2.ToolButton {
                objectName: "loadLyricsButton"
                visible: page.step === 2
                icon.name: "document-open"
                text: qsTr("Load from file…")
                display: QQC2.AbstractButton.TextBesideIcon
                onClicked: lyricsStep.loadFromFile()
            }

            QQC2.ToolButton {
                objectName: "splitAgainButton"
                visible: page.step === 2
                icon.name: "view-refresh"
                text: qsTr("Split again")
                display: QQC2.AbstractButton.TextBesideIcon
                onClicked: lyricsStep.requestSplitAgain()
            }

            QQC2.Label {
                visible: page.step === 2
                text: qsTr("Rules")
                color: Kirigami.Theme.disabledTextColor
            }

            QQC2.ComboBox {
                id: rulesCombo

                objectName: "rulesCombo"
                visible: page.step === 2
                model: page.newSong ? JSON.parse(page.newSong.languagesJson).concat([qsTr("None")]) : []
                currentIndex: {
                    if (!page.newSong || page.newSong.revision < 0) {
                        return -1;
                    }
                    const index = page.newSong.rulesIndex();
                    return index < 0 ? rulesCombo.count - 1 : index;
                }
                onActivated: (index) => page.newSong.setRulesIndex(
                    index === rulesCombo.count - 1 ? -1 : index)
            }

            Item {
                Layout.fillWidth: true
            }

            QQC2.Label {
                objectName: "newSongStepLabel"
                text: qsTr("Step %1 of 6").arg(page.step + 1)
                font.pointSize: Kirigami.Theme.smallFont.pointSize
                color: Kirigami.Theme.disabledTextColor
                rightPadding: Kirigami.Units.smallSpacing
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // The step bar (UI_SPEC 4.13 "The page").
        Rectangle {
            objectName: "newSongStepBar"
            Layout.fillWidth: true
            implicitHeight: stepRow.implicitHeight + 2 * metrics.newSongBarPaddingVertical
            color: Kirigami.Theme.backgroundColor

            RowLayout {
                id: stepRow

                anchors.fill: parent
                anchors.leftMargin: metrics.newSongBarPaddingHorizontal
                anchors.rightMargin: metrics.newSongBarPaddingHorizontal
                anchors.topMargin: metrics.newSongBarPaddingVertical
                anchors.bottomMargin: metrics.newSongBarPaddingVertical
                spacing: metrics.newSongBarSpacing

                Repeater {
                    model: 6

                    delegate: RowLayout {
                        id: stepItem

                        required property int index
                        // 0 done, 1 current, 2 later.
                        readonly property int mark: page.newSong && page.newSong.revision >= 0
                            ? (page.newSong.stepMark(stepItem.index)) : 2

                        spacing: metrics.newSongBarSpacing
                        Layout.fillWidth: stepItem.index < 5

                        Rectangle {
                            implicitWidth: metrics.newSongStepCircle
                            implicitHeight: metrics.newSongStepCircle
                            radius: width / 2
                            color: stepItem.mark === 0 ? Kirigami.Theme.highlightColor : "transparent"
                            border.width: stepItem.mark === 0 ? 0 : 2
                            border.color: stepItem.mark === 1 ? Kirigami.Theme.highlightColor
                                                              : page.strongGrid

                            QQC2.Label {
                                anchors.centerIn: parent
                                text: stepItem.index + 1
                                font.pointSize: Kirigami.Theme.smallFont.pointSize
                                font.weight: Font.DemiBold
                                color: stepItem.mark === 0 ? Kirigami.Theme.highlightedTextColor
                                     : stepItem.mark === 1 ? Kirigami.Theme.highlightColor
                                     : Kirigami.Theme.disabledTextColor
                            }
                        }

                        QQC2.Label {
                            text: page.stepNames[stepItem.index]
                            font.weight: stepItem.mark === 1 ? Font.DemiBold : Font.Normal
                            color: stepItem.mark === 2 ? Kirigami.Theme.disabledTextColor
                                                       : Kirigami.Theme.textColor
                        }

                        // The flexible line to the next step.
                        Rectangle {
                            visible: stepItem.index < 5
                            Layout.fillWidth: true
                            Layout.leftMargin: metrics.newSongBarLineGap
                            Layout.rightMargin: metrics.newSongBarLineGap
                            implicitHeight: 2
                            color: stepItem.mark === 0 ? Kirigami.Theme.highlightColor
                                                       : page.strongGrid
                        }

                        // A done step is a link back to it.
                        HoverHandler {
                            enabled: stepItem.mark === 0
                            cursorShape: Qt.PointingHandCursor
                        }

                        TapHandler {
                            enabled: stepItem.mark === 0
                            onTapped: page.newSong.goTo(stepItem.index)
                        }
                    }
                }
            }

            Kirigami.Separator {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
            }
        }

        StackLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            currentIndex: page.step

            Usdx.NewSongAudioStep {
                id: audioStep

                newSong: page.newSong
                shell: page.shell
            }

            Usdx.NewSongInfoStep {
                newSong: page.newSong
                document: page.document
            }

            Usdx.NewSongLyricsStep {
                id: lyricsStep

                newSong: page.newSong
                document: page.document
            }

            // Steps 4 to 6 (task P10-07).
            Item {}

            Item {}

            Item {}
        }

        // The footer (UI_SPEC 4.13 "The page").
        Rectangle {
            objectName: "newSongFooter"
            Layout.fillWidth: true
            implicitHeight: footerRow.implicitHeight + 2 * metrics.newSongBarPaddingVertical
            color: Kirigami.Theme.backgroundColor

            Kirigami.Separator {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
            }

            RowLayout {
                id: footerRow

                anchors.fill: parent
                anchors.leftMargin: metrics.newSongBarPaddingHorizontal
                anchors.rightMargin: metrics.newSongBarPaddingHorizontal
                anchors.topMargin: metrics.newSongBarPaddingVertical
                anchors.bottomMargin: metrics.newSongBarPaddingVertical

                QQC2.Label {
                    objectName: "newSongJobLine"
                    Layout.fillWidth: true
                    text: page.newSong ? page.newSong.jobLine : ""
                    elide: Text.ElideRight
                    font.pointSize: Kirigami.Theme.smallFont.pointSize
                    color: Kirigami.Theme.disabledTextColor
                }

                QQC2.Button {
                    objectName: "newSongBackButton"
                    icon.name: "go-previous"
                    text: qsTr("Back")
                    enabled: page.step > 0
                    onClicked: page.newSong.goBack()
                }

                QQC2.Button {
                    objectName: "newSongNextButton"
                    highlighted: true
                    text: page.step === 5 ? qsTr("Create song") : qsTr("Next")
                    icon.name: page.step === 5 ? "dialog-ok-apply" : ""
                    enabled: page.newSong && page.newSong.revision >= 0
                             ? (page.newSong.complete(page.step)) : false
                    onClicked: page.newSong.goNext()
                }
            }
        }
    }
}
