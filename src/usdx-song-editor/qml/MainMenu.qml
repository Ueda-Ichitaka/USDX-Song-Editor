// About me: the main menu of the shell (UI_SPEC 4.2): an isMenu
// Kirigami.GlobalDrawer owned by the application window and opened by the
// toolbar's Main menu button. New Song… (Ctrl+N) opens the New song page
// (UI_SPEC 4.13) first. It carries the file, edit and navigation
// actions with their shortcuts, the song end actions (End Song at Playhead
// writes #END there and removes the notes after it, Remove Song End drops
// #END; user decision 2026-11-15) and the Open Recent submenu, which rebuilds
// itself from the recent songs model whenever the list changes. Keyboard
// Shortcuts (F1) opens the shortcuts page (UI_SPEC 4.11) and Settings
// (Ctrl+,) the Settings page (UI_SPEC 4.10). Follow Playhead is a checkable
// entry for the remembered setting that scrolls the sheet with the playhead
// during playback. Song Properties opens the Song properties page
// (UI_SPEC 4.9); Repair Timing (Ctrl+R, the only
// binding of that key) opens the repair page and Export Anchors opens the
// window's Export anchors dialog over the page on top.

import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import io.github.ueda_ichitaka.UsdxSongEditor as Usdx

Kirigami.GlobalDrawer {
    id: drawer

    // The application window, which owns the document, the dialogs and the
    // page stack.
    property QtObject shell

    // One Open Recent entry, created for each recent song when the submenu
    // rebuilds; an inline component is a type, so the entries are created
    // through recentActionComponent below.
    component RecentAction: Kirigami.Action {
        required property var entry

        objectName: "recentSongAction"
        text: entry.title
        icon.name: "audio-x-generic"
        enabled: entry.exists
        onTriggered: drawer.shell.openSong(entry.pathUrl)
    }

    Component {
        id: recentActionComponent

        RecentAction {}
    }

    // The submenu refills whenever the recent list changes; a reset also
    // covers a reordered list of the same length.
    Connections {
        target: drawer.shell ? drawer.shell.songDocument.recentModel : null
        function onModelReset() {
            openRecentAction.rebuild();
        }
    }

    isMenu: true

    // Kirigami's GlobalDrawer sets `enabled: !isMenu`, which disables the
    // whole popup content in menu mode: every item renders with the disabled
    // palette and no item is clickable (reproduced in a window grab and
    // reported on the real desktop). The menu must stay interactive, so the
    // inherited binding is overridden here.
    enabled: true

    actions: [
        Kirigami.Action {
            text: qsTr("New Song…")
            icon.name: "document-new"
            shortcut: "Ctrl+N"
            onTriggered: drawer.shell.showNewSongPage("")
        },
        Kirigami.Action {
            text: qsTr("Open…")
            icon.name: "document-open"
            shortcut: "Ctrl+O"
            onTriggered: drawer.shell.openFileDialog()
        },
        Kirigami.Action {
            id: openRecentAction

            text: qsTr("Open Recent")
            icon.name: "document-open-recent"
            visible: drawer.shell && drawer.shell.songDocument.recentCount > 0

            // The submenu holds one action per recent song, rebuilt whenever
            // the list changes; the entries below are the static separator
            // and the Clear List action.
            function rebuild() {
                const stale = children.filter(
                    child => child.objectName === "recentSongAction");
                children = children.filter(
                    child => child.objectName !== "recentSongAction");
                for (const child of stale) {
                    child.destroy();
                }
                if (!drawer.shell) {
                    return;
                }
                const model = drawer.shell.songDocument.recentModel;
                const count = drawer.shell.songDocument.recentCount;
                for (let index = 0; index < count; index++) {
                    const entry = model.entry(index);
                    children.push(
                        recentActionComponent.createObject(drawer, { entry: entry }));
                }
            }

            Kirigami.Action {
                separator: true
            }

            Kirigami.Action {
                icon.name: "edit-delete"
                text: qsTr("Clear List")
                onTriggered: drawer.shell.songDocument.clearRecentList()
            }
        },
        Kirigami.Action {
            text: qsTr("Save")
            icon.name: "document-save"
            shortcut: "Ctrl+S"
            enabled: drawer.shell && drawer.shell.songDocument.canSave
            onTriggered: drawer.shell.saveSong()
        },
        Kirigami.Action {
            text: qsTr("Save As…")
            icon.name: "document-save-as"
            shortcut: "Ctrl+Shift+S"
            enabled: drawer.shell && drawer.shell.songDocument.canSaveAs
            onTriggered: drawer.shell.openSaveAsDialog()
        },
        Kirigami.Action {
            text: qsTr("Reload from Disk")
            icon.name: "view-refresh"
            enabled: drawer.shell && drawer.shell.songDocument.isLoaded
            onTriggered: drawer.shell.requestReload()
        },
        Kirigami.Action {
            separator: true
        },
        Kirigami.Action {
            objectName: "followPlayheadAction"
            text: qsTr("Follow Playhead")
            icon.name: "media-seek-forward"
            checkable: true
            checked: drawer.shell !== null && drawer.shell.songDocument.settingValues.follow_playhead === true
            onTriggered: {
                drawer.shell.songDocument.setSetting("follow_playhead", checked);
                checked = Qt.binding(() => drawer.shell !== null
                                     && drawer.shell.songDocument.settingValues.follow_playhead === true);
            }
        },
        Kirigami.Action {
            separator: true
        },
        Kirigami.Action {
            objectName: "endSongAction"
            text: qsTr("End Song at Playhead")
            icon.name: "edit-cut"
            enabled: drawer.shell && drawer.shell.songDocument.isLoaded
                     && !drawer.shell.songDocument.readOnly
                     && drawer.shell.player.positionMs > 0
            onTriggered: drawer.shell.songDocument.endSongAt(drawer.shell.player.positionMs)
        },
        Kirigami.Action {
            objectName: "removeSongEndAction"
            text: qsTr("Remove Song End")
            icon.name: "edit-undo"
            enabled: drawer.shell && drawer.shell.songDocument.isLoaded
                     && !drawer.shell.songDocument.readOnly
                     && drawer.shell.songDocument.endMs > 0
            onTriggered: drawer.shell.songDocument.removeSongEnd()
        },
        Kirigami.Action {
            separator: true
        },
        Kirigami.Action {
            text: qsTr("Song Properties")
            icon.name: "document-properties"
            enabled: drawer.shell && drawer.shell.songDocument.canProperties
            onTriggered: drawer.shell.showPropertiesPage()
        },
        Kirigami.Action {
            text: qsTr("Repair Timing")
            icon.name: "tools-wizard"
            shortcut: "Ctrl+R"
            enabled: drawer.shell && drawer.shell.songDocument.canRepair
            onTriggered: drawer.shell.showRepairPage()
        },
        Kirigami.Action {
            objectName: "exportAnchorsAction"
            text: qsTr("Export Anchors for the Factory…")
            icon.name: "document-export"
            enabled: drawer.shell && drawer.shell.songDocument.canExportAnchors
            onTriggered: drawer.shell.showExportAnchorsDialog()
        },
        Kirigami.Action {
            separator: true
        },
        Kirigami.Action {
            objectName: "settingsAction"
            text: qsTr("Settings")
            icon.name: "settings-configure"
            shortcut: "Ctrl+,"
            onTriggered: drawer.shell.showSettingsPage()
        },
        Kirigami.Action {
            objectName: "shortcutsAction"
            text: qsTr("Keyboard Shortcuts")
            icon.name: "help-keybord-shortcuts"
            shortcut: "F1"
            onTriggered: drawer.shell.showShortcutsPage()
        },
        Kirigami.Action {
            text: qsTr("About USDX Song Editor")
            icon.name: "help-about"
            onTriggered: drawer.shell.showAboutPage()
        },
        Kirigami.Action {
            text: qsTr("Quit")
            icon.name: "application-exit"
            shortcut: "Ctrl+Q"
            onTriggered: drawer.shell.requestQuit()
        }
    ]
}
