// surfboard-thumbnailer — live per-window thumbnail popup for grouped dock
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
//   {"event":"pick","id":"minimize:<uuid>","token":t} (toggle; popup stays open)
//   {"event":"pick","id":"maximize:<uuid>","token":t} (toggle; popup stays open)
//
// Spec: { token, offsetX, arrowOffsetX, bottom, icon, thumbnailWidth, thumbnailHeight,
//         tileGap, panelPadding, windows: [{uuid,title,minimized,active,maximized,
//         closeable,minimizable,maximizable,icon?}] }
//   offsetX = tile REST-center x relative to screen center (stable popup body);
//   arrowOffsetX = live VISUAL-center x (moving pointer only); bottom = px from
//   screen bottom to popup bottom. Later {op:"anchor",arrowOffsetX} lines move
//   only the pointer without reconciling the window model.
//   surface = the popup's paint, resolved by the host (src/main.rs
//   `popup_surface`): the plate's or its own glass in the plate's keys, plus
//   its corner radius and the tooltip's inset. {op:"style",surface} lines
//   repaint an open popup when Settings change it.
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
#include <QQmlEngine>
#include <QQmlProperty>
#include <QQmlContext>
#include <QQuickImageProvider>
#include <QQuickItem>
#include <QQuickView>
#include <QRegion>
#include <QScreen>
#include <QSocketNotifier>
#include <QThread>
#include <QTimer>
#include <QVariantAnimation>

#include <QtGui/qguiapplication_platform.h> // QNativeInterface::QWaylandApplication

#include <LayerShellQt/Window>

#include <KWindowEffects>

#include "tooltipsurface.h" // stacks/native: the Grid panel's painter

#include <wayland-client.h> // wl_display_flush/_get_fd (clean unmap flush on dismiss)

#include <cerrno>
#include <cmath>
#include <functional>
#include <iostream>
#include <poll.h> // drain the wl socket on teardown without blocking indefinitely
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
    // Minimize, or unminimize a minimized window; maximize, or restore a
    // maximized one. The dock flips the state it knows, so a stale popup
    // cannot send the wrong direction.
    Q_INVOKABLE void toggleMinimized(const QString &uuid)
    {
        emitEvent({{QStringLiteral("event"), QStringLiteral("pick")},
                   {QStringLiteral("id"), QStringLiteral("minimize:") + uuid},
                   {QStringLiteral("token"), token}});
    }
    Q_INVOKABLE void toggleMaximized(const QString &uuid)
    {
        emitEvent({{QStringLiteral("event"), QStringLiteral("pick")},
                   {QStringLiteral("id"), QStringLiteral("maximize:") + uuid},
                   {QStringLiteral("token"), token}});
    }
    Q_INVOKABLE void hovered(bool inside)
    {
        emitEvent({{QStringLiteral("event"), QStringLiteral("hover")},
                   {QStringLiteral("inside"), inside},
                   {QStringLiteral("token"), token}});
    }
};

class BlurMetaNotifier : public QObject
{
    Q_OBJECT
public:
    explicit BlurMetaNotifier(std::function<void()> callback, QObject *parent = nullptr)
        : QObject(parent)
        , m_callback(std::move(callback))
    {
    }

public Q_SLOTS:
    void update()
    {
        m_callback();
    }

private:
    std::function<void()> m_callback;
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
    double arrowOffsetX = 0;
    double bottom = 0;
    double thumbnailWidth = 280;
    double thumbnailHeight = 160;
    double tileGap = 16;
    double panelPadding = 12;
    // Tooltip-style pointer under the panel; the host injects the live tooltip
    // arrow shape so the popup and the tooltip stay visually identical.
    double arrowHeight = 8;
    double arrowHalf = 6.3;
    double arrowShoulder = 4;
    double arrowTipRadius = 1.6;
    // The popup's paint (plate keys + radius + inset); empty keeps the
    // painter defaults in popup.qml.
    QVariantMap surface;
    QList<WindowRow> windows;
};

static Spec parseSpec(const QString &text)
{
    Spec s;
    const QJsonObject o = QJsonDocument::fromJson(text.toUtf8()).object();
    s.token = o.value(QStringLiteral("token")).toString();
    s.screen = o.value(QStringLiteral("screen")).toString();
    s.offsetX = o.value(QStringLiteral("offsetX")).toDouble();
    s.arrowOffsetX = o.value(QStringLiteral("arrowOffsetX")).toDouble(s.offsetX);
    if (!std::isfinite(s.arrowOffsetX))
        s.arrowOffsetX = s.offsetX;
    s.bottom = o.value(QStringLiteral("bottom")).toDouble();
    s.thumbnailWidth = std::clamp(
        o.value(QStringLiteral("thumbnailWidth")).toDouble(280.0), 180.0, 420.0);
    s.thumbnailHeight = std::clamp(
        o.value(QStringLiteral("thumbnailHeight")).toDouble(160.0), 100.0, 280.0);
    s.tileGap =
        std::clamp(o.value(QStringLiteral("tileGap")).toDouble(16.0), 0.0, 40.0);
    s.panelPadding =
        std::clamp(o.value(QStringLiteral("panelPadding")).toDouble(12.0), 4.0, 32.0);
    const QJsonObject arrow = o.value(QStringLiteral("arrow")).toObject();
    // Same normalization ladder as the tooltip helper's TooltipShape.
    s.arrowHeight = std::clamp(arrow.value(QStringLiteral("height")).toDouble(8.0), 0.0, 32.0);
    s.arrowHalf = std::clamp(arrow.value(QStringLiteral("half")).toDouble(6.3), 0.5, 32.0);
    s.arrowShoulder =
        std::clamp(arrow.value(QStringLiteral("shoulder")).toDouble(4.0), 0.0, 32.0);
    s.arrowTipRadius =
        std::clamp(arrow.value(QStringLiteral("tipRadius")).toDouble(1.6), 0.0, 32.0);
    s.surface = o.value(QStringLiteral("surface")).toObject().toVariantMap();
    const QString groupIcon = o.value(QStringLiteral("icon")).toString();
    for (const QJsonValue &v : o.value(QStringLiteral("windows")).toArray()) {
        const QJsonObject w = v.toObject();
        WindowRow row;
        row.uuid = w.value(QStringLiteral("uuid")).toString();
        row.title = w.value(QStringLiteral("title")).toString();
        row.minimized = w.value(QStringLiteral("minimized")).toBool();
        row.active = w.value(QStringLiteral("active")).toBool();
        row.maximized = w.value(QStringLiteral("maximized")).toBool();
        row.closeable = w.value(QStringLiteral("closeable")).toBool(true);
        row.minimizable = w.value(QStringLiteral("minimizable")).toBool(true);
        row.maximizable = w.value(QStringLiteral("maximizable")).toBool(true);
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
        std::cerr << "usage: surfboard-thumbnailer [--check-cast <window-uuid>]\n";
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
    view.rootContext()->setContextProperty(QStringLiteral("screenWidth"), sr.width());
    view.rootContext()->setContextProperty(QStringLiteral("thumbnailWidth"),
                                           spec.thumbnailWidth);
    view.rootContext()->setContextProperty(QStringLiteral("thumbnailHeight"),
                                           spec.thumbnailHeight);
    view.rootContext()->setContextProperty(QStringLiteral("thumbnailGap"), spec.tileGap);
    view.rootContext()->setContextProperty(QStringLiteral("thumbnailPadding"),
                                           spec.panelPadding);
    const auto applyArrowProps = [&view](const Spec &s) {
        view.rootContext()->setContextProperty(QStringLiteral("arrowHeight"), s.arrowHeight);
        view.rootContext()->setContextProperty(QStringLiteral("arrowHalf"), s.arrowHalf);
        view.rootContext()->setContextProperty(QStringLiteral("arrowShoulder"),
                                               s.arrowShoulder);
        view.rootContext()->setContextProperty(QStringLiteral("arrowTipRadius"),
                                               s.arrowTipRadius);
    };
    applyArrowProps(spec);
    view.rootContext()->setContextProperty(QStringLiteral("surfaceStyle"), spec.surface);
    // Pointer tip x in surface coords; placeMargins refreshes it whenever the
    // surface is (re)placed, so a clamped popup still points at the icon.
    view.rootContext()->setContextProperty(QStringLiteral("arrowCx"), -1.0);
    qmlRegisterType<TooltipSurface>("Surfboard.Thumbnailer", 1, 0, "TooltipSurface");
    view.setSource(QUrl(QStringLiteral("qrc:/popup.qml")));
    if (view.status() != QQuickView::Ready) {
        emitEvent({{QStringLiteral("event"), QStringLiteral("unavailable")},
                   {QStringLiteral("reason"),
                    QStringLiteral("popup scene failed to load (org.kde.pipewire QML "
                                   "module missing?)")}});
        return 3;
    }

    // Anchor bottom-left with margins, centred on the tile's rest center; the
    // pointer has its own live visual-center anchor. The popup must never take
    // keyboard focus (dismissal is frontend-owned).
    // Round the horizontal logical coordinate down to an even value. At
    // fractional display scaling (1.5x here) an odd x margin puts the surface
    // edge on a half physical pixel, which blurs/clips the side outline; even *
    // 1.5 is integer. Y deliberately keeps the host's exact integer arrow-tip
    // anchor so it cannot drift a pixel from the GTK tooltip. The QML side
    // still snaps the surface *size* (gridSnap in popup.qml).
    const auto snapEven = [](int v) { return v & ~1; };
    const auto setArrowForLeft = [&view, sr, &spec](int left) {
        view.rootContext()->setContextProperty(
            QStringLiteral("arrowCx"),
            sr.width() / 2.0 + spec.arrowOffsetX - static_cast<double>(left));
    };
    const auto targetMargins = [&view, sr, &spec, &snapEven]() {
        QQuickItem *root = view.rootObject();
        // Centre on targetW (the FINAL width), never the animating `width`: the
        // left edge is fixed for the whole grow/shrink so only the surface size
        // moves each frame (no per-frame re-centre = no wobble). See popup.qml.
        const qreal finalW = root ? root->property("targetW").toReal() : 0.0;
        const int w = finalW > 0.0        ? static_cast<int>(finalW)
                      : root              ? static_cast<int>(root->width())
                                          : view.size().width();
        const int h = root ? static_cast<int>(root->height()) : view.size().height();
        int left = sr.width() / 2 + static_cast<int>(spec.offsetX) - w / 2;
        left = snapEven(std::clamp(left, 4, std::max(4, sr.width() - w - 4)));
        const int bottom =
            std::clamp(static_cast<int>(std::round(spec.bottom)), 4, sr.height() - h - 4);
        return QMargins(left, 0, 0, bottom);
    };

    view.create(); // realise the platform window so LayerShellQt can wrap it
    const auto updateBlurMeta = [&view] {
        QQuickItem *root = view.rootObject();
        if (!root)
            return;
        const qreal w = root->width();
        const qreal h = root->height();
        const qreal arrowH = root->property("arrowH").toReal();
        const qreal cx = root->property("arrowDrawnCx").toReal();
        const qreal ext = root->property("arrowExtentHalf").toReal();
        if (w <= 0 || h <= 0)
            return;

        const QRect bounds(0, 0, qRound(w), qRound(h));
        const QRect body(0, 0, qRound(w), qMax(1, qRound(h - arrowH)));
        const QRect arrow(qRound(cx - ext) - 2, qRound(h - arrowH),
                          qRound(2 * ext) + 4, qMax(1, qRound(arrowH)));
        const QRegion region = QRegion(body).united(QRegion(arrow).intersected(bounds));
        // Better Blur DX reads the narrow bottom rect as pointed-arrow
        // metadata, then retains force-blur ownership of the full surface.
        KWindowEffects::enableBlurBehind(&view, true, region);
    };
    BlurMetaNotifier blurMetaNotifier(updateBlurMeta, &view);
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
            setArrowForLeft(target.left());
            return;
        }
        animatedBottom = target.bottom();
        setArrowForLeft(from);
        marginAnimation.setStartValue(from);
        marginAnimation.setEndValue(target.left());
        marginAnimation.start();
    };

    if (ls) {
        QObject::connect(&marginAnimation, &QVariantAnimation::valueChanged, &view,
                         [ls, &animatedBottom, &snapEven,
                          &setArrowForLeft](const QVariant &value) {
                             const int left = snapEven(value.toInt());
                             ls->setMargins(QMargins(left, 0, 0, animatedBottom));
                             setArrowForLeft(left);
                         });
        ls->setScreen(targetScreen);
        ls->setLayer(LayerShellQt::Window::LayerOverlay);
        ls->setAnchors(LayerShellQt::Window::Anchors(LayerShellQt::Window::AnchorBottom
                                                     | LayerShellQt::Window::AnchorLeft));
        ls->setExclusiveZone(-1);
        ls->setKeyboardInteractivity(LayerShellQt::Window::KeyboardInteractivityNone);
        // WindowType::Dock — see menu/main.cpp. Without it Show Desktop drags the
        // popup off to a screen corner and back; the popup owns its own motion.
        ls->setScope(QStringLiteral("dock"));
        placeMargins(ls, false);
        updateBlurMeta();
        // widthChanged fires every frame of the width Behavior; only re-place the
        // margin when the FINAL width (targetW) actually changes (a tile added or
        // removed), so the left edge holds still during the resize animation.
        if (QQuickItem *root = view.rootObject()) {
            QObject::connect(root, &QQuickItem::widthChanged, &view, updateBlurMeta);
            QObject::connect(root, &QQuickItem::heightChanged, &view, updateBlurMeta);
            QQmlProperty(root, QStringLiteral("arrowDrawnCx"))
                .connectNotifySignal(&blurMetaNotifier, SLOT(update()));
            QObject::connect(root, &QQuickItem::widthChanged, &view,
                             [&placeMargins, ls, root,
                              last = root->property("targetW").toReal()]() mutable {
                                 const qreal tw = root->property("targetW").toReal();
                                 if (tw == last)
                                     return;
                                 last = tw;
                                 placeMargins(ls, false);
                             });
        }
    }

    // Dismissal is a clean unmap, not a process kill: tear the layer surface down
    // and flush its destroy to the compositor *before* we exit, so KWin drops the
    // buffer and blur region in the same frame. The host dismisses us by closing
    // our stdin (EOF); a SIGKILL would yank us mid-map and leave a ghost of the
    // popup for a few frames — see kill_thumbs_child in src/main.rs.
    const auto gracefulQuit = [&view]() {
        // hide() runs QtWayland's reset() which synchronously issues the wl_surface
        // destroy; destroy() then tears the platform window down now. NO
        // processEvents() here — re-entering the event loop during teardown can
        // render one more frame onto a surface that is being unmapped, which is
        // what let a ghost slip through occasionally.
        view.hide();
        view.destroy();
        // Guarantee the destroy is fully on the wire before we exit. A single
        // wl_display_flush can leave bytes buffered under socket backpressure
        // (returns -1/EAGAIN) — and that is exactly the moment the process would
        // die first, leaving KWin compositing the stale buffer + blur. Drain it,
        // waiting for writability, but bounded so a dead socket can never hang us.
        if (auto *wl = qGuiApp->nativeInterface<QNativeInterface::QWaylandApplication>()) {
            if (wl_display *dpy = wl->display()) {
                const int fd = wl_display_get_fd(dpy);
                while (wl_display_flush(dpy) == -1 && errno == EAGAIN) {
                    struct pollfd pfd{fd, POLLOUT, 0};
                    if (poll(&pfd, 1, 50) <= 0)
                        break; // socket not draining; don't block on teardown
                }
            }
        }
        qApp->quit();
    };

    // Further stdin lines are replacement specs; EOF means the host is gone.
    StdinReader reader;
    QObject::connect(&reader, &StdinReader::line, &app, [&](const QString &text) {
        const QJsonObject request = QJsonDocument::fromJson(text.toUtf8()).object();
        if (request.value(QStringLiteral("op")).toString() == QLatin1String("anchor")) {
            const double arrowOffsetX =
                request.value(QStringLiteral("arrowOffsetX")).toDouble(spec.arrowOffsetX);
            if (std::isfinite(arrowOffsetX)) {
                spec.arrowOffsetX = arrowOffsetX;
                const int left = ls ? ls->margins().left() : targetMargins().left();
                setArrowForLeft(left);
            }
            return;
        }
        if (request.value(QStringLiteral("op")).toString() == QLatin1String("style")) {
            spec.surface = request.value(QStringLiteral("surface")).toObject().toVariantMap();
            view.rootContext()->setContextProperty(QStringLiteral("surfaceStyle"), spec.surface);
            return;
        }
        const Spec next = parseSpec(text);
        if (next.windows.isEmpty()) {
            gracefulQuit(); // group emptied; host will usually have closed stdin already
            return;
        }
        if (!next.token.isEmpty())
            host.token = next.token;
        spec.offsetX = next.offsetX;
        spec.arrowOffsetX = next.arrowOffsetX;
        spec.bottom = next.bottom;
        spec.thumbnailWidth = next.thumbnailWidth;
        spec.thumbnailHeight = next.thumbnailHeight;
        spec.tileGap = next.tileGap;
        spec.panelPadding = next.panelPadding;
        spec.arrowHeight = next.arrowHeight;
        spec.arrowHalf = next.arrowHalf;
        spec.arrowShoulder = next.arrowShoulder;
        spec.arrowTipRadius = next.arrowTipRadius;
        applyArrowProps(spec);
        if (!next.surface.isEmpty() && next.surface != spec.surface) {
            spec.surface = next.surface;
            view.rootContext()->setContextProperty(QStringLiteral("surfaceStyle"), spec.surface);
        }
        view.rootContext()->setContextProperty(QStringLiteral("thumbnailWidth"),
                                               spec.thumbnailWidth);
        view.rootContext()->setContextProperty(QStringLiteral("thumbnailHeight"),
                                               spec.thumbnailHeight);
        view.rootContext()->setContextProperty(QStringLiteral("thumbnailGap"), spec.tileGap);
        view.rootContext()->setContextProperty(QStringLiteral("thumbnailPadding"),
                                               spec.panelPadding);
        applyWindows(next.windows);
        if (ls)
            placeMargins(ls, true);
        else
            setArrowForLeft(targetMargins().left());
    });
    QObject::connect(&reader, &StdinReader::eof, &app, gracefulQuit);
    reader.start();

    view.show();
    const int rc = app.exec();
    qDeleteAll(streams); // close every feed before the connection drops
    return rc;
}

#include "main.moc"
