// About me: implementation of the helpers bound by src/bridge/selftest.rs.
// usdx_qml_root_object_exists reports whether the loaded QML created a window
// root object; usdx_open_song opens a song silently through the bridge and
// usdx_selftest_load_song builds on it, printing the line count and the
// window title and checking that the lines model and the title match;
// usdx_qml_root_property_bool and usdx_qml_click_child serve the G-08 drawer
// probe in tests/g08_drawer_probe.rs. The self-test opens its song through the
// window's requestOpen() guard, the way the Open button and drag and drop do,
// and usdx_selftest_ui_paths drives the rest of the QML paths a user reaches,
// including the keyboard shortcuts page (check_shortcuts_page) and Shift+P,
// the repair page's A and the main menu's Export Anchors
// (check_play_pin_export), the editor's keys on other pages
// (check_page_keys), leaving the New song page while Create song writes
// (check_create_guard), the Settings page (check_settings_page),
// Follow Playhead during playback (check_follow_playhead), the toolbar's
// Waveform combo (check_waveform_track), the detected pitch overlay with
// its toolbar switch (check_pitch_overlay), the Song properties page with
// its format upgrade (check_properties_page) and the repair page's shift
// #GAP mode (check_gap_shift).
// usdx_drawer_check locks in the main-menu fix and usdx_sheet_interaction_check
// locks in the note drag, rubber band and sheet navigation fixes (skipped on
// a song whose current line has fewer than two notes), usdx_playhead_check
// covers the waveform-lane seek, the playhead line and the playback follow,
// usdx_text_edit_check the note syllables, the line text editor and the
// inline syllable field,
// and usdx_song_end_check the scroll bounds, Home / End, the main menu's
// End Song at Playhead and
// the drag guides, all driven through synthesized mouse, wheel and key events
// (send_mouse/send_wheel/send_key/send_text). The
// installed message handler counts every Qt warning, so the self-test can
// fail on QML binding and script errors, which QML reports only as warnings;
// the known warnings of KDE's own code (Kirigami's PageRow page transition,
// ki18n's KI18nContext) are not counted (is_ignored_warning).

#include "selftest.h"

#include "screenshot.h"

#include <QAbstractItemModel>
#include <QColor>
#include <QCoreApplication>
#include <QEventLoop>
#include <QImage>
#include <QJsonArray>
#include <QJsonDocument>
#include <QHash>
#include <QJsonObject>
#include <QKeySequence>
#include <QMouseEvent>
#include <QPointer>
#include <QQuickItem>
#include <QQuickWindow>
#include <QQmlComponent>
#include <QQmlContext>
#include <QtQml/qqml.h>
#include <QQmlEngine>
#include <QQmlError>
#include <QSet>
#include <QStringList>
// The self-test's input helpers send mouse events through the qpa
// QWindowSystemInterface with synchronous delivery, the way a platform
// plugin does; the queued QTest helpers never drain in the offscreen
// session.
#include <QtGui/qpa/qwindowsysteminterface.h>
#include <QTimer>
#include <QUrl>
#include <QVariant>
#include <initializer_list>
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <iostream>

namespace {

// The app title the window falls back to when no song title reached the
// property chain; a loaded song must produce something different.
constexpr auto kAppTitle = "USDX Song Editor";

QObject *selftest_root(const QQmlApplicationEngine &engine) {
    const auto roots = engine.rootObjects();
    if (roots.isEmpty()) {
        std::cerr << "self-test failed: no window root object\n";
        return nullptr;
    }
    return roots.first();
}

// The number of warnings, criticals and fatals the message handler saw.
int g_qt_warning_count = 0;

// The live delegates of the note and phrase end Repeaters, cached until the
// next event pump (see live_delegate).
QSet<QQuickItem *> g_live_items;
bool g_live_items_valid = false;

// Runs the event loop for the given time, so bindings settle, the window
// renders and lazily created delegates exist; the self-test does not run the
// application event loop.
void pump_events(int milliseconds) {
    g_live_items_valid = false;
    QEventLoop loop;
    QTimer::singleShot(milliseconds, &loop, &QEventLoop::quit);
    loop.exec();
}

// Sends one mouse event through the window system interface with
// synchronous delivery - the way a platform plugin does - and pumps the
// event loop afterwards; queued QTest helpers never drain offscreen.
void send_mouse(QWindow *window, const QPointF &local, QEvent::Type type,
                Qt::MouseButtons buttons, Qt::MouseButton button, ulong timestamp,
                Qt::KeyboardModifiers modifiers = Qt::NoModifier) {
    QWindowSystemInterface::handleMouseEvent<QWindowSystemInterface::SynchronousDelivery>(
        window, timestamp, local, window->mapToGlobal(local), buttons, button, type,
        modifiers, Qt::MouseEventNotSynthesized);
    pump_events(10);
}

// Sends one key press and release through the window system interface with
// synchronous delivery and pumps the event loop afterwards, so window
// shortcuts see the key the way a keyboard produces it.
void send_key(QWindow *window, int key, Qt::KeyboardModifiers modifiers) {
    QWindowSystemInterface::handleKeyEvent<QWindowSystemInterface::SynchronousDelivery>(
        window, QEvent::KeyPress, key, modifiers);
    QWindowSystemInterface::handleKeyEvent<QWindowSystemInterface::SynchronousDelivery>(
        window, QEvent::KeyRelease, key, modifiers);
    pump_events(20);
}

// Types the text into the focused item, one key press and release per
// character carrying the character's text, the way a keyboard does.
void send_text(QWindow *window, const QString &text) {
    for (const QChar ch : text) {
        const int key = ch.toUpper().unicode();
        QWindowSystemInterface::handleKeyEvent<QWindowSystemInterface::SynchronousDelivery>(
            window, QEvent::KeyPress, key, Qt::NoModifier, QString(ch));
        QWindowSystemInterface::handleKeyEvent<QWindowSystemInterface::SynchronousDelivery>(
            window, QEvent::KeyRelease, key, Qt::NoModifier, QString(ch));
    }
    pump_events(30);
}

// Double-clicks at the scene position: two presses and releases 60 ms
// apart, inside the double-click interval.
void send_double_click(QWindow *window, const QPointF &at, ulong timestamp) {
    send_mouse(window, at, QEvent::MouseButtonPress, Qt::LeftButton, Qt::LeftButton, timestamp);
    send_mouse(window, at, QEvent::MouseButtonRelease, Qt::NoButton, Qt::LeftButton,
               timestamp + 20);
    send_mouse(window, at, QEvent::MouseButtonPress, Qt::LeftButton, Qt::LeftButton,
               timestamp + 60);
    send_mouse(window, at, QEvent::MouseButtonRelease, Qt::NoButton, Qt::LeftButton,
               timestamp + 80);
    pump_events(100);
}

// Calls a QString-returning invokable of the document that takes a line
// index (an i32 on the Rust side).
QString document_text(QObject *document, const char *name, int line) {
    QString result;
    QMetaObject::invokeMethod(document, name, Q_RETURN_ARG(QString, result), Q_ARG(int, line));
    return result;
}

// Calls a QString-returning invokable of the document that takes a row id
// (an i64 on the Rust side, std::int64_t in the generated C++).
QString document_text(QObject *document, const char *name, std::int64_t rowId) {
    QString result;
    QMetaObject::invokeMethod(document, name, Q_RETURN_ARG(QString, result),
                              Q_ARG(std::int64_t, rowId));
    return result;
}

// Sends one wheel event straight to the window and pumps the event loop
// afterwards; the window system interface has no synchronous wheel
// delivery, and the queued events never drain in the offscreen session.
void send_wheel(QWindow *window, const QPointF &local, QPoint angle_delta,
                Qt::KeyboardModifiers modifiers) {
    QWheelEvent event(local, window->mapToGlobal(local), QPoint(0, 0), angle_delta,
                      Qt::NoButton, modifiers, Qt::NoScrollPhase, false,
                      Qt::MouseEventNotSynthesized);
    QCoreApplication::sendEvent(window, &event);
    pump_events(10);
}

// Invokes a parameterless QML function of the window root object.
bool invoke_root_function(QObject *root, const char *name) {
    QVariant ignored;
    if (!QMetaObject::invokeMethod(root, name, Q_RETURN_ARG(QVariant, ignored))) {
        std::cerr << "self-test failed: the window function " << name << "() was not found\n";
        return false;
    }
    return true;
}

// Triggers the Kirigami.Action with the object name, the way a click on its
// dialog button does.
bool trigger_action(QObject *root, const char *objectName) {
    QObject *const action = root->findChild<QObject *>(QLatin1String(objectName));
    if (action == nullptr) {
        std::cerr << "self-test failed: the action " << objectName << " was not found\n";
        return false;
    }
    if (!QMetaObject::invokeMethod(action, "trigger")) {
        std::cerr << "self-test failed: the action " << objectName << " could not be triggered\n";
        return false;
    }
    return true;
}

// portable_sequence writes a key sequence in Qt's portable form, so "Esc"
// and "Escape" or "Ctrl+Shift+Z" written two ways compare equal.
QString portable_sequence(const QString &text) {
    return QKeySequence::fromString(text, QKeySequence::PortableText)
        .toString(QKeySequence::PortableText);
}

// app_shortcuts collects the key sequences of every Shortcut and every
// Action shortcut under the window, in portable form; `enabled_counts`
// counts per sequence the shortcuts enabled right now, where two make the
// key ambiguous (Qt then fires neither).
QSet<QString> app_shortcut_sequences(QObject *root, QHash<QString, int> *enabled_counts = nullptr) {
    QSet<QString> found;
    auto add = [&](QObject *object, const QString &sequence) {
        const QString portable = portable_sequence(sequence);
        found.insert(portable);
        if (enabled_counts != nullptr && object->property("enabled").toBool()) {
            (*enabled_counts)[portable] += 1;
        }
    };
    for (QObject *const object : root->findChildren<QObject *>()) {
        // Only the app's own QML declares its shortcuts; Kirigami's
        // controls add internal ones (mnemonics) that are no key bindings.
        const QQmlContext *const context = qmlContext(object);
        if (context == nullptr
            || !context->baseUrl().toString().contains(
                QStringLiteral("io/github/ueda_ichitaka/UsdxSongEditor/"))) {
            continue;
        }
        const QString className = QString::fromUtf8(object->metaObject()->className());
        if (className.startsWith(QStringLiteral("QQuickShortcut"))) {
            const QVariantList sequences = object->property("sequences").toList();
            if (!sequences.isEmpty()) {
                for (const QVariant &sequence : sequences) {
                    add(object, sequence.toString());
                }
            } else {
                add(object, object->property("sequence").toString());
            }
        } else if (className.contains(QStringLiteral("Action"))) {
            const QVariant shortcut = object->property("shortcut");
            const QString text = shortcut.canConvert<QKeySequence>()
                ? shortcut.value<QKeySequence>().toString(QKeySequence::PortableText)
                : shortcut.toString();
            if (!text.isEmpty()) {
                add(object, text);
            }
        }
    }
    found.remove(QString());
    return found;
}

// check_shortcuts_page checks the keyboard shortcuts page (UI_SPEC 4.11,
// round R-08): F1, Ctrl+? and the main menu's entry open it, Esc closes it,
// and its shortcut entries equal the window's shortcuts in both directions.
// Prints "shortcuts page: ok".
bool check_shortcuts_page(QObject *root) {
    auto *const window = qobject_cast<QQuickWindow *>(root);
    QObject *const pageStack = root->property("pageStack").value<QObject *>();
    if (window == nullptr || pageStack == nullptr) {
        std::cerr << "shortcuts page: the window or its page stack is missing\n";
        return false;
    }
    auto current_name = [&]() {
        QObject *const page = pageStack->property("currentItem").value<QObject *>();
        return page != nullptr ? page->objectName() : QString();
    };
    auto expect_open = [&](const char *how) {
        pump_events(200);
        if (current_name() != QStringLiteral("shortcutsPage")) {
            std::cerr << "shortcuts page: " << how << " did not open it (current page \""
                      << current_name().toStdString() << "\")\n";
            return false;
        }
        return true;
    };
    auto close_with_esc = [&]() {
        send_key(window, Qt::Key_Escape, Qt::NoModifier);
        pump_events(200);
        if (current_name() == QStringLiteral("shortcutsPage")) {
            std::cerr << "shortcuts page: Esc did not close it\n";
            return false;
        }
        return true;
    };
    // The window creates the repair page on its first push; it is pushed
    // and popped once so its shortcuts (A, T) exist for the comparison.
    if (root->property("repairPageItem").value<QObject *>() == nullptr) {
        if (!invoke_root_function(root, "showRepairPage")) {
            return false;
        }
        pump_events(200);
        QMetaObject::invokeMethod(pageStack, "pop", Q_ARG(QVariant, QVariant()));
        pump_events(200);
    }
    window->contentItem()->forceActiveFocus();
    send_key(window, Qt::Key_F1, Qt::NoModifier);
    if (!expect_open("F1")) {
        return false;
    }
    // The page's shortcut entries against the window's shortcuts.
    QObject *const page = pageStack->property("currentItem").value<QObject *>();
    QSet<QString> listed;
    for (const QVariant &sequence : page->property("shortcutSequences").toList()) {
        listed.insert(portable_sequence(sequence.toString()));
    }
    QHash<QString, int> enabled;
    const QSet<QString> found = app_shortcut_sequences(root, &enabled);
    bool same = !listed.isEmpty();
    // On this page with a song open, no key may have two enabled shortcuts.
    for (auto it = enabled.cbegin(); it != enabled.cend(); ++it) {
        if (it.value() > 1) {
            std::cerr << "shortcuts page: " << it.value() << " enabled shortcuts share "
                      << it.key().toStdString() << " (ambiguous)\n";
            same = false;
        }
    }
    for (const QString &sequence : found) {
        if (!listed.contains(sequence)) {
            std::cerr << "shortcuts page: the shortcut " << sequence.toStdString()
                      << " is not listed\n";
            same = false;
        }
    }
    for (const QString &sequence : listed) {
        if (!found.contains(sequence)) {
            std::cerr << "shortcuts page: the listed " << sequence.toStdString()
                      << " is no shortcut of the window\n";
            same = false;
        }
    }
    if (!same || !close_with_esc()) {
        return false;
    }
    window->contentItem()->forceActiveFocus();
    // The offscreen platform maps no keyboard layout, so the "?" key comes
    // without the Shift a real layout needs for it; desktop key mappers
    // offer the shifted symbol without Shift to the shortcut matching.
    send_key(window, Qt::Key_Question, Qt::ControlModifier);
    if (!expect_open("Ctrl+?") || !close_with_esc()) {
        return false;
    }
    if (!trigger_action(root, "shortcutsAction") || !expect_open("the main menu entry")
        || !close_with_esc()) {
        return false;
    }
    // Ctrl+R opens the repair page from the editor (UI_SPEC 4.2, plan 8.6).
    QObject *const doc = root->property("songDocument").value<QObject *>();
    if (doc != nullptr && doc->property("canRepair").toBool()) {
        window->contentItem()->forceActiveFocus();
        send_key(window, Qt::Key_R, Qt::ControlModifier);
        pump_events(300);
        if (current_name() != QStringLiteral("repairPage")) {
            std::cerr << "shortcuts page: Ctrl+R did not open the repair page (current page \""
                      << current_name().toStdString() << "\")\n";
            return false;
        }
        QMetaObject::invokeMethod(pageStack, "pop", Q_ARG(QVariant, QVariant()));
        pump_events(200);
    }
    // Back on the editor, the closed pages must leave no shortcut enabled
    // that clashes with the editor's own.
    {
        QHash<QString, int> after;
        app_shortcut_sequences(root, &after);
        for (auto it = after.cbegin(); it != after.cend(); ++it) {
            if (it.value() > 1) {
                std::cerr << "shortcuts page: after closing the pages " << it.value()
                          << " enabled shortcuts share " << it.key().toStdString()
                          << " (ambiguous)\n";
                return false;
            }
        }
    }
    std::cout << "shortcuts page: ok (" << listed.size() << " shortcuts)" << std::endl;
    return true;
}

// check_play_pin_export checks the keys and the menu entry of round R-09:
// Shift+P plays the selected notes and does nothing without a selection,
// A on the repair page pins the current line's start at the playhead, and
// the main menu's Export Anchors opens the window's export dialog over the
// editor. Prints "play, pin, export: ok", with "skipped" parts for a song
// without audio or repair.
bool check_play_pin_export(QObject *root) {
    auto *const window = qobject_cast<QQuickWindow *>(root);
    QObject *const pageStack = root->property("pageStack").value<QObject *>();
    QObject *const doc = root->property("songDocument").value<QObject *>();
    QObject *const player = root->property("player").value<QObject *>();
    QObject *const repair = root->property("repair").value<QObject *>();
    QObject *const dialog = root->findChild<QObject *>(QStringLiteral("exportAnchorsDialog"));
    if (window == nullptr || pageStack == nullptr || doc == nullptr || player == nullptr
        || repair == nullptr || dialog == nullptr) {
        std::cerr << "play, pin, export: an object is missing (window, pageStack, "
                     "songDocument, player, repair or exportAnchorsDialog)\n";
        return false;
    }
    auto current_name = [&]() {
        QObject *const page = pageStack->property("currentItem").value<QObject *>();
        return page != nullptr ? page->objectName() : QString();
    };
    QString parts;
    // One click on Play right after the playhead moved, before any
    // playback loaded the audio, starts the playback; a second click
    // pauses it (the first click once only loaded the audio).
    auto *const playButton = root->findChild<QQuickItem *>(QStringLiteral("playButton"));
    if (playButton == nullptr) {
        std::cerr << "play, pin, export: the Play button is missing\n";
        return false;
    }
    if (doc->property("canPlay").toBool()) {
        QMetaObject::invokeMethod(player, "seekMs", Q_ARG(double, 1000.0));
        pump_events(100);
        const QPointF center =
            playButton->mapToScene(QPointF(playButton->width() / 2, playButton->height() / 2));
        auto click = [&](ulong at) {
            send_mouse(window, center, QEvent::MouseButtonPress, Qt::LeftButton, Qt::LeftButton, at);
            send_mouse(window, center, QEvent::MouseButtonRelease, Qt::NoButton, Qt::LeftButton,
                       at + 50);
        };
        click(5000);
        double moved = 0.0;
        for (int waited = 0; waited < 3000; waited += 50) {
            pump_events(50);
            moved = player->property("positionMs").toDouble() - 1000.0;
            if (player->property("playing").toBool() && moved > 100.0) {
                break;
            }
        }
        const double duration = player->property("durationMs").toDouble();
        if (!player->property("playing").toBool() || moved <= 100.0) {
            if (duration <= 0.0 && !player->property("playing").toBool()) {
                parts += QStringLiteral("first Play skipped (the audio does not play), ");
            } else {
                std::cerr << "play, pin, export: one click on Play after moving the playhead "
                             "did not play (playing "
                          << player->property("playing").toBool() << ", moved " << moved
                          << " ms)\n";
                return false;
            }
        } else {
            click(9000);
            pump_events(200);
            if (player->property("playing").toBool()) {
                std::cerr << "play, pin, export: the second click on Play did not pause\n";
                return false;
            }
            parts += QStringLiteral("first Play ok, ");
        }
    }
    // Shift+P: nothing without a selection, the selection's span with one.
    if (doc->property("canPlay").toBool()) {
        QMetaObject::invokeMethod(player, "pause");
        QMetaObject::invokeMethod(doc, "goToLine", Q_ARG(int, 0));
        QMetaObject::invokeMethod(doc, "clearSelection");
        pump_events(100);
        window->contentItem()->forceActiveFocus();
        send_key(window, Qt::Key_P, Qt::ShiftModifier);
        pump_events(200);
        if (player->property("playing").toBool()) {
            std::cerr << "play, pin, export: Shift+P played without a selection\n";
            return false;
        }
        send_key(window, Qt::Key_Right, Qt::NoModifier);
        pump_events(100);
        if (!doc->property("canPlaySelection").toBool()) {
            std::cerr << "play, pin, export: Right selected no note\n";
            return false;
        }
        const double start = doc->property("selectionStartMs").toDouble();
        const double end = doc->property("selectionEndMs").toDouble();
        send_key(window, Qt::Key_P, Qt::ShiftModifier);
        pump_events(300);
        const bool playing = player->property("playing").toBool();
        const double position = player->property("positionMs").toDouble();
        const double duration = player->property("durationMs").toDouble();
        QMetaObject::invokeMethod(player, "pause");
        QMetaObject::invokeMethod(doc, "clearSelection");
        pump_events(100);
        // The padded span: 300 ms before the first start (not below 0) to
        // 300 ms after the last end, plus the 300 ms the events took. An
        // audio file that does not decode (no duration) cannot play.
        if (!playing && duration <= 0.0) {
            parts += QStringLiteral("Shift+P skipped (the audio does not play)");
        } else if (!playing || position < std::max(0.0, start - 350.0) || position > end + 700.0) {
            std::cerr << "play, pin, export: Shift+P on the span " << start << " - " << end
                      << " ms left the player " << (playing ? "playing" : "stopped") << " at "
                      << position << " ms\n";
            return false;
        } else {
            parts += QStringLiteral("Shift+P ok");
        }
    } else {
        parts += QStringLiteral("Shift+P skipped (no audio)");
    }
    // A on the repair page in the anchor mode.
    if (doc->property("canRepair").toBool()) {
        QMetaObject::invokeMethod(doc, "goToLine", Q_ARG(int, 0));
        if (!invoke_root_function(root, "showRepairPage")) {
            return false;
        }
        pump_events(300);
        if (current_name() != QStringLiteral("repairPage")) {
            std::cerr << "play, pin, export: the repair page did not open\n";
            return false;
        }
        QMetaObject::invokeMethod(repair, "setMode", Q_ARG(int, 0));
        const double target = std::max(0.0, doc->property("currentLineStartMs").toDouble() + 500.0);
        QMetaObject::invokeMethod(player, "seekMs", Q_ARG(double, target));
        pump_events(100);
        const double pinned = player->property("positionMs").toDouble();
        const int before = repair->property("anchors").toList().size();
        window->contentItem()->forceActiveFocus();
        send_key(window, Qt::Key_A, Qt::NoModifier);
        pump_events(200);
        const QVariantList anchors = repair->property("anchors").toList();
        int found = -1;
        for (int index = 0; index < anchors.size(); ++index) {
            if (std::abs(anchors[index].toMap().value(QStringLiteral("target")).toDouble() - pinned)
                < 1.0) {
                found = index;
            }
        }
        if (found < 0) {
            std::cerr << "play, pin, export: A pinned no anchor at " << pinned << " ms ("
                      << before << " anchors before, " << anchors.size() << " after)\n";
            return false;
        }
        if (anchors.size() > before) {
            QMetaObject::invokeMethod(repair, "removeAnchor", Q_ARG(int, found));
        }
        QMetaObject::invokeMethod(pageStack, "pop", Q_ARG(QVariant, QVariant()));
        pump_events(200);
        parts += QStringLiteral(", A ok");
    } else {
        parts += QStringLiteral(", A skipped (no repair)");
    }
    // The main menu's Export Anchors over the editor.
    if (doc->property("canExportAnchors").toBool()) {
        if (!trigger_action(root, "exportAnchorsAction")) {
            return false;
        }
        pump_events(300);
        const bool opened = dialog->property("opened").toBool();
        const QString page = current_name();
        QMetaObject::invokeMethod(dialog, "close");
        pump_events(300);
        if (!opened || page == QStringLiteral("repairPage")) {
            std::cerr << "play, pin, export: the menu's Export Anchors "
                      << (opened ? "left the editor" : "opened no dialog") << "\n";
            return false;
        }
        parts += QStringLiteral(", export ok");
    } else {
        parts += QStringLiteral(", export skipped");
    }
    std::cout << "play, pin, export: " << parts.toStdString() << std::endl;
    return true;
}

// check_page_keys checks that the editor's keys act on the editor and on
// the repair page only: Space on the New song page (where Space taps) must
// not start the playback of the song open beneath it, while Space on the
// editor and on the repair page plays and Space on the tap-along page
// reaches its tap session. Prints "page keys: new song page ok, editor
// ok, repair ok, tap-along ok", or "page keys: skipped" for a song whose
// audio does not play.
bool check_page_keys(QObject *root) {
    auto *const window = qobject_cast<QQuickWindow *>(root);
    QObject *const pageStack = root->property("pageStack").value<QObject *>();
    QObject *const doc = root->property("songDocument").value<QObject *>();
    QObject *const player = root->property("player").value<QObject *>();
    if (window == nullptr || pageStack == nullptr || doc == nullptr || player == nullptr) {
        std::cerr << "page keys: an object is missing (window, pageStack, songDocument or player)\n";
        return false;
    }
    if (!doc->property("canPlay").toBool() || player->property("durationMs").toDouble() <= 0.0) {
        std::cout << "page keys: skipped (the audio does not play)" << std::endl;
        return true;
    }
    auto space_plays = [&]() {
        QMetaObject::invokeMethod(player, "pause");
        QMetaObject::invokeMethod(player, "seekMs", Q_ARG(double, 500.0));
        pump_events(100);
        send_key(window, Qt::Key_Space, Qt::NoModifier);
        pump_events(300);
        const bool playing = player->property("playing").toBool();
        QMetaObject::invokeMethod(player, "pause");
        pump_events(100);
        return playing;
    };
    if (!QMetaObject::invokeMethod(root, "openNewSongPage", Q_ARG(QVariant, QVariant()))) {
        std::cerr << "page keys: the New song page did not open\n";
        return false;
    }
    pump_events(300);
    const bool new_song_played = space_plays();
    invoke_root_function(root, "closeNewSongPage");
    pump_events(300);
    if (new_song_played) {
        std::cerr << "page keys: Space on the New song page played the song beneath it\n";
        return false;
    }
    window->contentItem()->forceActiveFocus();
    if (!space_plays()) {
        std::cerr << "page keys: Space on the editor did not play\n";
        return false;
    }
    if (!invoke_root_function(root, "showRepairPage")) {
        return false;
    }
    pump_events(300);
    window->contentItem()->forceActiveFocus();
    const bool repair_played = space_plays();
    QMetaObject::invokeMethod(pageStack, "pop", Q_ARG(QVariant, QVariant()));
    pump_events(300);
    if (!repair_played) {
        std::cerr << "page keys: Space on the repair page did not play\n";
        return false;
    }
    // The tap-along page, opened over the repair page as its Tap-along
    // does: Space starts the session (it leaves the ready state) instead of
    // reaching the editor's playback key.
    QObject *const tapSession = root->property("tapSession").value<QObject *>();
    if (tapSession == nullptr) {
        std::cerr << "page keys: the tap session is missing\n";
        return false;
    }
    if (!invoke_root_function(root, "showRepairPage")) {
        return false;
    }
    pump_events(300);
    QMetaObject::invokeMethod(root, "showTapAlongPage", Q_ARG(int, 0), Q_ARG(int, 0));
    pump_events(300);
    const int readyState = tapSession->property("state").toInt();
    send_key(window, Qt::Key_Space, Qt::NoModifier);
    pump_events(300);
    const int stateAfter = tapSession->property("state").toInt();
    QMetaObject::invokeMethod(tapSession, "stop");
    QMetaObject::invokeMethod(player, "pause");
    invoke_root_function(root, "closeTapAlongPage");
    pump_events(200);
    QMetaObject::invokeMethod(pageStack, "pop", Q_ARG(QVariant, QVariant()));
    pump_events(300);
    if (stateAfter == readyState) {
        std::cerr << "page keys: Space on the tap-along page did not reach the tap session"
                     " (state "
                  << stateAfter << ")\n";
        return false;
    }
    std::cout << "page keys: new song page ok, editor ok, repair ok, tap-along ok" << std::endl;
    return true;
}

// check_create_guard checks that the New song page cannot be left while
// Create song writes the folder (user decision 2026-12-22, "Block while
// writing"): with `creating` set, the toolbar's Cancel is disabled, Esc and
// the cancel request keep the page, and closing the window is refused.
// Prints "create guard: cancel off, esc kept, request kept, close refused".
bool check_create_guard(QObject *root) {
    auto *const window = qobject_cast<QQuickWindow *>(root);
    QObject *const pageStack = root->property("pageStack").value<QObject *>();
    QObject *const newSong = root->property("newSong").value<QObject *>();
    if (window == nullptr || pageStack == nullptr || newSong == nullptr) {
        std::cerr << "create guard: an object is missing (window, pageStack or newSong)\n";
        return false;
    }
    if (!QMetaObject::invokeMethod(root, "openNewSongPage", Q_ARG(QVariant, QVariant()))) {
        std::cerr << "create guard: the New song page did not open\n";
        return false;
    }
    pump_events(300);
    QObject *const page = pageStack->property("currentItem").value<QObject *>();
    auto shown = [&]() {
        return pageStack->property("currentItem").value<QObject *>() == page;
    };
    auto *const cancel = root->findChild<QQuickItem *>(QStringLiteral("newSongCancelButton"));
    if (page == nullptr || cancel == nullptr) {
        std::cerr << "create guard: the page or its Cancel button is missing\n";
        return false;
    }
    newSong->setProperty("creating", true);
    pump_events(100);
    const bool cancelOn = cancel->isEnabled();
    window->contentItem()->forceActiveFocus();
    send_key(window, Qt::Key_Escape, Qt::NoModifier);
    pump_events(200);
    const bool escKept = shown();
    QMetaObject::invokeMethod(root, "requestNewSongCancel", Q_ARG(QVariant, QVariant()));
    pump_events(200);
    const bool requestKept = shown();
    window->close();
    pump_events(200);
    const bool closeRefused = window->isVisible() && shown();
    newSong->setProperty("creating", false);
    pump_events(100);
    if (shown()) {
        invoke_root_function(root, "closeNewSongPage");
        pump_events(300);
    }
    if (cancelOn || !escKept || !requestKept || !closeRefused) {
        std::cerr << "create guard: while writing, Cancel " << (cancelOn ? "on" : "off")
                  << ", Esc " << (escKept ? "kept" : "left") << " the page, the request "
                  << (requestKept ? "kept" : "left") << " it, closing "
                  << (closeRefused ? "refused" : "went through") << "\n";
        return false;
    }
    std::cout << "create guard: cancel off, esc kept, request kept, close refused" << std::endl;
    return true;
}

// Checks the Settings page (UI_SPEC 4.10, task P8-03): Ctrl+, and the main
// menu's Settings open it and Esc closes it; a spin box step, a switch and
// Shift+A change the remembered values; the main menu's Follow Playhead and
// the page's switch show one value; Esc closes the Restore defaults dialog
// before the page; Restore defaults resets the values.
bool check_settings_page(QObject *root) {
    auto *const window = qobject_cast<QQuickWindow *>(root);
    QObject *const pageStack = root->property("pageStack").value<QObject *>();
    QObject *const doc = root->property("songDocument").value<QObject *>();
    if (window == nullptr || pageStack == nullptr || doc == nullptr) {
        std::cerr << "settings page: the window, its page stack or the document is missing\n";
        return false;
    }
    auto current_name = [&]() {
        QObject *const page = pageStack->property("currentItem").value<QObject *>();
        return page != nullptr ? page->objectName() : QString();
    };
    auto value = [&](const char *key) {
        return doc->property("settingValues").toMap().value(QString::fromLatin1(key));
    };
    auto expect_page = [&](const char *how, bool open) {
        pump_events(200);
        if ((current_name() == QStringLiteral("settingsPage")) != open) {
            std::cerr << "settings page: " << how << (open ? " did not open it" : " did not close it")
                      << " (current page \"" << current_name().toStdString() << "\")\n";
            return false;
        }
        return true;
    };
    auto click_item = [&](QQuickItem *item, ulong at) {
        const QPointF center = item->mapToScene(QPointF(item->width() / 2, item->height() / 2));
        send_mouse(window, center, QEvent::MouseButtonPress, Qt::LeftButton, Qt::LeftButton, at);
        send_mouse(window, center, QEvent::MouseButtonRelease, Qt::NoButton, Qt::LeftButton, at + 50);
        pump_events(150);
    };
    window->contentItem()->forceActiveFocus();
    send_key(window, Qt::Key_Comma, Qt::ControlModifier);
    if (!expect_page("Ctrl+,", true)) {
        return false;
    }
    send_key(window, Qt::Key_Escape, Qt::NoModifier);
    if (!expect_page("Esc", false)) {
        return false;
    }
    if (!trigger_action(root, "settingsAction") || !expect_page("the menu's Settings", true)) {
        return false;
    }
    QObject *const page = pageStack->property("currentItem").value<QObject *>();
    // A spin box step changes the line padding by 0.1 s.
    auto *const padding = page->findChild<QQuickItem *>(QStringLiteral("setting_line_padding_s"));
    auto *const autoplay = page->findChild<QQuickItem *>(QStringLiteral("setting_autoplay"));
    auto *const follow = page->findChild<QQuickItem *>(QStringLiteral("setting_follow_playhead"));
    auto *const restore = page->findChild<QQuickItem *>(QStringLiteral("restoreDefaultsButton"));
    QObject *const restoreDialog = page->findChild<QObject *>(QStringLiteral("restoreDefaultsDialog"));
    if (padding == nullptr || autoplay == nullptr || follow == nullptr || restore == nullptr
        || restoreDialog == nullptr) {
        std::cerr << "settings page: a control is missing (line padding, autoplay, follow, "
                     "restore defaults or its dialog)\n";
        return false;
    }
    const double paddingBefore = value("line_padding_s").toDouble();
    padding->forceActiveFocus();
    send_key(window, Qt::Key_Up, Qt::NoModifier);
    pump_events(100);
    const double paddingAfter = value("line_padding_s").toDouble();
    if (std::abs(paddingAfter - paddingBefore - 0.1) > 1e-6) {
        std::cerr << "settings page: Up in the line padding changed it from " << paddingBefore
                  << " to " << paddingAfter << " s\n";
        return false;
    }
    // The autoplay switch and Shift+A share one value.
    const bool autoplayBefore = value("autoplay").toBool();
    click_item(autoplay, 20000);
    if (value("autoplay").toBool() == autoplayBefore) {
        std::cerr << "settings page: the autoplay switch did not change the setting\n";
        return false;
    }
    // Follow Playhead: the menu entry and the switch show one value.
    const bool followBefore = value("follow_playhead").toBool();
    if (!trigger_action(root, "followPlayheadAction")) {
        return false;
    }
    pump_events(100);
    if (value("follow_playhead").toBool() == followBefore
        || follow->property("checked").toBool() == followBefore) {
        std::cerr << "settings page: the menu's Follow Playhead did not switch the setting "
                     "and the page's switch\n";
        return false;
    }
    // Esc closes the Restore defaults dialog first, then the page.
    click_item(restore, 21000);
    pump_events(200);
    if (!restoreDialog->property("visible").toBool()) {
        std::cerr << "settings page: Restore defaults opened no dialog\n";
        return false;
    }
    send_key(window, Qt::Key_Escape, Qt::NoModifier);
    pump_events(300);
    if (restoreDialog->property("visible").toBool() || current_name() != QStringLiteral("settingsPage")) {
        std::cerr << "settings page: Esc did not close only the Restore defaults dialog\n";
        return false;
    }
    QMetaObject::invokeMethod(doc, "restoreDefaultSettings");
    pump_events(100);
    if (std::abs(value("line_padding_s").toDouble() - 0.3) > 1e-6 || value("autoplay").toBool()
        || value("follow_playhead").toBool() || follow->property("checked").toBool()) {
        std::cerr << "settings page: Restore defaults left a changed value\n";
        return false;
    }
    window->contentItem()->forceActiveFocus();
    send_key(window, Qt::Key_Escape, Qt::NoModifier);
    if (!expect_page("Esc", false)) {
        return false;
    }
    // Shift+A in the editor switches the remembered autoplay.
    window->contentItem()->forceActiveFocus();
    send_key(window, Qt::Key_A, Qt::ShiftModifier);
    pump_events(100);
    const bool shiftA = value("autoplay").toBool();
    send_key(window, Qt::Key_A, Qt::ShiftModifier);
    pump_events(100);
    QObject *const player = root->property("player").value<QObject *>();
    if (player != nullptr) {
        QMetaObject::invokeMethod(player, "pause");
    }
    if (!shiftA || value("autoplay").toBool()) {
        std::cerr << "settings page: Shift+A did not switch the remembered autoplay\n";
        return false;
    }
    std::cout << "settings page: Ctrl+, ok, menu ok, Esc ok, padding ok, autoplay ok, "
                 "follow ok, restore ok, Shift+A ok"
              << std::endl;
    return true;
}

// Checks Follow Playhead (UI_SPEC 3.4, task P8-03): while it is on and the
// audio plays, the sheet scrolls with the playhead a third into the content
// width at an unchanged zoom, and a press in the ruler holds the scroll.
bool check_follow_playhead(QObject *root) {
    auto *const window = qobject_cast<QQuickWindow *>(root);
    QObject *const doc = root->property("songDocument").value<QObject *>();
    QObject *const player = root->property("player").value<QObject *>();
    auto *const sheet = root->findChild<QQuickItem *>(QStringLiteral("sheetBackground"));
    if (window == nullptr || doc == nullptr || player == nullptr || sheet == nullptr) {
        std::cerr << "follow playhead: an object is missing (window, songDocument, player or "
                     "sheetBackground)\n";
        return false;
    }
    if (!doc->property("canPlay").toBool()) {
        std::cout << "follow playhead: skipped (no audio)" << std::endl;
        return true;
    }
    const double bpm = doc->property("bpm").toDouble();
    const double gapMs = doc->property("gapMs").toDouble();
    auto playhead_x = [&]() {
        const double beat = (player->property("positionMs").toDouble() - gapMs) * bpm / 15000.0;
        return (beat - sheet->property("startBeat").toDouble()) * sheet->property("pxPerBeat").toDouble();
    };
    const double content = sheet->width() - sheet->property("gutterWidth").toDouble();
    if (!trigger_action(root, "followPlayheadAction")) {
        return false;
    }
    pump_events(100);
    // A start well inside the song, so the bounds do not stop the scroll.
    const double duration = player->property("durationMs").toDouble();
    const double start = duration > 0.0 ? std::min(20000.0, duration / 3.0) : 20000.0;
    QMetaObject::invokeMethod(player, "seekMs", Q_ARG(double, start));
    pump_events(100);
    QMetaObject::invokeMethod(player, "play");
    for (int waited = 0; waited < 3000 && !player->property("playing").toBool(); waited += 50) {
        pump_events(50);
    }
    if (!player->property("playing").toBool()) {
        trigger_action(root, "followPlayheadAction");
        if (duration <= 0.0) {
            std::cout << "follow playhead: skipped (the audio does not play)" << std::endl;
            return true;
        }
        std::cerr << "follow playhead: the audio did not play\n";
        return false;
    }
    pump_events(300);
    const double zoom = sheet->property("pxPerBeat").toDouble();
    const double startBeat = sheet->property("startBeat").toDouble();
    double worst = 0.0;
    for (int frame = 0; frame < 15; ++frame) {
        pump_events(100);
        worst = std::max(worst, std::abs(playhead_x() - content / 3.0));
    }
    const double scrolled = sheet->property("startBeat").toDouble() - startBeat;
    const double zoomAfter = sheet->property("pxPerBeat").toDouble();
    // A press in the ruler holds the scroll while the audio plays on.
    const QPointF press = sheet->mapToScene(QPointF(sheet->property("gutterWidth").toDouble()
                                                        + content * 2.0 / 3.0,
                                                    sheet->property("rulerHeight").toDouble() / 2.0));
    send_mouse(window, press, QEvent::MouseButtonPress, Qt::LeftButton, Qt::LeftButton, 30000);
    pump_events(100);
    const double held = sheet->property("startBeat").toDouble();
    pump_events(500);
    const double heldAfter = sheet->property("startBeat").toDouble();
    send_mouse(window, press, QEvent::MouseButtonRelease, Qt::NoButton, Qt::LeftButton, 30650);
    pump_events(100);
    QMetaObject::invokeMethod(player, "pause");
    trigger_action(root, "followPlayheadAction");
    pump_events(100);
    const bool off = !doc->property("settingValues").toMap().value(QStringLiteral("follow_playhead")).toBool();
    // One frame of drift between the position read and the scroll: up to
    // two beats at the zoom.
    if (scrolled <= 0.0 || worst > 2.0 * zoom || std::abs(zoomAfter - zoom) > 1e-6
        || std::abs(heldAfter - held) > 1e-6 || !off) {
        std::cerr << "follow playhead: scrolled " << scrolled << " beats, playhead off the third by "
                  << worst << " px, zoom " << zoom << " -> " << zoomAfter << ", held " << held
                  << " -> " << heldAfter << ", switched off " << off << "\n";
        return false;
    }
    std::cout << "follow playhead: scrolled " << scrolled << " beats, playhead within " << worst
              << " px of the third, zoom kept, a ruler press holds" << std::endl;
    return true;
}

// The toolbar controls the start screen hides and the editor shows (UI_SPEC
// 4.1, 4.3), by object name.
constexpr const char *kSongOnlyControls[] = {"playLineButton", "loopButton", "trackLabel",
                                             "trackCombo", "speedLabel", "speedCombo"};

// Checks that every named control is shown (or hidden) as wanted.
bool check_visible(QObject *root, std::initializer_list<const char *> names, bool wanted,
                   const char *screen) {
    for (const char *name : names) {
        QObject *const item = root->findChild<QObject *>(QLatin1String(name));
        if (item == nullptr) {
            std::cerr << "self-test failed: the control " << name << " was not found\n";
            return false;
        }
        if (item->property("visible").toBool() != wanted) {
            std::cerr << "self-test failed: the " << screen << " " << (wanted ? "hides" : "shows")
                      << " " << name << "\n";
            return false;
        }
    }
    return true;
}

bool check_song_only_controls(QObject *root, bool wanted, const char *screen) {
    for (const char *name : kSongOnlyControls) {
        if (!check_visible(root, {name}, wanted, screen)) {
            return false;
        }
    }
    return true;
}

// check_waveform_track drives the editor toolbar's Waveform combo (user
// decision 2026-12-15): a fixed track moves the waveform lane to that
// track's file and its label while the playing track stays, the choice is
// stored in the settings, and "Same as playback" makes the lane follow the
// playing track again. Songs without a #VOCALS file skip it.
bool check_waveform_track(QObject *root) {
    QObject *const doc = root->property("songDocument").value<QObject *>();
    QObject *const player = root->property("player").value<QObject *>();
    auto *const combo = root->findChild<QQuickItem *>(QStringLiteral("waveformCombo"));
    auto *const sheet = root->findChild<QQuickItem *>(QStringLiteral("sheetBackground"));
    if (doc == nullptr || player == nullptr || sheet == nullptr) {
        std::cerr << "waveform track: an object is missing (songDocument, player or "
                     "sheetBackground)\n";
        return false;
    }
    if (combo == nullptr || !combo->isVisible()) {
        std::cerr << "waveform track: the toolbar's Waveform combo is missing or hidden\n";
        return false;
    }
    if (!doc->property("hasVocals").toBool() || !doc->property("audioPresent").toBool()) {
        std::cout << "waveform track: skipped (no mix and vocals files)" << std::endl;
        return true;
    }
    auto path_of = [&](int track) {
        QString path;
        QMetaObject::invokeMethod(doc, "audioPath", Q_RETURN_ARG(QString, path),
                                  Q_ARG(int, track));
        return path;
    };
    auto choose = [&](int index) {
        combo->setProperty("currentIndex", index);
        QMetaObject::invokeMethod(combo, "activated", Q_ARG(int, index));
        pump_events(100);
    };
    const int playing = player->property("track").toInt();
    // A fixed track other than the playing one: the vocals, or the mix
    // while the vocals play.
    const int fixed = playing == 1 ? 0 : 1;
    const char *const names[] = {"Mix", "Vocals", "Instr."};
    choose(fixed + 1);
    const QString lane = sheet->property("audioPath").toString();
    if (lane != path_of(fixed) || player->property("track").toInt() != playing
        || sheet->property("trackName").toString() != QString::fromLatin1(names[fixed])) {
        std::cerr << "waveform track: choosing " << names[fixed] << " gave the lane "
                  << lane.toStdString() << " (" << sheet->property("trackName").toString().toStdString()
                  << ") with track " << player->property("track").toInt() << " playing\n";
        choose(0);
        return false;
    }
    const QVariantMap values = doc->property("settingValues").toMap();
    const QString stored = values.value(QStringLiteral("waveform_track")).toString();
    if (stored != (fixed == 0 ? QStringLiteral("mix") : QStringLiteral("vocals"))) {
        std::cerr << "waveform track: the setting holds " << stored.toStdString() << "\n";
        choose(0);
        return false;
    }
    choose(0);
    if (sheet->property("audioPath").toString() != path_of(playing)
        || doc->property("settingValues").toMap().value(QStringLiteral("waveform_track"))
               != QStringLiteral("playback")) {
        std::cerr << "waveform track: Same as playback left the lane at "
                  << sheet->property("audioPath").toString().toStdString() << "\n";
        return false;
    }
    std::cout << "waveform track: fixed ok, playback kept ok, stored ok, follow ok" << std::endl;
    return true;
}

// check_pitch_overlay drives the detected pitch overlay (round R-13): with
// the toolbar's pitch switch on, the waveform lane's track is detected with
// the "Detecting the pitch" badge showing (or comes from the cache), then
// the curve draws over the current line; the overlay takes no mouse
// buttons, so the notes under it stay editable; the switch off hides the
// curve (also on the repair sheet, when it exists) and stores the setting,
// on shows it again without a new detection.
bool check_pitch_overlay(QObject *root) {
    QObject *const doc = root->property("songDocument").value<QObject *>();
    auto *const button = root->findChild<QQuickItem *>(QStringLiteral("pitchButton"));
    auto *const overlay = root->findChild<QQuickItem *>(QStringLiteral("pitchOverlay"));
    auto *const badge = root->findChild<QQuickItem *>(QStringLiteral("pitchDetecting"));
    if (doc == nullptr || button == nullptr || overlay == nullptr || badge == nullptr) {
        std::cerr << "pitch overlay: an object is missing (songDocument, pitchButton, "
                     "pitchOverlay or pitchDetecting)\n";
        return false;
    }
    if (!button->isVisible() || !button->property("checked").toBool()) {
        std::cerr << "pitch overlay: the pitch switch is hidden or not on by default\n";
        return false;
    }
    auto *const sheet = root->findChild<QQuickItem *>(QStringLiteral("sheetBackground"));
    if (overlay->property("audioPath").toString().isEmpty() || sheet == nullptr) {
        std::cout << "pitch overlay: skipped (no audio)" << std::endl;
        return true;
    }
    QMetaObject::invokeMethod(doc, "goToLine", Q_ARG(int, 1));
    bool badge_seen = false;
    for (int waited = 0; waited < 600000 && overlay->property("detecting").toBool();
         waited += 50) {
        if (badge->isVisible()) {
            badge_seen = true;
        }
        pump_events(50);
    }
    if (!overlay->property("pitchReady").toBool()) {
        // A file that does not decode fails the waveform too: "No audio".
        if (overlay->property("detecting").toBool()
            || sheet->property("laneStatus").toInt() != 0) {
            std::cerr << "pitch overlay: the detection did not finish within 600 s or failed "
                         "on readable audio\n";
            return false;
        }
        std::cout << "pitch overlay: skipped (the audio does not decode)" << std::endl;
        return true;
    }
    if (badge->isVisible()) {
        std::cerr << "pitch overlay: the badge stays after the detection\n";
        return false;
    }
    pump_events(100);
    int segments = 0;
    QMetaObject::invokeMethod(overlay, "segmentCount", Q_RETURN_ARG(int, segments));
    if (segments <= 0) {
        std::cerr << "pitch overlay: no curve over the current line\n";
        return false;
    }
    if (overlay->acceptedMouseButtons() != Qt::NoButton || overlay->parentItem() == nullptr
        || overlay->parentItem()->z() <= 0.0) {
        std::cerr << "pitch overlay: the overlay takes mouse buttons or sits under the notes\n";
        return false;
    }
    auto toggle = [&](bool on) {
        button->setProperty("checked", on);
        QMetaObject::invokeMethod(button, "toggled");
        pump_events(100);
    };
    toggle(false);
    int hidden = -1;
    QMetaObject::invokeMethod(overlay, "segmentCount", Q_RETURN_ARG(int, hidden));
    const QVariant stored = doc->property("settingValues").toMap().value(QStringLiteral("show_pitch"));
    auto *const repairOverlay =
        root->findChild<QQuickItem *>(QStringLiteral("repairPitchOverlay"));
    if (repairOverlay != nullptr && repairOverlay->property("showPitch").toBool()) {
        std::cerr << "pitch overlay: the repair sheet does not follow the switch\n";
        toggle(true);
        return false;
    }
    if (hidden != 0 || overlay->property("pitchReady").toBool() || stored.toBool()) {
        std::cerr << "pitch overlay: the switch off left " << hidden << " segments, stored "
                  << stored.toString().toStdString() << "\n";
        toggle(true);
        return false;
    }
    toggle(true);
    if (!overlay->property("pitchReady").toBool() || overlay->property("detecting").toBool()
        || !doc->property("settingValues").toMap().value(QStringLiteral("show_pitch")).toBool()) {
        std::cerr << "pitch overlay: the switch on did not bring the curve back at once\n";
        return false;
    }
    std::cout << "pitch overlay: detected ok (badge " << (badge_seen ? "seen" : "cached")
              << "), curve ok (" << segments << " segments), clicks pass ok, switch ok"
              << std::endl;
    return true;
}

// Checks the Song properties page (UI_SPEC 4.9, task P8-02): the toolbar
// button opens it, the form shows the song's tags, a finished edit sets the
// tag as one undo step, a #BPM change asks first and Cancel keeps the
// tempo, the checks list shows every check, a check with a line jumps to
// that line in the editor, the Upgrade button opens the upgrade dialog
// whose Upgrade applies the plan as one undo step (task P8-01), Esc
// returns to the editor, and the document computes the page's view only
// while the page is shown.
bool check_properties_page(QObject *root) {
    auto *const window = qobject_cast<QQuickWindow *>(root);
    QObject *const pageStack = root->property("pageStack").value<QObject *>();
    QObject *const doc = root->property("songDocument").value<QObject *>();
    auto *const button = root->findChild<QObject *>(QStringLiteral("songPropertiesButton"));
    if (window == nullptr || pageStack == nullptr || doc == nullptr || button == nullptr) {
        std::cerr << "song properties: the window, its page stack, the document or the "
                     "toolbar button is missing\n";
        return false;
    }
    auto current_name = [&]() {
        QObject *const page = pageStack->property("currentItem").value<QObject *>();
        return page != nullptr ? page->objectName() : QString();
    };
    auto view = [&]() {
        return QJsonDocument::fromJson(doc->property("propertiesJson").toString().toUtf8())
            .object();
    };
    auto tag = [&](const char *name) {
        return view()
            .value(QStringLiteral("values"))
            .toObject()
            .value(QLatin1String(name))
            .toString();
    };
    auto finish_edit = [&](QObject *field, const QString &text) {
        field->setProperty("text", text);
        QMetaObject::invokeMethod(field, "editingFinished");
        pump_events(200);
    };
    QMetaObject::invokeMethod(button, "click");
    pump_events(300);
    if (current_name() != QStringLiteral("songPropertiesPage")) {
        std::cerr << "song properties: the toolbar button did not open the page (current page \""
                  << current_name().toStdString() << "\")\n";
        return false;
    }
    QObject *const page = pageStack->property("currentItem").value<QObject *>();
    QObject *const title = page->findChild<QObject *>(QStringLiteral("tag_TITLE"));
    QObject *const genre = page->findChild<QObject *>(QStringLiteral("tag_GENRE"));
    QObject *const bpm = page->findChild<QObject *>(QStringLiteral("tag_BPM"));
    QObject *const bpmDialog = page->findChild<QObject *>(QStringLiteral("bpmDialog"));
    QObject *const checksList = page->findChild<QObject *>(QStringLiteral("checksList"));
    if (title == nullptr || genre == nullptr || bpm == nullptr || bpmDialog == nullptr
        || checksList == nullptr) {
        std::cerr << "song properties: a form field, the tempo question or the checks list is "
                     "missing\n";
        return false;
    }
    if (view().isEmpty()
        || title->property("text").toString() != doc->property("title").toString()) {
        std::cerr << "song properties: the form does not show the song's #TITLE\n";
        return false;
    }
    // A finished edit sets the tag as one undo step; undo restores it.
    const QString genreBefore = tag("GENRE");
    const int stepsBefore = doc->property("unsavedSteps").toInt();
    finish_edit(genre, QStringLiteral("Self-test genre"));
    if (tag("GENRE") != QStringLiteral("Self-test genre")
        || doc->property("unsavedSteps").toInt() != stepsBefore + 1
        || genre->property("text").toString() != QStringLiteral("Self-test genre")) {
        std::cerr << "song properties: the #GENRE edit was not applied as one undo step\n";
        return false;
    }
    QMetaObject::invokeMethod(doc, "undo");
    pump_events(200);
    if (tag("GENRE") != genreBefore || genre->property("text").toString() != genreBefore) {
        std::cerr << "song properties: undo did not restore #GENRE in the form\n";
        return false;
    }
    // A #BPM change asks first; Cancel keeps the tempo and the field.
    const QString bpmBefore = tag("BPM");
    finish_edit(bpm, QStringLiteral("123"));
    if (!bpmDialog->property("visible").toBool()) {
        std::cerr << "song properties: the #BPM change did not ask about the note times\n";
        return false;
    }
    QMetaObject::invokeMethod(bpmDialog, "close");
    pump_events(500);
    if (tag("BPM") != bpmBefore || bpm->property("text").toString() != bpmBefore
        || doc->property("unsavedSteps").toInt() != stepsBefore) {
        std::cerr << "song properties: Cancel on the tempo question changed #BPM\n";
        return false;
    }
    // The checks list shows every check; one with a line jumps there.
    const QJsonArray checks = view().value(QStringLiteral("checks")).toArray();
    if (checksList->property("count").toInt() != checks.size()) {
        std::cerr << "song properties: the checks list shows "
                  << checksList->property("count").toInt() << " of " << checks.size()
                  << " checks\n";
        return false;
    }
    int jumpLine = -1;
    for (const auto &check : checks) {
        jumpLine = check.toObject().value(QStringLiteral("line")).toInt();
        if (jumpLine >= 0) {
            break;
        }
    }
    const int lineBefore = doc->property("currentLine").toInt();
    QString jump = QStringLiteral("no line");
    if (jumpLine >= 0) {
        QMetaObject::invokeMethod(page, "goToCheck", Q_ARG(int, jumpLine));
        pump_events(300);
        if (current_name() == QStringLiteral("songPropertiesPage")
            || doc->property("currentLine").toInt() != jumpLine) {
            std::cerr << "song properties: the check of line " << jumpLine + 1
                      << " did not jump there in the editor\n";
            return false;
        }
        QMetaObject::invokeMethod(doc, "goToLine", Q_ARG(int, lineBefore));
        QMetaObject::invokeMethod(button, "click");
        pump_events(300);
        jump = QStringLiteral("jump ok");
    }
    // The Upgrade button opens the dialog; its Upgrade applies the plan as
    // one undo step, after which nothing is left to upgrade; undo restores.
    QObject *const upgradeButton = page->findChild<QObject *>(QStringLiteral("upgradeButton"));
    QObject *const upgradeDialog = page->findChild<QObject *>(QStringLiteral("upgradeDialog"));
    auto upgrade = [&]() { return view().value(QStringLiteral("upgrade")).toObject(); };
    if (upgradeButton == nullptr || upgradeDialog == nullptr
        || !upgradeButton->property("enabled").toBool()
        || !upgrade().value(QStringLiteral("possible")).toBool()) {
        std::cerr << "format upgrade: the Upgrade button or its dialog is missing or disabled\n";
        return false;
    }
    const int upgradeChanges = upgrade().value(QStringLiteral("changes")).toArray().size();
    QMetaObject::invokeMethod(upgradeButton, "click");
    pump_events(300);
    if (!upgradeDialog->property("visible").toBool()) {
        std::cerr << "format upgrade: the Upgrade button did not open the dialog\n";
        return false;
    }
    QMetaObject::invokeMethod(upgradeDialog, "upgradeNow");
    pump_events(500);
    if (upgradeDialog->property("visible").toBool()
        || doc->property("unsavedSteps").toInt() != stepsBefore + 1
        || upgrade().value(QStringLiteral("possible")).toBool()
        || upgradeButton->property("enabled").toBool()) {
        std::cerr << "format upgrade: Upgrade did not apply the plan as one undo step\n";
        return false;
    }
    QMetaObject::invokeMethod(doc, "undo");
    pump_events(200);
    if (doc->property("unsavedSteps").toInt() != stepsBefore
        || !upgrade().value(QStringLiteral("possible")).toBool()) {
        std::cerr << "format upgrade: undo did not take the upgrade back\n";
        return false;
    }
    // Esc returns to the editor; the view is computed only on the page.
    window->contentItem()->forceActiveFocus();
    send_key(window, Qt::Key_Escape, Qt::NoModifier);
    pump_events(300);
    if (current_name() == QStringLiteral("songPropertiesPage")
        || !doc->property("propertiesJson").toString().isEmpty()) {
        std::cerr << "song properties: Esc did not return to the editor and switch the view "
                     "off\n";
        return false;
    }
    std::cout << "song properties: button ok, form ok, edit ok, undo ok, tempo question ok, "
              << "checks ok (" << checks.size() << "), " << jump.toStdString() << ", Esc ok"
              << std::endl;
    std::cout << "format upgrade: button ok, dialog ok, applied ok (" << upgradeChanges
              << " changes), undo ok" << std::endl;
    return true;
}

// Checks the shift #GAP mode (UI_SPEC 4.12, round R-11): the fourth mode
// button opens it with the whole voice as the range; A sets the first
// note's new time at the playhead and previews; the readout under the
// strip names the line under the pointer; the end handle snaps the range
// to the line it is dropped on; dragging the sheet's G flag moves the
// time; Cancel clears the time and keeps the range; Apply commits one
// undo step, which undo takes back.
bool check_gap_shift(QObject *root) {
    auto *const window = qobject_cast<QQuickWindow *>(root);
    QObject *const pageStack = root->property("pageStack").value<QObject *>();
    QObject *const doc = root->property("songDocument").value<QObject *>();
    QObject *const player = root->property("player").value<QObject *>();
    QObject *const repair = root->property("repair").value<QObject *>();
    if (window == nullptr || pageStack == nullptr || doc == nullptr || player == nullptr
        || repair == nullptr) {
        std::cerr << "gap shift: an object is missing (window, pageStack, songDocument, "
                     "player or repair)\n";
        return false;
    }
    if (!doc->property("canRepair").toBool()) {
        std::cout << "gap shift: skipped (no repair)" << std::endl;
        return true;
    }
    QMetaObject::invokeMethod(player, "pause");
    QMetaObject::invokeMethod(doc, "goToLine", Q_ARG(int, 0));
    if (!invoke_root_function(root, "showRepairPage")) {
        return false;
    }
    pump_events(300);
    auto item = [&](const char *name) {
        return qobject_cast<QQuickItem *>(root->findChild<QObject *>(QString::fromUtf8(name)));
    };
    auto center_of = [&](QQuickItem *area) {
        return area->mapToScene(QPointF(area->width() / 2.0, area->height() / 2.0));
    };
    ulong next_time = 300000;
    auto click = [&](QQuickItem *area) {
        const QPointF at = center_of(area);
        send_mouse(window, at, QEvent::MouseButtonPress, Qt::LeftButton, Qt::LeftButton,
                   next_time += 1000);
        send_mouse(window, at, QEvent::MouseButtonRelease, Qt::NoButton, Qt::LeftButton,
                   next_time += 50);
        pump_events(100);
    };
    auto drag_to = [&](QQuickItem *area, const QPointF &to) {
        const QPointF from = center_of(area);
        send_mouse(window, from, QEvent::MouseButtonPress, Qt::LeftButton, Qt::LeftButton,
                   next_time += 1000);
        for (int step = 1; step <= 8; step++) {
            send_mouse(window, from + (to - from) * (step / 8.0), QEvent::MouseMove,
                       Qt::LeftButton, Qt::NoButton, next_time += 20);
        }
        send_mouse(window, to, QEvent::MouseButtonRelease, Qt::NoButton, Qt::LeftButton,
                   next_time += 20);
        pump_events(100);
    };
    auto state = [&]() { return repair->property("shiftState").toMap(); };
    QString parts;

    // The mode button.
    QQuickItem *const modeButton = item("modeShiftButton");
    if (modeButton == nullptr) {
        std::cerr << "gap shift: the Shift #GAP mode button is missing\n";
        return false;
    }
    pump_events(300);
    click(modeButton);
    if (repair->property("mode").toInt() != 3) {
        std::cerr << "gap shift: the mode button left the mode at "
                  << repair->property("mode").toInt() << "\n";
        return false;
    }
    const int voiceLast = state().value(QStringLiteral("voiceLast")).toInt();
    if (state().value(QStringLiteral("first")).toInt() != 0
        || state().value(QStringLiteral("last")).toInt() != voiceLast) {
        std::cerr << "gap shift: the range does not start as the whole voice\n";
        return false;
    }
    if (!check_visible(root, {"shiftPanel", "repairOverviewStrip", "shiftRangeBand",
                              "shiftReadout", "shiftPinButton"},
                       true, "gap shift")
        || !check_visible(root, {"anchorPanelHost", "pinLineStartButton"}, false,
                          "gap shift")) {
        return false;
    }
    parts += QStringLiteral("mode ok");

    // A at the playhead.
    const double oldFirst = state().value(QStringLiteral("oldFirstMs")).toDouble();
    QMetaObject::invokeMethod(player, "seekMs", Q_ARG(double, oldFirst + 400.0));
    pump_events(100);
    const double playhead = player->property("positionMs").toDouble();
    window->contentItem()->forceActiveFocus();
    send_key(window, Qt::Key_A, Qt::NoModifier);
    pump_events(200);
    const double target = state().value(QStringLiteral("targetMs")).toDouble();
    if (std::abs(target - playhead) > 1.0 || !repair->property("hasPreview").toBool()) {
        std::cerr << "gap shift: A set " << target << " ms at the playhead " << playhead
                  << " ms (preview " << repair->property("hasPreview").toBool() << ")\n";
        return false;
    }
    parts += QStringLiteral(", A ok");

    // The flag drag on the sheet moves the time.
    if (QQuickItem *const flag = item("shiftFlagDrag"); flag != nullptr && flag->isVisible()) {
        drag_to(flag, center_of(flag) + QPointF(40.0, 0.0));
        const double dragged = state().value(QStringLiteral("targetMs")).toDouble();
        if (dragged <= target) {
            const QPointF at = flag->mapToScene(QPointF(flag->width() / 2.0, 0.0));
            QQuickItem *const sheetArea = item("repairSheetHost");
            const QRectF view = sheetArea != nullptr
                ? sheetArea->mapRectToScene(QRectF(0, 0, sheetArea->width(), sheetArea->height()))
                : QRectF();
            std::cerr << "gap shift: dragging the flag right left the time at " << dragged
                      << " ms (was " << target << " ms; flag at x " << at.x() << ", sheet "
                      << view.left() << " - " << view.right() << ")\n";
            return false;
        }
        parts += QStringLiteral(", flag ok");
    } else {
        std::cerr << "gap shift: the sheet's G flag is missing or hidden\n";
        return false;
    }

    // The readout and the end handle need a second line.
    const QVariantList lines = repair->property("overviewLines").toList();
    QQuickItem *const strip = item("repairOverviewItem");
    QQuickItem *const endDrag = item("shiftEndDrag");
    QObject *const readoutLine = root->findChild<QObject *>(QStringLiteral("shiftReadoutLine"));
    const double duration = root->findChild<QObject *>(QStringLiteral("repairPage"))
                                ->property("overviewDurationMs")
                                .toDouble();
    if (strip == nullptr || endDrag == nullptr || readoutLine == nullptr) {
        std::cerr << "gap shift: the strip, the end handle or the readout is missing\n";
        return false;
    }
    if (lines.size() >= 3 && duration > 0.0) {
        const QVariantMap second = lines[1].toMap();
        const double mid = (second.value(QStringLiteral("startMs")).toDouble()
                            + second.value(QStringLiteral("endMs")).toDouble())
                           / 2.0;
        const QPointF at = strip->mapToScene(
            QPointF(mid / duration * strip->width(), strip->height() / 2.0));
        send_mouse(window, at, QEvent::MouseMove, Qt::NoButton, Qt::NoButton, next_time += 500);
        pump_events(100);
        const QString shown = readoutLine->property("text").toString();
        if (shown != second.value(QStringLiteral("text")).toString()) {
            std::cerr << "gap shift: the readout shows \"" << shown.toStdString()
                      << "\" over line 2\n";
            return false;
        }
        parts += QStringLiteral(", readout ok");
        drag_to(endDrag, at);
        if (state().value(QStringLiteral("last")).toInt() != 1) {
            std::cerr << "gap shift: the end handle dropped on line 2 left the range at "
                      << state().value(QStringLiteral("last")).toInt() << "\n";
            return false;
        }
        if (state().value(QStringLiteral("targetMs")).toDouble() < 0.0) {
            std::cerr << "gap shift: moving the range end cleared the first note's time\n";
            return false;
        }
        parts += QStringLiteral(", handle ok");
    } else {
        parts += QStringLiteral(", readout and handle skipped (fewer than 3 lines)");
    }

    // Cancel clears the time, the range keeps.
    QQuickItem *const cancel = item("shiftCancelButton");
    QQuickItem *const apply = item("shiftApplyButton");
    if (cancel == nullptr || apply == nullptr) {
        std::cerr << "gap shift: the Cancel or Apply shift button is missing\n";
        return false;
    }
    const int lastBefore = state().value(QStringLiteral("last")).toInt();
    click(cancel);
    if (state().value(QStringLiteral("targetMs")).toDouble() >= 0.0
        || state().value(QStringLiteral("last")).toInt() != lastBefore
        || repair->property("hasPreview").toBool()) {
        std::cerr << "gap shift: Cancel did not clear the time or dropped the range\n";
        return false;
    }
    parts += QStringLiteral(", cancel ok");

    // Apply commits one step; undo takes it back. Two beats later keeps
    // clear of the staying lines only when the range is the whole voice,
    // so the range goes back to it first.
    QMetaObject::invokeMethod(repair, "setShiftRange", Q_ARG(int, 0), Q_ARG(int, voiceLast));
    const double bpm = doc->property("bpm").toDouble();
    QMetaObject::invokeMethod(repair, "setShiftTarget",
                              Q_ARG(double, oldFirst + 2.0 * 15000.0 / bpm));
    pump_events(100);
    const int stepsBefore = doc->property("unsavedSteps").toInt();
    const double gapBefore = doc->property("gapMs").toDouble();
    click(apply);
    const int stepsAfter = doc->property("unsavedSteps").toInt();
    if (stepsAfter != stepsBefore + 1) {
        std::cerr << "gap shift: Apply shift made " << stepsAfter - stepsBefore
                  << " steps (error \""
                  << state().value(QStringLiteral("error")).toString().toStdString() << "\")\n";
        return false;
    }
    QMetaObject::invokeMethod(doc, "undo");
    pump_events(100);
    if (doc->property("unsavedSteps").toInt() != stepsBefore
        || doc->property("gapMs").toDouble() != gapBefore) {
        std::cerr << "gap shift: undo did not restore the song\n";
        return false;
    }
    parts += QStringLiteral(", apply ok, undo ok");

    QMetaObject::invokeMethod(repair, "setShiftTarget", Q_ARG(double, -1.0));
    QMetaObject::invokeMethod(repair, "setMode", Q_ARG(int, 0));
    QMetaObject::invokeMethod(pageStack, "pop", Q_ARG(QVariant, QVariant()));
    pump_events(200);
    std::cout << "gap shift: " << parts.toStdString() << std::endl;
    return true;
}

// True while the lines of an ignored Kirigami warning arrive: Qt reports
// each non-bindable property of the expression as a message of its own,
// indented under the expression line.
bool g_in_ignored_warning = false;

// is_ignored_warning tells whether a message belongs to the known warnings
// of KDE's own code that the self-test does not count. Kirigami 6.33's
// PageRow page transition reads a Rectangle gradient in a binding, and Qt
// 6.12 reports "depends on non-bindable properties" on every page push and
// pop (user decision 2026-12-14). KDE ki18n 6.33's KI18nContext, which
// Kirigami Addons' FormTextFieldDelegate creates for its translations,
// reports "Cannot filter events for objects in a different thread" once
// (user decision 2026-12-16, task P8-02). Every other warning still counts.
bool is_ignored_warning(const QString &message) {
    if (message == QStringLiteral(
            "QObject::installEventFilter(): Cannot filter events for objects in a different "
            "thread.")) {
        g_in_ignored_warning = false;
        return true;
    }
    if (message.contains(QStringLiteral("/org/kde/kirigami/controls/PageRow.qml:"))
        && message.contains(QStringLiteral("depends on non-bindable properties"))) {
        g_in_ignored_warning = true;
        return true;
    }
    if (g_in_ignored_warning && message.startsWith(QStringLiteral("    "))) {
        return true;
    }
    g_in_ignored_warning = false;
    return false;
}

void usdx_message_handler(QtMsgType type, const QMessageLogContext &,
                          const QString &message) {
    const bool ignored = is_ignored_warning(message);
    if (!ignored && (type == QtWarningMsg || type == QtCriticalMsg || type == QtFatalMsg)) {
        ++g_qt_warning_count;
    }
    const char *level = type == QtDebugMsg        ? "debug"
                        : type == QtInfoMsg       ? "info"
                        : type == QtWarningMsg    ? "warning"
                        : type == QtCriticalMsg   ? "critical"
                        : type == QtFatalMsg      ? "fatal"
                                                  : "unknown";
    std::fprintf(stderr, "qt %s: %s\n", level, message.toUtf8().constData());
}

} // namespace

void usdx_install_message_handler() {
    qInstallMessageHandler(usdx_message_handler);
}

int usdx_qt_warning_count() {
    return g_qt_warning_count;
}

bool usdx_qml_root_object_exists(const QQmlApplicationEngine &engine) {
    return !engine.rootObjects().isEmpty();
}

bool usdx_open_song(const QQmlApplicationEngine &engine, const QString &path) {
    QObject *const root = selftest_root(engine);
    if (root == nullptr) {
        return false;
    }
    QObject *const document = root->property("songDocument").value<QObject *>();
    if (document == nullptr) {
        std::cerr << "self-test failed: the songDocument window property is missing\n";
        return false;
    }
    bool opened = false;
    if (!QMetaObject::invokeMethod(document, "open", Q_RETURN_ARG(bool, opened),
                                   Q_ARG(QUrl, QUrl::fromLocalFile(path)))) {
        std::cerr << "self-test failed: the open invokable was not found\n";
        return false;
    }
    if (!opened) {
        std::cerr << "self-test failed: the song did not open\n";
        return false;
    }
    return true;
}

bool usdx_selftest_load_song(const QQmlApplicationEngine &engine, const QString &path) {
    QObject *const root = selftest_root(engine);
    if (root == nullptr) {
        return false;
    }
    QVariant ignored;
    if (!QMetaObject::invokeMethod(root, "requestOpen", Q_RETURN_ARG(QVariant, ignored),
                                   Q_ARG(QVariant, QVariant(QUrl::fromLocalFile(path))))) {
        std::cerr << "self-test failed: the window function requestOpen() was not found\n";
        return false;
    }
    QObject *const document = root->property("songDocument").value<QObject *>();
    QObject *const model = root->property("linesModel").value<QObject *>();
    if (document == nullptr || model == nullptr) {
        std::cerr << "self-test failed: the songDocument or linesModel window property "
                     "is missing\n";
        return false;
    }

    if (!document->property("isLoaded").toBool()) {
        std::cerr << "self-test failed: requestOpen() did not open the song\n";
        return false;
    }
    const int lineCount = document->property("lineCount").toInt();
    const auto *const abstractModel = qobject_cast<const QAbstractItemModel *>(model);
    const int modelCount = abstractModel != nullptr ? abstractModel->rowCount() : -1;
    std::cout << "lines: " << lineCount << std::endl;
    if (lineCount <= 0 || lineCount != modelCount) {
        std::cerr << "self-test failed: the lines model has " << modelCount
                  << " rows for " << lineCount << " lines\n";
        return false;
    }

    const QString title = root->property("title").toString();
    std::cout << "title: " << title.toStdString() << std::endl;
    if (title == QLatin1String(kAppTitle)) {
        std::cerr << "self-test failed: the window title stayed the plain app name\n";
        return false;
    }
    return true;
}

bool usdx_qml_root_property_bool(const QQmlApplicationEngine &engine, const QString &name) {
    const auto roots = engine.rootObjects();
    if (roots.isEmpty()) {
        return false;
    }
    return roots.first()->property(name.toUtf8().constData()).toBool();
}

bool usdx_qml_click_child(const QQmlApplicationEngine &engine, const QString &objectName) {
    const auto roots = engine.rootObjects();
    if (roots.isEmpty()) {
        return false;
    }
    QObject *const child = roots.first()->findChild<QObject *>(objectName);
    if (child == nullptr) {
        return false;
    }
    return QMetaObject::invokeMethod(child, "click");
}

bool usdx_selftest_ui_paths(const QQmlApplicationEngine &engine) {
    QObject *const root = selftest_root(engine);
    if (root == nullptr) {
        return false;
    }
    // Render the loaded song: the lines pane delegates and the recent songs
    // menu entries are created only now.
    pump_events(300);
    const auto recentEntries = root->findChildren<QObject *>(QStringLiteral("recentSongAction"));
    if (recentEntries.isEmpty()) {
        std::cerr << "self-test failed: the Open Recent menu has no entry for the opened song\n";
        return false;
    }
    // A click on a recent song of the start screen opens it through the same
    // guard as the menu entry. The start screen builds its rows only while
    // it is shown, so it is shown for the click and hidden again afterwards
    // (the song stays loaded, which is what its visibility binding says).
    QObject *const startScreen = root->findChild<QObject *>(QStringLiteral("startScreen"));
    if (startScreen == nullptr) {
        std::cerr << "self-test failed: the start screen was not found\n";
        return false;
    }
    startScreen->setProperty("visible", true);
    pump_events(300);
    // ListView delegates have no QObject parent, so the row is reached
    // through the list's itemAtIndex().
    QObject *const startList = root->findChild<QObject *>(QStringLiteral("startRecentList"));
    QQuickItem *startRow = nullptr;
    if (startList != nullptr) {
        QMetaObject::invokeMethod(startList, "itemAtIndex", Q_RETURN_ARG(QQuickItem *, startRow),
                                  Q_ARG(int, 0));
    }
    if (startRow == nullptr || startRow->objectName() != QStringLiteral("startRecentRow")) {
        std::cerr << "self-test failed: the start screen lists no recent song\n";
        return false;
    }
    const int warningsBeforeClick = usdx_qt_warning_count();
    QMetaObject::invokeMethod(startRow, "click");
    pump_events(300);
    startScreen->setProperty("visible", false);
    pump_events(50);
    if (usdx_qt_warning_count() != warningsBeforeClick) {
        std::cerr << "self-test failed: clicking a recent song on the start screen raised a "
                     "QML error\n";
        return false;
    }
    QObject *const openedDocument = root->property("songDocument").value<QObject *>();
    if (openedDocument == nullptr || !openedDocument->property("isLoaded").toBool()) {
        std::cerr << "self-test failed: the recent song of the start screen did not open\n";
        return false;
    }
    // The editor shows every playback control and the song facts instead of
    // the start screen's status text.
    if (!check_song_only_controls(root, true, "editor") ||
        !check_visible(root, {"noSongStatus"}, false, "editor")) {
        return false;
    }
    // The toolbar's Speed combo shows the player's rate, which is 1x until
    // the user picks another speed.
    QObject *const player = root->findChild<QObject *>(QStringLiteral("player"));
    if (player == nullptr) {
        std::cerr << "self-test failed: the player object was not found\n";
        return false;
    }
    const double rate = player->property("rate").toDouble();
    if (rate != 1.0) {
        std::cerr << "self-test failed: the player rate starts at " << rate << ", not 1\n";
        return false;
    }
    // The time range the sheet shows for the current line (UI_SPEC 3.2).
    QObject *const document = root->property("songDocument").value<QObject *>();
    std::cout << "sheet view: " << document->property("viewStartMs").toDouble() << " "
              << document->property("viewEndMs").toDouble() << std::endl;
    // The waveform lane analyses the song audio on worker threads; wait
    // (bounded) while it loads, then report what it shows (UI_SPEC 3.7).
    QObject *const lanes = root->findChild<QObject *>(QStringLiteral("sheetBackground"));
    if (lanes == nullptr) {
        std::cerr << "self-test failed: the sheet background was not found\n";
        return false;
    }
    constexpr int kLaneLoading = 1;
    for (int waited = 0; waited < 15000 && lanes->property("laneStatus").toInt() == kLaneLoading;
         waited += 50) {
        pump_events(50);
    }
    std::cout << "lane colour: "
              << lanes->property("waveformColor").value<QColor>().name(QColor::HexArgb).toStdString()
              << std::endl;
    const int laneStatus = lanes->property("laneStatus").toInt();
    std::cout << "lane status: "
              << (laneStatus == 0 ? "no audio" : laneStatus == kLaneLoading ? "loading" : "ready")
              << std::endl;
    // The Track combo shows the track chosen when the song opened.
    std::cout << "player track: " << player->property("track").toInt() << std::endl;
    // The activation check runs when the window becomes active again.
    if (!invoke_root_function(root, "checkActivationNow")) {
        return false;
    }
    // The dialog choices that never write the song: each evaluates its
    // choice and the transition result the way a button click does.
    for (const char *name : {"saveChangesDiscard", "saveChangesCancel", "changedOnDiskReload"}) {
        if (!trigger_action(root, name)) {
            return false;
        }
    }
    pump_events(100);
    if (!check_shortcuts_page(root) || !check_play_pin_export(root) || !check_page_keys(root)
        || !check_create_guard(root)
        || !check_settings_page(root) || !check_follow_playhead(root)
        || !check_waveform_track(root) || !check_pitch_overlay(root)
        || !check_properties_page(root) || !check_gap_shift(root)) {
        return false;
    }
    // Quit goes through the same unsaved-changes guard as closing the window.
    bool quitRequested = false;
    QObject::connect(&engine, &QQmlEngine::quit, [&quitRequested] { quitRequested = true; });
    if (!invoke_root_function(root, "requestQuit")) {
        return false;
    }
    pump_events(100);
    if (!quitRequested) {
        std::cerr << "self-test failed: requestQuit() did not quit\n";
        return false;
    }
    std::cout << "ui paths: ok" << std::endl;
    return true;
}

bool usdx_selftest_start_screen(const QQmlApplicationEngine &engine) {
    QObject *const root = selftest_root(engine);
    if (root == nullptr) {
        return false;
    }
    pump_events(200);
    if (!check_song_only_controls(root, false, "start screen") ||
        !check_visible(root, {"noSongStatus"}, true, "start screen")) {
        return false;
    }
    std::cout << "start screen: ok" << std::endl;
    return true;
}

// Checks the main menu drawer for the Kirigami regression found in the
// phase-5 testing: GlobalDrawer.qml forces `enabled: !isMenu` on the whole
// drawer, which greyed out every action even with a song open. MainMenu.qml
// overrides it with `enabled: true`; this check opens the drawer and asserts
// that the drawer is enabled and at least one action item is enabled.
bool usdx_drawer_check(const QQmlApplicationEngine &engine) {
    QObject *const root = selftest_root(engine);
    if (root == nullptr) {
        return false;
    }
    QObject *const drawer = root->property("globalDrawer").value<QObject *>();
    if (drawer == nullptr) {
        std::cerr << "drawer check: no globalDrawer on the window\n";
        return false;
    }
    if (!drawer->property("enabled").toBool()) {
        std::cerr << "drawer check: the drawer is disabled (Kirigami's"
                     " enabled: !isMenu regression)\n";
        return false;
    }
    if (!QMetaObject::invokeMethod(drawer, "open")) {
        std::cerr << "drawer check: the drawer has no open() method\n";
        return false;
    }
    pump_events(300);
    auto *const window = qobject_cast<QQuickWindow *>(root);
    if (window == nullptr) {
        std::cerr << "drawer check: the root is not a window\n";
        return false;
    }
    // The action items only exist once the drawer opened.
    int action_items = 0;
    int enabled_items = 0;
    std::function<void(QQuickItem *)> walk = [&](QQuickItem *item) {
        for (QQuickItem *const child : item->childItems()) {
            if (QString::fromUtf8(child->metaObject()->className())
                    .contains(QStringLiteral("GlobalDrawerActionItem"))) {
                action_items++;
                if (child->isEnabled()) {
                    enabled_items++;
                }
            }
            walk(child);
        }
    };
    if (QQuickItem *const content = drawer->property("contentItem").value<QQuickItem *>()) {
        walk(content);
    }
    QMetaObject::invokeMethod(drawer, "close");
    pump_events(100);
    if (action_items == 0) {
        std::cerr << "drawer check: no action items rendered in the drawer\n";
        return false;
    }
    if (enabled_items == 0) {
        std::cerr << "drawer check: every action item is disabled\n";
        return false;
    }
    std::cout << "drawer check: ok" << std::endl;
    return true;
}

namespace {

// Finds visible note delegates by walking the window's VISUAL tree; the
// delegates are visual children of the clip area, but their QObject parent
// chain does not reach them through findChildren (Repeater keeps the
// QObject parenting). Returns the delegates of the current line (opaque,
// lineOffset 0), first first.
// The items the note and phrase end Repeaters currently hold. A model reset
// leaves the old delegates in the item tree until their deferred deletion,
// which never runs here: the self-test works before the application event
// loop starts. Only the Repeaters' own items are live. The set is cached
// until the next event pump, which is where models change.
bool live_delegate(QQuickItem *item) {
    if (!g_live_items_valid && item->window() != nullptr) {
        g_live_items.clear();
        // The QML objects are QObject children of the window, not of its
        // content item.
        QQuickWindow *const window = item->window();
        for (const char *name : {"noteRepeater", "phraseEndRepeater"}) {
            QObject *const repeater = window->findChild<QObject *>(QLatin1String(name));
            const int count = repeater != nullptr ? repeater->property("count").toInt() : 0;
            for (int index = 0; index < count; index++) {
                QQuickItem *member = nullptr;
                QMetaObject::invokeMethod(repeater, "itemAt", Q_RETURN_ARG(QQuickItem *, member),
                                          Q_ARG(int, index));
                if (member != nullptr) {
                    g_live_items.insert(member);
                }
            }
        }
        g_live_items_valid = true;
    }
    return g_live_items.contains(item);
}

void find_current_line_delegates(QQuickWindow *window, QList<QObject *> &out) {
    std::function<void(QQuickItem *)> walk = [&](QQuickItem *item) {
        for (QQuickItem *const child : item->childItems()) {
            const QVariant note_id = child->property("noteId");
            if (live_delegate(child) && note_id.isValid() && note_id.toLongLong() >= 0
                && child->isVisible() && child->opacity() >= 1.0 && child->property("lineOffset").toInt() == 0) {
                out.append(child);
            }
            walk(child);
        }
    };
    walk(window->contentItem());
}

// pitchBottom_scene returns the scene y of the pitch rows' bottom edge (the
// note sheet's pitchBottom), or a large value without the sheet.
double pitchBottom_scene(QObject *root) {
    auto *const area = root->findChild<QQuickItem *>(QStringLiteral("sheetArea"));
    if (area == nullptr) {
        return 1.0e9;
    }
    return area->mapToScene(QPointF(0, area->property("pitchBottom").toDouble())).y();
}

// close_passive_notifications hides every passive notification of the
// window and waits (at most 3 s) until the notification list is empty: a
// shown notification's list takes the clicks at the bottom of the window,
// an empty one lets them through.
bool close_passive_notifications(QQuickWindow *window, QObject *root) {
    QQuickItem *top = window->contentItem();
    while (top->parentItem() != nullptr) {
        top = top->parentItem();
    }
    QList<QQuickItem *> lists;
    std::function<void(QQuickItem *)> walk = [&](QQuickItem *item) {
        for (QQuickItem *const child : item->childItems()) {
            if (qobject_cast<QQuickItem *>(child) != nullptr && child->parent() != nullptr
                && QString::fromUtf8(child->parent()->metaObject()->className())
                       .startsWith(QStringLiteral("PassiveNotificationsManager"))
                && child->property("count").isValid()) {
                lists.append(child);
            }
            walk(child);
        }
    };
    walk(top);
    for (int round = 0; round < 30; ++round) {
        bool open = false;
        for (QQuickItem *const list : lists) {
            if (list->property("count").toInt() > 0) {
                open = true;
            }
        }
        if (!open) {
            return true;
        }
        QMetaObject::invokeMethod(root, "hidePassiveNotification", Q_ARG(QVariant, 0));
        pump_events(100);
    }
    return false;
}

// find_items_named collects every item of the window's visual tree with the
// object name, the popup overlay included (popup items are not QObject
// children of their popup or the window).
QList<QQuickItem *> find_items_named(QQuickWindow *window, const QString &name) {
    QList<QQuickItem *> out;
    std::function<void(QQuickItem *)> walk = [&](QQuickItem *item) {
        for (QQuickItem *const child : item->childItems()) {
            if (child->objectName() == name) {
                out.append(child);
            }
            walk(child);
        }
    };
    QQuickItem *top = window->contentItem();
    while (top->parentItem() != nullptr) {
        top = top->parentItem();
    }
    walk(top);
    return out;
}

} // namespace

// Locks in the phase-5 interaction fixes as regression checks: the
// DragHandlers use `centroid` (DragHandler has no `point` property), the
// rubber band's bandDrag cannot steal an exclusive grab from a note's
// bodyDrag (grabPermissions TakeOverForbidden), a commit's model reset
// cannot throw inside the delegate's handler (the QML resolves references
// before the call), a drag on an unselected note selects it at release, and
// the wheel gestures move the viewport. Everything runs through the same
// input path a user's device produces.
bool usdx_sheet_interaction_check(const QQmlApplicationEngine &engine) {
    QObject *const root = selftest_root(engine);
    if (root == nullptr) {
        return false;
    }
    auto *const window = qobject_cast<QQuickWindow *>(root);
    if (window == nullptr) {
        std::cerr << "sheet interaction: the root is not a window\n";
        return false;
    }
    QObject *const bg = root->findChild<QObject *>(QStringLiteral("sheetBackground"));
    if (bg == nullptr) {
        std::cerr << "sheet interaction: no sheetBackground object\n";
        return false;
    }
    // The check needs two notes in the current line; a smaller song skips
    // it (user decision 2026-11-15) instead of failing.
    QObject *const document = root->property("songDocument").value<QObject *>();
    if (document != nullptr && document->property("currentLineNoteCount").toInt() < 2) {
        std::cout << "sheet interaction: skipped (the current line has fewer than two notes)"
                  << std::endl;
        return true;
    }
    QList<QObject *> delegates;
    find_current_line_delegates(window, delegates);
    auto centre_of = [](QObject *note) -> QPointF {
        auto *const item = qobject_cast<QQuickItem *>(note);
        return item->mapToScene(QPointF(item->width() / 2, item->height() / 2));
    };
    // Whole-song painting creates delegates for every line; only notes
    // whose centre lies inside the window are pressable.
    auto on_screen = [&](QObject *note) -> bool {
        const QPointF centre = centre_of(note);
        return centre.x() > 0.0 && centre.y() > 0.0 && centre.x() < window->width()
            && centre.y() < window->height();
    };
    QList<QObject *> pressable;
    for (QObject *note : delegates) {
        if (on_screen(note)) {
            pressable.append(note);
        }
    }
    if (pressable.size() < 2) {
        // A line wider than the pitch rows scrolls vertically (UI_SPEC
        // 3.3), so its notes can lie outside the visible rows.
        std::cout << "sheet interaction: skipped (fewer than two current-line notes on screen)"
                  << std::endl;
        return true;
    }

    // Songs can hold notes stacked on the same beats and pitch (Factory
    // output); a note the check presses must be the only live note under
    // its centre, or the press lands on the other one.
    auto uncovered = [&](QObject *note) -> bool {
        QList<QObject *> every_note;
        std::function<void(QQuickItem *)> collect = [&](QQuickItem *item) {
            for (QQuickItem *const child : item->childItems()) {
                if (live_delegate(child) && child->isVisible()
                    && child->property("noteId").isValid()) {
                    every_note.append(child);
                }
                collect(child);
            }
        };
        collect(window->contentItem());
        const QPointF centre = centre_of(note);
        for (QObject *const other : every_note) {
            auto *const item = qobject_cast<QQuickItem *>(other);
            if (other != note
                && item->mapRectToScene(QRectF(0, 0, item->width(), item->height()))
                       .contains(centre)) {
                return false;
            }
        }
        return true;
    };

    // Tap the first note: the TapHandler must select it (UI_SPEC 3.5). The
    // tap is verified on the same noteId, because the selection change
    // resets the notes model and recreates the delegates.
    auto note_id_of = [](QObject *note) -> qint64 {
        return note->property("noteId").toLongLong();
    };
    auto find_by_id = [&](qint64 id) -> QObject * {
        QList<QObject *> all;
        find_current_line_delegates(window, all);
        for (QObject *note : all) {
            if (note_id_of(note) == id) {
                return note;
            }
        }
        return nullptr;
    };
    QObject *tapped = nullptr;
    for (QObject *const note : pressable) {
        if (uncovered(note)) {
            tapped = note;
            break;
        }
    }
    if (tapped == nullptr) {
        std::cout << "sheet interaction: skipped (every current-line note is covered by another)"
                  << std::endl;
        return true;
    }
    const qint64 tapped_id = note_id_of(tapped);
    const QPointF tap_point = centre_of(tapped);
    send_mouse(window, tap_point, QEvent::MouseButtonPress, Qt::LeftButton, Qt::LeftButton, 10);
    send_mouse(window, tap_point, QEvent::MouseButtonRelease, Qt::NoButton, Qt::LeftButton, 20);
    pump_events(50);
    if (QObject *const note = find_by_id(tapped_id)) {
        if (!note->property("selected").toBool()) {
            std::cerr << "sheet interaction: the tap did not select the note\n";
            return false;
        }
    } else {
        std::cerr << "sheet interaction: the tapped note did not survive the tap\n";
        return false;
    }
    // Ctrl+click adds the second note to the selection (plan 8.4); both
    // notes are selected afterwards.
    {
        QList<QObject *> current;
        find_current_line_delegates(window, current);
        QObject *second = nullptr;
        for (QObject *note : current) {
            if (note_id_of(note) != tapped_id && on_screen(note) && uncovered(note)) {
                second = note;
                break;
            }
        }
        // Without an uncovered second note the Ctrl+click step is skipped.
        const qint64 second_id = second != nullptr ? note_id_of(second) : -1;
        if (second != nullptr) {
        const QPointF point = centre_of(second);
        send_mouse(window, point, QEvent::MouseButtonPress, Qt::LeftButton, Qt::LeftButton, 3000,
                   Qt::ControlModifier);
        send_mouse(window, point, QEvent::MouseButtonRelease, Qt::NoButton, Qt::LeftButton, 3010,
                   Qt::ControlModifier);
        pump_events(50);
        QObject *const first_after = find_by_id(tapped_id);
        QObject *const second_after = find_by_id(second_id);
        if (first_after == nullptr || second_after == nullptr ||
            !first_after->property("selected").toBool() ||
            !second_after->property("selected").toBool()) {
            std::cerr << "sheet interaction: Ctrl+click did not add the note to the selection\n";
            return false;
        }
        // A plain click on the first note makes it the only selected note
        // again, so the drag below finds an unselected note.
        const QPointF first_point = centre_of(first_after);
        send_mouse(window, first_point, QEvent::MouseButtonPress, Qt::LeftButton, Qt::LeftButton,
                   4000);
        send_mouse(window, first_point, QEvent::MouseButtonRelease, Qt::NoButton, Qt::LeftButton,
                   4010);
        pump_events(50);
        QObject *const second_cleared = find_by_id(second_id);
        if (second_cleared == nullptr || second_cleared->property("selected").toBool()) {
            std::cerr << "sheet interaction: a plain click did not replace the selection\n";
            return false;
        }
        }
    }

    // Drag an on-screen unselected note 60 px right: the bodyDrag must
    // activate and the release must select the note implicitly and move it.
    // The tap's selection change reset the notes model and destroyed every
    // old delegate pointer, so the candidates are collected fresh.
    delegates.clear();
    find_current_line_delegates(window, delegates);
    pressable.clear();
    for (QObject *note : delegates) {
        if (on_screen(note)) {
            pressable.append(note);
        }
    }
    if (pressable.size() < 2) {
        std::cerr << "sheet interaction: fewer than two pressable notes after the tap\n";
        return false;
    }
    QObject *dragged = nullptr;
    for (QObject *note : pressable) {
        if (note_id_of(note) != tapped_id && !note->property("selected").toBool()
            && uncovered(note)) {
            dragged = note;
            break;
        }
    }
    if (dragged == nullptr) {
        std::cout << "sheet interaction: skipped (no uncovered unselected note to drag)"
                  << std::endl;
        return true;
    }
    const qint64 dragged_id = note_id_of(dragged);
    const QPointF drag_start = centre_of(dragged);
    const QPointF drag_end = drag_start + QPointF(60, 0);
    const qreal start_before = dragged->property("start").toReal();
    send_mouse(window, drag_start, QEvent::MouseButtonPress, Qt::LeftButton, Qt::LeftButton, 30);
    for (int step = 1; step <= 8; step++) {
        send_mouse(window, drag_start + (drag_end - drag_start) * (step / 8.0),
                   QEvent::MouseMove, Qt::LeftButton, Qt::NoButton, 30 + step * 20);
    }
    const bool dragging = dragged->property("dragging").toBool();
    // The dragged note follows the pointer: its offset is the pointer's
    // travel since the press. A delta measured in the moving note's own
    // coordinates would swing back and forth between events (flicker).
    const double followed = dragged->property("dragOffsetX").toDouble();
    if (std::abs(followed - (drag_end.x() - drag_start.x())) > 1.0) {
        std::cerr << "sheet interaction: the dragged note does not follow the pointer (offset "
                  << followed << " px, pointer moved " << (drag_end.x() - drag_start.x())
                  << " px)\n";
        return false;
    }
    // Reports whether the rubber band Rectangle (z 10) is visible right
    // now. During a note drag it must stay hidden: the ancestor bandDrag
    // must not steal the bodyDrag's grab. On the empty pitch area it must
    // show (a fresh grab is not a takeover).
    auto band_showing = [&]() -> bool {
        bool visible = false;
        std::function<void(QQuickItem *)> walk = [&](QQuickItem *item) {
            for (QQuickItem *const child : item->childItems()) {
                if (child->z() == 10
                    && QString::fromUtf8(child->metaObject()->className())
                           .contains(QStringLiteral("Rectangle"))) {
                    visible = visible || child->isVisible();
                }
                walk(child);
            }
        };
        walk(window->contentItem());
        return visible;
    };
    // Both state captures happen mid-drag, before the release commits.
    if (!dragging || band_showing()) {
        std::cerr << "sheet interaction: mid-drag state wrong: dragging="
                  << (dragging ? "true" : "false")
                  << " band showing=" << (band_showing() ? "true" : "false") << "\n";
        return false;
    }
    send_mouse(window, drag_end, QEvent::MouseButtonRelease, Qt::NoButton, Qt::LeftButton, 220);
    pump_events(50);
    // The commit resets the notes model and recreates the delegates; the
    // moved note is verified on its noteId.
    if (QObject *const note = find_by_id(dragged_id)) {
        const qreal start_after = note->property("start").toReal();
        if (!(start_after > start_before)) {
            std::cerr << "sheet interaction: the drag on an unselected note did not move it"
                         " (implicit select)\n";
            return false;
        }
    } else {
        std::cerr << "sheet interaction: the dragged note did not survive the drag\n";
        return false;
    }
    // The timestamps of the later synthesized events keep growing, far
    // apart, so no press reads as a double click.
    ulong next_time = 10000;
    // Ctrl+Z undoes the drag and Ctrl+Shift+Z redoes it (plan 8.6).
    window->requestActivate();
    pump_events(20);
    auto start_of = [&](qint64 id) -> qreal {
        QObject *const note = find_by_id(id);
        return note != nullptr ? note->property("start").toReal() : -1.0;
    };
    const qreal moved_start = start_of(dragged_id);
    send_key(window, Qt::Key_Z, Qt::ControlModifier);
    if (start_of(dragged_id) != start_before) {
        std::cerr << "sheet interaction: Ctrl+Z did not undo the drag (start "
                  << start_of(dragged_id) << ", wanted " << start_before << ")\n";
        return false;
    }
    send_key(window, Qt::Key_Z, Qt::ControlModifier | Qt::ShiftModifier);
    if (start_of(dragged_id) != moved_start) {
        std::cerr << "sheet interaction: Ctrl+Shift+Z did not redo the drag (start "
                  << start_of(dragged_id) << ", wanted " << moved_start << ")\n";
        return false;
    }
    // Ctrl+S of the main menu saves the song (the self-test song is a
    // temporary copy).
    QObject *const songDocument = root->property("songDocument").value<QObject *>();
    if (!songDocument->property("dirty").toBool()) {
        std::cerr << "sheet interaction: the redone drag left the song clean\n";
        return false;
    }
    send_key(window, Qt::Key_S, Qt::ControlModifier);
    pump_events(100);
    if (songDocument->property("dirty").toBool()) {
        std::cerr << "sheet interaction: Ctrl+S did not save the song\n";
        return false;
    }
    // Esc clears the selection while nothing plays (plan 8.6).
    if (QObject *const note = find_by_id(dragged_id); note == nullptr ||
        !note->property("selected").toBool()) {
        std::cerr << "sheet interaction: the dragged note is not selected before Esc\n";
        return false;
    }
    send_key(window, Qt::Key_Escape, Qt::NoModifier);
    if (QObject *const note = find_by_id(dragged_id); note == nullptr ||
        note->property("selected").toBool()) {
        std::cerr << "sheet interaction: Esc did not clear the selection\n";
        return false;
    }
    // The edge drags of a selected note (UI_SPEC 3.5): a press within 5 px
    // of an edge resizes from that edge, the edge follows the pointer (it
    // moves with the note, so a delta in the note's own coordinates would
    // swing back and forth), and the release commits one resize.
    auto select_by_tap = [&](qint64 id) -> QPointer<QObject> {
        if (QObject *const note = find_by_id(id)) {
            const QPointF centre = centre_of(note);
            send_mouse(window, centre, QEvent::MouseButtonPress, Qt::LeftButton, Qt::LeftButton,
                       next_time += 1000);
            send_mouse(window, centre, QEvent::MouseButtonRelease, Qt::NoButton, Qt::LeftButton,
                       next_time += 10);
            pump_events(50);
        }
        return QPointer<QObject>(find_by_id(id));
    };
    // The widest on-screen note of the current line carries the edge
    // drags; the handles exist only from 12 px width (UI_SPEC 3.5), so a
    // song whose notes are all narrower at the fit zoom skips them.
    qint64 edge_id = -1;
    double edge_width = 0.0;
    {
        QList<QObject *> current;
        find_current_line_delegates(window, current);
        for (QObject *const candidate : current) {
            auto *const item = qobject_cast<QQuickItem *>(candidate);
            if (on_screen(candidate) && uncovered(candidate) && item->width() > edge_width) {
                edge_width = item->width();
                edge_id = note_id_of(candidate);
            }
        }
    }
    auto edge_drag = [&](bool startEdge, qint64 target_id) -> bool {
        const char *const edgeName = startEdge ? "start" : "end";
        // Real songs can push the note partly out of the window or under
        // another note (an earlier edge drag lengthened it); such a note
        // skips the drag instead of pressing beside it.
        auto in_window = [&](const QPointF &point) {
            return point.x() > 0.0 && point.y() > 0.0 && point.x() < window->width()
                && point.y() < window->height();
        };
        if (QObject *const before = find_by_id(target_id);
            before == nullptr || !uncovered(before) || !in_window(centre_of(before))) {
            return true;
        }
        const QPointer<QObject> note = select_by_tap(target_id);
        auto *const item = note ? qobject_cast<QQuickItem *>(note.data()) : nullptr;
        if (item != nullptr && note->property("selected").toBool() && item->width() >= 12) {
            const QPointF edge = item->mapToScene(
                QPointF(startEdge ? 2.0 : item->width() - 2.0, item->height() / 2));
            const QPointF target = edge + QPointF(startEdge ? -40.0 : 40.0, 0.0);
            if (!in_window(edge) || !in_window(target)) {
                return true;
            }
        }
        if (item == nullptr || !note->property("selected").toBool() || item->width() < 12) {
            std::cerr << "sheet interaction: no selected note wide enough for the " << edgeName
                      << " edge drag\n";
            return false;
        }
        const qint64 lengthBefore = note->property("length").toLongLong();
        const double startBefore = note->property("start").toDouble();
        const QPointF from = item->mapToScene(
            QPointF(startEdge ? 2.0 : item->width() - 2.0, item->height() / 2));
        const QPointF to = from + QPointF(startEdge ? -40.0 : 40.0, 0.0);
        send_mouse(window, from, QEvent::MouseButtonPress, Qt::LeftButton, Qt::LeftButton,
                   next_time += 1000);
        for (int step = 1; step <= 8; step++) {
            send_mouse(window, from + (to - from) * (step / 8.0), QEvent::MouseMove,
                       Qt::LeftButton, Qt::NoButton, next_time += 20);
        }
        if (note.isNull()) {
            std::cerr << "sheet interaction: the note was destroyed during the " << edgeName
                      << " edge drag\n";
            return false;
        }
        const bool resizing = note->property("resizing").toBool();
        const bool moving = note->property("dragging").toBool();
        // The committed delta the preview reported; snapping can make it 0
        // where notes touch.
        const qint64 pending = note->property("pendingDBeat").toLongLong();
        const double followed =
            note->property(startEdge ? "startEdgeOffsetX" : "endEdgeOffsetX").toDouble();
        send_mouse(window, to, QEvent::MouseButtonRelease, Qt::NoButton, Qt::LeftButton,
                   next_time += 20);
        pump_events(50);
        if (!resizing || moving || std::abs(followed - (to.x() - from.x())) > 1.0) {
            std::cerr << "sheet interaction: the " << edgeName
                      << " edge does not follow the pointer (resizing " << resizing
                      << ", moving " << moving << ", offset " << followed
                      << " px, pointer moved " << (to.x() - from.x()) << " px)\n";
            return false;
        }
        // The resize operations refuse a start before beat 0 and a length
        // below 1 (usdx-edit ops); a refused commit changes nothing.
        const qint64 newLength = lengthBefore + (startEdge ? -pending : pending);
        const bool refused = newLength < 1 || (startEdge && startBefore + pending < 0.0);
        QObject *const after = find_by_id(target_id);
        const qint64 wantedLength = refused ? lengthBefore : newLength;
        if (after == nullptr || after->property("length").toLongLong() != wantedLength) {
            std::cerr << "sheet interaction: the " << edgeName << " edge drag committed length "
                      << (after != nullptr ? after->property("length").toLongLong() : -1)
                      << ", the preview showed " << wantedLength << "\n";
            return false;
        }
        std::cout << "sheet interaction: " << edgeName << " edge resized" << std::endl;
        return true;
    };
    if (edge_width >= 12.0 && (!edge_drag(true, edge_id) || !edge_drag(false, edge_id))) {
        return false;
    }
    // The end edge of the line's last note, which usually ends at the
    // phrase end marker: the selected note's edge wins over the marker's
    // grab area there.
    {
        qint64 last_id = -1;
        double last_start = -1.0e9;
        double last_width = 0.0;
        QList<QObject *> current;
        find_current_line_delegates(window, current);
        for (QObject *const candidate : current) {
            const double start = candidate->property("start").toDouble();
            if (on_screen(candidate) && start > last_start) {
                last_start = start;
                last_id = note_id_of(candidate);
                last_width = qobject_cast<QQuickItem *>(candidate)->width();
            }
        }
        if (last_id >= 0 && last_width >= 12.0 && !edge_drag(false, last_id)) {
            return false;
        }
    }
    // The inspector's Start field moves the selected note and keeps its
    // length (user decision 2026-11-15).
    if (QObject *const startField = root->findChild<QObject *>(QStringLiteral("inspectorStart"))) {
        const QPointer<QObject> picked = select_by_tap(edge_id >= 0 ? edge_id : dragged_id);
        const qint64 picked_id = edge_id >= 0 ? edge_id : dragged_id;
        if (picked.isNull() || !picked->property("selected").toBool()) {
            std::cerr << "sheet interaction: no single selected note for the Start field\n";
            return false;
        }
        const double startBefore = picked->property("start").toDouble();
        const qint64 lengthBefore = picked->property("length").toLongLong();
        startField->setProperty("value", static_cast<int>(startBefore) + 1);
        QMetaObject::invokeMethod(startField, "valueModified");
        pump_events(50);
        QObject *const moved = find_by_id(picked_id);
        if (moved == nullptr || moved->property("start").toDouble() != startBefore + 1.0
            || moved->property("length").toLongLong() != lengthBefore) {
            std::cerr << "sheet interaction: the Start field did not move the note by one beat "
                         "(start "
                      << (moved ? moved->property("start").toDouble() : -1.0) << ", length "
                      << (moved ? moved->property("length").toLongLong() : -1) << ")\n";
            return false;
        }
    } else {
        std::cerr << "sheet interaction: the inspector Start field was not found\n";
        return false;
    }
    // The inspector's type buttons set the selected note's type with a
    // real click, and the type stays when another note is selected.
    {
        // Two on-screen notes of the current line that no other note covers
        // (the earlier drags may have pushed notes over each other).
        qint64 typed_id = -1;
        qint64 other_id = -1;
        QList<QObject *> current;
        find_current_line_delegates(window, current);
        for (QObject *const candidate : current) {
            if (!on_screen(candidate) || !uncovered(candidate)) {
                continue;
            }
            if (typed_id < 0) {
                typed_id = note_id_of(candidate);
            } else if (other_id < 0) {
                other_id = note_id_of(candidate);
            }
        }
        auto *const golden =
            root->findChild<QQuickItem *>(QStringLiteral("inspectorTypeGolden"));
        // An edit refused by an earlier step shows a passive notification
        // whose list lies over the bottom of the window (the inspector and
        // low notes) and takes the clicks there while it shows.
        if (!close_passive_notifications(window, root)) {
            std::cerr << "sheet interaction: the passive notifications did not close\n";
            return false;
        }
        const QPointer<QObject> typed = select_by_tap(typed_id);
        if (golden == nullptr || typed.isNull() || !typed->property("selected").toBool()) {
            std::cerr << "sheet interaction: the Golden type button or its selected note was "
                         "not found\n";
            return false;
        }
        const QString typeBefore = typed->property("type").toString();
        const QPointF centre = golden->mapToScene(
            QPointF(golden->width() / 2.0, golden->height() / 2.0));
        send_mouse(window, centre, QEvent::MouseButtonPress, Qt::LeftButton, Qt::LeftButton,
                   next_time += 1000);
        send_mouse(window, centre, QEvent::MouseButtonRelease, Qt::NoButton, Qt::LeftButton,
                   next_time += 10);
        pump_events(50);
        QObject *const after = find_by_id(typed_id);
        if (after == nullptr || after->property("type").toString() != QStringLiteral("*")) {
            std::cerr << "sheet interaction: the Golden button did not set the note's type (was "
                      << typeBefore.toStdString() << ", now "
                      << (after ? after->property("type").toString().toStdString() : "-")
                      << ")\n";
            return false;
        }
        if (other_id >= 0) {
            select_by_tap(other_id);
            QObject *const kept = find_by_id(typed_id);
            if (kept == nullptr || kept->property("type").toString() != QStringLiteral("*")) {
                std::cerr << "sheet interaction: the note's type was lost when another note was "
                             "selected (now "
                          << (kept ? kept->property("type").toString().toStdString() : "-")
                          << ")\n";
                return false;
            }
        }
        std::cout << "sheet interaction: type button kept" << std::endl;
    }
    // Adding a note (round R-07, user decision 2026-11-18): Shift+drag on
    // empty space of the pitch rows draws a note from the press beat to the
    // release beat at the pressed row; the Add note button places one
    // 4-beat note with a click and unchecks itself; Esc cancels the mode.
    {
        QObject *const doc = root->property("songDocument").value<QObject *>();
        auto *const sheetItem = root->findChild<QQuickItem *>(QStringLiteral("sheetBackground"));
        auto *const addButton = root->findChild<QQuickItem *>(QStringLiteral("addNoteButton"));
        if (doc == nullptr || sheetItem == nullptr || addButton == nullptr) {
            std::cerr << "sheet interaction: the add-note objects are missing (songDocument, "
                         "sheetBackground or addNoteButton)\n";
            return false;
        }
        if (!close_passive_notifications(window, root)) {
            std::cerr << "sheet interaction: the passive notifications did not close\n";
            return false;
        }
        const double pxPerBeat = sheetItem->property("pxPerBeat").toDouble();
        const double pxPerSemitone = sheetItem->property("pxPerSemitone").toDouble();
        const double rulerBottom = sheetItem->mapToScene(
            QPointF(0, sheetItem->property("rulerHeight").toDouble())).y();
        // Every visible note delegate, any line, to find empty space.
        QList<QQuickItem *> notes;
        {
            std::function<void(QQuickItem *)> walk = [&](QQuickItem *item) {
                for (QQuickItem *const child : item->childItems()) {
                    const QVariant id = child->property("noteId");
                    if (live_delegate(child) && id.isValid() && id.toLongLong() >= 0
                        && child->isVisible()) {
                        notes.append(child);
                    }
                    walk(child);
                }
            };
            walk(window->contentItem());
        }
        auto empty_at = [&](const QPointF &point) {
            for (QQuickItem *const note : notes) {
                const QRectF box(note->mapToScene(QPointF(-4, -4)),
                                 QSizeF(note->width() + 8, note->height() + 8));
                if (box.contains(point)) {
                    return false;
                }
            }
            return true;
        };
        // The drag spans at least 40 px, beyond the drag threshold on a
        // zoomed-out sheet.
        const double dragBeats = std::max(4.0, std::ceil(40.0 / std::max(pxPerBeat, 0.1)));
        // An empty spot inside the current line: a few rows above or below
        // an on-screen note of the line, with room for the drag.
        QPointF spot(-1, -1);
        {
            QList<QObject *> current;
            find_current_line_delegates(window, current);
            for (QObject *const candidate : current) {
                if (!on_screen(candidate) || spot.x() >= 0) {
                    continue;
                }
                auto *const item = qobject_cast<QQuickItem *>(candidate);
                const QPointF left = item->mapToScene(QPointF(2, item->height() / 2.0));
                for (int rows : {3, -3, 4, -4, 5, -5, 2, -2}) {
                    const QPointF point(left.x(), left.y() - rows * pxPerSemitone);
                    const QPointF end(point.x() + dragBeats * pxPerBeat, point.y());
                    if (point.y() > rulerBottom + pxPerSemitone && point.y() < pitchBottom_scene(root)
                        && end.x() < window->width() - 10 && empty_at(point) && empty_at(end)) {
                        spot = point;
                        break;
                    }
                }
            }
        }
        if (spot.x() < 0) {
            std::cout << "sheet interaction: skipped adding notes (no empty spot)" << std::endl;
        } else {
            auto beat_at = [&](const QPointF &scene) {
                double beat = 0.0;
                QMetaObject::invokeMethod(sheetItem, "xToBeat", Q_RETURN_ARG(double, beat),
                                          Q_ARG(double, sheetItem->mapFromScene(scene).x()));
                return static_cast<qint64>(std::llround(beat));
            };
            int pitch = 0;
            QMetaObject::invokeMethod(sheetItem, "yToPitch", Q_RETURN_ARG(int, pitch),
                                      Q_ARG(double, sheetItem->mapFromScene(spot).y()));
            const QPointF dragEnd(spot.x() + dragBeats * pxPerBeat, spot.y());
            const qint64 wantStart = beat_at(spot);
            const qint64 wantLength = beat_at(dragEnd) - wantStart;
            const int notesBefore = doc->property("currentLineNoteCount").toInt();
            auto check_new = [&](const char *how, qint64 start, qint64 length) -> bool {
                const QVariantMap info = doc->property("inspector").toMap();
                QObject *const added = info.value(QStringLiteral("single")).toBool()
                    ? find_by_id(info.value(QStringLiteral("noteId")).toLongLong())
                    : nullptr;
                if (added == nullptr || added->property("start").toDouble() != double(start)
                    || added->property("length").toLongLong() != length
                    || added->property("pitch").toInt() != pitch
                    || doc->property("undoText").toString() != QStringLiteral("Insert note")) {
                    std::cerr << "sheet interaction: " << how << " did not add the note at beat "
                              << start << ", " << length << " beats, pitch " << pitch << " (got "
                              << (added ? added->property("start").toDouble() : -1) << ", "
                              << (added ? added->property("length").toLongLong() : -1) << ", "
                              << (added ? added->property("pitch").toInt() : -1) << ", undo \""
                              << doc->property("undoText").toString().toStdString() << "\")\n";
                    return false;
                }
                send_key(window, Qt::Key_Z, Qt::ControlModifier);
                pump_events(50);
                if (doc->property("currentLineNoteCount").toInt() != notesBefore) {
                    std::cerr << "sheet interaction: Ctrl+Z did not remove the added note\n";
                    return false;
                }
                return true;
            };
            window->contentItem()->forceActiveFocus();
            // Shift+drag.
            send_mouse(window, spot, QEvent::MouseButtonPress, Qt::LeftButton, Qt::LeftButton,
                       next_time += 1000, Qt::ShiftModifier);
            for (int step = 1; step <= 8; ++step) {
                const QPointF at(spot.x() + (dragEnd.x() - spot.x()) * step / 8.0, spot.y());
                send_mouse(window, at, QEvent::MouseMove, Qt::LeftButton, Qt::NoButton,
                           next_time += 20, Qt::ShiftModifier);
            }
            send_mouse(window, dragEnd, QEvent::MouseButtonRelease, Qt::NoButton, Qt::LeftButton,
                       next_time += 20, Qt::ShiftModifier);
            pump_events(100);
            if (!check_new("Shift+drag", wantStart, wantLength)) {
                return false;
            }
            auto click_at = [&](const QPointF &point,
                                Qt::KeyboardModifiers modifiers = Qt::NoModifier) {
                send_mouse(window, point, QEvent::MouseButtonPress, Qt::LeftButton,
                           Qt::LeftButton, next_time += 1000, modifiers);
                send_mouse(window, point, QEvent::MouseButtonRelease, Qt::NoButton,
                           Qt::LeftButton, next_time += 20, modifiers);
                pump_events(100);
            };
            // Shift+click without a drag: a 4-beat note.
            click_at(spot, Qt::ShiftModifier);
            if (!check_new("Shift+click", wantStart, 4)) {
                return false;
            }
            // The Add note button and one click: a 4-beat note.
            const QPointF buttonCentre =
                addButton->mapToScene(QPointF(addButton->width() / 2.0, addButton->height() / 2.0));
            click_at(buttonCentre);
            if (!addButton->property("checked").toBool()) {
                std::cerr << "sheet interaction: the Add note button did not check\n";
                return false;
            }
            click_at(spot);
            if (addButton->property("checked").toBool()) {
                std::cerr << "sheet interaction: the Add note button stayed checked after a note\n";
                return false;
            }
            if (!check_new("the Add note click", wantStart, 4)) {
                return false;
            }
            // Esc cancels the mode without a note.
            click_at(buttonCentre);
            send_key(window, Qt::Key_Escape, Qt::NoModifier);
            pump_events(50);
            if (addButton->property("checked").toBool()
                || doc->property("currentLineNoteCount").toInt() != notesBefore) {
                std::cerr << "sheet interaction: Esc did not cancel Add note\n";
                return false;
            }
            std::cout << "sheet interaction: notes added" << std::endl;
        }
    }
    // The toolbar fits the window (round R-07, user decision 2026-11-18):
    // when the labels do not fit, the less used buttons show icons only.
    for (const char *name : {"playLineButton", "loopButton", "addNoteButton",
                             "repairTimingButton", "songPropertiesButton"}) {
        auto *const button = root->findChild<QQuickItem *>(QString::fromUtf8(name));
        if (button == nullptr || !button->isVisible()) {
            std::cerr << "sheet interaction: the toolbar button " << name << " is missing\n";
            return false;
        }
        const double right = button->mapToScene(QPointF(button->width(), 0)).x();
        if (right > window->width() + 0.5) {
            std::cerr << "sheet interaction: the toolbar button " << name << " ends at x " << right
                      << ", past the " << window->width() << " px window\n";
            return false;
        }
    }
    // The line type combo shows the current line's type and sets it for
    // every note of the line (user decision 2026-11-15).
    if (QObject *const combo = root->findChild<QObject *>(QStringLiteral("lineTypeCombo"))) {
        QObject *const doc = root->property("songDocument").value<QObject *>();
        const QString lineType = doc->property("currentLineType").toString();
        const QString shown = combo->property("currentValue").toString();
        if (lineType != QStringLiteral("mixed") && shown != lineType) {
            std::cerr << "sheet interaction: the line type combo shows " << shown.toStdString()
                      << " for a " << lineType.toStdString() << " line\n";
            return false;
        }
        const int golden = 1;
        combo->setProperty("currentIndex", golden);
        QMetaObject::invokeMethod(combo, "activated", Q_ARG(int, golden));
        pump_events(50);
        QList<QObject *> line_notes;
        find_current_line_delegates(window, line_notes);
        bool all_golden = !line_notes.isEmpty();
        for (QObject *const note : line_notes) {
            all_golden = all_golden && note->property("type").toString() == QStringLiteral("*");
        }
        if (!all_golden || doc->property("currentLineType").toString() != QStringLiteral("*")
            || combo->property("currentValue").toString() != QStringLiteral("*")) {
            std::cerr << "sheet interaction: choosing Golden in the line type combo did not "
                         "make the line golden (notes golden "
                      << all_golden << ", line type "
                      << doc->property("currentLineType").toString().toStdString()
                      << ", combo " << combo->property("currentValue").toString().toStdString()
                      << ", notes " << line_notes.size() << ")\n";
            return false;
        }
    } else {
        std::cerr << "sheet interaction: the line type combo was not found\n";
        return false;
    }

    // Rubber band on the empty pitch area: a fresh grab is not a takeover,
    // so the band must still grow (TakeOverForbidden only blocks steals).
    // The press point is scanned on a grid until it sits on no visible
    // note delegate of any line, because whole-song painting covers more
    // of the pitch area than the current line alone.
    QList<QObject *> all_notes;
    std::function<void(QQuickItem *)> collect_notes = [&](QQuickItem *item) {
        for (QQuickItem *const child : item->childItems()) {
            const QVariant note_id = child->property("noteId");
            if (live_delegate(child) && note_id.isValid() && note_id.toLongLong() >= 0
                && child->isVisible()) {
                all_notes.append(child);
            }
            collect_notes(child);
        }
    };
    collect_notes(window->contentItem());
    auto covers = [&](const QPointF &point) -> bool {
        for (QObject *note : all_notes) {
            auto *const item = qobject_cast<QQuickItem *>(note);
            const QRectF rect(item->mapToScene(QPointF(0, 0)),
                              QSizeF(item->width(), item->height()));
            if (rect.adjusted(-4, -4, 4, 4).contains(point)) {
                return true;
            }
        }
        return false;
    };
    QPointF band_press(0, 0);
    bool found_empty = false;
    // The scan runs inside the pitch area of the sheet, computed from the
    // SheetBackground's own geometry properties (the ruler, lyrics, gap,
    // waveform and activity lanes sit outside it).
    auto *const sheet_item = qobject_cast<QQuickItem *>(bg);
    if (sheet_item != nullptr) {
        const qreal gutter = bg->property("gutterWidth").toReal();
        const qreal ruler = bg->property("rulerHeight").toReal();
        qreal below = ruler;
        if (bg->property("showLyricsLane").toBool()) {
            below += bg->property("lyricsHeight").toReal()
                + bg->property("gapHeight").toReal();
        }
        below += bg->property("waveformHeight").toReal()
            + bg->property("activityHeight").toReal();
        const qreal pitch_bottom = sheet_item->height() - below;
        const qreal pitch_top = ruler;
        for (qreal y = pitch_top + 10; y <= pitch_bottom - 10 && !found_empty; y += 15) {
            for (qreal x = gutter + 10; x < sheet_item->width() - 10; x += 16) {
                const QPointF scene_point = sheet_item->mapToScene(QPointF(x, y));
                if (!covers(scene_point)) {
                    band_press = scene_point;
                    found_empty = true;
                    break;
                }
            }
        }
    }
    if (!found_empty) {
        std::cerr << "sheet interaction: no empty pitch point for the rubber band\n";
        return false;
    }
    send_mouse(window, band_press, QEvent::MouseButtonPress, Qt::LeftButton, Qt::LeftButton,
               240);
    for (int step = 1; step <= 8; step++) {
        send_mouse(window, band_press + QPointF(step * 8.0, step * 2.0), QEvent::MouseMove,
                   Qt::LeftButton, Qt::NoButton, 240 + step * 20);
    }
    const bool band_grew = band_showing();
    send_mouse(window, band_press + QPointF(64, 16), QEvent::MouseButtonRelease, Qt::NoButton,
               Qt::LeftButton, 420);
    pump_events(50);
    if (!band_grew) {
        std::cerr << "sheet interaction: the rubber band did not grow on empty area\n";
        return false;
    }

    // Wheel gestures (UI_SPEC 3.2): Ctrl+wheel zooms x1.25 per step around
    // the cursor, a plain wheel step scrolls time, Shift+wheel scrolls the
    // pitch range one row.
    const qreal pxb = bg->property("pxPerBeat").toReal();
    const qreal startb = bg->property("startBeat").toReal();
    const qreal ptop = bg->property("pitchTop").toReal();
    for (int step = 0; step < 3; step++) {
        send_wheel(window, QPointF(700, 300), QPoint(0, 120), Qt::ControlModifier);
    }
    send_wheel(window, QPointF(700, 300), QPoint(0, -120), Qt::NoModifier);
    send_wheel(window, QPointF(700, 300), QPoint(0, -120), Qt::NoModifier);
    send_wheel(window, QPointF(700, 300), QPoint(0, 120), Qt::ShiftModifier);
    const qreal pxb_after = bg->property("pxPerBeat").toReal();
    const qreal startb_after = bg->property("startBeat").toReal();
    const qreal ptop_after = bg->property("pitchTop").toReal();
    // Three steps zoom x1.953125, capped at the viewport's maximum of 40 px
    // per beat (MAX_PX_PER_BEAT in controller/viewport.rs).
    const qreal pxb_wanted = std::min(pxb * 1.953125, 40.0);
    if (qAbs(pxb_after - pxb_wanted) > pxb * 0.01) {
        std::cerr << "sheet interaction: Ctrl+wheel did not zoom x1.25 per step ("
                  << pxb << " -> " << pxb_after << ")\n";
        return false;
    }
    if (startb_after == startb) {
        std::cerr << "sheet interaction: the plain wheel did not scroll time\n";
        return false;
    }
    if (ptop_after != ptop + 1) {
        std::cerr << "sheet interaction: Shift+wheel did not scroll one pitch row ("
                  << ptop << " -> " << ptop_after << ")\n";
        return false;
    }

    // The horizontal scrollbar exists and tracks the view (recorded spec
    // deviation, user decision 2026-11-15).
    QObject *const bar = root->findChild<QObject *>(QStringLiteral("sheetScrollBar"));
    if (bar == nullptr) {
        std::cerr << "sheet interaction: no sheetScrollBar object\n";
        return false;
    }
    if (bar->property("size").toReal() <= 0.0 || bar->property("size").toReal() > 1.0) {
        std::cerr << "sheet interaction: the scrollbar handle size is out of range\n";
        return false;
    }
    // A phrase end marker with room to move follows the pointer: the
    // preview beat is the beat under the pointer's travel from the press,
    // rounded and clamped, and the release commits it. Songs without a
    // movable marker skip this step.
    // The marker travel in whole beats: at least two beats and at least
    // 30 px, so the drag passes the drag threshold at any zoom.
    auto marker_beats = [&](QQuickItem *) -> double {
        const double pxPerBeat = std::max(0.001, bg->property("pxPerBeat").toDouble());
        return std::max(2.0, std::ceil(30.0 / pxPerBeat));
    };
    // The marker must lie in the visible sheet: right of the gutter (the
    // sheet left of it sits clipped under the lines pane) and left of the
    // sheet's right edge.
    auto *const bgItem = qobject_cast<QQuickItem *>(bg);
    const double sheetLeft =
        bgItem->mapToScene(QPointF(bg->property("gutterWidth").toDouble() + 2.0, 0)).x();
    const double sheetRight = bgItem->mapToScene(QPointF(bgItem->width() - 2.0, 0)).x();
    auto find_marker = [&]() -> QQuickItem * {
        QQuickItem *found = nullptr;
        std::function<void(QQuickItem *)> walk = [&](QQuickItem *item) {
            for (QQuickItem *const child : item->childItems()) {
                // Finite bounds at least two beats apart, and the marker
                // plus two beats of travel inside the window.
                const double min = child->property("min").toDouble();
                const double max = child->property("max").toDouble();
                const double sceneX = child->mapToScene(QPointF(child->width() / 2, 0)).x();
                const double travel =
                    marker_beats(child) * bg->property("pxPerBeat").toDouble();
                const double beat = child->property("beat").toDouble();
                if (found == nullptr && child->property("previewBeat").isValid()
                    && child->isVisible() && std::isfinite(min) && std::isfinite(max)
                    && beat >= min && beat + marker_beats(child) <= max
                    && sceneX > sheetLeft && sceneX + travel < sheetRight) {
                    found = child;
                }
                walk(child);
            }
        };
        walk(window->contentItem());
        return found;
    };
    if (QQuickItem *const marker = find_marker()) {
        const qint64 markerId = marker->property("rowId").toLongLong();
        const double beatBefore = marker->property("beat").toDouble();
        const double maxBeat = marker->property("max").toDouble();
        const double pxPerBeat = bg->property("pxPerBeat").toDouble();
        const double wantedBeat = std::min(maxBeat, beatBefore + marker_beats(marker));
        const QPointF from = marker->mapToScene(QPointF(marker->width() / 2, 40.0));
        const QPointF to = from + QPointF((wantedBeat - beatBefore) * pxPerBeat, 0.0);
        send_mouse(window, from, QEvent::MouseButtonPress, Qt::LeftButton, Qt::LeftButton,
                   next_time += 1000);
        for (int step = 1; step <= 8; step++) {
            send_mouse(window, from + (to - from) * (step / 8.0), QEvent::MouseMove,
                       Qt::LeftButton, Qt::NoButton, next_time += 20);
        }
        const double preview = marker->property("previewBeat").toDouble();
        send_mouse(window, to, QEvent::MouseButtonRelease, Qt::NoButton, Qt::LeftButton,
                   next_time += 20);
        pump_events(50);
        if (preview != wantedBeat) {
            std::cerr << "sheet interaction: the phrase end preview is beat " << preview
                      << ", the pointer is at beat " << wantedBeat << "\n";
            return false;
        }
        double committed = -1.0;
        std::function<void(QQuickItem *)> walk = [&](QQuickItem *item) {
            for (QQuickItem *const child : item->childItems()) {
                if (child->property("previewBeat").isValid()
                    && child->property("rowId").toLongLong() == markerId) {
                    committed = child->property("beat").toDouble();
                }
                walk(child);
            }
        };
        walk(window->contentItem());
        if (committed != wantedBeat) {
            std::cerr << "sheet interaction: the phrase end committed beat " << committed
                      << ", wanted " << wantedBeat << "\n";
            return false;
        }
    }
    std::cout << "sheet interaction: ok" << std::endl;
    return true;
}

bool usdx_playhead_check(const QQmlApplicationEngine &engine) {
    QObject *const root = selftest_root(engine);
    if (root == nullptr) {
        return false;
    }
    auto *const window = qobject_cast<QQuickWindow *>(root);
    QObject *const bg = root->findChild<QObject *>(QStringLiteral("sheetBackground"));
    QObject *const player = root->findChild<QObject *>(QStringLiteral("player"));
    QObject *const document = root->property("songDocument").value<QObject *>();
    auto *const playhead = root->findChild<QQuickItem *>(QStringLiteral("playhead"));
    auto *const strip = root->findChild<QQuickItem *>(QStringLiteral("waveformSeekStrip"));
    if (window == nullptr || bg == nullptr || player == nullptr || document == nullptr ||
        playhead == nullptr || strip == nullptr) {
        std::cerr << "playhead: a sheet object is missing (window, sheetBackground, player, "
                     "songDocument, playhead or waveformSeekStrip)\n";
        return false;
    }
    const double bpm = document->property("bpm").toDouble();
    const double gapMs = document->property("gapMs").toDouble();
    if (bpm <= 0.0) {
        std::cout << "playhead: skipped (the song has no BPM)" << std::endl;
        return true;
    }
    // The ms a sheet x maps to, through the SheetBackground's own axis.
    auto ms_at = [&](double sheetX) -> double {
        double beat = 0.0;
        QMetaObject::invokeMethod(bg, "xToBeat", Q_RETURN_ARG(double, beat),
                                  Q_ARG(double, sheetX));
        return std::max(0.0, gapMs + beat * 15000.0 / bpm);
    };
    auto *const bgItem = qobject_cast<QQuickItem *>(bg);
    const double gutter = bg->property("gutterWidth").toDouble();
    // A press in the waveform lane seeks there, a drag scrubs.
    // Passive notifications of the earlier checks (a save, a refused edit)
    // sit at the bottom of the window over the waveform lane for 2 to 4 s;
    // they are closed first, as a user would wait for them.
    for (int shown = 0; shown < 5; shown++) {
        QVariant ignored;
        QMetaObject::invokeMethod(root, "hidePassiveNotification",
                                  Q_RETURN_ARG(QVariant, ignored), Q_ARG(QVariant, QVariant(0)));
    }
    pump_events(500);
    const QPointF pressLocal(gutter + (strip->width() - gutter) * 0.4, strip->height() / 2);
    const QPointF press = strip->mapToScene(pressLocal);
    send_mouse(window, press, QEvent::MouseButtonPress, Qt::LeftButton, Qt::LeftButton, 1000);
    const double wanted = ms_at(bgItem->mapFromScene(press).x());
    if (std::abs(player->property("positionMs").toDouble() - wanted) > 1.0) {
        std::cerr << "playhead: a press in the waveform lane did not seek to " << wanted
                  << " ms, the position is " << player->property("positionMs").toDouble()
                  << " ms\n";
        return false;
    }
    const QPointF dragged = press + QPointF(60.0, 0.0);
    send_mouse(window, press + QPointF(20.0, 0.0), QEvent::MouseMove, Qt::LeftButton,
               Qt::NoButton, 1010);
    send_mouse(window, dragged, QEvent::MouseMove, Qt::LeftButton, Qt::NoButton, 1020);
    const double wantedDrag = ms_at(bgItem->mapFromScene(dragged).x());
    if (std::abs(player->property("positionMs").toDouble() - wantedDrag) > 1.0) {
        std::cerr << "playhead: dragging in the waveform lane did not scrub to " << wantedDrag
                  << " ms, the position is " << player->property("positionMs").toDouble()
                  << " ms\n";
        return false;
    }
    send_mouse(window, dragged, QEvent::MouseButtonRelease, Qt::NoButton, Qt::LeftButton, 1030);
    pump_events(50);
    // The playhead line stands where the pointer let go.
    const double playheadX = playhead->mapToScene(QPointF(playhead->width() / 2, 0)).x();
    if (!playhead->isVisible() || std::abs(playheadX - dragged.x()) > 2.0) {
        std::cerr << "playhead: the line is not under the pointer (visible "
                  << playhead->isVisible() << ", x " << playheadX << ", pointer "
                  << dragged.x() << ")\n";
        return false;
    }
    // Following the playback makes the line being sung the current line.
    if (document->property("lineCount").toInt() >= 2) {
        QMetaObject::invokeMethod(document, "goToLine", Q_ARG(int, 1));
        const double secondStart = document->property("currentLineStartMs").toDouble();
        QMetaObject::invokeMethod(document, "goToLine", Q_ARG(int, 0));
        QMetaObject::invokeMethod(document, "followPlayback", Q_ARG(double, secondStart + 1.0));
        pump_events(50);
        if (document->property("currentLine").toInt() != 1) {
            std::cerr << "playhead: following the playback did not reach the second line\n";
            return false;
        }
        QMetaObject::invokeMethod(document, "goToLine", Q_ARG(int, 0));
        pump_events(50);
    }
    // The lines pane keeps its scroll position when the selection changes
    // (a long song scrolled to a late line must not jump back to line 1).
    if (QObject *const list = root->findChild<QObject *>(QStringLiteral("linesList"));
        list != nullptr && document->property("lineCount").toInt() >= 40) {
        QMetaObject::invokeMethod(document, "goToLine",
                                  Q_ARG(int, document->property("lineCount").toInt() - 1));
        pump_events(100);
        const double scrolled = list->property("contentY").toDouble();
        QMetaObject::invokeMethod(document, "clearSelection");
        pump_events(100);
        const double after = list->property("contentY").toDouble();
        if (scrolled <= 0.0 || std::abs(after - scrolled) > 1.0) {
            std::cerr << "playhead: the lines pane scrolled from " << scrolled << " to " << after
                      << " on a selection change\n";
            return false;
        }
        QMetaObject::invokeMethod(document, "goToLine", Q_ARG(int, 0));
        pump_events(50);
    }
    std::cout << "playhead: ok" << std::endl;
    return true;
}

// Checks the text editing of task P6-02 and round R-06 through real key and
// mouse events: a wide enough note shows its syllable inside, the lyrics
// lane's Edit line text button and Ctrl+E open the line text editor in the
// lyrics lane with the current line's text, its preview chips sit under
// their notes, typing previews, Enter applies one undo step that Ctrl+Z
// takes back, an added
// word splits a note (when the line's last note is long enough), a double
// click on a note opens the inline syllable field over its lyric label,
// Enter commits it with the word space kept, Tab moves it to the next
// note, and a double click on the lyric label opens the field too, where
// Esc cancels. Prints "text
// editing: ok", or "text editing: skipped" for a read-only song or an empty
// first line.
bool usdx_text_edit_check(const QQmlApplicationEngine &engine) {
    QObject *const root = selftest_root(engine);
    if (root == nullptr) {
        return false;
    }
    auto *const window = qobject_cast<QQuickWindow *>(root);
    QObject *const document = root->property("songDocument").value<QObject *>();
    QObject *const dialog = root->findChild<QObject *>(QStringLiteral("lineTextEditor"));
    auto *const editButton = root->findChild<QQuickItem *>(QStringLiteral("lyricsEditButton"));
    auto *const lineField = root->findChild<QQuickItem *>(QStringLiteral("lineTextField"));
    auto *const inlineField =
        root->findChild<QQuickItem *>(QStringLiteral("inlineSyllableField"));
    auto *const lyrics = root->findChild<QQuickItem *>(QStringLiteral("lyricsLaneArea"));
    if (window == nullptr || document == nullptr || dialog == nullptr || lineField == nullptr
        || inlineField == nullptr || lyrics == nullptr || editButton == nullptr) {
        std::cerr << "text editing: an object is missing (window, songDocument, "
                     "lineTextEditor, lineTextField, inlineSyllableField, lyricsLaneArea or "
                     "lyricsEditButton)\n";
        return false;
    }
    if (root->findChild<QObject *>(QStringLiteral("lineTextDialog")) != nullptr) {
        std::cerr << "text editing: the Edit line dialog still exists\n";
        return false;
    }
    if (document->property("readOnly").toBool()) {
        std::cout << "text editing: skipped (the song is read-only)" << std::endl;
        return true;
    }
    QMetaObject::invokeMethod(document, "goToLine", Q_ARG(int, 0));
    QMetaObject::invokeMethod(document, "clearSelection");
    pump_events(100);
    // The earlier checks leave the view wherever their gestures ended; the
    // first line's start is scrolled into view.
    if (QObject *const sheetObject = root->findChild<QObject *>(QStringLiteral("sheetBackground"));
        sheetObject != nullptr && document->property("bpm").toDouble() > 0.0) {
        const double lineBeat = (document->property("currentLineStartMs").toDouble()
                                 - document->property("gapMs").toDouble())
            * document->property("bpm").toDouble() / 15000.0;
        QMetaObject::invokeMethod(sheetObject, "scrollToBeat", Q_ARG(double, lineBeat - 1.0));
        pump_events(100);
    }
    const int notes = document->property("currentLineNoteCount").toInt();
    const QString original = document_text(document, "lineText", 0);
    if (notes < 1 || original.isEmpty()) {
        std::cout << "text editing: skipped (the first line has no text)" << std::endl;
        return true;
    }
    // No text input may hold the focus, or the shortcuts stand back.
    window->contentItem()->forceActiveFocus();
    pump_events(50);

    // A note at least 30 px wide and 10 px high shows its syllable inside.
    {
        QList<QObject *> current;
        find_current_line_delegates(window, current);
        bool checked = false;
        for (QObject *const candidate : current) {
            auto *const item = qobject_cast<QQuickItem *>(candidate);
            if (item->width() < 30.0 || item->height() < 10.0) {
                continue;
            }
            auto *const label = candidate->findChild<QQuickItem *>(QStringLiteral("noteSyllable"));
            const QString wanted = candidate->property("text").toString().trimmed();
            if (label == nullptr || !label->isVisible()
                || label->property("text").toString() != wanted) {
                std::cerr << "text editing: a " << item->width() << " px note does not show \""
                          << wanted.toStdString() << "\" inside (label "
                          << (label ? label->property("text").toString().toStdString() : "missing")
                          << ")\n";
                return false;
            }
            checked = true;
            break;
        }
        if (!checked) {
            std::cout << "text editing: skipped the note syllable (no note is 30 px wide)"
                      << std::endl;
        }
    }

    // The Edit line text button in the lyrics lane's gutter opens the
    // editor; its chips sit under their notes; Esc closes it unchanged.
    {
        const QPointF centre =
            editButton->mapToScene(QPointF(editButton->width() / 2.0, editButton->height() / 2.0));
        send_mouse(window, centre, QEvent::MouseButtonPress, Qt::LeftButton, Qt::LeftButton,
                   40000);
        send_mouse(window, centre, QEvent::MouseButtonRelease, Qt::NoButton, Qt::LeftButton,
                   40010);
        pump_events(400);
        if (!dialog->property("visible").toBool()
            || lineField->property("text").toString() != original) {
            std::cerr << "text editing: the Edit line text button did not open the editor with "
                         "the line's text\n";
            return false;
        }
        QList<QObject *> current;
        find_current_line_delegates(window, current);
        int aligned = 0;
        for (QQuickItem *const chip :
             find_items_named(window, QStringLiteral("lineTextChip"))) {
            if (!chip->isVisible()) {
                continue;
            }
            const double beat = chip->property("beat").toDouble();
            for (QObject *const candidate : current) {
                auto *const item = qobject_cast<QQuickItem *>(candidate);
                if (candidate->property("start").toDouble() != beat) {
                    continue;
                }
                const double noteX = item->mapToScene(QPointF(0, 0)).x();
                const double chipX = chip->mapToScene(QPointF(0, 0)).x();
                if (noteX < 0.0 || noteX > window->width()) {
                    continue;
                }
                if (std::abs(noteX - chipX) > 1.5) {
                    std::cerr << "text editing: the chip at beat " << beat << " sits at x "
                              << chipX << ", its note at " << noteX << "\n";
                    return false;
                }
                ++aligned;
            }
        }
        if (aligned == 0) {
            std::cerr << "text editing: no preview chip lies under an on-screen note\n";
            return false;
        }
        send_key(window, Qt::Key_Escape, Qt::NoModifier);
        pump_events(200);
        if (dialog->property("visible").toBool()
            || document_text(document, "lineText", 0) != original) {
            std::cerr << "text editing: Esc did not close the editor unchanged\n";
            return false;
        }
        window->contentItem()->forceActiveFocus();
        pump_events(50);
    }

    // Ctrl+E opens the editor with the line's text.
    auto open_dialog = [&]() -> bool {
        send_key(window, Qt::Key_E, Qt::ControlModifier);
        pump_events(400);
        if (!dialog->property("visible").toBool()) {
            std::cerr << "text editing: Ctrl+E did not open the line text editor\n";
            return false;
        }
        if (lineField->property("text").toString() != original) {
            std::cerr << "text editing: the editor field shows \""
                      << lineField->property("text").toString().toStdString()
                      << "\" instead of \"" << original.toStdString() << "\"\n";
            return false;
        }
        return true;
    };
    if (!open_dialog()) {
        return false;
    }
    // Typing previews; Enter applies one undo step.
    send_key(window, Qt::Key_End, Qt::NoModifier);
    send_text(window, QStringLiteral("zz"));
    const QVariantMap preview = dialog->property("preview").toMap();
    if (!preview.value(QStringLiteral("canApply")).toBool()
        || !preview.value(QStringLiteral("changed")).toBool()) {
        std::cerr << "text editing: the preview of a changed syllable cannot apply\n";
        return false;
    }
    send_key(window, Qt::Key_Return, Qt::NoModifier);
    pump_events(400);
    if (dialog->property("visible").toBool()) {
        std::cerr << "text editing: Enter did not apply and close the editor\n";
        return false;
    }
    if (document_text(document, "lineText", 0) != original + QStringLiteral("zz")
        || document->property("undoText").toString() != QStringLiteral("Edit line text")) {
        std::cerr << "text editing: the applied line reads \""
                  << document_text(document, "lineText", 0).toStdString() << "\" (undo \""
                  << document->property("undoText").toString().toStdString() << "\")\n";
        return false;
    }
    send_key(window, Qt::Key_Z, Qt::ControlModifier);
    if (document_text(document, "lineText", 0) != original) {
        std::cerr << "text editing: Ctrl+Z did not take the line text back\n";
        return false;
    }
    // An added word splits a note when the plan allows it.
    {
        QString json;
        QMetaObject::invokeMethod(document, "previewLineText", Q_RETURN_ARG(QString, json),
                                  Q_ARG(int, 0), Q_ARG(QString, original + QStringLiteral(" zz")),
                                  Q_ARG(QString, QString()));
        const QJsonObject wordPreview = QJsonDocument::fromJson(json.toUtf8()).object();
        if (wordPreview.value(QStringLiteral("canApply")).toBool()) {
            window->contentItem()->forceActiveFocus();
            if (!open_dialog()) {
                return false;
            }
            send_key(window, Qt::Key_End, Qt::NoModifier);
            send_text(window, QStringLiteral(" zz"));
            send_key(window, Qt::Key_Return, Qt::NoModifier);
            pump_events(400);
            if (document->property("currentLineNoteCount").toInt() != notes + 1) {
                std::cerr << "text editing: an added word did not split a note ("
                          << document->property("currentLineNoteCount").toInt() << " notes, "
                          << notes + 1 << " wanted)\n";
                return false;
            }
            send_key(window, Qt::Key_Z, Qt::ControlModifier);
            if (document->property("currentLineNoteCount").toInt() != notes) {
                std::cerr << "text editing: Ctrl+Z did not merge the split back\n";
                return false;
            }
        } else {
            std::cout << "text editing: the added-word split skipped (the last note is too "
                         "short)"
                      << std::endl;
        }
    }

    // A double click on a note opens the inline field with its syllable.
    window->contentItem()->forceActiveFocus();
    pump_events(50);
    QList<QObject *> delegates;
    find_current_line_delegates(window, delegates);
    // The note's centre must lie in the visible sheet: right of the gutter
    // (a note left of the view sits clipped under the lines pane) and inside
    // the pitch rows.
    auto *const sheet = root->findChild<QQuickItem *>(QStringLiteral("sheetBackground"));
    if (sheet == nullptr) {
        std::cerr << "text editing: no sheetBackground item\n";
        return false;
    }
    const double gutter = sheet->property("gutterWidth").toDouble();
    const double pitchTop = sheet->property("rulerHeight").toDouble();
    const double pitchBottom =
        sheet->height() - sheet->property("lyricsHeight").toDouble()
        - sheet->property("gapHeight").toDouble() - sheet->property("waveformHeight").toDouble()
        - sheet->property("activityHeight").toDouble();
    QQuickItem *target = nullptr;
    for (QObject *const candidate : delegates) {
        auto *const item = qobject_cast<QQuickItem *>(candidate);
        const QPointF centre = sheet->mapFromItem(
            item, QPointF(item->width() / 2, item->height() / 2));
        if (centre.x() > gutter + 2.0 && centre.x() < sheet->width() - 2.0
            && centre.y() > pitchTop && centre.y() < pitchBottom && item->width() >= 4.0) {
            target = item;
            break;
        }
    }
    if (target == nullptr) {
        std::cout << "text editing: skipped the inline field (no note of the first line in view)"
                  << std::endl;
        return true;
    }
    const std::int64_t noteId = target->property("noteId").toLongLong();
    const QString syllable = document_text(document, "syllableForEditing", noteId);
    // The commits and undos below reset the notes model, which destroys
    // and recreates the delegate, and the view may scroll between the
    // clicks: the note's item is re-collected by id and its geometry
    // re-read for every click after a commit (a captured QQuickItem of an
    // earlier model generation is a zombie with stale geometry).
    auto note_item = [&]() -> QQuickItem * {
        QList<QObject *> current;
        find_current_line_delegates(window, current);
        for (QObject *const candidate : current) {
            if (candidate->property("noteId").toLongLong() == noteId) {
                return qobject_cast<QQuickItem *>(candidate);
            }
        }
        return nullptr;
    };
    const QPointF noteCentre =
        target->mapToScene(QPointF(target->width() / 2, target->height() / 2));
    send_double_click(window, noteCentre, 50000);
    if (!inlineField->isVisible() || inlineField->property("noteId").toLongLong() != noteId
        || inlineField->property("text").toString() != syllable) {
        std::cerr << "text editing: a double click on a note did not open the inline field "
                     "with its syllable (note "
                  << noteId << " at " << noteCentre.x() << "," << noteCentre.y()
                  << ", selected "
                  << document->property("inspector").toMap().value(QStringLiteral("noteId"))
                         .toLongLong()
                  << ", field visible " << inlineField->isVisible() << " for note "
                  << inlineField->property("noteId").toLongLong() << ", text \""
                  << inlineField->property("text").toString().toStdString() << "\")\n";
        return false;
    }
    send_key(window, Qt::Key_End, Qt::NoModifier);
    send_text(window, QStringLiteral("q"));
    send_key(window, Qt::Key_Return, Qt::NoModifier);
    pump_events(100);
    if (inlineField->isVisible()
        || document_text(document, "syllableForEditing", noteId) != syllable + QStringLiteral("q")
        || document->property("undoText").toString() != QStringLiteral("Edit syllable")) {
        std::cerr << "text editing: Enter did not commit the inline syllable (now \""
                  << document_text(document, "syllableForEditing", noteId).toStdString()
                  << "\")\n";
        return false;
    }
    send_key(window, Qt::Key_Z, Qt::ControlModifier);
    if (document_text(document, "syllableForEditing", noteId) != syllable) {
        std::cerr << "text editing: Ctrl+Z did not take the inline syllable back\n";
        return false;
    }
    // Tab commits and moves the field to the next note of the line (the
    // last note keeps the field closed). The commit and the undo above
    // reset the notes model, so the note's item and the click point are
    // re-read.
    QQuickItem *const tabItem = note_item();
    if (tabItem == nullptr) {
        std::cout << "text editing: skipped the Tab step (the note left the view)" << std::endl;
        return true;
    }
    const QPointF tabCentre = tabItem->mapToScene(
        QPointF(tabItem->width() / 2, tabItem->height() / 2));
    send_double_click(window, tabCentre, 55000);
    send_key(window, Qt::Key_Tab, Qt::NoModifier);
    pump_events(100);
    if (inlineField->isVisible() && inlineField->property("noteId").toLongLong() == noteId) {
        std::cerr << "text editing: Tab did not move the inline field to the next note\n";
        return false;
    }
    if (inlineField->isVisible()) {
        send_key(window, Qt::Key_Escape, Qt::NoModifier);
    }
    if (document_text(document, "syllableForEditing", noteId) != syllable) {
        std::cerr << "text editing: Tab changed an untouched syllable\n";
        return false;
    }
    // A double click on the lyric label opens the field; Esc cancels.
    // The label's x, kept inside the visible sheet: a long note can start
    // left of it, under the gutter. The Tab commit reset the notes model,
    // so the note's item and the click point are re-read.
    QQuickItem *const labelItem = note_item();
    if (labelItem == nullptr) {
        std::cout << "text editing: skipped the label step (the note left the view)" << std::endl;
        return true;
    }
    const double laneLeft = lyrics->mapToScene(QPointF(2.0, 0)).x();
    const QPointF label(std::max(labelItem->mapToScene(QPointF(1.0, 0.0)).x(), laneLeft),
                        lyrics->mapToScene(QPointF(0, lyrics->height() / 2)).y());
    send_double_click(window, label, 60000);
    if (!inlineField->isVisible()) {
        auto *const sheetItem = root->findChild<QQuickItem *>(QStringLiteral("sheetBackground"));
        double beat = 0.0;
        QMetaObject::invokeMethod(sheetItem, "xToBeat", Q_RETURN_ARG(double, beat),
                                  Q_ARG(double, sheetItem->mapFromScene(label).x()));
        std::int64_t hit = -1;
        QMetaObject::invokeMethod(document, "noteAtLyricBeat", Q_RETURN_ARG(std::int64_t, hit),
                                  Q_ARG(double, beat));
        std::cerr << "text editing: a double click on a lyric label did not open the inline "
                     "field (at "
                  << label.x() << "," << label.y() << ", beat " << beat << ", note " << hit
                  << ", selected "
                  << document->property("inspector").toMap().value(QStringLiteral("count")).toInt()
                  << ")\n";
        return false;
    }
    const std::int64_t labelNote = inlineField->property("noteId").toLongLong();
    const QString labelSyllable = document_text(document, "syllableForEditing", labelNote);
    send_text(window, QStringLiteral("w"));
    send_key(window, Qt::Key_Escape, Qt::NoModifier);
    pump_events(100);
    if (inlineField->isVisible()
        || document_text(document, "syllableForEditing", labelNote) != labelSyllable) {
        std::cerr << "text editing: Esc did not cancel the inline field\n";
        return false;
    }
    std::cout << "text editing: ok" << std::endl;
    return true;
}

// Checks the song end features (user decisions 2026-11-15) through real
// input: the time scroll stops at 0:00 and 2 s after the song end, End
// moves the playhead to the song end and Home back to 0:00, the ruler
// carries no End song here button (user decision 2026-12-14), the main
// menu's End Song at Playhead writes #END at the playhead, removes the notes
// after it and shades the area behind it (Ctrl+Z restores both), and a note drag
// shows the dashed guides at the landing position's lower corners down to
// the sheet's bottom. Prints "song end: ok", or "song end: skipped" for a
// read-only song or one without a tempo.
bool usdx_song_end_check(const QQmlApplicationEngine &engine) {
    QObject *const root = selftest_root(engine);
    if (root == nullptr) {
        return false;
    }
    auto *const window = qobject_cast<QQuickWindow *>(root);
    QObject *const document = root->property("songDocument").value<QObject *>();
    QObject *const player = root->findChild<QObject *>(QStringLiteral("player"));
    auto *const bg = root->findChild<QQuickItem *>(QStringLiteral("sheetBackground"));
    auto *const endArea = root->findChild<QQuickItem *>(QStringLiteral("songEndArea"));
    if (window == nullptr || document == nullptr || player == nullptr || bg == nullptr
        || endArea == nullptr) {
        std::cerr << "song end: an object is missing (window, songDocument, player, "
                     "sheetBackground or songEndArea)\n";
        return false;
    }
    if (root->findChild<QQuickItem *>(QStringLiteral("endSongButton")) != nullptr) {
        std::cerr << "song end: the ruler still carries the End song here button\n";
        return false;
    }
    const double bpm = document->property("bpm").toDouble();
    if (bpm <= 0.0 || document->property("readOnly").toBool()) {
        std::cout << "song end: skipped (read-only or no tempo)" << std::endl;
        return true;
    }
    const double gapMs = document->property("gapMs").toDouble();
    const double msPerBeat = 15000.0 / bpm;
    auto view_end = [&]() {
        return bg->property("startBeat").toDouble()
            + (bg->width() - bg->property("gutterWidth").toDouble())
                  / bg->property("pxPerBeat").toDouble();
    };
    window->contentItem()->forceActiveFocus();
    QMetaObject::invokeMethod(document, "goToLine", Q_ARG(int, 0));
    pump_events(100);
    // The scroll stops at both bounds: 0:00 and 2 s after the song end.
    const double minBeat = bg->property("minBeat").toDouble();
    const double maxBeat = bg->property("maxBeat").toDouble();
    if (std::abs(minBeat - (0.0 - gapMs) / msPerBeat) > 1e-6) {
        std::cerr << "song end: the scroll starts at beat " << minBeat << ", not at 0:00\n";
        return false;
    }
    const QPointF centre = bg->mapToScene(QPointF(bg->width() * 0.6, bg->height() * 0.4));
    // Wheels in one direction until the view stops moving (a long song
    // needs many steps), at most 2000 steps.
    auto wheel_until_still = [&](int notches) {
        for (int step = 0; step < 2000; step++) {
            const double before = bg->property("startBeat").toDouble();
            send_wheel(window, centre, QPoint(0, 120 * notches), Qt::NoModifier);
            if (bg->property("startBeat").toDouble() == before) {
                break;
            }
        }
    };
    wheel_until_still(-50);
    // A view wider than the bounds starts at 0:00 and may end past them.
    const bool wider = view_end() - bg->property("startBeat").toDouble() >= maxBeat - minBeat;
    if (wider ? std::abs(bg->property("startBeat").toDouble() - minBeat) > 1e-6
              : view_end() > maxBeat + 1e-6) {
        std::cerr << "song end: the view scrolled to beat " << view_end() << " past the bound "
                  << maxBeat << "\n";
        return false;
    }
    wheel_until_still(50);
    if (std::abs(bg->property("startBeat").toDouble() - minBeat) > 1e-6) {
        std::cerr << "song end: the view stops at beat " << bg->property("startBeat").toDouble()
                  << ", not at 0:00 (beat " << minBeat << ")\n";
        return false;
    }
    // End moves the playhead to the song end, Home back to 0:00.
    double endTarget = 0.0;
    QMetaObject::invokeMethod(document, "songEndTargetMs", Q_RETURN_ARG(double, endTarget),
                              Q_ARG(double, player->property("durationMs").toDouble()));
    send_key(window, Qt::Key_End, Qt::NoModifier);
    if (std::abs(player->property("positionMs").toDouble() - endTarget) > 1.0
        || view_end() < (endTarget - gapMs) / msPerBeat) {
        std::cerr << "song end: End moved the playhead to "
                  << player->property("positionMs").toDouble() << " ms (wanted " << endTarget
                  << ") and the view to beat " << view_end() << "\n";
        return false;
    }
    send_key(window, Qt::Key_Home, Qt::NoModifier);
    if (player->property("positionMs").toDouble() != 0.0
        || std::abs(bg->property("startBeat").toDouble() - minBeat) > 1e-6) {
        std::cerr << "song end: Home did not return to 0:00\n";
        return false;
    }
    // End song here 1 ms after the last line's first note starts: the
    // line keeps that note and loses the ones after it.
    const int lines = document->property("lineCount").toInt();
    QMetaObject::invokeMethod(document, "goToLine", Q_ARG(int, lines - 1));
    pump_events(50);
    const double lineStart = document->property("currentLineStartMs").toDouble();
    const int notesBefore = document->property("currentLineNoteCount").toInt();
    const double endBefore = document->property("endMs").toDouble();
    const double cutMs = std::ceil(lineStart) + 1.0;
    QMetaObject::invokeMethod(player, "seekMs", Q_ARG(double, cutMs));
    pump_events(50);
    if (notesBefore >= 2) {
        if (!trigger_action(root, "endSongAction")) {
            return false;
        }
        pump_events(100);
        if (document->property("endMs").toDouble() != cutMs
            || document->property("undoText").toString() != QStringLiteral("End song here")) {
            std::cerr << "song end: End song here wrote #END "
                      << document->property("endMs").toDouble() << " (wanted " << cutMs
                      << ")\n";
            return false;
        }
        if (document->property("currentLineNoteCount").toInt() >= notesBefore) {
            std::cerr << "song end: End song here removed no note after the playhead\n";
            return false;
        }
        if (!endArea->isVisible()) {
            std::cerr << "song end: the area after #END is not shaded\n";
            return false;
        }
        send_key(window, Qt::Key_Z, Qt::ControlModifier);
        if (document->property("endMs").toDouble() != endBefore) {
            std::cerr << "song end: Ctrl+Z did not restore #END (now "
                      << document->property("endMs").toDouble() << ", before " << endBefore
                      << ")\n";
            return false;
        }
    } else {
        std::cout << "song end: the cut skipped (the last line has one note)" << std::endl;
    }
    // A note drag shows the guides at the landing position's lower corners.
    QMetaObject::invokeMethod(document, "goToLine", Q_ARG(int, 0));
    QMetaObject::invokeMethod(document, "clearSelection");
    // The cut step above scrolled the view to the cut; the first line's
    // start (re-read after goToLine) is scrolled back into view for the
    // note drag.
    if (bpm > 0.0) {
        const double firstStart = document->property("currentLineStartMs").toDouble();
        QMetaObject::invokeMethod(bg, "scrollToBeat",
                                  Q_ARG(double, (firstStart - gapMs) / msPerBeat - 1.0));
    }
    pump_events(100);
    QList<QObject *> delegates;
    find_current_line_delegates(window, delegates);
    const double gutter = bg->property("gutterWidth").toDouble();
    // The press point is the candidate's centre; a later sibling delegate
    // covering the centre takes the press and drags its own note (Factory
    // quirks overlap wide neighbours), so the check picks the first
    // in-view candidate no later delegate covers.
    QQuickItem *note = nullptr;
    for (int i = 0; i < delegates.size() && note == nullptr; i++) {
        auto *const item = qobject_cast<QQuickItem *>(delegates[i]);
        const QPointF local = bg->mapFromItem(item, QPointF(item->width() / 2, item->height() / 2));
        if (!(local.x() > gutter + 50.0 && local.x() < bg->width() - 50.0 && local.y() > 30.0
              && item->width() >= 6.0)) {
            continue;
        }
        const QPointF centre = item->mapToScene(QPointF(item->width() / 2, item->height() / 2));
        bool covered = false;
        for (int j = i + 1; j < delegates.size() && !covered; j++) {
            auto *const later = qobject_cast<QQuickItem *>(delegates[j]);
            covered = later->contains(later->mapFromScene(centre));
        }
        if (!covered) {
            note = item;
        }
    }
    if (note == nullptr) {
        std::cout << "song end: skipped the drag guides (no pressable note in view)"
                  << std::endl;
        return true;
    }
    auto guide = [&](const char *name) -> QQuickItem * {
        for (QQuickItem *const child : note->childItems()) {
            if (child->objectName() == QLatin1String(name)) {
                return child;
            }
        }
        return nullptr;
    };
    QQuickItem *const startGuide = guide("dragGuideStart");
    QQuickItem *const endGuide = guide("dragGuideEnd");
    if (startGuide == nullptr || endGuide == nullptr) {
        std::cerr << "song end: the note has no drag guides\n";
        return false;
    }
    if (startGuide->isVisible() || endGuide->isVisible()) {
        std::cerr << "song end: the drag guides show without a drag\n";
        return false;
    }
    const QPointF press = note->mapToScene(QPointF(note->width() / 2, note->height() / 2));
    send_mouse(window, press, QEvent::MouseButtonPress, Qt::LeftButton, Qt::LeftButton, 80000);
    for (int step = 1; step <= 6; step++) {
        send_mouse(window, press + QPointF(8.0 * step, 0.0), QEvent::MouseMove, Qt::LeftButton,
                   Qt::NoButton, 80000 + 20 * step);
    }
    const double ghostX = note->property("ghostX").toDouble();
    const double ghostWidth = std::max(2.0, note->property("ghostWidth").toDouble());
    const double wantedStart = bg->mapToScene(QPointF(ghostX, 0)).x();
    const double wantedEnd = bg->mapToScene(QPointF(ghostX + ghostWidth - 1.0, 0)).x();
    const double startX = startGuide->mapToScene(QPointF(0, 0)).x();
    const double endX = endGuide->mapToScene(QPointF(0, 0)).x();
    const double guideBottom =
        startGuide->mapToScene(QPointF(0, startGuide->height())).y();
    const double sheetBottom = bg->mapToScene(QPointF(0, bg->height())).y();
    const bool shown = startGuide->isVisible() && endGuide->isVisible();
    send_mouse(window, press + QPointF(48.0, 0.0), QEvent::MouseButtonRelease, Qt::NoButton,
               Qt::LeftButton, 80200);
    pump_events(100);
    if (!shown || std::abs(startX - wantedStart) > 1.0 || std::abs(endX - wantedEnd) > 1.0
        || std::abs(guideBottom - sheetBottom) > 1.0) {
        std::cerr << "song end: the drag guides are wrong (shown " << shown << ", start "
                  << startX << " / " << wantedStart << ", end " << endX << " / " << wantedEnd
                  << ", bottom " << guideBottom << " / " << sheetBottom << ")\n";
        return false;
    }
    if (document->property("canUndo").toBool()) {
        send_key(window, Qt::Key_Z, Qt::ControlModifier);
    }
    std::cout << "song end: ok" << std::endl;
    return true;
}

// usdx_block_drag_check drives the block mode's selection band (UI_SPEC
// 4.7, task P7-08): it pushes the repair page in the block mode over the
// first line, pins the block's new times to whole beats, and drags the
// body (move by one beat, the length keeps), the start edge (scale from
// the opposite edge, snapped to whole beats), the start edge with Shift
// (the snapping off, the fractional beat keeps) and the end edge. The
// band's items live in RepairSheet.qml; the times are read back through
// the repair bridge's blockNewStartMs/blockNewEndMs.
bool usdx_block_drag_check(const QQmlApplicationEngine &engine) {
    QObject *const root = selftest_root(engine);
    if (root == nullptr) {
        return false;
    }
    auto *const window = qobject_cast<QQuickWindow *>(root);
    if (window == nullptr) {
        std::cerr << "block band: the root is not a window\n";
        return false;
    }
    // The page opens with the song's data before any repair action: the
    // overview strip holds one block per line of the current voice.
    {
        QObject *const openedRepair = root->property("repair").value<QObject *>();
        QObject *const openedDocument = root->property("songDocument").value<QObject *>();
        if (openedRepair == nullptr || openedDocument == nullptr
            || !QMetaObject::invokeMethod(root, "showRepairPage")) {
            std::cerr << "block band: the repair page could not be opened\n";
            return false;
        }
        pump_events(100);
        const int overviewLines = openedRepair->property("overviewLines").toList().size();
        if (openedDocument->property("voiceCount").toInt() == 1
            && overviewLines != openedDocument->property("lineCount").toInt()) {
            std::cerr << "block band: the opened repair page shows " << overviewLines
                      << " overview lines, the song has "
                      << openedDocument->property("lineCount").toInt() << "\n";
            return false;
        }
    }
    if (!usdx_open_demo_repair_block(engine, 0, 0)) {
        std::cerr << "block band: the repair page in the block mode could not be opened\n";
        return false;
    }
    QObject *const repair = root->property("repair").value<QObject *>();
    QObject *const document = root->property("songDocument").value<QObject *>();
    QObject *const bg = root->findChild<QObject *>(QStringLiteral("repairSheetBackground"));
    auto *const band = qobject_cast<QQuickItem *>(
        root->findChild<QObject *>(QStringLiteral("blockBand")));
    auto *const bodyDrag = qobject_cast<QQuickItem *>(
        root->findChild<QObject *>(QStringLiteral("blockBandBody")));
    auto *const startDrag = qobject_cast<QQuickItem *>(
        root->findChild<QObject *>(QStringLiteral("blockBandStartDrag")));
    auto *const endDrag = qobject_cast<QQuickItem *>(
        root->findChild<QObject *>(QStringLiteral("blockBandEndDrag")));
    if (repair == nullptr || document == nullptr || bg == nullptr || band == nullptr
        || bodyDrag == nullptr || startDrag == nullptr || endDrag == nullptr) {
        std::cerr << "block band: the band items are missing\n";
        return false;
    }
    if (!band->isVisible()) {
        std::cerr << "block band: the band is not visible\n";
        return false;
    }
    // The drawer check ran before this one; its close animation leaves
    // the modal overlay swallowing synthesized presses for a moment
    // (lib.rs's check order note), so the presses settle first.
    pump_events(300);
    const double bpm = document->property("bpm").toDouble();
    const double gap = document->property("gapMs").toDouble();
    double pxPerBeat = bg->property("pxPerBeat").toDouble();
    if (bpm <= 0.0 || pxPerBeat <= 0.0) {
        std::cerr << "block band: the song timing or the sheet zoom is unknown\n";
        return false;
    }
    const double msPerBeat = 15000.0 / bpm;
    const auto beat_ms = [&](double beat) { return beat * msPerBeat + gap; };
    const auto ms_beat = [&](double ms) { return (ms - gap) / msPerBeat; };

    // The whole check runs with the block's edges on screen; the drag
    // helpers press the drag area's centre and move in eight steps, the
    // way the sheet interaction check drags.
    ulong next_time = 90000;
    auto drag = [&](QQuickItem *area, double dx, Qt::KeyboardModifiers modifiers) {
        const QPointF from = area->mapToScene(QPointF(area->width() / 2.0,
                                                      area->height() / 2.0));
        send_mouse(window, from, QEvent::MouseButtonPress, Qt::LeftButton,
                   Qt::LeftButton, next_time += 1000);
        for (int step = 1; step <= 8; step++) {
            send_mouse(window, from + QPointF(dx * step / 8.0, 0.0),
                       QEvent::MouseMove, Qt::LeftButton, Qt::NoButton,
                       next_time += 20, modifiers);
        }
        send_mouse(window, from + QPointF(dx, 0.0), QEvent::MouseButtonRelease,
                   Qt::NoButton, Qt::LeftButton, next_time += 20);
        pump_events(50);
    };
    auto on_screen = [&](QQuickItem *area) {
        const double x = area->mapToScene(QPointF(0.0, 0.0)).x();
        return x >= 0.0 && x + area->width() <= window->width();
    };

    // A deterministic base: the block's new times at whole beats 2 and
    // 10, so the snapping expectations are independent of the fixture.
    if (!QMetaObject::invokeMethod(repair, "setBlockTimes", Q_ARG(double, beat_ms(2.0)),
                                   Q_ARG(double, beat_ms(10.0)))) {
        std::cerr << "block band: setBlockTimes is not callable\n";
        return false;
    }
    pump_events(50);
    if (!on_screen(startDrag) || !on_screen(endDrag) || !on_screen(bodyDrag)) {
        std::cerr << "block band: skipped (a band edge lies off screen)\n";
        return true;
    }
    // New times outside the view refit it, so the zoom is read again.
    pxPerBeat = bg->property("pxPerBeat").toDouble();

    // The body drag moves both times by one snapped beat; the length
    // keeps. The view stays where it is: the band moves, not the sheet.
    const double bodyStart = repair->property("blockNewStartMs").toDouble();
    const double bodyEnd = repair->property("blockNewEndMs").toDouble();
    const double viewStart = bg->property("startBeat").toDouble();
    drag(bodyDrag, pxPerBeat * 1.4, Qt::NoModifier);
    if (std::abs(bg->property("startBeat").toDouble() - viewStart) > 1e-6
        || std::abs(bg->property("pxPerBeat").toDouble() - pxPerBeat) > 1e-6) {
        std::cerr << "block band: the view moved after a drag inside it (start beat "
                  << viewStart << " -> " << bg->property("startBeat").toDouble() << ")\n";
        return false;
    }
    const double bodyStartAfter = repair->property("blockNewStartMs").toDouble();
    const double bodyEndAfter = repair->property("blockNewEndMs").toDouble();
    if (std::abs((bodyStartAfter - bodyStart) / msPerBeat - 1.0) > 0.02
        || std::abs((bodyEndAfter - bodyEnd) / msPerBeat - 1.0) > 0.02
        || std::abs((bodyEndAfter - bodyStartAfter) - (bodyEnd - bodyStart)) > 0.05 * msPerBeat) {
        std::cerr << "block band: the body drag did not move the block by one beat (start "
                  << bodyStart << " -> " << bodyStartAfter << ", end " << bodyEnd << " -> "
                  << bodyEndAfter << ")\n";
        return false;
    }
    std::cout << "block band: body moved" << std::endl;

    // The start edge scales from the opposite edge, snapped to whole
    // beats: beat 3 + 2.4 rounds to beat 5.
    const double edgeStart = repair->property("blockNewStartMs").toDouble();
    drag(startDrag, pxPerBeat * 2.4, Qt::NoModifier);
    const double edgeStartAfter = repair->property("blockNewStartMs").toDouble();
    if (std::abs((edgeStartAfter - edgeStart) / msPerBeat - 2.0) > 0.02) {
        std::cerr << "block band: the start edge drag is not snapped to two beats ("
                  << edgeStart << " -> " << edgeStartAfter << ")\n";
        return false;
    }
    std::cout << "block band: start edge snapped" << std::endl;

    // Shift turns the snapping off: the fractional beat keeps.
    const double shiftStart = repair->property("blockNewStartMs").toDouble();
    drag(startDrag, pxPerBeat * 2.4, Qt::ShiftModifier);
    const double shiftStartAfter = repair->property("blockNewStartMs").toDouble();
    if (std::abs((shiftStartAfter - shiftStart) / msPerBeat - 2.4) > 0.05) {
        std::cerr << "block band: the Shift drag did not keep the fractional beat ("
                  << shiftStart << " -> " << shiftStartAfter << ", "
                  << ms_beat(shiftStartAfter) << " beats)\n";
        return false;
    }
    std::cout << "block band: shift unsnapped" << std::endl;

    // The end edge scales from the opposite edge, snapped to whole
    // beats: beat 11 - 2.4 rounds down to beat 9.
    const double edgeEnd = repair->property("blockNewEndMs").toDouble();
    drag(endDrag, -pxPerBeat * 2.4, Qt::NoModifier);
    const double edgeEndAfter = repair->property("blockNewEndMs").toDouble();
    if (std::abs((edgeEndAfter - edgeEnd) / msPerBeat + 2.0) > 0.02) {
        std::cerr << "block band: the end edge drag is not snapped to two beats ("
                  << edgeEnd << " -> " << edgeEndAfter << ")\n";
        return false;
    }
    std::cout << "block band: end edge snapped" << std::endl;
    // The band belongs to the block mode: the anchor mode hides it, the
    // block it keeps shows again when the block mode returns.
    QMetaObject::invokeMethod(repair, "setMode", Q_ARG(int, 0));
    pump_events(50);
    if (band->isVisible()) {
        std::cerr << "block band: the band shows in the anchor mode\n";
        return false;
    }
    QMetaObject::invokeMethod(repair, "setMode", Q_ARG(int, 1));
    pump_events(50);
    if (!band->isVisible()) {
        std::cerr << "block band: the band does not come back in the block mode\n";
        return false;
    }
    // Apply commits the dragged block; the page then shows the song as it
    // is: no pending preview (the block's new times are its times now).
    if (repair->property("hasPreview").toBool()) {
        bool applied = false;
        QMetaObject::invokeMethod(repair, "apply", Q_RETURN_ARG(bool, applied));
        pump_events(50);
        if (!applied || repair->property("hasPreview").toBool()) {
            std::cerr << "block band: after Apply the preview is still pending (applied "
                      << applied << ")\n";
            return false;
        }
        send_key(window, Qt::Key_Z, Qt::ControlModifier);
    }
    std::cout << "block band: ok" << std::endl;
    return true;
}
