// About me: the "Upgrade to format 1.1.0" dialog (UI_SPEC 5.6, task P8-01).
// It shows what the upgrade changes before anything happens: a line
// describing the file, the planned changes as a bullet list, the line diff
// read-only in the fixed-width font (added lines "+" in the positive colour,
// removed lines "-" in the negative colour, two context lines around each
// change, longer unchanged runs collapsed to one greyed line) and the note
// that nothing is written until the save. Upgrade applies the plan as one
// undo step through the document; the page passes the plan from its
// propertiesJson.

import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import io.github.ueda_ichitaka.UsdxSongEditor as Usdx

Kirigami.Dialog {
    id: dialog

    // The document the upgrade applies to and the plan the page read from
    // its propertiesJson (possible, description, changes, diff).
    property Usdx.SongDocument document
    property var upgrade: null

    readonly property var changes: dialog.upgrade ? dialog.upgrade.changes : []
    readonly property var diff: dialog.upgrade ? dialog.upgrade.diff : []

    // escapeHtml makes a text safe for the rich text of the list and the diff.
    function escapeHtml(text: string): string {
        return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
    }

    // changeList writes the planned changes as a bullet list.
    function changeList(): string {
        return "<ul style=\"margin-left:-24px\">"
            + dialog.changes.map(change => "<li>" + dialog.escapeHtml(change) + "</li>").join("")
            + "</ul>";
    }

    // diffText writes the diff lines with their prefix and colour.
    function diffText(): string {
        const line = (color, prefix, text) => "<span style=\"color:" + color + "\">"
            + (prefix + dialog.escapeHtml(text)).replace(/ /g, "&nbsp;") + "</span>";
        return dialog.diff.map(entry => {
            switch (entry.kind) {
            case "added":
                return line(Kirigami.Theme.positiveTextColor, "+", entry.text);
            case "removed":
                return line(Kirigami.Theme.negativeTextColor, "-", entry.text);
            case "skipped":
                return line(Kirigami.Theme.disabledTextColor, "  ", entry.text);
            default:
                return line(Kirigami.Theme.textColor, " ", entry.text);
            }
        }).join("<br>");
    }

    // upgradeNow closes the dialog and applies the upgrade.
    function upgradeNow() {
        dialog.close();
        dialog.document.upgradeSong();
    }

    title: qsTr("Upgrade to format 1.1.0")
    preferredWidth: metrics.upgradeDialogWidth
    padding: metrics.dialogPadding
    standardButtons: Kirigami.Dialog.NoButton
    customFooterActions: [
        Kirigami.Action {
            id: upgradeAction

            text: qsTr("Upgrade")
            icon.name: "go-up"
            enabled: dialog.upgrade !== null && dialog.upgrade.possible
            onTriggered: dialog.upgradeNow()
        },
        Kirigami.Action {
            text: qsTr("Cancel")
            icon.name: "dialog-cancel"
            onTriggered: dialog.close()
        }
    ]

    // Upgrade is the default button (UI_SPEC 5.6).
    onAboutToShow: {
        const button = dialog.customFooterButton(upgradeAction);
        if (button) {
            button.Accessible.defaultButton = true;
        }
    }

    Usdx.Metrics {
        id: metrics
    }

    ColumnLayout {
        spacing: metrics.dialogSpacing

        QQC2.Label {
            objectName: "upgradeDescription"
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            font: Kirigami.Theme.smallFont
            color: Kirigami.Theme.disabledTextColor
            text: dialog.upgrade ? dialog.upgrade.description : ""
        }

        QQC2.Label {
            objectName: "upgradeChanges"
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            textFormat: Text.RichText
            text: dialog.changeList()
        }

        QQC2.ScrollView {
            Layout.fillWidth: true
            Layout.preferredHeight: Kirigami.Units.gridUnit * 14

            QQC2.TextArea {
                objectName: "upgradeDiff"
                readOnly: true
                wrapMode: TextEdit.NoWrap
                textFormat: TextEdit.RichText
                font.family: Kirigami.Theme.fixedWidthFont.family
                font.pointSize: 9
                text: dialog.diffText()
            }
        }

        QQC2.Label {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            font: Kirigami.Theme.smallFont
            color: Kirigami.Theme.disabledTextColor
            text: qsTr("Nothing is written until you save. Undo reverts the upgrade.")
        }
    }
}
