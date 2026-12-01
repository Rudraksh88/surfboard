#pragma once
#include <QDBusServiceWatcher>
#include <QElapsedTimer>
#include <QObject>
#include <QString>
#include <QStringList>
#include <QTimer>
#include <QtQml/qqmlregistration.h>

// Publishes this window class's blur shape to Better Blur DX over D-Bus
// (docs/surfboard-integration.md in the effect checkout, sections 3 and 4).
// The stack uses kind "alpha-threshold": alpha-masked blur whose coverage is
// clamp(alpha / threshold, 0, 1), so antialiased edges of any width follow
// the client's own ramp instead of the silhouette kernel's one-texel step.
//
// Lifetime rules from the contract: probe capabilities() first and publish
// only when the effect advertises "alpha-threshold"; retry with backoff while
// the object is missing (KWin starting, effect disabled), up to ~10 s; then
// republish on surfaceShapesReset and whenever org.kde.KWin gains an owner.
// Shapes are keyed by resource class, so several stack processes publish the
// same value; that is idempotent. Nothing is cleared on exit (optional per
// the contract, and another stack of the same class may still be open).
class BlurShape : public QObject {
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QString appId READ appId WRITE setAppId NOTIFY changed)
    Q_PROPERTY(double threshold READ threshold WRITE setThreshold NOTIFY changed)
    Q_PROPERTY(bool enabled READ enabled WRITE setEnabled NOTIFY changed)
    // One more capability token the effect must report before a publish
    // means anything (the dock's "<class>@dock" key needs "surface-key-dock").
    Q_PROPERTY(QString requiredCapability READ requiredCapability WRITE setRequiredCapability NOTIFY changed)
    // True once the effect reported the alpha-threshold capability.
    Q_PROPERTY(bool supported READ supported NOTIFY stateChanged)
    // Ask the effect to keep the window's blur region exact, holes included
    // (capability "exact-region"), rather than widen it to its bounding rect.
    Q_PROPERTY(bool exactRegion READ exactRegion WRITE setExactRegion NOTIFY changed)
    // True after the effect accepted the current shape.
    Q_PROPERTY(bool published READ published NOTIFY stateChanged)
    // True after the effect also took the region as exact; until then (or
    // with an effect without "exact-region") holes in it are not kept.
    Q_PROPERTY(bool regionExact READ regionExact NOTIFY stateChanged)
    Q_PROPERTY(QString status READ status NOTIFY stateChanged)
public:
    explicit BlurShape(QObject *parent = nullptr);
    QString appId() const { return m_appId; }
    double threshold() const { return m_threshold; }
    bool enabled() const { return m_enabled; }
    QString requiredCapability() const { return m_requiredCapability; }
    bool supported() const { return m_supported; }
    bool published() const { return m_published; }
    bool exactRegion() const { return m_exactRegion; }
    bool regionExact() const { return m_regionExact; }
    void setExactRegion(bool exact);
    QString status() const { return m_status; }
    void setAppId(const QString &appId);
    void setThreshold(double threshold);
    void setEnabled(bool enabled);
    void setRequiredCapability(const QString &token);
    // Tests point this at a service that does not exist.
    void setService(const QString &service, const QString &path, const QString &interface);
    int attempts() const { return m_attempts; }

    static QString defaultAppId();
    static constexpr const char *kKind = "alpha-threshold";
    static constexpr const char *kCapability = "alpha-threshold";
    static constexpr const char *kExactCapability = "exact-region";

signals:
    void changed();
    void stateChanged();

private slots:
    void probe();
private:
    void schedule(int delayMs);
    void publish();
    void publishExact(quint64 generation);
    void setState(bool supported, bool published, const QString &status, bool regionExact = false);
    QString m_service = QStringLiteral("org.kde.KWin");
    QString m_path = QStringLiteral("/org/kde/KWin/Effects/BetterBlurDX");
    QString m_interface = QStringLiteral("org.kde.KWin.Effects.BetterBlurDX");
    QString m_appId;
    QString m_requiredCapability;
    double m_threshold = 0.5;
    bool m_enabled = false;
    bool m_supported = false;
    bool m_published = false;
    bool m_exactRegion = false;
    bool m_exactSupported = false;
    bool m_regionExact = false;
    QString m_status;
    int m_attempts = 0;
    int m_backoffMs = 250;
    QElapsedTimer m_since;
    quint64 m_generation = 0;
    QTimer m_retry;
    QDBusServiceWatcher m_watcher;
    bool m_signalConnected = false;
};
