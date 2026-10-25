#include "fileactions.h"
#include "actionlifetime.h"
#include "dragpixmap.h"
#include "itemlookup.h"
#include <KConfigGroup>
#include <KDesktopFile>
#include <KDesktopFileAction>
#include <KFileItem>
#include <KFileItemActions>
#include <KFileItemListProperties>
#include <KFileCopyToMenu>
#include <KGuiItem>
#include <KMessageBox>
#include <KPropertiesDialog>
#include <KStandardGuiItem>
#include <KWindowEffects>
#include <KIO/ApplicationLauncherJob>
#include <KIO/CopyJob>
#include <KIO/DeleteJob>
#include <KIO/FileUndoManager>
#include <KIO/JobUiDelegateFactory>
#include <KIO/OpenUrlJob>
#include <KIO/Paste>
#include <KIO/PasteJob>
#include <KIO/RenameFileDialog>
#include <KIO/WidgetsAskUserActionHandler>
#include <QApplication>
#include <QClipboard>
#include <QDialog>
#include <QDialogButtonBox>
#include <QDir>
#include <QDrag>
#include <QFileInfo>
#include <QIcon>
#include <QMenu>
#include <QMimeData>
#include <QMimeDatabase>
#include <QPushButton>
#include <QQuickWindow>
#include <QSet>
#include <QStandardPaths>
#include <QToolTip>
#include <algorithm>

namespace {
void launchUrl(const QUrl &url) {
    if (const auto service = url.isLocalFile() ? FileActions::applicationFor(url.toLocalFile()) : KService::Ptr()) {
        // KIO's launcher, as Dolphin's OpenUrlJob ends in: its trust check
        // (outside the application folders, a launcher without the executable
        // bit asks first), a systemd unit of its own and an activation token
        // from the focused stack window.
        auto *job = new KIO::ApplicationLauncherJob(service);
        job->setProperty(ActionLifetime::subject, service->name());
        job->setUiDelegate(KIO::createDefaultJobUiDelegate(KJobUiDelegate::AutoHandlingEnabled, nullptr));
        ActionLifetime::instance()->watchLaunch(job);
        job->start();
        return;
    }
    auto *job = new KIO::OpenUrlJob(url);
    job->setProperty(ActionLifetime::subject, url.fileName());
    job->setUiDelegate(KIO::createDefaultJobUiDelegate(KJobUiDelegate::AutoHandlingEnabled, nullptr));
    job->start();
}

void launchAction(const KServiceAction &action) {
    // As launchUrl: KIO keeps the launcher's own path for its actions, so the
    // same trust check applies before the action's command runs.
    auto *job = new KIO::ApplicationLauncherJob(action);
    job->setProperty(ActionLifetime::subject, QStringLiteral("%1 (%2)").arg(action.service()->name(), action.text()));
    job->setUiDelegate(KIO::createDefaultJobUiDelegate(KJobUiDelegate::AutoHandlingEnabled, nullptr));
    ActionLifetime::instance()->watchLaunch(job);
    job->start();
}

// A launcher's icon may be a path rather than a theme name.
QIcon launcherIcon(const QString &name) {
    return QDir::isAbsolutePath(name) ? QIcon(name) : QIcon::fromTheme(name);
}

// KIO 6.27 appends a desktop file's actions after Open With, as Dolphin shows
// them: every one listed (NoDisplay, commandless and repeated ones too), run
// with a dialog delegate that has no untrusted-program handler, so an
// untrusted launcher's action fails as not authorized instead of asking.
// FileActions lists a launcher's own above Open. Drop KIO's copies, and only
// when the menu ends exactly as that code leaves it.
void dropKioLauncherActions(QMenu *menu, qsizetype from, const QString &path) {
    const auto listed = KDesktopFile(path).actions();
    const auto added = menu->actions().mid(from);
    if (listed.isEmpty() || added.size() < listed.size() + 1 || !added.last()->isSeparator()) return;
    const auto copies = added.mid(added.size() - 1 - listed.size(), listed.size());
    for (qsizetype i = 0; i < listed.size(); ++i)
        if (copies.at(i)->menu() || copies.at(i)->text() != listed.at(i).name()) return;
    for (auto *action : copies) menu->removeAction(action);
}

// Surfboard's Dolphin service menu runs `surfboard --pin`; the stack's own
// Add to Dock asks the dock that hosts it instead.
const QString serviceMenuAddToDock = QStringLiteral("addToDock");

// A menu action that leaves the stack open: nothing ran.
constexpr const char *keepsStackOpen = "surfboardKeepsStackOpen";

QString launcherName(const QString &path) {
    const auto name = KDesktopFile(path).readName();
    return name.isEmpty() ? QFileInfo(path).completeBaseName() : name;
}
}

KService::Ptr FileActions::applicationFor(const QString &path) {
    // By name, as the folder adapter and the Grid's kind label decide. Not
    // OpenUrlJob::setRunExecutables, which would also run scripts and binaries.
    static const QMimeDatabase database;
    if (database.mimeTypeForFile(path, QMimeDatabase::MatchExtension).name() != QLatin1String("application/x-desktop")
        || !QFileInfo(path).isFile())
        return {};
    // One small synchronous read, as OpenUrlJob::handleDesktopFiles does.
    const KDesktopFile file(path);
    if (!file.hasApplicationType()) return {}; // links open their URL through OpenUrlJob
    KService::Ptr service(new KService(&file, path));
    // A hidden entry has no command for KService; KIO opens it as text.
    return service->exec().isEmpty() ? KService::Ptr() : service;
}

QList<KServiceAction> FileActions::launcherActions(const KService::Ptr &service) {
    QList<KServiceAction> actions;
    if (!service) return actions;
    QSet<QString> names;
    for (const auto &action : service->actions()) {
        if (action.isSeparator() || action.noDisplay() || action.exec().isEmpty()) continue;
        if (!names.contains(action.name())) { names.insert(action.name()); actions << action; }
    }
    return actions;
}

QString FileActions::missingProgram(const QString &path) {
    if (!applicationFor(path)) return {};
    // KService still reads Exec before it checks TryExec, so KIO would try to
    // launch the program and fail.
    const auto program = KDesktopFile(path).desktopGroup().readEntry("TryExec", QString());
    return !program.isEmpty() && QStandardPaths::findExecutable(program).isEmpty() ? program : QString();
}

bool FileActions::explainMissing(const QUrl &url) {
    const auto program = url.isLocalFile() ? missingProgram(url.toLocalFile()) : QString();
    if (program.isEmpty()) return false;
    emit failed(tr("%1 isn't installed").arg(launcherName(url.toLocalFile())),
        tr("Its program, %1, isn't on this system. Install the app, or remove this launcher.").arg(program));
    return true;
}

bool FileActions::installedLauncher(const QString &path) {
    // GIO's desktop-id lookup, which the dock uses, is KService's menu id. A
    // copy on the Desktop under the app's own file name pins that app.
    const auto name = QFileInfo(path).fileName();
    return name.size() > 8 && name.endsWith(QLatin1String(".desktop")) && KService::serviceByMenuId(name);
}

FileActions::FileActions(QQuickItem *parent) : QQuickItem(parent) {
    if (!qobject_cast<QApplication *>(QCoreApplication::instance())) return;
    // Bind KDE's effect globals while the stack opens. Lazy initialization at
    // the first menu can defer its style-owned blur request until AFTER the
    // opening repaint, leaving the region pending until the next hover commit.
    // This only discovers support; the style still owns blur/shadow geometry.
    KWindowEffects::isEffectAvailable(KWindowEffects::BlurBehind);
    connect(ActionLifetime::instance(), &ActionLifetime::changed, this, [this] {
        QMetaObject::invokeMethod(this, &FileActions::checkFinished, Qt::QueuedConnection);
    });
    // KIO errors can arrive after the stack hid; FileActions stays resident.
    connect(ActionLifetime::instance(), &ActionLifetime::failed, this, &FileActions::failed);
    connect(ActionLifetime::instance(), &ActionLifetime::launched, this, &FileActions::launched);
}

FileActions::~FileActions() {
    cancelLookup();
    if (m_menu) { m_menu->close(); m_menu->deleteLater(); }
}

bool FileActions::interacting() const { return m_menu || m_dragging; }

bool FileActions::validTarget(const QUrl &url) const {
    return url.isValid() && url.isLocalFile() && !url.hasQuery() && !url.hasFragment();
}

void FileActions::open(const QUrl &url) {
    if (m_closing || !validTarget(url) || !qobject_cast<QApplication *>(QCoreApplication::instance())) return;
    if (explainMissing(url)) return; // the stack stays open
    launchUrl(url);
    emit actionAccepted();
}

QList<QUrl> FileActions::targets(const QStringList &uris) const {
    QList<QUrl> urls;
    for (const auto &uri : uris) {
        const QUrl url(uri);
        if (!validTarget(url)) return {};
        if (!urls.contains(url)) urls << url;
    }
    return urls;
}

void FileActions::openItems(const QStringList &uris) {
    if (m_closing || !qobject_cast<QApplication *>(QCoreApplication::instance())) return;
    const auto urls = targets(uris);
    if (urls.size() == 1) { open(urls.first()); return; }
    if (urls.isEmpty()) return;
    openSelection(urls);
    emit actionAccepted();
}

void FileActions::openSelection(const QList<QUrl> &urls) {
    if (urls.size() <= 5) { openUrls(urls); return; }
    // Dolphin's question (DolphinView::slotItemsActivated), asked after the
    // stack has closed, as a deletion's is.
    auto *dialog = new QDialog;
    dialog->setAttribute(Qt::WA_DeleteOnClose);
    dialog->setWindowTitle(tr("Open Items"));
    auto *buttons = new QDialogButtonBox(dialog);
    buttons->setStandardButtons(QDialogButtonBox::Yes | QDialogButtonBox::Cancel);
    KGuiItem::assign(buttons->button(QDialogButtonBox::Yes),
        KGuiItem(tr("Open %1 Items").arg(urls.size()), QStringLiteral("document-open")));
    KGuiItem::assign(buttons->button(QDialogButtonBox::Cancel), KStandardGuiItem::cancel());
    KMessageBox::createKMessageBox(dialog, buttons, QMessageBox::Warning,
        tr("Are you sure you want to open %1 items?").arg(urls.size()), {}, {}, nullptr, KMessageBox::NoExec);
    buttons->button(QDialogButtonBox::Yes)->setDefault(true);
    connect(dialog, &QDialog::finished, this, [this, urls](int result) {
        if (result == QDialogButtonBox::Yes) openUrls(urls);
    });
    ActionLifetime::instance()->track(dialog);
    dialog->show();
}

void FileActions::openUrls(const QList<QUrl> &urls) {
    // Launchers start their apps, as a click on one does; KIO would open them
    // as text.
    QList<QUrl> files;
    for (const auto &url : urls) {
        if (!applicationFor(url.toLocalFile())) files << url;
        else if (!explainMissing(url)) launchUrl(url);
    }
    if (files.size() == 1) launchUrl(files.first());
    if (files.size() < 2) return;
    // The rest as Dolphin opens a selection (KFileItemActions::
    // runPreferredApplications): each app gets all the files it opens at
    // once, so folders open together in the file manager and images in one
    // viewer. Its jobs report through ActionLifetime's delegates.
    auto *lookup = new ItemLookup(files, [this](const KFileItemList &items, const QString &error) {
        if (items.isEmpty()) { emit failed(tr("Couldn't open the items"), error); return; }
        KFileItemActions actions;
        connect(&actions, &KFileItemActions::error, this, [this](const QString &message) {
            emit failed(tr("Couldn't open the items"), message);
        });
        actions.runPreferredApplications(items);
    }, this);
    ActionLifetime::instance()->track(lookup);
}

void FileActions::cancelLookup() {
    ++m_revision;
    if (m_lookup) m_lookup->cancel();
    m_lookup = nullptr;
}

void FileActions::showMenu(QQuickItem *anchor, const QUrl &url, const QPointF &point) {
    if (validTarget(url)) showMenuFor(anchor, {url}, point);
}

void FileActions::showItemsMenu(QQuickItem *anchor, const QStringList &uris, const QPointF &point) {
    showMenuFor(anchor, targets(uris), point);
}

void FileActions::showMenuFor(QQuickItem *anchor, const QList<QUrl> &urls, const QPointF &point) {
    if (m_closing || interacting() || !anchor || !anchor->window() || urls.isEmpty()) return;
    if (!qobject_cast<QApplication *>(QCoreApplication::instance())) {
        emit failed(tr("Couldn't show the menu"), tr("Native file actions require QApplication."));
        return;
    }
    cancelLookup();
    const auto revision = m_revision;
    QPointer<QQuickItem> target(anchor);
    // Stat the captured URLs asynchronously; never scan the folder to build a
    // menu. Items gone meanwhile are left out.
    m_lookup = new ItemLookup(urls, [this, revision, target, point](const KFileItemList &items, const QString &error) {
        if (m_closing || revision != m_revision || !target || !target->window()) return;
        m_lookup = nullptr;
        if (items.isEmpty()) { emit failed(tr("Couldn't show the menu"), error); return; }
        buildMenu(target, items, point);
    }, this);
}

// One item's menu, or the selection's: the same entries for every item, minus
// those that only make sense for one.
void FileActions::buildMenu(QQuickItem *anchor, const KFileItemList &items, const QPointF &point) {
    const bool single = items.size() == 1;
    const KFileItem item = items.first();
    const QUrl url = item.url();
    const auto urls = items.urlList();
    const KFileItemListProperties properties(items);
    auto *menu = new QMenu;
    m_menu = menu;
    ActionLifetime::instance()->track(menu);
    connect(menu, &QMenu::aboutToHide, menu, &QObject::deleteLater);
    connect(menu, &QObject::destroyed, this, [this] {
        m_menu = nullptr;
        emit interactingChanged();
    });
    // Triggered actions start their jobs/dialogs before deferred menu deletion.
    connect(menu, &QMenu::triggered, this, [this](QAction *action) {
        if (!action->property(keepsStackOpen).toBool()) emit actionAccepted();
    });
    auto *actions = new KFileItemActions(menu);
    actions->setItemListProperties(properties);
    connect(actions, &KFileItemActions::error, this, [this](const QString &message) {
        emit failed(tr("Folder stack action failed"), message);
    });
    // Launcher actions, Paste into a folder and Add to Dock's explanations
    // are one item's.
    const auto service = single && url.isLocalFile() ? applicationFor(url.toLocalFile()) : KService::Ptr();
    // A launcher's own actions come first, as in KDE's launchers.
    const auto launcherActions = FileActions::launcherActions(service);
    for (const auto &action : launcherActions)
        menu->addAction(launcherIcon(action.icon()), action.text(), menu, [action] { launchAction(action); });
    if (!launcherActions.isEmpty()) menu->addSeparator();
    const bool missing = single && !missingProgram(url.toLocalFile()).isEmpty();
    // Open: one item as a click opens it, several as Enter opens them.
    menu->addAction(QIcon::fromTheme(QStringLiteral("document-open")), tr("Open"), this, [this, url, urls, single] {
        if (!single) openSelection(urls);
        else if (!explainMissing(url)) launchUrl(url);
    })->setProperty(keepsStackOpen, missing);
    const auto beforeOpenWith = menu->actions().size();
    actions->insertOpenWithActionsTo(nullptr, menu, {});
    // KIO lists the first item's actions whenever every item is a desktop
    // file, several launchers included; theirs are one launcher's.
    if (service || (!single && properties.mimeType() == QLatin1String("application/x-desktop") && item.isLocalFile()))
        dropKioLauncherActions(menu, beforeOpenWith, url.toLocalFile());
    // Folders (as stacks) and launchers; several only when every one is a
    // folder or an installed app, as the Dolphin service menu shows for
    // folders and launchers alone.
    const bool addable = std::all_of(items.cbegin(), items.cend(), [single](const KFileItem &each) {
        const auto path = each.url().toLocalFile();
        return each.isLocalFile() && (each.isDir() || (applicationFor(path) && (single || installedLauncher(path))));
    });
    if (addable && m_pinnable) {
        QStringList uris;
        for (const auto &each : urls) uris << QString::fromUtf8(each.toEncoded());
        // The service menu's icon, so both read as one action. In the Open
        // group: before the separator Open With ends on.
        auto *pin = new QAction(QIcon::fromTheme(QStringLiteral("list-add")), tr("Add to Dock"), menu);
        pin->setObjectName(QStringLiteral("stackAddToDock"));
        connect(pin, &QAction::triggered, this, [this, uris] { emit pinRequested(uris); });
        const auto last = menu->actions().constLast();
        menu->insertAction(last->isSeparator() ? last : nullptr, pin);
        if (single && !item.isDir() && !installedLauncher(url.toLocalFile())) {
            pin->setEnabled(false);
            pin->setToolTip(missing
                ? tr("%1 isn't installed, so it can't be added to the Dock.").arg(launcherName(url.toLocalFile()))
                : tr("Only installed apps can be added to the Dock. No installed app is named “%1”.")
                      .arg(url.fileName()));
            menu->installEventFilter(this);
        }
    }
    menu->addSeparator();
    auto clipboardAction = [menu, urls](const QString &label, const QString &icon, bool cut) {
        return menu->addAction(QIcon::fromTheme(icon), label, menu, [urls, cut] {
            auto *mime = new QMimeData;
            mime->setUrls(urls);
            KIO::setClipboardDataCut(mime, cut);
            QApplication::clipboard()->setMimeData(mime);
            ActionLifetime::instance()->keepClipboard();
        });
    };
    clipboardAction(tr("Cut"), QStringLiteral("edit-cut"), true)->setEnabled(properties.supportsMoving());
    clipboardAction(tr("Copy"), QStringLiteral("edit-copy"), false)->setEnabled(properties.supportsReading());
    if (single && item.isDir()) {
        bool enabled = false;
        const auto text = KIO::pasteActionText(QApplication::clipboard()->mimeData(), &enabled, item);
        menu->addAction(QIcon::fromTheme(QStringLiteral("edit-paste")), text, menu, [url] {
            auto *job = KIO::paste(QApplication::clipboard()->mimeData(), url);
            ActionLifetime::instance()->track(job);
        })->setEnabled(enabled);
    }
    // Several: KIO's batch dialog, a name and a number for each.
    menu->addAction(QIcon::fromTheme(QStringLiteral("edit-rename")), tr("Rename…"), menu, [items] {
        auto *dialog = new KIO::RenameFileDialog(items, nullptr);
        dialog->setAttribute(Qt::WA_DeleteOnClose);
        ActionLifetime::instance()->track(dialog);
        dialog->show();
    })->setEnabled(properties.supportsMoving());
    auto addDelete = [menu, urls, properties](const QString &label, bool permanent) {
        menu->addAction(QIcon::fromTheme(permanent ? QStringLiteral("edit-delete") : QStringLiteral("user-trash")),
            label, menu, [urls, permanent] {
                auto *handler = new KIO::WidgetsAskUserActionHandler;
                ActionLifetime::instance()->track(handler);
                QObject::connect(handler, &KIO::AskUserActionInterface::askUserDeleteResult, handler,
                    [handler, urls, permanent](bool allowed) {
                        if (allowed) {
                            KIO::Job *job;
                            if (permanent) job = KIO::del(urls);
                            else {
                                auto *trash = KIO::trash(urls);
                                KIO::FileUndoManager::self()->recordJob(KIO::FileUndoManager::Trash, urls, QUrl(QStringLiteral("trash:/")), trash);
                                job = trash;
                            }
                            ActionLifetime::instance()->track(job);
                        }
                        handler->deleteLater();
                    });
                handler->askUserDelete(urls, permanent ? KIO::AskUserActionInterface::Delete : KIO::AskUserActionInterface::Trash,
                    permanent ? KIO::AskUserActionInterface::ForceConfirmation : KIO::AskUserActionInterface::DefaultConfirmation);
            })->setEnabled(properties.supportsDeleting());
    };
    addDelete(tr("Move to Trash"), false);
    addDelete(tr("Delete Permanently…"), true);
    menu->addSeparator();
    actions->addActionsTo(menu, KFileItemActions::MenuActionSource::All, {},
        m_pinnable ? QStringList{serviceMenuAddToDock} : QStringList{});
    // Its dialog parent must not be the short-lived menu.
    auto *copyTo = new KFileCopyToMenu(nullptr);
    copyTo->setParent(menu);
    copyTo->setUrls(urls);
    copyTo->setReadOnly(!properties.supportsMoving());
    copyTo->setAutoErrorHandlingEnabled(true);
    copyTo->addActionsTo(menu);
    menu->addSeparator();
    menu->addAction(QIcon::fromTheme(QStringLiteral("document-properties")), tr("Properties…"), menu, [items] {
        // Several: KDE's dialog for a selection (their total size and the
        // permissions they share).
        auto *dialog = new KPropertiesDialog(items);
        dialog->setAttribute(Qt::WA_DeleteOnClose);
        ActionLifetime::instance()->track(dialog);
        dialog->show();
    });
    // Native menus get their own Qt/KDE surface and shadow contract. They never
    // inherit the stack's alpha-masked blur region or uniform surface multiplier.
    menu->winId();
    menu->windowHandle()->setTransientParent(anchor->window());
    emit interactingChanged();
    menu->popup(anchor->mapToGlobal(point).toPoint());
}

bool FileActions::eventFilter(QObject *watched, QEvent *event) {
    // A disabled Add to Dock says why on hover. QMenu::setToolTipsVisible
    // would show every action's tooltip that KDE's menu code sets.
    if (event->type() == QEvent::ToolTip && watched == m_menu) {
        const auto *help = static_cast<QHelpEvent *>(event);
        const auto *action = m_menu->actionAt(help->pos());
        if (action && action->objectName() == QLatin1String("stackAddToDock"))
            QToolTip::showText(help->globalPos(), action->toolTip(), m_menu);
        else QToolTip::hideText();
        return true;
    }
    return QQuickItem::eventFilter(watched, event);
}

void FileActions::startDrag(const QUrl &url, const QString &iconName, const QUrl &preview) {
    if (m_closing || interacting() || !window() || !validTarget(url)) return;
    const qreal dpr = window()->devicePixelRatio();
    const auto pixmap = DragPixmap::single(iconName, preview, dpr);
    runDrag({url}, pixmap, QPoint(qRound(pixmap.width()/dpr/2), qRound(pixmap.height()/dpr/2)));
}

void FileActions::startItemsDrag(const QStringList &uris, const QStringList &icons, const QStringList &previews) {
    if (m_closing || interacting() || !window()) return;
    const auto urls = targets(uris);
    if (urls.size() != uris.size() || urls.isEmpty()) return;
    QList<QUrl> previewUrls;
    for (const auto &preview : previews) previewUrls << QUrl(preview);
    if (urls.size() == 1) { startDrag(urls.first(), icons.value(0), previewUrls.value(0)); return; }
    const qreal dpr = window()->devicePixelRatio();
    const auto pixmap = DragPixmap::grid(icons, previewUrls, dpr);
    // Dolphin's hot spot: the grid hangs below the pointer.
    runDrag(urls, pixmap, QPoint(qRound(pixmap.width()/dpr/2), 0));
}

void FileActions::runDrag(const QList<QUrl> &urls, const QPixmap &pixmap, const QPoint &hotSpot) {
    cancelLookup();
    auto *drag = new QDrag(window());
    auto *mime = new QMimeData;
    mime->setUrls(urls);
    drag->setMimeData(mime);
    drag->setPixmap(pixmap);
    drag->setHotSpot(hotSpot);
    m_dragging = true;
    emit interactingChanged();
    QPointer<FileActions> self(this);
    // Qt's native drag owns the Wayland data offer and runs until drop/cancel.
    // Keep its source window mapped and release outside-click interception first.
    // Wayland tells the source only whether a target accepted the drop, not
    // where the pointer was released.
    const auto action = drag->exec(Qt::CopyAction | Qt::MoveAction | Qt::LinkAction, Qt::CopyAction);
    drag->deleteLater();
    if (!self) return;
    m_dragging = false;
    emit interactingChanged();
    emit dragFinished(action != Qt::IgnoreAction);
    checkFinished();
}

void FileActions::dismissPopup() {
    cancelLookup();
    if (m_menu) m_menu->close();
}

void FileActions::finishPopup() {
    m_closing = true;
    dismissPopup();
    QMetaObject::invokeMethod(this, &FileActions::checkFinished, Qt::QueuedConnection);
}

void FileActions::checkFinished() {
    if (!m_closing || m_finished || interacting()) return;
    if (qobject_cast<QApplication *>(QCoreApplication::instance()) && ActionLifetime::instance()->busy()) return;
    m_finished = true;
    emit finished();
}
