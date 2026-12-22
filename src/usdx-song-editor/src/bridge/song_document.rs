//! The SongDocument, LinesModel, NotesModel, PhraseEndsModel, RecentSongsModel
//! and Player bridges.
//!
//! About me: this cxx-qt bridge exposes the editor controller and the
//! settings to QML. The SongDocument QObject holds the EditorController, the
//! SaveService and the Settings and mirrors their state into Q_PROPERTIES
//! after every state change; the LinesModel QAbstractListModel feeds the
//! lines pane, the NotesModel and PhraseEndsModel feed the note sheet's
//! delegates and phrase end handles (task P5-03) and the RecentSongsModel
//! feeds the recent songs list; the Player QObject (declared here next to
//! the document it follows, its logic living in bridge/player.rs) drives
//! the audio playback of P4-04. The bridges are thin: the logic lives in
//! the plain-Rust controller (src/controller), this file only converts
//! between Qt and Rust types and routes the guarded transition results of
//! the shell (UI_SPEC 5.1, 5.2) to the right channel - the save error
//! banner property, the open error dialog signal or the changed-on-disk
//! dialog signal. The editing invokables cover the selection, the note
//! moves and actions (P5-04 to P5-06) and the line text: the Edit line
//! dialog's text, preview JSON and apply and the inline syllable edit
//! (P6-02). The Repair and TapSession QObjects (declared here next to
//! the document they mirror, their logic living in bridge/repair.rs)
//! hold the repair page's pending state (P7-08). The lines' health roles
//! carry the health analysis of every line with its tooltip reason (P7-09):
//! the settings' thresholds and, once the sheet's analysis wrote the cache,
//! the #VOCALS track's vocal activity (refreshHealth re-reads it). The
//! Song properties page (P8-02) reads propertiesJson while it is shown and
//! edits the header tags through setSongTag, changeBpm and
//! setGapToPlayhead; upgradeSong applies the format upgrade the JSON
//! describes as one undo step (P8-01).

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_QString_QVariant, QHashPair_i32_QByteArray, QList, QModelIndex,
    QString, QUrl, QVariant,
};
use usdx_format::headers::{Headers, Version};
use usdx_format::rows::{NoteType, RowId};

use crate::bridge::pitch_overlay::fold_note_list;
use crate::bridge::player::PlayerCore;
use crate::bridge::repair::{TapStartError, current_repair_target, line_range_target};
use crate::controller::editing::{Edge, SelectionMode, snapped_move, snapped_resize};
use crate::controller::inspector::{InspectorState, inspector_state};
use crate::controller::line_health::{health_config, line_marks};
use crate::controller::line_text;
use crate::controller::model_update::{RowUpdate, row_update};
use crate::controller::notes::{
    PhraseEndRow, VisibleNote, all_lines, song_end_beat, type_char, visible_notes,
    visible_phrase_ends,
};
use crate::controller::pitch_overlay::fold_notes;
use crate::controller::properties::{properties_json, properties_view};
use crate::controller::repair::{RepairController, RepairMode};
use crate::controller::review_marks::{review_message, review_pill};
use crate::controller::save::SaveError;
use crate::controller::settings::{SettingValue, Settings, settings_path};
use crate::controller::sheet::{LineNotes, line_notes};
use crate::controller::shell;
use crate::controller::tap::TapMode;
use crate::controller::view::{TimeView, follow_line};
use crate::controller::{EditorController, SaveService};

/// The QVariantList (QList<QVariant>) the sheet note properties use; the
/// bridge declares the same cxx-qt-lib type.
pub(crate) type QVariantList = cxx_qt_lib::QList<QVariant>;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++Qt" {
        include!(<QtCore/QAbstractListModel>);
        /// Base class of the LinesModel and RecentSongsModel.
        #[qobject]
        type QAbstractListModel;
    }

    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        /// QString from cxx_qt_lib
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qurl.h");
        /// QUrl from cxx_qt_lib
        type QUrl = cxx_qt_lib::QUrl;
        include!("cxx-qt-lib/qvariant.h");
        /// QVariant from cxx_qt_lib
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qhash.h");
        /// QHash<i32, QByteArray> from cxx_qt_lib
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;
        /// QHash<QString, QVariant> (the QVariantHash) from cxx_qt_lib
        type QHash_QString_QVariant = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_QString_QVariant>;
        include!("cxx-qt-lib/qmodelindex.h");
        /// QModelIndex from cxx_qt_lib
        type QModelIndex = cxx_qt_lib::QModelIndex;
        include!("cxx-qt-lib/qbytearray.h");
        /// QByteArray from cxx_qt_lib
        type QByteArray = cxx_qt_lib::QByteArray;
        include!("cxx-qt-lib/core/qlist/qlist_QVariant.h");
        /// A QVariantList (QList<QVariant>) from cxx_qt_lib.
        type QList_QVariant = cxx_qt_lib::QList<QVariant>;
        include!("cxx-qt-lib/core/qlist/qlist_i32.h");
        /// A QList<i32>, the roles list of a dataChanged call.
        type QList_i32 = cxx_qt_lib::QList<i32>;
        include!("format.h");
        /// Relative-date text ("today", "yesterday", "10 Nov 2026") for the
        /// recent songs list (UI_SPEC 4.1).
        #[cxx_name = "usdx_relative_date_text"]
        fn usdx_relative_date_text(opened_secs: i64) -> QString;
    }

    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(*mut SongDocument, document)]
        #[qproperty(QString, search_text, cxx_name = "searchText")]
        #[qproperty(i32, current_row_index, cxx_name = "currentRowIndex")]
        type LinesModel = super::LinesModelRust;

        /// Return the data for one line row.
        #[qinvokable]
        #[cxx_override]
        fn data(self: &LinesModel, index: &QModelIndex, role: i32) -> QVariant;

        /// Return the role names of the lines pane rows.
        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "roleNames"]
        fn role_names(self: &LinesModel) -> QHash_i32_QByteArray;

        /// Return the number of line rows.
        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "rowCount"]
        fn row_count(self: &LinesModel, parent: &QModelIndex) -> i32;

        /// Refill the rows from the document and re-apply the search text.
        #[qinvokable]
        fn rebuild(self: Pin<&mut LinesModel>);
    }

    /// The roles of the lines pane rows (plan section 8.3).
    #[qenum(LinesModel)]
    enum Roles {
        /// The 1-based global line number.
        LineNumber,
        /// The line's start time in ms.
        StartMs,
        /// The line's end time in ms.
        EndMs,
        /// The joined syllable text.
        Text,
        /// The type summary (`:`, `*`, `F`, `R`, `G` or `mixed`).
        TypeSummary,
        /// The number of notes in the line.
        NoteCount,
        /// 0 ok, 1 suspicious, 2 racing (analysis arrives with P7).
        Health,
        /// The reason of a health mark, empty for ok lines.
        HealthReason,
        /// The anchor chip text (`A1`, `A2`, ...), empty outside repair.
        Anchor,
        /// Whether the row is the current line.
        IsCurrent,
        /// The number of notes of the line marked for review (P10-08).
        Review,
    }

    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(*mut SongDocument, document)]
        type RecentSongsModel = super::RecentSongsModelRust;

        /// Return the data for one recent song row.
        #[qinvokable]
        #[cxx_override]
        fn data(self: &RecentSongsModel, index: &QModelIndex, role: i32) -> QVariant;

        /// Return the role names of the recent songs rows.
        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "roleNames"]
        fn role_names(self: &RecentSongsModel) -> QHash_i32_QByteArray;

        /// Return the number of recent song rows.
        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "rowCount"]
        fn row_count(self: &RecentSongsModel, parent: &QModelIndex) -> i32;

        /// Refill the rows from the settings.
        #[qinvokable]
        fn rebuild(self: Pin<&mut RecentSongsModel>);

        /// Return one recent song as a QVariant hash with the keys title,
        /// pathUrl, displayPath, exists and opened, for the dynamic
        /// Open Recent submenu.
        #[qinvokable]
        fn entry(self: &RecentSongsModel, index: i32) -> QVariant;
    }

    /// The roles of the recent songs rows (UI_SPEC 4.1).
    #[qenum(RecentSongsModel)]
    enum RecentRoles {
        /// "Artist - Title" of the song, or its file name as fallback.
        Title,
        /// The file as an encoded `file://` url string.
        PathUrl,
        /// The folder path with `~` for the home folder.
        DisplayPath,
        /// Whether the file exists; a missing song is shown but not clickable.
        Exists,
        /// The relative date text ("today", "yesterday", "10 Nov 2026").
        OpenedText,
    }

    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(*mut SongDocument, document)]
        type NotesModel = super::NotesModelRust;

        /// Return the data for one note row.
        #[qinvokable]
        #[cxx_override]
        fn data(self: &NotesModel, index: &QModelIndex, role: i32) -> QVariant;

        /// Return the role names of the note rows.
        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "roleNames"]
        fn role_names(self: &NotesModel) -> QHash_i32_QByteArray;

        /// Return the number of note rows.
        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "rowCount"]
        fn row_count(self: &NotesModel, parent: &QModelIndex) -> i32;

        /// Refill the rows from the current line and its neighbours.
        #[qinvokable]
        fn rebuild(self: Pin<&mut NotesModel>);

        /// Set the drag preview of one note row (plan 8.3): start and length
        /// in beats, or -1 for the length to clear the preview.
        #[qinvokable]
        #[cxx_name = "setGhost"]
        fn set_ghost(self: Pin<&mut NotesModel>, row_id: i64, start: f64, length: i64);
    }

    unsafe extern "RustQt" {
        /// The model index of one row, for the ghost roles' dataChanged.
        #[inherit]
        #[cxx_name = "index"]
        fn index_of(self: &NotesModel, row: i32, column: i32) -> QModelIndex;

        /// Emit a dataChanged in place: the in-place update of a rebuild
        /// with the same rows (user decision 2026-11-15) and the ghost
        /// roles keep the delegates alive.
        #[inherit]
        #[cxx_name = "dataChanged"]
        fn notes_data_changed(
            self: Pin<&mut NotesModel>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QList_i32,
        );

        /// The model index of one lines pane row.
        #[inherit]
        #[cxx_name = "index"]
        fn lines_index_of(self: &LinesModel, row: i32, column: i32) -> QModelIndex;

        /// The lines pane's in-place dataChanged.
        #[inherit]
        #[cxx_name = "dataChanged"]
        fn lines_data_changed(
            self: Pin<&mut LinesModel>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QList_i32,
        );

        /// The model index of one phrase end row.
        #[inherit]
        #[cxx_name = "index"]
        fn phrase_ends_index_of(self: &PhraseEndsModel, row: i32, column: i32) -> QModelIndex;

        /// The phrase end handles' in-place dataChanged.
        #[inherit]
        #[cxx_name = "dataChanged"]
        fn phrase_ends_data_changed(
            self: Pin<&mut PhraseEndsModel>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QList_i32,
        );
    }

    /// The roles of the note rows (plan section 8.3).
    #[qenum(NotesModel)]
    enum NoteRoles {
        /// The note's row id.
        NoteId,
        /// The absolute start beat.
        Start,
        /// The length in beats.
        Length,
        /// The pitch as a MIDI number (C4 = 60, UI_SPEC 3.3).
        Pitch,
        /// The note type as its chip character (`:`, `*`, `F`, `R`, `G`).
        Type,
        /// The syllable text, a tab read as a space.
        Text,
        /// The line the note belongs to: -1 previous, 0 current, +1 next.
        LineOffset,
        /// Whether the note is in the selection.
        Selected,
        /// The dragged preview start beat, -1 when the note is not dragged.
        GhostStart,
        /// The dragged preview length, -1 when the note is not dragged.
        GhostLength,
        /// Whether the note is marked for review (P10-08).
        Review,
    }

    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(*mut SongDocument, document)]
        type PhraseEndsModel = super::PhraseEndsModelRust;

        /// Return the data for one phrase end row.
        #[qinvokable]
        #[cxx_override]
        fn data(self: &PhraseEndsModel, index: &QModelIndex, role: i32) -> QVariant;

        /// Return the role names of the phrase end rows.
        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "roleNames"]
        fn role_names(self: &PhraseEndsModel) -> QHash_i32_QByteArray;

        /// Return the number of phrase end rows.
        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "rowCount"]
        fn row_count(self: &PhraseEndsModel, parent: &QModelIndex) -> i32;

        /// Refill the rows from the current line and its neighbours.
        #[qinvokable]
        fn rebuild(self: Pin<&mut PhraseEndsModel>);
    }

    /// The roles of the phrase end rows (plan section 8.3).
    #[qenum(PhraseEndsModel)]
    enum PhraseEndRoles {
        /// The end-of-phrase row's id.
        RowId,
        /// The absolute beat of the marker.
        Beat,
        /// The lowest allowed beat: the previous note's end.
        Min,
        /// The highest allowed beat: the next note's start.
        Max,
    }

    /// What the QML must do to finish a guarded transition (UI_SPEC 5.1,
    /// 5.2): continue, show one of the two dialogs, or stop. Save failures
    /// land in the saveError property, open and reload failures in the
    /// errorOccurred signal.
    #[qenum(SongDocument)]
    enum TransitionKind {
        /// The pending action may continue.
        Continue,
        /// Show the Save changes? dialog first.
        AskSaveChanges,
        /// Show the Song changed on disk dialog.
        AskChangedOnDisk,
        /// The pending action does not continue.
        Stop,
    }

    /// The user's choice in the Save changes? dialog (UI_SPEC 5.1).
    #[qenum(SongDocument)]
    enum SaveChangesKind {
        Save,
        Discard,
        Cancel,
    }

    /// The user's choice in the Song changed on disk dialog (UI_SPEC 5.2).
    #[qenum(SongDocument)]
    enum ChangedOnDiskKind {
        Overwrite,
        Reload,
        Cancel,
    }

    /// How one click on a note changes the selection (plan 8.4: a click
    /// selects, Ctrl adds, Shift extends in time).
    #[qenum(SongDocument)]
    enum SelectionKind {
        /// The clicked note becomes the whole selection.
        Set,
        /// The clicked note joins the selection.
        Add,
        /// The notes between the anchor and the clicked note join the
        /// selection.
        Extend,
    }

    /// The note edge an edge drag works on (plan 8.4).
    #[qenum(SongDocument)]
    enum ResizeEdge {
        /// The note's start beat.
        Start,
        /// The note's end beat.
        End,
    }

    /// The result of the activation check (UI_SPEC 5.2). ReloadSilently
    /// means the document has already reloaded; QML shows the notification.
    #[qenum(SongDocument)]
    enum ActivationKind {
        Unchanged,
        ReloadSilently,
        AskChangedOnDisk,
        Failed,
    }

    unsafe extern "RustQt" {
        /// Inherited beginResetModel; the caller must balance it with
        /// end_reset_model.
        #[inherit]
        #[cxx_name = "beginResetModel"]
        unsafe fn begin_reset_model(self: Pin<&mut LinesModel>);

        /// Inherited endResetModel.
        #[inherit]
        #[cxx_name = "endResetModel"]
        unsafe fn end_reset_model(self: Pin<&mut LinesModel>);

        /// The same on the recent songs model.
        #[inherit]
        #[cxx_name = "beginResetModel"]
        unsafe fn recent_begin_reset_model(self: Pin<&mut RecentSongsModel>);

        /// Inherited endResetModel.
        #[inherit]
        #[cxx_name = "endResetModel"]
        unsafe fn recent_end_reset_model(self: Pin<&mut RecentSongsModel>);

        /// The same on the notes model.
        #[inherit]
        #[cxx_name = "beginResetModel"]
        unsafe fn notes_begin_reset_model(self: Pin<&mut NotesModel>);

        /// Inherited endResetModel.
        #[inherit]
        #[cxx_name = "endResetModel"]
        unsafe fn notes_end_reset_model(self: Pin<&mut NotesModel>);

        /// The same on the phrase ends model.
        #[inherit]
        #[cxx_name = "beginResetModel"]
        unsafe fn phrase_ends_begin_reset_model(self: Pin<&mut PhraseEndsModel>);

        /// Inherited endResetModel.
        #[inherit]
        #[cxx_name = "endResetModel"]
        unsafe fn phrase_ends_end_reset_model(self: Pin<&mut PhraseEndsModel>);
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, file_path, cxx_name = "filePath")]
        #[qproperty(QString, title)]
        #[qproperty(QString, artist)]
        #[qproperty(f64, bpm)]
        #[qproperty(f64, gap_ms, cxx_name = "gapMs")]
        #[qproperty(QString, format_version, cxx_name = "formatVersion")]
        #[qproperty(bool, dirty)]
        #[qproperty(bool, read_only, cxx_name = "readOnly")]
        #[qproperty(bool, can_undo, cxx_name = "canUndo")]
        #[qproperty(bool, can_redo, cxx_name = "canRedo")]
        #[qproperty(QString, undo_text, cxx_name = "undoText")]
        #[qproperty(QString, redo_text, cxx_name = "redoText")]
        #[qproperty(i32, line_count, cxx_name = "lineCount")]
        #[qproperty(i32, current_line, cxx_name = "currentLine")]
        #[qproperty(i32, current_voice, cxx_name = "currentVoice")]
        #[qproperty(i32, voice_count, cxx_name = "voiceCount")]
        #[qproperty(QString, window_title, cxx_name = "windowTitle")]
        #[qproperty(bool, is_loaded, cxx_name = "isLoaded")]
        #[qproperty(i32, unsaved_steps, cxx_name = "unsavedSteps")]
        #[qproperty(QString, save_error, cxx_name = "saveError")]
        #[qproperty(bool, audio_present, cxx_name = "audioPresent")]
        #[qproperty(QString, audio_file_name, cxx_name = "audioFileName")]
        #[qproperty(bool, has_vocals, cxx_name = "hasVocals")]
        #[qproperty(bool, has_instrumental, cxx_name = "hasInstrumental")]
        #[qproperty(bool, can_save, cxx_name = "canSave")]
        #[qproperty(bool, can_save_as, cxx_name = "canSaveAs")]
        #[qproperty(bool, can_play, cxx_name = "canPlay")]
        #[qproperty(bool, can_play_line, cxx_name = "canPlayLine")]
        #[qproperty(bool, can_loop, cxx_name = "canLoop")]
        #[qproperty(bool, can_track, cxx_name = "canTrack")]
        #[qproperty(bool, can_speed, cxx_name = "canSpeed")]
        #[qproperty(bool, can_repair, cxx_name = "canRepair")]
        #[qproperty(bool, can_properties, cxx_name = "canProperties")]
        #[qproperty(bool, can_export_anchors, cxx_name = "canExportAnchors")]
        #[qproperty(f64, current_line_start_ms, cxx_name = "currentLineStartMs")]
        #[qproperty(f64, current_line_end_ms, cxx_name = "currentLineEndMs")]
        // The time range the note sheet shows for the current line
        // (UI_SPEC 3.2), until the SheetViewport of P5-01 takes it over.
        #[qproperty(f64, view_start_ms, cxx_name = "viewStartMs")]
        #[qproperty(f64, view_end_ms, cxx_name = "viewEndMs")]
        // The last note end or phrase end beat of the song: one of the ends
        // the time scroll is limited by (user decision 2026-11-15).
        #[qproperty(f64, song_end_beat, cxx_name = "songEndBeat")]
        // The song's #END in ms, -1 without one (the shaded area after it
        // and the scroll limit, user decision 2026-11-15).
        #[qproperty(f64, end_ms, cxx_name = "endMs")]
        #[qproperty(i32, current_line_note_count, cxx_name = "currentLineNoteCount")]
        #[qproperty(f64, current_line_rate, cxx_name = "currentLineRate")]
        #[qproperty(i32, current_line_health, cxx_name = "currentLineHealth")]
        #[qproperty(
            QString,
            current_line_health_reason,
            cxx_name = "currentLineHealthReason"
        )]
        #[qproperty(QString, current_line_type, cxx_name = "currentLineType")]
        // The review marks of a created song (UI_SPEC 4.13 "After Create",
        // task P10-08): the count of marked notes, those of the current
        // line, the message text, whether Previous and Next find a mark,
        // and whether the pitch overlay shows for this song whatever the
        // setting says (user decision 2026-12-19, "This song only").
        #[qproperty(i32, review_count, cxx_name = "reviewCount")]
        #[qproperty(i32, current_line_review, cxx_name = "currentLineReview")]
        #[qproperty(QString, review_message, cxx_name = "reviewMessage")]
        #[qproperty(QString, current_line_review_text, cxx_name = "currentLineReviewText")]
        #[qproperty(bool, has_next_marked, cxx_name = "hasNextMarked")]
        #[qproperty(bool, has_previous_marked, cxx_name = "hasPreviousMarked")]
        #[qproperty(bool, pitch_forced, cxx_name = "pitchForced")]
        // The lyric notes of the current line and its global neighbours for
        // the sheet's lyrics lane (UI_SPEC 3.6, task P5-02), as parallel
        // lists of start beats, texts and current flags; the pitch range of
        // the current line as low and high, -1 when no line is current.
        #[qproperty(QList_QVariant, sheet_note_starts, cxx_name = "sheetNoteStarts")]
        #[qproperty(QList_QVariant, sheet_note_texts, cxx_name = "sheetNoteTexts")]
        #[qproperty(QList_QVariant, sheet_note_currents, cxx_name = "sheetNoteCurrents")]
        #[qproperty(i32, sheet_pitch_low, cxx_name = "sheetPitchLow")]
        #[qproperty(i32, sheet_pitch_high, cxx_name = "sheetPitchHigh")]
        // The sung notes of the song the detected pitch folds to (round
        // R-13), as start beat, end beat and MIDI pitch triples.
        #[qproperty(QList_QVariant, pitch_notes, cxx_name = "pitchNotes")]
        // The Song properties page's view as JSON (task P8-02): computed
        // while the page is shown (setPropertiesActive), empty otherwise.
        #[qproperty(QString, properties_json, cxx_name = "propertiesJson")]
        #[qproperty(i32, window_width, cxx_name = "windowWidth")]
        #[qproperty(i32, window_height, cxx_name = "windowHeight")]
        #[qproperty(i32, recent_count, cxx_name = "recentCount")]
        #[qproperty(QString, status_text, cxx_name = "statusText")]
        #[qproperty(QString, app_version, cxx_name = "appVersion")]
        #[qproperty(*mut LinesModel, lines_model, cxx_name = "linesModel")]
        #[qproperty(*mut RecentSongsModel, recent_model, cxx_name = "recentModel")]
        // The note rows and the phrase end rows of the note sheet (plan 8.3,
        // task P5-03); QML binds the models here on startup.
        #[qproperty(*mut NotesModel, notes_model, cxx_name = "notesModel")]
        #[qproperty(*mut PhraseEndsModel, phrase_ends_model, cxx_name = "phraseEndsModel")]
        // The inspector contents of the current selection (UI_SPEC 4.3,
        // task P5-05): a QVariant hash with the keys label, editable,
        // single, count, noteId, typeCode, start, length, pitch,
        // pitchCommon, pitchName, text and pitchEditable.
        #[qproperty(QVariant, inspector)]
        // Whether autoplay is on (the Shift+A key, plan 8.6, task P5-06).
        #[qproperty(bool, autoplay)]
        // Whether the selection is exactly every note of the current line;
        // the header says "Whole line selected" then (UI_SPEC 4.3).
        #[qproperty(bool, whole_line_selected, cxx_name = "wholeLineSelected")]
        // Whether notes are selected, and the selection's span from the
        // earliest start to the latest end in ms (the Shift+P key, plan
        // 8.6); the span is 0 to 0 without a selection.
        // The Settings page's values under their keys (task P8-03,
        // Settings::values), e.g. settingValues["latency_ms"].
        #[qproperty(QVariant, setting_values, cxx_name = "settingValues")]
        #[qproperty(bool, can_play_selection, cxx_name = "canPlaySelection")]
        #[qproperty(f64, selection_start_ms, cxx_name = "selectionStartMs")]
        #[qproperty(f64, selection_end_ms, cxx_name = "selectionEndMs")]
        type SongDocument = super::SongDocumentRust;
    }

    unsafe extern "RustQt" {
        /// Emitted after a song loaded successfully.
        #[qsignal]
        #[cxx_name = "songLoaded"]
        fn song_loaded(self: Pin<&mut SongDocument>);

        /// Emitted with a user-facing message when an open or reload failed;
        /// the open error dialog shows it and the previous song stays open.
        #[qsignal]
        #[cxx_name = "errorOccurred"]
        fn error_occurred(self: Pin<&mut SongDocument>, message: QString);

        /// Emitted when the file on disk changed since the load or last save;
        /// the save waits for the user's decision.
        #[qsignal]
        #[cxx_name = "externalChangeDetected"]
        fn external_change_detected(self: Pin<&mut SongDocument>);

        /// Emitted with the UI_SPEC 6.4 text when an editing action was
        /// refused; the shell shows it as a passive notification.
        #[qsignal]
        #[cxx_name = "editRefused"]
        fn edit_refused(self: Pin<&mut SongDocument>, message: QString);

        /// Emitted when a line was reached while autoplay is on (plan 8.6,
        /// task P5-06): the padded play range of the line; the editor page
        /// hands it to the player's playRange.
        #[qsignal]
        #[cxx_name = "autoPlayRange"]
        fn autoplay_range(self: Pin<&mut SongDocument>, start_ms: f64, end_ms: f64);
    }

    extern "RustQt" {
        /// Open the song at the url; on failure the previous song stays
        /// loaded and `errorOccurred` carries the message.
        #[qinvokable]
        fn open(self: Pin<&mut SongDocument>, url: QUrl) -> bool;

        /// Save the loaded song to its path.
        #[qinvokable]
        fn save(self: Pin<&mut SongDocument>) -> bool;

        /// Save the loaded song after the user confirmed an external change.
        #[qinvokable]
        #[cxx_name = "saveConfirmed"]
        fn save_confirmed(self: Pin<&mut SongDocument>) -> bool;

        /// Save the loaded song to the url; the document switches to it.
        #[qinvokable]
        #[cxx_name = "saveAs"]
        fn save_as(self: Pin<&mut SongDocument>, url: QUrl) -> bool;

        /// Reload the song from its path.
        #[qinvokable]
        fn reload(self: Pin<&mut SongDocument>);

        /// Undo the last edit step.
        #[qinvokable]
        fn undo(self: Pin<&mut SongDocument>);

        /// Redo the last undone edit step.
        #[qinvokable]
        fn redo(self: Pin<&mut SongDocument>);

        /// Change the selection from one click on a note (plan 8.4).
        #[qinvokable]
        #[cxx_name = "selectNote"]
        fn select_note(self: Pin<&mut SongDocument>, id: i64, mode: SelectionKind);

        /// Empty the selection (a click on the empty sheet).
        #[qinvokable]
        #[cxx_name = "clearSelection"]
        fn clear_selection(self: Pin<&mut SongDocument>);

        /// Select every note intersecting the rubber band rectangle (plan
        /// 8.4, user decision 2026-11-14): the beats and MIDI pitches of
        /// the band, bounds may arrive swapped.
        #[qinvokable]
        #[cxx_name = "selectRange"]
        fn select_range(
            self: Pin<&mut SongDocument>,
            start_beat: f64,
            end_beat: f64,
            low_pitch: i32,
            high_pitch: i32,
        );

        /// Move the selection by the committed drag deltas (plan 8.4: one
        /// undo step per drag). Reports the refusal through `editRefused`.
        #[qinvokable]
        #[cxx_name = "moveSelection"]
        fn move_selection(self: Pin<&mut SongDocument>, d_beat: i64, d_pitch: i64) -> bool;

        /// Shift the selection and every later row of their voice as a
        /// block (the Ctrl+Shift arrow semantics).
        #[qinvokable]
        #[cxx_name = "moveSelectionAndFollowing"]
        fn move_selection_and_following(self: Pin<&mut SongDocument>, d_beat: i64) -> bool;

        /// Resize one note edge by the committed drag delta. Reports the
        /// refusal through `editRefused`.
        #[qinvokable]
        #[cxx_name = "resizeNote"]
        fn resize_note(
            self: Pin<&mut SongDocument>,
            id: i64,
            edge: ResizeEdge,
            d_beat: i64,
        ) -> bool;

        /// Compute the snapped committed deltas of a body drag (plan 8.4,
        /// user decision 2026-11-14: the ghost preview and the commit agree,
        /// the rounding happens after the snap) and return them in the hash
        /// keys dBeat and dPitch; the delegate draws its ghost from them.
        #[qinvokable]
        #[cxx_name = "previewMove"]
        fn preview_move(
            self: Pin<&mut SongDocument>,
            row_id: i64,
            d_beat: f64,
            d_pitch: i64,
            snap_on: bool,
            px_per_beat: f64,
        ) -> QHash_QString_QVariant;

        /// Compute the snapped committed delta of an edge drag and return
        /// it; the delegate draws its ghost from it. An unknown id or no song
        /// returns the plain rounded delta.
        #[qinvokable]
        #[cxx_name = "previewResize"]
        fn preview_resize(
            self: Pin<&mut SongDocument>,
            row_id: i64,
            edge: ResizeEdge,
            d_beat: f64,
            snap_on: bool,
            px_per_beat: f64,
        ) -> i64;

        /// Insert a note after the last selected one, or after the current
        /// line's last note without a selection (the Insert key, task P5-05).
        #[qinvokable]
        #[cxx_name = "insertNote"]
        fn insert_note(self: Pin<&mut SongDocument>) -> bool;

        /// Insert a note at the beat with the length and the pitch (MIDI,
        /// the sheet's axis) into the current line's voice: the sheet's
        /// Shift+drag and the Add note button (round R-07). The note joins
        /// the line its phrase end places it in and becomes the selection.
        #[qinvokable]
        #[cxx_name = "insertNoteAt"]
        fn insert_note_at(self: Pin<&mut SongDocument>, beat: i64, length: i64, pitch: i32)
        -> bool;

        /// Delete every selected note (the Delete key).
        #[qinvokable]
        #[cxx_name = "deleteSelection"]
        fn delete_selection(self: Pin<&mut SongDocument>) -> bool;

        /// Split the single selected note at the beat (the S key at the
        /// playhead beat); with no note or several selected a no-op.
        #[qinvokable]
        #[cxx_name = "splitSelectionAt"]
        fn split_selection_at(self: Pin<&mut SongDocument>, beat: i64) -> bool;

        /// Merge the single selected note with the next one (the M key);
        /// with no note or several selected a no-op.
        #[qinvokable]
        #[cxx_name = "mergeSelection"]
        fn merge_selection(self: Pin<&mut SongDocument>) -> bool;

        /// Set the type of every selected note (the type keys and the
        /// inspector's type buttons); the code "F" toggles freestyle.
        #[qinvokable]
        #[cxx_name = "setSelectionType"]
        fn set_selection_type(self: Pin<&mut SongDocument>, code: QString) -> bool;

        /// Set the type of every note of the current line (the line
        /// header's type combo); "F" sets freestyle.
        #[qinvokable]
        #[cxx_name = "setLineType"]
        fn set_line_type(self: Pin<&mut SongDocument>, code: QString) -> bool;

        /// Toggle every selected note between freestyle and normal (the F
        /// key; setSelectionType("F") routes here too).
        #[qinvokable]
        #[cxx_name = "toggleFreestyle"]
        fn toggle_freestyle(self: Pin<&mut SongDocument>) -> bool;

        /// Set one note's syllable (the inspector's Text field).
        #[qinvokable]
        #[cxx_name = "setNoteText"]
        fn set_note_text(self: Pin<&mut SongDocument>, row_id: i64, text: QString) -> bool;

        /// Re-read the #VOCALS track's vocal activity from the analysis
        /// cache and refresh, so the line health gains its coverage signal
        /// once the sheet's analysis finished (task P7-09).
        #[qinvokable]
        #[cxx_name = "refreshHealth"]
        fn refresh_health(self: Pin<&mut SongDocument>);

        /// End the song at the time (user decision 2026-11-15): write #END
        /// and remove the notes and phrase ends after it, one undo step.
        #[qinvokable]
        #[cxx_name = "endSongAt"]
        fn end_song_at(self: Pin<&mut SongDocument>, ms: f64) -> bool;

        /// Remove the #END header, one undo step.
        #[qinvokable]
        #[cxx_name = "removeSongEnd"]
        fn remove_song_end(self: Pin<&mut SongDocument>) -> bool;

        /// The time "Go to song end" jumps to: #END, else the audio length
        /// (0 or less: unknown), else the last note's end.
        #[qinvokable]
        #[cxx_name = "songEndTargetMs"]
        fn song_end_target_ms(self: &SongDocument, audio_end_ms: f64) -> f64;

        /// The line's text in the line text syntax for the Edit line
        /// dialog's field (global line index), empty past the last line.
        #[qinvokable]
        #[cxx_name = "lineText"]
        fn line_text(self: &SongDocument, line: i32) -> QString;

        /// The line text editor's preview of a text as JSON: the syllable
        /// chips, the count changes with their note picks, the count
        /// message, the refusal reason and whether Apply is possible.
        /// `picks` lists the picked line note per count change,
        /// comma-separated (-1: automatic).
        #[qinvokable]
        #[cxx_name = "previewLineText"]
        fn preview_line_text(
            self: &SongDocument,
            line: i32,
            text: QString,
            picks: QString,
        ) -> QString;

        /// Apply a line text as one undo step (the line text editor's
        /// Apply); a refusal reports through editRefused.
        #[qinvokable]
        #[cxx_name = "applyLineText"]
        fn apply_line_text(
            self: Pin<&mut SongDocument>,
            line: i32,
            text: QString,
            picks: QString,
        ) -> bool;

        /// The note's syllable without its surrounding spaces, for the
        /// inline field over the lyric label.
        #[qinvokable]
        #[cxx_name = "syllableForEditing"]
        fn syllable_for_editing(self: &SongDocument, row_id: i64) -> QString;

        /// Commit the inline field: the typed syllable replaces the note's
        /// text between its own leading and trailing spaces.
        #[qinvokable]
        #[cxx_name = "setNoteSyllable"]
        fn set_note_syllable(self: Pin<&mut SongDocument>, row_id: i64, text: QString) -> bool;

        /// The row id of the note whose lyric label covers the beat (the
        /// last note of the current voice starting at or before it), -1
        /// when none.
        #[qinvokable]
        #[cxx_name = "noteAtLyricBeat"]
        fn note_at_lyric_beat(self: &SongDocument, beat: f64) -> i64;

        /// Insert or remove the end-of-phrase marker before the selected
        /// note (the B key).
        #[qinvokable]
        #[cxx_name = "togglePhraseEndBeforeSelection"]
        fn toggle_phrase_end_before_selection(self: Pin<&mut SongDocument>) -> bool;

        /// Move one end-of-phrase marker to the beat (the phrase end
        /// handle's drag commit).
        #[qinvokable]
        #[cxx_name = "movePhraseEnd"]
        fn move_phrase_end(self: Pin<&mut SongDocument>, row_id: i64, beat: i64) -> bool;

        /// Shift the pitch of every selected note by semitone steps (the
        /// inspector's Pitch field on a multi selection).
        #[qinvokable]
        #[cxx_name = "transposeSelection"]
        fn transpose_selection(self: Pin<&mut SongDocument>, semitones: i64) -> bool;

        /// Select the note after the selection's focus in the current line
        /// (the Right key, plan 8.6); the steps stay in the line.
        #[qinvokable]
        #[cxx_name = "selectNextNote"]
        fn select_next_note(self: Pin<&mut SongDocument>);

        /// Mark the notes at the borrowed indices (song order) for review
        /// and show the pitch overlay for this song (Create song, task
        /// P10-08).
        #[qinvokable]
        #[cxx_name = "markForReview"]
        fn mark_for_review(self: Pin<&mut SongDocument>, borrowed: QList_i32);

        /// Remove every review mark (Clear marks).
        #[qinvokable]
        #[cxx_name = "clearReviewMarks"]
        fn clear_review_marks(self: Pin<&mut SongDocument>);

        /// Select the next marked note and go to its line.
        #[qinvokable]
        #[cxx_name = "selectNextMarked"]
        fn select_next_marked(self: Pin<&mut SongDocument>);

        /// Select the previous marked note and go to its line.
        #[qinvokable]
        #[cxx_name = "selectPreviousMarked"]
        fn select_previous_marked(self: Pin<&mut SongDocument>);

        /// End the pitch overlay of this song only (the toolbar's pitch
        /// button writes the setting then).
        #[qinvokable]
        #[cxx_name = "releasePitch"]
        fn release_pitch(self: Pin<&mut SongDocument>);

        /// Select the note before the selection's focus in the current line
        /// (the Left key); Left at the first note selects the whole line.
        #[qinvokable]
        #[cxx_name = "selectPreviousNote"]
        fn select_previous_note(self: Pin<&mut SongDocument>);

        /// Change the length of every selected note by the beats (the
        /// Alt+Left/Right keys).
        #[qinvokable]
        #[cxx_name = "resizeSelectionEnd"]
        fn resize_selection_end(self: Pin<&mut SongDocument>, d_beat: i64) -> bool;

        /// Turn autoplay on or off (the Shift+A key); switching it on
        /// emits autoPlayRange for the current line at once.
        #[qinvokable]
        #[cxx_name = "toggleAutoplay"]
        fn toggle_autoplay(self: Pin<&mut SongDocument>);

        /// Change one Settings page value by its key (task P8-03); false
        /// when the key, the kind or the range is refused. The change is
        /// saved at once and applied to the editor.
        #[qinvokable]
        #[cxx_name = "setSetting"]
        fn set_setting(self: Pin<&mut SongDocument>, key: &QString, value: &QVariant) -> bool;

        /// Restore every setting to its default, keeping the recent songs
        /// and the window size (UI_SPEC 4.10).
        #[qinvokable]
        #[cxx_name = "restoreDefaultSettings"]
        fn restore_default_settings(self: Pin<&mut SongDocument>);

        /// Jump to the global line index, clamped into range.
        #[qinvokable]
        #[cxx_name = "goToLine"]
        fn go_to_line(self: Pin<&mut SongDocument>, index: i32);

        /// Make the line being sung at the playback position the current
        /// line (the playback follow); never starts the autoplay.
        #[qinvokable]
        #[cxx_name = "followPlayback"]
        fn follow_playback(self: Pin<&mut SongDocument>, position_ms: f64);

        /// Move to the following line, clamped at the last one.
        #[qinvokable]
        #[cxx_name = "nextLine"]
        fn next_line(self: Pin<&mut SongDocument>);

        /// Move to the preceding line, clamped at the first one.
        #[qinvokable]
        #[cxx_name = "previousLine"]
        fn previous_line(self: Pin<&mut SongDocument>);

        /// Begin a guarded transition (open, close, reload): Continue or
        /// AskSaveChanges.
        #[qinvokable]
        #[cxx_name = "transitionStart"]
        fn transition_start(self: Pin<&mut SongDocument>) -> TransitionKind;

        /// Apply the user's choice in the Save changes? dialog.
        #[qinvokable]
        #[cxx_name = "transitionSaveChanges"]
        fn transition_save_changes(
            self: Pin<&mut SongDocument>,
            kind: SaveChangesKind,
        ) -> TransitionKind;

        /// Apply the user's choice in the Song changed on disk dialog.
        #[qinvokable]
        #[cxx_name = "transitionChangedOnDisk"]
        fn transition_changed_on_disk(
            self: Pin<&mut SongDocument>,
            kind: ChangedOnDiskKind,
        ) -> TransitionKind;

        /// Reload the song from its path as part of a guarded transition; a
        /// failure reports through `errorOccurred` and stops.
        #[qinvokable]
        #[cxx_name = "transitionReload"]
        fn transition_reload(self: Pin<&mut SongDocument>) -> TransitionKind;

        /// Check the loaded file when the window becomes active again; a
        /// silent reload already happened when ReloadSilently is returned.
        #[qinvokable]
        #[cxx_name = "checkActivation"]
        fn check_activation(self: Pin<&mut SongDocument>) -> ActivationKind;

        /// Remove every entry from the recent songs list.
        #[qinvokable]
        #[cxx_name = "clearRecentList"]
        fn clear_recent_list(self: Pin<&mut SongDocument>);

        /// Rebuild the recent songs model from the settings; QML calls it
        /// once on startup because no state change precedes it.
        #[qinvokable]
        #[cxx_name = "refreshRecents"]
        fn refresh_recents(self: Pin<&mut SongDocument>);

        /// Persist the current window size to the settings; QML sets the
        /// windowWidth and windowHeight properties before closing.
        #[qinvokable]
        #[cxx_name = "rememberWindowSize"]
        fn remember_window_size(self: Pin<&mut SongDocument>);

        /// Return and clear the backup path of the last save, empty when
        /// that save wrote none; QML shows the "backup written"
        /// notification from it.
        #[qinvokable]
        #[cxx_name = "takeLastBackup"]
        fn take_last_backup(self: Pin<&mut SongDocument>) -> QString;

        /// Return the audio file path of the track (0 mix, 1 vocals,
        /// 2 instrumental), empty when the song has no such file; the
        /// waveform lane and the playback use it.
        #[qinvokable]
        #[cxx_name = "audioPath"]
        fn audio_path(self: &SongDocument, track: i32) -> QString;

        /// Return the track the waveform lane shows while `playing` plays:
        /// the Waveform setting's fixed track while the song has its file,
        /// else the playing track (user decision 2026-12-15).
        #[qinvokable]
        #[cxx_name = "laneTrack"]
        fn lane_track(self: &SongDocument, playing: i32) -> i32;

        /// Switch the Song properties page's view on or off; while on,
        /// every refresh writes propertiesJson.
        #[qinvokable]
        #[cxx_name = "setPropertiesActive"]
        fn set_properties_active(self: Pin<&mut SongDocument>, active: bool);

        /// Set a form tag of the Song properties page as one undo step;
        /// empty removes it. False when refused (editRefused tells why).
        #[qinvokable]
        #[cxx_name = "setSongTag"]
        fn set_song_tag(self: Pin<&mut SongDocument>, tag: QString, value: QString) -> bool;

        /// Set #BPM from the typed text, keeping the notes at their audio
        /// time or changing the tempo only. False when refused.
        #[qinvokable]
        #[cxx_name = "changeBpm"]
        fn change_bpm(self: Pin<&mut SongDocument>, value: QString, keep_times: bool) -> bool;

        /// Set #GAP to the playhead time in whole ms. False when refused.
        #[qinvokable]
        #[cxx_name = "setGapToPlayhead"]
        fn set_gap_to_playhead(self: Pin<&mut SongDocument>, ms: f64) -> bool;

        /// Upgrade the song to format 1.1.0 as one undo step. False when
        /// refused or when there is nothing to upgrade.
        #[qinvokable]
        #[cxx_name = "upgradeSong"]
        fn upgrade_song(self: Pin<&mut SongDocument>) -> bool;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(*mut SongDocument, document)]
        #[qproperty(f64, position_ms, cxx_name = "positionMs")]
        #[qproperty(f64, duration_ms, cxx_name = "durationMs")]
        #[qproperty(bool, playing)]
        #[qproperty(bool, range_active, cxx_name = "rangeActive")]
        // The WRITE setters are the setRate and setTrack invokables below:
        // a generated setter would collide with them on the Rust side.
        #[qproperty(f64, rate, READ, WRITE = set_rate, NOTIFY)]
        #[qproperty(i32, track, READ, WRITE = set_track, NOTIFY)]
        #[qproperty(bool, has_vocals, cxx_name = "hasVocals")]
        #[qproperty(bool, has_instrumental, cxx_name = "hasInstrumental")]
        type Player = super::PlayerRust;
    }

    /// The audio track a playback request addresses (plan section 8.3); the
    /// values double as the i32 of the track property.
    #[qenum(Player)]
    enum Track {
        /// The mixed song audio.
        Mix,
        /// The vocals stem.
        Vocals,
        /// The instrumental stem.
        Instrumental,
    }

    unsafe extern "RustQt" {
        /// Emitted when the played range is over; QML replays it while
        /// Loop is on.
        #[qsignal]
        #[cxx_name = "rangeDone"]
        fn range_done(self: Pin<&mut Player>);

        /// Emitted with a user-facing message when a load, a switch or the
        /// playback failed; shown as a passive notification.
        #[qsignal]
        #[cxx_name = "errorOccurred"]
        fn error_occurred(self: Pin<&mut Player>, message: QString);
    }

    extern "RustQt" {
        /// Play the whole song from the current position; when no track is
        /// loaded yet, it loads first and then plays.
        #[qinvokable]
        fn play(self: Pin<&mut Player>);

        /// Pause playback.
        #[qinvokable]
        fn pause(self: Pin<&mut Player>);

        /// Play or pause, whatever does the opposite of the current state.
        #[qinvokable]
        fn toggle(self: Pin<&mut Player>);

        /// Seek to `ms` milliseconds into the song.
        #[qinvokable]
        #[cxx_name = "seekMs"]
        fn seek_ms(self: Pin<&mut Player>, ms: f64);

        /// Play only the range from start to end in milliseconds; the
        /// `rangeDone` signal follows when the range is over.
        #[qinvokable]
        #[cxx_name = "playRange"]
        fn play_range(self: Pin<&mut Player>, start_ms: f64, end_ms: f64);

        /// Change the playback rate (0.5, 0.75, 1.0); doubles as the WRITE
        /// setter of the rate property.
        #[qinvokable]
        #[cxx_name = "setRate"]
        fn set_rate(self: Pin<&mut Player>, rate: f64);

        /// Switch to the track with the enum value (0 mix, 1 vocals,
        /// 2 instrumental); doubles as the WRITE setter of the track
        /// property. The switch keeps the position, the playing state and
        /// the rate and runs on a worker thread.
        #[qinvokable]
        #[cxx_name = "setTrack"]
        fn set_track(self: Pin<&mut Player>, track: i32);

        /// Drain the bus events into the properties and follow the
        /// playhead; the FrameAnimation calls it every frame while playing.
        #[qinvokable]
        fn tick(self: Pin<&mut Player>);

        /// Follow a newly opened song: drop the old song's playback, pick
        /// the track the settings choose for the new song and publish the
        /// track availability; QML calls it on the document's songLoaded.
        #[qinvokable]
        #[cxx_name = "followDocument"]
        fn follow_document(self: Pin<&mut Player>);
    }

    impl cxx_qt::Threading for Player {}

    extern "RustQt" {
        /// The repair QObject: the pending state of the repair page's
        /// modes (plan 8.3, task P7-08). The state itself lives in the
        /// document's repair controller; every invokable mirrors it
        /// into the properties.
        #[qobject]
        #[qml_element]
        #[qproperty(*mut SongDocument, document)]
        // The WRITE setter is the setMode invokable below: a generated
        // setter would collide with it on the Rust side.
        #[qproperty(i32, mode, READ, WRITE = set_mode, NOTIFY)]
        #[qproperty(QList_QVariant, anchors)]
        #[qproperty(bool, preview_enabled, cxx_name = "previewEnabled")]
        // A negative end pin means "no end pin"; setEndPin clears with
        // a negative value.
        #[qproperty(f64, end_pin_ms, cxx_name = "endPinMs")]
        #[qproperty(bool, has_preview, cxx_name = "hasPreview")]
        #[qproperty(QList_QVariant, preview_notes, cxx_name = "previewNotes")]
        // Empty while the preview computes; the refused reason
        // otherwise (the QML decides how to show it).
        #[qproperty(QString, preview_error, cxx_name = "previewError")]
        // The overview strip's data (UI_SPEC 4.6): one hash per line of
        // the voice (startMs, endMs, health) and the racing sections as
        // inclusive ranges (first, last), plus the anchors as flag marks
        // (timeMs, badge).
        #[qproperty(QList_QVariant, overview_lines, cxx_name = "overviewLines")]
        #[qproperty(QList_QVariant, racing_sections, cxx_name = "racingSections")]
        // The row ids of the notes in the current voice's racing lines;
        // the repair sheet draws them in the negative colour (UI_SPEC 4.6).
        #[qproperty(QList_QVariant, racing_rows, cxx_name = "racingRows")]
        #[qproperty(QList_QVariant, overview_anchors, cxx_name = "overviewAnchors")]
        // The racing section around the repair target in global line
        // numbers (0-based, -1 when the line is calm or unknown), its
        // verdict (0 ok, 1 suspicious, 2 racing), the target line's
        // neighbour factor and vocal coverage (-1 unknown) for the repair
        // page's header, warning and status bar.
        #[qproperty(i32, section_first, cxx_name = "sectionFirst")]
        #[qproperty(i32, section_last, cxx_name = "sectionLast")]
        #[qproperty(i32, section_health, cxx_name = "sectionHealth")]
        #[qproperty(f64, section_factor, cxx_name = "sectionFactor")]
        #[qproperty(f64, section_coverage, cxx_name = "sectionCoverage")]
        // The section's old end and the end the pending preview gives it
        // (-1 without a section), the status bar's "becomes" times.
        #[qproperty(f64, section_start_ms, cxx_name = "sectionStartMs")]
        #[qproperty(f64, section_end_ms, cxx_name = "sectionEndMs")]
        #[qproperty(f64, section_new_end_ms, cxx_name = "sectionNewEndMs")]
        // The notes the pending preview's rounding pass had to shorten
        // (the collisions pill; 0 when no preview is pending).
        #[qproperty(i32, shortened_notes, cxx_name = "shortenedNotes")]
        // The panel's Note lengths toggle: 0 Scale, 1 Keep (the default,
        // user decision 2026-11-17). The WRITE setter is the
        // setNoteLengths invokable below.
        #[qproperty(i32, note_lengths, cxx_name = "noteLengths", READ, WRITE = set_note_lengths, NOTIFY)]
        // The block mode's state (UI_SPEC 4.7): the block's global line
        // numbers (-1 and -1 without a block), its old note span (-1
        // without a span), the note count, the scale factor the new
        // times give against the span (0.0 unknown) and the Following
        // lines toggle (0 Stay, 1 Move along; Move along is the
        // default, user decision 2026-11-17).
        #[qproperty(i32, block_first, cxx_name = "blockFirst")]
        #[qproperty(i32, block_last, cxx_name = "blockLast")]
        #[qproperty(f64, block_start_ms, cxx_name = "blockStartMs")]
        #[qproperty(f64, block_end_ms, cxx_name = "blockEndMs")]
        #[qproperty(i32, block_notes, cxx_name = "blockNotes")]
        #[qproperty(f64, block_scale, cxx_name = "blockScale")]
        // The block's new times (the fields' and the band's dragged
        // values, -1 without a block; setBlock initializes them to the
        // old span so a fresh block previews as identity).
        #[qproperty(f64, block_new_start_ms, cxx_name = "blockNewStartMs")]
        #[qproperty(f64, block_new_end_ms, cxx_name = "blockNewEndMs")]
        #[qproperty(i32, follow, READ, WRITE = set_follow, NOTIFY)]
        // The shift #GAP mode's state (UI_SPEC 4.12) as one hash: first,
        // last, voiceFirst, voiceLast (global 0-based lines, -1 absent),
        // wholeSong, anchorText, oldFirstMs, targetMs (-1 unset),
        // wantedMs, appliedMs, kind (-1 no plan, 0 #GAP, 1 beats),
        // oldGapMs, newGapMs, beats, neighbourLine, neighbourGapMs,
        // rangeStartMs, rangeEndMs and error.
        #[qproperty(QVariant, shift_state, cxx_name = "shiftState")]
        type Repair = super::RepairRust;
    }

    /// The repair page's modes (plan 6.7-6.9); the values double as the
    /// i32 of the mode property.
    #[qenum(Repair)]
    enum RepairModeKind {
        /// Anchor and stretch.
        Anchor,
        /// Block move and scale.
        Block,
        /// Tap-along.
        Tap,
        /// Shift #GAP.
        Shift,
    }

    extern "RustQt" {
        /// Pin the current line's start at `ms` audio milliseconds (the
        /// anchor mode's A key or a line dragged onto the waveform).
        #[qinvokable]
        #[cxx_name = "pinCurrentLineAt"]
        fn pin_current_line_at(self: Pin<&mut Repair>, ms: f64);

        /// Select the shift mode's lines (the lines pane's global
        /// numbering); both must belong to the same voice, otherwise the
        /// call is a silent no-op. A new first line clears the first
        /// note's new time.
        #[qinvokable]
        #[cxx_name = "setShiftRange"]
        fn set_shift_range(self: Pin<&mut Repair>, first: i32, last: i32);

        /// Set the new start of the shift range's first note in audio
        /// milliseconds (the A key, the pin button, the flag drag); a
        /// negative value clears it.
        #[qinvokable]
        #[cxx_name = "setShiftTarget"]
        fn set_shift_target(self: Pin<&mut Repair>, ms: f64);

        /// Switch the repair mode (0 anchor, 1 block, 2 tap, 3 shift); doubles
        /// as the WRITE setter of the mode property. The pending state
        /// of the other mode keeps, the preview recomputes.
        #[qinvokable]
        #[cxx_name = "setMode"]
        fn set_mode(self: Pin<&mut Repair>, mode: i32);

        /// Change the pinned time of the anchor `index`.
        #[qinvokable]
        #[cxx_name = "setAnchorMs"]
        fn set_anchor_ms(self: Pin<&mut Repair>, index: i32, ms: f64);

        /// Remove the anchor `index`.
        #[qinvokable]
        #[cxx_name = "removeAnchor"]
        fn remove_anchor(self: Pin<&mut Repair>, index: i32);

        /// Pin the song end at `ms` audio milliseconds; a negative
        /// value clears the end pin.
        #[qinvokable]
        #[cxx_name = "setEndPin"]
        fn set_end_pin(self: Pin<&mut Repair>, ms: f64);

        /// Select the block mode's lines (the lines pane's global
        /// numbering); both must belong to the same voice, otherwise
        /// the call is a silent no-op.
        #[qinvokable]
        #[cxx_name = "setBlock"]
        fn set_block(self: Pin<&mut Repair>, first: i32, last: i32);

        /// Set the block's new start and end in audio milliseconds.
        #[qinvokable]
        #[cxx_name = "setBlockTimes"]
        fn set_block_times(self: Pin<&mut Repair>, start_ms: f64, end_ms: f64);

        /// Switch what the lines after the block do (the block bar's
        /// "Following lines" toggle): 0 Stay, 1 Move along; other
        /// values are a silent no-op. Doubles as the WRITE setter of
        /// the follow property.
        #[qinvokable]
        #[cxx_name = "setFollow"]
        fn set_follow(self: Pin<&mut Repair>, follow: i32);

        /// Switch the panel's Note lengths toggle (0 Scale, 1 Keep)
        /// and clear the pending preview.
        #[qinvokable]
        #[cxx_name = "setNoteLengths"]
        fn set_note_lengths(self: Pin<&mut Repair>, lengths: i32);

        /// Commit the current mode's patch as one history step and
        /// refresh the document. False (and an `editRefused` on the
        /// document) when the patch does not fit or no song is loaded.
        #[qinvokable]
        fn apply(self: Pin<&mut Repair>) -> bool;

        /// Re-read the document: recompute the pending preview against
        /// the document as it stands and mirror the overview, section and
        /// anchor data. The repair page calls it when it opens and when
        /// the song or the current line changes while it is shown.
        #[qinvokable]
        fn refresh(self: Pin<&mut Repair>);

        /// Clear the pending preview; the document stays unchanged.
        #[qinvokable]
        fn cancel(self: Pin<&mut Repair>);

        /// Build the export dialog's payload (UI_SPEC 5.5) without
        /// writing: the file text, the changed and pinned counts, the
        /// end pin, the Factory-matching problems (sourceLine, message)
        /// and a render error. `excluded` lists the source lines the
        /// "Leave it out" actions dropped.
        #[qinvokable]
        #[cxx_name = "exportPreviewJson"]
        fn export_preview_json(self: &Repair, excluded: QList_i32) -> QHash_QString_QVariant;

        /// anchors.txt in the song's folder as a file url, the export
        /// dialog's starting target; empty without a song.
        #[qinvokable]
        #[cxx_name = "defaultExportUrl"]
        fn default_export_url(self: &Repair) -> QUrl;

        /// Whether a file url names an existing file (the export dialog
        /// asks before replacing it).
        #[qinvokable]
        #[cxx_name = "fileExists"]
        fn file_exists(self: &Repair, url: QUrl) -> bool;

        /// Write anchors.txt next to the song (with the same "Leave it
        /// out" exclusions the preview showed) and report success;
        /// QML shows the passive notification.
        #[qinvokable]
        #[cxx_name = "exportAnchors"]
        fn export_anchors(self: &Repair, url: QUrl, excluded: QList_i32) -> bool;
    }

    extern "RustQt" {
        /// The tap-along session QObject (plan 8.3, UI_SPEC 4.8): a
        /// mirror of the session the repair controller holds in tap
        /// mode, plus the key and playback handling. The `player`
        /// property is the playback the session drives (the pre-roll
        /// seek, the pause at the end).
        #[qobject]
        #[qml_element]
        #[qproperty(*mut SongDocument, document)]
        #[qproperty(*mut Player, player)]
        #[qproperty(bool, active)]
        #[qproperty(i32, mode)]
        #[qproperty(i32, state)]
        #[qproperty(i32, tap_count, cxx_name = "tapCount")]
        #[qproperty(i32, expected_count, cxx_name = "expectedCount")]
        #[qproperty(i32, current_syllable, cxx_name = "currentSyllable")]
        #[qproperty(f64, latency_ms, cxx_name = "latencyMs")]
        // The pre-roll seek target, -1 without a session.
        #[qproperty(f64, pre_roll_start_ms, cxx_name = "preRollStartMs")]
        // The tap press times in audio milliseconds, for the lane's
        // ticks.
        #[qproperty(QList_QVariant, taps)]
        // The session's lines for the page (UI_SPEC 4.8): one hash per
        // line with line (global, 0-based), syllables, wordEnds, starts and
        // ends (audio milliseconds); set when a session starts.
        #[qproperty(QList_QVariant, lines)]
        type TapSession = super::TapSessionRust;
    }

    /// What one tap pins (the TapSession's mode enum).
    #[qenum(TapSession)]
    enum TapModeKind {
        /// One tap per line; the line moves rigidly onto the tap.
        Line,
        /// One tap per syllable.
        Syllable,
    }

    /// The session states shown in the status line (UI_SPEC 4.8).
    #[qenum(TapSession)]
    enum TapStateKind {
        /// Before the first Space press.
        Ready,
        /// The pre-roll plays; presses record nothing yet.
        PreRoll,
        /// The playback is inside the range; presses record taps.
        Recording,
        /// The playback passed the last target; the session is done.
        Finished,
    }

    extern "RustQt" {
        /// Open a session over the global lines `first..=last` (the
        /// lines pane's numbering; both must belong to one voice) at
        /// the playback `rate`; the latency and the pre-roll come from
        /// the settings. False (and an `editRefused` on the document)
        /// when the song has no usable tempo or the range crosses a
        /// voice border.
        #[qinvokable]
        #[cxx_name = "startSession"]
        fn start_session(
            self: Pin<&mut TapSession>,
            first: i32,
            last: i32,
            mode: i32,
            rate: f64,
        ) -> bool;

        /// Feed the playback position every frame: the pre-roll turns
        /// into recording at the first target, the session finishes
        /// past the last target's end (and pauses the playback).
        #[qinvokable]
        fn tick(self: Pin<&mut TapSession>, position_ms: f64);

        /// A Space press: the first one starts the pre-roll (and
        /// plays the pre-roll range), the later ones record a tap at
        /// the playback position minus the latency.
        #[qinvokable]
        #[cxx_name = "keyDown"]
        fn key_down(self: Pin<&mut TapSession>, position_ms: f64);

        /// The Space release, for the tap's up time.
        #[qinvokable]
        #[cxx_name = "keyUp"]
        fn key_up(self: Pin<&mut TapSession>, position_ms: f64);

        /// Take the last tap back.
        #[qinvokable]
        #[cxx_name = "undoTap"]
        fn undo_tap(self: Pin<&mut TapSession>);

        /// End the session and pause the playback.
        #[qinvokable]
        fn stop(self: Pin<&mut TapSession>);

        /// Commit the taps as one history step (the repair mode's
        /// apply) and refresh the document. False when the taps do
        /// not fit (reported through the document's `editRefused`).
        #[qinvokable]
        #[cxx_name = "useTaps"]
        fn use_taps(self: Pin<&mut TapSession>) -> bool;

        /// Write the calibration click track (8 clicks at 1 s
        /// spacing) into the cache directory and return its url;
        /// QML plays it and measures the latency (UI_SPEC 5.7). An
        /// empty url when the cache directory is unavailable.
        #[qinvokable]
        fn calibrate(self: &TapSession) -> QUrl;
    }

    unsafe extern "RustQt" {
        /// The tap latency calibration of the "Measure tap latency"
        /// dialog (UI_SPEC 5.7): it plays the eight-click track through
        /// its own audio player and records Space presses at the playback
        /// position; the logic lives in controller/calibration.rs.
        #[qobject]
        #[qml_element]
        #[qproperty(*mut SongDocument, document)]
        #[qproperty(bool, running)]
        // The click now playing (0-based).
        #[qproperty(i32, click)]
        // One entry per click: the counted offset in ms, or null.
        #[qproperty(QList_QVariant, offsets)]
        #[qproperty(bool, has_median, cxx_name = "hasMedian")]
        #[qproperty(i32, median_ms, cxx_name = "medianMs")]
        #[qproperty(bool, complete)]
        type Calibration = super::CalibrationRust;
    }

    extern "RustQt" {
        /// Write the click track, clear the taps and play the clicks;
        /// false when the track cannot be written or played.
        #[qinvokable]
        fn start(self: Pin<&mut Calibration>) -> bool;

        /// Follow the playback every frame: the click now playing and the
        /// end of the round.
        #[qinvokable]
        fn tick(self: Pin<&mut Calibration>);

        /// A Space press at the playback position.
        #[qinvokable]
        fn tap(self: Pin<&mut Calibration>);

        /// A press recorded at the given playback position (tap uses it
        /// with the player's position; the screenshot demo feeds it).
        #[qinvokable]
        #[cxx_name = "tapAt"]
        fn tap_at(self: Pin<&mut Calibration>, position_ms: f64);

        /// Stop the clicks.
        #[qinvokable]
        fn stop(self: Pin<&mut Calibration>);

        /// Store the median as the tap latency in the settings; false
        /// without a median.
        #[qinvokable]
        #[cxx_name = "useLatency"]
        fn use_latency(self: Pin<&mut Calibration>) -> bool;
    }
}

use core::pin::Pin;

use cxx_qt::CxxQtType;

use crate::bridge::song_document::qobject::{
    ActivationKind, ChangedOnDiskKind, LinesModel, NoteRoles, NotesModel, PhraseEndRoles,
    PhraseEndsModel, Player, RecentRoles, RecentSongsModel, ResizeEdge, Roles, SaveChangesKind,
    SelectionKind, SongDocument, TransitionKind, usdx_relative_date_text,
};

/// The Rust side of the Player: the playback core plus the Q_PROPERTY
/// storage. The logic lives in the impls in bridge/player.rs.
pub struct PlayerRust {
    pub(crate) core: PlayerCore,
    /// The document the playback follows; QML sets it once on startup.
    pub(crate) document: *mut SongDocument,
    /// True while a load or a track switch runs on the worker thread.
    pub(crate) loading: bool,
    /// True when Play was pressed while the track still loads; the load
    /// finished handler starts the playback.
    pub(crate) play_requested: bool,
    /// The range a parked play request plays, None for the whole song.
    pub(crate) pending_range: Option<(f64, f64)>,
    /// True once the track was resolved for the current song (from the
    /// settings default); set_track marks it resolved too.
    pub(crate) track_resolved: bool,
    /// The song path the current playback state belongs to; a change
    /// unloads the player so the next play loads the new song's audio.
    pub(crate) loaded_song_path: String,
    // The Q_PROPERTY storage, mirrored from the core; the setters run
    // through the generated set_* methods.
    pub(crate) position_ms: f64,
    pub(crate) duration_ms: f64,
    pub(crate) playing: bool,
    pub(crate) range_active: bool,
    pub(crate) rate: f64,
    pub(crate) track: i32,
    pub(crate) has_vocals: bool,
    pub(crate) has_instrumental: bool,
}

impl Default for PlayerRust {
    /// The property storage starts with the core's values, so QML reads the
    /// core's 1x rate and track before the first publish.
    fn default() -> Self {
        let core = PlayerCore::new();
        Self {
            position_ms: core.position_ms(),
            duration_ms: core.duration_ms(),
            playing: core.playing(),
            range_active: core.range_active(),
            rate: core.rate(),
            track: core.track(),
            has_vocals: false,
            has_instrumental: false,
            document: std::ptr::null_mut(),
            loading: false,
            play_requested: false,
            pending_range: None,
            track_resolved: false,
            loaded_song_path: String::new(),
            core,
        }
    }
}

/// The Rust side of the Repair: the Q_PROPERTY storage, mirrored from
/// the document's repair controller. The logic lives in the impls in
/// bridge/repair.rs.
pub struct RepairRust {
    /// The document whose repair controller is mirrored; QML sets it
    /// once on startup.
    pub(crate) document: *mut SongDocument,
    // The Q_PROPERTY storage.
    pub(crate) mode: i32,
    pub(crate) anchors: QVariantList,
    pub(crate) preview_enabled: bool,
    pub(crate) end_pin_ms: f64,
    pub(crate) has_preview: bool,
    pub(crate) preview_notes: QVariantList,
    pub(crate) preview_error: QString,
    pub(crate) overview_lines: QVariantList,
    pub(crate) racing_sections: QVariantList,
    pub(crate) racing_rows: QVariantList,
    pub(crate) overview_anchors: QVariantList,
    pub(crate) section_first: i32,
    pub(crate) section_last: i32,
    pub(crate) section_health: i32,
    pub(crate) section_factor: f64,
    pub(crate) section_coverage: f64,
    pub(crate) section_start_ms: f64,
    pub(crate) section_end_ms: f64,
    pub(crate) section_new_end_ms: f64,
    pub(crate) shortened_notes: i32,
    pub(crate) note_lengths: i32,
    pub(crate) block_first: i32,
    pub(crate) block_last: i32,
    pub(crate) block_start_ms: f64,
    pub(crate) block_end_ms: f64,
    pub(crate) block_notes: i32,
    pub(crate) block_scale: f64,
    pub(crate) block_new_start_ms: f64,
    pub(crate) block_new_end_ms: f64,
    pub(crate) follow: i32,
    pub(crate) shift_state: QVariant,
}

impl Default for RepairRust {
    /// default starts in the anchor mode with the preview on (UI_SPEC
    /// 4.6: the Preview check is checked by default) and no end pin
    /// (the negative endPinMs).
    fn default() -> Self {
        RepairRust {
            document: std::ptr::null_mut(),
            mode: 0,
            anchors: QVariantList::default(),
            preview_enabled: true,
            end_pin_ms: -1.0,
            has_preview: false,
            preview_notes: QVariantList::default(),
            preview_error: QString::default(),
            overview_lines: QVariantList::default(),
            racing_sections: QVariantList::default(),
            racing_rows: QVariantList::default(),
            overview_anchors: QVariantList::default(),
            section_first: -1,
            section_last: -1,
            section_health: -1,
            section_factor: 0.0,
            section_coverage: -1.0,
            section_start_ms: -1.0,
            section_end_ms: -1.0,
            section_new_end_ms: -1.0,
            shortened_notes: 0,
            note_lengths: 1,
            block_first: -1,
            block_last: -1,
            block_start_ms: -1.0,
            block_end_ms: -1.0,
            block_notes: 0,
            block_scale: 0.0,
            block_new_start_ms: -1.0,
            block_new_end_ms: -1.0,
            follow: 1,
            shift_state: crate::bridge::repair::shift_state_variant(
                &crate::bridge::repair::ShiftState::default(),
            ),
        }
    }
}

/// The Rust side of the TapSession: the Q_PROPERTY storage, mirrored
/// from the repair controller's tap session. The logic lives in the
/// impls in bridge/repair.rs.
/// The Rust side of the Calibration: the round, its audio player while
/// the clicks play, and the Q_PROPERTY storage.
pub struct CalibrationRust {
    pub(crate) document: *mut SongDocument,
    pub(crate) round: crate::controller::calibration::Calibration,
    pub(crate) player: Option<usdx_audio::player::Player>,
    pub(crate) running: bool,
    pub(crate) click: i32,
    pub(crate) offsets: QVariantList,
    pub(crate) has_median: bool,
    pub(crate) median_ms: i32,
    pub(crate) complete: bool,
}

impl Default for CalibrationRust {
    fn default() -> Self {
        CalibrationRust {
            document: std::ptr::null_mut(),
            round: crate::controller::calibration::Calibration::new(),
            player: None,
            running: false,
            click: 0,
            offsets: QVariantList::default(),
            has_median: false,
            median_ms: 0,
            complete: false,
        }
    }
}

pub struct TapSessionRust {
    /// The document whose repair controller holds the session; QML
    /// sets it once on startup.
    pub(crate) document: *mut SongDocument,
    /// The playback the session drives (the pre-roll seek, the pause
    /// at the end); QML sets it once on startup.
    pub(crate) player: *mut Player,
    // The Q_PROPERTY storage.
    pub(crate) active: bool,
    pub(crate) mode: i32,
    pub(crate) state: i32,
    pub(crate) tap_count: i32,
    pub(crate) expected_count: i32,
    pub(crate) current_syllable: i32,
    pub(crate) latency_ms: f64,
    pub(crate) pre_roll_start_ms: f64,
    pub(crate) taps: QVariantList,
    pub(crate) lines: QVariantList,
}

impl Default for TapSessionRust {
    /// default starts inactive with the settings' latency; the -1
    /// preRollStartMs means "no session".
    fn default() -> Self {
        TapSessionRust {
            document: std::ptr::null_mut(),
            player: std::ptr::null_mut(),
            active: false,
            mode: 0,
            state: 0,
            tap_count: 0,
            expected_count: 0,
            current_syllable: 0,
            latency_ms: 0.0,
            pre_roll_start_ms: -1.0,
            taps: QVariantList::default(),
            lines: QVariantList::default(),
        }
    }
}

impl SongDocumentRust {
    /// The controller behind the document; the player resolves the track
    /// files through it.
    pub(crate) fn editor(&self) -> &EditorController {
        &self.controller
    }

    /// apply_repair_patch commits the repair controller's current mode
    /// patch as one history step: the tap mode applies the session's
    /// voice, the other modes the current line's voice; the selection
    /// follows its row ops. `None` when there is nothing to apply (no
    /// song, no current line).
    pub(crate) fn apply_repair_patch(&mut self) -> Option<Result<(), usdx_edit::EditError>> {
        let voice = match self.repair.mode() {
            RepairMode::Tap => self.repair.voice(),
            _ => match current_repair_target(&self.controller) {
                Some((voice, _)) => voice,
                None => return None,
            },
        };
        let applied = match self.controller.loaded_mut() {
            Some(loaded) => self.repair.apply(loaded, voice),
            None => return Some(Ok(())),
        };
        // The editor's selection stays on the same notes.
        Some(applied.map(|ops| self.controller.follow_rows(&ops)))
    }

    /// start_tap_session opens the repair controller's tap session over
    /// the global lines first..=last: the range maps through one voice
    /// and the latency and the pre-roll come from the settings. `None`
    /// without a loaded song.
    pub(crate) fn start_tap_session(
        &mut self,
        first: usize,
        last: usize,
        mode: TapMode,
        rate: f64,
    ) -> Option<Result<(), TapStartError>> {
        let loaded = self.controller.loaded()?;
        let Some((voice, first_line, last_line)) = line_range_target(&self.controller, first, last)
        else {
            return Some(Err(TapStartError::RangeCrossesVoices));
        };
        let latency_ms = f64::from(self.settings.latency_ms);
        let preroll_ms = self.settings.preroll_s * 1000.0;
        self.repair.set_mode(RepairMode::Tap);
        Some(
            self.repair
                .start_tap_session(
                    &loaded.document,
                    &loaded.song,
                    voice,
                    first_line,
                    last_line,
                    mode,
                    rate,
                    latency_ms,
                    preroll_ms,
                )
                .map_err(TapStartError::Edit),
        )
    }

    /// refresh_repair_preview recomputes the repair controller's
    /// pending preview against the loaded song and the current line's
    /// voice; Ok(false) when there is nothing to preview (no song, no
    /// current line).
    pub(crate) fn refresh_repair_preview(&mut self) -> Result<bool, usdx_edit::EditError> {
        let Some((voice, _)) = current_repair_target(&self.controller) else {
            return Ok(false);
        };
        let Some(loaded) = self.controller.loaded() else {
            return Ok(false);
        };
        self.repair
            .preview(&loaded.document, &loaded.song, voice)
            .map(|_| true)
    }

    /// The song title the anchors.txt header comment names.
    pub(crate) fn title(&self) -> &QString {
        &self.title
    }

    /// The settings behind the document; the player reads the default
    /// track from it.
    pub(crate) fn editor_settings(&self) -> &Settings {
        &self.settings
    }
}

/// One row of the lines pane model (plan section 8.3).
#[derive(Clone, PartialEq)]
pub struct LineRow {
    line_number: i32,
    start_ms: f64,
    end_ms: f64,
    text: QString,
    /// The lower-cased text, the key the search filter matches against.
    search_key: String,
    type_summary: QString,
    note_count: i32,
    health: i32,
    health_reason: QString,
    anchor: QString,
    is_current: bool,
    review: i32,
}

/// The Rust side of the LinesModel.
#[derive(Default)]
pub struct LinesModelRust {
    /// The filtered rows the model shows.
    rows: Vec<LineRow>,
    search_text: QString,
    current_row_index: i32,
    document: *mut SongDocument,
}

/// One row of the recent songs model (UI_SPEC 4.1).
pub struct RecentRow {
    title: QString,
    path_url: QString,
    display_path: QString,
    exists: bool,
    opened_text: QString,
}

/// The Rust side of the RecentSongsModel.
#[derive(Default)]
pub struct RecentSongsModelRust {
    rows: Vec<RecentRow>,
    document: *mut SongDocument,
}

/// One row of the notes model: the controller's visible note plus whether
/// it sits in the selection.
#[derive(PartialEq)]
pub struct NoteRow {
    note: VisibleNote,
    selected: bool,
    review: bool,
}

/// The Rust side of the NotesModel (plan section 8.3): the notes of the
/// current line and its global neighbours, plus the drag preview of one
/// note (None when none).
#[derive(Default)]
pub struct NotesModelRust {
    rows: Vec<NoteRow>,
    /// The dragged note's preview: the row id, the preview start beat and
    /// the preview length.
    ghost: Option<(i64, f64, i64)>,
    document: *mut SongDocument,
}

/// The Rust side of the PhraseEndsModel (plan section 8.3): the visible
/// end-of-phrase markers with their drag bounds.
#[derive(Default)]
pub struct PhraseEndsModelRust {
    rows: Vec<PhraseEndRow>,
    document: *mut SongDocument,
}

/// The Rust side of the SongDocument: the controller, the save service, the
/// settings and the Q_PROPERTY storage.
pub struct SongDocumentRust {
    controller: EditorController,
    /// The vocal activity of the song's #VOCALS track from the analysis
    /// cache, the line health's coverage signal (task P7-09); none until
    /// the sheet's analysis wrote the cache.
    pub(crate) vocal_activity: Option<usdx_audio::Activity>,
    /// The length of the song's audio (#AUDIO, else #MP3), probed when the
    /// song opens; the line health's past-end check (task P7-10, user
    /// decision 2026-11-18). None without a readable audio file.
    pub(crate) audio_end_ms: Option<f64>,
    /// Whether the Song properties page is shown, so refresh writes
    /// propertiesJson (task P8-02).
    properties_active: bool,
    /// The repair page's pending state (task P7-08); the Repair and
    /// TapSession QObjects mirror it.
    pub(crate) repair: RepairController,
    /// The sheet's time view and the song it belongs to; a different song
    /// starts a fresh view.
    view: Option<(std::path::PathBuf, TimeView)>,
    saves: SaveService,
    settings: Settings,
    /// Set when the recent list changed and the model must rebuild on the
    /// next refresh; QML also sets it once on startup.
    recents_stale: bool,
    file_path: QString,
    title: QString,
    artist: QString,
    bpm: f64,
    gap_ms: f64,
    format_version: QString,
    dirty: bool,
    read_only: bool,
    can_undo: bool,
    can_redo: bool,
    undo_text: QString,
    redo_text: QString,
    line_count: i32,
    current_line: i32,
    current_voice: i32,
    voice_count: i32,
    window_title: QString,
    is_loaded: bool,
    unsaved_steps: i32,
    save_error: QString,
    audio_present: bool,
    audio_file_name: QString,
    has_vocals: bool,
    has_instrumental: bool,
    can_save: bool,
    can_save_as: bool,
    can_play: bool,
    can_play_line: bool,
    can_loop: bool,
    can_track: bool,
    can_speed: bool,
    can_repair: bool,
    can_properties: bool,
    can_export_anchors: bool,
    current_line_start_ms: f64,
    current_line_end_ms: f64,
    view_start_ms: f64,
    view_end_ms: f64,
    song_end_beat: f64,
    end_ms: f64,
    current_line_note_count: i32,
    current_line_rate: f64,
    current_line_health: i32,
    current_line_health_reason: QString,
    current_line_type: QString,
    review_count: i32,
    current_line_review: i32,
    review_message: QString,
    current_line_review_text: QString,
    has_next_marked: bool,
    has_previous_marked: bool,
    pitch_forced: bool,
    sheet_note_starts: QVariantList,
    sheet_note_texts: QVariantList,
    sheet_note_currents: QVariantList,
    sheet_pitch_low: i32,
    sheet_pitch_high: i32,
    pitch_notes: QVariantList,
    properties_json: QString,
    window_width: i32,
    window_height: i32,
    recent_count: i32,
    status_text: QString,
    /// The application version, shown on the About page.
    app_version: QString,
    lines_model: *mut LinesModel,
    recent_model: *mut RecentSongsModel,
    notes_model: *mut NotesModel,
    phrase_ends_model: *mut PhraseEndsModel,
    /// The inspector contents of the current selection (a QVariant hash,
    /// task P5-05).
    inspector: QVariant,
    /// Whether autoplay is on (task P5-06).
    autoplay: bool,
    /// Whether the selection is exactly the current line's notes (the
    /// header says "Whole line selected" then, task P5-06).
    whole_line_selected: bool,
    /// The Settings page's values under their keys.
    setting_values: QVariant,
    /// Whether notes are selected (the Shift+P key).
    can_play_selection: bool,
    /// The selection's span in ms, 0 to 0 without a selection.
    selection_start_ms: f64,
    selection_end_ms: f64,
}

impl Default for SongDocumentRust {
    /// default loads the settings (pruning missing recent songs) and fills
    /// the properties from the empty controller, so the window title and
    /// every enablement binding are correct before the first state change.
    fn default() -> Self {
        let settings = load_settings();
        let mut controller = EditorController::default();
        apply_settings_to_controller(&mut controller, &settings);
        let saves = SaveService::new();
        let snapshot = build_snapshot(&controller, &settings, None, None);
        let setting_values = setting_values_variant(&settings);
        let [width, height] = settings.window_size.unwrap_or([1280, 800]);
        SongDocumentRust {
            controller,
            vocal_activity: None,
            properties_active: false,
            audio_end_ms: None,
            repair: RepairController::new(),
            saves,
            settings,
            recents_stale: true,
            file_path: snapshot.file_path,
            title: snapshot.title,
            artist: snapshot.artist,
            bpm: snapshot.bpm,
            gap_ms: snapshot.gap_ms,
            format_version: snapshot.format_version,
            dirty: snapshot.dirty,
            read_only: snapshot.read_only,
            can_undo: snapshot.can_undo,
            can_redo: snapshot.can_redo,
            undo_text: snapshot.undo_text,
            redo_text: snapshot.redo_text,
            line_count: snapshot.line_count,
            current_line: snapshot.current_line,
            current_voice: snapshot.current_voice,
            voice_count: snapshot.voice_count,
            window_title: snapshot.window_title,
            is_loaded: snapshot.is_loaded,
            unsaved_steps: snapshot.unsaved_steps,
            save_error: QString::default(),
            audio_present: snapshot.audio_present,
            audio_file_name: snapshot.audio_file_name,
            has_vocals: snapshot.has_vocals,
            has_instrumental: snapshot.has_instrumental,
            can_save: snapshot.can_save,
            can_save_as: snapshot.can_save_as,
            can_play: snapshot.can_play,
            can_play_line: snapshot.can_play_line,
            can_loop: snapshot.can_loop,
            can_track: snapshot.can_track,
            can_speed: snapshot.can_speed,
            can_repair: snapshot.can_repair,
            can_properties: snapshot.can_properties,
            can_export_anchors: snapshot.can_export_anchors,
            autoplay: snapshot.autoplay,
            whole_line_selected: snapshot.whole_line_selected,
            can_play_selection: snapshot.can_play_selection,
            selection_start_ms: snapshot.selection_start_ms,
            selection_end_ms: snapshot.selection_end_ms,
            current_line_start_ms: snapshot.current_line_start_ms,
            current_line_end_ms: snapshot.current_line_end_ms,
            view_start_ms: 0.0,
            view_end_ms: 0.0,
            song_end_beat: 0.0,
            end_ms: -1.0,
            view: None,
            current_line_note_count: snapshot.current_line_note_count,
            current_line_rate: snapshot.current_line_rate,
            current_line_health: snapshot.current_line_health,
            current_line_health_reason: snapshot.current_line_health_reason,
            current_line_type: snapshot.current_line_type,
            review_count: snapshot.review_count,
            current_line_review: snapshot.current_line_review,
            review_message: snapshot.review_message,
            current_line_review_text: snapshot.current_line_review_text,
            has_next_marked: snapshot.has_next_marked,
            has_previous_marked: snapshot.has_previous_marked,
            pitch_forced: snapshot.pitch_forced,
            sheet_note_starts: QVariantList::default(),
            sheet_note_texts: QVariantList::default(),
            sheet_note_currents: QVariantList::default(),
            sheet_pitch_low: -1,
            sheet_pitch_high: -1,
            pitch_notes: QVariantList::default(),
            properties_json: QString::default(),
            window_width: width,
            window_height: height,
            recent_count: snapshot.recent_count,
            status_text: QString::default(),
            app_version: QString::from(env!("CARGO_PKG_VERSION")),
            lines_model: std::ptr::null_mut(),
            recent_model: std::ptr::null_mut(),
            notes_model: std::ptr::null_mut(),
            phrase_ends_model: std::ptr::null_mut(),
            inspector: QVariant::default(),
            setting_values,
        }
    }
}

impl qobject::LinesModel {
    /// data returns the value of one line row for one role.
    pub fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(row) = self.rows.get(index.row() as usize) else {
            return QVariant::default();
        };
        match (Roles { repr: role }) {
            Roles::LineNumber => QVariant::from(&row.line_number),
            Roles::StartMs => QVariant::from(&row.start_ms),
            Roles::EndMs => QVariant::from(&row.end_ms),
            Roles::Text => QVariant::from(&row.text),
            Roles::TypeSummary => QVariant::from(&row.type_summary),
            Roles::NoteCount => QVariant::from(&row.note_count),
            Roles::Health => QVariant::from(&row.health),
            Roles::HealthReason => QVariant::from(&row.health_reason),
            Roles::Anchor => QVariant::from(&row.anchor),
            Roles::IsCurrent => QVariant::from(&row.is_current),
            Roles::Review => QVariant::from(&row.review),
            _ => QVariant::default(),
        }
    }

    /// role_names returns the role numbers of the lines pane rows.
    pub fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        roles.insert(Roles::LineNumber.repr, QByteArray::from("lineNumber"));
        roles.insert(Roles::StartMs.repr, QByteArray::from("startMs"));
        roles.insert(Roles::EndMs.repr, QByteArray::from("endMs"));
        roles.insert(Roles::Text.repr, QByteArray::from("text"));
        roles.insert(Roles::TypeSummary.repr, QByteArray::from("typeSummary"));
        roles.insert(Roles::NoteCount.repr, QByteArray::from("noteCount"));
        roles.insert(Roles::Health.repr, QByteArray::from("health"));
        roles.insert(Roles::HealthReason.repr, QByteArray::from("healthReason"));
        roles.insert(Roles::Anchor.repr, QByteArray::from("anchor"));
        roles.insert(Roles::IsCurrent.repr, QByteArray::from("isCurrent"));
        roles.insert(Roles::Review.repr, QByteArray::from("review"));
        roles
    }

    /// row_count returns the number of line rows.
    pub fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.rows.len() as i32
    }

    /// rebuild refills the rows from the document, applies the search filter
    /// and tracks where the current line sits in the filtered rows.
    pub fn rebuild(mut self: Pin<&mut Self>) {
        let search = String::from(&self.search_text).to_lowercase();
        let (rows, current) = match unsafe { self.as_ref().document().as_ref() } {
            Some(document) => {
                let rust = document.rust();
                let all = line_rows(
                    &rust.controller,
                    &rust.settings,
                    rust.vocal_activity.as_ref(),
                    rust.audio_end_ms,
                );
                let rows = if search.is_empty() {
                    all
                } else {
                    all.into_iter()
                        .filter(|row| row.search_key.contains(&search))
                        .collect()
                };
                let current = rows
                    .iter()
                    .position(|row| row.is_current)
                    .map(|position| position as i32)
                    .unwrap_or(-1);
                (rows, current)
            }
            None => (Vec::new(), -1),
        };
        // The same lines in the same order update in place, so the lines
        // pane keeps its delegates (user decision 2026-11-15).
        match row_update(&self.rows, &rows, |row| row.line_number) {
            RowUpdate::Unchanged => {}
            RowUpdate::Changed { first, last } => {
                self.as_mut().rust_mut().rows = rows;
                let top = self.lines_index_of(first as i32, 0);
                let bottom = self.lines_index_of(last as i32, 0);
                self.as_mut()
                    .lines_data_changed(&top, &bottom, &QList::<i32>::default());
            }
            RowUpdate::Reset => unsafe {
                self.as_mut().begin_reset_model();
                self.as_mut().rust_mut().rows = rows;
                self.as_mut().end_reset_model();
            },
        }
        self.as_mut().set_current_row_index(current);
    }
}

impl qobject::RecentSongsModel {
    /// data returns the value of one recent song row for one role.
    pub fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(row) = self.rows.get(index.row() as usize) else {
            return QVariant::default();
        };
        match (RecentRoles { repr: role }) {
            RecentRoles::Title => QVariant::from(&row.title),
            RecentRoles::PathUrl => QVariant::from(&row.path_url),
            RecentRoles::DisplayPath => QVariant::from(&row.display_path),
            RecentRoles::Exists => QVariant::from(&row.exists),
            RecentRoles::OpenedText => QVariant::from(&row.opened_text),
            _ => QVariant::default(),
        }
    }

    /// role_names returns the role numbers of the recent songs rows.
    pub fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        roles.insert(RecentRoles::Title.repr, QByteArray::from("title"));
        roles.insert(RecentRoles::PathUrl.repr, QByteArray::from("pathUrl"));
        roles.insert(
            RecentRoles::DisplayPath.repr,
            QByteArray::from("displayPath"),
        );
        roles.insert(RecentRoles::Exists.repr, QByteArray::from("exists"));
        roles.insert(RecentRoles::OpenedText.repr, QByteArray::from("openedText"));
        roles
    }

    /// row_count returns the number of recent song rows.
    pub fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.rows.len() as i32
    }

    /// rebuild refills the rows from the settings of the document.
    pub fn rebuild(mut self: Pin<&mut Self>) {
        let rows = match unsafe { self.as_ref().document().as_ref() } {
            Some(document) => recent_rows(&document.rust().settings),
            None => Vec::new(),
        };
        unsafe {
            self.as_mut().recent_begin_reset_model();
            self.as_mut().rust_mut().rows = rows;
            self.as_mut().recent_end_reset_model();
        }
    }

    /// entry returns one recent song as a QVariant hash for the dynamic
    /// Open Recent submenu.
    pub fn entry(&self, index: i32) -> QVariant {
        let Some(row) = self.rows.get(index as usize) else {
            return QVariant::default();
        };
        let mut hash = QHash::<QHashPair_QString_QVariant>::default();
        hash.insert(QString::from("title"), QVariant::from(&row.title));
        hash.insert(QString::from("pathUrl"), QVariant::from(&row.path_url));
        hash.insert(
            QString::from("displayPath"),
            QVariant::from(&row.display_path),
        );
        hash.insert(QString::from("exists"), QVariant::from(&row.exists));
        hash.insert(QString::from("opened"), QVariant::from(&row.opened_text));
        QVariant::from(&hash)
    }
}

impl qobject::NotesModel {
    /// data returns the value of one note row for one role.
    pub fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(row) = self.rows.get(index.row() as usize) else {
            return QVariant::default();
        };
        let note = &row.note;
        match (NoteRoles { repr: role }) {
            NoteRoles::NoteId => QVariant::from(&(note.row_id.0 as i64)),
            NoteRoles::Start => QVariant::from(&note.start),
            NoteRoles::Length => QVariant::from(&note.length),
            NoteRoles::Pitch => QVariant::from(&note.pitch),
            NoteRoles::Type => QVariant::from(&QString::from(note.kind)),
            NoteRoles::Text => QVariant::from(&QString::from(note.text.as_str())),
            NoteRoles::LineOffset => QVariant::from(&note.line_offset),
            NoteRoles::Selected => QVariant::from(&row.selected),
            NoteRoles::Review => QVariant::from(&row.review),
            NoteRoles::GhostStart => {
                let (ghost_id, ghost_start, _) = self.ghost.unwrap_or((-1, -1.0, -1));
                let beat = if ghost_id == note.row_id.0 as i64 {
                    ghost_start
                } else {
                    -1.0
                };
                QVariant::from(&beat)
            }
            NoteRoles::GhostLength => {
                let (ghost_id, _, ghost_length) = self.ghost.unwrap_or((-1, -1.0, -1));
                let length = if ghost_id == note.row_id.0 as i64 {
                    ghost_length
                } else {
                    -1
                };
                QVariant::from(&length)
            }
            _ => QVariant::default(),
        }
    }

    /// role_names returns the role numbers of the note rows.
    pub fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        roles.insert(NoteRoles::NoteId.repr, QByteArray::from("noteId"));
        roles.insert(NoteRoles::Start.repr, QByteArray::from("start"));
        roles.insert(NoteRoles::Length.repr, QByteArray::from("length"));
        roles.insert(NoteRoles::Pitch.repr, QByteArray::from("pitch"));
        roles.insert(NoteRoles::Type.repr, QByteArray::from("type"));
        roles.insert(NoteRoles::Text.repr, QByteArray::from("text"));
        roles.insert(NoteRoles::LineOffset.repr, QByteArray::from("lineOffset"));
        roles.insert(NoteRoles::Selected.repr, QByteArray::from("selected"));
        roles.insert(NoteRoles::GhostStart.repr, QByteArray::from("ghostStart"));
        roles.insert(NoteRoles::GhostLength.repr, QByteArray::from("ghostLength"));
        roles.insert(NoteRoles::Review.repr, QByteArray::from("review"));
        roles
    }

    /// row_count returns the number of note rows.
    pub fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.rows.len() as i32
    }

    /// rebuild refills the rows from every line of the song (user decision
    /// 2026-11-15: the sheet paints the whole song), with the selection
    /// state of each note.
    pub fn rebuild(mut self: Pin<&mut Self>) {
        let rows = match unsafe { self.as_ref().document().as_ref() } {
            Some(document) => {
                let controller = &document.rust().controller;
                let (lines, current) = all_lines(controller);
                match controller.loaded() {
                    Some(loaded) => {
                        let selection = controller.selection();
                        visible_notes(&loaded.document, &loaded.song, &lines, current)
                            .into_iter()
                            .map(|note| NoteRow {
                                selected: selection.contains(&note.row_id),
                                review: loaded.marks.contains(note.row_id),
                                note,
                            })
                            .collect()
                    }
                    None => Vec::new(),
                }
            }
            None => Vec::new(),
        };
        // The same notes in the same order (a selection, a line change, a
        // move, a resize, a type change) update in place, so no note
        // delegate is recreated (user decision 2026-11-15); inserts,
        // deletes, splits and merges reset.
        match row_update(&self.rows, &rows, |row| row.note.row_id) {
            RowUpdate::Unchanged => {}
            RowUpdate::Changed { first, last } => {
                self.as_mut().rust_mut().rows = rows;
                let top = self.index_of(first as i32, 0);
                let bottom = self.index_of(last as i32, 0);
                self.as_mut()
                    .notes_data_changed(&top, &bottom, &QList::<i32>::default());
            }
            RowUpdate::Reset => unsafe {
                self.as_mut().notes_begin_reset_model();
                self.as_mut().rust_mut().rows = rows;
                self.as_mut().notes_end_reset_model();
            },
        }
    }

    /// set_ghost stores the drag preview of one note and emits the ghost
    /// roles as a dataChanged over all rows: a structural reset during a
    /// drag would destroy the delegate that is being dragged. A negative
    /// row id or length clears the preview.
    pub fn set_ghost(mut self: Pin<&mut Self>, row_id: i64, start: f64, length: i64) {
        self.as_mut().rust_mut().ghost = if row_id >= 0 && length >= 0 {
            Some((row_id, start, length))
        } else {
            None
        };
        let count = self.as_ref().rust().rows.len() as i32;
        if count == 0 {
            return;
        }
        let mut roles = QList::<i32>::default();
        roles.append(NoteRoles::GhostStart.repr);
        roles.append(NoteRoles::GhostLength.repr);
        let top_left = self.index_of(0, 0);
        let bottom_right = self.index_of(count - 1, 0);
        self.notes_data_changed(&top_left, &bottom_right, &roles);
    }
}

impl qobject::PhraseEndsModel {
    /// data returns the value of one phrase end row for one role.
    pub fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(row) = self.rows.get(index.row() as usize) else {
            return QVariant::default();
        };
        match (PhraseEndRoles { repr: role }) {
            PhraseEndRoles::RowId => QVariant::from(&(row.row_id.0 as i64)),
            PhraseEndRoles::Beat => QVariant::from(&row.beat),
            PhraseEndRoles::Min => QVariant::from(&row.min),
            PhraseEndRoles::Max => QVariant::from(&row.max),
            _ => QVariant::default(),
        }
    }

    /// role_names returns the role numbers of the phrase end rows.
    pub fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        roles.insert(PhraseEndRoles::RowId.repr, QByteArray::from("rowId"));
        roles.insert(PhraseEndRoles::Beat.repr, QByteArray::from("beat"));
        roles.insert(PhraseEndRoles::Min.repr, QByteArray::from("min"));
        roles.insert(PhraseEndRoles::Max.repr, QByteArray::from("max"));
        roles
    }

    /// row_count returns the number of phrase end rows.
    pub fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.rows.len() as i32
    }

    /// rebuild refills the rows from every line of the song (user decision
    /// 2026-11-15: the sheet paints the whole song).
    pub fn rebuild(mut self: Pin<&mut Self>) {
        let rows = match unsafe { self.as_ref().document().as_ref() } {
            Some(document) => {
                let controller = &document.rust().controller;
                let (lines, _current) = all_lines(controller);
                match controller.loaded() {
                    Some(loaded) => visible_phrase_ends(&loaded.document, &loaded.song, &lines),
                    None => Vec::new(),
                }
            }
            None => Vec::new(),
        };
        // The same markers in the same order update in place.
        match row_update(&self.rows, &rows, |row| row.row_id) {
            RowUpdate::Unchanged => {}
            RowUpdate::Changed { first, last } => {
                self.as_mut().rust_mut().rows = rows;
                let top = self.phrase_ends_index_of(first as i32, 0);
                let bottom = self.phrase_ends_index_of(last as i32, 0);
                self.as_mut()
                    .phrase_ends_data_changed(&top, &bottom, &QList::<i32>::default());
            }
            RowUpdate::Reset => unsafe {
                self.as_mut().phrase_ends_begin_reset_model();
                self.as_mut().rust_mut().rows = rows;
                self.as_mut().phrase_ends_end_reset_model();
            },
        }
    }
}

impl qobject::SongDocument {
    /// open loads the song at the url.
    pub fn open(mut self: Pin<&mut Self>, url: QUrl) -> bool {
        let path = qurl_to_path(&url);
        self.as_mut().open_path(&path)
    }

    /// save writes the loaded song to its path.
    pub fn save(mut self: Pin<&mut Self>) -> bool {
        self.as_mut().save_current(false)
    }

    /// save_confirmed writes the loaded song after the user confirmed an
    /// external change.
    pub fn save_confirmed(mut self: Pin<&mut Self>) -> bool {
        self.as_mut().save_current(true)
    }

    /// save_as writes the loaded song to the url and switches to it.
    pub fn save_as(mut self: Pin<&mut Self>, url: QUrl) -> bool {
        let path = qurl_to_path(&url);
        self.as_mut().save_to(&path, false, true)
    }

    /// reload re-opens the song at its path.
    pub fn reload(mut self: Pin<&mut Self>) {
        let path = self.controller.path().map(|path| path.to_owned());
        if let Some(path) = path {
            self.as_mut().open_path(&path);
        }
    }

    /// undo reverts the last edit step and rebuilds the song view (the
    /// controller rebuilds; the song view follows the document).
    pub fn undo(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().controller.undo();
        self.as_mut().refresh();
    }

    /// redo re-applies the last undone edit step.
    pub fn redo(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().controller.redo();
        self.as_mut().refresh();
    }

    /// edit_allowed checks the commit guards: an edit needs a loaded song
    /// that is not read-only. Without a song it is a silent no-op; a
    /// read-only song reports through `editRefused`.
    fn edit_allowed(mut self: Pin<&mut Self>) -> bool {
        let (loaded, read_only) = {
            let rust = self.rust();
            (
                rust.controller.loaded().is_some(),
                rust.controller.read_only(),
            )
        };
        if !loaded {
            return false;
        }
        if read_only {
            let message = QString::from("The song is read-only.");
            self.as_mut().edit_refused(message);
            return false;
        }
        true
    }

    /// finish_edit refreshes after an applied edit or reports the refusal
    /// through `editRefused` with its UI_SPEC 6.4 text.
    fn finish_edit(mut self: Pin<&mut Self>, result: Result<(), usdx_edit::EditError>) -> bool {
        match result {
            Ok(()) => {
                self.as_mut().refresh();
                true
            }
            Err(error) => {
                let message = QString::from(shell::edit_failure_reason(&error));
                self.as_mut().edit_refused(message);
                false
            }
        }
    }

    /// select_note applies one click's selection change (plan 8.4).
    pub fn select_note(mut self: Pin<&mut Self>, id: i64, mode: SelectionKind) {
        let Some(id) = row_id_of(id) else {
            return;
        };
        let mode = match (SelectionKind { repr: mode.repr }) {
            SelectionKind::Set => SelectionMode::Set,
            SelectionKind::Add => SelectionMode::Add,
            SelectionKind::Extend => SelectionMode::Extend,
            _ => return,
        };
        self.as_mut().rust_mut().controller.select_note(id, mode);
        self.as_mut().refresh();
    }

    /// clear_selection empties the selection (a click on the empty sheet).
    pub fn clear_selection(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().controller.clear_selection();
        self.as_mut().refresh();
    }

    /// select_range replaces the selection with every note intersecting
    /// the band (plan 8.4).
    pub fn select_range(
        mut self: Pin<&mut Self>,
        start_beat: f64,
        end_beat: f64,
        low_pitch: i32,
        high_pitch: i32,
    ) {
        self.as_mut()
            .rust_mut()
            .controller
            .select_range(start_beat, end_beat, low_pitch, high_pitch);
        self.as_mut().refresh();
    }

    /// move_selection moves the selection by the committed drag deltas.
    pub fn move_selection(mut self: Pin<&mut Self>, d_beat: i64, d_pitch: i64) -> bool {
        if !self.as_mut().edit_allowed() {
            return false;
        }
        let result = self
            .as_mut()
            .rust_mut()
            .controller
            .move_selection(d_beat, d_pitch);
        self.as_mut().finish_edit(result)
    }

    /// move_selection_and_following shifts the selection and every later
    /// row of their voice as a block.
    pub fn move_selection_and_following(mut self: Pin<&mut Self>, d_beat: i64) -> bool {
        if !self.as_mut().edit_allowed() {
            return false;
        }
        let result = self
            .as_mut()
            .rust_mut()
            .controller
            .move_selection_and_following(d_beat);
        self.as_mut().finish_edit(result)
    }

    /// resize_note moves one note edge by the committed drag delta.
    pub fn resize_note(mut self: Pin<&mut Self>, id: i64, edge: ResizeEdge, d_beat: i64) -> bool {
        if !self.as_mut().edit_allowed() {
            return false;
        }
        let Some(id) = row_id_of(id) else {
            return false;
        };
        let edge = match (ResizeEdge { repr: edge.repr }) {
            ResizeEdge::Start => Edge::Start,
            ResizeEdge::End => Edge::End,
            _ => return false,
        };
        let result = self
            .as_mut()
            .rust_mut()
            .controller
            .resize_note(id, edge, d_beat);
        self.as_mut().finish_edit(result)
    }

    /// preview_move computes the snapped committed deltas of a body drag and
    /// returns them (plan 8.4: the ghost and the commit agree). The keys are
    /// dBeat and dPitch. It touches no model: a data change on every move
    /// would make every note delegate of the song rebind per mouse move.
    pub fn preview_move(
        self: Pin<&mut Self>,
        row_id: i64,
        d_beat: f64,
        d_pitch: i64,
        snap_on: bool,
        px_per_beat: f64,
    ) -> QHash<QHashPair_QString_QVariant> {
        let id = row_id_of(row_id);
        let committed = {
            let rust = self.rust();
            match (&id, rust.controller.loaded()) {
                (Some(id), Some(loaded)) => snapped_move(
                    &loaded.document,
                    &loaded.song,
                    *id,
                    d_beat,
                    d_pitch,
                    snap_on,
                    px_per_beat,
                ),
                _ => (d_beat.round() as i64, d_pitch),
            }
        };
        let mut hash = QHash::<QHashPair_QString_QVariant>::default();
        hash.insert(QString::from("dBeat"), QVariant::from(&committed.0));
        hash.insert(QString::from("dPitch"), QVariant::from(&committed.1));
        hash
    }

    /// preview_resize computes the snapped committed delta of an edge drag
    /// and returns it; like preview_move it touches no model.
    pub fn preview_resize(
        self: Pin<&mut Self>,
        row_id: i64,
        edge: ResizeEdge,
        d_beat: f64,
        snap_on: bool,
        px_per_beat: f64,
    ) -> i64 {
        let id = row_id_of(row_id);
        let edge = match (ResizeEdge { repr: edge.repr }) {
            ResizeEdge::Start => Some(Edge::Start),
            ResizeEdge::End => Some(Edge::End),
            _ => None,
        };
        let Some(edge) = edge else {
            return d_beat.round() as i64;
        };
        match (&id, self.rust().controller.loaded()) {
            (Some(id), Some(loaded)) => snapped_resize(
                &loaded.document,
                &loaded.song,
                *id,
                edge,
                d_beat,
                snap_on,
                px_per_beat,
            ),
            _ => d_beat.round() as i64,
        }
    }

    /// insert_note inserts a note after the last selected one or after the
    /// current line's last note (task P5-05).
    pub fn insert_note(mut self: Pin<&mut Self>) -> bool {
        if !self.as_mut().edit_allowed() {
            return false;
        }
        let result = self.as_mut().rust_mut().controller.insert_note_after();
        self.as_mut().finish_edit(result)
    }

    /// insert_note_at inserts a note at the beat with the length and the
    /// MIDI pitch (round R-07).
    pub fn insert_note_at(mut self: Pin<&mut Self>, beat: i64, length: i64, pitch: i32) -> bool {
        if !self.as_mut().edit_allowed() {
            return false;
        }
        let relative = i64::from(pitch - crate::controller::notes::PITCH_C4_MIDI);
        let result = self
            .as_mut()
            .rust_mut()
            .controller
            .insert_note_at(beat, length, relative);
        self.as_mut().finish_edit(result)
    }

    /// delete_selection deletes every selected note.
    pub fn delete_selection(mut self: Pin<&mut Self>) -> bool {
        if !self.as_mut().edit_allowed() {
            return false;
        }
        let result = self.as_mut().rust_mut().controller.delete_selection();
        self.as_mut().finish_edit(result)
    }

    /// split_selection_at splits the single selected note at the beat.
    pub fn split_selection_at(mut self: Pin<&mut Self>, beat: i64) -> bool {
        if !self.as_mut().edit_allowed() {
            return false;
        }
        let result = self.as_mut().rust_mut().controller.split_selection_at(beat);
        self.as_mut().finish_edit(result)
    }

    /// merge_selection merges the single selected note with the next one.
    pub fn merge_selection(mut self: Pin<&mut Self>) -> bool {
        if !self.as_mut().edit_allowed() {
            return false;
        }
        let result = self
            .as_mut()
            .rust_mut()
            .controller
            .merge_selection_with_next();
        self.as_mut().finish_edit(result)
    }

    /// set_selection_type sets the type of every selected note; the code
    /// "F" toggles freestyle instead (UI_SPEC: the F key toggles).
    /// set_line_type sets the type of every note of the current line
    /// (user decision 2026-11-15); one undo step.
    pub fn set_line_type(mut self: Pin<&mut Self>, code: QString) -> bool {
        if !self.as_mut().edit_allowed() {
            return false;
        }
        let Some(first) = code.to_string().chars().next() else {
            return false;
        };
        let result = self
            .as_mut()
            .rust_mut()
            .controller
            .set_current_line_type(first);
        self.as_mut().finish_edit(result)
    }

    pub fn set_selection_type(mut self: Pin<&mut Self>, code: QString) -> bool {
        if code.to_string() == "F" {
            return self.as_mut().toggle_freestyle();
        }
        if !self.as_mut().edit_allowed() {
            return false;
        }
        let Some(first) = code.to_string().chars().next() else {
            return false;
        };
        let result = self
            .as_mut()
            .rust_mut()
            .controller
            .set_selection_type(first);
        self.as_mut().finish_edit(result)
    }

    /// toggle_freestyle toggles every selected note between freestyle and
    /// normal.
    pub fn toggle_freestyle(mut self: Pin<&mut Self>) -> bool {
        if !self.as_mut().edit_allowed() {
            return false;
        }
        let result = self
            .as_mut()
            .rust_mut()
            .controller
            .toggle_freestyle_selection();
        self.as_mut().finish_edit(result)
    }

    /// set_note_text sets one note's syllable.
    pub fn set_note_text(mut self: Pin<&mut Self>, row_id: i64, text: QString) -> bool {
        if !self.as_mut().edit_allowed() {
            return false;
        }
        let Some(id) = row_id_of(row_id) else {
            return false;
        };
        let result = self
            .as_mut()
            .rust_mut()
            .controller
            .set_note_text(id, &text.to_string());
        self.as_mut().finish_edit(result)
    }

    /// refresh_health re-reads the cached vocal activity and refreshes the
    /// line health.
    pub fn refresh_health(mut self: Pin<&mut Self>) {
        let activity = cached_vocal_activity(&self.controller, &self.settings);
        self.as_mut().rust_mut().get_mut().vocal_activity = activity;
        self.as_mut().refresh();
    }

    /// end_song_at writes #END at the time and removes what follows it.
    pub fn end_song_at(mut self: Pin<&mut Self>, ms: f64) -> bool {
        if !self.as_mut().edit_allowed() {
            return false;
        }
        let result = self.as_mut().rust_mut().controller.end_song_at(ms);
        self.as_mut().finish_edit(result)
    }

    /// remove_song_end drops the #END header.
    pub fn remove_song_end(mut self: Pin<&mut Self>) -> bool {
        if !self.as_mut().edit_allowed() {
            return false;
        }
        let result = self.as_mut().rust_mut().controller.remove_song_end();
        self.as_mut().finish_edit(result)
    }

    /// song_end_target_ms returns the time "Go to song end" jumps to.
    pub fn song_end_target_ms(&self, audio_end_ms: f64) -> f64 {
        let rust = self.rust();
        let Some(loaded) = rust.controller.loaded() else {
            return 0.0;
        };
        let notes_end_ms = loaded.song.timing.map_or(0.0, |timing| {
            timing.beat_to_ms(song_end_beat(&loaded.document, &loaded.song))
        });
        crate::controller::song_end::song_end_target_ms(
            Some(audio_end_ms),
            rust.controller.end_ms(),
            notes_end_ms,
        )
    }

    /// line_text returns the line's text in the line text syntax.
    pub fn line_text(&self, line: i32) -> QString {
        usize::try_from(line)
            .ok()
            .and_then(|line| self.rust().controller.line_text(line))
            .map(QString::from)
            .unwrap_or_default()
    }

    /// preview_line_text describes the text's plan for the Edit line
    /// dialog as JSON.
    pub fn preview_line_text(&self, line: i32, text: QString, picks: QString) -> QString {
        let Ok(line) = usize::try_from(line) else {
            return QString::default();
        };
        let preview = self.rust().controller.preview_line_text(
            line,
            &text.to_string(),
            &line_text::parse_picks(&picks.to_string()),
        );
        QString::from(line_text::preview_json(&preview))
    }

    /// apply_line_text applies the text to the line as one undo step.
    pub fn apply_line_text(
        mut self: Pin<&mut Self>,
        line: i32,
        text: QString,
        picks: QString,
    ) -> bool {
        if !self.as_mut().edit_allowed() {
            return false;
        }
        let Ok(line) = usize::try_from(line) else {
            return false;
        };
        let result = self.as_mut().rust_mut().controller.apply_line_text(
            line,
            &text.to_string(),
            &line_text::parse_picks(&picks.to_string()),
        );
        self.as_mut().finish_edit(result.map(|_| ()))
    }

    /// syllable_for_editing returns the note's syllable without its
    /// surrounding spaces.
    pub fn syllable_for_editing(&self, row_id: i64) -> QString {
        row_id_of(row_id)
            .and_then(|id| self.rust().controller.syllable_for_editing(id))
            .map(QString::from)
            .unwrap_or_default()
    }

    /// set_note_syllable commits the inline field's syllable.
    pub fn set_note_syllable(mut self: Pin<&mut Self>, row_id: i64, text: QString) -> bool {
        if !self.as_mut().edit_allowed() {
            return false;
        }
        let Some(id) = row_id_of(row_id) else {
            return false;
        };
        let result = self
            .as_mut()
            .rust_mut()
            .controller
            .set_note_syllable(id, &text.to_string());
        self.as_mut().finish_edit(result.map(|_| ()))
    }

    /// note_at_lyric_beat returns the row id of the note whose lyric label
    /// covers the beat, -1 when none.
    pub fn note_at_lyric_beat(&self, beat: f64) -> i64 {
        self.rust()
            .controller
            .note_at_lyric_beat(beat)
            .map_or(-1, |id| i64::from(id.0))
    }

    /// toggle_phrase_end_before_selection inserts or removes the
    /// end-of-phrase marker before the selected note.
    pub fn toggle_phrase_end_before_selection(mut self: Pin<&mut Self>) -> bool {
        if !self.as_mut().edit_allowed() {
            return false;
        }
        let result = self
            .as_mut()
            .rust_mut()
            .controller
            .toggle_phrase_end_before_selection();
        self.as_mut().finish_edit(result)
    }

    /// move_phrase_end moves one end-of-phrase marker to the beat.
    pub fn move_phrase_end(mut self: Pin<&mut Self>, row_id: i64, beat: i64) -> bool {
        if !self.as_mut().edit_allowed() {
            return false;
        }
        let Some(id) = row_id_of(row_id) else {
            return false;
        };
        let result = self
            .as_mut()
            .rust_mut()
            .controller
            .move_phrase_end(id, beat);
        self.as_mut().finish_edit(result)
    }

    /// transpose_selection shifts the pitch of every selected note.
    pub fn transpose_selection(mut self: Pin<&mut Self>, semitones: i64) -> bool {
        if !self.as_mut().edit_allowed() {
            return false;
        }
        let result = self
            .as_mut()
            .rust_mut()
            .controller
            .transpose_selection(semitones);
        self.as_mut().finish_edit(result)
    }

    /// mark_for_review marks the borrowed notes (song-order indices) and
    /// shows the pitch overlay for this song (task P10-08).
    pub fn mark_for_review(mut self: Pin<&mut Self>, borrowed: QList<i32>) {
        let borrowed: Vec<usize> = borrowed
            .iter()
            .filter_map(|index| usize::try_from(*index).ok())
            .collect();
        let controller = &mut self.as_mut().rust_mut().controller;
        controller.mark_for_review(&borrowed);
        controller.force_pitch(true);
        self.as_mut().refresh();
    }

    /// clear_review_marks removes every review mark (Clear marks).
    pub fn clear_review_marks(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().controller.clear_review_marks();
        self.as_mut().refresh();
    }

    /// select_next_marked selects the next marked note (Next marked note).
    pub fn select_next_marked(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().controller.select_next_marked();
        self.as_mut().refresh();
    }

    /// select_previous_marked selects the previous marked note (Previous).
    pub fn select_previous_marked(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().controller.select_previous_marked();
        self.as_mut().refresh();
    }

    /// release_pitch ends this song's pitch overlay override.
    pub fn release_pitch(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().controller.force_pitch(false);
        self.as_mut().refresh();
    }

    /// select_next_note applies the Right key (task P5-06).
    pub fn select_next_note(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().controller.navigate_right();
        self.as_mut().refresh();
    }

    /// select_previous_note applies the Left key.
    pub fn select_previous_note(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().controller.navigate_left();
        self.as_mut().refresh();
    }

    /// resize_selection_end changes the length of every selected note.
    pub fn resize_selection_end(mut self: Pin<&mut Self>, d_beat: i64) -> bool {
        if !self.as_mut().edit_allowed() {
            return false;
        }
        let result = self
            .as_mut()
            .rust_mut()
            .controller
            .resize_selection_end(d_beat);
        self.as_mut().finish_edit(result)
    }

    /// toggle_autoplay turns autoplay on or off and hands the current
    /// line's padded play range to the player when it switched on.
    pub fn toggle_autoplay(mut self: Pin<&mut Self>) {
        let on = !self.rust().controller.autoplay();
        self.as_mut().rust_mut().controller.set_autoplay(on);
        // Shift+A and the Settings page share the remembered value.
        self.as_mut().rust_mut().get_mut().settings.autoplay = on;
        persist_settings(&self.settings);
        self.as_mut().publish_setting_values();
        self.as_mut().emit_pending_play_range();
        self.as_mut().refresh();
    }

    /// set_setting changes one Settings page value, saves the settings
    /// and applies the change: autoplay and the line padding to the
    /// controller, a threshold or the noise-floor margin to the line
    /// health (the vocal activity is recomputed from the cached levels).
    pub fn set_setting(mut self: Pin<&mut Self>, key: &QString, value: &QVariant) -> bool {
        let key = key.to_string();
        let Some(value) = setting_value_of(value) else {
            return false;
        };
        let result = self
            .as_mut()
            .rust_mut()
            .get_mut()
            .settings
            .set_value(&key, value);
        if let Err(error) = result {
            log::warn!("The setting was refused: {error}");
            return false;
        }
        self.as_mut().settings_changed();
        true
    }

    /// restore_default_settings restores the defaults (keeping the recent
    /// songs and the window size), saves and applies them.
    pub fn restore_default_settings(mut self: Pin<&mut Self>) {
        self.as_mut()
            .rust_mut()
            .get_mut()
            .settings
            .restore_defaults();
        self.as_mut().settings_changed();
    }

    /// settings_changed saves the settings and applies them to the
    /// controller, the line health and the settingValues property.
    fn settings_changed(mut self: Pin<&mut Self>) {
        persist_settings(&self.settings);
        {
            let rust = self.as_mut().rust_mut().get_mut();
            apply_settings_to_controller(&mut rust.controller, &rust.settings);
            rust.vocal_activity = cached_vocal_activity(&rust.controller, &rust.settings);
        }
        self.as_mut().publish_setting_values();
        self.as_mut().refresh();
    }

    /// store_latency_ms stores the tap latency (the calibration's Use
    /// button), saves the settings and shows it on the Settings page.
    pub(crate) fn store_latency_ms(mut self: Pin<&mut Self>, ms: u32) {
        self.as_mut().rust_mut().get_mut().settings.latency_ms = ms;
        self.as_mut().settings_changed();
    }

    /// publish_setting_values mirrors the Settings page's values into the
    /// settingValues property.
    fn publish_setting_values(mut self: Pin<&mut Self>) {
        let values = setting_values_variant(&self.settings);
        self.as_mut().set_setting_values(values);
    }

    /// emit_pending_play_range takes the controller's pending play range
    /// and emits it as the autoPlayRange signal.
    fn emit_pending_play_range(mut self: Pin<&mut Self>) {
        let range = self
            .as_mut()
            .rust_mut()
            .controller
            .take_pending_play_range();
        if let Some((start, end)) = range {
            self.as_mut().autoplay_range(start, end);
        }
    }

    /// publish_inspector copies the inspector state of the current
    /// selection into the inspector property (task P5-05). The hash keys
    /// are label, editable, single, count, typeCode, start, length,
    /// pitch, pitchCommon, pitchName, text and pitchEditable.
    fn publish_inspector(mut self: Pin<&mut Self>) {
        let ids: Vec<RowId> = self.rust().controller.selection().iter().copied().collect();
        let state = {
            let rust = self.rust();
            match rust.controller.loaded() {
                Some(loaded) => inspector_state(&loaded.document, &loaded.song, &ids),
                None => InspectorState::None,
            }
        };
        let editable = self.controller.is_loaded() && !self.controller.read_only();
        let mut hash = QHash::<QHashPair_QString_QVariant>::default();
        match &state {
            InspectorState::None => {
                hash.insert(
                    QString::from("label"),
                    QVariant::from(&QString::from("No note selected")),
                );
            }
            InspectorState::Single {
                label,
                type_code,
                start,
                length,
                pitch,
                pitch_name,
                text,
                pitch_editable,
            } => {
                hash.insert(
                    QString::from("label"),
                    QVariant::from(&QString::from(label.clone())),
                );
                hash.insert(
                    QString::from("noteId"),
                    QVariant::from(&ids.first().map(|id| i64::from(id.0)).unwrap_or(-1)),
                );
                hash.insert(
                    QString::from("typeCode"),
                    QVariant::from(&QString::from(type_code.to_string())),
                );
                hash.insert(QString::from("start"), QVariant::from(start));
                hash.insert(QString::from("length"), QVariant::from(length));
                hash.insert(QString::from("pitch"), QVariant::from(pitch));
                hash.insert(
                    QString::from("pitchName"),
                    QVariant::from(&QString::from(pitch_name.clone())),
                );
                hash.insert(
                    QString::from("text"),
                    QVariant::from(&QString::from(text.clone())),
                );
                hash.insert(
                    QString::from("pitchEditable"),
                    QVariant::from(pitch_editable),
                );
            }
            InspectorState::Multi {
                count,
                type_code,
                common_pitch,
            } => {
                hash.insert(
                    QString::from("label"),
                    QVariant::from(&QString::from(format!(
                        "{count} note{} selected",
                        if *count == 1 { "" } else { "s" }
                    ))),
                );
                hash.insert(
                    QString::from("typeCode"),
                    QVariant::from(&QString::from(
                        type_code.map(|code| code.to_string()).unwrap_or_default(),
                    )),
                );
                hash.insert(
                    QString::from("pitch"),
                    QVariant::from(&common_pitch.unwrap_or(0)),
                );
                hash.insert(
                    QString::from("pitchCommon"),
                    QVariant::from(&common_pitch.is_some()),
                );
            }
        }
        hash.insert(QString::from("editable"), QVariant::from(&editable));
        hash.insert(
            QString::from("single"),
            QVariant::from(&matches!(state, InspectorState::Single { .. })),
        );
        hash.insert(
            QString::from("count"),
            QVariant::from(&match &state {
                InspectorState::None => 0,
                InspectorState::Single { .. } => 1,
                InspectorState::Multi { count, .. } => *count as i32,
            }),
        );
        self.as_mut().set_inspector(QVariant::from(&hash));
    }

    /// go_to_line jumps to the global line index.
    pub fn go_to_line(mut self: Pin<&mut Self>, index: i32) {
        if index >= 0 {
            self.as_mut()
                .rust_mut()
                .controller
                .go_to_line(index as usize);
        }
        self.as_mut().emit_pending_play_range();
        self.as_mut().refresh();
    }

    /// follow_playback moves the current line to the line being sung at
    /// `position_ms` and refreshes only when it changed, so the per-frame
    /// calls during playback cost nothing between line changes.
    pub fn follow_playback(mut self: Pin<&mut Self>, position_ms: f64) {
        if self
            .as_mut()
            .rust_mut()
            .controller
            .follow_playback(position_ms)
        {
            self.as_mut().refresh();
        }
    }

    /// next_line moves to the following line.
    pub fn next_line(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().controller.next_line();
        self.as_mut().emit_pending_play_range();
        self.as_mut().refresh();
    }

    /// previous_line moves to the preceding line.
    pub fn previous_line(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().controller.previous_line();
        self.as_mut().emit_pending_play_range();
        self.as_mut().refresh();
    }

    /// transition_start begins a guarded transition.
    pub fn transition_start(mut self: Pin<&mut Self>) -> TransitionKind {
        let transition = shell::transition_start(&self.controller);
        self.as_mut().route_save_transition(transition)
    }

    /// transition_save_changes applies the Save changes? dialog choice.
    pub fn transition_save_changes(
        mut self: Pin<&mut Self>,
        kind: SaveChangesKind,
    ) -> TransitionKind {
        let choice = match (SaveChangesKind { repr: kind.repr }) {
            SaveChangesKind::Save => shell::SaveChangesChoice::Save,
            SaveChangesKind::Discard => shell::SaveChangesChoice::Discard,
            _ => shell::SaveChangesChoice::Cancel,
        };
        let transition = {
            let rust = self.as_mut().rust_mut().get_mut();
            shell::transition_save_changes(&mut rust.controller, &mut rust.saves, choice)
        };
        if choice == shell::SaveChangesChoice::Save && transition == shell::Transition::Continue {
            self.as_mut().set_save_error(QString::default());
        }
        self.as_mut().route_save_transition(transition)
    }

    /// transition_changed_on_disk applies the Song changed on disk dialog
    /// choice.
    pub fn transition_changed_on_disk(
        mut self: Pin<&mut Self>,
        kind: ChangedOnDiskKind,
    ) -> TransitionKind {
        let choice = match (ChangedOnDiskKind { repr: kind.repr }) {
            ChangedOnDiskKind::Overwrite => shell::ChangedOnDiskChoice::Overwrite,
            ChangedOnDiskKind::Reload => shell::ChangedOnDiskChoice::Reload,
            _ => shell::ChangedOnDiskChoice::Cancel,
        };
        let transition = {
            let rust = self.as_mut().rust_mut().get_mut();
            shell::transition_changed_on_disk(&mut rust.controller, &mut rust.saves, choice)
        };
        if choice == shell::ChangedOnDiskChoice::Overwrite
            && transition == shell::Transition::Continue
        {
            self.as_mut().set_save_error(QString::default());
        }
        match choice {
            // Overwrite goes through the save flow; its failures are save
            // failures and reach the banner.
            shell::ChangedOnDiskChoice::Overwrite => {
                self.as_mut().route_save_transition(transition)
            }
            // Reload and Cancel route read failures to the open error
            // dialog.
            _ => self.as_mut().route_open_transition(transition),
        }
    }

    /// transition_reload reloads as part of a guarded transition.
    pub fn transition_reload(mut self: Pin<&mut Self>) -> TransitionKind {
        let transition = {
            let rust = self.as_mut().rust_mut().get_mut();
            shell::transition_reload(&mut rust.controller)
        };
        self.as_mut().route_open_transition(transition)
    }

    /// check_activation checks the loaded file when the window becomes
    /// active again; a silent reload happens here, QML only notifies.
    pub fn check_activation(mut self: Pin<&mut Self>) -> ActivationKind {
        let change = shell::activation_change(&self.controller, &self.saves);
        match change {
            shell::ActivationChange::Unchanged => ActivationKind::Unchanged,
            shell::ActivationChange::Failed(reason) => {
                // The check already failed once; keep the session as it is
                // instead of throwing an error at the user.
                log::warn!("The file could not be checked on activation: {reason}");
                ActivationKind::Unchanged
            }
            shell::ActivationChange::ReloadSilently => {
                // Reload here, not through open_path: a reload must not
                // touch the recent list. A failure reports through the open
                // error dialog.
                let path = self.controller.path().map(|path| path.to_owned());
                if let Some(path) = path {
                    let result = self.as_mut().rust_mut().get_mut().controller.open(&path);
                    match result {
                        Ok(()) => {
                            self.as_mut().refresh();
                            self.as_mut().song_loaded();
                        }
                        Err(message) => self.as_mut().fail(&QString::from(message)),
                    }
                }
                ActivationKind::ReloadSilently
            }
            shell::ActivationChange::AskChangedOnDisk => ActivationKind::AskChangedOnDisk,
        }
    }

    /// clear_recent_list removes every recent song entry and persists.
    pub fn clear_recent_list(mut self: Pin<&mut Self>) {
        {
            let rust = self.as_mut().rust_mut().get_mut();
            rust.settings.recent_files.clear();
            persist_settings(&rust.settings);
            rust.recents_stale = true;
        }
        self.as_mut().refresh();
    }

    /// refresh_recents rebuilds the recent songs model on demand.
    pub fn refresh_recents(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().recents_stale = true;
        self.as_mut().rebuild_recents_if_stale();
    }

    /// remember_window_size persists the window size the QML reported.
    pub fn remember_window_size(mut self: Pin<&mut Self>) {
        let rust = self.as_mut().rust_mut().get_mut();
        rust.settings.window_size = Some([rust.window_width, rust.window_height]);
        persist_settings(&rust.settings);
    }

    /// take_last_backup returns and clears the backup path of the last save.
    pub fn take_last_backup(mut self: Pin<&mut Self>) -> QString {
        let backup = self.as_mut().rust_mut().get_mut().saves.take_last_backup();
        backup
            .map(|path| QString::from(path.to_string_lossy().into_owned()))
            .unwrap_or_default()
    }

    /// audio_path returns the audio file of the track, empty when the song
    /// has none; the waveform lane and the playback use it (plan 8.3).
    pub fn audio_path(&self, track: i32) -> QString {
        let rust = self.rust();
        let Some(kind) = crate::bridge::player::track_kind(track) else {
            return QString::default();
        };
        shell::track_path(&rust.controller, kind)
            .map(|path| QString::from(path.to_string_lossy().into_owned()))
            .unwrap_or_default()
    }

    /// lane_track picks the waveform lane's track from the setting and the
    /// song's audio files.
    pub fn lane_track(&self, playing: i32) -> i32 {
        let rust = self.rust();
        let has = |kind| shell::track_path(&rust.controller, kind).is_some();
        crate::bridge::player::lane_track(
            rust.editor_settings().waveform_track,
            playing,
            has(shell::TrackKind::Mix),
            has(shell::TrackKind::Vocals),
            has(shell::TrackKind::Instrumental),
        )
    }

    /// open_path loads the song at the path and reports the outcome.
    fn open_path(mut self: Pin<&mut Self>, path: &Path) -> bool {
        let result = self.as_mut().rust_mut().get_mut().controller.open(path);
        match result {
            Ok(()) => {
                {
                    let rust = self.as_mut().rust_mut().get_mut();
                    let opened = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|duration| duration.as_secs())
                        .unwrap_or(0);
                    rust.settings.remember_recent_file(path, opened);
                    persist_settings(&rust.settings);
                    rust.recents_stale = true;
                    rust.vocal_activity = cached_vocal_activity(&rust.controller, &rust.settings);
                    rust.audio_end_ms = probed_audio_end(&rust.controller);
                    // The shift mode's range named the old song's lines.
                    rust.repair.forget_shift();
                }
                self.as_mut().refresh();
                self.as_mut().song_loaded();
                true
            }
            Err(message) => {
                self.as_mut().fail(&QString::from(message));
                false
            }
        }
    }

    /// save_current writes the loaded song to its own path.
    fn save_current(mut self: Pin<&mut Self>, confirmed: bool) -> bool {
        let path = self.controller.path().map(|path| path.to_owned());
        let Some(path) = path else {
            self.as_mut().fail(&QString::from("No song is open."));
            return false;
        };
        self.as_mut().save_to(&path, confirmed, false)
    }

    /// save_to runs the save service against `path`.
    fn save_to(mut self: Pin<&mut Self>, path: &Path, confirmed: bool, switch: bool) -> bool {
        let result = {
            // get_mut is fine: the Rust struct holds no pinned data.
            let rust = self.as_mut().rust_mut().get_mut();
            match rust.controller.loaded_mut() {
                Some(loaded) => {
                    if confirmed {
                        rust.saves.save_confirmed(loaded, path)
                    } else {
                        rust.saves.save(loaded, path)
                    }
                }
                // The path only exists when a song is open, so this arm is
                // unreachable in normal flow; it keeps the match total.
                None => Err(SaveError::ReadOnly),
            }
        };
        match result {
            Ok(()) => {
                if switch && let Some(loaded) = self.as_mut().rust_mut().controller.loaded_mut() {
                    loaded.path = path.to_owned();
                }
                self.as_mut().set_save_error(QString::default());
                self.as_mut().refresh();
                true
            }
            Err(SaveError::ExternalChange) => {
                self.as_mut().set_status_text(QString::from(
                    "The file changed on disk since it was loaded.",
                ));
                self.as_mut().external_change_detected();
                false
            }
            Err(error) => {
                self.as_mut()
                    .report_save_failure(QString::from(shell::save_failure_reason(&error, path)));
                false
            }
        }
    }

    /// refresh mirrors the controller state into the Q_PROPERTYs and the
    /// models.
    pub(crate) fn refresh(mut self: Pin<&mut Self>) {
        self.as_mut().sync();
        self.as_mut().publish_inspector();
        if let Some(model) = unsafe { self.as_ref().lines_model().as_mut() } {
            let pinned = unsafe { Pin::new_unchecked(model) };
            pinned.rebuild();
        }
        if let Some(model) = unsafe { self.as_ref().notes_model().as_mut() } {
            let pinned = unsafe { Pin::new_unchecked(model) };
            pinned.rebuild();
        }
        if let Some(model) = unsafe { self.as_ref().phrase_ends_model().as_mut() } {
            let pinned = unsafe { Pin::new_unchecked(model) };
            pinned.rebuild();
        }
        self.as_mut().rebuild_recents_if_stale();
    }

    /// follow_current_line moves the sheet's time view to the current line
    /// by the rule of UI_SPEC 3.2; another song starts a fresh view.
    fn follow_current_line(mut self: Pin<&mut Self>, loaded: bool, start_ms: f64, end_ms: f64) {
        let song = self.controller.path().map(|path| path.to_owned());
        let (Some(song), true) = (song, loaded) else {
            self.as_mut().rust_mut().view = None;
            return;
        };
        let previous = self
            .view
            .as_ref()
            .filter(|(path, _)| *path == song)
            .map(|(_, view)| *view);
        let view = follow_line(previous, start_ms, end_ms);
        self.as_mut().rust_mut().view = Some((song, view));
        self.as_mut().set_view_start_ms(view.start_ms);
        self.as_mut().set_view_end_ms(view.end_ms);
    }

    /// sync copies the controller state into the Q_PROPERTY storage.
    fn sync(mut self: Pin<&mut Self>) {
        let snapshot = build_snapshot(
            &self.controller,
            &self.settings,
            self.vocal_activity.as_ref(),
            self.audio_end_ms,
        );
        self.as_mut().set_file_path(snapshot.file_path);
        self.as_mut().set_title(snapshot.title);
        self.as_mut().set_artist(snapshot.artist);
        self.as_mut().set_bpm(snapshot.bpm);
        self.as_mut().set_gap_ms(snapshot.gap_ms);
        self.as_mut().set_format_version(snapshot.format_version);
        self.as_mut().set_dirty(snapshot.dirty);
        self.as_mut().set_read_only(snapshot.read_only);
        self.as_mut().set_can_undo(snapshot.can_undo);
        self.as_mut().set_can_redo(snapshot.can_redo);
        self.as_mut().set_undo_text(snapshot.undo_text);
        self.as_mut().set_redo_text(snapshot.redo_text);
        self.as_mut().set_line_count(snapshot.line_count);
        self.as_mut().set_current_line(snapshot.current_line);
        self.as_mut().set_current_voice(snapshot.current_voice);
        self.as_mut().set_voice_count(snapshot.voice_count);
        self.as_mut().set_window_title(snapshot.window_title);
        self.as_mut().set_is_loaded(snapshot.is_loaded);
        self.as_mut().set_unsaved_steps(snapshot.unsaved_steps);
        self.as_mut().set_audio_present(snapshot.audio_present);
        self.as_mut().set_audio_file_name(snapshot.audio_file_name);
        self.as_mut().set_has_vocals(snapshot.has_vocals);
        self.as_mut()
            .set_has_instrumental(snapshot.has_instrumental);
        self.as_mut().set_can_save(snapshot.can_save);
        self.as_mut().set_can_save_as(snapshot.can_save_as);
        self.as_mut().set_can_play(snapshot.can_play);
        self.as_mut().set_can_play_line(snapshot.can_play_line);
        self.as_mut().set_can_loop(snapshot.can_loop);
        self.as_mut().set_can_track(snapshot.can_track);
        self.as_mut().set_can_speed(snapshot.can_speed);
        self.as_mut().set_can_repair(snapshot.can_repair);
        self.as_mut().set_can_properties(snapshot.can_properties);
        self.as_mut()
            .set_can_export_anchors(snapshot.can_export_anchors);
        self.as_mut().set_autoplay(snapshot.autoplay);
        self.as_mut()
            .set_whole_line_selected(snapshot.whole_line_selected);
        self.as_mut()
            .set_can_play_selection(snapshot.can_play_selection);
        self.as_mut()
            .set_selection_start_ms(snapshot.selection_start_ms);
        self.as_mut()
            .set_selection_end_ms(snapshot.selection_end_ms);
        self.as_mut()
            .set_current_line_start_ms(snapshot.current_line_start_ms);
        self.as_mut()
            .set_current_line_end_ms(snapshot.current_line_end_ms);
        self.as_mut().follow_current_line(
            snapshot.is_loaded,
            snapshot.current_line_start_ms,
            snapshot.current_line_end_ms,
        );
        self.as_mut().sync_sheet_notes(snapshot.is_loaded);
        self.as_mut().sync_properties();
        // The scrollbar's full range: the last note end or phrase end beat.
        let end_beat = match self.controller.loaded() {
            Some(loaded) => song_end_beat(&loaded.document, &loaded.song),
            None => 0.0,
        };
        self.as_mut().set_song_end_beat(end_beat);
        let end_ms = self.controller.end_ms().unwrap_or(-1.0);
        self.as_mut().set_end_ms(end_ms);
        self.as_mut()
            .set_current_line_note_count(snapshot.current_line_note_count);
        self.as_mut()
            .set_current_line_rate(snapshot.current_line_rate);
        self.as_mut()
            .set_current_line_health(snapshot.current_line_health);
        self.as_mut()
            .set_current_line_health_reason(snapshot.current_line_health_reason);
        self.as_mut()
            .set_current_line_type(snapshot.current_line_type);
        self.as_mut().set_review_count(snapshot.review_count);
        self.as_mut()
            .set_current_line_review(snapshot.current_line_review);
        self.as_mut().set_review_message(snapshot.review_message);
        self.as_mut()
            .set_current_line_review_text(snapshot.current_line_review_text);
        self.as_mut().set_has_next_marked(snapshot.has_next_marked);
        self.as_mut()
            .set_has_previous_marked(snapshot.has_previous_marked);
        self.as_mut().set_pitch_forced(snapshot.pitch_forced);
        self.as_mut().set_recent_count(snapshot.recent_count);
    }

    /// sync_sheet_notes copies the lyric notes of the current line and its
    /// global neighbours (user decision 2026-11-13) and the current line's
    /// pitch range into the sheet properties, and the sung notes the
    /// detected pitch folds to into pitchNotes; without a song the lists are
    /// empty and the pitch range is -1.
    fn sync_sheet_notes(mut self: Pin<&mut Self>, loaded: bool) {
        let (data, folds) = match loaded {
            true => {
                let editor = self.rust().editor();
                let (lines, current_index) = all_lines(editor);
                match editor.loaded() {
                    Some(song) => (
                        line_notes(&song.document, &song.song, &lines, current_index),
                        fold_notes(&visible_notes(
                            &song.document,
                            &song.song,
                            &lines,
                            current_index,
                        )),
                    ),
                    None => (LineNotes::default(), Vec::new()),
                }
            }
            false => (LineNotes::default(), Vec::new()),
        };
        let mut starts = QVariantList::default();
        let mut texts = QVariantList::default();
        let mut currents = QVariantList::default();
        for note in &data.notes {
            starts.append(QVariant::from(&note.start_beat));
            texts.append(QVariant::from(&QString::from(note.text.as_str())));
            currents.append(QVariant::from(&note.current));
        }
        let (low, high) = data.pitch.unwrap_or((-1, -1));
        self.as_mut().set_sheet_note_starts(starts);
        self.as_mut().set_sheet_note_texts(texts);
        self.as_mut().set_sheet_note_currents(currents);
        self.as_mut().set_sheet_pitch_low(low);
        self.as_mut().set_sheet_pitch_high(high);
        self.as_mut().set_pitch_notes(fold_note_list(&folds));
    }

    /// sync_properties writes the Song properties page's view while the
    /// page is shown: the form, the checks with the line health of every
    /// line, and the "On save" facts.
    fn sync_properties(mut self: Pin<&mut Self>) {
        let json = match (self.properties_active, self.controller.loaded()) {
            (true, Some(loaded)) => {
                let marks = line_marks(
                    &loaded.document,
                    &loaded.song,
                    &health_config(&self.settings.health),
                    self.vocal_activity.as_ref(),
                    self.audio_end_ms,
                );
                properties_json(&properties_view(loaded, &marks))
            }
            _ => String::new(),
        };
        self.as_mut()
            .set_properties_json(QString::from(json.as_str()));
    }

    /// set_properties_active switches the Song properties view on or off
    /// and refreshes it.
    pub fn set_properties_active(mut self: Pin<&mut Self>, active: bool) {
        self.as_mut().rust_mut().get_mut().properties_active = active;
        self.as_mut().sync_properties();
    }

    /// finish_property_edit refreshes after a changed tag, does nothing
    /// for an unchanged one and reports a refusal through editRefused.
    fn finish_property_edit(
        mut self: Pin<&mut Self>,
        result: Result<bool, usdx_edit::EditError>,
    ) -> bool {
        match result {
            Ok(false) => true,
            Ok(true) => self.as_mut().finish_edit(Ok(())),
            Err(error) => self.as_mut().finish_edit(Err(error)),
        }
    }

    /// set_song_tag sets a form tag of the Song properties page.
    pub fn set_song_tag(mut self: Pin<&mut Self>, tag: QString, value: QString) -> bool {
        if !self.as_mut().edit_allowed() {
            return false;
        }
        let result = self
            .as_mut()
            .rust_mut()
            .controller
            .set_property(&tag.to_string(), &value.to_string());
        self.as_mut().finish_property_edit(result)
    }

    /// change_bpm sets #BPM with or without keeping the note times.
    pub fn change_bpm(mut self: Pin<&mut Self>, value: QString, keep_times: bool) -> bool {
        if !self.as_mut().edit_allowed() {
            return false;
        }
        let result = self
            .as_mut()
            .rust_mut()
            .controller
            .set_bpm_text(&value.to_string(), keep_times);
        self.as_mut().finish_property_edit(result)
    }

    /// set_gap_to_playhead sets #GAP to the playhead.
    pub fn set_gap_to_playhead(mut self: Pin<&mut Self>, ms: f64) -> bool {
        if !self.as_mut().edit_allowed() {
            return false;
        }
        let result = self.as_mut().rust_mut().controller.set_gap_to_ms(ms);
        self.as_mut().finish_property_edit(result)
    }

    /// upgrade_song applies the format upgrade.
    pub fn upgrade_song(mut self: Pin<&mut Self>) -> bool {
        if !self.as_mut().edit_allowed() {
            return false;
        }
        match self.as_mut().rust_mut().controller.upgrade_song() {
            Ok(changed) => changed && self.as_mut().finish_edit(Ok(())),
            Err(error) => self.as_mut().finish_edit(Err(error)),
        }
    }

    /// rebuild_recents_if_stale rebuilds the recent songs model when the
    /// list changed since the last rebuild.
    fn rebuild_recents_if_stale(mut self: Pin<&mut Self>) {
        if self.recents_stale
            && let Some(model) = unsafe { self.as_ref().recent_model().as_mut() }
        {
            let pinned = unsafe { Pin::new_unchecked(model) };
            pinned.rebuild();
            self.as_mut().rust_mut().recents_stale = false;
        }
    }

    /// route_save_transition maps a shell transition onto the TransitionKind
    /// return value; save failures land in the saveError banner property.
    fn route_save_transition(
        mut self: Pin<&mut Self>,
        transition: shell::Transition,
    ) -> TransitionKind {
        match transition {
            shell::Transition::Continue => TransitionKind::Continue,
            shell::Transition::AskSaveChanges => TransitionKind::AskSaveChanges,
            shell::Transition::AskChangedOnDisk => TransitionKind::AskChangedOnDisk,
            shell::Transition::Stop(Some(message)) => {
                self.as_mut().report_save_failure(QString::from(message));
                TransitionKind::Stop
            }
            shell::Transition::Stop(None) => TransitionKind::Stop,
        }
    }

    /// route_open_transition maps a shell transition onto the TransitionKind
    /// return value; open and reload failures reach the open error dialog
    /// through the errorOccurred signal.
    fn route_open_transition(
        mut self: Pin<&mut Self>,
        transition: shell::Transition,
    ) -> TransitionKind {
        match transition {
            shell::Transition::Continue => TransitionKind::Continue,
            shell::Transition::AskSaveChanges => TransitionKind::AskSaveChanges,
            shell::Transition::AskChangedOnDisk => TransitionKind::AskChangedOnDisk,
            shell::Transition::Stop(Some(message)) => {
                self.as_mut().fail(&QString::from(message));
                TransitionKind::Stop
            }
            shell::Transition::Stop(None) => TransitionKind::Stop,
        }
    }

    /// report_save_failure shows a failed save through the banner property
    /// and the status text; the error dialog stays for open failures.
    fn report_save_failure(mut self: Pin<&mut Self>, message: QString) {
        self.as_mut().set_save_error(message.clone());
        self.as_mut().set_status_text(message.clone());
    }

    /// fail reports a failed operation through the status text and the
    /// error signal.
    fn fail(mut self: Pin<&mut Self>, message: &QString) {
        self.as_mut().set_status_text(message.clone());
        self.as_mut().error_occurred(message.clone());
    }
}

/// The Q_PROPERTY values of one controller state.
#[derive(Default)]
struct Snapshot {
    file_path: QString,
    title: QString,
    artist: QString,
    bpm: f64,
    gap_ms: f64,
    format_version: QString,
    dirty: bool,
    read_only: bool,
    can_undo: bool,
    can_redo: bool,
    undo_text: QString,
    redo_text: QString,
    line_count: i32,
    current_line: i32,
    current_voice: i32,
    voice_count: i32,
    window_title: QString,
    is_loaded: bool,
    unsaved_steps: i32,
    audio_present: bool,
    audio_file_name: QString,
    has_vocals: bool,
    has_instrumental: bool,
    can_save: bool,
    can_save_as: bool,
    can_play: bool,
    can_play_line: bool,
    can_loop: bool,
    can_track: bool,
    can_speed: bool,
    can_repair: bool,
    can_properties: bool,
    can_export_anchors: bool,
    autoplay: bool,
    whole_line_selected: bool,
    can_play_selection: bool,
    selection_start_ms: f64,
    selection_end_ms: f64,
    current_line_start_ms: f64,
    current_line_end_ms: f64,
    current_line_note_count: i32,
    current_line_rate: f64,
    current_line_health: i32,
    current_line_health_reason: QString,
    current_line_type: QString,
    review_count: i32,
    current_line_review: i32,
    review_message: QString,
    current_line_review_text: QString,
    has_next_marked: bool,
    has_previous_marked: bool,
    pitch_forced: bool,
    recent_count: i32,
}

/// build_snapshot reads every Q_PROPERTY value from the controller, the save
/// service and the settings.
fn build_snapshot(
    controller: &EditorController,
    settings: &Settings,
    activity: Option<&usdx_audio::Activity>,
    audio_end_ms: Option<f64>,
) -> Snapshot {
    let enablement = shell::enablement(controller);
    let audio = shell::audio_state(controller);
    let (audio_present, audio_file_name) = match &audio {
        Some(shell::AudioState::Present) => (true, QString::default()),
        Some(shell::AudioState::Missing(name)) => (false, QString::from(name.clone())),
        _ => (false, QString::default()),
    };
    let mut snapshot = Snapshot {
        window_title: QString::from(shell::window_title(controller)),
        is_loaded: controller.is_loaded(),
        unsaved_steps: controller
            .loaded()
            .map(|loaded| loaded.history.unsaved_steps() as i32)
            .unwrap_or(0),
        audio_present,
        audio_file_name,
        has_vocals: shell::has_track(controller, shell::TrackKind::Vocals),
        has_instrumental: shell::has_track(controller, shell::TrackKind::Instrumental),
        can_save: enablement.save,
        can_save_as: enablement.save_as,
        can_play: enablement.play,
        can_play_line: enablement.play_line,
        can_loop: enablement.loop_playback,
        can_track: enablement.track,
        can_speed: enablement.speed,
        can_repair: enablement.repair,
        can_properties: enablement.properties,
        can_export_anchors: enablement.export_anchors,
        recent_count: settings.recent_files.len() as i32,
        ..Snapshot::default()
    };
    let Some(loaded) = controller.loaded() else {
        return snapshot;
    };
    snapshot.autoplay = controller.autoplay();
    snapshot.whole_line_selected = controller.whole_line_selected();
    if let Some((start, end)) = controller.selection_span_ms() {
        snapshot.can_play_selection = true;
        snapshot.selection_start_ms = start;
        snapshot.selection_end_ms = end;
    }
    let headers = Headers::from_document(&loaded.document);
    let history = &loaded.history;
    snapshot.file_path = QString::from(loaded.path.to_string_lossy().into_owned());
    snapshot.title = QString::from(headers.get("TITLE").unwrap_or_default());
    snapshot.artist = QString::from(headers.get("ARTIST").unwrap_or_default());
    snapshot.bpm = loaded.song.timing.map(|timing| timing.bpm).unwrap_or(0.0);
    snapshot.gap_ms = loaded
        .song
        .timing
        .map(|timing| timing.gap_ms)
        .unwrap_or(0.0);
    snapshot.format_version = QString::from(version_text(&loaded.song.version));
    snapshot.dirty = history.is_dirty();
    snapshot.read_only = loaded.read_only;
    snapshot.can_undo = enablement.undo;
    snapshot.can_redo = enablement.redo;
    snapshot.undo_text = QString::from(history.undo_label().unwrap_or_default());
    snapshot.redo_text = QString::from(history.redo_label().unwrap_or_default());
    snapshot.line_count = controller.line_count() as i32;
    snapshot.current_line = controller.current_line() as i32;
    snapshot.current_voice = controller
        .current_voice_index()
        .map(|index| index as i32)
        .unwrap_or(-1);
    snapshot.voice_count = controller.voice_count() as i32;
    if let Some(current) = line_rows(controller, settings, activity, audio_end_ms)
        .into_iter()
        .find(|row| row.is_current)
    {
        let duration_s = (current.end_ms - current.start_ms) / 1000.0;
        snapshot.current_line_start_ms = current.start_ms;
        snapshot.current_line_end_ms = current.end_ms;
        snapshot.current_line_note_count = current.note_count;
        snapshot.current_line_rate = if duration_s > 0.0 {
            current.note_count as f64 / duration_s
        } else {
            0.0
        };
        snapshot.current_line_health = current.health;
        snapshot.current_line_health_reason = current.health_reason;
        snapshot.current_line_type = current.type_summary;
        snapshot.current_line_review = current.review;
        if current.review > 0 {
            snapshot.current_line_review_text = QString::from(review_pill(current.review as usize));
        }
    }
    let review_count = controller.review_count();
    snapshot.review_count = review_count as i32;
    if review_count > 0 {
        snapshot.review_message = QString::from(review_message(review_count));
    }
    snapshot.has_next_marked = controller.has_next_marked();
    snapshot.has_previous_marked = controller.has_previous_marked();
    snapshot.pitch_forced = controller.pitch_forced();
    snapshot
}

/// line_rows builds the lines pane rows of the loaded song.
fn line_rows(
    controller: &EditorController,
    settings: &Settings,
    activity: Option<&usdx_audio::Activity>,
    audio_end_ms: Option<f64>,
) -> Vec<LineRow> {
    let Some(loaded) = controller.loaded() else {
        return Vec::new();
    };
    // The health of every line (task P7-09), in the same global order.
    let marks = line_marks(
        &loaded.document,
        &loaded.song,
        &health_config(&settings.health),
        activity,
        audio_end_ms,
    );
    let doc = &loaded.document;
    let song = &loaded.song;
    let timing = song.timing;
    let to_ms = |beat: f64| timing.map(|value| value.beat_to_ms(beat)).unwrap_or(beat);
    let current = controller.current_line();
    let mut rows = Vec::new();
    let mut global = 0usize;
    for voice in &song.voices {
        for line in &voice.lines {
            let first = line.notes.first().and_then(|id| song.note(doc, *id));
            let last_end = line
                .notes
                .iter()
                .rev()
                .find_map(|id| song.note(doc, *id))
                .map(|note| note.start + note.length as f64);
            let end_beat = line.end.and_then(|id| song.phrase_end_beat(doc, id));
            let start_ms = first.map(|note| to_ms(note.start)).unwrap_or(0.0);
            let end_ms = end_beat.or(last_end).map(to_ms).unwrap_or(start_ms);
            let kinds: Vec<NoteType> = line
                .notes
                .iter()
                .filter_map(|id| song.note(doc, *id).map(|note| note.kind.clone()))
                .collect();
            let type_summary = match kinds.first() {
                None => ":",
                Some(first) if kinds.iter().all(|kind| kind == first) => type_char(first),
                Some(_) => "mixed",
            };
            let text = line.text(doc);
            rows.push(LineRow {
                line_number: global as i32 + 1,
                start_ms,
                end_ms,
                text: QString::from(text.clone()),
                search_key: text.to_lowercase(),
                type_summary: QString::from(type_summary),
                note_count: line.notes.len() as i32,
                health: marks.get(global).map_or(0, |mark| mark.health),
                health_reason: marks
                    .get(global)
                    .map(|mark| QString::from(mark.reason.as_str()))
                    .unwrap_or_default(),
                anchor: QString::default(),
                is_current: global == current,
                review: loaded.marks.count_in(line) as i32,
            });
            global += 1;
        }
    }
    rows
}

/// recent_rows builds the recent songs rows from the settings (UI_SPEC 4.1).
fn recent_rows(settings: &Settings) -> Vec<RecentRow> {
    settings
        .recent_files
        .iter()
        .map(|recent| RecentRow {
            title: QString::from(shell::recent_title(&recent.path)),
            path_url: QString::from(
                QUrl::from_local_file(&QString::from(recent.path.to_string_lossy().into_owned()))
                    .to_string(),
            ),
            display_path: QString::from(display_path(&recent.path)),
            exists: recent.path.exists(),
            opened_text: usdx_relative_date_text(recent.opened as i64),
        })
        .collect()
}

/// display_path renders a path with `~` for the home folder (UI_SPEC 4.1).
fn display_path(path: &Path) -> String {
    if let Some(home) = dirs::home_dir()
        && let Ok(rest) = path.strip_prefix(&home)
    {
        return format!("~{}", rest.display());
    }
    path.to_string_lossy().into_owned()
}

/// load_settings reads the settings file and prunes missing recent songs at
/// startup (UI_SPEC 4.1), writing back when the prune changed the list.
fn load_settings() -> Settings {
    let Some(path) = settings_path() else {
        return Settings::default();
    };
    let mut settings = Settings::load(&path);
    if settings.drop_missing_recent_files()
        && let Err(error) = settings.save(&path)
    {
        log::warn!(
            "The settings could not be written to {}: {error}",
            path.display()
        );
    }
    settings
}

/// apply_settings_to_controller hands the controller the settings it
/// follows: the remembered autoplay (without playing at once) and the line
/// padding of the autoplay range.
fn apply_settings_to_controller(controller: &mut EditorController, settings: &Settings) {
    controller.restore_autoplay(settings.autoplay);
    controller.set_play_padding_ms(settings.line_padding_s * 1000.0);
}

/// setting_values_variant renders the Settings page's values as a hash
/// from key to value for QML.
fn setting_values_variant(settings: &Settings) -> QVariant {
    let mut hash = QHash::<QHashPair_QString_QVariant>::default();
    for (key, value) in settings.values() {
        let value = match value {
            SettingValue::Number(number) => QVariant::from(&number),
            SettingValue::Flag(on) => QVariant::from(&on),
            SettingValue::Text(text) => QVariant::from(&QString::from(text.as_str())),
        };
        hash.insert(QString::from(key), value);
    }
    QVariant::from(&hash)
}

/// setting_value_of reads a QML value as a Settings page value by its
/// stored type: a bool is a flag, a string a choice, a number a number.
fn setting_value_of(value: &QVariant) -> Option<SettingValue> {
    use cxx_qt_lib::QMetaTypeType;
    match value.type_id() {
        QMetaTypeType::Bool => value.value::<bool>().map(SettingValue::Flag),
        QMetaTypeType::QString => value
            .value::<QString>()
            .map(|text| SettingValue::Text(text.to_string())),
        QMetaTypeType::Int
        | QMetaTypeType::UInt
        | QMetaTypeType::LongLong
        | QMetaTypeType::ULongLong
        | QMetaTypeType::Float
        | QMetaTypeType::Double => value.value::<f64>().map(SettingValue::Number),
        _ => None,
    }
}

/// cached_vocal_activity reads the vocal activity of the song's #VOCALS
/// track from the analysis cache (the sheet's analysis writes it with 10 ms
/// buckets) at the settings' margin above the noise floor; none without the
/// track or before the analysis ran.
fn cached_vocal_activity(
    controller: &EditorController,
    settings: &Settings,
) -> Option<usdx_audio::Activity> {
    let path = shell::track_path(controller, shell::TrackKind::Vocals)?;
    usdx_audio::cache::cached_activity(&path, 10.0, settings.analysis.activity_floor_db as f32)
}

/// probed_audio_end reads the length of the song's main audio (#AUDIO,
/// else #MP3) without playing it; None without the file or a readable
/// length.
fn probed_audio_end(controller: &EditorController) -> Option<f64> {
    let path = shell::track_path(controller, shell::TrackKind::Mix)?;
    match usdx_audio::duration_ms(&path) {
        Ok(ms) => Some(ms),
        Err(error) => {
            log::warn!("The length of {} is unknown: {error}", path.display());
            None
        }
    }
}

/// persist_settings writes the settings file; a failure is logged, the
/// session continues with the in-memory values.
fn persist_settings(settings: &Settings) {
    if let Some(path) = settings_path()
        && let Err(error) = settings.save(&path)
    {
        log::warn!(
            "The settings could not be written to {}: {error}",
            path.display()
        );
    }
}

/// version_text renders the format version for the UI; the unversioned
/// format shows as empty.
fn version_text(version: &Version) -> String {
    match version {
        Version::Unversioned => String::new(),
        Version::V(major, minor, patch) => format!("{major}.{minor}.{patch}"),
        Version::Invalid(value) => value.clone(),
    }
}

/// qurl_to_path converts a file url to a path; other urls keep their text
/// form so that plain paths round-trip.
/// row_id_of converts a QML row id into a RowId; negative ids are unknown.
fn row_id_of(id: i64) -> Option<RowId> {
    u32::try_from(id).ok().map(RowId)
}

pub(crate) fn qurl_to_path(url: &QUrl) -> PathBuf {
    let text = match url.to_local_file() {
        Some(local) => String::from(&local),
        None => url.to_string(),
    };
    PathBuf::from(text)
}
