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

    void touchpadMovesWithTheFingers() {
        const qreal from = contentY();
        wheel(QPoint(), QPoint(), Qt::ScrollBegin, Qt::MouseEventNotSynthesized);
        for (int i = 0; i < 3; ++i)
            wheel(QPoint(0, -30), QPoint(0, -360), Qt::ScrollUpdate, Qt::MouseEventSynthesizedBySystem);
        QCOMPARE(contentY(), from + 90);
        // Released while moving: momentum carries on and comes to rest.
        wheel(QPoint(), QPoint(), Qt::ScrollEnd, Qt::MouseEventSynthesizedBySystem);
        QVERIFY(scroll->property("moving").toBool());
        QTRY_VERIFY_WITH_TIMEOUT(!scroll->property("moving").toBool(), 5000);
        QVERIFY(contentY() > from + 90);
    }

    void cleanupTestCase() { delete view; }
};

QTEST_MAIN(GridScrollTest)
#include "gridscroll_test.moc"
