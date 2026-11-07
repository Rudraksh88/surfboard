#pragma once
#include <QDBusServiceWatcher>
#include <QList>
#include <QObject>
#include <QPointF>
#include <QRectF>
#include <QString>
#include <QTimer>
#include <QtQml/qqmlregistration.h>
#include <optional>

// How bright the backdrop behind this window is, from Better Blur DX's
// backdrop probe (docs/adaptive-dots.md; the effect's
// docs/surfboard-integration.md, "Backdrop probes"). The effect samples the
// blur it computes anyway along `rect` (surface-local logical px) into
// `bins` values and signals them only when they change; this registers the
// strip once the effect reports "surface-probe" (and requiredCapability),
// again after surfaceShapesReset or a new compositor, and holds the latest
// values. Nothing here runs per frame: `luma` changes only on a signal.
// With `points` set it probes those points instead of the strip (capability
// "surface-probe-points"): one value per point, in order (the Fan's labels
// along their curve, docs/adaptive-dots.md "Fan labels").
class BackdropProbe : public QObject {
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QString appId READ appId WRITE setAppId NOTIFY changed)
    Q_PROPERTY(QRectF rect READ rect WRITE setRect NOTIFY changed)
    Q_PROPERTY(int bins READ bins WRITE setBins NOTIFY changed)
    Q_PROPERTY(bool enabled READ enabled WRITE setEnabled NOTIFY changed)
    Q_PROPERTY(QString requiredCapability READ requiredCapability WRITE setRequiredCapability NOTIFY changed)
    // Surface-local logical px; when not empty, probed instead of rect/bins.
    Q_PROPERTY(QList<QPointF> points READ points WRITE setPoints NOTIFY changed)
    // How long a changed strip or point set settles before it is registered
    // (each registration re-blurs the window once).
    Q_PROPERTY(int settleMs READ settleMs WRITE setSettleMs NOTIFY changed)
    // True once the effect accepted the current strip.
    Q_PROPERTY(bool active READ active NOTIFY stateChanged)
    Q_PROPERTY(QString status READ status NOTIFY stateChanged)
    // Luma 0..1 per bin, left to right (per point, in order); -1 where the
    // effect had no blurred backdrop (outside the window's blur region).
    // Empty until a reading for the registered strip or points.
    Q_PROPERTY(QList<qreal> luma READ luma NOTIFY lumaChanged)
    // True while there is a reading (luma is not empty).
    Q_PROPERTY(bool reading READ reading NOTIFY lumaChanged)
public:
    explicit BackdropProbe(QObject *parent = nullptr);
    QString appId() const { return m_appId; }
    QRectF rect() const { return m_rect; }
    int bins() const { return m_bins; }
    bool enabled() const { return m_enabled; }
    QString requiredCapability() const { return m_requiredCapability; }
    QList<QPointF> points() const { return m_points; }
    int settleMs() const { return m_settleMs; }
    bool active() const { return m_active; }
    QString status() const { return m_status; }
    QList<qreal> luma() const { return m_luma; }
    bool reading() const { return !m_luma.isEmpty(); }
    void setAppId(const QString &appId);
    void setRect(const QRectF &rect);
    void setBins(int bins);
    void setEnabled(bool enabled);
    void setRequiredCapability(const QString &token);
    void setPoints(const QList<QPointF> &points);
    void setSettleMs(int ms);
    // Tests point this at a stand-in service.
    void setService(const QString &service, const QString &path, const QString &interface);

    // The backdrop's luma at surface x: interpolated between bin centres,
    // from the nearer known bin at an unknown neighbour, -1 if unknown.
    Q_INVOKABLE qreal lumaAt(qreal x) const;
    // The mean of the known values in [first, first + count), -1 if none.
    Q_INVOKABLE qreal meanLuma(int first, int count) const;
    // A reading for this probe (the D-Bus signal lands here; tests call it).
    void applyLuma(const QList<double> &luma);

    static constexpr int kMaxBins = 512;

signals:
    void changed();
    void stateChanged();
    void lumaChanged();

private slots:
    void probe();
    void effectReset();
    void onSurfaceProbe(const QString &appId, const QList<double> &luma);
private:
    void schedule(int delayMs);
    void registerStrip();
    void registerIfCapable();
    void setState(bool active, const QString &status);
    // Values a reading carries: the points', else the bins.
    int expectedValues() const { return m_points.isEmpty() ? m_bins : int(m_points.size()); }
    QString m_service = QStringLiteral("org.kde.KWin");
    QString m_path = QStringLiteral("/org/kde/KWin/Effects/BetterBlurDX");
    QString m_interface = QStringLiteral("org.kde.KWin.Effects.BetterBlurDX");
    QString m_appId;
    QRectF m_rect;
    int m_bins = 0;
    bool m_enabled = false;
    QString m_requiredCapability;
    QList<QPointF> m_points;
    int m_settleMs = 100;
    bool m_active = false;
    QString m_status;
    QList<qreal> m_luma;
    // The effect's capability tokens, asked once per effect instance.
    std::optional<QStringList> m_capabilities;
    quint64 m_generation = 0;
    int m_attempts = 0;
    QTimer m_retry;
    QDBusServiceWatcher m_watcher;
    bool m_signalsConnected = false;
};
