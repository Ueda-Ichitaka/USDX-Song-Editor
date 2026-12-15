// About me: the shift #GAP mode's side panel (UI_SPEC 4.12, round R-11).
// While the first note's new time is unset it shows the information
// InlineMessage with the instructions; the FIRST NOTE card shows the
// range's first line (badge G, line number and text) with its old and new
// start and the distance; the SHIFT form shows the range, the distance
// (exact for the whole song, rounded to whole beats for a part, with the
// wanted distance when the two differ), what Apply writes (#GAP or the
// range's notes), the lines that stay and the collisions pill (the
// nearest staying line's distance, negative for an overlap, which blocks
// Apply). Cancel clears the first note's time (the range keeps) and Apply
// shift commits one undo step, both through the repair bridge. All values
// come from the bridge's shiftState hash.

import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import io.github.ueda_ichitaka.UsdxSongEditor as Usdx
import "format.js" as Time

Rectangle {
    id: root

    // The repair bridge; RepairPage binds it.
    property Usdx.Repair repair

    readonly property var shift: root.repair ? root.repair.shiftState : ({})
    readonly property bool hasRange: root.shift.first !== undefined && root.shift.first >= 0
    readonly property bool targetSet: root.hasRange && root.shift.targetMs >= 0
    readonly property bool planned: root.targetSet && root.shift.kind >= 0
    readonly property bool overlaps:
        root.planned && root.shift.neighbourLine >= 0 && root.shift.neighbourGapMs < 0

    Usdx.Metrics {
        id: metrics
    }

    Usdx.Palette {
        id: appPalette
    }

    color: Kirigami.Theme.backgroundColor

    // signedMs writes a distance in milliseconds: "+817 ms".
    function signedMs(ms) {
        return (ms < 0 ? "-" : "+") + Math.round(Math.abs(ms)) + " ms";
    }

    // signedSeconds writes a distance in seconds: "+0.82 s".
    function signedSeconds(ms) {
        return (ms < 0 ? "-" : "+") + (Math.abs(ms) / 1000).toFixed(2) + " s";
    }

    // linesText writes a line range in the lines pane's 1-based numbers.
    function linesText(first, last) {
        return first === last ? qsTr("line %1").arg(first + 1)
                              : qsTr("lines %1 - %2").arg(first + 1).arg(last + 1);
    }

    // formLabel is the form's right-aligned label column (96 px).
    component FormLabel: QQC2.Label {
        Layout.preferredWidth: 96
        Layout.alignment: Qt.AlignRight | Qt.AlignTop
        horizontalAlignment: Text.AlignRight
        color: Kirigami.Theme.disabledTextColor
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 10
        spacing: 10

        Kirigami.InlineMessage {
            objectName: "shiftHint"
            Layout.fillWidth: true
            visible: root.hasRange && !root.targetSet
            type: Kirigami.MessageType.Information
            text: qsTr("Play and press A when the first note is sung, or drag flag G onto the singing in the waveform. Every line in the range then moves by the same amount.")
        }

        Kirigami.InlineMessage {
            objectName: "shiftError"
            Layout.fillWidth: true
            visible: root.shift.error !== undefined && root.shift.error.length > 0
            type: Kirigami.MessageType.Error
            text: root.shift.error !== undefined ? root.shift.error : ""
        }

        QQC2.Label {
            Layout.fillWidth: true
            font.pointSize: Kirigami.Theme.smallFont.pointSize
            font.weight: Font.DemiBold
            color: root.Kirigami.Theme.disabledTextColor
            text: qsTr("FIRST NOTE")
        }

        // The anchor card: dashed while the time is unset.
        Rectangle {
            objectName: "shiftAnchorCard"
            Layout.fillWidth: true
            visible: root.hasRange
            implicitHeight: cardColumn.implicitHeight + 2 * 6
            radius: 4
            color: "transparent"
            border.width: 1
            border.color: root.Kirigami.Theme.alternateBackgroundColor

            ColumnLayout {
                id: cardColumn

                anchors.fill: parent
                anchors.margins: 6
                spacing: 2

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Rectangle {
                        implicitWidth: badgeLabel.implicitWidth + 12
                        implicitHeight: badgeLabel.implicitHeight + 2
                        radius: 3
                        color: root.targetSet ? appPalette.anchor
                                              : root.Kirigami.Theme.disabledTextColor

                        QQC2.Label {
                            id: badgeLabel

                            anchors.centerIn: parent
                            text: "G"
                            font.pointSize: Kirigami.Theme.smallFont.pointSize
                            font.weight: Font.Bold
                            color: appPalette.anchorText
                        }
                    }

                    QQC2.Label {
                        objectName: "shiftAnchorLine"
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        textFormat: Text.StyledText
                        text: root.hasRange
                              ? "<b>" + qsTr("Line %1").arg(root.shift.first + 1) + "</b> "
                                + root.shift.anchorText
                              : ""
                    }
                }

                QQC2.Label {
                    objectName: "shiftAnchorTimes"
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                    font.family: Kirigami.Theme.fixedWidthFont.family
                    font.pointSize: Kirigami.Theme.smallFont.pointSize
                    color: root.Kirigami.Theme.disabledTextColor
                    text: !root.hasRange ? ""
                          : root.targetSet
                            ? Time.longTime(root.shift.oldFirstMs) + " → "
                              + Time.longTime(root.shift.targetMs) + " ("
                              + root.signedSeconds(root.shift.wantedMs) + ")"
                            : Time.longTime(root.shift.oldFirstMs) + " → "
                              + qsTr("not set yet")
                }
            }
        }

        QQC2.Label {
            Layout.fillWidth: true
            font.pointSize: Kirigami.Theme.smallFont.pointSize
            font.weight: Font.DemiBold
            color: root.Kirigami.Theme.disabledTextColor
            text: qsTr("SHIFT")
        }

        GridLayout {
            Layout.fillWidth: true
            columns: 2
            columnSpacing: Kirigami.Units.largeSpacing
            rowSpacing: Kirigami.Units.smallSpacing

            FormLabel {
                text: qsTr("Range")
            }

            QQC2.Label {
                objectName: "shiftRangeText"
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: !root.hasRange ? "-"
                      : root.linesText(root.shift.first, root.shift.last)
                        + (root.shift.first === root.shift.voiceFirst
                           && root.shift.last === root.shift.voiceLast
                           ? " " + qsTr("(whole song)") : "")
            }

            FormLabel {
                text: qsTr("Distance")
            }

            QQC2.Label {
                objectName: "shiftDistanceText"
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                font.family: root.planned ? Kirigami.Theme.fixedWidthFont.family
                                          : Kirigami.Theme.defaultFont.family
                text: !root.planned ? "-"
                      : root.shift.kind === 0
                        ? root.signedMs(root.shift.appliedMs) + " "
                          + (root.shift.appliedMs < 0 ? qsTr("(earlier)") : qsTr("(later)"))
                        : qsTr("%1 beats = %2").arg((root.shift.beats < 0 ? "-" : "+")
                                                    + Math.abs(root.shift.beats))
                                               .arg(root.signedMs(root.shift.appliedMs))
            }

            Item {
                visible: roundedNote.visible
                implicitWidth: 1
            }

            QQC2.Label {
                id: roundedNote

                objectName: "shiftRoundedNote"
                Layout.fillWidth: true
                visible: root.planned && root.shift.kind === 1
                         && Math.round(root.shift.appliedMs) !== Math.round(root.shift.wantedMs)
                wrapMode: Text.Wrap
                color: root.Kirigami.Theme.disabledTextColor
                text: qsTr("rounded to whole beats (wanted %1)").arg(root.signedMs(root.shift.wantedMs))
            }

            FormLabel {
                text: qsTr("Saved as")
            }

            QQC2.Label {
                objectName: "shiftSavedAsText"
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                font.family: root.planned && root.shift.kind === 0
                             ? Kirigami.Theme.fixedWidthFont.family
                             : Kirigami.Theme.defaultFont.family
                text: !root.planned ? "-"
                      : root.shift.kind === 0
                        ? "#GAP " + Math.round(root.shift.oldGapMs * 1000) / 1000 + " → "
                          + Math.round(root.shift.newGapMs * 1000) / 1000
                        : qsTr("notes of %1 move, #GAP stays")
                            .arg(root.linesText(root.shift.first, root.shift.last))
            }

            FormLabel {
                visible: root.planned && root.shift.kind === 0
                text: qsTr("Notes")
            }

            QQC2.Label {
                visible: root.planned && root.shift.kind === 0
                Layout.fillWidth: true
                text: qsTr("keep their beats")
            }

            FormLabel {
                visible: beforeText.visible
                text: qsTr("Lines before")
            }

            QQC2.Label {
                id: beforeText

                visible: root.hasRange && root.shift.first > root.shift.voiceFirst
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: root.hasRange
                      ? qsTr("%1 stay").arg(root.linesText(root.shift.voiceFirst,
                                                           root.shift.first - 1))
                      : ""
            }

            FormLabel {
                visible: afterText.visible
                text: qsTr("Lines after")
            }

            QQC2.Label {
                id: afterText

                visible: root.hasRange && root.shift.last < root.shift.voiceLast
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: root.hasRange
                      ? qsTr("%1 stay").arg(root.linesText(root.shift.last + 1,
                                                           root.shift.voiceLast))
                      : ""
            }

            FormLabel {
                text: qsTr("Collisions")
            }

            // The collisions pill (the house pill): positive without an
            // overlap, with the distance to the nearest staying line when
            // one stays; negative for an overlap.
            Rectangle {
                objectName: "shiftCollisionsPill"
                Layout.alignment: Qt.AlignLeft | Qt.AlignVCenter
                visible: root.planned
                implicitWidth: shiftCollisionsLabel.implicitWidth
                               + 2 * metrics.pillPaddingHorizontal
                implicitHeight: shiftCollisionsLabel.implicitHeight
                                + 2 * metrics.pillPaddingVertical
                radius: height / 2
                color: root.overlaps ? root.Kirigami.Theme.negativeBackgroundColor
                                     : root.Kirigami.Theme.positiveBackgroundColor

                QQC2.Label {
                    id: shiftCollisionsLabel

                    objectName: "shiftCollisionsText"
                    anchors.centerIn: parent
                    font.pointSize: Kirigami.Theme.smallFont.pointSize
                    font.bold: true
                    color: root.overlaps ? root.Kirigami.Theme.negativeTextColor
                                         : root.Kirigami.Theme.positiveTextColor
                    text: root.overlaps
                          ? qsTr("overlaps line %1").arg(root.shift.neighbourLine + 1)
                          : root.planned && root.shift.neighbourLine >= 0
                            ? qsTr("none · %1 s to line %2")
                                .arg((root.shift.neighbourGapMs / 1000).toFixed(2))
                                .arg(root.shift.neighbourLine + 1)
                            : qsTr("none")
                }
            }

            QQC2.Label {
                visible: !root.planned
                text: "-"
            }
        }

        Item {
            Layout.fillHeight: true
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 6

            Item {
                Layout.fillWidth: true
            }

            QQC2.Button {
                objectName: "shiftCancelButton"
                text: qsTr("Cancel")
                onClicked: root.repair.cancel()
            }

            QQC2.Button {
                objectName: "shiftApplyButton"
                Accessible.defaultButton: true
                text: qsTr("Apply shift")
                enabled: root.repair !== null && root.repair.hasPreview && !root.overlaps
                onClicked: root.repair.apply()
            }
        }
    }
}
