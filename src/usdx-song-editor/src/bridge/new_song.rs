//! About me: the NewSong bridge, the QObject behind NewSongPage.qml (plan
//! section 8.9, UI_SPEC 4.13, task P10-06). It holds the plain-Rust
//! NewSongPage (the draft and the page state around it) and converts its
//! answers for QML; the logic lives in controller/new_song_page.rs and
//! controller/new_song_view.rs. Media changes start the audio probe and the
//! pitch detection (the R-13 detection with its cache) on worker threads
//! (`impl Threading`); a new pitch source cancels the running detection.
//! After every change the `revision` property moves (it stays 0 or above),
//! so the page's bindings that call the invokables read the new state; they
//! test `revision >= 0` in their condition, which keeps the dependency where
//! the QML compiler would drop a value that is read and not used.
//! `highlightSplits` attaches the C++ highlighter (cpp/highlighter.cpp) that
//! draws the lyrics' "|". Media rows and info fields are numbered as
//! `MediaKind::ALL` and `FIELDS`, steps as `Step::ALL`.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("cxx-qt-lib/qurl.h");
        type QUrl = cxx_qt_lib::QUrl;

        include!("cxx-qt-lib/qcolor.h");
        type QColor = cxx_qt_lib::QColor;
    }

    unsafe extern "C++" {
        include!(<QtQuick/QQuickTextDocument>);
        /// The text document of a QML text field.
        type QQuickTextDocument;

        include!("highlighter.h");
        /// Attach the split highlighter (cpp/highlighter.cpp).
        ///
        /// # Safety
        ///
        /// `document` is null or points to a live QQuickTextDocument.
        #[allow(clippy::missing_safety_doc)]
        unsafe fn usdx_attach_split_highlighter(document: *mut QQuickTextDocument, color: &QColor);
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        // Moves after every change; the page's bindings depend on it.
        #[qproperty(i32, revision)]
        // The step shown, from 0.
        #[qproperty(i32, step)]
        #[qproperty(QString, lyrics)]
        #[qproperty(QString, job_line, cxx_name = "jobLine")]
        #[qproperty(bool, has_input, cxx_name = "hasInput")]
        #[qproperty(i32, tap_count, cxx_name = "tapCount")]
        // The names of the languages with hyphenation rules, as JSON.
        #[qproperty(QString, languages_json, cxx_name = "languagesJson")]
        type NewSong = super::NewSongRust;

        /// Start a new draft; the running jobs become stale.
        #[qinvokable]
        fn reset(self: Pin<&mut NewSong>);

        /// Set a media row (0 song audio .. 5 video) to a file.
        #[qinvokable]
        #[cxx_name = "setMedia"]
        fn set_media(self: Pin<&mut NewSong>, kind: i32, url: &QUrl);

        /// Clear an optional media row.
        #[qinvokable]
        #[cxx_name = "clearMedia"]
        fn clear_media(self: Pin<&mut NewSong>, kind: i32);

        /// The row a dropped file fills, -1 when none.
        #[qinvokable]
        #[cxx_name = "dropTarget"]
        fn drop_target(self: &NewSong, url: &QUrl) -> i32;

        /// Whether a file fits the audio rows.
        #[qinvokable]
        #[cxx_name = "isAudioFile"]
        fn is_audio_file(self: &NewSong, url: &QUrl) -> bool;

        /// A row's path with `~`, empty when unset.
        #[qinvokable]
        #[cxx_name = "mediaText"]
        fn media_text(self: &NewSong, kind: i32) -> QString;

        /// The probe line under an audio row.
        #[qinvokable]
        #[cxx_name = "mediaLine"]
        fn media_line(self: &NewSong, kind: i32) -> QString;

        /// Whether a row's file cannot be played.
        #[qinvokable]
        #[cxx_name = "mediaFailed"]
        fn media_failed(self: &NewSong, kind: i32) -> bool;

        /// Store a typed song information field (0 artist .. 5 creator).
        #[qinvokable]
        #[cxx_name = "setField"]
        fn set_field(self: Pin<&mut NewSong>, field: i32, value: &QString);

        /// Read a song information field.
        #[qinvokable]
        fn field(self: &NewSong, field: i32) -> QString;

        /// Set the songs folder.
        #[qinvokable]
        #[cxx_name = "setSongsFolder"]
        fn set_songs_folder(self: Pin<&mut NewSong>, url: &QUrl);

        /// The songs folder with `~`, empty when unset.
        #[qinvokable]
        #[cxx_name = "songsFolderText"]
        fn songs_folder_text(self: &NewSong) -> QString;

        /// The folder preview as JSON.
        #[qinvokable]
        #[cxx_name = "planJson"]
        fn plan_json(self: &NewSong) -> QString;

        /// Take the text field's text; returns the text it shows (arriving
        /// text split with the rules).
        #[qinvokable]
        #[cxx_name = "editLyrics"]
        fn edit_lyrics(self: Pin<&mut NewSong>, text: &QString) -> QString;

        /// Whether Split again replaces splits and asks first.
        #[qinvokable]
        #[cxx_name = "needsSplitConfirmation"]
        fn needs_split_confirmation(self: &NewSong) -> bool;

        /// Split the whole text anew; returns the text.
        #[qinvokable]
        #[cxx_name = "splitAgain"]
        fn split_again(self: Pin<&mut NewSong>) -> QString;

        /// Replace the text with a text file; false when it cannot be read.
        #[qinvokable]
        #[cxx_name = "loadLyrics"]
        fn load_lyrics(self: Pin<&mut NewSong>, url: &QUrl) -> bool;

        /// The lyrics preview as JSON; `cursor` is the text cursor's
        /// character position.
        #[qinvokable]
        #[cxx_name = "previewJson"]
        fn preview_json(self: &NewSong, cursor: i32) -> QString;

        /// The sung line (from 0) under the text cursor, -1 on an empty line.
        #[qinvokable]
        #[cxx_name = "cursorLine"]
        fn cursor_line(self: &NewSong, cursor: i32) -> i32;

        /// The preview's section label.
        #[qinvokable]
        #[cxx_name = "countsLabel"]
        fn counts_label(self: &NewSong) -> QString;

        /// The notice of the last edit's dropped taps, empty without one.
        #[qinvokable]
        #[cxx_name = "droppedText"]
        fn dropped_text(self: &NewSong) -> QString;

        /// The warning about the first line above `limit` syllables.
        #[qinvokable]
        #[cxx_name = "longLineText"]
        fn long_line_text(self: &NewSong, limit: i32) -> QString;

        /// The Rules combo's index into the languages, -1 for None.
        #[qinvokable]
        #[cxx_name = "rulesIndex"]
        fn rules_index(self: &NewSong) -> i32;

        /// The user's pick of the Rules combo, -1 for None.
        #[qinvokable]
        #[cxx_name = "setRulesIndex"]
        fn set_rules_index(self: Pin<&mut NewSong>, index: i32);

        /// Whether a step (0..5) has everything it needs.
        #[qinvokable]
        fn complete(self: &NewSong, step: i32) -> bool;

        /// How the step bar draws a step: 0 done, 1 current, 2 later.
        #[qinvokable]
        #[cxx_name = "stepMark"]
        fn step_mark(self: &NewSong, step: i32) -> i32;

        /// Open a step whose steps before are complete.
        #[qinvokable]
        #[cxx_name = "goTo"]
        fn go_to(self: Pin<&mut NewSong>, step: i32) -> bool;

        /// Open the next step when the current one is complete.
        #[qinvokable]
        #[cxx_name = "goNext"]
        fn go_next(self: Pin<&mut NewSong>) -> bool;

        /// Open the step before.
        #[qinvokable]
        #[cxx_name = "goBack"]
        fn go_back(self: Pin<&mut NewSong>) -> bool;

        /// The text of the Discard the new song? dialog.
        #[qinvokable]
        #[cxx_name = "discardText"]
        fn discard_text(self: &NewSong) -> QString;

        /// The text of the Use another song audio? dialog.
        #[qinvokable]
        #[cxx_name = "audioSwapText"]
        fn audio_swap_text(self: &NewSong) -> QString;

        /// Record a tap for the next syllable (audio milliseconds).
        #[qinvokable]
        #[cxx_name = "pushTap"]
        fn push_tap(self: Pin<&mut NewSong>, down_ms: f64, up_ms: f64) -> bool;

        /// Pin the job line at a running fraction; the screenshot harness
        /// uses it for the demo states.
        #[qinvokable]
        #[cxx_name = "holdPitch"]
        fn hold_pitch(self: Pin<&mut NewSong>, fraction: f64);

        /// Draw the "|" of a text field's document bold in `color`.
        #[qinvokable]
        #[cxx_name = "highlightSplits"]
        unsafe fn highlight_splits(
            self: &NewSong,
            document: *mut QQuickTextDocument,
            color: &QColor,
        );
    }

    impl cxx_qt::Threading for NewSong {}
}

use core::pin::Pin;
use std::cell::Cell;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QString, QUrl};
use usdx_audio::pitch::analyze_pitch;
use usdx_audio::probe::probe;
use usdx_edit::syllabify::languages;

use crate::bridge::song_document::qurl_to_path;
use crate::controller::new_song::{MediaKind, Step};
use crate::controller::new_song_page::{
    InfoField, MediaChange, NewSongPage, PitchRequest, StepMark,
};
use crate::controller::new_song_view::{
    audio_swap_text, discard_text, drop_target, is_audio_file, line_at_cursor, long_line_text,
};

/// The song information fields in their QML order.
pub const FIELDS: [InfoField; 6] = [
    InfoField::Artist,
    InfoField::Title,
    InfoField::Language,
    InfoField::Year,
    InfoField::Genre,
    InfoField::Creator,
];

/// The Rust side of the NewSong: the property storage, the page state and
/// the cancel flag of the running pitch detection.
pub struct NewSongRust {
    revision: i32,
    step: i32,
    lyrics: QString,
    job_line: QString,
    has_input: bool,
    tap_count: i32,
    languages_json: QString,
    page: NewSongPage,
    pitch_cancel: Option<Arc<AtomicBool>>,
}

impl Default for NewSongRust {
    fn default() -> Self {
        let page = NewSongPage::new(dirs::home_dir());
        NewSongRust {
            revision: 0,
            step: 0,
            lyrics: QString::default(),
            job_line: QString::default(),
            has_input: false,
            tap_count: 0,
            languages_json: QString::from(page.languages_json().as_str()),
            page,
            pitch_cancel: None,
        }
    }
}

impl Drop for NewSongRust {
    /// A destroyed page stops its detection; the result has nowhere to go.
    fn drop(&mut self) {
        if let Some(cancel) = &self.pitch_cancel {
            cancel.store(true, Ordering::Relaxed);
        }
    }
}

/// media_kind maps a row number to its kind.
fn media_kind(kind: i32) -> Option<MediaKind> {
    usize::try_from(kind)
        .ok()
        .and_then(|index| MediaKind::ALL.get(index).copied())
}

/// step_of maps a step number to its step.
fn step_of(step: i32) -> Option<Step> {
    usize::try_from(step)
        .ok()
        .and_then(|index| Step::ALL.get(index).copied())
}

impl qobject::NewSong {
    pub fn reset(mut self: Pin<&mut Self>) {
        self.as_mut().cancel_pitch();
        self.as_mut().rust_mut().page.reset();
        self.as_mut().set_lyrics(QString::default());
        self.as_mut().publish();
    }

    pub fn set_media(mut self: Pin<&mut Self>, kind: i32, url: &QUrl) {
        let Some(kind) = media_kind(kind) else {
            return;
        };
        let path = qurl_to_path(url);
        let change = self.as_mut().rust_mut().page.set_media(kind, Some(path));
        self.as_mut().start(kind, change);
    }

    pub fn clear_media(mut self: Pin<&mut Self>, kind: i32) {
        let Some(kind) = media_kind(kind) else {
            return;
        };
        let change = self.as_mut().rust_mut().page.set_media(kind, None);
        self.as_mut().start(kind, change);
    }

    pub fn drop_target(&self, url: &QUrl) -> i32 {
        drop_target(self.rust().page.draft(), &qurl_to_path(url))
            .and_then(|kind| MediaKind::ALL.iter().position(|item| *item == kind))
            .map_or(-1, |index| index as i32)
    }

    pub fn is_audio_file(&self, url: &QUrl) -> bool {
        is_audio_file(&qurl_to_path(url))
    }

    pub fn media_text(&self, kind: i32) -> QString {
        media_kind(kind).map_or_else(QString::default, |kind| {
            QString::from(self.rust().page.media_text(kind).as_str())
        })
    }

    pub fn media_line(&self, kind: i32) -> QString {
        media_kind(kind).map_or_else(QString::default, |kind| {
            QString::from(self.rust().page.media_line(kind).as_str())
        })
    }

    pub fn media_failed(&self, kind: i32) -> bool {
        media_kind(kind).is_some_and(|kind| self.rust().page.media_failed(kind))
    }

    pub fn set_field(mut self: Pin<&mut Self>, field: i32, value: &QString) {
        let Some(field) = usize::try_from(field).ok().and_then(|i| FIELDS.get(i)) else {
            return;
        };
        let value = String::from(value);
        self.as_mut().rust_mut().page.set_field(*field, &value);
        self.as_mut().publish();
    }

    pub fn field(&self, field: i32) -> QString {
        usize::try_from(field)
            .ok()
            .and_then(|i| FIELDS.get(i))
            .map_or_else(QString::default, |field| {
                QString::from(self.rust().page.field(*field))
            })
    }

    pub fn set_songs_folder(mut self: Pin<&mut Self>, url: &QUrl) {
        let path = qurl_to_path(url);
        let folder = (!path.as_os_str().is_empty()).then_some(path);
        self.as_mut().rust_mut().page.set_songs_folder(folder);
        self.as_mut().publish();
    }

    pub fn songs_folder_text(&self) -> QString {
        let page = &self.rust().page;
        let text = page
            .draft()
            .songs_folder
            .as_deref()
            .map(|folder| crate::controller::new_song_view::display_path(folder, page.home()))
            .unwrap_or_default();
        QString::from(text.as_str())
    }

    pub fn plan_json(&self) -> QString {
        QString::from(self.rust().page.plan_json().as_str())
    }

    pub fn edit_lyrics(mut self: Pin<&mut Self>, text: &QString) -> QString {
        let text = self
            .as_mut()
            .rust_mut()
            .page
            .edit_lyrics(&String::from(text));
        let text = QString::from(text.as_str());
        self.as_mut().set_lyrics(text.clone());
        self.as_mut().publish();
        text
    }

    pub fn needs_split_confirmation(&self) -> bool {
        self.rust().page.needs_split_confirmation()
    }

    pub fn split_again(mut self: Pin<&mut Self>) -> QString {
        let text = QString::from(self.as_mut().rust_mut().page.split_again().as_str());
        self.as_mut().set_lyrics(text.clone());
        self.as_mut().publish();
        text
    }

    pub fn load_lyrics(mut self: Pin<&mut Self>, url: &QUrl) -> bool {
        let path = qurl_to_path(url);
        match self.as_mut().rust_mut().page.load_lyrics(&path) {
            Ok(text) => {
                self.as_mut().set_lyrics(QString::from(text.as_str()));
                self.as_mut().publish();
                true
            }
            Err(error) => {
                log::warn!("The lyrics file {} was not read: {error}", path.display());
                false
            }
        }
    }

    pub fn preview_json(&self, cursor: i32) -> QString {
        let line = self.cursor_line(cursor);
        let line = usize::try_from(line).ok();
        QString::from(self.rust().page.preview_json(line).as_str())
    }

    pub fn cursor_line(&self, cursor: i32) -> i32 {
        let cursor = usize::try_from(cursor).unwrap_or(0);
        line_at_cursor(self.rust().page.draft().lyrics(), cursor).map_or(-1, |line| line as i32)
    }

    pub fn counts_label(&self) -> QString {
        QString::from(self.rust().page.counts_label().as_str())
    }

    pub fn dropped_text(&self) -> QString {
        QString::from(self.rust().page.dropped_text().unwrap_or_default().as_str())
    }

    pub fn long_line_text(&self, limit: i32) -> QString {
        let limit = usize::try_from(limit).unwrap_or(12);
        QString::from(
            long_line_text(self.rust().page.draft(), limit)
                .unwrap_or_default()
                .as_str(),
        )
    }

    pub fn rules_index(&self) -> i32 {
        let rules = self.rust().page.rules();
        languages()
            .iter()
            .position(|language| Some(language.lang) == rules)
            .map_or(-1, |index| index as i32)
    }

    pub fn set_rules_index(mut self: Pin<&mut Self>, index: i32) {
        let rules = usize::try_from(index)
            .ok()
            .and_then(|index| languages().get(index))
            .map(|language| language.lang);
        self.as_mut().rust_mut().page.set_rules(rules);
        self.as_mut().publish();
    }

    pub fn complete(&self, step: i32) -> bool {
        step_of(step).is_some_and(|step| self.rust().page.draft().complete(step))
    }

    pub fn step_mark(&self, step: i32) -> i32 {
        let Some(index) = usize::try_from(step).ok().filter(|index| *index < 6) else {
            return 2;
        };
        match self.rust().page.step_marks()[index] {
            StepMark::Done => 0,
            StepMark::Current => 1,
            StepMark::Later => 2,
        }
    }

    pub fn go_to(mut self: Pin<&mut Self>, step: i32) -> bool {
        let Some(step) = step_of(step) else {
            return false;
        };
        let moved = self.as_mut().rust_mut().page.go_to(step);
        self.as_mut().publish();
        moved
    }

    pub fn go_next(mut self: Pin<&mut Self>) -> bool {
        let moved = self.as_mut().rust_mut().page.go_next();
        self.as_mut().publish();
        moved
    }

    pub fn go_back(mut self: Pin<&mut Self>) -> bool {
        let moved = self.as_mut().rust_mut().page.go_back();
        self.as_mut().publish();
        moved
    }

    pub fn discard_text(&self) -> QString {
        QString::from(discard_text(self.rust().page.draft()).as_str())
    }

    pub fn audio_swap_text(&self) -> QString {
        QString::from(audio_swap_text(self.rust().page.draft().taps().len()).as_str())
    }

    pub fn push_tap(mut self: Pin<&mut Self>, down_ms: f64, up_ms: f64) -> bool {
        let pushed = self
            .as_mut()
            .rust_mut()
            .page
            .push_tap(usdx_edit::new_song::DraftTap { down_ms, up_ms });
        self.as_mut().publish();
        pushed
    }

    pub fn hold_pitch(mut self: Pin<&mut Self>, fraction: f64) {
        self.as_mut().cancel_pitch();
        self.as_mut().rust_mut().page.hold_pitch(fraction);
        self.as_mut().publish();
    }

    /// highlight_splits attaches the C++ split highlighter.
    ///
    /// # Safety
    /// `document` is the live text document QML passes, or null.
    pub unsafe fn highlight_splits(
        &self,
        document: *mut qobject::QQuickTextDocument,
        color: &cxx_qt_lib::QColor,
    ) {
        // SAFETY: QML passes its text field's own document (or null), which
        // outlives this call; the highlighter checks for null.
        unsafe { qobject::usdx_attach_split_highlighter(document, color) };
    }

    /// start runs what a media change asks for and publishes.
    fn start(mut self: Pin<&mut Self>, kind: MediaKind, change: MediaChange) {
        if let Some(path) = change.probe {
            self.as_mut().start_probe(kind, path);
        }
        if let Some(request) = change.pitch {
            self.as_mut().start_pitch(request);
        } else if self.rust().page.draft().pitch_source().is_none() {
            self.as_mut().cancel_pitch();
        }
        self.as_mut().publish();
    }

    /// start_probe probes an audio file on a worker thread.
    fn start_probe(self: Pin<&mut Self>, kind: MediaKind, path: PathBuf) {
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            let result = probe(&path).map_err(|error| error.to_string());
            let _ = thread.queue(move |item| item.probe_finished(kind, path, result));
        });
    }

    fn probe_finished(
        mut self: Pin<&mut Self>,
        kind: MediaKind,
        path: PathBuf,
        result: Result<usdx_audio::probe::AudioProbe, String>,
    ) {
        self.as_mut()
            .rust_mut()
            .page
            .probe_finished(kind, &path, result);
        self.as_mut().publish();
    }

    /// cancel_pitch raises the running detection's cancel flag.
    fn cancel_pitch(mut self: Pin<&mut Self>) {
        if let Some(cancel) = self.as_mut().rust_mut().pitch_cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
    }

    /// start_pitch cancels the running detection and starts the new one;
    /// progress (in whole percent steps) and the result come back through
    /// the queue.
    fn start_pitch(mut self: Pin<&mut Self>, request: PitchRequest) {
        self.as_mut().cancel_pitch();
        let cancel = Arc::new(AtomicBool::new(false));
        self.as_mut().rust_mut().pitch_cancel = Some(Arc::clone(&cancel));
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            let id = request.id;
            let last_percent = Cell::new(-1);
            let progress_thread = thread.clone();
            let report = |fraction: f32| {
                let percent = (fraction * 100.0) as i32;
                if percent != last_percent.get() {
                    last_percent.set(percent);
                    let _ = progress_thread.queue(move |item| {
                        item.pitch_progress(id, f64::from(fraction));
                    });
                }
            };
            let result =
                analyze_pitch(&request.path, &cancel, &report).map_err(|error| error.to_string());
            let _ = thread.queue(move |item| item.pitch_finished(id, result));
        });
    }

    fn pitch_progress(mut self: Pin<&mut Self>, id: u64, fraction: f64) {
        self.as_mut().rust_mut().page.pitch_progress(id, fraction);
        self.as_mut().publish();
    }

    fn pitch_finished(
        mut self: Pin<&mut Self>,
        id: u64,
        result: Result<usdx_audio::Pitch, String>,
    ) {
        self.as_mut().rust_mut().page.pitch_finished(id, result);
        self.as_mut().publish();
    }

    /// publish mirrors the page state into the properties and moves the
    /// revision, from i32::MAX back to 0.
    fn publish(mut self: Pin<&mut Self>) {
        let page = &self.rust().page;
        let step = page.step().index() as i32;
        let job_line = QString::from(page.job_line().as_str());
        let has_input = page.draft().has_input();
        let tap_count = page.draft().taps().len() as i32;
        let revision = self.rust().revision.checked_add(1).unwrap_or(0);
        self.as_mut().set_step(step);
        self.as_mut().set_job_line(job_line);
        self.as_mut().set_has_input(has_input);
        self.as_mut().set_tap_count(tap_count);
        self.as_mut().set_revision(revision);
    }
}
