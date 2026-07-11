// svelte-dock-thumbnailer — live per-window thumbnail popup for grouped dock
// icons (design: docs/thumbnail-popup.md).
//
// Spawned per popup by the Rust host (menu-helper lifecycle: kill-and-respawn,
// generation guards live host-side). Reads a JSON spec line on stdin, then
// keeps reading: every further line is a replacement spec (window set changes
// while open). Emits NDJSON events on stdout, each echoing the spec's token:
//
//   {"event":"unavailable","reason":...}      global absent -> feature off
//   {"event":"hover","inside":bool,"token":t} pointer entered/left the popup
//   {"event":"pick","id":"activate:<uuid>","token":t}
//   {"event":"pick","id":"close:<uuid>","token":t}    (popup stays open)
//
// Spec: { token, offsetX, bottom, icon, windows: [{uuid,title,minimized,icon?}] }
//   offsetX = tile REST-center x relative to screen center (the popup must not
//   chase icon magnification); bottom = px from screen bottom to popup bottom.
//
// The popup is a non-focusable Overlay layer surface (KeyboardInteractivityNone):
// dismissal is frontend-owned (grace timer + these hover events). Rendering is
// KPipeWire's PipeWireSourceItem (QML-only, hence QQuickView) fed from KWin's
// zkde_screencast_unstable_v1 — see screencasting.h and the design doc's probe
// notes (GStreamer cannot consume these nodes; minimized windows stream fine).
//
// Probe mode (parity with --check-wm): --check-cast <uuid> streams one window
// and prints created/serial/failed/closed; scripts/pwview.qml shows the pixels.

#include <QEventLoop>
#include <QGuiApplication>
#include <QHash>
#include <QIcon>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QPixmap>
#include <QQmlContext>
#include <QQuickImageProvider>
#include <QQuickItem>
#include <QQuickView>
#include <QScreen>
#include <QSocketNotifier>
#include <QThread>
#include <QTimer>
#include <QVariantAnimation>

#include <LayerShellQt/Window>

#include <iostream>
#include <string>

#include "screencasting.h"
#include "windowmodel.h"

static void emitEvent(QJsonObject o)
{
    std::cout << QJsonDocument(o).toJson(QJsonDocument::Compact).toStdString() << "\n";
    std::cout.flush();
}

// ---- QML bridge: in-popup interactions -> NDJSON picks/hover ---------------
class Host : public QObject
{
    Q_OBJECT
public:
    QString token;

    Q_INVOKABLE void activate(const QString &uuid)
    {
        emitEvent({{QStringLiteral("event"), QStringLiteral("pick")},
                   {QStringLiteral("id"), QStringLiteral("activate:") + uuid},
                   {QStringLiteral("token"), token}});
    }
    Q_INVOKABLE void closeWindow(const QString &uuid)
    {
        emitEvent({{QStringLiteral("event"), QStringLiteral("pick")},
                   {QStringLiteral("id"), QStringLiteral("close:") + uuid},
                   {QStringLiteral("token"), token}});
    }
    Q_INVOKABLE void hovered(bool inside)
    {
        emitEvent({{QStringLiteral("event"), QStringLiteral("hover")},
                   {QStringLiteral("inside"), inside},
                   {QStringLiteral("token"), token}});
    }
};

// Plain QQuickView has no freedesktop-theme image provider; expose QIcon.
class ThemeIconProvider : public QQuickImageProvider
{
public:
    ThemeIconProvider()
        : QQuickImageProvider(QQuickImageProvider::Pixmap)
    {
    }
    QPixmap requestPixmap(const QString &id, QSize *size, const QSize &requested) override
    {
        const int edge = requested.width() > 0 ? requested.width() : 64;
        const QPixmap pm = QIcon::fromTheme(id).pixmap(edge);
        if (size)
            *size = pm.size();
        return pm;
    }
};

// Blocking stdin reader on its own thread; lines land queued on the main loop.
class StdinReader : public QThread
{
    Q_OBJECT
Q_SIGNALS:
    void line(const QString &text);
    void eof();

protected:
    void run() override
    {
        std::string buf;
        while (std::getline(std::cin, buf))
            Q_EMIT line(QString::fromStdString(buf));
        Q_EMIT eof();
    }
};

struct Spec
{
    QString token;
    QString screen;
    double offsetX = 0;
    double bottom = 0;
    QList<WindowRow> windows;
};

static Spec parseSpec(const QString &text)
{
    Spec s;
    const QJsonObject o = QJsonDocument::fromJson(text.toUtf8()).object();
    s.token = o.value(QStringLiteral("token")).toString();
    s.screen = o.value(QStringLiteral("screen")).toString();
    s.offsetX = o.value(QStringLiteral("offsetX")).toDouble();
    s.bottom = o.value(QStringLiteral("bottom")).toDouble();
    const QString groupIcon = o.value(QStringLiteral("icon")).toString();
    for (const QJsonValue &v : o.value(QStringLiteral("windows")).toArray()) {
        const QJsonObject w = v.toObject();
        WindowRow row;
        row.uuid = w.value(QStringLiteral("uuid")).toString();
        row.title = w.value(QStringLiteral("title")).toString();
        row.minimized = w.value(QStringLiteral("minimized")).toBool();
        row.active = w.value(QStringLiteral("active")).toBool();
        row.appIcon = w.value(QStringLiteral("icon")).toString(groupIcon);
        if (!row.uuid.isEmpty())
            s.windows.append(row);
    }
    return s;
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

    if (!checkUuid.isEmpty()) {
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
            // hold the stream open so a consumer (scripts/pwview.qml) can attach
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

    // ---- popup mode ---------------------------------------------------------

    // First spec line, read blocking: the host writes it right after spawning.
    std::string first;
    if (!std::getline(std::cin, first))
        return 0; // host closed the pipe before speaking; nothing to show
    Spec spec = parseSpec(QString::fromStdString(first));
    if (spec.windows.isEmpty())
        return 0;

    WindowModel model;
    Host host;
    host.token = spec.token;

    // One stream per window; protocol-v6 serial is authoritative. The deprecated
    // node id remains available only as a fallback for older compositors.
    QHash<QString, ScreencastStream *> streams;
    const auto startStream = [&](const QString &uuid) {
        ScreencastStream *s = cast.streamWindow(uuid, &app);
        streams.insert(uuid, s);
        QObject::connect(s, &ScreencastStream::serial, &model,
                         [&model, uuid](quint64 serial) {
                             model.setStreamSerial(uuid, serial);
                         });
        QObject::connect(s, &ScreencastStream::created, &model,
                         [&model, uuid](quint32 node) { model.setStreamNode(uuid, node); });
        QObject::connect(s, &ScreencastStream::failed, &model, [&model, uuid](const QString &e) {
            std::cerr << "[thumbnailer] stream failed for " << uuid.toStdString() << ": "
                      << e.toStdString() << "\n";
            model.setStreamFailed(uuid);
        });
        QObject::connect(s, &ScreencastStream::closed, &model, [&model, uuid]() {
            // Capture may stop before the task update arrives, or independently
            // of window lifetime. Drop to the placeholder immediately; the host
            // remains authoritative for whether the window row itself still exists.
            model.setStreamFailed(uuid);
        });
    };
    const auto applyWindows = [&](const QList<WindowRow> &windows) {
        const QStringList added = model.sync(windows);
        for (auto it = streams.begin(); it != streams.end();) {
            const auto stillWanted = [&it](const WindowRow &w) { return w.uuid == it.key(); };
            if (std::none_of(windows.cbegin(), windows.cend(), stillWanted)) {
                delete it.value(); // closes the stream
                it = streams.erase(it);
            } else {
                ++it;
            }
        }
        for (const QString &uuid : added)
            startStream(uuid);
    };
    applyWindows(spec.windows);

    QQuickView view;
    view.setColor(Qt::transparent);
    view.setFlags(Qt::Window | Qt::FramelessWindowHint);
    view.setResizeMode(QQuickView::SizeViewToRootObject);
    view.engine()->addImageProvider(QStringLiteral("theme"), new ThemeIconProvider);
    QScreen *targetScreen = QGuiApplication::primaryScreen();
    if (!spec.screen.isEmpty()) {
        for (QScreen *screen : QGuiApplication::screens()) {
            if (screen->name() == spec.screen) {
                targetScreen = screen;
                break;
            }
        }
    }
    if (!targetScreen) {
        emitEvent({{QStringLiteral("event"), QStringLiteral("unavailable")},
                   {QStringLiteral("reason"), QStringLiteral("no screen available")}});
        return 3;
    }
    view.setScreen(targetScreen);
    const QRect sr = targetScreen->geometry();
    view.rootContext()->setContextProperty(QStringLiteral("windowModel"), &model);
    view.rootContext()->setContextProperty(QStringLiteral("host"), &host);
    view.rootContext()->setContextProperty(QStringLiteral("maxRowWidth"), sr.width() / 2);
    view.setSource(QUrl(QStringLiteral("qrc:/popup.qml")));
    if (view.status() != QQuickView::Ready) {
        emitEvent({{QStringLiteral("event"), QStringLiteral("unavailable")},
                   {QStringLiteral("reason"),
                    QStringLiteral("popup scene failed to load (org.kde.pipewire QML "
                                   "module missing?)")}});
        return 3;
    }

    // Anchor bottom-left with margins, centred on the tile's rest center; the
    // popup must never take keyboard focus (dismissal is frontend-owned).
    const auto targetMargins = [&view, sr, &spec]() {
        const QSize sz = view.rootObject()
                             ? QSize(static_cast<int>(view.rootObject()->width()),
                                     static_cast<int>(view.rootObject()->height()))
                             : view.size();
        int left = sr.width() / 2 + static_cast<int>(spec.offsetX) - sz.width() / 2;
        left = std::clamp(left, 4, std::max(4, sr.width() - sz.width() - 4));
        const int bottom =
            std::clamp(static_cast<int>(spec.bottom), 4, sr.height() - sz.height() - 4);
        return QMargins(left, 0, 0, bottom);
    };

    view.create(); // realise the platform window so LayerShellQt can wrap it
    LayerShellQt::Window *ls = LayerShellQt::Window::get(&view);
    QVariantAnimation marginAnimation;
    marginAnimation.setDuration(220); // matches `.row.sliding` in App.svelte
    QEasingCurve rowCurve(QEasingCurve::BezierSpline);
    rowCurve.addCubicBezierSegment(QPointF(0.22, 1.0), QPointF(0.36, 1.0), QPointF(1.0, 1.0));
    marginAnimation.setEasingCurve(rowCurve);
    int animatedBottom = 0;

    const auto placeMargins = [&](LayerShellQt::Window *layer, bool animateX) {
        const QMargins target = targetMargins();
        const int from = layer->margins().left();
        marginAnimation.stop();
        if (!animateX || from == target.left()) {
            layer->setMargins(target);
            return;
        }
        animatedBottom = target.bottom();
        marginAnimation.setStartValue(from);
        marginAnimation.setEndValue(target.left());
        marginAnimation.start();
    };

    if (ls) {
        QObject::connect(&marginAnimation, &QVariantAnimation::valueChanged, &view,
                         [ls, &animatedBottom](const QVariant &value) {
                             ls->setMargins(QMargins(value.toInt(), 0, 0, animatedBottom));
                         });
        ls->setScreen(targetScreen);
        ls->setLayer(LayerShellQt::Window::LayerOverlay);
        ls->setAnchors(LayerShellQt::Window::Anchors(LayerShellQt::Window::AnchorBottom
                                                     | LayerShellQt::Window::AnchorLeft));
        ls->setExclusiveZone(-1);
        ls->setKeyboardInteractivity(LayerShellQt::Window::KeyboardInteractivityNone);
        ls->setScope(QStringLiteral("svelte-dock-thumbnailer"));
        placeMargins(ls, false);
        // re-centre when spec updates change the tile count (popup width)
        if (QQuickItem *root = view.rootObject()) {
            QObject::connect(root, &QQuickItem::widthChanged, &view,
                             [&placeMargins, ls]() { placeMargins(ls, false); });
        }
    }

    // Further stdin lines are replacement specs; EOF means the host is gone.
    StdinReader reader;
    QObject::connect(&reader, &StdinReader::line, &app, [&](const QString &text) {
        const Spec next = parseSpec(text);
        if (next.windows.isEmpty()) {
            app.quit(); // group emptied; host will usually have killed us already
            return;
        }
        if (!next.token.isEmpty())
            host.token = next.token;
        spec.offsetX = next.offsetX;
        spec.bottom = next.bottom;
        applyWindows(next.windows);
        if (ls)
            placeMargins(ls, true);
    });
    QObject::connect(&reader, &StdinReader::eof, &app, &QCoreApplication::quit);
    reader.start();

    view.show();
    const int rc = app.exec();
    qDeleteAll(streams); // close every feed before the connection drops
    return rc;
}

#include "main.moc"
