// surfboard-klauncher — the dock's long-lived application launcher.
//
// The dock must never own the processes of the apps it launches: anything
// spawned as a dock child shares its cgroup, so a `systemctl --user restart`
// of a packaged dock (or a dev Ctrl+C) would take every launched app with it.
// This companion hands each launch to KIO::ApplicationLauncherJob, whose
// systemd runner asks the *user manager* to spawn the app as a transient
// `app-….service` in app.slice — Plasma/systemd owns the process, the dock
// only requests it. KIO also covers Exec field codes, Terminal=true, desktop
// actions, D-Bus activation, and startup notification.
//
// It is spawned once at dock startup (same sibling pattern as the plate) and
// reads newline-delimited JSON requests on stdin:
//   {"op":"launch","id":"<desktop-name>","token":"<xdg-activation token>"}
//   {"op":"open","id":"<desktop-name>","uri":"file:///…","token":"…"}
//   {"op":"action","id":"<desktop-name>","action":"<action-id>","token":"…"}
// `token` is optional; when present it is forwarded so the launched window can
// take focus. A failed launch is logged on stderr (the dock inherits it) and
// reported to the dock as one line on stdout, which it shows as a notification:
//   {"event":"failed","id":"<desktop-name>","name":"<app name>","error":"<message>"}
// (`name` only when the entry is installed: GIO, which the dock reads names
// with, refuses an entry whose program is missing, the common failure.)
// A launch that started is reported with its processes, which the dock
// watches for an app that quits at once (src/launch_watch.rs):
//   {"event":"launched","id":"<desktop-name>","name":"<app name>","pids":[<pid>,…]}
// stdin EOF means the dock is gone and the companion exits with it.

#include <QGuiApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QSocketNotifier>
#include <QUrl>

#include <KIO/ApplicationLauncherJob>
#include <KIO/Global>
#include <KService>

#include <errno.h>
#include <fcntl.h>
#include <unistd.h>

#include <string>

static void writeEvent(const QJsonObject &event)
{
    const QByteArray line = QJsonDocument(event).toJson(QJsonDocument::Compact);
    fwrite(line.constData(), 1, static_cast<size_t>(line.size()), stdout);
    fputc('\n', stdout);
    fflush(stdout);
}

static void reportFailure(const QString &id, const QString &name, const QString &describe,
                          const QString &message)
{
    fprintf(stderr, "[klauncher] %s: %s\n", qPrintable(describe), qPrintable(message));
    QJsonObject event{{QStringLiteral("event"), QStringLiteral("failed")},
                      {QStringLiteral("id"), id},
                      {QStringLiteral("error"), message}};
    if (!name.isEmpty()) {
        event.insert(QStringLiteral("name"), name);
    }
    writeEvent(event);
}

// KIO counts a launch as done once its process runs; the dock watches it.
static void reportLaunched(const QString &id, const QString &name, const QList<qint64> &pids)
{
    QJsonArray processes;
    for (const qint64 pid : pids) {
        processes.append(pid);
    }
    if (!processes.isEmpty()) {
        writeEvent({{QStringLiteral("event"), QStringLiteral("launched")},
                    {QStringLiteral("id"), id},
                    {QStringLiteral("name"), name},
                    {QStringLiteral("pids"), processes}});
    }
}

static void runJob(KIO::ApplicationLauncherJob *job, const QString &token, const QString &id,
                   const QString &name, const QString &describe)
{
    if (!token.isEmpty()) {
        // On Wayland the "startup id" is the xdg-activation token; KIO places
        // it in the child's XDG_ACTIVATION_TOKEN so the new window may focus.
        job->setStartupId(token.toUtf8());
    }
    QObject::connect(job, &KJob::result, job, [job, id, name, describe] {
        // A cancelled launch is the user's choice, not a failure.
        const int error = job->error();
        if (!error) {
            reportLaunched(id, name, job->pids());
        } else if (error != KJob::KilledJobError && error != KIO::ERR_USER_CANCELED) {
            reportFailure(id, name, describe, job->errorString());
        }
    });
    job->start();
}

static void handleRequest(const QByteArray &line)
{
    QJsonParseError parseError;
    const QJsonDocument doc = QJsonDocument::fromJson(line, &parseError);
    if (!doc.isObject()) {
        fprintf(stderr, "[klauncher] bad request (%s): %s\n",
                qPrintable(parseError.errorString()), line.constData());
        return;
    }
    const QJsonObject request = doc.object();
    const QString op = request.value(QStringLiteral("op")).toString();
    const QString id = request.value(QStringLiteral("id")).toString();
    const QString token = request.value(QStringLiteral("token")).toString();

    const KService::Ptr service = KService::serviceByDesktopName(id);
    if (!service) {
        reportFailure(id, {}, id,
                      QStringLiteral("Its desktop entry, %1.desktop, is no longer installed.").arg(id));
        return;
    }

    if (op == QLatin1String("launch")) {
        runJob(new KIO::ApplicationLauncherJob(service), token, id, service->name(), id);
        return;
    }
    if (op == QLatin1String("open")) {
        const QString uri = request.value(QStringLiteral("uri")).toString();
        auto *job = new KIO::ApplicationLauncherJob(service);
        job->setUrls({QUrl(uri)});
        runJob(job, token, id, service->name(), id + QLatin1String(" open ") + uri);
        return;
    }
    if (op == QLatin1String("action")) {
        const QString actionId = request.value(QStringLiteral("action")).toString();
        const auto actions = service->actions();
        for (const KServiceAction &action : actions) {
            if (action.name() == actionId) {
                runJob(new KIO::ApplicationLauncherJob(action), token, id,
                       QStringLiteral("%1 (%2)").arg(service->name(), action.text()),
                       id + QLatin1Char(':') + actionId);
                return;
            }
        }
        reportFailure(id, service->name(), id + QLatin1Char(':') + actionId,
                      QStringLiteral("It no longer offers the action \u201c%1\u201d.").arg(actionId));
        return;
    }
    fprintf(stderr, "[klauncher] unknown op \"%s\"\n", qPrintable(op));
}

int main(int argc, char **argv)
{
    // Gui (not Core): KIO's startup-notification/activation plumbing wants a
    // windowing platform. No window is ever created.
    QGuiApplication app(argc, argv);
    QGuiApplication::setApplicationName(QStringLiteral("surfboard-klauncher"));
    // KJob holds a QEventLoopLocker while running; with Qt's quit-lock enabled
    // the app would exit the moment the first launch job finishes. This is a
    // daemon — only stdin EOF ends it.
    app.setQuitLockEnabled(false);

    fcntl(STDIN_FILENO, F_SETFL, fcntl(STDIN_FILENO, F_GETFL) | O_NONBLOCK);
    static std::string buffer;
    QSocketNotifier notifier(STDIN_FILENO, QSocketNotifier::Read);
    QObject::connect(&notifier, &QSocketNotifier::activated, &app, [&app] {
        char chunk[4096];
        for (;;) {
            const ssize_t n = read(STDIN_FILENO, chunk, sizeof chunk);
            if (n > 0) {
                buffer.append(chunk, static_cast<size_t>(n));
                continue;
            }
            if (n < 0 && (errno == EAGAIN || errno == EWOULDBLOCK)) {
                break;
            }
            if (n < 0 && errno == EINTR) {
                continue;
            }
            if (n < 0) {
                fprintf(stderr, "[klauncher] stdin read failed (errno=%d); exiting\n", errno);
            }
            app.quit(); // EOF or hard error: the dock is gone
            return;
        }
        size_t start = 0;
        for (size_t nl; (nl = buffer.find('\n', start)) != std::string::npos; start = nl + 1) {
            const QByteArray line(buffer.data() + start, static_cast<int>(nl - start));
            if (!line.trimmed().isEmpty()) {
                handleRequest(line);
            }
        }
        buffer.erase(0, start);
    });

    return app.exec();
}
