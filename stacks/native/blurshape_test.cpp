#include "blurshape.h"
#include <QDBusConnection>
#include <QSignalSpy>
#include <QTest>
#include <memory>

// A stand-in for the effect's D-Bus object on a unique test service, so the
// handshake runs for real without touching the desktop's shapes.
class FakeEffect : public QObject {
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "dock.surfboard.test.BlurEffect")
public:
    QStringList caps;
    QStringList shapes;
    QStringList exact;
public slots:
    QStringList capabilities() { return caps; }
    bool setSurfaceShape(const QString &appId, const QString &kind, double radius, double, double, double) {
        shapes << QStringLiteral("%1 %2 %3").arg(appId, kind).arg(radius);
        return true;
    }
    bool setSurfaceRegionExact(const QString &appId, bool value) {
        exact << QStringLiteral("%1 %2").arg(appId, value ? QStringLiteral("true") : QStringLiteral("false"));
        return shapes.contains(QStringLiteral("%1 alpha-threshold 0.32").arg(appId));
    }
};

// Contract behaviour: bounded, non-blocking retries, a non-empty class name,
// and the capability handshake. Publishing against the real effect is a live
// check (see docs/stacks-plan.md); this must never touch the desktop's shapes.
class BlurShapeTest : public QObject {
    Q_OBJECT
    QString m_service = QStringLiteral("dock.surfboard.test.BlurEffect%1").arg(QCoreApplication::applicationPid());
    QString m_path = QStringLiteral("/dock/surfboard/test/BlurEffect");
    QString m_interface = QStringLiteral("dock.surfboard.test.BlurEffect");

    std::unique_ptr<FakeEffect> handshake(const QStringList &caps, BlurShape &shape) {
        auto fake = std::make_unique<FakeEffect>();
        fake->caps = caps;
        QDBusConnection::sessionBus().registerObject(m_path, fake.get(), QDBusConnection::ExportAllSlots);
        shape.setService(m_service, m_path, m_interface);
        shape.setAppId(QStringLiteral("stacks-test"));
        shape.setThreshold(0.32);
        shape.setEnabled(true);
        return fake;
    }

private slots:
    void initTestCase() {
        if (!QDBusConnection::sessionBus().isConnected()) QSKIP("no session bus");
        QVERIFY(QDBusConnection::sessionBus().registerService(m_service));
    }
    void cleanup() { QDBusConnection::sessionBus().unregisterObject(m_path); }
    void cleanupTestCase() { QDBusConnection::sessionBus().unregisterService(m_service); }

    void defaultsToExecutableName() {
        BlurShape shape;
        QVERIFY(!shape.appId().isEmpty());
        QCOMPARE(shape.appId(), BlurShape::defaultAppId());
        // The executable KWin sees, also when started through a symlink of
        // another name (CTest blurshape-renamed; the dock's process names).
        QCOMPARE(shape.appId(), QStringLiteral("blurshape-test"));
        QVERIFY(!shape.supported());
        QVERIFY(!shape.published());
    }
    void missingServiceRetriesWithBackoffThenStops() {
        BlurShape shape;
        shape.setService(QStringLiteral("dock.surfboard.test.NoSuchEffect"), QStringLiteral("/dock/surfboard/Test"),
                         QStringLiteral("dock.surfboard.Test"));
        shape.setThreshold(0.32);
        QSignalSpy state(&shape, &BlurShape::stateChanged);
        shape.setEnabled(true);
        QTRY_VERIFY_WITH_TIMEOUT(shape.attempts() >= 2, 3000);
        QVERIFY(!shape.published());
        QVERIFY(shape.status().contains(QStringLiteral("retrying")));
        shape.setEnabled(false);
        const int settled = shape.attempts();
        QTest::qWait(600);
        QCOMPARE(shape.attempts(), settled); // disabling cancels the retry timer
    }
    void advertisedEffectGetsTheThresholdShape() {
        BlurShape shape;
        auto fake = handshake({QStringLiteral("alpha-threshold"), QStringLiteral("alpha-mask-enabled")}, shape);
        QTRY_VERIFY_WITH_TIMEOUT(shape.published(), 3000);
        QVERIFY(shape.supported());
        QCOMPARE(fake->shapes, QStringList{QStringLiteral("stacks-test alpha-threshold 0.32")});
    }
    void alphaMaskOffPublishesNothing() {
        BlurShape shape;
        auto fake = handshake({QStringLiteral("alpha-threshold")}, shape);
        QTRY_VERIFY_WITH_TIMEOUT(shape.status().contains(QStringLiteral("lacks alpha-mask-enabled")), 3000);
        QVERIFY(!shape.published());
        QVERIFY(fake->shapes.isEmpty());
    }
    void requiredCapabilityGatesThePublish() {
        BlurShape shape;
        shape.setRequiredCapability(QStringLiteral("surface-key-dock"));
        auto fake = handshake({QStringLiteral("alpha-threshold"), QStringLiteral("alpha-mask-enabled")}, shape);
        QTRY_VERIFY_WITH_TIMEOUT(shape.status().contains(QStringLiteral("lacks surface-key-dock")), 3000);
        QVERIFY(!shape.published());
        QVERIFY(fake->shapes.isEmpty());
        fake->caps << QStringLiteral("surface-key-dock");
        shape.setAppId(QStringLiteral("stacks-test@dock"));
        QTRY_VERIFY_WITH_TIMEOUT(shape.published(), 3000);
        QCOMPARE(fake->shapes, QStringList{QStringLiteral("stacks-test@dock alpha-threshold 0.32")});
    }
    void exactRegionFollowsTheShape() {
        BlurShape shape;
        shape.setExactRegion(true);
        auto fake = handshake({QStringLiteral("alpha-threshold"), QStringLiteral("alpha-mask-enabled"),
                               QStringLiteral("exact-region")}, shape);
        QTRY_VERIFY_WITH_TIMEOUT(shape.regionExact(), 3000);
        QVERIFY(shape.published());
        QCOMPARE(fake->shapes, QStringList{QStringLiteral("stacks-test alpha-threshold 0.32")});
        QCOMPARE(fake->exact, QStringList{QStringLiteral("stacks-test true")});
    }
    void exactRegionWithoutTheCapabilityKeepsTheShape() {
        BlurShape shape;
        shape.setExactRegion(true);
        auto fake = handshake({QStringLiteral("alpha-threshold"), QStringLiteral("alpha-mask-enabled")}, shape);
        QTRY_VERIFY_WITH_TIMEOUT(shape.published(), 3000);
        QTRY_VERIFY_WITH_TIMEOUT(shape.status().contains(QStringLiteral("lacks exact-region")), 3000);
        QVERIFY(!shape.regionExact());
        QVERIFY(fake->exact.isEmpty());
    }
    void noExactRegionUnlessAsked() {
        BlurShape shape;
        auto fake = handshake({QStringLiteral("alpha-threshold"), QStringLiteral("alpha-mask-enabled"),
                               QStringLiteral("exact-region")}, shape);
        QTRY_VERIFY_WITH_TIMEOUT(shape.published(), 3000);
        QTest::qWait(100);
        QVERIFY(!shape.regionExact());
        QVERIFY(fake->exact.isEmpty());
    }
};

QTEST_GUILESS_MAIN(BlurShapeTest)
#include "blurshape_test.moc"
