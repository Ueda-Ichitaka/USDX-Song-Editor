//! About me: the PitchOverlay bridge, the painted Qt Quick item of the
//! detected pitch over the notes (round R-13). It sits above the note
//! delegates and takes no mouse input, so the notes under the line stay
//! editable. When the waveform lane's track or the toolbar switch changes,
//! it runs the usdx-audio pitch detection on a worker thread (`impl
//! Threading`, cancelled when no longer wanted) and reports whether it is
//! detecting and how far, for the "Detecting the pitch… N %" badge. paint
//! draws the curve controller::pitch_overlay builds for the view: 2 px,
//! round caps, faded by the voiced probability, folded to the notes. The
//! notes arrive from SongDocument as a flat list of start beat, end beat
//! and MIDI pitch per note, which QML passes on as it is.

use cxx_qt_lib::{QList, QVariant};

use crate::controller::pitch_overlay::FoldNote;

/// fold_note_list flattens the notes into start, end and pitch triples.
pub fn fold_note_list(notes: &[FoldNote]) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for note in notes {
        list.append(QVariant::from(&note.start_beat));
        list.append(QVariant::from(&note.end_beat));
        list.append(QVariant::from(&f64::from(note.pitch)));
    }
    list
}

/// parse_fold_notes reads the triples back; a cut-off or unreadable triple
/// is dropped instead of read wrong.
pub fn parse_fold_notes(list: &QList<QVariant>) -> Vec<FoldNote> {
    let value = |index: isize| list.get(index).and_then(|variant| variant.value::<f64>());
    let mut notes = Vec::new();
    let mut index = 0;
    while index + 2 < list.len() {
        if let (Some(start), Some(end), Some(pitch)) =
            (value(index), value(index + 1), value(index + 2))
        {
            notes.push(FoldNote {
                start_beat: start,
                end_beat: end,
                pitch: pitch.round() as i32,
            });
        }
        index += 3;
    }
    notes
}

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qcolor.h");
        type QColor = cxx_qt_lib::QColor;

        include!("cxx-qt-lib/qsizef.h");
        type QSizeF = cxx_qt_lib::QSizeF;

        include!("cxx-qt-lib/qpainter.h");
        type QPainter = cxx_qt_lib::QPainter;

        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;

        include!("cxx-qt-lib/core/qlist/qlist_QVariant.h");
        type QList_QVariant = cxx_qt_lib::QList<QVariant>;
    }

    unsafe extern "C++" {
        include!(<QtQuick/QQuickPaintedItem>);
        /// The Qt Quick base class of painted items.
        type QQuickPaintedItem;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[base = QQuickPaintedItem]
        // The track whose pitch is detected (the waveform lane's track) and
        // the toolbar switch.
        #[qproperty(QString, audio_path, cxx_name = "audioPath")]
        #[qproperty(bool, show_pitch, cxx_name = "showPitch")]
        // The song timing and the sheet's beat and pitch view; the item's
        // x 0 is the gutter's right edge, its y 0 the top of the pitch rows.
        #[qproperty(f64, bpm)]
        #[qproperty(f64, gap_ms, cxx_name = "gapMs")]
        #[qproperty(f64, start_beat, cxx_name = "startBeat")]
        #[qproperty(f64, px_per_beat, cxx_name = "pxPerBeat")]
        #[qproperty(f64, pitch_top, cxx_name = "pitchTop")]
        #[qproperty(f64, px_per_semitone, cxx_name = "pxPerSemitone")]
        // The notes the curve folds to, as start, end and pitch triples.
        #[qproperty(QList_QVariant, fold_notes, cxx_name = "foldNotes")]
        #[qproperty(QColor, pitch_color, cxx_name = "pitchColor")]
        // The detection state for the badge, and whether a curve is there.
        #[qproperty(bool, detecting)]
        #[qproperty(f64, detect_progress, cxx_name = "detectProgress")]
        #[qproperty(bool, pitch_ready, cxx_name = "pitchReady")]
        type PitchOverlay = super::PitchOverlayRust;

        /// Paint the curve; QQuickPaintedItem calls it on every update().
        #[qinvokable]
        #[cxx_override]
        unsafe fn paint(self: Pin<&mut Self>, painter: *mut QPainter);

        /// Pin the badge at the fraction; the screenshot harness uses it for
        /// the pitch-detecting demo state.
        #[qinvokable]
        #[cxx_name = "holdDetecting"]
        fn hold_detecting(self: Pin<&mut Self>, fraction: f64);

        /// The number of line segments the current view draws (the
        /// self-test checks the curve with it).
        #[qinvokable]
        #[cxx_name = "segmentCount"]
        fn segment_count(self: &PitchOverlay) -> i32;

        #[inherit]
        fn size(self: &Self) -> QSizeF;

        #[inherit]
        fn update(self: Pin<&mut Self>);
    }

    impl cxx_qt::Initialize for PitchOverlay {}
    impl cxx_qt::Threading for PitchOverlay {}
}

use core::pin::Pin;
use std::cell::Cell;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{PenCapStyle, QColor, QLineF, QPainterRenderHint, QPen, QPointF, QString};
use usdx_audio::pitch::{Pitch, analyze_pitch};

use crate::controller::pitch_overlay::{
    CurvePoint, CurveView, PitchJob, PitchLane, curve_segments,
};

/// The Rust side of the PitchOverlay: the property storage, the parsed fold
/// notes, the detection state and the cancel flag of the running job.
#[derive(Default)]
pub struct PitchOverlayRust {
    audio_path: QString,
    show_pitch: bool,
    bpm: f64,
    gap_ms: f64,
    start_beat: f64,
    px_per_beat: f64,
    pitch_top: f64,
    px_per_semitone: f64,
    fold_notes: QList<QVariant>,
    pitch_color: QColor,
    detecting: bool,
    detect_progress: f64,
    pitch_ready: bool,
    notes: Vec<FoldNote>,
    lane: PitchLane,
    cancel: Option<(u64, Arc<AtomicBool>)>,
}

impl Drop for PitchOverlayRust {
    /// A destroyed item stops its detection; the result has nowhere to go.
    fn drop(&mut self) {
        if let Some((_, cancel)) = &self.cancel {
            cancel.store(true, Ordering::Relaxed);
        }
    }
}

impl cxx_qt::Initialize for qobject::PitchOverlay {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut()
            .on_audio_path_changed(|item| item.sync_source())
            .release();
        self.as_mut()
            .on_show_pitch_changed(|item| item.sync_source())
            .release();
        self.as_mut()
            .on_fold_notes_changed(|item| item.sync_notes())
            .release();
        self.as_mut().on_bpm_changed(|item| item.update()).release();
        self.as_mut()
            .on_gap_ms_changed(|item| item.update())
            .release();
        self.as_mut()
            .on_start_beat_changed(|item| item.update())
            .release();
        self.as_mut()
            .on_px_per_beat_changed(|item| item.update())
            .release();
        self.as_mut()
            .on_pitch_top_changed(|item| item.update())
            .release();
        self.as_mut()
            .on_px_per_semitone_changed(|item| item.update())
            .release();
        self.as_mut()
            .on_pitch_color_changed(|item| item.update())
            .release();
    }
}

impl qobject::PitchOverlay {
    /// segments builds the curve of the current view: one point per pixel.
    fn segments(&self) -> Vec<Vec<CurvePoint>> {
        let rust = self.rust();
        let Some(pitch) = rust.lane.pitch() else {
            return Vec::new();
        };
        if rust.px_per_beat <= 0.0 {
            return Vec::new();
        }
        let width = self.size().width();
        let view = CurveView {
            bpm: rust.bpm,
            gap_ms: rust.gap_ms,
            from_beat: rust.start_beat,
            to_beat: rust.start_beat + width / rust.px_per_beat,
            step_beats: 1.0 / rust.px_per_beat,
        };
        curve_segments(pitch, &rust.notes, &view)
    }

    /// paint draws the curve as 2 px lines with round caps, each piece at
    /// the opacity of its points.
    ///
    /// # Safety
    ///
    /// `painter` is the painter QQuickPaintedItem hands to paint(); it is
    /// valid for the duration of the call.
    pub unsafe fn paint(self: Pin<&mut Self>, painter: *mut qobject::QPainter) {
        // SAFETY: Qt passes a live painter for the duration of paint().
        let Some(painter) = (unsafe { painter.as_mut() }) else {
            return;
        };
        // SAFETY: the painter is not moved while pinned here.
        let mut painter = unsafe { Pin::new_unchecked(painter) };
        let segments = self.as_ref().segments();
        if segments.is_empty() {
            return;
        }
        let rust = self.rust();
        let top = rust.pitch_top.round();
        let x_of = |beat: f64| (beat - rust.start_beat) * rust.px_per_beat;
        // The centre of the row of a (fractional) MIDI pitch.
        let y_of = |pitch: f32| {
            (top - f64::from(pitch)) * rust.px_per_semitone + rust.px_per_semitone / 2.0
        };
        let mut pen = QPen::default();
        pen.set_color(&rust.pitch_color);
        pen.set_width(2);
        pen.set_cap_style(PenCapStyle::RoundCap);
        painter.as_mut().set_pen(&pen);
        painter
            .as_mut()
            .set_render_hint(QPainterRenderHint::Antialiasing, true);
        for segment in &segments {
            for pair in segment.windows(2) {
                let alpha = (pair[0].alpha + pair[1].alpha) / 2.0;
                painter.as_mut().set_opacity(f64::from(alpha));
                painter.as_mut().draw_linef(&QLineF::new(
                    QPointF::new(x_of(pair[0].beat), y_of(pair[0].pitch)),
                    QPointF::new(x_of(pair[1].beat), y_of(pair[1].pitch)),
                ));
            }
        }
        painter.as_mut().set_opacity(1.0);
    }

    /// segment_count counts the line segments the current view draws.
    pub fn segment_count(&self) -> i32 {
        self.segments().len() as i32
    }

    /// hold_detecting pins the badge at the fraction and stops the detection.
    pub fn hold_detecting(mut self: Pin<&mut Self>, fraction: f64) {
        let cancel = self
            .as_mut()
            .rust_mut()
            .lane
            .hold_detecting(fraction as f32);
        self.as_mut().cancel_job(cancel);
        self.as_mut().publish();
    }

    /// sync_notes parses the fold notes and repaints.
    fn sync_notes(mut self: Pin<&mut Self>) {
        let notes = parse_fold_notes(self.as_ref().fold_notes());
        self.as_mut().rust_mut().notes = notes;
        self.as_mut().update();
    }

    /// sync_source hands the track and the switch to the detection state,
    /// cancels the detection it no longer wants and starts the new one.
    fn sync_source(mut self: Pin<&mut Self>) {
        let path = String::from(self.as_ref().audio_path());
        let path = (!path.is_empty()).then(|| PathBuf::from(path));
        let enabled = *self.as_ref().show_pitch();
        let change = self.as_mut().rust_mut().lane.set_source(path, enabled);
        self.as_mut().cancel_job(change.cancel);
        if let Some(job) = change.start {
            self.as_mut().start_job(job);
        }
        self.as_mut().publish();
    }

    /// cancel_job raises the cancel flag of the job.
    fn cancel_job(mut self: Pin<&mut Self>, id: Option<u64>) {
        let Some(id) = id else {
            return;
        };
        let mut rust = self.as_mut().rust_mut();
        if let Some((running, cancel)) = &rust.cancel
            && *running == id
        {
            cancel.store(true, Ordering::Relaxed);
            rust.cancel = None;
        }
    }

    /// start_job runs the detection on a worker thread; progress (in whole
    /// percent steps) and the result return to the Qt thread through the
    /// queue.
    fn start_job(mut self: Pin<&mut Self>, job: PitchJob) {
        let cancel = Arc::new(AtomicBool::new(false));
        self.as_mut().rust_mut().cancel = Some((job.id, Arc::clone(&cancel)));
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            let id = job.id;
            let last_percent = Cell::new(-1);
            let progress_thread = thread.clone();
            let report = |fraction: f32| {
                let percent = (fraction * 100.0) as i32;
                if percent != last_percent.get() {
                    last_percent.set(percent);
                    let _ = progress_thread.queue(move |item| item.job_progress(id, fraction));
                }
            };
            let result =
                analyze_pitch(&job.path, &cancel, &report).map_err(|error| error.to_string());
            let _ = thread.queue(move |item| item.job_finished(id, result));
        });
    }

    fn job_progress(mut self: Pin<&mut Self>, id: u64, fraction: f32) {
        self.as_mut().rust_mut().lane.job_progress(id, fraction);
        self.as_mut().publish();
    }

    fn job_finished(mut self: Pin<&mut Self>, id: u64, result: Result<Pitch, String>) {
        let mut rust = self.as_mut().rust_mut();
        if rust
            .cancel
            .as_ref()
            .is_some_and(|(running, _)| *running == id)
        {
            rust.cancel = None;
        }
        rust.lane.job_finished(id, result);
        self.as_mut().publish();
    }

    /// publish mirrors the detection state into the properties and repaints.
    fn publish(mut self: Pin<&mut Self>) {
        let lane = &self.rust().lane;
        let detecting = lane.detecting();
        let progress = f64::from(lane.progress());
        let ready = lane.pitch().is_some();
        self.as_mut().set_detecting(detecting);
        self.as_mut().set_detect_progress(progress);
        self.as_mut().set_pitch_ready(ready);
        self.as_mut().update();
    }
}
