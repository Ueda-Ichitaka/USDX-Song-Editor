// About me: the Song properties page (UI_SPEC 4.9, task P8-02). The form
// shows the Song, Timing and Media tags in Kirigami Addons FormCards (gate
// G-05) and hands every edit to the document when the field loses focus or
// Enter is pressed, one undo step each; #BPM asks first whether the notes
// keep their audio time, #GAP can be set to the playhead, a media file
// missing from the song folder shows a warning under its field, and the
// other header tags are listed as kept. The checks panel lists the
// validator's issues and the unhealthy line runs (a click jumps to the
// line in the editor), what saving does and what the format upgrade would
// change. The Upgrade button opens the upgrade dialog (task P8-01); when
// the upgrade is not possible it is disabled and its tooltip tells why.
// The page reads the document's propertiesJson, which the document
// computes while the page is shown.

import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard
import io.github.ueda_ichitaka.UsdxSongEditor as Usdx

Kirigami.Page {
    id: page

    // The document, the player (for "Set to playhead") and the application
    // window; Main.qml binds them.
    property Usdx.SongDocument document
    property Usdx.Player player
    property QtObject shell

    // The page's view of the song, parsed from the document's JSON.
    readonly property var view: page.document && page.document.propertiesJson.length > 0
                                ? JSON.parse(page.document.propertiesJson) : null
    readonly property var values: page.view ? page.view.values : ({})
    readonly property var missing: page.view ? page.view.missing : []
    readonly property var checks: page.view ? page.view.checks : []
    readonly property var onSave: page.view ? page.view.onSave : null
    readonly property var upgrade: page.view ? page.view.upgrade : null
    readonly property var upgradeChanges: page.upgrade ? page.upgrade.changes : []

    objectName: "songPropertiesPage"
    title: qsTr("Song properties")
    padding: 0

    // The document computes the view only while the page is shown.
    onVisibleChanged: {
        if (page.document) {
            page.document.setPropertiesActive(page.visible);
        }
    }

    // valueOf returns the stored value of a tag, empty when absent.
    function valueOf(tag: string): string {
        const value = page.values[tag];
        return value === undefined ? "" : value;
    }

    // applyTag hands a finished field edit to the document and binds the
    // field to the stored value again (a refused edit shows the old one).
    function applyTag(field: Item) {
        if (field.text.trim() !== page.valueOf(field.tag)) {
            page.document.setSongTag(field.tag, field.text);
        }
        field.text = Qt.binding(() => page.valueOf(field.tag));
    }

    // goToCheck jumps to the line of a check in the editor.
    function goToCheck(line: int) {
        if (line < 0) {
            return;
        }
        page.document.goToLine(line);
        if (page.shell) {
            page.shell.showEditorPage();
        }
    }

    // One tag field of the form: the tag as its label, "empty" as the
    // placeholder, applied when editing finishes.
    component TagField: FormCard.FormTextFieldDelegate {
        id: tagField

        required property string tag

        objectName: "tag_" + tagField.tag
        label: "#" + tagField.tag
        text: page.valueOf(tagField.tag)
        placeholderText: qsTr("empty")
        status: Kirigami.MessageType.Warning
        statusMessage: page.missing.indexOf(tagField.tag) >= 0
                       ? qsTr("File not found in the song folder") : ""
        onEditingFinished: page.applyTag(tagField)
    }

    // A small upper-case section label of the checks panel.
    component SectionLabel: QQC2.Label {
        font.pointSize: Kirigami.Theme.smallFont.pointSize
        font.bold: true
        font.capitalization: Font.AllUppercase
        font.letterSpacing: 0.5
        color: Kirigami.Theme.disabledTextColor
    }

    header: QQC2.ToolBar {
        RowLayout {
            anchors.fill: parent

            QQC2.ToolButton {
                objectName: "propertiesBackButton"
                icon.name: "go-previous"
                text: qsTr("Editor")
                display: QQC2.AbstractButton.TextBesideIcon
                onClicked: page.shell && page.shell.showEditorPage()
            }

            Item {
                Layout.fillWidth: true
            }

            // A disabled button gets no hover events, so the tooltip
            // listens on the button's wrapper.
            Item {
                implicitWidth: upgradeButton.implicitWidth
                implicitHeight: upgradeButton.implicitHeight

                QQC2.ToolButton {
                    id: upgradeButton

                    objectName: "upgradeButton"
                    anchors.fill: parent
                    enabled: page.upgrade !== null && page.upgrade.possible
                    icon.name: "go-up"
                    text: qsTr("Upgrade to format 1.1.0…")
                    display: QQC2.AbstractButton.TextBesideIcon
                    onClicked: upgradeDialog.open()
                }

                HoverHandler {
                    id: upgradeHover
                }

                QQC2.ToolTip {
                    objectName: "upgradeToolTip"
                    visible: upgradeHover.hovered && !upgradeButton.enabled && text.length > 0
                    text: page.upgrade ? page.upgrade.blocked : ""
                }
            }

            QQC2.ToolButton {
                objectName: "propertiesSaveButton"
                icon.name: "document-save"
                text: qsTr("Save")
                display: QQC2.AbstractButton.TextBesideIcon
                enabled: page.document && page.document.canSave
                onClicked: page.shell && page.shell.saveSong()
            }
        }
    }

    // Esc returns to the editor while this page is on top and neither the
    // tempo question nor the upgrade dialog is open.
    Shortcut {
        sequence: "Esc"
        enabled: page.visible && !bpmDialog.visible && !upgradeDialog.visible
        onActivated: page.shell && page.shell.showEditorPage()
    }

    Usdx.Metrics {
        id: metrics
    }

    RowLayout {
        anchors.fill: parent
        spacing: 0

        QQC2.ScrollView {
            id: formScroll

            objectName: "propertiesForm"
            Layout.fillWidth: true
            Layout.fillHeight: true
            contentWidth: formScroll.availableWidth

            ColumnLayout {
                width: formScroll.availableWidth
                spacing: 0

                FormCard.FormHeader {
                    title: qsTr("Song")
                }

                FormCard.FormCard {
                    TagField {
                        tag: "ARTIST"
                    }

                    FormCard.FormDelegateSeparator {}

                    TagField {
                        tag: "TITLE"
                    }

                    FormCard.FormDelegateSeparator {}

                    TagField {
                        tag: "LANGUAGE"
                    }

                    FormCard.FormDelegateSeparator {}

                    TagField {
                        tag: "GENRE"
                    }
                }

                FormCard.FormHeader {
                    title: qsTr("Timing")
                }

                FormCard.FormCard {
                    // #BPM asks about the note times before it changes.
                    FormCard.FormTextFieldDelegate {
                        id: bpmField

                        objectName: "tag_BPM"
                        label: "#BPM"
                        text: page.valueOf("BPM")
                        placeholderText: qsTr("empty")
                        description: page.view && page.view.beatMs !== null
                                     ? qsTr("one beat = %1 ms").arg(page.view.beatMs.toFixed(2)) : ""
                        onEditingFinished: {
                            if (bpmDialog.visible) {
                                return;
                            }
                            if (bpmField.text.trim() === page.valueOf("BPM")) {
                                bpmField.text = Qt.binding(() => page.valueOf("BPM"));
                                return;
                            }
                            bpmDialog.open();
                        }
                    }

                    FormCard.FormDelegateSeparator {}

                    TagField {
                        tag: "GAP"
                        trailing: [
                            QQC2.Label {
                                text: qsTr("ms")
                            },
                            QQC2.Button {
                                objectName: "setGapToPlayheadButton"
                                flat: true
                                text: qsTr("Set to playhead")
                                onClicked: page.document.setGapToPlayhead(
                                    page.player ? page.player.positionMs : 0)
                            }
                        ]
                    }

                    FormCard.FormDelegateSeparator {}

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 0

                        TagField {
                            Layout.fillWidth: true
                            tag: "START"
                            placeholderText: "-"
                        }

                        TagField {
                            Layout.fillWidth: true
                            tag: "END"
                            placeholderText: "-"
                        }
                    }
                }

                FormCard.FormHeader {
                    title: qsTr("Media")
                }

                FormCard.FormCard {
                    TagField {
                        tag: "MP3"
                    }

                    FormCard.FormDelegateSeparator {}

                    TagField {
                        tag: "AUDIO"
                    }

                    FormCard.FormDelegateSeparator {}

                    TagField {
                        tag: "VOCALS"
                    }

                    FormCard.FormDelegateSeparator {}

                    TagField {
                        tag: "INSTRUMENTAL"
                    }
                }

                FormCard.FormSectionText {
                    objectName: "otherTags"
                    visible: page.view !== null && page.view.otherTags.length > 0
                    text: page.view
                          ? qsTr("Other tags: %1 · kept as they are").arg(page.view.otherTags.join(", "))
                          : ""
                }
            }
        }

        Kirigami.Separator {
            Layout.fillHeight: true
        }

        // The checks panel (380 px, view background).
        Rectangle {
            Layout.preferredWidth: metrics.propertiesChecksWidth
            Layout.fillHeight: true
            Kirigami.Theme.colorSet: Kirigami.Theme.View
            Kirigami.Theme.inherit: false
            color: Kirigami.Theme.backgroundColor

            QQC2.ScrollView {
                id: checksScroll

                anchors.fill: parent
                anchors.margins: metrics.propertiesChecksPadding
                // The panel wraps and elides its texts; it never scrolls
                // sideways.
                contentWidth: checksScroll.availableWidth

                ColumnLayout {
                    width: checksScroll.availableWidth
                    spacing: Kirigami.Units.largeSpacing

                    SectionLabel {
                        text: qsTr("Checks")
                    }

                    QQC2.Label {
                        objectName: "noChecks"
                        Layout.fillWidth: true
                        visible: page.checks.length === 0
                        text: qsTr("No problems found.")
                        color: Kirigami.Theme.disabledTextColor
                        wrapMode: Text.WordWrap
                    }

                    Repeater {
                        objectName: "checksList"
                        model: page.checks

                        delegate: Kirigami.InlineMessage {
                            id: checkMessage

                            required property var modelData

                            Layout.fillWidth: true
                            visible: true
                            type: checkMessage.modelData.level === 2 ? Kirigami.MessageType.Error
                                  : checkMessage.modelData.level === 1 ? Kirigami.MessageType.Warning
                                  : Kirigami.MessageType.Information
                            text: checkMessage.modelData.text

                            HoverHandler {
                                enabled: checkMessage.modelData.line >= 0
                                cursorShape: Qt.PointingHandCursor
                            }

                            TapHandler {
                                enabled: checkMessage.modelData.line >= 0
                                onTapped: page.goToCheck(checkMessage.modelData.line)
                            }
                        }
                    }

                    SectionLabel {
                        Layout.topMargin: Kirigami.Units.smallSpacing
                        text: qsTr("On save")
                    }

                    GridLayout {
                        Layout.fillWidth: true
                        columns: 2
                        columnSpacing: Kirigami.Units.largeSpacing
                        rowSpacing: Kirigami.Units.smallSpacing

                        QQC2.Label {
                            Layout.preferredWidth: metrics.propertiesOnSaveLabelWidth
                            horizontalAlignment: Text.AlignRight
                            text: qsTr("Backup")
                            color: Kirigami.Theme.disabledTextColor
                        }

                        QQC2.Label {
                            objectName: "onSaveBackup"
                            Layout.fillWidth: true
                            wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                            font: Kirigami.Theme.fixedWidthFont
                            text: page.onSave ? qsTr("%1 (once per session)").arg(page.onSave.backup) : ""
                        }

                        QQC2.Label {
                            Layout.preferredWidth: metrics.propertiesOnSaveLabelWidth
                            horizontalAlignment: Text.AlignRight
                            text: qsTr("Encoding")
                            color: Kirigami.Theme.disabledTextColor
                        }

                        QQC2.Label {
                            objectName: "onSaveEncoding"
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                            text: page.onSave
                                  ? (page.onSave.asRead ? qsTr("%1, %2, %3 (as read)") : qsTr("%1, %2, %3 (upgraded)"))
                                        .arg(page.onSave.encoding)
                                        .arg(page.onSave.bom ? qsTr("with BOM") : qsTr("no BOM"))
                                        .arg(page.onSave.lineEnding)
                                  : ""
                        }

                        QQC2.Label {
                            Layout.preferredWidth: metrics.propertiesOnSaveLabelWidth
                            horizontalAlignment: Text.AlignRight
                            text: qsTr("Changed rows")
                            color: Kirigami.Theme.disabledTextColor
                        }

                        QQC2.Label {
                            objectName: "onSaveChangedRows"
                            Layout.fillWidth: true
                            text: page.onSave
                                  ? qsTr("%1 of %2 file lines").arg(page.onSave.changedRows).arg(page.onSave.fileLines)
                                  : ""
                        }
                    }

                    SectionLabel {
                        Layout.topMargin: Kirigami.Units.smallSpacing
                        text: qsTr("Upgrade")
                    }

                    // The changes the upgrade would make, or why there is
                    // nothing to list.
                    QQC2.Label {
                        objectName: "upgradeSection"
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        textFormat: page.upgradeChanges.length > 0 ? Text.RichText : Text.PlainText
                        text: page.upgradeChanges.length > 0
                              ? upgradeDialog.changeList()
                              : (page.upgrade ? page.upgrade.summary : "")
                    }
                }
            }
        }
    }

    // The format upgrade's dialog (UI_SPEC 5.6).
    Usdx.UpgradeDialog {
        id: upgradeDialog

        objectName: "upgradeDialog"
        document: page.document
        upgrade: page.upgrade
    }

    // The tempo question of a #BPM change (UI_SPEC 4.9).
    Kirigami.PromptDialog {
        id: bpmDialog

        objectName: "bpmDialog"
        title: qsTr("Keep the notes at the same time in the audio?")
        subtitle: qsTr("#BPM changes from %1 to %2.").arg(page.valueOf("BPM")).arg(bpmField.text.trim())
        standardButtons: Kirigami.Dialog.NoButton
        customFooterActions: [
            Kirigami.Action {
                text: qsTr("Keep times")
                onTriggered: {
                    bpmDialog.close();
                    page.document.changeBpm(bpmField.text, true);
                }
            },
            Kirigami.Action {
                text: qsTr("Change tempo only")
                onTriggered: {
                    bpmDialog.close();
                    page.document.changeBpm(bpmField.text, false);
                }
            },
            Kirigami.Action {
                text: qsTr("Cancel")
                onTriggered: bpmDialog.close()
            }
        ]
        onClosed: bpmField.text = Qt.binding(() => page.valueOf("BPM"))
    }
}
