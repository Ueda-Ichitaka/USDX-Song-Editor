// About me: the repair timing page (UI_SPEC 4.6, task P7-08), pushed from
// the editor with the Repair timing button or Ctrl+R. The toolbar carries
// the way back to the editor, the exclusive mode buttons (anchor + stretch,
// block move/scale, tap-along, shift #GAP) and the items of the mode
// (UI_SPEC 4.6, 4.7, 4.12): in the anchor mode Play, the pin button (pins
// the current line's start at the playhead, also the A key while the page
// is on top), the track combo and the export button; in the
// block mode Play selection (the block's old span, user decision
// 2026-11-17) and the Snap toggle (Beat by default, user decision
// 2026-11-17); in the shift #GAP mode Play, the Set first note here
// button (the A key there) and the track combo. The overview strip
// (anchor and shift modes) is the SheetBackground in overview mode
// (UI_SPEC 4.6):
// one block per line of the current voice coloured by the health verdict,
// the racing underlays, the vocal activity lane, the anchor flags and the
// time labels; a click makes the line under the pointer current and
// scrolls the sheet there. In the shift mode it carries the range band
// with the two handles that snap to whole lines, the lines outside the
// range dimmed, the G flag and, under the strip, the readout with the line
// under the pointer (time, number, lyrics) and what releasing a dragged
// handle does, otherwise the range. Below sit the three columns (lines
// pane, repair sheet, anchor or shift panel; in the block mode the lines
// pane and the side panel hide and the sheet uses the full width), the
// block bar (UI_SPEC 4.7, block mode only) and the status bar with the
// section's old and previewed end, the block mode's drag hint, the shift
// mode's #GAP or beat shift, the one-undo note and the preview pill.

import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import io.github.ueda_ichitaka.UsdxSongEditor as Usdx
import "format.js" as Time

Kirigami.Page {
    id: root

    objectName: "repairPage"

    // The document, the player, the repair bridge and the application
    // window; Main.qml binds them (the shell owns the dialogs).
    property Usdx.SongDocument document
    property Usdx.Player player
    property Usdx.Repair repair
    property QtObject shell

    readonly property bool songOpen: root.document !== null && root.document.isLoaded

    // The whole-song duration the overview strip draws over: the audio's
    // length when known, else the song's end.
    readonly property real overviewDurationMs:
        root.player && root.player.durationMs > 0
        ? root.player.durationMs
        : (root.document ? root.document.endMs : 0)

    title: qsTr("Repair timing")

    // The Snap toggle of the block mode (UI_SPEC 4.7): Beat by default
    // (user decision 2026-11-17), Off frees the edges; holding Shift
    // turns the snapping off temporarily while an edge is dragged
    // (the sheet's drag reads both, step 3d-3).
    property bool snapBeat: true

    Usdx.Metrics {
        id: metrics
    }

    Usdx.Palette {
        id: appPalette
    }

    // The mode buttons set the repair bridge's mode (0 anchor, 1 block,
    // 2 tap); the checked state follows the bridge so a mode change from
    // elsewhere keeps the buttons honest.
    // openTapAlong opens the tap-along page over the racing section, else
    // over the current line.
    function openTapAlong() {
        if (!root.shell || !root.document) {
            return;
        }
        const section = root.repair && root.repair.sectionFirst >= 0;
        const first = section ? root.repair.sectionFirst : root.document.currentLine;
        const last = section ? root.repair.sectionLast : root.document.currentLine;
        root.shell.showTapAlongPage(first, last);
    }

    // T opens the tap-along page (UI_SPEC 4.8), like the mode button; only
    // while this page is on top, so the editor's T never clashes with it.
    Shortcut {
        sequence: "T"
        enabled: applicationWindow().pageStack.currentItem === root && root.songOpen
        onActivated: root.openTapAlong()
    }

    // canPin tells whether the current line's start can be pinned at the
    // playhead: anchor mode with a song, the player and the repair bridge.
    readonly property bool canPin: root.songOpen && root.player !== null
                                   && root.repair !== null && root.repair.mode === 0

    // pinLineStart pins the current line's start at the playhead (the pin
    // button and the A key, plan 8.6).
    function pinLineStart() {
        if (root.canPin) {
            root.repair.pinCurrentLineAt(root.player.positionMs);
        }
    }

    // canSetFirst tells whether the shift #GAP mode can set the first
    // note's new time at the playhead (UI_SPEC 4.12).
    readonly property bool canSetFirst: root.songOpen && root.player !== null
                                        && root.repair !== null && root.repair.mode === 3

    // setFirstNote sets the shift range's first note at the playhead (the
    // Set first note here button and the A key in the shift mode).
    function setFirstNote() {
        if (root.canSetFirst) {
            root.repair.setShiftTarget(root.player.positionMs);
        }
    }

    // A pins the current line's start at the playhead (plan 8.6, UI_SPEC
    // 4.6 "Play, then press A at a line start") in the anchor mode and sets
    // the first note's new time in the shift mode (UI_SPEC 4.12); only
    // while this page is on top.
    Shortcut {
        sequence: "A"
        enabled: applicationWindow().pageStack.currentItem === root
                 && (root.canPin || root.canSetFirst)
        onActivated: root.repair.mode === 3 ? root.setFirstNote() : root.pinLineStart()
    }

    // The shift #GAP mode's state (the Repair bridge's shiftState hash)
    // and the strip's pointer: the time under the pointer while it hovers
    // the strip, and the line a dragged handle snaps to (-1 otherwise).
    // The track the waveform lane shows: the playing one, or the
    // Waveform setting's fixed track (user decision 2026-12-15); filePath
    // and the setting take part so a new song or choice re-reads it.
    readonly property int laneTrack:
        root.document !== null && root.document.filePath.length >= 0
        && root.document.settingValues.waveform_track !== undefined
        ? root.document.laneTrack(root.player ? root.player.track : 0) : 0
    readonly property bool shiftMode: root.repair !== null && root.repair.mode === 3
    readonly property var shift: root.repair ? root.repair.shiftState : ({})
    property real pointerMs: -1
    property int dragHandle: 0
    property int dragLine: -1

    // overviewEntry finds the strip entry of a global line, or null.
    function overviewEntry(line) {
        const lines = root.repair ? root.repair.overviewLines : [];
        for (let index = 0; index < lines.length; index++) {
            if (lines[index].line === line) {
                return lines[index];
            }
        }
        return null;
    }

    // nearestLine maps a time to the strip entry whose span holds it, or
    // the entry nearest to it; null without lines.
    function nearestLine(ms) {
        const lines = root.repair ? root.repair.overviewLines : [];
        let best = null;
        let bestDistance = Infinity;
        for (let index = 0; index < lines.length; index++) {
            const row = lines[index];
            const distance = ms < row.startMs ? row.startMs - ms
                           : ms > row.endMs ? ms - row.endMs : 0;
            if (distance < bestDistance) {
                best = row;
                bestDistance = distance;
            }
        }
        return best;
    }

    // stripX maps a time to the strip's x.
    function stripX(ms) {
        return root.overviewDurationMs > 0 ? ms / root.overviewDurationMs * strip.width : 0;
    }

    // The range the band shows: the dragged handle's snapped line replaces
    // its edge while it is dragged.
    readonly property int bandFirst:
        root.dragHandle === 1 && root.dragLine >= 0
        ? Math.min(root.dragLine, root.shift.last) : (root.shift.first !== undefined ? root.shift.first : -1)
    readonly property int bandLast:
        root.dragHandle === 2 && root.dragLine >= 0
        ? Math.max(root.dragLine, root.shift.first) : (root.shift.last !== undefined ? root.shift.last : -1)

    function linesText(first, last) {
        return first === last ? qsTr("line %1").arg(first + 1)
                              : qsTr("lines %1 - %2").arg(first + 1).arg(last + 1);
    }

    // releaseText says what releasing the dragged handle does.
    function releaseText() {
        const moving = qsTr("release here: %1 move").arg(root.linesText(root.bandFirst, root.bandLast));
        const staying = [];
        if (root.bandFirst > root.shift.voiceFirst) {
            staying.push(root.linesText(root.shift.voiceFirst, root.bandFirst - 1));
        }
        if (root.bandLast < root.shift.voiceLast) {
            staying.push(root.linesText(root.bandLast + 1, root.shift.voiceLast));
        }
        return staying.length > 0
            ? moving + qsTr(", %1 stay").arg(staying.join(qsTr(" and "))) : moving;
    }

    function setMode(mode) {
        if (root.repair) {
            root.repair.setMode(mode);
        }
    }

    // lineAt maps a strip x in pixels to the global line whose span
    // contains the time, or -1.
    function lineAt(x) {
        if (!root.repair || root.overviewDurationMs <= 0 || strip.width <= 0) {
            return -1;
        }
        const ms = x / strip.width * root.overviewDurationMs;
        const lines = root.repair.overviewLines;
        for (let index = 0; index < lines.length; index++) {
            const row = lines[index];
            if (row.startMs <= ms && ms < row.endMs) {
                return row.line;
            }
        }
        return -1;
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // The toolbar (UI_SPEC 4.6).
        RowLayout {
            objectName: "repairToolbar"

            Layout.fillWidth: true
            spacing: Kirigami.Units.smallSpacing

            QQC2.ToolButton {
                objectName: "repairBackButton"
                icon.name: "go-previous"
                text: qsTr("Editor")
                display: QQC2.AbstractButton.TextBesideIcon
                onClicked: root.shell && root.shell.showEditorPage()
                QQC2.ToolTip.text: qsTr("Back to the editor")
                QQC2.ToolTip.visible: hovered
            }

            Kirigami.Separator {}

            QQC2.ToolButton {
                objectName: "modeAnchorButton"
                checkable: true
                autoExclusive: true
                checked: !root.repair || root.repair.mode === 0
                text: qsTr("Anchor + stretch")
                display: QQC2.AbstractButton.TextBesideIcon
                onToggled: if (checked) root.setMode(0)
            }

            QQC2.ToolButton {
                objectName: "modeBlockButton"
                checkable: true
                autoExclusive: true
                checked: root.repair && root.repair.mode === 1
                text: qsTr("Block move/scale")
                display: QQC2.AbstractButton.TextBesideIcon
                onToggled: if (checked) root.setMode(1)
            }

            QQC2.ToolButton {
                objectName: "modeTapButton"
                checkable: true
                autoExclusive: true
                checked: root.repair && root.repair.mode === 2
                text: qsTr("Tap-along")
                display: QQC2.AbstractButton.TextBesideIcon
                // The tap-along page of its own (UI_SPEC 4.8) over the
                // racing section, else over the current line; the mode
                // buttons keep showing the repair mode.
                onClicked: {
                    checked = Qt.binding(() => root.repair && root.repair.mode === 2);
                    root.openTapAlong();
                }
            }

            QQC2.ToolButton {
                objectName: "modeShiftButton"
                checkable: true
                autoExclusive: true
                checked: root.repair && root.repair.mode === 3
                text: qsTr("Shift #GAP")
                display: QQC2.AbstractButton.TextBesideIcon
                onToggled: if (checked) root.setMode(3)
                QQC2.ToolTip.text: qsTr("Move the whole song or a range of lines by the distance to the first note's true time")
                QQC2.ToolTip.visible: hovered
            }

            Kirigami.Separator {}

            QQC2.ToolButton {
                objectName: "repairPlayButton"
                visible: !root.repair || root.repair.mode === 0 || root.repair.mode === 3
                icon.name: "media-playback-start"
                text: qsTr("Play")
                display: QQC2.AbstractButton.TextBesideIcon
                enabled: root.songOpen && root.player
                onClicked: root.player.toggle()
            }

            QQC2.ToolButton {
                objectName: "pinLineStartButton"
                visible: !root.repair || root.repair.mode === 0
                icon.name: "pin"
                text: qsTr("Pin line start here")
                display: QQC2.AbstractButton.TextBesideIcon
                enabled: root.canPin
                onClicked: root.pinLineStart()
                QQC2.ToolTip.text: qsTr("Pin the current line's start at the playhead (A)")
                QQC2.ToolTip.visible: hovered
            }

            QQC2.ToolButton {
                objectName: "shiftPinButton"
                visible: root.shiftMode
                icon.name: "pin"
                text: qsTr("Set first note here")
                display: QQC2.AbstractButton.TextBesideIcon
                enabled: root.canSetFirst
                onClicked: root.setFirstNote()
                QQC2.ToolTip.text: qsTr("Set the first note's true time at the playhead (A)")
                QQC2.ToolTip.visible: hovered
            }

            QQC2.ToolButton {
                objectName: "playSelectionButton"
                visible: root.repair !== null && root.repair.mode === 1
                icon.name: "media-playback-start"
                text: qsTr("Play selection")
                display: QQC2.AbstractButton.TextBesideIcon
                enabled: root.songOpen && root.player && root.repair
                         && root.repair.mode === 1
                         && root.repair.blockStartMs >= 0
                // The block's old span, so the section can be located
                // before repairing (user decision 2026-11-17).
                onClicked: root.player.playRange(root.repair.blockStartMs,
                                                 root.repair.blockEndMs)
                QQC2.ToolTip.text: qsTr("Play the block's span as it is now")
                QQC2.ToolTip.visible: hovered
            }

            QQC2.Label {
                objectName: "repairTrackLabel"
                visible: root.songOpen && (!root.repair || root.repair.mode === 0 || root.repair.mode === 3)
                text: qsTr("Track")
                font.pointSize: Kirigami.Theme.smallFont.pointSize
                color: root.Kirigami.Theme.disabledTextColor
            }

            QQC2.ComboBox {
                id: repairTrackCombo

                objectName: "repairTrackCombo"
                visible: root.songOpen && (!root.repair || root.repair.mode === 0 || root.repair.mode === 3)
                textRole: "label"
                model: [
                    { label: qsTr("Mix"), available: root.document ? root.document.audioPresent : false },
                    { label: qsTr("Vocals"), available: root.document ? root.document.hasVocals : false },
                    { label: qsTr("Instrumental"), available: root.document ? root.document.hasInstrumental : false }
                ]
                enabled: root.document && root.document.canTrack
                currentIndex: root.player ? root.player.track : 0
                onActivated: function(index) {
                    root.player.setTrack(index);
                    repairTrackCombo.currentIndex = Qt.binding(function() {
                        return root.player ? root.player.track : 0;
                    });
                }
                delegate: QQC2.ItemDelegate {
                    required property var modelData
                    required property int index

                    text: modelData.label
                    highlighted: repairTrackCombo.highlightedIndex === index
                    enabled: modelData.available
                    width: repairTrackCombo.width
                }
            }

            Item {
                Layout.fillWidth: true
            }

            // The block mode's Snap toggle (UI_SPEC 4.7), Beat by
            // default (user decision 2026-11-17); Shift overrides it
            // temporarily while an edge is dragged.
            RowLayout {
                objectName: "repairSnapGroup"
                visible: root.repair && root.repair.mode === 1
                spacing: 6

                QQC2.Label {
                    text: qsTr("Snap")
                    color: root.Kirigami.Theme.disabledTextColor
                }

                QQC2.ToolButton {
                    objectName: "snapBeatButton"
                    checkable: true
                    autoExclusive: true
                    flat: true
                    checked: root.snapBeat
                    text: qsTr("Beat")
                    onToggled: if (checked) root.snapBeat = true
                }

                QQC2.ToolButton {
                    objectName: "snapOffButton"
                    checkable: true
                    autoExclusive: true
                    flat: true
                    checked: !root.snapBeat
                    text: qsTr("Off")
                    onToggled: if (checked) root.snapBeat = false
                }
            }

            QQC2.ToolButton {
                objectName: "exportAnchorsButton"
                visible: !root.repair || root.repair.mode === 0
                icon.name: "document-export"
                text: qsTr("Export anchors.txt…")
                display: QQC2.AbstractButton.TextBesideIcon
                enabled: root.songOpen && root.repair
                // The window's Export anchors dialog (UI_SPEC 5.5).
                onClicked: root.shell.showExportAnchorsDialog()
            }
        }

        // The overview strip (UI_SPEC 4.6): the SheetBackground in
        // overview mode with the caption above, 8 px padding and a
        // 1 px border below.
        Rectangle {
            objectName: "repairOverviewStrip"
            visible: !root.repair || root.repair.mode === 0 || root.repair.mode === 3

            Layout.fillWidth: true
            implicitHeight: stripCaption.implicitHeight + strip.height
                            + (shiftReadout.visible ? shiftReadout.height + 2 : 0)
                            + 2 * 8 + 1
            color: root.Kirigami.Theme.backgroundColor

            QQC2.Label {
                id: stripCaption

                objectName: "repairOverviewCaption"
                x: 8
                y: 8
                font.pointSize: Kirigami.Theme.smallFont.pointSize
                color: root.Kirigami.Theme.disabledTextColor
                text: root.shiftMode
                      ? qsTr("Whole song: one block per line, the vocal activity of the #VOCALS track below. Drag the handles to choose the lines that move.")
                      : qsTr("Whole song: one block per line, the vocal activity of the #VOCALS track below")
            }

            Item {
                id: strip

                objectName: "repairOverviewItem"
                x: 8
                y: stripCaption.implicitHeight + 8
                width: parent.width - 2 * 8
                height: 64

                Usdx.SheetBackground {
                    id: overviewSheet

                    objectName: "repairOverviewBackground"
                    anchors.fill: parent
                    overview: true
                    audioPath: root.songOpen && root.document
                               ? root.document.audioPath(root.laneTrack) : ""
                    vocalsPath: root.songOpen && root.document
                                ? root.document.audioPath(1) : ""
                    overviewDurationMs: root.overviewDurationMs
                    overviewLines: root.repair ? root.repair.overviewLines : []
                    overviewRacing: root.repair ? root.repair.racingSections : []
                    overviewAnchors: root.repair && !root.shiftMode ? root.repair.overviewAnchors : []
                    viewBackgroundColor: root.Kirigami.Theme.backgroundColor
                    headerBackgroundColor: root.Kirigami.Theme.backgroundColor
                    windowBackgroundColor: root.Kirigami.Theme.backgroundColor
                    textColor: root.Kirigami.Theme.textColor
                    disabledTextColor: root.Kirigami.Theme.disabledTextColor
                    positiveColor: root.Kirigami.Theme.positiveTextColor
                    neutralColor: root.Kirigami.Theme.neutralTextColor
                    negativeColor: root.Kirigami.Theme.negativeTextColor
                    anchorColor: appPalette.anchor
                    anchorTextColor: appPalette.anchorText
                    waveformColor: appPalette.waveform
                    activityColor: appPalette.vocalActivity
                    smallFont: Kirigami.Theme.smallFont
                    smallDemiFont: Qt.font({
                        family: Kirigami.Theme.smallFont.family,
                        pointSize: Kirigami.Theme.smallFont.pointSize,
                        weight: Font.DemiBold
                    })

                    // A click makes the line under the pointer current and
                    // scrolls the sheet there (the sheet follows the
                    // document's shared view).
                    MouseArea {
                        objectName: "repairOverviewMouse"
                        anchors.fill: parent
                        enabled: root.songOpen && root.document
                        // The shift mode's readout names the line under
                        // the pointer (UI_SPEC 4.12).
                        hoverEnabled: root.shiftMode
                        onClicked: function(mouse) {
                            const line = root.lineAt(mouse.x);
                            if (line >= 0) {
                                root.document.goToLine(line);
                            }
                        }
                        onPositionChanged: function(mouse) {
                            if (root.shiftMode && strip.width > 0) {
                                root.pointerMs = mouse.x / strip.width * root.overviewDurationMs;
                            }
                        }
                        onContainsMouseChanged: {
                            if (!containsMouse && root.dragHandle === 0) {
                                root.pointerMs = -1;
                            }
                        }
                    }
                }

                // The shift #GAP mode's range over the strip (UI_SPEC
                // 4.12): the lines outside it dimmed, the band with its
                // border, the two handles that snap to lines, the G flag
                // and, while a handle is dragged, the pointer line.
                Item {
                    id: shiftStripOverlay

                    readonly property var firstEntry: root.overviewEntry(root.bandFirst)
                    readonly property var lastEntry: root.overviewEntry(root.bandLast)
                    readonly property real bandStart:
                        firstEntry ? root.stripX(firstEntry.startMs) - 3 : 0
                    readonly property real bandEnd:
                        lastEntry ? root.stripX(lastEntry.endMs) + 3 : 0

                    objectName: "shiftStripOverlay"
                    anchors.fill: parent
                    visible: root.shiftMode && firstEntry !== null && lastEntry !== null

                    Rectangle {
                        width: Math.max(0, shiftStripOverlay.bandStart)
                        height: 48
                        color: root.Kirigami.Theme.backgroundColor
                        opacity: 0.45
                    }

                    Rectangle {
                        x: shiftStripOverlay.bandEnd
                        width: Math.max(0, parent.width - x)
                        height: 48
                        color: root.Kirigami.Theme.backgroundColor
                        opacity: 0.45
                    }

                    Rectangle {
                        objectName: "shiftRangeBand"
                        x: shiftStripOverlay.bandStart
                        y: 2
                        width: Math.max(2, shiftStripOverlay.bandEnd - shiftStripOverlay.bandStart)
                        height: 44
                        radius: 3
                        color: Qt.rgba(root.Kirigami.Theme.highlightColor.r,
                                       root.Kirigami.Theme.highlightColor.g,
                                       root.Kirigami.Theme.highlightColor.b, 0.12)
                        border.width: 1
                        border.color: root.Kirigami.Theme.highlightColor
                    }

                    // The G flag at the new first note, or the old one at
                    // 45 % while unset.
                    Item {
                        objectName: "shiftStripFlag"
                        readonly property real ms: root.shift.targetMs >= 0
                                                   ? root.shift.targetMs : root.shift.oldFirstMs
                        x: root.stripX(ms)
                        width: 16
                        height: 46
                        visible: ms >= 0
                        opacity: root.shift.targetMs >= 0 ? 1 : 0.45

                        Rectangle {
                            width: 1.6
                            height: parent.height
                            color: appPalette.anchor
                        }

                        Rectangle {
                            width: 16
                            height: 12
                            radius: 2
                            color: appPalette.anchor

                            QQC2.Label {
                                anchors.centerIn: parent
                                font.pointSize: Kirigami.Theme.smallFont.pointSize
                                font.weight: Font.Bold
                                color: appPalette.anchorText
                                text: "G"
                            }
                        }
                    }

                    // The pointer line while a handle is dragged.
                    Rectangle {
                        objectName: "shiftPointerLine"
                        visible: root.dragHandle !== 0 && root.pointerMs >= 0
                        x: root.stripX(root.pointerMs)
                        width: 1
                        height: 50
                        color: root.Kirigami.Theme.textColor
                        opacity: 0.7
                    }

                    // A handle snaps its edge to the line under the
                    // pointer while it is dragged; the release sets the
                    // range.
                    component RangeHandle: MouseArea {
                        id: handleArea

                        // 1 the start handle, 2 the end handle.
                        property int handle: 1

                        x: (handle === 1 ? shiftStripOverlay.bandStart
                                         : shiftStripOverlay.bandEnd) - width / 2
                        y: 6
                        width: 14
                        height: 36
                        cursorShape: Qt.SizeHorCursor
                        enabled: root.songOpen && root.repair !== null

                        Rectangle {
                            anchors.centerIn: parent
                            width: 8
                            height: 36
                            radius: 3
                            color: root.Kirigami.Theme.textColor
                        }

                        function follow(mouse) {
                            const at = mapToItem(strip, mouse.x, mouse.y);
                            root.pointerMs = Math.max(0, at.x / strip.width
                                                      * root.overviewDurationMs);
                            const entry = root.nearestLine(root.pointerMs);
                            if (entry && entry.line !== root.dragLine) {
                                root.dragLine = entry.line;
                                // The sheet follows the dragged edge.
                                root.document.goToLine(entry.line);
                            }
                        }

                        onPressed: function(mouse) {
                            root.dragHandle = handleArea.handle;
                            root.dragLine = -1;
                            follow(mouse);
                        }
                        onPositionChanged: function(mouse) {
                            if (pressed) {
                                follow(mouse);
                            }
                        }
                        onReleased: {
                            const first = root.bandFirst;
                            const last = root.bandLast;
                            root.dragHandle = 0;
                            root.dragLine = -1;
                            root.pointerMs = -1;
                            if (first >= 0 && last >= first) {
                                root.repair.setShiftRange(first, last);
                            }
                        }
                        onCanceled: {
                            root.dragHandle = 0;
                            root.dragLine = -1;
                            root.pointerMs = -1;
                        }
                    }

                    RangeHandle {
                        objectName: "shiftStartDrag"
                        handle: 1
                    }

                    RangeHandle {
                        objectName: "shiftEndDrag"
                        handle: 2
                    }
                }
            }

            // The readout under the strip (UI_SPEC 4.12): the line under
            // the pointer with its time and lyrics, and what releasing a
            // dragged handle does; otherwise the range.
            Rectangle {
                id: shiftReadout

                readonly property var pointed:
                    root.pointerMs >= 0 ? root.nearestLine(root.pointerMs) : null

                objectName: "shiftReadout"
                visible: root.shiftMode
                x: 8
                y: strip.y + strip.height + 2
                width: parent.width - 2 * 8
                height: readoutRow.implicitHeight + 8
                radius: 3
                color: root.Kirigami.Theme.alternateBackgroundColor

                RowLayout {
                    id: readoutRow

                    anchors.fill: parent
                    anchors.leftMargin: 8
                    anchors.rightMargin: 8
                    spacing: Kirigami.Units.smallSpacing * 2

                    QQC2.Label {
                        color: root.Kirigami.Theme.disabledTextColor
                        text: shiftReadout.pointed ? qsTr("Pointer") : qsTr("Range")
                    }

                    QQC2.Label {
                        visible: shiftReadout.pointed !== null
                        font.family: Kirigami.Theme.fixedWidthFont.family
                        font.weight: Font.DemiBold
                        text: Time.longTime(Math.max(0, root.pointerMs))
                    }

                    QQC2.Label {
                        visible: shiftReadout.pointed !== null
                        color: root.Kirigami.Theme.disabledTextColor
                        text: shiftReadout.pointed
                              ? qsTr("line %1").arg(shiftReadout.pointed.line + 1) : ""
                    }

                    QQC2.Label {
                        objectName: "shiftReadoutLine"
                        visible: shiftReadout.pointed !== null
                        Layout.fillWidth: root.dragHandle === 0
                        elide: Text.ElideRight
                        font.weight: Font.DemiBold
                        text: shiftReadout.pointed ? shiftReadout.pointed.text : ""
                    }

                    QQC2.Label {
                        objectName: "shiftReadoutRange"
                        visible: shiftReadout.pointed === null && root.shift.first >= 0
                        font.weight: Font.DemiBold
                        text: root.shift.first >= 0
                              ? qsTr("Lines %1 - %2").arg(root.shift.first + 1)
                                                     .arg(root.shift.last + 1)
                              : ""
                    }

                    QQC2.Label {
                        visible: shiftReadout.pointed === null && root.shift.first >= 0
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        color: root.Kirigami.Theme.disabledTextColor
                        text: {
                            if (root.shift.first === undefined || root.shift.first < 0) {
                                return "";
                            }
                            const whole = root.shift.first === root.shift.voiceFirst
                                          && root.shift.last === root.shift.voiceLast;
                            let text = (whole ? qsTr("whole song") + " \u00b7 " : "")
                                       + Time.longTime(root.shift.rangeStartMs) + " - "
                                       + Time.longTime(root.shift.rangeEndMs);
                            if (root.repair.hasPreview) {
                                text += " " + qsTr("becomes %1 - %2")
                                    .arg(Time.longTime(root.shift.rangeStartMs + root.shift.appliedMs))
                                    .arg(Time.longTime(root.shift.rangeEndMs + root.shift.appliedMs));
                            }
                            return text;
                        }
                    }

                    Item {
                        visible: root.dragHandle !== 0
                        Layout.fillWidth: true
                    }

                    QQC2.Label {
                        objectName: "shiftReleaseText"
                        visible: root.dragHandle !== 0 && root.bandFirst >= 0
                        color: root.Kirigami.Theme.disabledTextColor
                        text: visible ? root.releaseText() : ""
                    }
                }
            }

            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                height: 1
                color: root.Kirigami.Theme.alternateBackgroundColor
            }
        }

        // The three columns (UI_SPEC 4.6): lines pane 260 px, the repair
        // sheet, the anchor panel 280 px.
        RowLayout {
            objectName: "repairColumns"

            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0

            Item {
                objectName: "repairLinesPaneHost"

                Layout.preferredWidth: 260
                Layout.fillHeight: true
                visible: !root.repair || root.repair.mode === 0 || root.repair.mode === 3

                Usdx.LinesPane {
                    anchors.fill: parent
                    document: root.document
                    linesModel: root.document ? root.document.linesModel : null
                    shiftFirst: root.shiftMode && root.shift.first >= 0 ? root.shift.first : -1
                    shiftLast: root.shiftMode && root.shift.last >= 0 ? root.shift.last : -1
                    shiftSet: root.shiftMode && root.shift.targetMs >= 0
                }
            }

            Usdx.RepairSheet {
                objectName: "repairSheetHost"

                Layout.fillWidth: true
                Layout.fillHeight: true
                document: root.document
                player: root.player
                repair: root.repair
                songOpen: root.songOpen
                snapBeat: root.snapBeat
            }

            Usdx.AnchorPanel {
                objectName: "anchorPanelHost"

                Layout.preferredWidth: 280
                Layout.fillHeight: true
                visible: root.repair && root.repair.mode === 0
                repair: root.repair
            }

            Usdx.ShiftPanel {
                objectName: "shiftPanel"

                Layout.preferredWidth: 280
                Layout.fillHeight: true
                visible: root.shiftMode
                repair: root.repair
            }
        }

        // The block bar (UI_SPEC 4.7) under the sheet, only in the
        // block mode (the lines pane and the anchor panel hide there,
        // the sheet uses the full width).
        Usdx.BlockBar {
            objectName: "blockBar"

            Layout.fillWidth: true
            visible: root.repair && root.repair.mode === 1
            repair: root.repair
        }

        // The status bar (UI_SPEC 4.6): the section's old and previewed
        // end, the one-undo note and the preview pill.
        RowLayout {
            objectName: "repairStatusBar"

            Layout.fillWidth: true
            spacing: Kirigami.Units.largeSpacing

            QQC2.Label {
                objectName: "repairSectionStatus"
                visible: root.repair && root.repair.mode === 0
                         && root.repair.sectionStartMs >= 0
                elide: Text.ElideRight
                font.pointSize: Kirigami.Theme.smallFont.pointSize
                text: root.repair && root.repair.mode === 0
                      && root.repair.sectionStartMs >= 0
                      ? qsTr("Section %1 - %2 becomes %3 - %4")
                          .arg(Time.longTime(root.repair.sectionStartMs))
                          .arg(Time.longTime(root.repair.sectionEndMs))
                          .arg(Time.longTime(root.repair.sectionStartMs))
                          .arg(Time.longTime(root.repair.sectionNewEndMs))
                      : ""
            }

            QQC2.Label {
                objectName: "repairBlockHint"
                visible: root.repair && root.repair.mode === 1
                elide: Text.ElideRight
                Layout.maximumWidth: root.width / 2
                font.pointSize: Kirigami.Theme.smallFont.pointSize
                text: qsTr("Drag the block body to move it, drag an edge to scale it from the opposite edge. Hold Shift to turn snapping off.")
            }

            QQC2.Label {
                objectName: "repairShiftStatus"
                visible: root.shiftMode && root.shift.first >= 0
                elide: Text.ElideRight
                font.pointSize: Kirigami.Theme.smallFont.pointSize
                textFormat: Text.StyledText
                text: {
                    if (!visible) {
                        return "";
                    }
                    if (root.shift.targetMs < 0 || root.shift.kind < 0) {
                        return "#GAP <b>" + qsTr("%1 ms").arg(Math.round(root.document.gapMs * 1000) / 1000)
                               + "</b>" + (root.player
                                           ? "&nbsp;&nbsp;&nbsp;" + qsTr("Playhead <b>%1</b>")
                                               .arg(Time.longTime(root.player.positionMs))
                                           : "");
                    }
                    if (root.shift.kind === 0) {
                        return qsTr("#GAP <b>%1</b> becomes <b>%2 ms</b>")
                            .arg(Math.round(root.shift.oldGapMs * 1000) / 1000)
                            .arg(Math.round(root.shift.newGapMs * 1000) / 1000);
                    }
                    return qsTr("Lines <b>%1 - %2</b> move <b>%3 beats</b>")
                        .arg(root.shift.first + 1).arg(root.shift.last + 1)
                        .arg((root.shift.beats < 0 ? "-" : "+") + Math.abs(root.shift.beats));
                }
            }

            QQC2.Label {
                objectName: "repairUndoNote"
                font.pointSize: Kirigami.Theme.smallFont.pointSize
                color: root.Kirigami.Theme.disabledTextColor
                text: qsTr("Apply is one undo step")
            }

            Item {
                Layout.fillWidth: true
            }

            Rectangle {
                objectName: "repairPreviewPill"
                visible: root.repair && root.repair.hasPreview
                radius: height / 2
                implicitWidth: previewPillLabel.implicitWidth + 2 * Kirigami.Units.smallSpacing
                implicitHeight: previewPillLabel.implicitHeight + 4
                color: root.Kirigami.Theme.highlightColor

                QQC2.Label {
                    id: previewPillLabel

                    anchors.centerIn: parent
                    font.pointSize: Kirigami.Theme.smallFont.pointSize
                    color: root.Kirigami.Theme.highlightedTextColor
                    text: qsTr("preview")
                }
            }
        }
    }
}
