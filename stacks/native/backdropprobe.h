#pragma once
#include <QDBusServiceWatcher>
#include <QList>
#include <QObject>
#include <QRectF>
#include <QString>
#include <QTimer>
#include <QtQml/qqmlregistration.h>

// How bright the backdrop behind this window is, from Better Blur DX's
// backdrop probe (docs/adaptive-dots.md; the effect's
// docs/surfboard-integration.md, "Backdrop probes"). The effect samples the
// blur it computes anyway along `rect` (surface-local logical px) into
// `bins` values and signals them only when they change; this registers the
// strip once the effect reports "surface-probe" (and requiredCapability),
// again after surfaceShapesReset or a new compositor, and holds the latest
// values. Nothing here runs per frame: `luma` changes only on a signal.
class BackdropProbe : public QObject {
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QString appId READ appId WRITE setAppId NOTIFY changed)
    Q_PROPERTY(QRectF rect READ rect WRITE setRect NOTIFY changed)
    Q_PROPERTY(int bins READ bins WRITE setBins NOTIFY changed)
    Q_PROPERTY(bool enabled READ enabled WRITE setEnabled NOTIFY changed)
    Q_PROPERTY(QString requiredCapability READ requiredCapability WRITE setRequiredCapability NOTIFY changed)
    // True once the effect accepted the current strip.
    Q_PROPERTY(bool active READ active NOTIFY stateChanged)
    Q_PROPERTY(QString status READ status NOTIFY stateChanged)
    // Luma 0..1 per bin, left to right; -1 where the effect had no blurred
    // backdrop (outside the window's blur region). Empty until a reading.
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
    bool active() const { return m_active; }
    QString status() const { return m_status; }
    QList<qreal> luma() const { return m_luma; }
    bool reading() const { return !m_luma.isEmpty(); }
    void setAppId(const QString &appId);
    void setRect(const QRectF &rect);
    void setBins(int bins);
    void setEnabled(bool enabled);
    void setRequiredCapability(const QString &token);
    // Tests point this at a stand-in service.
    void setService(const QString &service, const QString &path, const QString &interface);

    // The backdrop's luma at surface x: interpolated between bin centres,
    // from the nearer known bin at an unknown neighbour, -1 if unknown.
    Q_INVOKABLE qreal lumaAt(qreal x) const;
    // A reading for this probe (the D-Bus signal lands here; tests call it).
    void applyLuma(const QList<double> &luma);

    static constexpr int kMaxBins = 512;

signals:
    void changed();
    void stateChanged();
    void lumaChanged();

private slots:
    void probe();
    void onSurfaceProbe(const QString &appId, const QList<double> &luma);
private:
    void schedule(int delayMs);
    void registerStrip();
    void setState(bool active, const QString &status);
    QString m_service = QStringLiteral("org.kde.KWin");
    QString m_path = QStringLiteral("/org/kde/KWin/Effects/BetterBlurDX");
    QString m_interface = QStringLiteral("org.kde.KWin.Effects.BetterBlurDX");
    QString m_appId;
    QRectF m_rect;
    int m_bins = 0;
    bool m_enabled = false;
    QString m_requiredCapability;
    bool m_active = false;
    QString m_status;
    QList<qreal> m_luma;
    quint64 m_generation = 0;
    int m_attempts = 0;
    QTimer m_retry;
    QDBusServiceWatcher m_watcher;
    bool m_signalsConnected = false;
};
