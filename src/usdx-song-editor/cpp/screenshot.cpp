// About me: implementation of the screenshot harness helpers (UI_SPEC 8.1,
// task P3-06); see screenshot.h for what each function does. The grab uses
// grabToImage on the window's content item (which carries the page header
// and every child) and spins a local event loop until the result is ready,
// because grabToImage is asynchronous and the screenshot mode does not run
// the application event loop. The lane helpers reach the sheet background
// by its object name and spin the same kind of bounded local loop; the demo
// helpers call the document's and the dialogs' invokables by name.

#include "screenshot.h"

#include <algorithm>

#include <QtCore/QEventLoop>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QModelIndex>
#include <QtCore/QTimer>
#include <QtCore/QElapsedTimer>
#include <QtCore/QUrl>
#include <functional>
#include <QtCore/QAbstractItemModel>
#include <QtGui/QColor>
#include <QtGui/QImage>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickItemGrabResult>
#include <QtQuick/QQuickWindow>

namespace {

// Returns the first root object of the engine as a window, or nullptr when
// the scene did not load or its root is not a window.
QQuickWindow *screenshot_window(const QQmlApplicationEngine &engine) {
    if (engine.rootObjects().isEmpty()) {
        return nullptr;
    }
    return qobject_cast<QQuickWindow *>(engine.rootObjects().first());
}

} // namespace

bool usdx_resize_window(const QQmlApplicationEngine &engine, int width, int height) {
    QQuickWindow *window = screenshot_window(engine);
    if (window == nullptr) {
        return false;
    }
    window->resize(width, height);
    return true;
}

bool usdx_screenshot_window(const QQmlApplicationEngine &engine, const QString &path) {
    QQuickWindow *window = screenshot_window(engine);
    if (window == nullptr) {
        return false;
    }
    // Let bindings, layout and any pending animations of the demo state
    // settle before the grab: 1 s covers the show animations of Kirigami's
    // inline messages, which a shorter pump catches half faded in. The
    // screenshot mode does not run the application event loop, so this is a
    // bounded pump.
    QEventLoop settle;
    QTimer::singleShot(1000, &settle, &QEventLoop::quit);
    settle.exec();
    QQuickItem *content = window->contentItem();
    if (content == nullptr) {
        return false;
    }
    auto result = content->grabToImage();
    if (result.isNull()) {
        return false;
    }
    // grabToImage delivers the result through the ready signal, so the local
    // event loop runs until it arrives or the 10 s idle limit passes
    // (UI_SPEC 8.1).
    QEventLoop loop;
    QObject::connect(result.data(), &QQuickItemGrabResult::ready, &loop, &QEventLoop::quit);
    QTimer::singleShot(10 * 1000, &loop, &QEventLoop::quit);
    loop.exec();
    return result->saveToFile(path);
}

QString usdx_png_size(const QString &path) {
    QImage image(path);
    if (image.isNull()) {
        return QString();
    }
    return QStringLiteral("%1x%2").arg(image.width()).arg(image.height());
}

QString usdx_png_pixel(const QString &path, int x, int y) {
    QImage image(path);
    if (image.isNull()) {
        return QString();
    }
    if (x < 0 || y < 0 || x >= image.width() || y >= image.height()) {
        return QString();
    }
    return image.pixelColor(x, y).name(QColor::HexRgb);
}

namespace {

// Returns the sheet background item of the loaded scene, or nullptr.
QObject *lane_item(const QQmlApplicationEngine &engine) {
    if (engine.rootObjects().isEmpty()) {
        return nullptr;
    }
    return engine.rootObjects().first()->findChild<QObject *>(QStringLiteral("sheetBackground"));
}

// The laneStatus values of the SheetBackground bridge.
constexpr int kLaneNoAudio = 0;
constexpr int kLaneLoading = 1;

} // namespace

bool usdx_hold_lane_loading(const QQmlApplicationEngine &engine, double fraction) {
    QObject *const lanes = lane_item(engine);
    if (lanes == nullptr) {
        return false;
    }
    return QMetaObject::invokeMethod(lanes, "holdLoading", Q_ARG(double, fraction));
}

QString usdx_settle_lanes(const QQmlApplicationEngine &engine, int timeoutMs) {
    QObject *const lanes = lane_item(engine);
    if (lanes == nullptr) {
        return QString();
    }
    for (int waited = 0; waited < timeoutMs && lanes->property("laneStatus").toInt() == kLaneLoading;
         waited += 50) {
        QEventLoop loop;
        QTimer::singleShot(50, &loop, &QEventLoop::quit);
        loop.exec();
    }
    const int status = lanes->property("laneStatus").toInt();
    if (status == kLaneNoAudio) {
        return QStringLiteral("no audio");
    }
    if (status == kLaneLoading) {
        const int percent = qRound(lanes->property("analysisProgress").toDouble() * 100.0);
        return QStringLiteral("loading %1 %").arg(percent);
    }
    return lanes->property("showActivity").toBool() ? QStringLiteral("ready")
                                                    : QStringLiteral("ready, no vocals");
}

bool usdx_select_demo_note(const QQmlApplicationEngine &engine, int position) {
    if (engine.rootObjects().isEmpty()) {
        return false;
    }
    QObject *const document =
        engine.rootObjects().first()->findChild<QObject *>(QStringLiteral("songDocument"));
    if (document == nullptr) {
        return false;
    }
    const QVariant modelVariant = document->property("notesModel");
    auto *const model = modelVariant.value<QAbstractItemModel *>();
    if (model == nullptr) {
        return false;
    }
    // The role numbers of the model, resolved from its role names.
    QHash<int, QByteArray> roles = model->roleNames();
    int noteIdRole = -1;
    int startRole = -1;
    int lengthRole = -1;
    int pitchRole = -1;
    int lineOffsetRole = -1;
    for (auto it = roles.constBegin(); it != roles.constEnd(); ++it) {
        if (it.value() == QByteArrayLiteral("noteId")) {
            noteIdRole = it.key();
        } else if (it.value() == QByteArrayLiteral("start")) {
            startRole = it.key();
        } else if (it.value() == QByteArrayLiteral("length")) {
            lengthRole = it.key();
        } else if (it.value() == QByteArrayLiteral("pitch")) {
            pitchRole = it.key();
        } else if (it.value() == QByteArrayLiteral("lineOffset")) {
            lineOffsetRole = it.key();
        }
    }
    if (noteIdRole < 0 || startRole < 0 || lengthRole < 0 || pitchRole < 0
        || lineOffsetRole < 0) {
        return false;
    }
    // The position-th note of the current line (lineOffset 0).
    int seen = 0;
    for (int row = 0; row < model->rowCount(); ++row) {
        const QModelIndex index = model->index(row, 0);
        if (index.data(lineOffsetRole).toInt() != 0) {
            continue;
        }
        if (seen++ != position) {
            continue;
        }
        const double start = index.data(startRole).toDouble();
        const double length = index.data(lengthRole).toDouble();
        const int pitch = index.data(pitchRole).toInt();
        if (length < 1.0) {
            return false;
        }
        // A band inside the note (a whole beat wide around its middle)
        // selects exactly this note.
        const double middle = start + length / 2.0;
        return QMetaObject::invokeMethod(
            document, "selectRange", Q_ARG(double, middle - 0.5),
            Q_ARG(double, middle + 0.5), Q_ARG(int, pitch), Q_ARG(int, pitch));
    }
    return false;
}

bool usdx_seek_demo_playhead(const QQmlApplicationEngine &engine, double fraction) {
    const auto roots = engine.rootObjects();
    if (roots.isEmpty()) {
        return false;
    }
    QObject *const root = roots.first();
    QObject *const document = root->property("songDocument").value<QObject *>();
    QObject *const player = root->findChild<QObject *>(QStringLiteral("player"));
    if (document == nullptr || player == nullptr) {
        return false;
    }
    const double start = document->property("currentLineStartMs").toDouble();
    const double end = document->property("currentLineEndMs").toDouble();
    return QMetaObject::invokeMethod(player, "seekMs",
                                     Q_ARG(double, start + (end - start) * fraction));
}

bool usdx_open_demo_line_text(const QQmlApplicationEngine &engine, int line, const QString &text) {
    const auto roots = engine.rootObjects();
    if (roots.isEmpty()) {
        return false;
    }
    QObject *const root = roots.first();
    QObject *const document = root->property("songDocument").value<QObject *>();
    QObject *const sheet = root->findChild<QObject *>(QStringLiteral("sheetArea"));
    if (document == nullptr || sheet == nullptr) {
        return false;
    }
    if (!QMetaObject::invokeMethod(document, "goToLine", Q_ARG(int, line))) {
        return false;
    }
    return QMetaObject::invokeMethod(sheet, "editLineText", Q_ARG(QVariant, QVariant(text)));
}

bool usdx_open_demo_repair_block(const QQmlApplicationEngine &engine, int first, int last) {
    const auto roots = engine.rootObjects();
    if (roots.isEmpty()) {
        return false;
    }
    QObject *const root = roots.first();
    if (!QMetaObject::invokeMethod(root, "showRepairPage")) {
        return false;
    }
    QObject *const repair = root->property("repair").value<QObject *>();
    if (repair == nullptr) {
        return false;
    }
    if (!QMetaObject::invokeMethod(repair, "setMode", Q_ARG(int, 1))) {
        return false;
    }
    if (!QMetaObject::invokeMethod(repair, "setBlock", Q_ARG(int, first), Q_ARG(int, last))) {
        return false;
    }
    // The bridge holds the block after the seed (the set_mode seeding
    // and the block bar mirror it).
    return repair->property("blockFirst").toInt() == first
        && repair->property("blockLast").toInt() == last
        && repair->property("mode").toInt() == 1;
}

QString usdx_open_demo_repair_fault(const QQmlApplicationEngine &engine, bool blockMode) {
    const auto roots = engine.rootObjects();
    if (roots.isEmpty()) {
        return {};
    }
    QObject *const root = roots.first();
    QObject *const document = root->property("songDocument").value<QObject *>();
    QObject *const repair = root->property("repair").value<QObject *>();
    if (document == nullptr || repair == nullptr) {
        return {};
    }
    const int lines = document->property("lineCount").toInt();
    if (lines < 2) {
        return {};
    }
    const int first = lines >= 24 ? 14 : 0;
    const int last = lines >= 24 ? 21 : std::max(first, lines - 2);
    const int after = last + 1;
    // The line after the run keeps its place: its start is the second
    // anchor's target.
    QMetaObject::invokeMethod(document, "goToLine", Q_ARG(int, after));
    const double afterStart = document->property("currentLineStartMs").toDouble();
    QMetaObject::invokeMethod(document, "goToLine", Q_ARG(int, first));
    if (!QMetaObject::invokeMethod(root, "showRepairPage")) {
        return {};
    }
    // The fault: the run squeezed into a quarter of its duration. For the
    // anchor mode the following lines move along with it (the line after
    // the run leaves its place, so the anchor at its original start
    // restores the run, plan 6.7's acceptance test); for the block mode
    // they stay (the block's old end is the repair).
    QMetaObject::invokeMethod(repair, "setMode", Q_ARG(int, 1));
    QMetaObject::invokeMethod(repair, "setBlock", Q_ARG(int, first), Q_ARG(int, last));
    QMetaObject::invokeMethod(repair, "setFollow", Q_ARG(int, blockMode ? 0 : 1));
    const double oldStart = repair->property("blockStartMs").toDouble();
    const double oldEnd = repair->property("blockEndMs").toDouble();
    if (oldEnd <= oldStart) {
        return {};
    }
    QMetaObject::invokeMethod(repair, "setBlockTimes", Q_ARG(double, oldStart),
                              Q_ARG(double, oldStart + (oldEnd - oldStart) / 4.0));
    bool applied = false;
    QMetaObject::invokeMethod(repair, "apply", Q_RETURN_ARG(bool, applied));
    if (!applied) {
        return {};
    }
    QString summary = QStringLiteral("repair demo: lines %1-%2 compressed to a quarter, ")
                          .arg(first + 1)
                          .arg(last + 1);
    if (blockMode) {
        QMetaObject::invokeMethod(repair, "setBlock", Q_ARG(int, first), Q_ARG(int, last));
        QMetaObject::invokeMethod(repair, "setFollow", Q_ARG(int, 0));
        QMetaObject::invokeMethod(repair, "setBlockTimes", Q_ARG(double, oldStart),
                                  Q_ARG(double, oldEnd));
        summary += QStringLiteral("block %1-%2, ")
                       .arg(repair->property("blockFirst").toInt() + 1)
                       .arg(repair->property("blockLast").toInt() + 1);
    } else {
        QMetaObject::invokeMethod(repair, "setMode", Q_ARG(int, 0));
        QMetaObject::invokeMethod(document, "goToLine", Q_ARG(int, first));
        QMetaObject::invokeMethod(repair, "pinCurrentLineAt", Q_ARG(double, oldStart));
        QMetaObject::invokeMethod(document, "goToLine", Q_ARG(int, after));
        QMetaObject::invokeMethod(repair, "pinCurrentLineAt", Q_ARG(double, afterStart));
        QMetaObject::invokeMethod(document, "goToLine", Q_ARG(int, first));
        summary += QStringLiteral("anchors %1, ")
                       .arg(repair->property("anchors").toList().size());
    }
    summary += repair->property("hasPreview").toBool() ? QStringLiteral("preview yes")
                                                       : QStringLiteral("preview no");
    return summary;
}

QString usdx_open_demo_pitch(const QQmlApplicationEngine &engine, int variant) {
    const auto roots = engine.rootObjects();
    if (roots.isEmpty()) {
        return {};
    }
    QObject *const root = roots.first();
    QObject *const document = root->property("songDocument").value<QObject *>();
    QObject *const player = root->property("player").value<QObject *>();
    auto *const overlay = root->findChild<QObject *>(QStringLiteral("pitchOverlay"));
    if (document == nullptr || player == nullptr || overlay == nullptr) {
        return {};
    }
    auto pump = [](int milliseconds) {
        QEventLoop loop;
        QTimer::singleShot(milliseconds, &loop, &QEventLoop::quit);
        loop.exec();
    };
    if (variant == 2) {
        QMetaObject::invokeMethod(document, "setSetting", Q_ARG(QString, QStringLiteral("waveform_track")),
                                  Q_ARG(QVariant, QVariant(QStringLiteral("mix"))));
        pump(100);
    }
    if (variant == 1) {
        QMetaObject::invokeMethod(overlay, "holdDetecting", Q_ARG(double, 0.42));
        pump(100);
        const int percent = qRound(overlay->property("detectProgress").toDouble() * 100.0);
        return overlay->property("detecting").toBool()
                   ? QStringLiteral("pitch demo: detecting %1 %").arg(percent)
                   : QString();
    }
    for (int waited = 0; waited < 300000 && !overlay->property("pitchReady").toBool();
         waited += 50) {
        pump(50);
    }
    if (!overlay->property("pitchReady").toBool()) {
        return {};
    }
    pump(100);
    int lane = 0;
    QMetaObject::invokeMethod(document, "laneTrack", Q_RETURN_ARG(int, lane),
                              Q_ARG(int, player->property("track").toInt()));
    int segments = 0;
    QMetaObject::invokeMethod(overlay, "segmentCount", Q_RETURN_ARG(int, segments));
    const char *const names[] = {"mix", "vocals", "instrumental"};
    return QStringLiteral("pitch demo: detected, lane %1, curve %2")
        .arg(QString::fromLatin1(names[std::clamp(lane, 0, 2)]),
             segments > 0 ? QStringLiteral("yes") : QStringLiteral("no"));
}

QString usdx_open_demo_gap_shift(const QQmlApplicationEngine &engine, int variant) {
    const auto roots = engine.rootObjects();
    if (roots.isEmpty()) {
        return {};
    }
    QObject *const root = roots.first();
    QObject *const document = root->property("songDocument").value<QObject *>();
    QObject *const repair = root->property("repair").value<QObject *>();
    QObject *const player = root->property("player").value<QObject *>();
    if (document == nullptr || repair == nullptr || player == nullptr) {
        return {};
    }
    const int lines = document->property("lineCount").toInt();
    if (lines < 2) {
        return {};
    }
    QMetaObject::invokeMethod(document, "goToLine", Q_ARG(int, 0));
    if (!QMetaObject::invokeMethod(root, "showRepairPage")) {
        return {};
    }
    QMetaObject::invokeMethod(repair, "setMode", Q_ARG(int, 3));
    auto state = [&]() { return repair->property("shiftState").toMap(); };
    const int voiceLast = state().value(QStringLiteral("voiceLast")).toInt();
    const double original = state().value(QStringLiteral("oldFirstMs")).toDouble();
    // The fault: #GAP 817 ms off, earlier when the first note leaves room,
    // later otherwise.
    const double fault = original >= 817.0 ? -817.0 : 817.0;
    QMetaObject::invokeMethod(repair, "setShiftTarget", Q_ARG(double, original + fault));
    bool applied = false;
    QMetaObject::invokeMethod(repair, "apply", Q_RETURN_ARG(bool, applied));
    if (!applied) {
        return {};
    }
    QString summary;
    if (variant == 0) {
        QMetaObject::invokeMethod(repair, "setShiftTarget", Q_ARG(double, -1.0));
        QMetaObject::invokeMethod(player, "seekMs", Q_ARG(double, original + fault + 590.0));
        summary = QStringLiteral("gap shift demo: start, lines 1-%1, first note unset")
                      .arg(voiceLast + 1);
    } else if (variant == 1) {
        QMetaObject::invokeMethod(repair, "setShiftTarget", Q_ARG(double, original));
        const QVariantMap shift = state();
        summary = QStringLiteral("gap shift demo: whole, lines 1-%1, #GAP %2 -> %3")
                      .arg(voiceLast + 1)
                      .arg(shift.value(QStringLiteral("oldGapMs")).toDouble())
                      .arg(shift.value(QStringLiteral("newGapMs")).toDouble());
    } else {
        // The range ends at line 22 on a long song, before the last line
        // otherwise; the end handle is shown mid-drag over its last line.
        const int last = lines >= 24 ? 21 : std::max(0, lines - 2);
        QMetaObject::invokeMethod(repair, "setShiftRange", Q_ARG(int, 0), Q_ARG(int, last));
        QMetaObject::invokeMethod(repair, "setShiftTarget", Q_ARG(double, original));
        QMetaObject::invokeMethod(document, "goToLine", Q_ARG(int, last));
        QObject *const page = root->findChild<QObject *>(QStringLiteral("repairPage"));
        const QVariantList overview = repair->property("overviewLines").toList();
        if (page != nullptr && last < overview.size()) {
            const QVariantMap entry = overview[last].toMap();
            const double start = entry.value(QStringLiteral("startMs")).toDouble();
            const double end = entry.value(QStringLiteral("endMs")).toDouble();
            page->setProperty("dragHandle", 2);
            page->setProperty("dragLine", last);
            page->setProperty("pointerMs", start + (end - start) * 0.5);
        }
        const QVariantMap shift = state();
        summary = QStringLiteral("gap shift demo: range, lines 1-%1, beats %2")
                      .arg(shift.value(QStringLiteral("last")).toInt() + 1)
                      .arg(shift.value(QStringLiteral("beats")).toLongLong());
    }
    summary += repair->property("hasPreview").toBool() ? QStringLiteral(", preview yes")
                                                       : QStringLiteral(", preview no");
    return summary;
}

QString usdx_open_demo_tap_along(const QQmlApplicationEngine &engine) {
    if (usdx_open_demo_repair_fault(engine, false).isEmpty()) {
        return {};
    }
    QObject *const root = engine.rootObjects().first();
    QObject *const document = root->property("songDocument").value<QObject *>();
    QObject *const session = root->property("tapSession").value<QObject *>();
    QObject *const player = root->findChild<QObject *>(QStringLiteral("player"));
    if (document == nullptr || session == nullptr || player == nullptr) {
        return {};
    }
    // The same run of lines the fault compressed.
    const int lines = document->property("lineCount").toInt();
    const int first = lines >= 24 ? 14 : 0;
    const int last = lines >= 24 ? 21 : std::max(first, lines - 2);
    if (!QMetaObject::invokeMethod(root, "showTapAlongPage", Q_ARG(int, first),
                                   Q_ARG(int, last))) {
        return {};
    }
    // The note starts of the session's lines, in tap order.
    QList<double> starts;
    for (const QVariant &line : session->property("lines").toList()) {
        for (const QVariant &start : line.toMap().value(QStringLiteral("starts")).toList()) {
            starts.append(start.toDouble());
        }
    }
    if (starts.isEmpty()) {
        return {};
    }
    // The first press starts the pre-roll; the playback stays paused, the
    // positions are fed directly: the first target starts the recording,
    // then one tap per note start (the latency added, so the tap lands on
    // the start).
    const double latency = session->property("latencyMs").toDouble();
    QMetaObject::invokeMethod(session, "keyDown", Q_ARG(double, starts.first() - 2000.0));
    QMetaObject::invokeMethod(session, "keyUp", Q_ARG(double, starts.first() - 1900.0));
    QMetaObject::invokeMethod(player, "pause");
    QMetaObject::invokeMethod(session, "tick", Q_ARG(double, starts.first()));
    const int taps = std::min<int>(12, starts.size());
    for (int index = 0; index < taps; index++) {
        const double at = starts.at(index) + latency;
        QMetaObject::invokeMethod(session, "tick", Q_ARG(double, at));
        QMetaObject::invokeMethod(session, "keyDown", Q_ARG(double, at));
        QMetaObject::invokeMethod(session, "keyUp", Q_ARG(double, at + 60.0));
    }
    QMetaObject::invokeMethod(player, "pause");
    const int state = session->property("state").toInt();
    const char *const names[] = {"ready", "pre-roll", "recording", "finished"};
    return QStringLiteral("tap demo: lines %1-%2, taps %3 / %4, state %5")
        .arg(first + 1)
        .arg(last + 1)
        .arg(session->property("tapCount").toInt())
        .arg(session->property("expectedCount").toInt())
        .arg(QString::fromLatin1(state >= 0 && state < 4 ? names[state] : "unknown"));
}

QString usdx_open_demo_export_anchors(const QQmlApplicationEngine &engine) {
    if (usdx_open_demo_repair_fault(engine, false).isEmpty()) {
        return {};
    }
    QObject *const root = engine.rootObjects().first();
    QObject *const repair = root->property("repair").value<QObject *>();
    QObject *const dialog = root->findChild<QObject *>(QStringLiteral("exportAnchorsDialog"));
    if (repair == nullptr || dialog == nullptr) {
        return {};
    }
    bool applied = false;
    QMetaObject::invokeMethod(repair, "apply", Q_RETURN_ARG(bool, applied));
    if (!applied || !QMetaObject::invokeMethod(dialog, "openDialog")) {
        return {};
    }
    const QVariantMap preview = dialog->property("preview").toMap();
    return QStringLiteral("export demo: %1 lines, %2 changed, %3 pinned, preview after apply %4")
        .arg(preview.value(QStringLiteral("lineCount")).toInt())
        .arg(preview.value(QStringLiteral("changedCount")).toInt())
        .arg(preview.value(QStringLiteral("pinnedCount")).toInt())
        .arg(repair->property("hasPreview").toBool() ? QStringLiteral("yes")
                                                     : QStringLiteral("no"));
}

QString usdx_open_demo_latency_calibration(const QQmlApplicationEngine &engine) {
    if (usdx_open_demo_tap_along(engine).isEmpty()) {
        return {};
    }
    QObject *const root = engine.rootObjects().first();
    QObject *const dialog = root->findChild<QObject *>(QStringLiteral("calibrationDialog"));
    QObject *const calibration = root->findChild<QObject *>(QStringLiteral("calibration"));
    if (dialog == nullptr || calibration == nullptr) {
        return {};
    }
    QMetaObject::invokeMethod(dialog, "open");
    QEventLoop loop;
    QTimer::singleShot(400, &loop, &QEventLoop::quit);
    loop.exec();
    // The demo shows a round in progress: the clicks stop, the taps of the
    // first five clicks are fed, the sixth click is the one playing.
    QMetaObject::invokeMethod(calibration, "stop");
    QMetaObject::invokeMethod(calibration, "start");
    QMetaObject::invokeMethod(calibration, "stop");
    const double offsets[] = {34.0, 38.0, 36.0, 31.0, 37.0};
    for (int click = 0; click < 5; click++) {
        QMetaObject::invokeMethod(calibration, "tapAt",
                                  Q_ARG(double, click * 1000.0 + offsets[click]));
    }
    calibration->setProperty("click", 5);
    calibration->setProperty("running", true);
    int taps = 0;
    for (const QVariant &offset : calibration->property("offsets").toList()) {
        if (!offset.isNull()) {
            taps++;
        }
    }
    return QStringLiteral("calibration demo: %1 taps, median %2 ms")
        .arg(taps)
        .arg(calibration->property("medianMs").toInt());
}

QString usdx_open_demo_shortcuts(const QQmlApplicationEngine &engine) {
    const auto roots = engine.rootObjects();
    if (roots.isEmpty()) {
        return {};
    }
    QObject *const root = roots.first();
    if (!QMetaObject::invokeMethod(root, "showShortcutsPage")) {
        return {};
    }
    QObject *const page = root->property("shortcutsPageItem").value<QObject *>();
    if (page == nullptr) {
        return {};
    }
    return QStringLiteral("shortcuts demo: %1 groups, %2 entries")
        .arg(page->property("groupCount").toInt())
        .arg(page->property("entryCount").toInt());
}

QString usdx_open_demo_settings(const QQmlApplicationEngine &engine) {
    const auto roots = engine.rootObjects();
    if (roots.isEmpty()) {
        return {};
    }
    QObject *const root = roots.first();
    if (!QMetaObject::invokeMethod(root, "showSettingsPage")) {
        return {};
    }
    QObject *const page = root->property("settingsPageItem").value<QObject *>();
    QObject *const document = root->property("songDocument").value<QObject *>();
    if (page == nullptr || document == nullptr) {
        return {};
    }
    return QStringLiteral("settings demo: %1 values")
        .arg(document->property("settingValues").toMap().size());
}

QString usdx_open_demo_properties(const QQmlApplicationEngine &engine) {
    const auto roots = engine.rootObjects();
    if (roots.isEmpty()) {
        return {};
    }
    QObject *const root = roots.first();
    if (!QMetaObject::invokeMethod(root, "showPropertiesPage")) {
        return {};
    }
    QObject *const page = root->property("propertiesPageItem").value<QObject *>();
    QObject *const document = root->property("songDocument").value<QObject *>();
    if (page == nullptr || document == nullptr) {
        return {};
    }
    const QJsonObject view =
        QJsonDocument::fromJson(document->property("propertiesJson").toString().toUtf8())
            .object();
    if (view.isEmpty()) {
        return {};
    }
    const QJsonObject values = view.value(QStringLiteral("values")).toObject();
    return QStringLiteral("properties demo: %1 - %2, checks %3")
        .arg(values.value(QStringLiteral("ARTIST")).toString(),
             values.value(QStringLiteral("TITLE")).toString())
        .arg(view.value(QStringLiteral("checks")).toArray().size());
}

QString usdx_open_demo_upgrade(const QQmlApplicationEngine &engine) {
    if (usdx_open_demo_properties(engine).isEmpty()) {
        return {};
    }
    QObject *const root = engine.rootObjects().first();
    QObject *const page = root->property("propertiesPageItem").value<QObject *>();
    QObject *const document = root->property("songDocument").value<QObject *>();
    QObject *const dialog = page->findChild<QObject *>(QStringLiteral("upgradeDialog"));
    if (dialog == nullptr) {
        return {};
    }
    const QJsonObject upgrade =
        QJsonDocument::fromJson(document->property("propertiesJson").toString().toUtf8())
            .object()
            .value(QStringLiteral("upgrade"))
            .toObject();
    if (!upgrade.value(QStringLiteral("possible")).toBool()) {
        return {};
    }
    QMetaObject::invokeMethod(dialog, "open");
    if (!dialog->property("visible").toBool()) {
        return {};
    }
    return QStringLiteral("upgrade demo: %1 changes, diff of %2 lines")
        .arg(upgrade.value(QStringLiteral("changes")).toArray().size())
        .arg(upgrade.value(QStringLiteral("diff")).toArray().size());
}

namespace {

// The lyrics of the New song mock page plus one long line for the warning.
const char *const kNewSongLyrics =
    "Pa|per lan|terns on the ri|ver\n"
    "car|ry ev|ery wish we made\n"
    "float|ing slow|ly past the har|bor\n"
    "where the morn|ing col|ours fade\n"
    "\n"
    "Hold on, hold on ~\n"
    "to the light we gave a|way\n"
    "Hold on, hold on ~\n"
    "till the lan|terns drift a|way\n"
    "\n"
    "Ev|ery lit|tle flame is burn|ing\n"
    "light|ing up the o|pen wa|ter\n"
    "show|ing where the shad|ows hide\n"
    "Hold on, hold on ~\n"
    "to the light we gave a|way\n"
    "and ev|ery sin|gle lan|tern glows a|bove the qui|et ri|ver bend";

// waitUntil runs the event loop until `done` holds or `timeoutMs` passed.
bool waitUntil(const std::function<bool()> &done, int timeoutMs) {
    QElapsedTimer timer;
    timer.start();
    while (!done()) {
        if (timer.elapsed() > timeoutMs) {
            return false;
        }
        QEventLoop loop;
        QTimer::singleShot(20, &loop, &QEventLoop::quit);
        loop.exec();
    }
    return true;
}

// settle lets the window lay out and paint for `ms` milliseconds.
void settle(int ms) {
    QEventLoop loop;
    QTimer::singleShot(ms, &loop, &QEventLoop::quit);
    loop.exec();
}

// stepComplete asks the NewSong bridge whether a step is complete.
bool stepComplete(QObject *newSong, int step) {
    bool complete = false;
    QMetaObject::invokeMethod(newSong, "complete", Q_RETURN_ARG(bool, complete),
                              Q_ARG(int, step));
    return complete;
}

}  // namespace

QString usdx_open_demo_new_song(const QQmlApplicationEngine &engine, int variant,
                                const QString &home) {
    const auto roots = engine.rootObjects();
    if (roots.isEmpty()) {
        return {};
    }
    QObject *const root = roots.first();
    if (variant == 0) {
        QObject *const drawer = root->property("globalDrawer").value<QObject *>();
        if (drawer == nullptr || !QMetaObject::invokeMethod(drawer, "open")) {
            return {};
        }
        settle(500);
        return QStringLiteral("new song demo: menu open");
    }
    QObject *const newSong = root->findChild<QObject *>(QStringLiteral("newSong"));
    if (newSong == nullptr) {
        return {};
    }
    const QString downloads = home + QStringLiteral("/Downloads/");
    const QUrl audio = QUrl::fromLocalFile(downloads + QStringLiteral("Paper Lanterns (Official Audio).opus"));
    QMetaObject::invokeMethod(root, "openNewSongPage", Q_ARG(QVariant, QVariant(audio)));
    QMetaObject::invokeMethod(
        newSong, "setMedia", Q_ARG(int, 1),
        Q_ARG(QUrl, QUrl::fromLocalFile(downloads + QStringLiteral("Paper Lanterns [Vocals].opus"))));
    QMetaObject::invokeMethod(
        newSong, "setMedia", Q_ARG(int, 3),
        Q_ARG(QUrl, QUrl::fromLocalFile(downloads + QStringLiteral("paper-lanterns-cover.jpg"))));
    if (!waitUntil([newSong] { return stepComplete(newSong, 0); }, 15000)) {
        return {};
    }
    // The vocals track's probe line is there too.
    waitUntil(
        [newSong] {
            QString line;
            QMetaObject::invokeMethod(newSong, "mediaLine", Q_RETURN_ARG(QString, line),
                                      Q_ARG(int, 1));
            return !line.isEmpty();
        },
        15000);
    const auto hold = [newSong](double fraction) {
        QMetaObject::invokeMethod(newSong, "holdPitch", Q_ARG(double, fraction));
    };
    if (variant == 1) {
        hold(0.12);
        settle(400);
        return QStringLiteral("new song demo: step %1, audio ready, pitch 12 %")
            .arg(newSong->property("step").toInt() + 1);
    }
    QMetaObject::invokeMethod(newSong, "setField", Q_ARG(int, 3), Q_ARG(QString, QStringLiteral("2024")));
    QMetaObject::invokeMethod(newSong, "setField", Q_ARG(int, 4),
                              Q_ARG(QString, QStringLiteral("Indie Pop")));
    QMetaObject::invokeMethod(newSong, "setSongsFolder",
                              Q_ARG(QUrl, QUrl::fromLocalFile(home + QStringLiteral("/Songs"))));
    bool moved = false;
    QMetaObject::invokeMethod(newSong, "goNext", Q_RETURN_ARG(bool, moved));
    if (!moved) {
        return {};
    }
    if (variant == 2) {
        hold(0.47);
        settle(400);
        QString artist;
        QString title;
        QMetaObject::invokeMethod(newSong, "field", Q_RETURN_ARG(QString, artist), Q_ARG(int, 0));
        QMetaObject::invokeMethod(newSong, "field", Q_RETURN_ARG(QString, title), Q_ARG(int, 1));
        return QStringLiteral("new song demo: step %1, %2 - %3, pitch 47 %")
            .arg(newSong->property("step").toInt() + 1)
            .arg(artist, title);
    }
    QString shown;
    QMetaObject::invokeMethod(newSong, "editLyrics", Q_RETURN_ARG(QString, shown),
                              Q_ARG(QString, QString::fromUtf8(kNewSongLyrics)));
    QMetaObject::invokeMethod(newSong, "goNext", Q_RETURN_ARG(bool, moved));
    if (!moved) {
        return {};
    }
    // The text cursor stands in "Ev|ery lit|tle", as in the mock.
    if (QObject *const area = root->findChild<QObject *>(QStringLiteral("lyricsArea"))) {
        const int at = shown.indexOf(QStringLiteral("Ev|ery")) + 6;
        area->setProperty("cursorPosition", at);
    }
    QString preview;
    QMetaObject::invokeMethod(newSong, "previewJson", Q_RETURN_ARG(QString, preview), Q_ARG(int, 0));
    const int lines = int(QJsonDocument::fromJson(preview.toUtf8()).array().size());
    if (variant == 3) {
        hold(0.81);
        settle(400);
        return QStringLiteral("new song demo: step %1, %2 lines, pitch 81 %")
            .arg(newSong->property("step").toInt() + 1)
            .arg(lines);
    }
    const auto pushTap = [newSong](double down, double up) {
        bool pushed = false;
        QMetaObject::invokeMethod(newSong, "pushTap", Q_RETURN_ARG(bool, pushed),
                                  Q_ARG(double, down), Q_ARG(double, up));
        return pushed;
    };
    if (variant == 4) {
        for (int tap = 0; pushTap(1000.0 + tap * 500.0, 1300.0 + tap * 500.0); tap++) {
        }
        hold(0.81);
        QMetaObject::invokeMethod(root, "requestNewSongCancel", Q_ARG(QVariant, QVariant()));
        settle(500);
        return QStringLiteral("new song demo: discard dialog, %1 taps")
            .arg(newSong->property("tapCount").toInt());
    }
    // Step 4: the tempo detection of the song audio runs for real; the
    // mock's tempo (112.0 from 0:12.0) is pinned on its samples once it
    // ended, and the pitch of the vocals track finishes meanwhile.
    QMetaObject::invokeMethod(newSong, "goNext", Q_RETURN_ARG(bool, moved));
    if (!moved) {
        return {};
    }
    const auto timingJob = [newSong] {
        QString json;
        QMetaObject::invokeMethod(newSong, "timingJson", Q_RETURN_ARG(QString, json), Q_ARG(int, 1));
        return QJsonDocument::fromJson(json.toUtf8()).object().value(QStringLiteral("job")).toString();
    };
    if (!waitUntil([&timingJob] {
            const QString job = timingJob();
            return job == QStringLiteral("found") || job == QStringLiteral("none");
        }, 60000)) {
        return {};
    }
    QMetaObject::invokeMethod(newSong, "holdTempo", Q_ARG(double, 112.0), Q_ARG(double, 12000.0));
    waitUntil(
        [newSong] {
            return newSong->property("jobLine").toString().endsWith(QStringLiteral("ready"));
        },
        60000);
    if (variant == 5) {
        settle(400);
        QString json;
        QMetaObject::invokeMethod(newSong, "timingJson", Q_RETURN_ARG(QString, json), Q_ARG(int, 1));
        const QJsonObject timing = QJsonDocument::fromJson(json.toUtf8()).object();
        return QStringLiteral("new song demo: step %1, tempo %2, %3 grid")
            .arg(newSong->property("step").toInt() + 1)
            .arg(timing.value(QStringLiteral("tempo")).toString())
            .arg(timing.value(QStringLiteral("grid")).toInt() == 1 ? QStringLiteral("fine")
                                                                     : QStringLiteral("other"));
    }
    QMetaObject::invokeMethod(newSong, "goNext", Q_RETURN_ARG(bool, moved));
    if (!moved) {
        return {};
    }
    if (variant == 6) {
        // Step 5 as in the mock: lines 1 and 2 tapped (8 and 7 syllables),
        // three syllables of line 3, "ly" held at 0:19.7, at 0.75x.
        for (int tap = 0; tap < 8; tap++) {
            pushTap(12480.0 + tap * 350.0, 12740.0 + tap * 350.0);
        }
        for (int tap = 0; tap < 7; tap++) {
            pushTap(15700.0 + tap * 340.0, 15960.0 + tap * 340.0);
        }
        for (int tap = 0; tap < 3; tap++) {
            pushTap(18300.0 + tap * 330.0, 18560.0 + tap * 330.0);
        }
        if (QObject *const page = root->findChild<QObject *>(QStringLiteral("newSongPage"))) {
            page->setProperty("tapRate", 0.75);
        }
        QMetaObject::invokeMethod(newSong, "holdTapRecording", Q_ARG(double, 0.75),
                                  Q_ARG(double, 19700.0));
        settle(400);
        QString json;
        QMetaObject::invokeMethod(newSong, "tapJson", Q_RETURN_ARG(QString, json),
                                  Q_ARG(double, 18000.0));
        const QJsonObject tap = QJsonDocument::fromJson(json.toUtf8()).object();
        return QStringLiteral("new song demo: step %1, %2, %3")
            .arg(newSong->property("step").toInt() + 1)
            .arg(tap.value(QStringLiteral("status")).toString(),
                 tap.value(QStringLiteral("taps")).toString());
    }
    // Step 6: every syllable tapped, 160 ms apart inside the 30 s tone.
    for (int tap = 0; pushTap(12480.0 + tap * 160.0, 12600.0 + tap * 160.0); tap++) {
    }
    QMetaObject::invokeMethod(newSong, "goNext", Q_RETURN_ARG(bool, moved));
    if (!moved) {
        return {};
    }
    QString json;
    const bool ready = waitUntil(
        [newSong, &json] {
            QMetaObject::invokeMethod(newSong, "createJson", Q_RETURN_ARG(QString, json));
            return QJsonDocument::fromJson(json.toUtf8()).object().value(QStringLiteral("pitch")).isObject();
        },
        60000);
    if (variant == 7) {
        settle(400);
        const QJsonObject summary = QJsonDocument::fromJson(json.toUtf8()).object();
        return QStringLiteral("new song demo: step %1, %2, pitch %3")
            .arg(newSong->property("step").toInt() + 1)
            .arg(summary.value(QStringLiteral("name")).toString(),
                 ready ? QStringLiteral("ready") : QStringLiteral("waiting"));
    }
    // After Create: the song is written into the fixture's Songs folder and
    // opens in the editor with its review marks; the line of the first
    // mark is current, nothing selected.
    QObject *const document = root->property("songDocument").value<QObject *>();
    if (document == nullptr || !ready) {
        return {};
    }
    QMetaObject::invokeMethod(newSong, "createSong");
    if (!waitUntil(
            [document] {
                return document->property("isLoaded").toBool()
                       && document->property("reviewCount").toInt() > 0;
            },
            30000)) {
        return {};
    }
    QMetaObject::invokeMethod(document, "selectNextMarked");
    QMetaObject::invokeMethod(document, "clearSelection");
    // The overlay detects the pitch of the copied vocals track.
    if (QObject *const overlay = root->findChild<QObject *>(QStringLiteral("pitchOverlay"))) {
        waitUntil([overlay] { return !overlay->property("detecting").toBool(); }, 60000);
    }
    settle(1500);
    const int count = document->property("reviewCount").toInt();
    return QStringLiteral("new song demo: editor, %1, %2, %3 notes to review, pitch %4 (line %5, %6)")
        .arg(document->property("title").toString(),
             document->property("dirty").toBool() ? QStringLiteral("unsaved")
                                                   : QStringLiteral("saved"))
        .arg(count)
        .arg(document->property("pitchForced").toBool() ? QStringLiteral("shown")
                                                         : QStringLiteral("hidden"))
        .arg(document->property("currentLine").toInt() + 1)
        .arg(document->property("currentLineReviewText").toString());
}

