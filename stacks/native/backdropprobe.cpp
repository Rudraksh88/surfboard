#include "backdropprobe.h"
#include <QDBusConnection>
#include <QDBusError>
#include <QDBusMessage>
#include <QDBusMetaType>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <algorithm>
#include <cmath>

namespace {
constexpr int kMaxAttempts = 6;
}

BackdropProbe::BackdropProbe(QObject *parent) : QObject(parent) {
    qDBusRegisterMetaType<QList<double>>();
    m_retry.setSingleShot(true);
    connect(&m_retry, &QTimer::timeout, this, &BackdropProbe::probe);
    m_watcher.setConnection(QDBusConnection::sessionBus());
    m_watcher.setWatchMode(QDBusServiceWatcher::WatchForRegistration);
    connect(&m_watcher, &QDBusServiceWatcher::serviceRegistered, this, [this] {
        // A new compositor knows no probes and sends no reset for them.
        m_capabilities.reset();
        if (m_enabled) { m_attempts = 0; schedule(500); }
    });
}

void BackdropProbe::setService(const QString &service, const QString &path, const QString &interface) {
    m_service = service; m_path = path; m_interface = interface;
    m_watcher.setWatchedServices({service});
}

void BackdropProbe::setAppId(const QString &appId) {
    if (appId == m_appId) return;
    m_appId = appId;
    emit changed();
    if (m_enabled) schedule(m_settleMs);
}

void BackdropProbe::setRect(const QRectF &rect) {
    if (rect == m_rect) return;
    m_rect = rect;
    emit changed();
    if (m_enabled) schedule(m_settleMs);
}

void BackdropProbe::setBins(int bins) {
    bins = std::clamp(bins, 0, kMaxBins);
    if (bins == m_bins) return;
    m_bins = bins;
    emit changed();
    if (m_enabled) schedule(m_settleMs);
}

void BackdropProbe::setRequiredCapability(const QString &token) {
    if (token == m_requiredCapability) return;
    m_requiredCapability = token;
    emit changed();
    if (m_enabled) schedule(m_settleMs);
}

void BackdropProbe::setPoints(const QList<QPointF> &points) {
    if (points == m_points) return;
    m_points = points.mid(0, kMaxBins);
    emit changed();
    // Values for the old points would land on the wrong labels.
    if (!m_luma.isEmpty()) {
        m_luma.clear();
        emit lumaChanged();
    }
    if (m_enabled) schedule(m_settleMs);
}

void BackdropProbe::setSettleMs(int ms) {
    ms = std::max(0, ms);
    if (ms == m_settleMs) return;
    m_settleMs = ms;
    emit changed();
}

void BackdropProbe::setEnabled(bool enabled) {
    if (enabled == m_enabled) return;
    m_enabled = enabled;
    emit changed();
    if (enabled) {
        m_watcher.setWatchedServices({m_service});
        m_attempts = 0;
        schedule(0);
        return;
    }
    m_retry.stop();
    ++m_generation;
    if (m_active && !m_appId.isEmpty()) {
        auto call = QDBusMessage::createMethodCall(m_service, m_path, m_interface, QStringLiteral("clearSurfaceProbe"));
        call << m_appId;
        QDBusConnection::sessionBus().asyncCall(call, 2000);
    }
    setState(false, QStringLiteral("disabled"));
    if (!m_luma.isEmpty()) {
        m_luma.clear();
        emit lumaChanged();
    }
}

void BackdropProbe::setState(bool active, const QString &status) {
    if (active == m_active && status == m_status) return;
    m_active = active; m_status = status;
    emit stateChanged();
}

void BackdropProbe::schedule(int delayMs) {
    ++m_generation;
    // Readings in flight are for what was registered before: ignored until
    // the effect accepts the new strip or points.
    if (m_active) setState(false, QStringLiteral("registering"));
    if (delayMs > 0) {
        m_retry.start(delayMs);
        return;
    }
    // At once (the Fan registers its points as its window maps): with the
    // capabilities known, the registration is on the bus before this returns.
    m_retry.stop();
    probe();
}

void BackdropProbe::effectReset() {
    // A reloaded effect may be another build.
    m_capabilities.reset();
    probe();
}

void BackdropProbe::probe() {
    if (!m_enabled || m_appId.isEmpty()) return;
    auto bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) { setState(false, QStringLiteral("no session bus")); return; }
    if (!m_signalsConnected) {
        m_signalsConnected = bus.connect(m_service, m_path, m_interface, QStringLiteral("surfaceShapesReset"), this,
                                         SLOT(effectReset()))
            && bus.connect(m_service, m_path, m_interface, QStringLiteral("surfaceProbe"), this,
                           SLOT(onSurfaceProbe(QString, QList<double>)));
    }
    // The capabilities are asked as soon as the probe is enabled, before it
    // has a strip or points, so the first registration needs one call.
    if (m_capabilities) {
        registerIfCapable();
        return;
    }
    ++m_attempts;
    const auto generation = m_generation;
    auto call = QDBusMessage::createMethodCall(m_service, m_path, m_interface, QStringLiteral("capabilities"));
    auto *watcher = new QDBusPendingCallWatcher(bus.asyncCall(call, 2000), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, generation](QDBusPendingCallWatcher *w) {
        w->deleteLater();
        if (generation != m_generation) return;
        QDBusPendingReply<QStringList> reply = *w;
        if (reply.isError()) {
            setState(false, QStringLiteral("effect not reachable: ") + reply.error().message());
            if (m_attempts < kMaxAttempts) m_retry.start(250 << m_attempts);
            return;
        }
        m_capabilities = reply.value();
        registerIfCapable();
    });
}

void BackdropProbe::registerIfCapable() {
    if (m_points.isEmpty() && (m_bins < 1 || !m_rect.isValid())) return;
    QStringList required{QStringLiteral("surface-probe")};
    if (!m_points.isEmpty()) required << QStringLiteral("surface-probe-points");
    if (!m_requiredCapability.isEmpty()) required << m_requiredCapability;
    for (const QString &token : required) {
        if (!m_capabilities->contains(token)) {
            setState(false, QStringLiteral("effect lacks ") + token);
            return;
        }
    }
    registerStrip();
}

void BackdropProbe::registerStrip() {
    const auto generation = m_generation;
    QDBusMessage call;
    if (m_points.isEmpty()) {
        call = QDBusMessage::createMethodCall(m_service, m_path, m_interface, QStringLiteral("setSurfaceProbe"));
        call << m_appId << m_rect.x() << m_rect.y() << m_rect.width() << m_rect.height() << m_bins;
    } else {
        QList<double> xy;
        xy.reserve(m_points.size() * 2);
        for (const QPointF &point : std::as_const(m_points)) xy << point.x() << point.y();
        call = QDBusMessage::createMethodCall(m_service, m_path, m_interface, QStringLiteral("setSurfaceProbePoints"));
        call << m_appId << QVariant::fromValue(xy);
    }
    auto *watcher = new QDBusPendingCallWatcher(QDBusConnection::sessionBus().asyncCall(call, 2000), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, generation](QDBusPendingCallWatcher *w) {
        w->deleteLater();
        if (generation != m_generation) return;
        QDBusPendingReply<bool> reply = *w;
        if (reply.isError() || !reply.value()) {
            // Ask again next time: the effect may have gone or changed.
            if (reply.isError()) m_capabilities.reset();
            setState(false, QStringLiteral("effect rejected the probe")
                                + (reply.isError() ? QStringLiteral(": ") + reply.error().message() : QString()));
            return;
        }
        setState(true, m_points.isEmpty() ? QStringLiteral("probing %1 bins for %2").arg(m_bins).arg(m_appId)
                                          : QStringLiteral("probing %1 points for %2").arg(m_points.size()).arg(m_appId));
    });
}

void BackdropProbe::onSurfaceProbe(const QString &appId, const QList<double> &luma) {
    if (appId != m_appId || luma.size() != expectedValues() || !m_enabled || !m_active) return;
    applyLuma(luma);
}

void BackdropProbe::applyLuma(const QList<double> &luma) {
    m_luma = QList<qreal>(luma.cbegin(), luma.cend());
    emit lumaChanged();
}

qreal BackdropProbe::lumaAt(qreal x) const {
    const int n = int(m_luma.size());
    if (n == 0 || m_rect.width() <= 0) return -1;
    const qreal f = (x - m_rect.x()) / (m_rect.width() / n) - 0.5;
    const int i0 = std::clamp(int(std::floor(f)), 0, n - 1);
    const int i1 = std::min(i0 + 1, n - 1);
    const qreal t = std::clamp(f - i0, qreal(0), qreal(1));
    const qreal a = m_luma[i0];
    const qreal b = m_luma[i1];
    if (a < 0 && b < 0) return -1;
    if (a < 0) return b;
    if (b < 0) return a;
    return a + (b - a) * t;
}

qreal BackdropProbe::meanLuma(int first, int count) const {
    const int from = std::max(0, first);
    const int to = std::min(int(m_luma.size()), first + std::max(0, count));
    qreal sum = 0;
    int known = 0;
    for (int i = from; i < to; ++i) {
        if (m_luma[i] < 0) continue;
        sum += m_luma[i];
        ++known;
    }
    return known ? sum / known : -1;
}
