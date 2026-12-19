// About me: step 2 "Song info" of the New song page (UI_SPEC 4.13, task
// P10-06). The "Song" card holds #ARTIST and #TITLE (required; filled from
// the audio file's tags or name until typed), #LANGUAGE (an editable combo
// of the languages with hyphenation rules; it presets the lyrics' Rules)
// with #YEAR, and #GENRE with #CREATOR, two fields per row. The "Song
// folder" card holds the songs folder (a folder dialog; it starts empty
// for every new song) and the preview of the new folder and its files,
// each marked "new" or "copied", with the error line of a name clash or a
// taken folder. Every keystroke goes to the NewSong bridge, so the preview
// follows it.

import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Dialogs as FileDialogs
import QtQuick.Layouts
import QtCore
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard
import io.github.ueda_ichitaka.UsdxSongEditor as Usdx

QQC2.ScrollView {
    id: step

    // The NewSong bridge and the song document.
    property Usdx.NewSong newSong
    property Usdx.SongDocument document

    // The folder preview, parsed from the bridge's JSON.
    readonly property var plan: step.newSong && step.newSong.revision >= 0
        ? (JSON.parse(step.newSong.planJson())) : null

    objectName: "newSongInfoStep"
    contentWidth: step.availableWidth

    // fieldText reads a song information field (0 artist .. 5 creator).
    function fieldText(field: int): string {
        return step.newSong && step.newSong.revision >= 0 ? (step.newSong.field(field)) : "";
    }

    // One labelled text field of a pair.
    component InfoField: ColumnLayout {
        id: info

        required property int field
        required property string label
        property string placeholder: qsTr("empty")

        Layout.fillWidth: true
        Layout.preferredWidth: 1
        spacing: Kirigami.Units.smallSpacing

        QQC2.Label {
            text: info.label
        }

        QQC2.TextField {
            objectName: "infoField" + info.field
            Layout.fillWidth: true
            text: step.fieldText(info.field)
            placeholderText: info.placeholder
            onTextEdited: step.newSong.setField(info.field, text)
        }
    }

    // A form row with two fields side by side and a description under them.
    component PairRow: FormCard.AbstractFormDelegate {
        id: pair

        default property alias fields: pairRow.data
        property string description

        background: null
        contentItem: ColumnLayout {
            spacing: Kirigami.Units.smallSpacing

            RowLayout {
                id: pairRow

                Layout.fillWidth: true
                spacing: Kirigami.Units.gridUnit
            }

            QQC2.Label {
                Layout.fillWidth: true
                visible: pair.description.length > 0
                text: pair.description
                wrapMode: Text.WordWrap
                font.pointSize: Kirigami.Theme.smallFont.pointSize
                color: Kirigami.Theme.disabledTextColor
            }
        }
    }

    ColumnLayout {
        width: step.availableWidth
        spacing: 0

        FormCard.FormHeader {
            title: qsTr("Song")
        }

        FormCard.FormCard {
            PairRow {
                description: qsTr("Filled from the audio file's tags")

                InfoField {
                    field: 0
                    label: "#ARTIST"
                    placeholder: qsTr("required")
                }

                InfoField {
                    field: 1
                    label: "#TITLE"
                    placeholder: qsTr("required")
                }
            }

            FormCard.FormDelegateSeparator {}

            PairRow {
                description: qsTr("The language picks the syllable rules for the lyrics")

                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    spacing: Kirigami.Units.smallSpacing

                    QQC2.Label {
                        text: "#LANGUAGE"
                    }

                    QQC2.ComboBox {
                        id: languageCombo

                        objectName: "infoField2"
                        Layout.fillWidth: true
                        editable: true
                        model: step.newSong ? JSON.parse(step.newSong.languagesJson) : []
                        editText: step.fieldText(2)
                        // Only the user's typing stores the text; the binding
                        // above also changes it.
                        onEditTextChanged: {
                            if (languageCombo.activeFocus && editText !== step.fieldText(2)) {
                                step.newSong.setField(2, editText);
                            }
                        }
                        onActivated: (index) => step.newSong.setField(2, languageCombo.textAt(index))
                    }
                }

                InfoField {
                    field: 3
                    label: "#YEAR"
                }
            }

            FormCard.FormDelegateSeparator {}

            PairRow {
                InfoField {
                    field: 4
                    label: "#GENRE"
                }

                InfoField {
                    field: 5
                    label: "#CREATOR"
                }
            }
        }

        FormCard.FormHeader {
            title: qsTr("Song folder")
        }

        FormCard.FormCard {
            FormCard.FormTextFieldDelegate {
                objectName: "songsFolderField"
                label: qsTr("Songs folder")
                readOnly: true
                text: step.newSong && step.newSong.revision >= 0 ? (step.newSong.songsFolderText()) : ""
                description: qsTr("Chosen for each new song; starts empty")
                trailing: [
                    QQC2.Button {
                        objectName: "songsFolderBrowse"
                        icon.name: "document-open"
                        text: qsTr("Browse…")
                        onClicked: {
                            if (folderDialog.currentFolder.toString().length === 0) {
                                folderDialog.currentFolder = StandardPaths.writableLocation(
                                    StandardPaths.HomeLocation);
                            }
                            folderDialog.open();
                        }
                    }
                ]
            }

            FormCard.FormDelegateSeparator {}

            FormCard.AbstractFormDelegate {
                background: null
                contentItem: ColumnLayout {
                    spacing: Kirigami.Units.smallSpacing

                    QQC2.Label {
                        text: qsTr("The new folder and its files")
                    }

                    // The fixed-width listing of the folder and its files.
                    Rectangle {
                        objectName: "newFolderPreview"
                        Layout.fillWidth: true
                        implicitHeight: listing.implicitHeight + 2 * Kirigami.Units.smallSpacing
                        color: Kirigami.Theme.backgroundColor
                        border.width: 1
                        border.color: Kirigami.ColorUtils.linearInterpolation(
                            Kirigami.Theme.backgroundColor, Kirigami.Theme.textColor, 0.20)
                        radius: Kirigami.Units.cornerRadius

                        Kirigami.Theme.colorSet: Kirigami.Theme.View
                        Kirigami.Theme.inherit: false

                        GridLayout {
                            id: listing

                            anchors.fill: parent
                            anchors.margins: Kirigami.Units.smallSpacing * 2
                            columns: 2
                            columnSpacing: Kirigami.Units.gridUnit * 2
                            rowSpacing: 0

                            QQC2.Label {
                                Layout.columnSpan: 2
                                visible: step.plan !== null && step.plan.folder.length > 0
                                textFormat: Text.StyledText
                                font.family: Kirigami.Theme.fixedWidthFont.family
                                text: step.plan
                                    ? "<font color=\"" + Kirigami.Theme.disabledTextColor + "\">"
                                      + step.escaped(step.plan.parent) + "</font>"
                                      + step.escaped(step.plan.folder)
                                    : ""
                            }

                            Repeater {
                                model: step.plan ? step.plan.files : []

                                delegate: QQC2.Label {
                                    required property var modelData
                                    required property int index

                                    Layout.row: index + 1
                                    Layout.column: 0
                                    font.family: Kirigami.Theme.fixedWidthFont.family
                                    text: "  " + modelData.name
                                }
                            }

                            Repeater {
                                model: step.plan ? step.plan.files : []

                                delegate: QQC2.Label {
                                    required property var modelData
                                    required property int index

                                    Layout.row: index + 1
                                    Layout.column: 1
                                    font.family: Kirigami.Theme.fixedWidthFont.family
                                    color: Kirigami.Theme.disabledTextColor
                                    text: modelData.isNew ? qsTr("new") : qsTr("copied")
                                }
                            }
                        }
                    }

                    QQC2.Label {
                        objectName: "newFolderError"
                        Layout.fillWidth: true
                        visible: step.plan !== null && step.plan.error.length > 0
                        text: step.plan ? step.plan.error : ""
                        wrapMode: Text.WordWrap
                        color: Kirigami.Theme.negativeTextColor
                    }
                }
            }
        }
    }

    // escaped makes a text safe inside the styled listing.
    function escaped(text: string): string {
        return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
    }

    FileDialogs.FolderDialog {
        id: folderDialog

        title: qsTr("Choose the songs folder")
        onAccepted: step.newSong.setSongsFolder(selectedFolder)
    }
}
