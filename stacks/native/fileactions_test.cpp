#include "fileactions.h"
#include "actionlifetime.h"
#include <KIO/CopyJob>
#include <KIO/Paste>
#include <KIO/RenameFileDialog>
#include <KPropertiesDialog>
#include <QAbstractButton>
#include <QApplication>
#include <QClipboard>
#include <QDrag>
#include <QDialog>
#include <QDir>
#include <QFile>
#include <QLineEdit>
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
    static QAbstractButton *findButton(QWidget *widget, const QString &label) {
        for (auto *button : widget->findChildren<QAbstractButton *>())
            if (button->text().remove('&') == label) return button;
        return nullptr;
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
    void residentDismissCancelsLookupAndAllowsAnotherMenu() {
        QTemporaryDir folder;
        const auto path = folder.filePath(QStringLiteral("item.txt"));
        writeFile(path);
        QQuickWindow window;
        FileActions actions(window.contentItem());
        QSignalSpy finished(&actions, &FileActions::finished);
        actions.showMenu(window.contentItem(), QUrl::fromLocalFile(path), QPointF(10, 10));
        actions.dismissPopup();
        QTest::qWait(100);
        QVERIFY(!actions.interacting());
        QCOMPARE(finished.count(), 0);
        actions.showMenu(window.contentItem(), QUrl::fromLocalFile(path), QPointF(10, 10));
        QTRY_VERIFY(actions.interacting());
        actions.dismissPopup();
        QTRY_VERIFY(!actions.interacting());
        QCOMPARE(finished.count(), 0);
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
    void renameOutlivesPopupAndChangesOnlyFixture() {
        QTemporaryDir folder;
        const auto source = folder.filePath(QStringLiteral("before.txt"));
        const auto destination = folder.filePath(QStringLiteral("after.txt"));
        writeFile(source);
        QQuickWindow window;
        window.resize(320, 240); window.show();
        FileActions actions(window.contentItem());
        QSignalSpy finished(&actions, &FileActions::finished);
        actions.showMenu(window.contentItem(), QUrl::fromLocalFile(source), QPointF(50, 50));
        QTRY_VERIFY(QApplication::activePopupWidget());
        QPointer<QMenu> menu = qobject_cast<QMenu *>(QApplication::activePopupWidget());
        QVERIFY(menu);
        auto *rename = findAction(menu, QStringLiteral("Rename…"));
        QVERIFY(rename);
        rename->trigger();
        menu->close();
        actions.finishPopup();
        QPointer<KIO::RenameFileDialog> dialog;
        for (auto *widget : QApplication::topLevelWidgets())
            if (auto *candidate = qobject_cast<KIO::RenameFileDialog *>(widget)) dialog = candidate;
        QVERIFY(dialog && dialog->isVisible());
        QCoreApplication::processEvents();
        QCOMPARE(finished.count(), 0);
        auto *name = dialog->findChild<QLineEdit *>();
        QVERIFY(name);
        name->setText(QStringLiteral("after.txt"));
        auto *button = findButton(dialog, QStringLiteral("Rename"));
        QVERIFY(button);
        QTest::mouseClick(button, Qt::LeftButton);
        QTRY_VERIFY(QFile::exists(destination));
        QVERIFY(!QFile::exists(source));
        QTRY_COMPARE(finished.count(), 1);
        QFile renamed(destination);
        QVERIFY(renamed.open(QIODevice::ReadOnly));
        QCOMPARE(renamed.readAll(), QByteArray("disposable stack action fixture\n"));
    }
    void pasteIntoFolder_data() {
        QTest::addColumn<bool>("cut");
        QTest::newRow("copy") << false;
        QTest::newRow("cut") << true;
    }
    void pasteIntoFolder() {
        QFETCH(bool, cut);
        QTemporaryDir sourceFolder, destinationFolder;
        const auto source = sourceFolder.filePath(QStringLiteral("paste.txt"));
        const auto destination = destinationFolder.filePath(QStringLiteral("paste.txt"));
        writeFile(source);
        QQuickWindow window;
        window.resize(320, 240); window.show();
        QVERIFY(QTest::qWaitForWindowExposed(&window));
        FileActions copy(window.contentItem()), paste(window.contentItem());
        copy.showMenu(window.contentItem(), QUrl::fromLocalFile(source), QPointF(50, 50));
        QTRY_VERIFY(QApplication::activePopupWidget());
        QPointer<QMenu> menu = qobject_cast<QMenu *>(QApplication::activePopupWidget());
        QVERIFY(menu);
        auto *offer = findAction(menu, cut ? QStringLiteral("Cut") : QStringLiteral("Copy"));
        QVERIFY(offer);
        offer->trigger();
        QCOMPARE(KIO::isClipboardDataCut(QApplication::clipboard()->mimeData()), cut);
        menu->close();
        QTRY_VERIFY(!copy.interacting());
        copy.finishPopup();
        paste.showMenu(window.contentItem(), QUrl::fromLocalFile(destinationFolder.path()), QPointF(50, 50));
        QTRY_VERIFY(QApplication::activePopupWidget());
        menu = qobject_cast<QMenu *>(QApplication::activePopupWidget());
        QVERIFY(menu);
        QAction *insert = nullptr;
        for (auto *action : menu->actions())
            if (action->text().remove('&').startsWith(QStringLiteral("Paste"))) {
                insert = action;
                break; // The built-in action precedes service actions such as "Paste as...".
            }
        QVERIFY(insert && insert->isEnabled());
        insert->trigger();
        menu->close();
        paste.finishPopup();
        QTRY_VERIFY(QFile::exists(destination));
        QCOMPARE(QFile::exists(source), !cut);
        QFile copied(destination);
        QVERIFY(copied.open(QIODevice::ReadOnly));
        QCOMPARE(copied.readAll(), QByteArray("disposable stack action fixture\n"));
        // Clipboard ownership intentionally outlives the source popup.
        QApplication::clipboard()->clear();
        QTRY_VERIFY(!ActionLifetime::instance()->busy());
    }
    void permanentDeleteRequiresConfirmation_data() {
        QTest::addColumn<bool>("allow");
        QTest::newRow("cancel") << false;
        QTest::newRow("confirm") << true;
    }
    void permanentDeleteRequiresConfirmation() {
        QFETCH(bool, allow);
        QTemporaryDir folder;
        const auto path = folder.filePath(QStringLiteral("delete-only-this-fixture.txt"));
        writeFile(path);
        QQuickWindow window;
        window.resize(320, 240); window.show();
        FileActions actions(window.contentItem());
        QSignalSpy finished(&actions, &FileActions::finished);
        actions.showMenu(window.contentItem(), QUrl::fromLocalFile(path), QPointF(50, 50));
        QTRY_VERIFY(QApplication::activePopupWidget());
        QPointer<QMenu> menu = qobject_cast<QMenu *>(QApplication::activePopupWidget());
        QVERIFY(menu);
        auto *remove = findAction(menu, QStringLiteral("Delete Permanently…"));
        QVERIFY(remove);
        bool sawConfirmation = false;
        QTimer respond;
        respond.setInterval(50);
        connect(&respond, &QTimer::timeout, this, [&] {
            for (auto *widget : QApplication::topLevelWidgets()) {
                auto *dialog = qobject_cast<QDialog *>(widget);
                if (!dialog || !dialog->isVisible()) continue;
                auto *button = findButton(dialog, allow ? QStringLiteral("Delete Permanently") : QStringLiteral("Cancel"));
                if (!button) continue;
                respond.stop();
                sawConfirmation = true;
                QVERIFY(QFile::exists(path));
                actions.finishPopup();
                QCoreApplication::processEvents();
                QCOMPARE(finished.count(), 0);
                QTest::mouseClick(button, Qt::LeftButton);
                return;
            }
        });
        respond.start();
        remove->trigger();
        if (menu) menu->close();
        QTRY_VERIFY(sawConfirmation);
        QTRY_COMPARE(finished.count(), 1);
        QCOMPARE(QFile::exists(path), !allow);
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
        // A cancelled drag reports no drop, so the stack can stay open.
        QCOMPARE(dragFinished.takeFirst().at(0).toBool(), false);
        QTRY_COMPARE(finished.count(), 1);
        QVERIFY(QFile::exists(path));
    }
    void jobsNeverQuitTheHelper() {
        // A job finishing while no window is visible must not quit the app.
        QVERIFY(!QCoreApplication::isQuitLockEnabled());
    }
    void desktopEntriesLaunchOnlyApplications() {
        // Decides, never launches: the same rules as the folder adapter's.
        QTemporaryDir folder;
        QVERIFY(folder.isValid());
        auto write = [&](const QString &name, const QByteArray &entry) {
            QFile file(folder.filePath(name));
            QVERIFY(file.open(QIODevice::WriteOnly));
            file.write("[Desktop Entry]\n" + entry);
        };
        write(QStringLiteral("app.desktop"), "Type=Application\nName=Fixture\nExec=true\n");
        write(QStringLiteral("SHOUT.DESKTOP"), "Type=Application\nName=Loud\nExec=true\n");
        write(QStringLiteral("renamed.txt"), "Type=Application\nName=Text\nExec=true\n");
        write(QStringLiteral("hidden.desktop"), "Type=Application\nName=Hidden\nExec=true\nHidden=true\n");
        write(QStringLiteral("link.desktop"), "Type=Link\nName=Link\nURL=https://example.org\n");
        write(QStringLiteral("service.desktop"), "Type=Service\nName=Service\nExec=true\n");
        write(QStringLiteral("untyped.desktop"), "Name=Untyped\nExec=true\n");
        write(QStringLiteral("commandless.desktop"), "Type=Application\nName=Commandless\n");
        QVERIFY(QDir(folder.path()).mkdir(QStringLiteral("folder.desktop")));
        const auto app = FileActions::applicationFor(folder.filePath(QStringLiteral("app.desktop")));
        QVERIFY(app);
        QCOMPARE(app->name(), QStringLiteral("Fixture"));
        QCOMPARE(app->entryPath(), folder.filePath(QStringLiteral("app.desktop")));
        QVERIFY(FileActions::applicationFor(folder.filePath(QStringLiteral("SHOUT.DESKTOP"))));
        for (const auto *name : {"renamed.txt", "hidden.desktop", "link.desktop", "service.desktop", "untyped.desktop",
                 "commandless.desktop", "folder.desktop", "missing.desktop"})
            QVERIFY2(!FileActions::applicationFor(folder.filePath(QString::fromLatin1(name))), name);
    }
};

QTEST_MAIN(FileActionsTest)
#include "fileactions_test.moc"
