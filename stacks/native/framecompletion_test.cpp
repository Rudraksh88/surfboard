#include "framecompletion.h"
#include <QQuickWindow>
#include <QSignalSpy>
#include <QTest>

class FrameCompletionTest : public QObject {
    Q_OBJECT
private slots:
    void waitsForNewlySynchronizedFrame() {
        QQuickWindow window;
        FrameCompletion completion(window.contentItem());
        QSignalSpy submitted(&completion, &FrameCompletion::submitted);
        emit window.afterSynchronizing(); // preceding frame already in flight
        completion.arm();
        emit window.afterFrameEnd();
        QCoreApplication::processEvents();
        QCOMPARE(submitted.count(), 0);
        emit window.afterSynchronizing();
        emit window.afterFrameEnd();
        QTRY_COMPARE(submitted.count(), 1);
        emit window.afterFrameEnd();
        QCoreApplication::processEvents();
        QCOMPARE(submitted.count(), 1);
    }

    void rejectsCancelledAndReplacedCompletions() {
        QQuickWindow window;
        FrameCompletion completion(window.contentItem());
        QSignalSpy submitted(&completion, &FrameCompletion::submitted);
        completion.arm();
        emit window.afterSynchronizing();
        emit window.afterFrameEnd();
        completion.cancel();
        QCoreApplication::processEvents();
        QCOMPARE(submitted.count(), 0);
        completion.arm();
        emit window.afterSynchronizing();
        emit window.afterFrameEnd();
        completion.arm(); // supersede the queued GUI callback
        QCoreApplication::processEvents();
        QCOMPARE(submitted.count(), 0);
        emit window.afterSynchronizing();
        emit window.afterFrameEnd();
        QTRY_COMPARE(submitted.count(), 1);
    }
};

QTEST_MAIN(FrameCompletionTest)
#include "framecompletion_test.moc"
