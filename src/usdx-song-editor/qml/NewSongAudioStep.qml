// About me: step 1 "Audio" of the New song page (UI_SPEC 4.13, task
// P10-06): two FormCards with the song audio, vocals and instrumental rows
// and the cover, background and video rows. Each row shows its file with
// `~` (placeholder "none"), a clear button when an optional row is filled
// and Browse… with the row's name filters; an audio row shows the probe
// line under it, or the Error status "This file cannot be played". A file
// dropped on the page fills the first empty row of its kind (dropFile).
// Choosing another song audio while taps exist asks first ("Use another
// song audio?", user decision 2026-12-19, "Drop taps and tempo").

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

    // The NewSong bridge and the application window.
    property Usdx.NewSong newSong
    property QtObject shell

    // True while one of the step's dialogs is open (Esc belongs to it).
    readonly property bool dialogOpen: swapDialog.visible || fileDialog.visible

    // The song audio waiting for the swap question's answer.
    property url pendingAudio

    objectName: "newSongAudioStep"
    contentWidth: step.availableWidth

    // chooseFile sets a row's file; another song audio with taps asks
    // first.
    function chooseFile(kind: int, url: url) {
        if (kind === 0 && step.newSong.tapCount > 0) {
            step.pendingAudio = url;
            swapDialog.open();
            return;
        }
        step.newSong.setMedia(kind, url);
    }

    // dropFile fills the row a dropped file belongs to; false when no row
    // takes it.
    function dropFile(url: url): bool {
        const kind = step.newSong.dropTarget(url);
        if (kind < 0) {
            return false;
        }
        step.chooseFile(kind, url);
        return true;
    }

    // browse opens the file dialog for a row.
    function browse(kind: int) {
        fileDialog.kind = kind;
        fileDialog.nameFilters = kind <= 2
            ? [qsTr("Audio files (*.opus *.mp3 *.ogg *.m4a *.flac *.wav)"), qsTr("All files (*)")]
            : kind <= 4
            ? [qsTr("Images (*.jpg *.jpeg *.png)"), qsTr("All files (*)")]
            : [qsTr("Videos (*.mp4 *.mkv *.webm *.avi)"), qsTr("All files (*)")];
        if (fileDialog.currentFolder.toString().length === 0) {
            fileDialog.currentFolder = StandardPaths.writableLocation(StandardPaths.HomeLocation);
        }
        fileDialog.open();
    }

    // One file row: the label, the read-only path field, the clear and
    // Browse buttons and, for audio rows, the probe line or the error.
    component MediaRow: FormCard.FormTextFieldDelegate {
        id: row

        required property int kind
        readonly property bool audio: row.kind <= 2
        readonly property string path: step.newSong && step.newSong.revision >= 0
            ? (step.newSong.mediaText(row.kind)) : ""
        readonly property bool failed: step.newSong && row.audio && step.newSong.revision >= 0
            ? step.newSong.mediaFailed(row.kind) : false

        objectName: "mediaRow" + row.kind
        readOnly: true
        text: row.path
        placeholderText: qsTr("none")
        description: row.audio && step.newSong && !row.failed && step.newSong.revision >= 0
                     ? step.newSong.mediaLine(row.kind) : ""
        status: Kirigami.MessageType.Error
        statusMessage: row.failed ? qsTr("This file cannot be played") : ""
        trailing: [
            QQC2.ToolButton {
                visible: row.kind > 0 && row.path.length > 0
                icon.name: "edit-clear"
                display: QQC2.AbstractButton.IconOnly
                text: qsTr("Clear")
                onClicked: step.newSong.clearMedia(row.kind)
                QQC2.ToolTip.text: text
                QQC2.ToolTip.visible: hovered
            },
            QQC2.Button {
                objectName: "browseButton" + row.kind
                icon.name: "document-open"
                text: qsTr("Browse…")
                onClicked: step.browse(row.kind)
            }
        ]
    }

    ColumnLayout {
        width: step.availableWidth
        spacing: 0

        FormCard.FormHeader {
            title: qsTr("Audio")
        }

        FormCard.FormCard {
            MediaRow {
                kind: 0
                label: qsTr("Song audio (required)")
            }

            FormCard.FormDelegateSeparator {}

            MediaRow {
                kind: 1
                label: qsTr("Vocals track")
            }

            FormCard.FormDelegateSeparator {}

            MediaRow {
                kind: 2
                label: qsTr("Instrumental track")
            }
        }

        FormCard.FormHeader {
            title: qsTr("Pictures and video")
        }

        FormCard.FormCard {
            MediaRow {
                kind: 3
                label: qsTr("Cover")
            }

            FormCard.FormDelegateSeparator {}

            MediaRow {
                kind: 4
                label: qsTr("Background")
            }

            FormCard.FormDelegateSeparator {}

            MediaRow {
                kind: 5
                label: qsTr("Video")
            }
        }

        FormCard.FormSectionText {
            text: qsTr("The files are copied into the new song folder when the song is created; the originals stay where they are. Drop files onto this page to fill the fields.")
        }
    }

    FileDialogs.FileDialog {
        id: fileDialog

        // The row the chosen file goes to.
        property int kind: 0

        title: qsTr("Choose a file")
        fileMode: FileDialogs.FileDialog.OpenFile
        onAccepted: step.chooseFile(fileDialog.kind, selectedFile)
    }

    Kirigami.PromptDialog {
        id: swapDialog

        objectName: "audioSwapDialog"
        dialogType: Kirigami.PromptDialog.Warning
        title: qsTr("Use another song audio?")
        subtitle: step.newSong && step.newSong.revision >= 0 ? (step.newSong.audioSwapText()) : ""
        standardButtons: Kirigami.Dialog.NoButton
        customFooterActions: [
            Kirigami.Action {
                text: qsTr("Use the new file")
                onTriggered: {
                    swapDialog.close();
                    step.newSong.setMedia(0, step.pendingAudio);
                }
            },
            Kirigami.Action {
                text: qsTr("Cancel")
                onTriggered: swapDialog.close()
            }
        ]
    }
}
