#include "blurshape.h"
#include <QCoreApplication>
#include <QDBusConnection>
#include <QDBusError>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QFileInfo>
#include <algorithm>

namespace {
constexpr int kMaxBackoffMs = 4000;
constexpr int kGiveUpAfterMs = 10000;
}

QString BlurShape::defaultAppId() {
    // KWin names layer-shell windows after the client executable, read from
    // /proc/<pid>/exe. The dock starts Quickshell through a symlink named for
    // process monitors (surfboard-dock), which Qt's applicationFilePath()
    // reports; the executable behind it is what KWin sees.
    const QString executable = QFileInfo(QStringLiteral("/proc/self/exe")).symLinkTarget();
    if (!executable.isEmpty()) return QFileInfo(executable).fileName();
    return QFileInfo(QCoreApplication::applicationFilePath()).fileName();
}

BlurShape::BlurShape(QObject *parent) : QObject(parent), m_appId(defaultAppId()) {
    m_retry.setSingleShot(true);
    connect(&m_retry, &QTimer::timeout, this, &BlurShape::probe);
    m_watcher.setConnection(QDBusConnection::sessionBus());
    m_watcher.setWatchMode(QDBusServiceWatcher::WatchForRegistration);
    connect(&m_watcher, &QDBusServiceWatcher::serviceRegistered, this, [this] {
        // A new compositor cannot deliver surfaceShapesReset for shapes it never had.
        if (m_enabled) { m_backoffMs = 250; m_attempts = 0; m_since.restart(); schedule(500); }
    });
}

void BlurShape::setService(const QString &service, const QString &path, const QString &interface) {
    m_service = service; m_path = path; m_interface = interface;
    m_watcher.setWatchedServices({service});
}

void BlurShape::setAppId(const QString &appId) {
    if (appId == m_appId) return;
    m_appId = appId;
    emit changed();
    if (m_enabled) schedule(0);
}

void BlurShape::setThreshold(double threshold) {
    if (threshold == m_threshold) return;
    m_threshold = threshold;
    emit changed();
    if (m_enabled) schedule(0);
}

void BlurShape::setRequiredCapability(const QString &token) {
    if (token == m_requiredCapability) return;
    m_requiredCapability = token;
    emit changed();
    if (m_enabled) schedule(0);
}

void BlurShape::setEnabled(bool enabled) {
    if (enabled == m_enabled) return;
    m_enabled = enabled;
    emit changed();
    if (enabled) {
        m_watcher.setWatchedServices({m_service});
        m_backoffMs = 250; m_attempts = 0; m_since.restart();
        schedule(0);
    } else {
        m_retry.stop();
        ++m_generation;
    }
}

void BlurShape::setState(bool supported, bool published, const QString &status) {
    if (supported == m_supported && published == m_published && status == m_status) return;
    m_supported = supported; m_published = published; m_status = status;
    emit stateChanged();
}

void BlurShape::schedule(int delayMs) {
    ++m_generation;
    m_retry.start(delayMs);
}

void BlurShape::probe() {
    if (!m_enabled || m_appId.isEmpty()) return;
    auto bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) { setState(false, false, QStringLiteral("no session bus")); return; }
    if (!m_signalConnected) {
        m_signalConnected = bus.connect(m_service, m_path, m_interface, QStringLiteral("surfaceShapesReset"), this,
                                        SLOT(probe()));
    }
    if (!m_since.isValid()) m_since.start();
    ++m_attempts;
    const auto generation = m_generation;
    auto call = QDBusMessage::createMethodCall(m_service, m_path, m_interface, QStringLiteral("capabilities"));
    auto *watcher = new QDBusPendingCallWatcher(bus.asyncCall(call, 2000), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, generation](QDBusPendingCallWatcher *w) {
        w->deleteLater();
        if (generation != m_generation) return;
        QDBusPendingReply<QStringList> reply = *w;
        if (reply.isError()) {
            const auto error = reply.error();
            const bool missing = error.type() == QDBusError::ServiceUnknown || error.type() == QDBusError::UnknownObject
                || error.type() == QDBusError::UnknownInterface || error.type() == QDBusError::NoReply;
            if (missing && m_since.elapsed() < kGiveUpAfterMs) {
                setState(false, false, QStringLiteral("effect not reachable, retrying: ") + error.message());
                m_retry.start(m_backoffMs);
                m_backoffMs = std::min(m_backoffMs * 2, kMaxBackoffMs);
            } else {
                setState(false, false, QStringLiteral("effect unavailable: ") + error.message());
            }
            return;
        }
        const QStringList tokens = reply.value();
        // The kind token is compiled in; the alpha mask itself is a global
        // toggle, so both are needed before a publish means anything.
        QStringList required{QLatin1String(kCapability), QStringLiteral("alpha-mask-enabled")};
        if (!m_requiredCapability.isEmpty()) required << m_requiredCapability;
        for (const QString &token : required) {
            if (!tokens.contains(token)) {
                setState(false, false, QStringLiteral("effect lacks ") + token + QStringLiteral(": ")
                                           + tokens.join(QLatin1Char(' ')));
                return;
            }
        }
        m_supported = true;
        publish();
    });
}

void BlurShape::publish() {
    auto bus = QDBusConnection::sessionBus();
    const auto generation = m_generation;
    auto call = QDBusMessage::createMethodCall(m_service, m_path, m_interface, QStringLiteral("setSurfaceShape"));
    // kind alpha-threshold: `radius` carries the threshold; the rest are sentinels.
    call << m_appId << QString::fromLatin1(kKind) << std::clamp(m_threshold, 0.01, 1.0) << 0.0 << -1.0 << 0.0;
    auto *watcher = new QDBusPendingCallWatcher(bus.asyncCall(call, 2000), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, generation](QDBusPendingCallWatcher *w) {
        w->deleteLater();
        if (generation != m_generation) return;
        QDBusPendingReply<bool> reply = *w;
        if (reply.isError()) { setState(true, false, QStringLiteral("publish failed: ") + reply.error().message()); return; }
        if (!reply.value()) { setState(true, false, QStringLiteral("effect rejected the shape")); return; }
        setState(true, true, QStringLiteral("published ") + QLatin1String(kKind) + QStringLiteral(" for ") + m_appId
                                 + QStringLiteral(" at ") + QString::number(m_threshold));
    });
}
