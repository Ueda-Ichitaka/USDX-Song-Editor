// About me: the lines pane on the left side of the editor (UI_SPEC 4.3). A
// search field filters the rows case-insensitively and the list shows one
// 29 px row per line of all voices with the 1-based global number, the
// start time, the optional type chip, the text and the health dot with the
// health reason as its tooltip, and a racing line carries a 3 px bar on its
// left edge (the health analysis, task P7-09). A line with notes marked for
// review carries a 6 px dot in neutralTextColor before the health dot (task
// P10-08; user decision 2026-12-19, "Second dot"). The current line is
// highlighted and the view follows it. On the repair page's shift #GAP
// mode (UI_SPEC 4.12) the range's first line carries a "G" chip, the lines
// outside the range draw at half opacity and the first line after it
// carries a "stays" chip.

import QtQuick
import QtQuick.Controls
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import io.github.ueda_ichitaka.UsdxSongEditor as Usdx
import "format.js" as Time

ColumnLayout {
    id: root

    // The document and its lines model; set by the editor page.
    property Usdx.SongDocument document
    property Usdx.LinesModel linesModel

    // The shift #GAP mode's range in global 0-based lines (-1 outside the
    // mode) and whether its first note's new time is set; RepairPage binds
    // them.
    property int shiftFirst: -1
    property int shiftLast: -1
    property bool shiftSet: false

    spacing: 0

    Usdx.Metrics {
        id: metrics
    }

    // Not named "palette": inside a Control that name resolves to the
    // control's own Qt palette property.
    Usdx.Palette {
        id: appPalette
    }

    Kirigami.SearchField {
        id: searchField

        Layout.fillWidth: true
        Layout.margins: metrics.searchMargin
        placeholderText: qsTr("Search lyrics…")
        onTextChanged: {
            if (root.linesModel) {
                root.linesModel.searchText = text;
                root.linesModel.rebuild();
            }
        }
    }

    ListView {
        id: listView

        objectName: "linesList"
        Layout.fillWidth: true
        Layout.fillHeight: true
        clip: true
        model: root.linesModel
        currentIndex: 0

        // Keep the current line visible: the model tracks where the current
        // line sits in the filtered rows.
        Connections {
            target: root.linesModel
            function onCurrentRowIndexChanged() {
                if (root.linesModel.currentRowIndex >= 0) {
                    listView.currentIndex = root.linesModel.currentRowIndex;
                    listView.positionViewAtIndex(
                        root.linesModel.currentRowIndex, ListView.Contain);
                }
            }
        }

        delegate: ItemDelegate {
            id: row

            required property int index
            required property int lineNumber
            required property real startMs
            // The lyrics role is named "text" in the model; the delegate
            // cannot redeclare it because ItemDelegate.text is final, so the
            // children read it through the required model object.
            required property var model
            required property string typeSummary
            required property int health
            required property string healthReason
            required property bool isCurrent
            // The line's notes marked for review (task P10-08).
            required property int review

            width: ListView.view.width
            height: metrics.lineRowHeight

            // The shift mode's marks (UI_SPEC 4.12), by the 0-based line.
            readonly property int shiftLine: row.lineNumber - 1
            readonly property bool outsideShift:
                root.shiftFirst >= 0
                && (shiftLine < root.shiftFirst || shiftLine > root.shiftLast)
            opacity: outsideShift ? 0.5 : 1

            background: Rectangle {
                color: row.isCurrent
                       ? Kirigami.Theme.highlightColor
                       : row.index % 2 === 1
                         ? Kirigami.Theme.alternateBackgroundColor
                         : Kirigami.Theme.backgroundColor
            }

            // The 3 px bar marks a racing line (UI_SPEC 4.3).
            Rectangle {
                visible: row.health === 2
                width: metrics.racingBarWidth
                height: parent.height
                color: Kirigami.Theme.negativeTextColor
            }

            contentItem: RowLayout {
                spacing: 0

                QQC2.Label {
                    Layout.preferredWidth: metrics.lineNumberWidth
                    horizontalAlignment: Text.AlignRight
                    text: row.lineNumber
                    font.pointSize: Kirigami.Theme.smallFont.pointSize
                    color: row.isCurrent
                           ? Kirigami.Theme.highlightedTextColor
                           : Kirigami.Theme.disabledTextColor
                }

                QQC2.Label {
                    Layout.preferredWidth: metrics.lineTimeWidth
                    Layout.leftMargin: metrics.lineColumnGap
                    text: Time.shortTime(row.startMs)
                    font.family: Kirigami.Theme.fixedWidthFont.family
                    font.pointSize: Kirigami.Theme.smallFont.pointSize
                    color: row.isCurrent
                           ? Kirigami.Theme.highlightedTextColor
                           : Kirigami.Theme.disabledTextColor
                }

                Rectangle {
                    id: typeChip

                    // The type chip before the text, only when the line is
                    // not all normal notes (UI_SPEC 4.3).
                    visible: row.typeSummary !== ":"
                    Layout.alignment: Qt.AlignVCenter
                    radius: metrics.chipRadius
                    color: row.typeSummary === "mixed" ? appPalette.noteMixed
                           : row.typeSummary === "*" ? appPalette.noteGolden
                           : row.typeSummary === "F" ? appPalette.noteFreestyle
                           : row.typeSummary === "R" ? appPalette.noteRap
                           : appPalette.noteRapGolden
                    implicitWidth: typeChipLabel.implicitWidth
                        + 2 * metrics.chipPaddingHorizontal
                    implicitHeight: typeChipLabel.implicitHeight
                        + 2 * metrics.chipPaddingVertical

                    QQC2.Label {
                        id: typeChipLabel

                        anchors.centerIn: parent
                        text: row.typeSummary
                        font.pointSize: Kirigami.Theme.smallFont.pointSize
                        font.bold: true
                        color: appPalette.chipText
                    }
                }

                Rectangle {
                    objectName: "shiftLineChip"
                    visible: root.shiftFirst >= 0 && (row.shiftLine === root.shiftFirst
                                                      || row.shiftLine === root.shiftLast + 1)
                    Layout.alignment: Qt.AlignVCenter
                    Layout.leftMargin: metrics.lineColumnGap
                    radius: metrics.chipRadius
                    color: row.shiftLine === root.shiftFirst ? appPalette.anchor
                                                             : Kirigami.Theme.disabledTextColor
                    opacity: row.shiftLine === root.shiftFirst && !root.shiftSet ? 0.5 : 1
                    implicitWidth: shiftChipLabel.implicitWidth + 2 * metrics.chipPaddingHorizontal
                    implicitHeight: shiftChipLabel.implicitHeight + 2 * metrics.chipPaddingVertical

                    QQC2.Label {
                        id: shiftChipLabel

                        anchors.centerIn: parent
                        text: row.shiftLine === root.shiftFirst ? "G" : qsTr("stays")
                        font.pointSize: Kirigami.Theme.smallFont.pointSize
                        font.bold: true
                        color: appPalette.anchorText
                    }
                }

                QQC2.Label {
                    Layout.fillWidth: true
                    Layout.leftMargin: row.typeSummary !== ":"
                                       ? metrics.lineColumnGap : 0
                    text: row.model.text
                    elide: Text.ElideRight
                    color: row.isCurrent
                           ? Kirigami.Theme.highlightedTextColor
                           : Kirigami.Theme.textColor
                }

                // The review dot of a line with marked notes (UI_SPEC 4.13
                // "After Create"), with the count as its tooltip.
                Item {
                    objectName: "lineReviewDot"
                    visible: row.review > 0
                    Layout.preferredWidth: metrics.lineHealthWidth

                    Rectangle {
                        anchors.centerIn: parent
                        width: metrics.reviewDotSize
                        height: width
                        radius: width / 2
                        color: Kirigami.Theme.neutralTextColor

                        QQC2.ToolTip.visible: reviewDotArea.containsMouse
                        QQC2.ToolTip.text: row.review === 1 ? qsTr("1 note to review")
                                                            : qsTr("%1 notes to review").arg(row.review)
                    }

                    MouseArea {
                        id: reviewDotArea

                        anchors.fill: parent
                        hoverEnabled: true
                    }
                }

                Item {
                    Layout.preferredWidth: metrics.lineHealthWidth

                    Rectangle {
                        // The health dot with the reason as its tooltip.
                        anchors.centerIn: parent
                        width: metrics.healthDotSize
                        height: width
                        radius: width / 2
                        color: row.health === 2
                               ? Kirigami.Theme.negativeTextColor
                               : row.health === 1
                                 ? Kirigami.Theme.neutralTextColor
                                 : Kirigami.Theme.positiveTextColor

                        QQC2.ToolTip.visible: healthDotArea.containsMouse
                        QQC2.ToolTip.text: row.health === 0
                                           ? qsTr("Timing looks plausible")
                                           : row.healthReason
                    }

                    MouseArea {
                        id: healthDotArea

                        anchors.fill: parent
                        hoverEnabled: true
                    }
                }
            }

            onClicked: {
                if (root.document) {
                    // The row number is the 1-based global line index.
                    root.document.goToLine(row.lineNumber - 1);
                }
            }
        }

        QQC2.ScrollBar.vertical: QQC2.ScrollBar {}
    }
}
