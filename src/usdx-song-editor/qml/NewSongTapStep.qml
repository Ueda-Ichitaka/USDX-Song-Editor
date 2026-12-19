// About me: step 5 "Tap" of the New song page (UI_SPEC 4.13, task P10-07),
// the tap-along of 4.8 for a song without notes. The main area shows the
// status line ("Line 3 of 42 · 0:18.4 · recording"), the current line in
// 22 pt (tapped syllables in the disabled colour, the next one
// highlighted), "next: …", the Space key cap that flashes on every press
// and the help line. The lane under it shows the tapped notes as 10 px
// bars on a time axis around the playhead (18 s), the line breaks as
// dashed lines, the playhead and time labels every 2 s. Space presses and
// releases, Backspace and the frame-by-frame position go to the NewSong
// bridge, which plays the chosen track at the chosen speed; the page's
// toolbar holds Speed, Track, Latency and Calibrate, its footer the counts
// and Stop.

import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import io.github.ueda_ichitaka.UsdxSongEditor as Usdx

Item {
    id: step

    // The NewSong bridge.
    property Usdx.NewSong newSong

    // The step's state, parsed from the bridge's JSON; the conditions keep
    // it following every change and the playback position (never below 0).
    readonly property var tap: step.newSong && step.newSong.revision >= 0
                               && step.newSong.positionMs >= 0
        ? JSON.parse(step.newSong.tapJson(metrics.newSongLaneSpanMs)) : null

    objectName: "newSongTapStep"
    focus: true

    // Space presses and releases tap syllables; auto-repeat presses are
    // ignored; Backspace takes the last tap back.
    Keys.onPressed: (event) => {
        if (!step.newSong) {
            return;
        }
        if (event.key === Qt.Key_Space) {
            if (!event.isAutoRepeat) {
                step.newSong.tapKeyDown(false);
                keyCap.flash();
            }
            event.accepted = true;
        } else if (event.key === Qt.Key_Backspace) {
            step.newSong.tapUndo();
            event.accepted = true;
        }
    }
    Keys.onReleased: (event) => {
        if (step.newSong && event.key === Qt.Key_Space && !event.isAutoRepeat) {
            step.newSong.tapKeyUp();
            event.accepted = true;
        }
    }

    Usdx.Metrics {
        id: metrics
    }

    Item {
        id: windowColors

        Kirigami.Theme.colorSet: Kirigami.Theme.Window
        Kirigami.Theme.inherit: false
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // The main area: the centred column on the view background.
        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Kirigami.Theme.colorSet: Kirigami.Theme.View
            Kirigami.Theme.inherit: false
            color: Kirigami.Theme.backgroundColor

            ColumnLayout {
                anchors.centerIn: parent
                width: Math.min(metrics.tapContentWidth * 1.4,
                                parent.width - 2 * metrics.tapPaddingHorizontal)
                spacing: metrics.tapSpacing

                QQC2.Label {
                    objectName: "newTapStatusLine"
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignHCenter
                    font.pointSize: Kirigami.Theme.smallFont.pointSize
                    color: Kirigami.Theme.disabledTextColor
                    text: step.tap ? step.tap.status : ""
                }

                // The current line in 22 pt DemiBold.
                Flow {
                    objectName: "newTapCurrentLine"
                    Layout.alignment: Qt.AlignHCenter
                    Layout.maximumWidth: parent.width

                    Repeater {
                        model: step.tap ? step.tap.syllables : []

                        Item {
                            id: syllableBox

                            required property var modelData
                            required property int index

                            readonly property bool isTapped: index < step.tap.tapped
                            readonly property bool isNext: index === step.tap.tapped
                                                           && !step.tap.finished

                            implicitWidth: syllableLabel.implicitWidth + (isNext ? 12 : 0)
                                           + (modelData.wordEnd ? spaceMetrics.advanceWidth : 0)
                            implicitHeight: syllableLabel.implicitHeight

                            Rectangle {
                                visible: syllableBox.isNext
                                width: syllableLabel.implicitWidth + 12
                                height: parent.height
                                radius: 4
                                color: Kirigami.Theme.highlightColor
                            }

                            QQC2.Label {
                                id: syllableLabel

                                x: syllableBox.isNext ? 6 : 0
                                font.pointSize: 22
                                font.weight: Font.DemiBold
                                text: syllableBox.modelData.text
                                color: syllableBox.isNext ? Kirigami.Theme.highlightedTextColor
                                       : syllableBox.isTapped ? Kirigami.Theme.disabledTextColor
                                       : Kirigami.Theme.textColor
                            }
                        }
                    }
                }

                TextMetrics {
                    id: spaceMetrics

                    font.pointSize: 22
                    font.weight: Font.DemiBold
                    text: " "
                }

                QQC2.Label {
                    objectName: "newTapNextLine"
                    Layout.fillWidth: true
                    horizontalAlignment: Text.AlignHCenter
                    visible: step.tap !== null && step.tap.next.length > 0
                    elide: Text.ElideRight
                    font.pointSize: 12
                    color: Kirigami.Theme.disabledTextColor
                    text: step.tap ? qsTr("next: %1").arg(step.tap.next) : ""
                }

                // The Space key cap; it turns to the highlight colour for
                // 80 ms on every press.
                Rectangle {
                    id: keyCap

                    property bool lit: false

                    function flash() {
                        keyCap.lit = true;
                        flashTimer.restart();
                    }

                    objectName: "newTapKeyCap"
                    Layout.alignment: Qt.AlignHCenter
                    implicitWidth: metrics.keyCapWidth
                    implicitHeight: metrics.keyCapHeight
                    radius: metrics.keyCapRadius
                    color: Kirigami.ColorUtils.linearInterpolation(
                               Kirigami.Theme.backgroundColor, Kirigami.Theme.textColor, 0.20)

                    Rectangle {
                        x: metrics.keyCapBorder
                        y: metrics.keyCapBorder
                        width: parent.width - 2 * metrics.keyCapBorder
                        height: parent.height - metrics.keyCapBorder - metrics.keyCapBottomBorder
                        radius: metrics.keyCapRadius - metrics.keyCapBorder
                        color: keyCap.lit ? windowColors.Kirigami.Theme.highlightColor
                                          : windowColors.Kirigami.Theme.backgroundColor

                        QQC2.Label {
                            anchors.centerIn: parent
                            font.pointSize: 14
                            font.bold: true
                            text: qsTr("Space")
                            color: keyCap.lit ? Kirigami.Theme.highlightedTextColor
                                              : Kirigami.Theme.textColor
                        }
                    }

                    Timer {
                        id: flashTimer

                        interval: 80
                        onTriggered: keyCap.lit = false
                    }
                }

                QQC2.Label {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    horizontalAlignment: Text.AlignHCenter
                    font.pointSize: Kirigami.Theme.smallFont.pointSize
                    color: Kirigami.Theme.disabledTextColor
                    text: qsTr("Press Space at the start of each highlighted syllable and hold it for the note length. Backspace takes the last tap back. Esc stops; the taps are kept.")
                }
            }
        }

        // The lane (UI_SPEC 4.13 step 5): 1 px border above, the tapped
        // notes as bars, the line breaks dashed, the playhead and the time
        // labels every 2 s.
        Rectangle {
            id: lane

            readonly property real labelWidth: Kirigami.Units.gridUnit * 3
            readonly property real trackX: metrics.tapLanePadding + labelWidth
            readonly property real trackWidth: width - trackX - metrics.tapLanePadding
            readonly property real barY: metrics.tapLanePadding + 6
            readonly property real axisY: barY + metrics.newSongLaneBarHeight + 14

            objectName: "newTapLane"
            Layout.fillWidth: true
            implicitHeight: metrics.tapLaneHeight + Kirigami.Units.gridUnit
            color: windowColors.Kirigami.Theme.backgroundColor
            clip: true

            Kirigami.Separator {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
            }

            QQC2.Label {
                x: metrics.tapLanePadding
                y: lane.barY + (metrics.newSongLaneBarHeight - height) / 2
                text: qsTr("tapped")
                font.pointSize: Kirigami.Theme.smallFont.pointSize
                color: Kirigami.Theme.disabledTextColor
            }

            Repeater {
                objectName: "newTapBars"
                model: step.tap ? step.tap.lane.bars : []

                Rectangle {
                    required property var modelData

                    x: lane.trackX + modelData[0] * lane.trackWidth
                    y: lane.barY
                    width: Math.max(2, (modelData[1] - modelData[0]) * lane.trackWidth)
                    height: metrics.newSongLaneBarHeight
                    radius: 2
                    color: Kirigami.Theme.highlightColor
                }
            }

            Repeater {
                model: step.tap ? step.tap.lane.breaks : []

                Column {
                    required property real modelData

                    x: lane.trackX + modelData * lane.trackWidth
                    y: lane.barY - 4
                    spacing: 2

                    Repeater {
                        model: 4

                        Rectangle {
                            width: 1
                            height: 3
                            color: Kirigami.ColorUtils.linearInterpolation(
                                       Kirigami.Theme.backgroundColor, Kirigami.Theme.textColor, 0.20)
                        }
                    }
                }
            }

            // The time axis.
            Rectangle {
                x: lane.trackX
                y: lane.axisY
                width: lane.trackWidth
                height: 1
                color: Kirigami.ColorUtils.linearInterpolation(
                           Kirigami.Theme.backgroundColor, Kirigami.Theme.textColor, 0.10)
            }

            Repeater {
                model: step.tap ? step.tap.lane.labels : []

                QQC2.Label {
                    required property var modelData

                    x: lane.trackX + modelData.x * lane.trackWidth - width / 2
                    y: lane.axisY + 4
                    text: modelData.text
                    font.pointSize: Kirigami.Theme.smallFont.pointSize
                    color: Kirigami.Theme.disabledTextColor
                }
            }

            // The playhead.
            Rectangle {
                visible: step.tap !== null
                x: lane.trackX + (step.tap ? step.tap.lane.playhead : 0) * lane.trackWidth
                y: lane.barY - 8
                width: 1
                height: lane.axisY - lane.barY + 8
                color: Kirigami.Theme.negativeTextColor
            }
        }
    }
}
