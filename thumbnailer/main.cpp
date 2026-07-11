// svelte-dock-thumbnailer — live per-window thumbnail popup for grouped dock
// icons (design: docs/thumbnail-popup.md).
//
// Slice 1: protocol client + probe plumbing only. The process binds KWin's
// zkde_screencast_unstable_v1 (offered only because the installed .desktop
// whitelists it — scripts/install-desktop.sh), and speaks the popup's NDJSON
// event protocol on stdout:
//
//   {"event":"unavailable","reason":...}   global absent -> dock disables the feature
//   {"event":"ready","version":N}          global bound (slice-1 default mode)
//
// Probe mode (parity with the dock's --check-wm style):
//   svelte-dock-thumbnailer --check-cast <window-uuid>
// streams the window and prints created/serial/failed/closed as they arrive,
// holding the stream briefly so a PipeWire consumer can be pointed at it.
//
// The popup UI (spec on stdin, layer surface, PipeWireSourceItem rendering)
// lands in slice 2.

#include <QEventLoop>
#include <QGuiApplication>
#include <QJsonDocument>
#include <QJsonObject>
#include <QTimer>

#include <iostream>

#include "screencasting.h"

static void emitEvent(QJsonObject o)
{
    std::cout << QJsonDocument(o).toJson(QJsonDocument::Compact).toStdString() << "\n";
    std::cout.flush();
}

int main(int argc, char **argv)
{
    qputenv("QT_QPA_PLATFORM", QByteArrayLiteral("wayland"));

    QGuiApplication app(argc, argv);
    const QStringList args = app.arguments();
    const int checkIdx = static_cast<int>(args.indexOf(QStringLiteral("--check-cast")));
    const QString checkUuid =
        (checkIdx >= 0 && checkIdx + 1 < args.size()) ? args.at(checkIdx + 1) : QString();
    if (checkIdx >= 0 && checkUuid.isEmpty()) {
        std::cerr << "usage: svelte-dock-thumbnailer [--check-cast <window-uuid>]\n";
        return 64;
    }

    Screencasting cast;
    // The extension may bind asynchronously (registry events on the Qt event
    // loop); wait briefly for activeChanged before declaring the global absent.
    if (!cast.isActive()) {
        QEventLoop wait;
        QObject::connect(&cast, &Screencasting::activeChanged, &wait, &QEventLoop::quit);
        QTimer::singleShot(1000, &wait, &QEventLoop::quit);
        wait.exec();
    }
    if (!cast.isActive()) {
        emitEvent({{QStringLiteral("event"), QStringLiteral("unavailable")},
                   {QStringLiteral("reason"),
                    QStringLiteral("zkde_screencast_unstable_v1 not offered (desktop-file "
                                   "whitelist missing, or not KWin)")}});
        return 2;
    }

    if (checkUuid.isEmpty()) {
        // Slice-1 default mode: report the bound version and exit. Slice 2
        // replaces this with the spec-driven popup UI.
        emitEvent({{QStringLiteral("event"), QStringLiteral("ready")},
                   {QStringLiteral("version"),
                    cast.QWaylandClientExtension::version()}});
        return 0;
    }

    // --check-cast: stream one window, print protocol events as they arrive.
    ScreencastStream *stream = cast.streamWindow(checkUuid, &app);
    int rc = 1; // no event at all -> failure
    QObject::connect(stream, &ScreencastStream::serial, &app, [](quint64 serial) {
        emitEvent({{QStringLiteral("event"), QStringLiteral("serial")},
                   {QStringLiteral("serial"), static_cast<qint64>(serial)}});
    });
    QObject::connect(stream, &ScreencastStream::created, &app, [&rc](quint32 node) {
        emitEvent({{QStringLiteral("event"), QStringLiteral("created")},
                   {QStringLiteral("node"), static_cast<qint64>(node)}});
        rc = 0;
        // hold the stream open so a consumer (qml PipeWireSourceItem, slice-2
        // UI) can attach to the node/serial just printed
        QTimer::singleShot(qEnvironmentVariableIntValue("SDT_HOLD_MS") > 0
                               ? qEnvironmentVariableIntValue("SDT_HOLD_MS")
                               : 5000,
                           qApp, &QCoreApplication::quit);
    });
    QObject::connect(stream, &ScreencastStream::failed, &app, [](const QString &error) {
        emitEvent({{QStringLiteral("event"), QStringLiteral("failed")},
                   {QStringLiteral("error"), error}});
        QTimer::singleShot(0, qApp, &QCoreApplication::quit);
    });
    QObject::connect(stream, &ScreencastStream::closed, &app, []() {
        emitEvent({{QStringLiteral("event"), QStringLiteral("closed")}});
        QTimer::singleShot(0, qApp, &QCoreApplication::quit);
    });
    // KWin's created is async (~100ms); if nothing arrives, don't hang forever
    QTimer::singleShot(3000, qApp, [&rc]() {
        if (rc != 0) {
            emitEvent({{QStringLiteral("event"), QStringLiteral("timeout")}});
            qApp->quit();
        }
    });

    app.exec();
    delete stream; // sends the close request before the connection drops
    return rc;
}
