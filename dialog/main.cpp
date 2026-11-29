// surfboard-dialog — resident QtQuick card and backdrop harnesses.
//
// This source is deliberately compiled into two real executables. KWin uses
// the executable path as a layer-shell window's resourceClass, so one binary
// cannot represent both the blurred card and the unblurred dim surface.

#include <cerrno>
#include <cstdio>
#include <functional>
#include <optional>
#include <string>
#include <utility>

#include <fcntl.h>
#include <sys/ioctl.h>
#include <unistd.h>

#include <QCoreApplication>
#include <QDir>
#include <QEvent>
#include <QFileInfo>
#include <QGuiApplication>
#include <QJsonDocument>
#include <QJsonObject>
#include <QJsonParseError>
#include <QMetaObject>
#include <QObject>
#include <QPointF>
#include <QPolygon>
#include <QProcess>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickWindow>
#include <QRegion>
#include <QSocketNotifier>
#include <QTimer>
#include <QUrl>
#include <QVariant>
#include <QVariantList>
#include <QVariantMap>
#include <QtMath>

#ifndef SURFBOARD_DIALOG_DIM
#include <KWindowEffects>
#endif

namespace {

void writeRawLine(const QByteArray &line)
{
    std::fwrite(line.constData(), 1, static_cast<size_t>(line.size()), stdout);
    std::fputc('\n', stdout);
    std::fflush(stdout);
}

void writeJsonLine(const QJsonObject &object)
{
    writeRawLine(QJsonDocument(object).toJson(QJsonDocument::Compact));
}

class StdinLines final : public QObject
{
public:
    using LineHandler = std::function<void(const QByteArray &)>;
    using EofHandler = std::function<void()>;

    StdinLines(LineHandler lineHandler, EofHandler eofHandler, QObject *parent)
        : QObject(parent)
        , m_lineHandler(std::move(lineHandler))
        , m_eofHandler(std::move(eofHandler))
    {
        const int flags = ::fcntl(STDIN_FILENO, F_GETFL);
        if (flags >= 0)
            ::fcntl(STDIN_FILENO, F_SETFL, flags | O_NONBLOCK);

        m_notifier = new QSocketNotifier(STDIN_FILENO, QSocketNotifier::Read, this);
        connect(m_notifier, &QSocketNotifier::activated, this,
                [this]() { readAvailable(); });
    }

    /// Input not yet handled: bytes still in the pipe, or part of a line.
    bool hasPending() const
    {
        int waiting = 0;
        return !m_buffer.isEmpty()
            || (::ioctl(STDIN_FILENO, FIONREAD, &waiting) == 0 && waiting > 0);
    }

    /// Stop reading and close the pipe: from here a write fails at the
    /// writer, which retries on a fresh helper, instead of landing unread.
    void close()
    {
        m_notifier->setEnabled(false);
        ::close(STDIN_FILENO);
    }

private:
    void readAvailable()
    {
        char chunk[4096];
        for (;;) {
            const ssize_t count = ::read(STDIN_FILENO, chunk, sizeof(chunk));
            if (count > 0) {
                m_buffer.append(chunk, count);
                continue;
            }
            if (count < 0 && errno == EINTR)
                continue;
            if (count < 0 && (errno == EAGAIN || errno == EWOULDBLOCK))
                break;

            m_notifier->setEnabled(false);
            if (m_eofHandler)
                m_eofHandler();
            return;
        }

        for (qsizetype newline = m_buffer.indexOf('\n'); newline >= 0;
             newline = m_buffer.indexOf('\n')) {
            const QByteArray line = m_buffer.first(newline);
            m_buffer.remove(0, newline + 1);
            if (!line.trimmed().isEmpty() && m_lineHandler)
                m_lineHandler(line);
        }
    }

    QSocketNotifier *m_notifier = nullptr;
    QByteArray m_buffer;
    LineHandler m_lineHandler;
    EofHandler m_eofHandler;
};

#ifdef SURFBOARD_DIALOG_DIM

class DimBridge final : public QObject
{
    Q_OBJECT

public:
    explicit DimBridge(QObject *parent = nullptr)
        : QObject(parent)
    {
    }

    void setRoot(QObject *root) { m_root = root; }

    void handleLine(const QByteArray &line)
    {
        if (!m_root)
            return;
        const QByteArray command = line.trimmed();
        if (command == "show")
            QMetaObject::invokeMethod(m_root, "showBackdrop", Qt::DirectConnection);
        else if (command == "hide")
            QMetaObject::invokeMethod(m_root, "hideBackdrop", Qt::DirectConnection);
    }

    void handleEof()
    {
        if (!m_root
            || !QMetaObject::invokeMethod(m_root, "beginExit", Qt::DirectConnection)) {
            QCoreApplication::quit();
        }
    }

    Q_INVOKABLE void reportTap() { writeRawLine(QByteArrayLiteral("tap")); }

private:
    QObject *m_root = nullptr;
};

#else

class DialogBridge final : public QObject
{
    Q_OBJECT
    Q_PROPERTY(qreal surfaceScale READ surfaceScale NOTIFY surfaceScaleChanged)

public:
    explicit DialogBridge(QObject *parent = nullptr)
        : QObject(parent)
    {
        // Idle exit. The helper starts lazily with the first dialog and used to
        // stay resident afterwards, as the menu helper does; but a dialog is
        // rare, and a resident card and its full-screen dim held ~440 MiB
        // (most of it GPU memory) for the rest of the session after one
        // rename. Some seconds after the last session closes it leaves; the
        // host starts it again for the next dialog (~600 ms, as the first).
        // SURFBOARD_DIALOG_IDLE_MS overrides the 20 s.
        bool ok = false;
        const int idleMs = qEnvironmentVariableIntValue("SURFBOARD_DIALOG_IDLE_MS", &ok);
        m_idle.setSingleShot(true);
        m_idle.setInterval(ok && idleMs >= 0 ? idleMs : 20000);
        connect(&m_idle, &QTimer::timeout, this, [this]() {
            if (m_session || m_queued)
                return;
            // A request on its way wins: stay up for it. Otherwise the pipe
            // closes at once, before the (slower) teardown: a request the
            // host writes from here on fails there, and the host's one retry
            // starts a fresh helper for it (DialogHost::present) instead of
            // it reaching a process that will never read it.
            if (m_inputPending && m_inputPending()) {
                m_idle.start();
                return;
            }
            if (m_closeInput)
                m_closeInput();
            QCoreApplication::quit();
        });
        connect(qApp, &QCoreApplication::aboutToQuit, this, [this]() {
            if (!m_dim)
                return;
            // Let the child observe EOF and play its own fade. Detaching the
            // QProcess object prevents its destructor from killing the child
            // during QCoreApplication teardown.
            m_dim->closeWriteChannel();
            m_dim->setParent(nullptr);
            m_dim = nullptr;
        });
    }

    void setInput(std::function<bool()> pending, std::function<void()> close)
    {
        m_inputPending = std::move(pending);
        m_closeInput = std::move(close);
    }

    void setRoot(QObject *root, QQuickWindow *window)
    {
        m_root = root;
        m_window = window;
        if (m_window)
            m_window->installEventFilter(this);
        Q_EMIT surfaceScaleChanged();
    }

    qreal surfaceScale() const
    {
        // QScreen may report the integer buffer scale while the Wayland window
        // uses a fractional viewport scale (2 vs 1.5 on a 150% output).
        return m_window ? m_window->effectiveDevicePixelRatio() : 1.0;
    }

    void handleRequestLine(const QByteArray &line)
    {
        QJsonParseError error;
        const QJsonDocument document = QJsonDocument::fromJson(line, &error);
        if (error.error != QJsonParseError::NoError || !document.isObject()) {
            qWarning("surfboard-dialog: ignoring malformed JSON input: %s",
                     qPrintable(error.errorString()));
            return;
        }

        const QJsonObject request = document.object();
        const QString operation = request.value(QStringLiteral("op")).toString();
        if (operation == QLatin1String("dismiss")) {
            dismissAll();
            return;
        }
        if (operation == QLatin1String("accept")) {
            hostAccept(request.value(QStringLiteral("token")).toString());
            return;
        }
        if (operation == QLatin1String("reject")) {
            hostReject(request.value(QStringLiteral("token")).toString(),
                       request.value(QStringLiteral("message")).toString());
            return;
        }
        showRequest(request);
    }

    Q_INVOKABLE bool submit(const QVariantMap &values)
    {
        if (!m_session || !m_session->presented || m_session->pending
            || m_session->closing) {
            return false;
        }

        m_session->pending = true;
        writeJsonLine(QJsonObject{
            {QStringLiteral("token"), m_session->token},
            {QStringLiteral("action"), QStringLiteral("submit")},
            {QStringLiteral("values"), QJsonObject::fromVariantMap(values)},
        });
        return true;
    }

    Q_INVOKABLE void cancel()
    {
        if (m_session && !m_session->closing)
            beginClose(true);
    }

    Q_INVOKABLE void animationFinished()
    {
        if (!m_session || !m_session->closing)
            return;
        finishClosedSession();
    }

    Q_INVOKABLE QString localFilePath(const QUrl &url) const
    {
        return url.isLocalFile() ? url.toLocalFile() : url.toString();
    }

    /// Turn a filesystem path into a file:// URL for Image.source. A bare
    /// "/home/…" assigned to a url property is resolved against the QML
    /// component's base URL: harmless when the card is loaded from a directory
    /// (SURFBOARD_DIALOG_QML_DIR), but from the shipped resource it becomes
    /// "qrc:/home/…" and the preview silently goes blank — which is why this
    /// only ever broke in packaged builds. Also percent-encodes spaces and '#'.
    Q_INVOKABLE QUrl fileUrl(const QString &path) const
    {
        return QUrl::fromLocalFile(path);
    }

    /// Show or hide the backdrop mid-session. The chooser is an ordinary
    /// window, so it stacks BELOW the dim's Overlay layer surface: left up, it
    /// would dim and (with force-blur on the class) blur the chooser out of
    /// legibility, which is exactly how the file picker looked "broken".
    Q_INVOKABLE void setBackdrop(bool on)
    {
        if (m_session && !m_session->closing)
            sendDim(on ? "show\n" : "hide\n");
    }

    /// Re-run the post-map blur ladder. QML calls this after the card is
    /// re-mapped (the file chooser unmaps it), where a single region write can
    /// land before the compositor has the new surface.
    Q_INVOKABLE void refreshBlurSoon()
    {
        if (m_session && !m_session->closing)
            scheduleBlurRetries(m_session->serial);
    }

    Q_INVOKABLE void setBlurPolygon(const QVariantList &points)
    {
        QPointF centre;
        for (const QVariant &point : points)
            centre += point.toPointF();
        if (!points.isEmpty())
            centre /= points.size();

        QPolygon polygon;
        polygon.reserve(points.size());
        for (const QVariant &point : points) {
            const QPointF p = point.toPointF();
            polygon << QPoint(p.x() < centre.x() ? qCeil(p.x()) : qFloor(p.x()),
                              p.y() < centre.y() ? qCeil(p.y()) : qFloor(p.y()));
        }

        const QRegion region = polygon.isEmpty() ? QRegion() : QRegion(polygon);
        if (!m_window || (m_everApplied && m_applied == region))
            return;

        m_applied = region;
        m_everApplied = true;
        if (region.isEmpty()) {
            m_window->setMask(QRegion());
            KWindowEffects::enableBlurBehind(m_window, false, QRegion());
            KWindowEffects::enableBackgroundContrast(
                m_window, false, 1.0, 1.0, 1.0, QRegion());
            return;
        }

        m_window->setMask(region);
        KWindowEffects::enableBlurBehind(m_window, true, region);
        KWindowEffects::enableBackgroundContrast(
            m_window, true, 1.0, 1.0, 1.0, region);
    }

Q_SIGNALS:
    void surfaceScaleChanged();

protected:
    bool eventFilter(QObject *watched, QEvent *event) override
    {
        if (watched == m_window && event->type() == QEvent::DevicePixelRatioChange)
            Q_EMIT surfaceScaleChanged();
        return QObject::eventFilter(watched, event);
    }

private:
    struct Session {
        QJsonObject spec;
        QString token;
        bool pending = false;
        bool closing = false;
        bool presented = false;
        quint64 serial = 0;
    };

    void showRequest(const QJsonObject &request)
    {
        if (m_queued) {
            reportCancel(m_queued->value(QStringLiteral("token")).toString());
            m_queued.reset();
        }

        if (m_session) {
            if (!m_session->closing)
                beginClose(true);
            m_queued = request;
            return;
        }

        startSession(request);
    }

    void startSession(const QJsonObject &spec)
    {
        m_idle.stop();
        const bool coldDim = ensureDim();
        sendDim("show\n");

        Session session;
        session.spec = spec;
        session.token = spec.value(QStringLiteral("token")).toString();
        session.serial = ++m_serial;
        m_session = std::move(session);

        // On first use, let the separately-started QML client map before the
        // already-resident card. Thereafter the dim is loaded and maps at once;
        // Dialog.qml's own 32 ms settle gate keeps ordering deterministic.
        const int delay = coldDim ? 160 : 0;
        const quint64 serial = m_session->serial;
        QTimer::singleShot(delay, this, [this, serial]() {
            if (!m_session || m_session->serial != serial || m_session->closing)
                return;
            presentCurrent();
        });
    }

    void presentCurrent()
    {
        if (!m_session || !m_root)
            return;

        const QVariant spec = m_session->spec.toVariantMap();
        if (!QMetaObject::invokeMethod(m_root, "presentDialog", Qt::DirectConnection,
                                       Q_ARG(QVariant, spec))) {
            qWarning("surfboard-dialog: QML presentDialog() is unavailable");
            beginClose(true);
            return;
        }
        m_session->presented = true;
        scheduleBlurRetries(m_session->serial);
    }

    void scheduleBlurRetries(quint64 serial)
    {
        for (const int delay : {0, 32, 120, 350}) {
            QTimer::singleShot(delay, this, [this, serial]() {
                if (!m_root || !m_session || m_session->serial != serial
                    || m_session->closing) {
                    return;
                }
                QMetaObject::invokeMethod(m_root, "updateBlurRegion",
                                          Qt::DirectConnection);
            });
        }
    }

    void beginClose(bool report)
    {
        if (!m_session || m_session->closing)
            return;

        if (report)
            reportCancel(m_session->token);
        m_session->closing = true;
        m_session->pending = false;
        sendDim("hide\n");

        if (!m_session->presented || !m_root
            || !QMetaObject::invokeMethod(m_root, "beginClose",
                                          Qt::DirectConnection)) {
            QTimer::singleShot(0, this, [this]() { finishClosedSession(); });
        }
    }

    void finishClosedSession()
    {
        if (!m_session || !m_session->closing)
            return;
        m_session.reset();
        if (!m_queued) {
            m_idle.start();
            return;
        }
        const QJsonObject next = *m_queued;
        m_queued.reset();
        QTimer::singleShot(0, this, [this, next]() { startSession(next); });
    }

    void dismissAll()
    {
        if (m_queued) {
            reportCancel(m_queued->value(QStringLiteral("token")).toString());
            m_queued.reset();
        }
        if (m_session && !m_session->closing)
            beginClose(true);
    }

    void hostAccept(const QString &token)
    {
        if (!m_session || m_session->token != token || !m_session->pending
            || m_session->closing) {
            return;
        }
        beginClose(false);
    }

    void hostReject(const QString &token, const QString &message)
    {
        if (!m_session || m_session->token != token || !m_session->pending
            || m_session->closing || !m_root) {
            return;
        }
        m_session->pending = false;
        QMetaObject::invokeMethod(m_root, "rejectDialog", Qt::DirectConnection,
                                  Q_ARG(QVariant, QVariant(message)));
    }

    static void reportCancel(const QString &token)
    {
        writeJsonLine(QJsonObject{
            {QStringLiteral("token"), token},
            {QStringLiteral("action"), QStringLiteral("cancel")},
        });
    }

    bool ensureDim()
    {
        if (m_dim && m_dim->state() != QProcess::NotRunning)
            return false;
        if (m_dim) {
            m_dim->deleteLater();
            m_dim = nullptr;
        }

        auto *process = new QProcess(this);
        process->setProgram(QDir(QCoreApplication::applicationDirPath())
                                .filePath(QStringLiteral("surfboard-dialog-dim")));
        process->setProcessChannelMode(QProcess::SeparateChannels);
        connect(process, &QProcess::readyReadStandardOutput, this,
                [this, process]() { readDimOutput(process); });
        connect(process, &QProcess::errorOccurred, this,
                [](QProcess::ProcessError error) {
                    qWarning("surfboard-dialog: backdrop process error %d",
                             static_cast<int>(error));
                });
        connect(process,
                qOverload<int, QProcess::ExitStatus>(&QProcess::finished), this,
                [this, process](int, QProcess::ExitStatus) {
                    if (m_dim == process)
                        m_dim = nullptr;
                    process->deleteLater();
                });
        process->start();
        if (!process->waitForStarted(1000)) {
            qWarning("surfboard-dialog: failed to start sibling backdrop: %s",
                     qPrintable(process->errorString()));
            process->deleteLater();
            return false;
        }
        m_dim = process;
        return true;
    }

    void sendDim(const char *line)
    {
        if (m_dim && m_dim->state() == QProcess::Running)
            m_dim->write(line);
    }

    void readDimOutput(QProcess *process)
    {
        m_dimOutput.append(process->readAllStandardOutput());
        for (qsizetype newline = m_dimOutput.indexOf('\n'); newline >= 0;
             newline = m_dimOutput.indexOf('\n')) {
            const QByteArray line = m_dimOutput.first(newline).trimmed();
            m_dimOutput.remove(0, newline + 1);
            // A tap on the backdrop is deliberately inert: this dialog closes
            // on Save, Cancel, Esc, or a host dismiss — never on a stray click
            // outside it. The line is still drained so the pipe cannot fill.
            Q_UNUSED(line);
        }
    }

    QObject *m_root = nullptr;
    QQuickWindow *m_window = nullptr;
    QProcess *m_dim = nullptr;
    QByteArray m_dimOutput;
    std::optional<Session> m_session;
    std::optional<QJsonObject> m_queued;
    QRegion m_applied;
    bool m_everApplied = false;
    quint64 m_serial = 0;
    QTimer m_idle;
    std::function<bool()> m_inputPending;
    std::function<void()> m_closeInput;
};

#endif

} // namespace

int main(int argc, char **argv)
{
    qputenv("QT_QPA_PLATFORM", QByteArrayLiteral("wayland"));
#ifndef SURFBOARD_DIALOG_DIM
    // Route QtQuick's FileDialog through xdg-desktop-portal so "Choose File…"
    // is the desktop's own file chooser in its own process. Without a platform
    // theme Qt falls back to its bundled QML dialog, which lands as a second
    // window of THIS application: unstyled, and — because KWin keys blur on
    // the resourceClass — frosted by the card's own blur rule.
    if (!qEnvironmentVariableIsSet("QT_QPA_PLATFORMTHEME"))
        qputenv("QT_QPA_PLATFORMTHEME", QByteArrayLiteral("xdgdesktopportal"));
#endif
    QGuiApplication app(argc, argv);
    app.setQuitOnLastWindowClosed(false);

    const QString executableName =
        QFileInfo(QCoreApplication::applicationFilePath()).fileName();
    app.setApplicationName(executableName);
    app.setDesktopFileName(executableName);

    QQmlApplicationEngine engine;

    // Cosmetic iteration loop: with SURFBOARD_DIALOG_QML_DIR pointing at
    // dialog/qml, the card loads its QML from disk, so a layout tweak is a
    // restart rather than a rebuild. Unset (the shipped path) it runs from the
    // compiled resource. scripts/dialog-preview.sh drives this.
    const QString qmlDir = qEnvironmentVariable("SURFBOARD_DIALOG_QML_DIR");
    const auto qmlUrl = [&qmlDir](const char *name) {
        return qmlDir.isEmpty()
            ? QUrl(QStringLiteral("qrc:/qml/%1").arg(QLatin1String(name)))
            : QUrl::fromLocalFile(QDir(qmlDir).filePath(QLatin1String(name)));
    };

#ifdef SURFBOARD_DIALOG_DIM
    DimBridge bridge;
    engine.rootContext()->setContextProperty(QStringLiteral("dimBridge"), &bridge);
    engine.load(qmlUrl("Dim.qml"));
    if (engine.rootObjects().isEmpty()) {
        qWarning("surfboard-dialog-dim: Dim.qml failed to load");
        return 65;
    }
    bridge.setRoot(engine.rootObjects().constFirst());
    StdinLines input([&bridge](const QByteArray &line) { bridge.handleLine(line); },
                     [&bridge]() { bridge.handleEof(); }, &app);
#else
    DialogBridge bridge;
    engine.rootContext()->setContextProperty(QStringLiteral("dialogBridge"), &bridge);
    engine.load(qmlUrl("Dialog.qml"));
    if (engine.rootObjects().isEmpty()) {
        qWarning("surfboard-dialog: Dialog.qml failed to load");
        return 65;
    }
    QObject *root = engine.rootObjects().constFirst();
    bridge.setRoot(root, qobject_cast<QQuickWindow *>(root));
    StdinLines input(
        [&bridge](const QByteArray &line) { bridge.handleRequestLine(line); },
        [&app]() { app.quit(); }, &app);
    bridge.setInput([&input]() { return input.hasPending(); }, [&input]() { input.close(); });
#endif

    return app.exec();
}

#include "main.moc"
