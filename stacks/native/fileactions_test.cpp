#include "fileactions.h"
#include "actionlifetime.h"
#include <KIO/CopyJob>
#include <KIO/Paste>
#include <KPropertiesDialog>
#include <QApplication>
#include <QClipboard>
#include <QDrag>
#include <QFile>
#include <QMenu>
#include <QMimeData>
#include <QQuickWindow>
#include <QSignalSpy>
#include <QTemporaryDir>
#include <QTest>
#include <QTimer>

class FileActionsTest : public QObject {
    Q_OBJECT
    static QAction *findAction(QMenu *menu, const QString &text) {
        for (auto *action : menu->actions())
            if (action->text().remove('&') == text) return action;
        return nullptr;
    }
    static void writeFile(const QString &path) {
        QFile file(path);
        QVERIFY(file.open(QIODevice::WriteOnly));
        QCOMPARE(file.write("disposable stack action fixture\n"), 32);
    }
private slots:
    void initTestCase() {
        QApplication::setQuitOnLastWindowClosed(false);
        ActionLifetime::instance();
    }
    void cleanup() {
        QApplication::clipboard()->clear();
        for (auto *widget : QApplication::topLevelWidgets()) widget->close();
        QTRY_VERIFY(!ActionLifetime::instance()->busy());
    }
    void nativeMenuCapturesUrlAndClipboardSemantics() {
        QTemporaryDir folder;
        QVERIFY(folder.isValid());
        const auto path = folder.filePath(QStringLiteral("quoted ' #\nfile.txt"));
        writeFile(path);
        QQuickWindow window;
        window.resize(320, 240); window.show();
        FileActions actions(window.contentItem());
        QSignalSpy accepted(&actions, &FileActions::actionAccepted);
        const auto url = QUrl::fromLocalFile(path);
        actions.showMenu(window.contentItem(), url, QPointF(50, 50));
        QTRY_VERIFY(QApplication::activePopupWidget());
        auto *menu = qobject_cast<QMenu *>(QApplication::activePopupWidget());
        QVERIFY(menu);
        QVERIFY(actions.interacting());
        QVERIFY(findAction(menu, QStringLiteral("Open")));
        QVERIFY(findAction(menu, QStringLiteral("Properties…")));
        QVERIFY(findAction(menu, QStringLiteral("Move to Trash")));
        auto *cut = findAction(menu, QStringLiteral("Cut"));
        QVERIFY(cut && cut->isEnabled());
        cut->trigger();
        QCOMPARE(accepted.count(), 1);
        QCOMPARE(QApplication::clipboard()->mimeData()->urls(), QList<QUrl>{url});
        QVERIFY(KIO::isClipboardDataCut(QApplication::clipboard()->mimeData()));
        menu->close();
        QTRY_VERIFY(!actions.interacting());
        QVERIFY(QFile::exists(path)); // Cutting only offers the source; it does not move it.
    }
    void pendingMenuCannotAppearAfterClose() {
        QTemporaryDir folder;
        const auto path = folder.filePath(QStringLiteral("item.txt"));
        writeFile(path);
        QQuickWindow window;
        FileActions actions(window.contentItem());
        QSignalSpy finished(&actions, &FileActions::finished);
        actions.showMenu(window.contentItem(), QUrl::fromLocalFile(path), QPointF(10, 10));
        actions.finishPopup();
        QTRY_COMPARE(finished.count(), 1);
        QVERIFY(!actions.interacting());
        QVERIFY(!QApplication::activePopupWidget());
    }
    void submenusAndPropertiesKeepTheirLifetime() {
        QTemporaryDir folder;
        const auto path = folder.filePath(QStringLiteral("properties.txt"));
        writeFile(path);
        QQuickWindow window;
        window.resize(320, 240); window.show();
        FileActions actions(window.contentItem());
        QSignalSpy finished(&actions, &FileActions::finished);
        actions.showMenu(window.contentItem(), QUrl::fromLocalFile(path), QPointF(50, 50));
        QTRY_VERIFY(QApplication::activePopupWidget());
        auto *menu = qobject_cast<QMenu *>(QApplication::activePopupWidget());
        QVERIFY(menu);
        for (const auto &label : {QStringLiteral("Copy To"), QStringLiteral("Move To")}) {
            auto *action = findAction(menu, label);
            QVERIFY2(action && action->menu(), qPrintable(label));
            menu->setActiveAction(action);
            QTest::keyClick(menu, Qt::Key_Right);
            QTRY_VERIFY(action->menu()->isVisible());
            QVERIFY(actions.interacting());
            QTest::keyClick(action->menu(), Qt::Key_Escape);
            QTRY_VERIFY(!action->menu()->isVisible());
            QVERIFY(menu->isVisible());
        }
        auto *properties = findAction(menu, QStringLiteral("Properties…"));
        QVERIFY(properties);
        properties->trigger();
        menu->close();
        actions.finishPopup();
        QPointer<KPropertiesDialog> dialog;
        for (auto *widget : QApplication::topLevelWidgets())
            if (auto *propertiesDialog = qobject_cast<KPropertiesDialog *>(widget)) dialog = propertiesDialog;
        QVERIFY(dialog && dialog->isVisible());
        QCoreApplication::processEvents();
        QCOMPARE(finished.count(), 0);
        dialog->close();
        QTRY_COMPARE(finished.count(), 1);
        QVERIFY(QFile::exists(path));
    }
    void acceptedCopyOutlivesPopup() {
        QTemporaryDir folder;
        const auto source = folder.filePath(QStringLiteral("source.txt"));
        const auto destination = folder.filePath(QStringLiteral("copy.txt"));
        writeFile(source);
        QQuickWindow window;
        FileActions actions(window.contentItem());
        QSignalSpy finished(&actions, &FileActions::finished);
        auto *job = KIO::copy(QUrl::fromLocalFile(source), QUrl::fromLocalFile(destination));
        QSignalSpy result(job, &KJob::result);
        QVERIFY(ActionLifetime::instance()->busy());
        actions.finishPopup();
        QCOMPARE(finished.count(), 0);
        QTRY_COMPARE(result.count(), 1);
        QVERIFY(QFile::exists(destination));
        QTRY_COMPARE(finished.count(), 1);
    }
    void dragCancellationRetainsSourceUntilReturn() {
        QTemporaryDir folder;
        const auto path = folder.filePath(QStringLiteral("drag.txt"));
        writeFile(path);
        QQuickWindow window;
        window.resize(320, 240); window.show();
        FileActions actions(window.contentItem());
        QSignalSpy finished(&actions, &FileActions::finished);
        QSignalSpy dragFinished(&actions, &FileActions::dragFinished);
        QTest::mousePress(&window, Qt::LeftButton, Qt::NoModifier, QPoint(30, 30));
        bool retained = false;
        connect(&actions, &FileActions::interactingChanged, &actions, [&] {
            if (!actions.dragging()) return;
            retained = actions.dragging() && actions.interacting();
            actions.finishPopup();
            QCoreApplication::processEvents();
            retained = retained && finished.count() == 0;
            QTimer::singleShot(50, &actions, [] { QDrag::cancel(); });
        });
        actions.startDrag(QUrl::fromLocalFile(path), QStringLiteral("text-plain"));
        QVERIFY(retained);
        QCOMPARE(dragFinished.count(), 1);
        QTRY_COMPARE(finished.count(), 1);
        QVERIFY(QFile::exists(path));
    }
};

QTEST_MAIN(FileActionsTest)
#include "fileactions_test.moc"
