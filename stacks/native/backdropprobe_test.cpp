#include "backdropprobe.h"
#include <QDBusConnection>
#include <QDBusMetaType>
#include <QSignalSpy>
#include <QTest>
#include <memory>

// A stand-in for the effect's D-Bus object on a unique test service: the
// capability handshake, registration and the surfaceProbe signal run for
// real without touching the desktop's effect.
class FakeProbeEffect : public QObject {
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.surfboard.test.ProbeEffect")
public:
    QStringList caps;
    QStringList probes;
public slots:
    QStringList capabilities() { return caps; }
    bool setSurfaceProbe(const QString &appId, double x, double y, double w, double h, int bins) {
        probes << QStringLiteral("%1 %2 %3 %4 %5 %6").arg(appId).arg(x).arg(y).arg(w).arg(h).arg(bins);
        return true;
    }
    bool clearSurfaceProbe(const QString &appId) {
        probes << QStringLiteral("clear %1").arg(appId);
        return true;
    }
signals:
    void surfaceProbe(const QString &appId, const QList<double> &luma);
};

class BackdropProbeTest : public QObject {
    Q_OBJECT
    QString m_service = QStringLiteral("org.surfboard.test.ProbeEffect%1").arg(QCoreApplication::applicationPid());
    QString m_path = QStringLiteral("/org/surfboard/test/ProbeEffect");
    QString m_interface = QStringLiteral("org.surfboard.test.ProbeEffect");

    std::unique_ptr<FakeProbeEffect> start(const QStringList &caps, BackdropProbe &probe) {
        auto fake = std::make_unique<FakeProbeEffect>();
        fake->caps = caps;
        QDBusConnection::sessionBus().registerObject(
            m_path, fake.get(), QDBusConnection::ExportAllSlots | QDBusConnection::ExportAllSignals);
        probe.setService(m_service, m_path, m_interface);
        probe.setAppId(QStringLiteral("quickshell@dock"));
        probe.setRect(QRectF(0, 90, 400, 6));
        probe.setBins(4);
        probe.setRequiredCapability(QStringLiteral("surface-key-dock"));
        probe.setEnabled(true);
        return fake;
    }

private slots:
    void initTestCase() {
        qDBusRegisterMetaType<QList<double>>();
        if (!QDBusConnection::sessionBus().isConnected()) QSKIP("no session bus");
        QVERIFY(QDBusConnection::sessionBus().registerService(m_service));
    }
    void cleanup() { QDBusConnection::sessionBus().unregisterObject(m_path); }

    void registersTheStripAndTakesReadings() {
        BackdropProbe probe;
        auto fake = start({QStringLiteral("surface-probe"), QStringLiteral("surface-key-dock")}, probe);
        QTRY_VERIFY_WITH_TIMEOUT(probe.active(), 3000);
        QCOMPARE(fake->probes, QStringList{QStringLiteral("quickshell@dock 0 90 400 6 4")});

        QSignalSpy changed(&probe, &BackdropProbe::lumaChanged);
        // Another surface's reading, and a wrong-sized one, are ignored.
        emit fake->surfaceProbe(QStringLiteral("quickshell"), {0.1, 0.2, 0.3, 0.4});
        emit fake->surfaceProbe(QStringLiteral("quickshell@dock"), {0.1, 0.2});
        emit fake->surfaceProbe(QStringLiteral("quickshell@dock"), {0.2, 0.4, 0.8, -1});
        QTRY_COMPARE_WITH_TIMEOUT(changed.count(), 1, 3000);
        QCOMPARE(probe.luma(), (QList<qreal>{0.2, 0.4, 0.8, -1}));

        // Bins are 100 px wide, centres at 50, 150, 250, 350.
        QCOMPARE(probe.lumaAt(50), 0.2);
        QCOMPARE(probe.lumaAt(100), 0.3);
        QCOMPARE(probe.lumaAt(0), 0.2);        // before the first centre
        QCOMPARE(probe.lumaAt(300), 0.8);      // next to an unknown bin
        QCOMPARE(probe.lumaAt(390), -1.0);     // inside it

        // Disabled: the effect forgets the strip, the readings go.
        probe.setEnabled(false);
        QVERIFY(probe.luma().isEmpty());
        QCOMPARE(probe.lumaAt(50), -1.0);
        QTRY_VERIFY_WITH_TIMEOUT(fake->probes.contains(QStringLiteral("clear quickshell@dock")), 3000);
    }

    void waitsForTheCapabilities() {
        BackdropProbe probe;
        auto fake = start({QStringLiteral("surface-probe")}, probe); // no surface-key-dock
        QTRY_VERIFY_WITH_TIMEOUT(probe.status().contains(QStringLiteral("surface-key-dock")), 3000);
        QVERIFY(!probe.active());
        QVERIFY(fake->probes.isEmpty());
    }

    void unknownEverywhereIsUnknown() {
        BackdropProbe probe;
        probe.setRect(QRectF(0, 0, 100, 4));
        probe.setBins(2);
        QCOMPARE(probe.lumaAt(10), -1.0);
        probe.applyLuma({-1, -1});
        QCOMPARE(probe.lumaAt(10), -1.0);
    }
};

QTEST_GUILESS_MAIN(BackdropProbeTest)
#include "backdropprobe_test.moc"
