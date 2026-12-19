// About me: step 3 "Lyrics" of the New song page (UI_SPEC 4.13, task
// P10-06). Left: the lyrics in a fixed-width text field whose "|" the C++
// split highlighter draws bold in the highlight colour, with the help line
// under it. Right (360 px): "NOTES TO TAP · n LINES · n SYLLABLES" and the
// preview, one row per sung line with its number, its syllables as note
// chips (1 px apart inside a word, 6 px between words; a held "~" in the
// freestyle colour) and its count; the row under the text cursor is
// tinted. Under the preview the notice of dropped taps and the warning of
// the first line above the settings' syllable limit. Every edit goes to
// the NewSong bridge, which splits arriving text (a paste into the empty
// field) with the Rules language; Load from file and Split again (both
// asking first when they replace something) live in the page's toolbar
// and call loadFromFile and requestSplitAgain.

import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Dialogs as FileDialogs
import QtQuick.Layouts
import QtCore
import org.kde.kirigami as Kirigami
import io.github.ueda_ichitaka.UsdxSongEditor as Usdx

Item {
    id: step

    // The NewSong bridge and the song document (for the syllable limit).
    property Usdx.NewSong newSong
    property Usdx.SongDocument document

    // True while one of the step's dialogs is open (Esc belongs to it).
    readonly property bool dialogOpen: replaceDialog.visible || splitDialog.visible
                                       || fileDialog.visible
    // The settings' syllable limit (UI_SPEC 4.10).
    readonly property int syllableLimit: step.document
        && step.document.settingValues.lyrics_warn_syllables !== undefined
        ? step.document.settingValues.lyrics_warn_syllables : 12
    // The preview rows, parsed from the bridge's JSON.
    readonly property var preview: step.newSong && step.newSong.revision >= 0
        ? (JSON.parse(step.newSong.previewJson(lyricsArea.cursorPosition)))
        : []
    // The notice of dropped taps and the long line warning, empty for none.
    readonly property string droppedText: step.newSong && step.newSong.revision >= 0
        ? (step.newSong.droppedText()) : ""
    readonly property string longLineText: step.newSong && step.newSong.revision >= 0
        ? (step.newSong.longLineText(step.syllableLimit)) : ""
    // True while the text field's text is set from the bridge.
    property bool syncing: false

    objectName: "newSongLyricsStep"

    // showText puts the bridge's text into the field, keeping the cursor
    // where it was relative to the end when `toEnd` is false.
    function showText(text: string, toEnd: bool) {
        if (lyricsArea.text === text) {
            return;
        }
        const fromEnd = lyricsArea.text.length - lyricsArea.cursorPosition;
        step.syncing = true;
        lyricsArea.text = text;
        lyricsArea.cursorPosition = toEnd ? text.length : Math.max(0, text.length - fromEnd);
        step.syncing = false;
    }

    // loadFromFile asks first when the text is not empty.
    function loadFromFile() {
        if (step.newSong.lyrics.trim().length > 0) {
            replaceDialog.open();
        } else {
            step.openFileDialog();
        }
    }

    function openFileDialog() {
        if (fileDialog.currentFolder.toString().length === 0) {
            fileDialog.currentFolder = StandardPaths.writableLocation(StandardPaths.HomeLocation);
        }
        fileDialog.open();
    }

    // requestSplitAgain asks first when the text has splits.
    function requestSplitAgain() {
        if (step.newSong.needsSplitConfirmation()) {
            splitDialog.open();
        } else {
            step.showText(step.newSong.splitAgain(), false);
        }
    }

    // A small upper-case section label.
    component SectionLabel: QQC2.Label {
        font.pointSize: Kirigami.Theme.smallFont.pointSize
        font.bold: true
        font.capitalization: Font.AllUppercase
        font.letterSpacing: 0.5
        color: Kirigami.Theme.disabledTextColor
    }

    // A new draft (reset) empties the field.
    Connections {
        target: step.newSong
        function onLyricsChanged() {
            step.showText(step.newSong.lyrics, false);
        }
    }

    Usdx.Metrics {
        id: metrics
    }

    Usdx.Palette {
        id: appPalette
    }

    RowLayout {
        anchors.fill: parent
        spacing: 0

        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.margins: Kirigami.Units.largeSpacing
            spacing: Kirigami.Units.smallSpacing

            SectionLabel {
                text: qsTr("Lyrics, one line per sung phrase")
            }

            QQC2.ScrollView {
                Layout.fillWidth: true
                Layout.fillHeight: true

                QQC2.TextArea {
                    id: lyricsArea

                    objectName: "lyricsArea"
                    font.family: Kirigami.Theme.fixedWidthFont.family
                    wrapMode: TextEdit.NoWrap
                    Component.onCompleted: step.newSong.highlightSplits(
                        lyricsArea.textDocument, Kirigami.Theme.highlightColor)
                    onTextChanged: {
                        if (step.syncing || !step.newSong) {
                            return;
                        }
                        const shown = step.newSong.editLyrics(lyricsArea.text);
                        step.showText(shown, true);
                    }
                }
            }

            QQC2.Label {
                Layout.fillWidth: true
                text: qsTr("| splits a word into syllables: type one to split, delete one to join. A ~ after a word holds its vowel on one more note. Empty lines are skipped.")
                wrapMode: Text.WordWrap
                font.pointSize: Kirigami.Theme.smallFont.pointSize
                color: Kirigami.Theme.disabledTextColor
            }
        }

        Kirigami.Separator {
            Layout.fillHeight: true
        }

        ColumnLayout {
            Layout.preferredWidth: metrics.newSongPreviewWidth
            Layout.maximumWidth: metrics.newSongPreviewWidth
            Layout.fillHeight: true
            Layout.margins: Kirigami.Units.largeSpacing
            spacing: Kirigami.Units.smallSpacing

            SectionLabel {
                objectName: "lyricsCountsLabel"
                text: step.newSong && step.newSong.revision >= 0 ? (step.newSong.countsLabel()) : ""
            }

            ListView {
                id: previewList

                objectName: "lyricsPreview"
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                model: step.preview

                delegate: Rectangle {
                    id: previewRow

                    required property var modelData

                    width: ListView.view.width
                    implicitHeight: rowLayout.implicitHeight + 2 * Kirigami.Units.smallSpacing
                    color: previewRow.modelData.current
                           ? Qt.alpha(Kirigami.Theme.highlightColor, 0.15) : "transparent"

                    RowLayout {
                        id: rowLayout

                        anchors.fill: parent
                        anchors.leftMargin: Kirigami.Units.smallSpacing
                        anchors.rightMargin: Kirigami.Units.smallSpacing
                        spacing: Kirigami.Units.smallSpacing

                        QQC2.Label {
                            Layout.preferredWidth: metrics.newSongLineNumberWidth
                            Layout.alignment: Qt.AlignTop
                            horizontalAlignment: Text.AlignRight
                            text: previewRow.modelData.number
                            font.pointSize: Kirigami.Theme.smallFont.pointSize
                            color: Kirigami.Theme.disabledTextColor
                        }

                        Flow {
                            Layout.fillWidth: true
                            spacing: 0

                            Repeater {
                                model: previewRow.modelData.syllables

                                delegate: Item {
                                    id: chipCell

                                    required property var modelData

                                    width: chip.width + (chipCell.modelData.wordEnd
                                                         ? metrics.newSongWordGap
                                                         : metrics.newSongSyllableGap)
                                    height: chip.height + metrics.newSongSyllableGap * 2

                                    Rectangle {
                                        id: chip

                                        y: metrics.newSongSyllableGap
                                        width: chipText.implicitWidth + 2 * metrics.chipPaddingHorizontal
                                        height: chipText.implicitHeight
                                        radius: metrics.chipRadius
                                        color: chipCell.modelData.held ? appPalette.noteFreestyle
                                                                       : appPalette.noteNormal

                                        QQC2.Label {
                                            id: chipText

                                            anchors.centerIn: parent
                                            text: chipCell.modelData.text
                                            font.pointSize: Kirigami.Theme.smallFont.pointSize
                                            font.bold: true
                                            color: appPalette.chipText
                                        }
                                    }
                                }
                            }
                        }

                        QQC2.Label {
                            Layout.alignment: Qt.AlignTop
                            text: previewRow.modelData.count
                            font.pointSize: Kirigami.Theme.smallFont.pointSize
                            color: Kirigami.Theme.disabledTextColor
                        }
                    }

                    Kirigami.Separator {
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        opacity: 0.5
                    }
                }
            }

            Kirigami.InlineMessage {
                objectName: "droppedTapsMessage"
                Layout.fillWidth: true
                type: Kirigami.MessageType.Information
                text: step.droppedText
                visible: step.droppedText.length > 0
            }

            Kirigami.InlineMessage {
                objectName: "longLineMessage"
                Layout.fillWidth: true
                type: Kirigami.MessageType.Warning
                text: step.longLineText
                visible: step.longLineText.length > 0
            }
        }
    }

    FileDialogs.FileDialog {
        id: fileDialog

        title: qsTr("Load lyrics")
        nameFilters: [qsTr("Text files (*.txt)"), qsTr("All files (*)")]
        fileMode: FileDialogs.FileDialog.OpenFile
        onAccepted: {
            if (step.newSong.loadLyrics(selectedFile)) {
                step.showText(step.newSong.lyrics, true);
            }
        }
    }

    Kirigami.PromptDialog {
        id: replaceDialog

        objectName: "replaceLyricsDialog"
        dialogType: Kirigami.PromptDialog.Warning
        title: qsTr("Replace the lyrics?")
        standardButtons: Kirigami.Dialog.NoButton
        customFooterActions: [
            Kirigami.Action {
                text: qsTr("Replace")
                onTriggered: {
                    replaceDialog.close();
                    step.openFileDialog();
                }
            },
            Kirigami.Action {
                text: qsTr("Cancel")
                onTriggered: replaceDialog.close()
            }
        ]
    }

    Kirigami.PromptDialog {
        id: splitDialog

        objectName: "splitAgainDialog"
        dialogType: Kirigami.PromptDialog.Warning
        title: qsTr("Split all words again?")
        subtitle: qsTr("Your own splits are replaced.")
        standardButtons: Kirigami.Dialog.NoButton
        customFooterActions: [
            Kirigami.Action {
                text: qsTr("Split")
                onTriggered: {
                    splitDialog.close();
                    step.showText(step.newSong.splitAgain(), false);
                }
            },
            Kirigami.Action {
                text: qsTr("Cancel")
                onTriggered: splitDialog.close()
            }
        ]
    }
}
