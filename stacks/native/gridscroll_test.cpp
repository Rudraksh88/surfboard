#include <QJSValue>
#include <QPointingDevice>
#include <QQmlEngine>
#include <QQuickItem>
#include <QQuickView>
#include <QStyleHints>
#include <QGuiApplication>
#include <QTest>
#include <qpa/qwindowsysteminterface.h>

// The Grid's scroll body (ui/GridScroll.qml) must take wheel events as Qt
// Wayland delivers them on KWin: the seat registers only a touchpad device
// (for pointer gestures), and every wheel event, a mouse wheel's too, carries
// the seat's primary pointing device, which is then that touchpad. Touchpad
// scrolling is also marked as synthesized by the system. (A WheelHandler takes
// only mice by default: the first build of the scroll body dropped every wheel
// event live while synthetic test events, from a generic mouse, passed.)
class GridScrollTest : public QObject {
    Q_OBJECT
    QPointingDevice *touchpad = nullptr;
    QQuickView *view = nullptr;
    QQuickItem *scroll = nullptr;
    ulong time = 1000;

    void wheel(QPoint pixel, QPoint angle, Qt::ScrollPhase phase, Qt::MouseEventSource source) {
        time += 8;
        const QPointF local(200, 200);
        QWindowSystemInterface::handleWheelEvent(view, time, touchpad, local, view->mapToGlobal(local),
                                                 pixel, angle, Qt::NoModifier, phase, source, false);
        QWindowSystemInterface::flushWindowSystemEvents();
    }
    qreal contentY() const { return scroll->property("contentY").toReal(); }
    QJSValue motion() const { return qvariant_cast<QJSValue>(scroll->property("motion")); }
    // The motion's speed (px/s of content, positive downwards), and the speed
    // momentum left the fingers at.
    qreal speed() const { return motion().property("v").toNumber(); }
    qreal thrown() const { return motion().property("cv").toNumber(); }
    QString mode() const { return motion().property("mode").toString(); }
    // A flick as Qt Wayland delivers one: ScrollBegin twice, `count` deltas of
    // `pixel` 8 ms apart (125 Hz), ScrollEnd twice 8 ms after the last. All
    // flushed at once, as a busy GUI thread handles them: only the events' own
    // times tell their spacing.
    void flick(int pixel, int count) {
        auto send = [&](QPoint delta, Qt::ScrollPhase phase, Qt::MouseEventSource source) {
            QWindowSystemInterface::handleWheelEvent(view, time, touchpad, QPointF(200, 200),
                                                     view->mapToGlobal(QPointF(200, 200)), delta, delta * 12,
                                                     Qt::NoModifier, phase, source, false);
        };
        send(QPoint(), Qt::ScrollBegin, Qt::MouseEventNotSynthesized);
        send(QPoint(), Qt::ScrollBegin, Qt::MouseEventNotSynthesized);
        for (int i = 0; i < count; ++i) {
            time += 8;
            send(QPoint(0, pixel), Qt::ScrollUpdate, Qt::MouseEventSynthesizedBySystem);
        }
        time += 8;
        send(QPoint(), Qt::ScrollEnd, Qt::MouseEventSynthesizedBySystem);
        send(QPoint(), Qt::ScrollEnd, Qt::MouseEventSynthesizedBySystem);
        QWindowSystemInterface::flushWindowSystemEvents();
    }

private slots:
    void initTestCase() {
        touchpad = new QPointingDevice(QStringLiteral("touchpad"), 0, QInputDevice::DeviceType::TouchPad,
                                       QPointingDevice::PointerType::Finger, QInputDevice::Capability::Position,
                                       5, 0, QString(), QPointingDeviceUniqueId(), this);
        QWindowSystemInterface::registerInputDevice(touchpad);
        QCOMPARE(QPointingDevice::primaryPointingDevice(), touchpad);

        view = new QQuickView;
        view->engine()->addImportPath(QStringLiteral(STACKS_IMPORTS));
        // A stand-in Quickshell module (the surfaces only read the environment).
        view->engine()->addImportPath(QStringLiteral(STACKS_TEST_IMPORTS));
        view->setResizeMode(QQuickView::SizeRootObjectToView);
        view->setSource(QUrl::fromLocalFile(QStringLiteral(STACKS_UI "/GridScroll.qml")));
        QVERIFY2(view->status() == QQuickView::Ready, qPrintable(view->errors().isEmpty()
            ? QString() : view->errors().first().toString()));
        scroll = view->rootObject();
        scroll->setProperty("headerHeight", 90);
        scroll->setProperty("bottomPadding", 12);
        scroll->setProperty("rowsHeight", 3000);
        view->resize(400, 400);
        view->show();
        QVERIFY(QTest::qWaitForWindowExposed(view));
    }

    void mouseWheelNotchScrolls() {
        const qreal step = QGuiApplication::styleHints()->wheelScrollLines() * 24;
        wheel(QPoint(), QPoint(0, -120), Qt::NoScrollPhase, Qt::MouseEventNotSynthesized);
        QVERIFY(scroll->property("moving").toBool());
        QTRY_COMPARE_WITH_TIMEOUT(contentY(), step, 5000);
        QVERIFY(!scroll->property("moving").toBool());
    }

    // Frames draw the fingers' path, accelerated: three 30 px movements move
    // the content further than 90 px. Released quickly, momentum carries on
    // and comes to rest.
    void touchpadMovesWithTheFingers() {
        const qreal from = contentY();
        wheel(QPoint(), QPoint(), Qt::ScrollBegin, Qt::MouseEventNotSynthesized);
        for (int i = 0; i < 3; ++i)
            wheel(QPoint(0, -30), QPoint(0, -360), Qt::ScrollUpdate, Qt::MouseEventSynthesizedBySystem);
        wheel(QPoint(), QPoint(), Qt::ScrollEnd, Qt::MouseEventSynthesizedBySystem);
        QVERIFY(scroll->property("moving").toBool());
        QTRY_VERIFY_WITH_TIMEOUT(!scroll->property("moving").toBool(), 5000);
        QVERIFY2(contentY() > from + 200, qPrintable(QString::number(contentY() - from)));
    }

    // Speeds come from the events' times, not when they were handled: 40 px
    // every 8 ms is 5000 px/s, which the gain takes to about 10,400 (handling
    // times, all but equal in a burst, would make it the 16,000 limit).
    void flickSpeedFromEventTimes() {
        scroll->setProperty("rowsHeight", 200000);
        QMetaObject::invokeMethod(scroll, "scrollTo", Q_ARG(QVariant, 1000));
        // An on-time event sets the clock; the flick then arrives 60 ms
        // after it was made, all at once.
        time += 100000;
        wheel(QPoint(), QPoint(), Qt::ScrollEnd, Qt::MouseEventSynthesizedBySystem);
        QTest::qWait(60);
        flick(-40, 5);
        QVERIFY(scroll->property("moving").toBool());
        QTRY_COMPARE_WITH_TIMEOUT(mode(), QStringLiteral("coast"), 2000);
        QVERIFY2(thrown() > 9500 && thrown() < 11000, qPrintable(QString::number(thrown())));
    }

    // A flick while momentum runs leaves faster than it would alone.
    void flicksAddUp() {
        const qreal alone = thrown();
        QTest::qWait(150);
        const qreal running = speed();
        QVERIFY2(running > 1000 && running < alone, qPrintable(QString::number(running)));
        time += 150;
        flick(-40, 5);
        QTRY_COMPARE_WITH_TIMEOUT(mode(), QStringLiteral("coast"), 2000);
        QVERIFY2(thrown() > alone + 0.5 * running,
                 qPrintable(QStringLiteral("%1 after running at %2").arg(thrown()).arg(running)));
        QMetaObject::invokeMethod(scroll, "scrollTo", Q_ARG(QVariant, 0));
        QVERIFY(!scroll->property("moving").toBool());
    }

    void cleanupTestCase() { delete view; }
};

QTEST_MAIN(GridScrollTest)
#include "gridscroll_test.moc"
