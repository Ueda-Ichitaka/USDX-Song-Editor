// About me: the root window of the USDX Song Editor (UI_SPEC 2.6). It owns
// the SongDocument bridge with its models, the Player bridge, the main menu
// drawer and the editor page, and orchestrates the guarded transitions of
// UI_SPEC 5.1 and 5.2: before opening another song, reloading or closing, a
// dirty song asks through the Save changes? dialog; a save that hits an
// external change asks through the Song changed on disk dialog; open and
// reload failures show the Cannot open song dialog. It also restores and
// remembers the window size, checks the file on disk when the window becomes
// active again, and accepts .txt drops on the window. The About, Keyboard
// Shortcuts, Settings, Song properties, Repair and Tap-along pages are
// created once and pushed onto the page stack as items.
// The Export anchors dialog (UI_SPEC 5.5) belongs to the window, so the main
// menu opens it over any page and the repair page's button uses the same one.
// The New song page (UI_SPEC 4.13) opens behind the Save changes? guard, from
// the menu, the toolbars, the start screen and an audio file dropped on the
// start screen; files dropped while it is shown fill its rows. Cancel, Esc
// and closing the window ask with the Discard the new song? dialog (5.8)
// while it holds lyrics or taps; while Create song writes the folder the
// page stays and the window does not close.

import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Dialogs as FileDialogs
import QtQuick.Layouts
import QtCore
import org.kde.kirigami as Kirigami
import io.github.ueda_ichitaka.UsdxSongEditor as Usdx
import "format.js" as Time

Kirigami.ApplicationWindow {
    id: root

    property Usdx.LinesModel linesModel: Usdx.LinesModel {
        objectName: "linesModel"
        document: root.songDocument
    }
    property Usdx.NotesModel notesModel: Usdx.NotesModel {
        objectName: "notesModel"
        document: root.songDocument
    }
    property Usdx.PhraseEndsModel phraseEndsModel: Usdx.PhraseEndsModel {
        objectName: "phraseEndsModel"
        document: root.songDocument
    }
    property Usdx.RecentSongsModel recentModel: Usdx.RecentSongsModel {
        objectName: "recentModel"
        document: root.songDocument
    }
    property Usdx.Player player: Usdx.Player {
        objectName: "player"
        document: root.songDocument
    }

    // The application state, exposed for the self-test helper and the pages.
    property Usdx.SongDocument songDocument: Usdx.SongDocument {
        objectName: "songDocument"
        linesModel: root.linesModel
        notesModel: root.notesModel
        phraseEndsModel: root.phraseEndsModel
        recentModel: root.recentModel
    }

    // The player follows every opened song, so the Track combo shows the
    // track chosen for it before any playback.
    Connections {
        target: root.songDocument
        function onSongLoaded() {
            root.player.followDocument();
            if (root.repairPageItem && root.repairPageItem.visible) {
                root.repair.refresh();
            }
        }
        // The repair page's header, section and preview follow the
        // current line while the page is shown.
        function onCurrentLineChanged() {
            if (root.repairPageItem && root.repairPageItem.visible) {
                root.repair.refresh();
            }
        }
    }

    // The repair page's pending state and the tap-along session; the
    // repair page (task P7-08) reads and drives them.
    property Usdx.Repair repair: Usdx.Repair {
        objectName: "repair"
        document: root.songDocument
    }
    property Usdx.TapSession tapSession: Usdx.TapSession {
        objectName: "tapSession"
        document: root.songDocument
        player: root.player
    }

    // The new-song draft behind the New song page (task P10-06).
    property Usdx.NewSong newSong: Usdx.NewSong {
        objectName: "newSong"

        // Create song wrote the song: the page closes without asking, the
        // editor opens it (the Save changes? guard ran before the page
        // opened), marks the notes with a borrowed pitch for review and
        // shows the pitch overlay for this song (UI_SPEC 4.13 "After
        // Create").
        onSongCreated: (url, borrowed) => {
            root.afterDiscard = () => {
                if (root.songDocument.open(url)) {
                    root.songDocument.markForReview(borrowed);
                }
            };
            root.closeNewSongPage();
        }
    }

    // The action after the Discard the new song? dialog's Discard, else
    // null (the page just closes).
    property var afterDiscard: null

    // The action waiting behind a Save changes? or Song changed on disk
    // dialog; null while no transition is pending.
    property var pendingAction: null

    width: root.songDocument.windowWidth
    height: root.songDocument.windowHeight
    minimumWidth: 960
    minimumHeight: 600
    title: root.newSongPageItem && root.pageStack.currentItem === root.newSongPageItem
           ? qsTr("New song · USDX Song Editor") : root.songDocument.windowTitle

    pageStack.globalToolBar.style: Kirigami.ApplicationHeaderStyle.None
    // The page stack must stay single-column: Kirigami's PageRow switches to
    // a wide two-column mode when the window fits two default columns, which
    // keeps the editor visible beside a pushed page. defaultColumnWidth is
    // bound so the wide mode's condition can never hold.
    pageStack.defaultColumnWidth: root.width / 2 + 1
    pageStack.initialPage: Usdx.EditorPage {
        document: root.songDocument
        player: root.player
        shell: root
    }

    globalDrawer: Usdx.MainMenu {
        shell: root
    }

    // One shell instance per QML file would be wasteful; the dialogs need
    // the theme only through Kirigami itself, so no palette lives here.

    // The guarded transition helpers. A transition starts with the
    // document's decision, parks the follow-up action in pendingAction when
    // a dialog asks first, and runs it when the dialog lets it continue.

    function runPending() {
        const action = root.pendingAction;
        root.pendingAction = null;
        if (action) {
            action();
        }
    }

    // continueTransition reacts to a dialog outcome: a continue runs the
    // pending action, a changed-on-disk ask opens that dialog and keeps the
    // pending action, a stop drops it.
    function continueTransition(kind) {
        if (kind === Usdx.SongDocument.TransitionKind.Continue) {
            root.runPending();
        } else if (kind === Usdx.SongDocument.TransitionKind.AskChangedOnDisk) {
            changedOnDiskDialog.open();
        } else {
            root.pendingAction = null;
        }
    }

    // requestTransition guards `action` with the Save changes? dialog when
    // the song has unsaved changes (UI_SPEC 5.1).
    function requestTransition(action) {
        const kind = root.songDocument.transitionStart();
        if (kind === Usdx.SongDocument.TransitionKind.Continue) {
            action();
        } else if (kind === Usdx.SongDocument.TransitionKind.AskSaveChanges) {
            root.pendingAction = action;
            saveChangesDialog.open();
        }
    }

    function requestOpen(url) {
        root.requestTransition(() => root.songDocument.open(url));
    }

    function openSong(url) {
        // Recent songs were already guarded by the menu or the start screen
        // clicks; the entry still goes through the guard so both behave the
        // same.
        root.requestOpen(url);
    }

    function requestReload() {
        root.requestTransition(() => {
            const kind = root.songDocument.transitionReload();
            root.continueTransition(kind);
        });
    }

    function openFileDialog() {
        // Start in the folder of the current song, else of the most recent
        // song, else the home folder (UI_SPEC 5.3); the FileDialog has no
        // opened signal, so the folder is set right before it opens.
        const document = root.songDocument;
        let folder = "";
        if (document.isLoaded) {
            folder = Time.folderUrlOf(document.filePath);
        } else if (document.recentCount > 0) {
            folder = Time.folderUrlOf(document.recentModel.entry(0).pathUrl);
        }
        if (folder.length === 0) {
            folder = StandardPaths.writableLocation(
                StandardPaths.HomeLocation).toString();
        }
        openDialog.currentFolder = folder;
        openDialog.open();
    }

    function openSaveAsDialog() {
        saveAsDialog.open();
    }

    function saveSong() {
        if (root.songDocument.save()) {
            root.notifySaved();
        }
    }

    function notifySaved() {
        const backup = root.songDocument.takeLastBackup();
        const message = backup.length > 0
            ? qsTr("Saved. Backup written to \"%1\".").arg(backup)
            : qsTr("Saved");
        root.showPassiveNotification(message, 2000);
    }

    // The pushed pages exist once, created on first use with the window's
    // content item as parent and pushed as items: Kirigami's PageRow
    // creates a pushed Component under a non-item parent, which Qt reports
    // as a warning, and a popped item page goes back to its parent hidden,
    // ready for the next push.
    property Item aboutPageItem: null
    property Item shortcutsPageItem: null
    property Item settingsPageItem: null
    property Item propertiesPageItem: null
    property Item repairPageItem: null
    property Item tapAlongPageItem: null
    property Item newSongPageItem: null

    // newSongShown tells whether the New song page is on top.
    readonly property bool newSongShown: root.newSongPageItem !== null
                                         && root.pageStack.currentItem === root.newSongPageItem

    // showNewSongPage opens the New song page behind the Save changes?
    // guard, with `audio` (a url, may be empty) as the song audio.
    function showNewSongPage(audio) {
        root.requestTransition(() => root.openNewSongPage(audio));
    }

    // openNewSongPage starts a new draft and pushes the page.
    function openNewSongPage(audio) {
        if (!root.newSongPageItem) {
            root.newSongPageItem = newSongPageComponent.createObject(root.contentItem, {
                visible: false
            });
        }
        if (!root.newSongShown) {
            root.newSong.reset();
        }
        if (audio && audio.toString().length > 0) {
            root.newSongPageItem.dropFile(audio);
        }
        root.pushPageItem(root.newSongPageItem);
    }

    // requestNewSongCancel closes the New song page, asking first while it
    // holds lyrics or taps (UI_SPEC 5.8); `after` runs once it is closed.
    // While Create song writes the folder the page stays and nothing runs
    // (user decision 2026-12-22, "Block while writing").
    function requestNewSongCancel(after) {
        if (root.newSong.creating) {
            root.showPassiveNotification(qsTr("The song is being written."), 3000);
            return;
        }
        root.afterDiscard = after || null;
        if (root.newSong.hasInput) {
            discardNewSongDialog.open();
        } else {
            root.closeNewSongPage();
        }
    }

    // closeNewSongPage drops the draft and returns to where the workflow
    // started (the start screen or the open song).
    function closeNewSongPage() {
        if (root.newSongShown) {
            root.pageStack.pop();
        }
        root.newSong.reset();
        const after = root.afterDiscard;
        root.afterDiscard = null;
        if (after) {
            after();
        }
    }

    // pushPageItem pushes the page unless it is already the current page.
    function pushPageItem(page: Item) {
        if (root.pageStack.currentItem !== page) {
            root.pageStack.push(page);
        }
    }

    function showAboutPage() {
        if (!root.aboutPageItem) {
            root.aboutPageItem = aboutPageComponent.createObject(root.contentItem, {
                visible: false
            });
        }
        root.pushPageItem(root.aboutPageItem);
    }

    // showShortcutsPage pushes the Keyboard Shortcuts page (UI_SPEC 4.11).
    function showShortcutsPage() {
        if (!root.shortcutsPageItem) {
            root.shortcutsPageItem = shortcutsPageComponent.createObject(root.contentItem, {
                visible: false
            });
        }
        root.pushPageItem(root.shortcutsPageItem);
    }

    // showSettingsPage opens the Settings page (UI_SPEC 4.10), created once.
    function showSettingsPage() {
        if (!root.settingsPageItem) {
            root.settingsPageItem = settingsPageComponent.createObject(root.contentItem, {
                visible: false,
                document: root.songDocument
            });
        }
        root.pushPageItem(root.settingsPageItem);
    }

    // showPropertiesPage pushes the Song properties page (UI_SPEC 4.9),
    // created once.
    function showPropertiesPage() {
        if (!root.propertiesPageItem) {
            root.propertiesPageItem = propertiesPageComponent.createObject(root.contentItem, {
                visible: false,
                document: root.songDocument,
                player: root.player,
                shell: root
            });
        }
        root.pushPageItem(root.propertiesPageItem);
    }

    // Ctrl+? opens the Keyboard Shortcuts page; F1 is the main menu
    // action's shortcut (UI_SPEC 4.2, 4.11).
    Shortcut {
        sequence: "Ctrl+?"
        onActivated: root.showShortcutsPage()
    }

    function showRepairPage() {
        if (!root.repairPageItem) {
            root.repairPageItem = repairPageComponent.createObject(root.contentItem, {
                visible: false
            });
        }
        // The repair data follows the document as it stands now: the song
        // may have been loaded or edited since the page was last shown.
        root.repair.refresh();
        root.pushPageItem(root.repairPageItem);
    }

    // showTapAlongPage pushes the tap-along page (UI_SPEC 4.8) over the
    // repair page for the global lines first..last.
    function showTapAlongPage(first: int, last: int) {
        if (!root.tapAlongPageItem) {
            root.tapAlongPageItem = tapAlongPageComponent.createObject(root.contentItem, {
                visible: false
            });
        }
        root.pushPageItem(root.tapAlongPageItem);
        root.tapAlongPageItem.openFor(first, last);
    }

    // closeTapAlongPage returns to the repair page in the anchor mode,
    // which shows the result of used taps.
    function closeTapAlongPage() {
        if (root.pageStack.currentItem === root.tapAlongPageItem) {
            root.pageStack.pop();
        }
        root.repair.setMode(0);
        root.repair.refresh();
    }

    function showEditorPage() {
        root.pageStack.pop();
    }

    function rememberWindowSize() {
        root.songDocument.windowWidth = root.width;
        root.songDocument.windowHeight = root.height;
        root.songDocument.rememberWindowSize();
    }

    function quitNow() {
        root.rememberWindowSize();
        Qt.quit();
    }

    function requestQuit() {
        root.songDocument.windowWidth = root.width;
        root.songDocument.windowHeight = root.height;
        root.requestTransition(() => root.quitNow());
    }

    Component.onCompleted: root.songDocument.refreshRecents()

    onClosing: (close) => {
        // The close guards of UI_SPEC 5.8 and 5.1; the size is remembered
        // only when the window really closes.
        close.accepted = false;
        if (root.newSongShown) {
            root.requestNewSongCancel(() => root.requestTransition(() => root.quitNow()));
            return;
        }
        root.requestTransition(() => root.quitNow());
    }

    onActiveChanged: {
        if (active) {
            root.checkActivationNow();
        }
    }

    // checkActivationNow runs the activation check of UI_SPEC 5.2: a file
    // that changed on disk reloads silently without unsaved changes and asks
    // with the Song changed on disk dialog otherwise.
    function checkActivationNow() {
        const kind = root.songDocument.checkActivation();
        if (kind === Usdx.SongDocument.ActivationKind.ReloadSilently) {
            root.showPassiveNotification(
                qsTr("Reloaded: the file changed on disk."), 4000);
        } else if (kind === Usdx.SongDocument.ActivationKind.AskChangedOnDisk) {
            changedOnDiskDialog.open();
        }
    }

    DropArea {
        anchors.fill: parent
        onDropped: (drop) => {
            const urls = drop.hasUrls ? drop.urls : [];
            // Files dropped on the New song page fill its rows.
            if (root.newSongShown) {
                for (const dropped of urls) {
                    root.newSongPageItem.dropFile(dropped);
                }
                return;
            }
            const url = Time.songUrlOf(urls);
            if (url !== null) {
                root.requestOpen(url);
            } else if (!root.songDocument.isLoaded && urls.length > 0
                       && root.newSong.isAudioFile(urls[0])) {
                // An audio file on the start screen starts a new song.
                root.showNewSongPage(urls[0]);
            } else {
                root.showPassiveNotification(
                    qsTr("Only UltraStar song files (.txt) can be opened."), 4000);
            }
        }
    }

    Connections {
        target: root.songDocument
        function onErrorOccurred(message) {
            openErrorDialog.subtitle = message;
            openErrorDialog.open();
        }
        function onExternalChangeDetected() {
            changedOnDiskDialog.open();
        }
        function onEditRefused(message) {
            root.showPassiveNotification(message, 4000);
        }
    }

    // The Export anchors dialog (UI_SPEC 5.5), opened by the main menu and
    // the repair page's Export anchors.txt button.
    Usdx.ExportAnchorsDialog {
        id: exportAnchorsDialog

        objectName: "exportAnchorsDialog"
        repair: root.repair
        shell: root
    }

    // showExportAnchorsDialog opens the Export anchors dialog over the
    // page on top.
    function showExportAnchorsDialog() {
        if (root.songDocument.canExportAnchors) {
            exportAnchorsDialog.openDialog();
        }
    }

    FileDialogs.FileDialog {
        id: openDialog

        title: qsTr("Open song")
        nameFilters: [qsTr("UltraStar songs (*.txt)"), qsTr("All files (*)")]
        fileMode: FileDialogs.FileDialog.OpenFile
        onAccepted: root.requestOpen(selectedFile)
    }

    FileDialogs.FileDialog {
        id: saveAsDialog

        title: qsTr("Save as")
        nameFilters: [qsTr("UltraStar songs (*.txt)"), qsTr("All files (*)")]
        fileMode: FileDialogs.FileDialog.SaveFile
        onAccepted: {
            if (root.songDocument.saveAs(selectedFile)) {
                root.notifySaved();
            }
        }
    }

    Kirigami.PromptDialog {
        id: saveChangesDialog

        dialogType: Kirigami.PromptDialog.Warning
        title: qsTr("Save changes?")
        standardButtons: Kirigami.Dialog.NoButton
        subtitle: {
            const document = root.songDocument;
            const name = document.title.length > 0
                ? document.title
                : Time.fileName(document.filePath);
            const steps = document.unsavedSteps;
            return steps === 1
                ? qsTr("\"%1\" has 1 unsaved change. If you continue without saving, it is lost.").arg(name)
                : qsTr("\"%1\" has %2 unsaved changes. If you continue without saving, they are lost.").arg(name).arg(steps);
        }
        customFooterActions: [
            Kirigami.Action {
                icon.name: "document-save"
                text: qsTr("Save")
                onTriggered: {
                    saveChangesDialog.close();
                    const kind = root.songDocument.transitionSaveChanges(
                        Usdx.SongDocument.SaveChangesKind.Save);
                    root.continueTransition(kind);
                }
            },
            Kirigami.Action {
                objectName: "saveChangesDiscard"
                icon.name: "edit-delete"
                text: qsTr("Discard")
                onTriggered: {
                    saveChangesDialog.close();
                    const kind = root.songDocument.transitionSaveChanges(
                        Usdx.SongDocument.SaveChangesKind.Discard);
                    root.continueTransition(kind);
                }
            },
            Kirigami.Action {
                objectName: "saveChangesCancel"
                text: qsTr("Cancel")
                onTriggered: {
                    saveChangesDialog.close();
                    const kind = root.songDocument.transitionSaveChanges(
                        Usdx.SongDocument.SaveChangesKind.Cancel);
                    root.continueTransition(kind);
                }
            }
        ]
        onRejected: root.pendingAction = null
    }

    Kirigami.PromptDialog {
        id: changedOnDiskDialog

        dialogType: Kirigami.PromptDialog.Warning
        title: qsTr("Song changed on disk")
        standardButtons: Kirigami.Dialog.NoButton
        subtitle: root.songDocument.isLoaded
            ? qsTr("Another program changed \"%1\" after you opened it.").arg(Time.fileName(root.songDocument.filePath))
            : ""

        QQC2.Label {
            text: {
                const document = root.songDocument;
                if (document.unsavedSteps === 1) {
                    return qsTr("Overwrite replaces those changes with yours. Reload discards your 1 unsaved change and opens the file as it is now.");
                }
                if (document.unsavedSteps > 1) {
                    return qsTr("Overwrite replaces those changes with yours. Reload discards your %1 unsaved changes and opens the file as it is now.").arg(document.unsavedSteps);
                }
                return qsTr("Overwrite replaces those changes with yours. Reload opens the file as it is now.");
            }
            color: Kirigami.Theme.disabledTextColor
            wrapMode: Text.WordWrap
        }
        customFooterActions: [
            Kirigami.Action {
                icon.name: "document-save"
                text: qsTr("Overwrite")
                onTriggered: {
                    changedOnDiskDialog.close();
                    if (root.songDocument.saveConfirmed()) {
                        root.notifySaved();
                        root.runPending();
                    } else {
                        root.pendingAction = null;
                    }
                }
            },
            Kirigami.Action {
                objectName: "changedOnDiskReload"
                icon.name: "view-refresh"
                text: qsTr("Reload")
                onTriggered: {
                    changedOnDiskDialog.close();
                    const kind = root.songDocument.transitionChangedOnDisk(
                        Usdx.SongDocument.ChangedOnDiskKind.Reload);
                    root.continueTransition(kind);
                }
            },
            Kirigami.Action {
                text: qsTr("Cancel")
                onTriggered: {
                    changedOnDiskDialog.close();
                    root.pendingAction = null;
                }
            }
        ]
        onRejected: root.pendingAction = null
    }

    Usdx.DiscardNewSongDialog {
        id: discardNewSongDialog

        newSong: root.newSong
        onDiscardChosen: root.closeNewSongPage()
        onRejected: root.afterDiscard = null
    }

    Kirigami.PromptDialog {
        id: openErrorDialog

        dialogType: Kirigami.PromptDialog.Error
        title: qsTr("Cannot open song")
        subtitle: ""
        standardButtons: Kirigami.Dialog.Ok
    }

    Component {
        id: shortcutsPageComponent

        Usdx.KeyboardShortcutsPage {}
    }

    Component {
        id: settingsPageComponent

        Usdx.SettingsPage {}
    }

    Component {
        id: propertiesPageComponent

        Usdx.PropertiesPage {}
    }

    Component {
        id: aboutPageComponent

        Kirigami.AboutPage {
            title: qsTr("About")

            header: QQC2.ToolBar {
                RowLayout {
                    anchors.fill: parent

                    QQC2.ToolButton {
                        icon.name: "go-previous"
                        text: qsTr("Editor")
                        display: QQC2.AbstractButton.TextBesideIcon
                        onClicked: root.pageStack.pop()
                    }
                }
            }

            // The KAboutData-shaped object (AboutItem.qml reads componentName,
            // displayName, version, licenses and the rest); a binding value
            // cannot be a bare object literal because QML would parse it as
            // grouped properties.
            aboutData: root.aboutData
        }
    }

    property var aboutData: ({
        componentName: "usdx-song-editor",
        displayName: qsTr("USDX Song Editor"),
        version: root.songDocument.appVersion,
        shortDescription: qsTr("An editor for UltraStar Deluxe songs."),
        homepage: "",
        bugAddress: "",
        copyrightStatement: "",
        productName: "usdx-song-editor",
        desktopFileName: "io.github.ueda_ichitaka.UsdxSongEditor",
        licenses: [
            {
                name: "MIT",
                text: qsTr("Licensed under the MIT licence."),
                spdx: "MIT"
            }
        ],
        authors: [],
        credits: [],
        translators: []
    })

    Component {
        id: tapAlongPageComponent

        Usdx.TapAlongPage {
            document: root.songDocument
            player: root.player
            tapSession: root.tapSession
            shell: root
        }
    }

    Component {
        id: newSongPageComponent

        Usdx.NewSongPage {
            newSong: root.newSong
            document: root.songDocument
            shell: root
        }
    }

    Component {
        id: repairPageComponent

        Usdx.RepairPage {
            document: root.songDocument
            player: root.player
            repair: root.repair
            shell: root
        }
    }
}
