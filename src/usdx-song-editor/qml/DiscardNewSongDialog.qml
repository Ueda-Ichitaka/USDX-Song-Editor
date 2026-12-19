// About me: the "Discard the new song?" dialog (UI_SPEC 5.8, task P10-06).
// The window opens it on Cancel, Esc and closing the window while the New
// song page holds lyrics or taps; its text names the taps. "Keep editing"
// (the default) closes it; "Discard" emits discardChosen, and the window drops
// the draft and returns to where the workflow started.

import QtQuick
import org.kde.kirigami as Kirigami
import io.github.ueda_ichitaka.UsdxSongEditor as Usdx

Kirigami.PromptDialog {
    id: dialog

    // The NewSong bridge whose draft the dialog names.
    property Usdx.NewSong newSong

    // Emitted when the user chose Discard.
    signal discardChosen()

    objectName: "discardNewSongDialog"
    dialogType: Kirigami.PromptDialog.Warning
    title: qsTr("Discard the new song?")
    subtitle: dialog.newSong && dialog.newSong.revision >= 0 ? (dialog.newSong.discardText()) : ""
    standardButtons: Kirigami.Dialog.NoButton
    customFooterActions: [
        Kirigami.Action {
            objectName: "discardNewSongDiscard"
            icon.name: "edit-delete"
            text: qsTr("Discard")
            onTriggered: {
                dialog.close();
                dialog.discardChosen();
            }
        },
        Kirigami.Action {
            id: keepAction

            objectName: "discardNewSongKeep"
            text: qsTr("Keep editing")
            onTriggered: dialog.close()
        }
    ]

    // Keep editing is the default button (UI_SPEC 5.8).
    onAboutToShow: {
        const button = dialog.customFooterButton(keepAction);
        if (button) {
            button.Accessible.defaultButton = true;
        }
    }
}
