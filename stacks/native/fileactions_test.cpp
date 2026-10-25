#include "fileactions.h"
#include "actionlifetime.h"
#include "dragpixmap.h"
#include <KIO/ApplicationLauncherJob>
#include <KIO/Global>
#include <KIO/JobUiDelegateFactory>
#include <KJob>
#include <KIO/CopyJob>
#include <KIO/Paste>
#include <KIO/RenameFileDialog>
#include <KApplicationTrader>
#include <KPropertiesDialog>
#include <QAbstractButton>
#include <QMimeDatabase>
#include <QImage>
#include <algorithm>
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
#include <QToolTip>

// Ends with a set error on the next turn of the event loop, as a KIO job does.
class FinishingJob : public KJob {
    Q_OBJECT
public:
    FinishingJob(int code, const QString &text) : m_code(code), m_text(text) {}
    void start() override {
        QTimer::singleShot(0, this, [this] {
            setError(m_code);
            setErrorText(m_text);
            emitResult();
        });
    }
private:
    int m_code;
    QString m_text;
};

class FileActionsTest : public QObject {
    Q_OBJECT
    // A launcher with actions to show, hide and repeat; installed under its
    // file name only when ctest gives the test a data home of its own.
    static constexpr char launcherEntry[] =
        "[Desktop Entry]\nType=Application\nName=Fixture\nExec=true\n"
        "Actions=window;hidden;commandless;window;private;\n\n"
        "[Desktop Action window]\nName=New Window\nIcon=window-new\nExec=true --window\n\n"
        "[Desktop Action hidden]\nName=Hidden\nExec=true --hidden\nNoDisplay=true\n\n"
        "[Desktop Action commandless]\nName=Commandless\n\n"
        "[Desktop Action private]\nName=Private Window\nExec=true --private\n";
    static bool isolatedDataHome() {
        return qEnvironmentVariable("XDG_DATA_HOME").endsWith(QLatin1String("/fileactions-xdg/data"));
    }
    // A file type only a fixture app opens, and that app: a script that
    // records each launch's files on one line, joined by |. Opening never
    // reaches the user's own apps.
    static constexpr char fixtureMime[] =
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"
        "<mime-info xmlns=\"http://www.freedesktop.org/standards/shared-mime-info\">\n"
        "  <mime-type type=\"application/x-surfboard-fixture\"><comment>Surfboard fixture</comment>"
        "<glob pattern=\"*.surfboard-fixture\"/></mime-type>\n</mime-info>\n";
    static QString recorder() { return qEnvironmentVariable("XDG_DATA_HOME") + QStringLiteral("/surfboard-record.sh"); }
    static QString openedLog() { return qEnvironmentVariable("XDG_DATA_HOME") + QStringLiteral("/opened.log"); }
    static QStringList opened() {
        QFile file(openedLog());
        if (!file.open(QIODevice::ReadOnly)) return {};
        auto lines = QString::fromUtf8(file.readAll()).split(QLatin1Char('\n'), Qt::SkipEmptyParts);
        lines.sort();
        return lines;
    }
    static void makeExecutable(const QString &path) {
        QVERIFY(QFile::setPermissions(path, QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner));
    }
    static QStringList urisOf(const QStringList &paths) {
        QStringList uris;
        for (const auto &path : paths) uris << QString::fromUtf8(QUrl::fromLocalFile(path).toEncoded());
        return uris;
    }
    static QList<QUrl> urlsOf(const QStringList &paths) {
        QList<QUrl> urls;
        for (const auto &path : paths) urls << QUrl::fromLocalFile(path);
        return urls;
    }
    static void writeEntry(const QString &path, const QByteArray &entry) {
        QFile file(path);
        QVERIFY(file.open(QIODevice::WriteOnly));
        QCOMPARE(file.write(entry), qint64(entry.size()));
    }
    static QAction *findAction(QMenu *menu, const QString &text) {
        for (auto *action : menu->actions())
            if (action->text().remove('&') == text) return action;
        return nullptr;
    }
    static qsizetype countActions(QMenu *menu, const QString &text) {
        return std::count_if(menu->actions().cbegin(), menu->actions().cend(),
            [&text](QAction *action) { return action->text().remove('&') == text; });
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
        // Before anything asks KSycoca, so its first index has the fixture.
        if (isolatedDataHome()) {
            const auto applications = qEnvironmentVariable("XDG_DATA_HOME") + QStringLiteral("/applications");
            QVERIFY(QDir().mkpath(applications));
            writeEntry(applications + QStringLiteral("/surfboard-fixture.desktop"), launcherEntry);
            writeEntry(applications + QStringLiteral("/surfboard-fixture-two.desktop"),
                "[Desktop Entry]\nType=Application\nName=Fixture Two\nExec=true\n");
            const auto data = qEnvironmentVariable("XDG_DATA_HOME");
            QVERIFY(QDir().mkpath(data + QStringLiteral("/mime/packages")));
            writeEntry(data + QStringLiteral("/mime/packages/surfboard-fixture.xml"), fixtureMime);
            // KSycoca learns types from the per-type files update-mime-database
            // writes (mime/<media>/<type>.xml); Qt reads the package itself.
            QVERIFY(QDir().mkpath(data + QStringLiteral("/mime/application")));
            writeEntry(data + QStringLiteral("/mime/application/x-surfboard-fixture.xml"), fixtureMime);
            writeEntry(recorder(), "#!/bin/sh\nIFS='|'\necho \"$*\" >> '" + openedLog().toUtf8() + "'\n");
            makeExecutable(recorder());
            // The packaged service menu, shadowing an installed one of the
            // same name. KIO runs only executable local service menus.
            const auto serviceMenus = data + QStringLiteral("/kio/servicemenus");
            QVERIFY(QDir().mkpath(serviceMenus));
            QFile::remove(serviceMenus + QStringLiteral("/surfboard-add.desktop"));
            QVERIFY(QFile::copy(QStringLiteral(SURFBOARD_SERVICE_MENU), serviceMenus + QStringLiteral("/surfboard-add.desktop")));
            makeExecutable(serviceMenus + QStringLiteral("/surfboard-add.desktop"));
            writeEntry(applications + QStringLiteral("/surfboard-fixture-opener.desktop"),
                "[Desktop Entry]\nType=Application\nName=Fixture Opener\nExec=" + recorder().toUtf8()
                    + " %F\nMimeType=application/x-surfboard-fixture;\n");
        }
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
    void jobErrorsBecomeNotificationsNotDialogs() {
        QQuickWindow window;
        FileActions actions(window.contentItem());
        QSignalSpy failed(&actions, &FileActions::failed);
        auto run = [](int code, const QString &text, const QString &subject) {
            auto *job = new FinishingJob(code, text);
            job->setProperty(ActionLifetime::subject, subject);
            job->setUiDelegate(KIO::createDefaultJobUiDelegate(KJobUiDelegate::AutoHandlingEnabled, nullptr));
            QSignalSpy done(job, &KJob::result);
            job->start();
            QVERIFY(done.wait());
        };
        run(KIO::ERR_CANNOT_LAUNCH_PROCESS, QStringLiteral("Could not find the program 'missing'"),
            QStringLiteral("Fixture"));
        QCOMPARE(failed.count(), 1);
        QCOMPARE(failed.first().at(0).toString(), QStringLiteral("Couldn't open Fixture"));
        QCOMPARE(failed.first().at(1).toString(), QStringLiteral("Could not find the program 'missing'"));
        run(KIO::ERR_CANNOT_DELETE, QStringLiteral("Could not delete"), QString());
        QCOMPARE(failed.count(), 2);
        QCOMPARE(failed.last().at(0).toString(), QStringLiteral("Folder stack action failed"));
        // Cancelling (the trust prompt's Cancel) or killing is no failure.
        run(KIO::ERR_USER_CANCELED, QStringLiteral("Cancelled"), QStringLiteral("Fixture"));
        run(KJob::KilledJobError, QStringLiteral("Killed"), QStringLiteral("Fixture"));
        QCOMPARE(failed.count(), 2);
        // Warnings go the same way.
        auto *warned = new FinishingJob(0, {});
        warned->setUiDelegate(KIO::createDefaultJobUiDelegate(KJobUiDelegate::AutoHandlingEnabled, nullptr));
        Q_EMIT warned->warning(warned, QStringLiteral("Could not change permissions"));
        QCOMPARE(failed.count(), 3);
        QCOMPARE(failed.last().at(1).toString(), QStringLiteral("Could not change permissions"));
        warned->start();
        QTest::qWait(50);
        // No message box was shown for any of them.
        for (auto *widget : QApplication::topLevelWidgets())
            QVERIFY2(!widget->isVisible(), qPrintable(widget->metaObject()->className()));
    }
    void launchersWhoseProgramIsMissingExplain() {
        // Decides and explains; nothing is launched.
        QTemporaryDir folder;
        QVERIFY(folder.isValid());
        const auto path = [&](const char *name) { return folder.filePath(QString::fromLatin1(name)); };
        writeEntry(path("gone.desktop"), "[Desktop Entry]\nType=Application\nName=Gone\nExec=true\n"
            "TryExec=/nonexistent/surfboard-gone\nActions=window;\n\n"
            "[Desktop Action window]\nName=New Window\nExec=true --window\n");
        writeEntry(path("here.desktop"), "[Desktop Entry]\nType=Application\nName=Here\nExec=true\nTryExec=sh\n");
        writeEntry(path("plain.desktop"), "[Desktop Entry]\nType=Application\nName=Plain\nExec=true\n");
        writeEntry(path("link.desktop"), "[Desktop Entry]\nType=Link\nURL=https://example.org\nTryExec=/nonexistent/x\n");
        QCOMPARE(FileActions::missingProgram(path("gone.desktop")), QStringLiteral("/nonexistent/surfboard-gone"));
        for (const auto *name : {"here.desktop", "plain.desktop", "link.desktop", "missing.desktop"})
            QVERIFY2(FileActions::missingProgram(path(name)).isEmpty(), name);

        QQuickWindow window;
        window.resize(320, 240); window.show();
        FileActions actions(window.contentItem());
        actions.setProperty("pinnable", true);
        QSignalSpy failed(&actions, &FileActions::failed);
        QSignalSpy accepted(&actions, &FileActions::actionAccepted);
        // A click explains and leaves the stack open.
        actions.open(QUrl::fromLocalFile(path("gone.desktop")));
        QCOMPARE(failed.count(), 1);
        QCOMPARE(failed.first().at(0).toString(), QStringLiteral("Gone isn't installed"));
        QVERIFY(failed.first().at(1).toString().contains(QLatin1String("/nonexistent/surfboard-gone")));
        QCOMPARE(accepted.count(), 0);
        // Its menu: no actions (KService reads none), Open explains and keeps
        // the stack, Add to Dock says why it can't.
        actions.showMenu(window.contentItem(), QUrl::fromLocalFile(path("gone.desktop")), QPointF(50, 50));
        QTRY_VERIFY(QApplication::activePopupWidget());
        auto *menu = qobject_cast<QMenu *>(QApplication::activePopupWidget());
        QVERIFY(menu);
        QVERIFY(!findAction(menu, QStringLiteral("New Window")));
        auto *pin = menu->findChild<QAction *>(QStringLiteral("stackAddToDock"));
        QVERIFY(pin && !pin->isEnabled());
        QCOMPARE(pin->toolTip(), QStringLiteral("Gone isn't installed, so it can't be added to the Dock."));
        findAction(menu, QStringLiteral("Open"))->trigger();
        QCOMPARE(failed.count(), 2);
        QCOMPARE(accepted.count(), 0);
        menu->close();
        QTRY_VERIFY(!actions.interacting());
    }
    void launcherActionsAsKdeListsThem() {
        // Decides and builds, never launches.
        QTemporaryDir folder;
        QVERIFY(folder.isValid());
        const auto path = folder.filePath(QStringLiteral("app.desktop"));
        writeEntry(path, launcherEntry);
        const auto actions = FileActions::launcherActions(FileActions::applicationFor(path));
        QStringList names;
        for (const auto &action : actions) names << action.text();
        QCOMPARE(names, (QStringList{QStringLiteral("New Window"), QStringLiteral("Private Window")}));
        QCOMPARE(actions.first().exec(), QStringLiteral("true --window"));
        QCOMPARE(actions.first().icon(), QStringLiteral("window-new"));
        // The action keeps its launcher, whose path KIO's trust check reads.
        QCOMPARE(actions.first().service()->entryPath(), path);
        delete new KIO::ApplicationLauncherJob(actions.first());
        QVERIFY(FileActions::launcherActions({}).isEmpty());
    }
    void launcherMenuOffersActionsAndAddToDock() {
        if (!isolatedDataHome()) QSKIP("Run through ctest: the installed fixture needs a data home of its own.");
        QTemporaryDir folder;
        QVERIFY(folder.isValid());
        // A copy under the installed app's name, and one renamed.
        const auto installed = folder.filePath(QStringLiteral("with space/surfboard-fixture.desktop"));
        const auto renamed = folder.filePath(QStringLiteral("with space/renamed-fixture.desktop"));
        const auto text = folder.filePath(QStringLiteral("with space/notes.txt"));
        QVERIFY(QDir().mkpath(folder.filePath(QStringLiteral("with space"))));
        writeEntry(installed, launcherEntry);
        writeEntry(renamed, launcherEntry);
        writeFile(text);
        QVERIFY(FileActions::installedLauncher(installed));
        QVERIFY(!FileActions::installedLauncher(renamed));
        QVERIFY(!FileActions::installedLauncher(text));

        QQuickWindow window;
        window.resize(320, 240); window.show();
        FileActions actions(window.contentItem());
        actions.setProperty("pinnable", true);
        QSignalSpy pinned(&actions, &FileActions::pinRequested);
        QSignalSpy accepted(&actions, &FileActions::actionAccepted);
        auto showMenu = [&](const QString &path) -> QMenu * {
            actions.showMenu(window.contentItem(), QUrl::fromLocalFile(path), QPointF(50, 50));
            if (!QTest::qWaitFor([] { return QApplication::activePopupWidget(); })) return nullptr;
            return qobject_cast<QMenu *>(QApplication::activePopupWidget());
        };
        auto closeMenu = [&](QMenu *menu) {
            menu->close();
            QTRY_VERIFY(!actions.interacting());
        };

        auto *menu = showMenu(installed);
        QVERIFY(menu);
        const auto items = menu->actions();
        QVERIFY(items.size() > 4);
        QCOMPARE(items.at(0)->text(), QStringLiteral("New Window"));
        QCOMPARE(items.at(1)->text(), QStringLiteral("Private Window"));
        QVERIFY(items.at(2)->isSeparator());
        QCOMPARE(items.at(3)->text().remove('&'), QStringLiteral("Open"));
        // KIO's unfiltered copies after Open With are gone.
        QCOMPARE(countActions(menu, QStringLiteral("New Window")), 1);
        QCOMPARE(countActions(menu, QStringLiteral("Private Window")), 1);
        QVERIFY(!findAction(menu, QStringLiteral("Hidden")));
        QVERIFY(!findAction(menu, QStringLiteral("Commandless")));
        // One Add to Dock, ours: the Dolphin service menu's is left out.
        QCOMPARE(countActions(menu, QStringLiteral("Add to Dock")), 1);
        auto *pin = findAction(menu, QStringLiteral("Add to Dock"));
        QVERIFY(pin && pin->isEnabled());
        QCOMPARE(pin->objectName(), QStringLiteral("stackAddToDock"));
        QVERIFY(!items.at(items.indexOf(pin) - 1)->isSeparator());
        pin->trigger();
        QCOMPARE(pinned.count(), 1);
        QCOMPARE(pinned.first().first().toStringList(), urisOf({installed}));
        QVERIFY(pinned.first().first().toStringList().first().contains(QLatin1String("with%20space")));
        QCOMPARE(accepted.count(), 1);
        closeMenu(menu);

        // Not an installed app's name: disabled, saying why.
        menu = showMenu(renamed);
        QVERIFY(menu);
        pin = findAction(menu, QStringLiteral("Add to Dock"));
        QVERIFY(pin && !pin->isEnabled());
        QVERIFY(pin->toolTip().contains(QLatin1String("renamed-fixture.desktop")));
        // Only that item's reason shows on hover.
        QVERIFY(!menu->toolTipsVisible());
        auto hover = [menu](QAction *action) {
            const auto point = menu->actionGeometry(action).center();
            QHelpEvent help(QEvent::ToolTip, point, menu->mapToGlobal(point));
            QApplication::sendEvent(menu, &help);
        };
        hover(pin);
        QTRY_VERIFY(QToolTip::isVisible());
        QCOMPARE(QToolTip::text(), pin->toolTip());
        hover(findAction(menu, QStringLiteral("Open")));
        QTRY_VERIFY(!QToolTip::isVisible());
        QVERIFY(findAction(menu, QStringLiteral("New Window")));
        closeMenu(menu);

        // Plain files have neither; a stack without the dock offers no Add to Dock.
        menu = showMenu(text);
        QVERIFY(menu);
        QVERIFY(!menu->findChild<QAction *>(QStringLiteral("stackAddToDock")));
        QVERIFY(!findAction(menu, QStringLiteral("New Window")));
        closeMenu(menu);
        actions.setProperty("pinnable", false);
        menu = showMenu(installed);
        QVERIFY(menu);
        QVERIFY(!menu->findChild<QAction *>(QStringLiteral("stackAddToDock")));
        QCOMPARE(countActions(menu, QStringLiteral("New Window")), 1);
        closeMenu(menu);
        QCOMPARE(pinned.count(), 1);

        // Several installed launchers are added together; their own actions
        // are one launcher's, so none show.
        actions.setProperty("pinnable", true);
        const auto second = folder.filePath(QStringLiteral("with space/surfboard-fixture-two.desktop"));
        writeEntry(second, "[Desktop Entry]\nType=Application\nName=Fixture Two\nExec=true\n");
        auto showItemsMenu = [&](const QStringList &paths) -> QMenu * {
            actions.showItemsMenu(window.contentItem(), urisOf(paths), QPointF(50, 50));
            if (!QTest::qWaitFor([] { return QApplication::activePopupWidget(); })) return nullptr;
            return qobject_cast<QMenu *>(QApplication::activePopupWidget());
        };
        menu = showItemsMenu({installed, second});
        QVERIFY(menu);
        QVERIFY(!findAction(menu, QStringLiteral("New Window")));
        pin = menu->findChild<QAction *>(QStringLiteral("stackAddToDock"));
        QVERIFY(pin && pin->isEnabled());
        pin->trigger();
        QCOMPARE(pinned.count(), 2);
        QCOMPARE(pinned.last().first().toStringList(), urisOf({installed, second}));
        closeMenu(menu);
        // Not when one of them is not an installed app, or not a launcher.
        for (const auto &paths : {QStringList{installed, renamed}, QStringList{second, text}}) {
            menu = showItemsMenu(paths);
            QVERIFY(menu);
            QVERIFY(!menu->findChild<QAction *>(QStringLiteral("stackAddToDock")));
            closeMenu(menu);
        }

        // Folders go in as stacks: one alone (once, the service menu's own
        // left out), or with installed launchers; not with anything else.
        const auto subfolder = folder.filePath(QStringLiteral("with space/Sub folder"));
        QVERIFY(QDir().mkpath(subfolder));
        menu = showMenu(subfolder);
        QVERIFY(menu);
        QCOMPARE(countActions(menu, QStringLiteral("Add to Dock")), 1);
        pin = menu->findChild<QAction *>(QStringLiteral("stackAddToDock"));
        QVERIFY(pin && pin->isEnabled());
        pin->trigger();
        QCOMPARE(pinned.count(), 3);
        QCOMPARE(pinned.last().first().toStringList(), urisOf({subfolder}));
        closeMenu(menu);
        menu = showItemsMenu({subfolder, installed});
        QVERIFY(menu);
        pin = menu->findChild<QAction *>(QStringLiteral("stackAddToDock"));
        QVERIFY(pin && pin->isEnabled());
        pin->trigger();
        QCOMPARE(pinned.last().first().toStringList(), urisOf({subfolder, installed}));
        closeMenu(menu);
        for (const auto &paths : {QStringList{subfolder, text}, QStringList{subfolder, renamed}}) {
            menu = showItemsMenu(paths);
            QVERIFY(menu);
            QVERIFY(!menu->findChild<QAction *>(QStringLiteral("stackAddToDock")));
            closeMenu(menu);
        }
    }
    void dolphinServiceMenuTakesLaunchersAndFolders() {
        if (!isolatedDataHome()) QSKIP("Run through ctest: the service menu needs a data home of its own.");
        QTemporaryDir folder;
        QVERIFY(folder.isValid());
        const auto launcher = folder.filePath(QStringLiteral("surfboard-fixture.desktop"));
        writeEntry(launcher, launcherEntry);
        const auto sub = folder.filePath(QStringLiteral("Sub"));
        QVERIFY(QDir().mkdir(sub));
        const auto text = folder.filePath(QStringLiteral("notes.txt"));
        writeFile(text);
        // Outside the dock (not pinnable) the stack shows KIO's service menus
        // as they are, so its Add to Dock is the service menu's.
        QQuickWindow window;
        window.resize(320, 240); window.show();
        FileActions actions(window.contentItem());
        auto offered = [&](const QStringList &paths) {
            actions.showItemsMenu(window.contentItem(), urisOf(paths), QPointF(50, 50));
            if (!QTest::qWaitFor([] { return QApplication::activePopupWidget(); })) return -1;
            auto *menu = qobject_cast<QMenu *>(QApplication::activePopupWidget());
            const auto count = int(countActions(menu, QStringLiteral("Add to Dock")));
            menu->close();
            QTest::qWaitFor([&] { return !actions.interacting(); });
            return count;
        };
        // Every selected item must match one of its types, each its own.
        QCOMPARE(offered({launcher}), 1);
        QCOMPARE(offered({sub}), 1);
        QCOMPARE(offered({sub, launcher}), 1);
        QCOMPARE(offered({sub, text}), 0);
        QCOMPARE(offered({launcher, text}), 0);
        QCOMPARE(offered({text}), 0);
    }
    void selectionMenuActsOnEveryItem() {
        QTemporaryDir folder;
        QVERIFY(folder.isValid());
        const QStringList paths{folder.filePath(QStringLiteral("a.txt")), folder.filePath(QStringLiteral("b c.txt")),
            folder.filePath(QStringLiteral("folder"))};
        writeFile(paths.at(0));
        writeFile(paths.at(1));
        QVERIFY(QDir().mkdir(paths.at(2)));
        // Something to paste, which a menu for several still leaves out.
        auto *offered = new QMimeData;
        offered->setUrls({QUrl::fromLocalFile(paths.at(0))});
        QApplication::clipboard()->setMimeData(offered);
        QQuickWindow window;
        window.resize(320, 240); window.show();
        FileActions actions(window.contentItem());
        QSignalSpy accepted(&actions, &FileActions::actionAccepted);
        actions.showItemsMenu(window.contentItem(), urisOf(paths), QPointF(50, 50));
        QTRY_VERIFY(QApplication::activePopupWidget());
        auto *menu = qobject_cast<QMenu *>(QApplication::activePopupWidget());
        QVERIFY(menu);
        for (const auto *label : {"Open", "Cut", "Copy", "Rename…", "Move to Trash", "Delete Permanently…", "Copy To",
                 "Move To", "Properties…"})
            QVERIFY2(findAction(menu, QString::fromUtf8(label)), label);
        const auto entries = menu->actions();
        QVERIFY(std::none_of(entries.cbegin(), entries.cend(),
            [](QAction *action) { return action->icon().name() == QLatin1String("edit-paste"); }));
        findAction(menu, QStringLiteral("Copy"))->trigger();
        QCOMPARE(accepted.count(), 1);
        QCOMPARE(QApplication::clipboard()->mimeData()->urls(), urlsOf(paths));
        findAction(menu, QStringLiteral("Properties…"))->trigger();
        menu->close();
        QTRY_VERIFY(!actions.interacting());
        QPointer<KPropertiesDialog> dialog;
        for (auto *widget : QApplication::topLevelWidgets())
            if (auto *properties = qobject_cast<KPropertiesDialog *>(widget)) dialog = properties;
        QVERIFY(dialog && dialog->isVisible());
        QCOMPARE(dialog->items().size(), 3);
        dialog->close();
    }
    void selectionMenuDeletesEveryItem() {
        QTemporaryDir folder;
        QVERIFY(folder.isValid());
        const QStringList paths{folder.filePath(QStringLiteral("one.txt")), folder.filePath(QStringLiteral("two.txt"))};
        for (const auto &path : paths) writeFile(path);
        const auto kept = folder.filePath(QStringLiteral("kept.txt"));
        writeFile(kept);
        QQuickWindow window;
        window.resize(320, 240); window.show();
        FileActions actions(window.contentItem());
        actions.showItemsMenu(window.contentItem(), urisOf(paths), QPointF(50, 50));
        QTRY_VERIFY(QApplication::activePopupWidget());
        QPointer<QMenu> menu = qobject_cast<QMenu *>(QApplication::activePopupWidget());
        QVERIFY(menu);
        bool asked = false;
        QTimer respond;
        respond.setInterval(50);
        connect(&respond, &QTimer::timeout, this, [&] {
            for (auto *widget : QApplication::topLevelWidgets()) {
                auto *dialog = qobject_cast<QDialog *>(widget);
                auto *button = dialog && dialog->isVisible() ? findButton(dialog, QStringLiteral("Delete Permanently")) : nullptr;
                if (!button) continue;
                respond.stop();
                asked = true;
                QTest::mouseClick(button, Qt::LeftButton);
                return;
            }
        });
        respond.start();
        findAction(menu, QStringLiteral("Delete Permanently…"))->trigger();
        if (menu) menu->close();
        QTRY_VERIFY(asked);
        QTRY_VERIFY(!QFile::exists(paths.at(0)) && !QFile::exists(paths.at(1)));
        QVERIFY(QFile::exists(kept));
    }
    void selectionMenuLeavesOutGoneItemsAndRefusesInvalidOnes() {
        QTemporaryDir folder;
        QVERIFY(folder.isValid());
        const QStringList paths{folder.filePath(QStringLiteral("here.txt")), folder.filePath(QStringLiteral("gone.txt"))};
        writeFile(paths.at(0));
        QQuickWindow window;
        window.resize(320, 240); window.show();
        FileActions actions(window.contentItem());
        QSignalSpy failed(&actions, &FileActions::failed);
        // One of them gone since the Grid listed it: the menu is the rest's.
        actions.showItemsMenu(window.contentItem(), urisOf(paths), QPointF(50, 50));
        QTRY_VERIFY(QApplication::activePopupWidget());
        auto *menu = qobject_cast<QMenu *>(QApplication::activePopupWidget());
        QVERIFY(menu);
        findAction(menu, QStringLiteral("Copy"))->trigger();
        QCOMPARE(QApplication::clipboard()->mimeData()->urls(), urlsOf({paths.at(0)}));
        menu->close();
        QTRY_VERIFY(!actions.interacting());
        QCOMPARE(failed.count(), 0);
        // All of them gone: it says so.
        actions.showItemsMenu(window.contentItem(), urisOf({paths.at(1), folder.filePath(QStringLiteral("x"))}),
            QPointF(50, 50));
        QTRY_COMPARE(failed.count(), 1);
        QCOMPARE(failed.first().at(0).toString(), QStringLiteral("Couldn't show the menu"));
        QVERIFY(!QApplication::activePopupWidget());
        // One target that is not a local file refuses the whole selection.
        actions.showItemsMenu(window.contentItem(), urisOf({paths.at(0)}) << QStringLiteral("https://example.org/a"),
            QPointF(50, 50));
        QTest::qWait(100);
        QVERIFY(!QApplication::activePopupWidget());
        QCOMPARE(failed.count(), 1);
    }
    void openingSeveralGivesEachAppItsFilesAndAsksAboveFive() {
        if (!isolatedDataHome()) QSKIP("Run through ctest: the fixture opener needs a data home of its own.");
        QFile::remove(openedLog());
        QTemporaryDir folder;
        QVERIFY(folder.isValid());
        QStringList files;
        for (int i = 0; i < 6; ++i) {
            files << folder.filePath(QStringLiteral("item %1.surfboard-fixture").arg(i));
            writeFile(files.last());
        }
        // A launcher among them starts its own app, not the files' opener
        // (KIO would open it as text). Executable, so KIO trusts it.
        const auto launcher = folder.filePath(QStringLiteral("recorder.desktop"));
        writeEntry(launcher, "[Desktop Entry]\nType=Application\nName=Recorder\nExec=" + recorder().toUtf8() + " launcher\n");
        makeExecutable(launcher);
        QCOMPARE(QMimeDatabase().mimeTypeForFile(files.at(0)).name(), QStringLiteral("application/x-surfboard-fixture"));
        const auto opener = KApplicationTrader::preferredService(QStringLiteral("application/x-surfboard-fixture"));
        QVERIFY(opener);
        QCOMPARE(opener->desktopEntryName(), QStringLiteral("surfboard-fixture-opener"));
        QQuickWindow window;
        FileActions actions(window.contentItem());
        QSignalSpy accepted(&actions, &FileActions::actionAccepted);
        QSignalSpy failed(&actions, &FileActions::failed);
        actions.openItems(urisOf({files.at(0), launcher, files.at(1)}));
        QCOMPARE(accepted.count(), 1);
        QTRY_COMPARE_WITH_TIMEOUT(opened().size(), 2, 10000);
        QCOMPARE(opened(), (QStringList{files.at(0) + QLatin1Char('|') + files.at(1), QStringLiteral("launcher")}));
        QCOMPARE(failed.count(), 0);

        // Six ask first, after the stack has closed; Cancel opens nothing.
        QFile::remove(openedLog());
        auto answer = [&](const QString &label) {
            bool asked = false;
            QTimer respond;
            respond.setInterval(50);
            connect(&respond, &QTimer::timeout, this, [&] {
                for (auto *widget : QApplication::topLevelWidgets()) {
                    auto *dialog = qobject_cast<QDialog *>(widget);
                    if (!dialog || !dialog->isVisible() || !findButton(dialog, QStringLiteral("Open 6 Items"))) continue;
                    respond.stop();
                    asked = true;
                    QTest::mouseClick(findButton(dialog, label), Qt::LeftButton);
                    return;
                }
            });
            respond.start();
            actions.openItems(urisOf(files));
            QTRY_VERIFY(asked);
        };
        answer(QStringLiteral("Cancel"));
        QCOMPARE(accepted.count(), 2);
        QTest::qWait(500);
        QVERIFY(opened().isEmpty());
        answer(QStringLiteral("Open 6 Items"));
        QTRY_COMPARE_WITH_TIMEOUT(opened().size(), 1, 10000);
        QCOMPARE(opened().first(), files.join(QLatin1Char('|')));
        // One target that is not a local file refuses them all.
        actions.openItems(urisOf({files.at(0)}) << QStringLiteral("https://example.org/a"));
        QCOMPARE(accepted.count(), 3);
    }
    void dragGridFollowsDolphin() {
        const QList<std::array<int, 4>> layouts{
            // count, columns, rows, size
            {2, 2, 1, 32}, {3, 3, 1, 32}, {4, 3, 2, 32}, {9, 3, 3, 32}, {10, 4, 3, 22},
            {16, 4, 4, 22}, {17, 5, 4, 16}, {50, 5, 5, 16}};
        for (const auto &expected : layouts) {
            const auto layout = DragPixmap::layoutFor(expected[0]);
            QVERIFY2(layout.columns == expected[1] && layout.rows == expected[2] && layout.size == expected[3],
                qPrintable(QString::number(expected[0])));
        }
        // Cached previews where there are, icons elsewhere, on whole device
        // pixels: two 32 px cells, two pixels apart at 1.5.
        QTemporaryDir folder;
        const auto preview = folder.filePath(QStringLiteral("preview.png"));
        QImage red(100, 50, QImage::Format_ARGB32);
        red.fill(Qt::red);
        QVERIFY(red.save(preview));
        const auto pixmap = DragPixmap::grid({QStringLiteral("text-plain"), QStringLiteral("text-plain")},
            {QUrl::fromLocalFile(preview), QUrl()}, 1.5);
        QCOMPARE(pixmap.size(), QSize(98, 48));
        QCOMPARE(pixmap.devicePixelRatio(), 1.5);
        const auto image = pixmap.toImage();
        QCOMPARE(image.pixelColor(24, 24), QColor(Qt::red));
        // The 2:1 preview fits its cell's width, centred in its height.
        QCOMPARE(image.pixelColor(24, 5).alpha(), 0);
    }
    void selectionDragCarriesEveryUrl() {
        QTemporaryDir folder;
        const QStringList paths{folder.filePath(QStringLiteral("one.txt")), folder.filePath(QStringLiteral("two.txt")),
            folder.filePath(QStringLiteral("three.txt"))};
        for (const auto &path : paths) writeFile(path);
        QQuickWindow window;
        window.resize(320, 240); window.show();
        FileActions actions(window.contentItem());
        QSignalSpy dragFinished(&actions, &FileActions::dragFinished);
        // A target that is not a local file refuses the whole drag.
        actions.startItemsDrag(urisOf(paths) << QStringLiteral("https://example.org/a"), {}, {});
        QCOMPARE(dragFinished.count(), 0);
        QVERIFY(!actions.dragging());
        QTest::mousePress(&window, Qt::LeftButton, Qt::NoModifier, QPoint(30, 30));
        QList<QUrl> carried;
        QSize image;
        QPoint hotSpot;
        connect(&actions, &FileActions::interactingChanged, &actions, [&] {
            if (!actions.dragging()) return;
            const auto drags = window.findChildren<QDrag *>();
            if (!drags.isEmpty()) {
                carried = drags.last()->mimeData()->urls();
                image = drags.last()->pixmap().deviceIndependentSize().toSize();
                hotSpot = drags.last()->hotSpot();
            }
            QTimer::singleShot(50, &actions, [] { QDrag::cancel(); });
        });
        actions.startItemsDrag(urisOf(paths), {QStringLiteral("text-plain"), QStringLiteral("text-plain"),
            QStringLiteral("text-plain")}, {QString(), QString(), QString()});
        QCOMPARE(dragFinished.count(), 1);
        QCOMPARE(carried, urlsOf(paths));
        // Three across, hanging below the pointer.
        const auto layout = DragPixmap::layoutFor(3);
        QCOMPARE(image.height(), layout.size);
        QCOMPARE(hotSpot, QPoint(image.width() / 2, 0));
        QTest::mouseRelease(&window, Qt::LeftButton, Qt::NoModifier, QPoint(30, 30));
    }
};

QTEST_MAIN(FileActionsTest)
#include "fileactions_test.moc"
