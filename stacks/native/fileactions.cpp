#include "fileactions.h"
#include "actionlifetime.h"
#include <KDesktopFile>
#include <KFileItem>
#include <KFileItemActions>
#include <KFileItemListProperties>
#include <KFileCopyToMenu>
#include <KPropertiesDialog>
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
#include <KIO/StatJob>
#include <KIO/WidgetsAskUserActionHandler>
#include <QApplication>
#include <QClipboard>
#include <QDir>
#include <QDrag>
#include <QFileInfo>
#include <QIcon>
#include <QImageReader>
#include <QMenu>
#include <QMimeData>
#include <QMimeDatabase>
#include <QQuickWindow>

namespace {
void launchUrl(const QUrl &url) {
    if (const auto service = url.isLocalFile() ? FileActions::applicationFor(url.toLocalFile()) : KService::Ptr()) {
        // KIO's launcher, as Dolphin's OpenUrlJob ends in: its trust check
        // (outside the application folders, a launcher without the executable
        // bit asks first), a systemd unit of its own and an activation token
        // from the focused stack window.
        auto *job = new KIO::ApplicationLauncherJob(service);
        job->setUiDelegate(KIO::createDefaultJobUiDelegate(KJobUiDelegate::AutoHandlingEnabled, nullptr));
        job->start();
        return;
    }
    auto *job = new KIO::OpenUrlJob(url);
    job->setUiDelegate(KIO::createDefaultJobUiDelegate(KJobUiDelegate::AutoHandlingEnabled, nullptr));
    job->start();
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
    launchUrl(url);
    emit actionAccepted();
}

void FileActions::cancelLookup() {
    ++m_revision;
    if (m_lookup) m_lookup->kill(KJob::Quietly);
    m_lookup = nullptr;
}

void FileActions::showMenu(QQuickItem *anchor, const QUrl &url, const QPointF &point) {
    if (m_closing || interacting() || !anchor || !anchor->window() || !validTarget(url)) return;
    if (!qobject_cast<QApplication *>(QCoreApplication::instance())) {
        emit failed(tr("Native file actions require QApplication."));
        return;
    }
    cancelLookup();
    const auto revision = m_revision;
    // Stat one captured URL asynchronously; never scan the folder to build a menu.
    auto *job = KIO::stat(url, KIO::StatJob::SourceSide,
        KIO::StatDefaultDetails | KIO::StatMimeType, KIO::HideProgressInfo);
    m_lookup = job;
    QPointer<QQuickItem> target(anchor);
    connect(job, &KJob::result, this, [this, job, revision, target, url, point] {
        if (m_closing || revision != m_revision || !target || !target->window()) return;
        m_lookup = nullptr;
        if (job->error()) { emit failed(job->errorString()); return; }
        buildMenu(target, KFileItem(job->statResult(), url), point);
    });
}

void FileActions::buildMenu(QQuickItem *anchor, const KFileItem &item, const QPointF &point) {
    const QUrl url = item.url();
    const KFileItemList items{item};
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
    connect(menu, &QMenu::triggered, this, &FileActions::actionAccepted);
    auto *actions = new KFileItemActions(menu);
    actions->setItemListProperties(properties);
    connect(actions, &KFileItemActions::error, this, &FileActions::failed);
    menu->addAction(QIcon::fromTheme(QStringLiteral("document-open")), tr("Open"), menu, [url] {
        launchUrl(url);
    });
    actions->insertOpenWithActionsTo(nullptr, menu, {});
    menu->addSeparator();
    auto clipboardAction = [menu, url](const QString &label, const QString &icon, bool cut) {
        return menu->addAction(QIcon::fromTheme(icon), label, menu, [url, cut] {
            auto *mime = new QMimeData;
            mime->setUrls({url});
            KIO::setClipboardDataCut(mime, cut);
            QApplication::clipboard()->setMimeData(mime);
            ActionLifetime::instance()->keepClipboard();
        });
    };
    clipboardAction(tr("Cut"), QStringLiteral("edit-cut"), true)->setEnabled(properties.supportsMoving());
    clipboardAction(tr("Copy"), QStringLiteral("edit-copy"), false)->setEnabled(properties.supportsReading());
    if (item.isDir()) {
        bool enabled = false;
        const auto text = KIO::pasteActionText(QApplication::clipboard()->mimeData(), &enabled, item);
        menu->addAction(QIcon::fromTheme(QStringLiteral("edit-paste")), text, menu, [url] {
            auto *job = KIO::paste(QApplication::clipboard()->mimeData(), url);
            ActionLifetime::instance()->track(job);
        })->setEnabled(enabled);
    }
    menu->addAction(QIcon::fromTheme(QStringLiteral("edit-rename")), tr("Rename…"), menu, [items] {
        auto *dialog = new KIO::RenameFileDialog(items, nullptr);
        dialog->setAttribute(Qt::WA_DeleteOnClose);
        ActionLifetime::instance()->track(dialog);
        dialog->show();
    })->setEnabled(properties.supportsMoving());
    auto addDelete = [menu, url, properties](const QString &label, bool permanent) {
        menu->addAction(QIcon::fromTheme(permanent ? QStringLiteral("edit-delete") : QStringLiteral("user-trash")),
            label, menu, [url, permanent] {
                auto *handler = new KIO::WidgetsAskUserActionHandler;
                ActionLifetime::instance()->track(handler);
                QObject::connect(handler, &KIO::AskUserActionInterface::askUserDeleteResult, handler,
                    [handler, url, permanent](bool allowed) {
                        if (allowed) {
                            KIO::Job *job;
                            if (permanent) job = KIO::del({url});
                            else {
                                auto *trash = KIO::trash({url});
                                KIO::FileUndoManager::self()->recordJob(KIO::FileUndoManager::Trash, {url}, QUrl(QStringLiteral("trash:/")), trash);
                                job = trash;
                            }
                            ActionLifetime::instance()->track(job);
                        }
                        handler->deleteLater();
                    });
                handler->askUserDelete({url}, permanent ? KIO::AskUserActionInterface::Delete : KIO::AskUserActionInterface::Trash,
                    permanent ? KIO::AskUserActionInterface::ForceConfirmation : KIO::AskUserActionInterface::DefaultConfirmation);
            })->setEnabled(properties.supportsDeleting());
    };
    addDelete(tr("Move to Trash"), false);
    addDelete(tr("Delete Permanently…"), true);
    menu->addSeparator();
    actions->addActionsTo(menu);
    // Its dialog parent must not be the short-lived menu.
    auto *copyTo = new KFileCopyToMenu(nullptr);
    copyTo->setParent(menu);
    copyTo->setUrls({url});
    copyTo->setReadOnly(!properties.supportsMoving());
    copyTo->setAutoErrorHandlingEnabled(true);
    copyTo->addActionsTo(menu);
    menu->addSeparator();
    menu->addAction(QIcon::fromTheme(QStringLiteral("document-properties")), tr("Properties…"), menu, [item] {
        auto *dialog = new KPropertiesDialog(item);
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

void FileActions::startDrag(const QUrl &url, const QString &iconName, const QUrl &preview) {
    if (m_closing || interacting() || !window() || !validTarget(url)) return;
    cancelLookup();
    auto *drag = new QDrag(window());
    auto *mime = new QMimeData;
    mime->setUrls({url});
    drag->setMimeData(mime);
    const qreal dpr = window()->devicePixelRatio();
    const QSize size(qRound(64*dpr), qRound(64*dpr));
    QPixmap pixmap;
    if (preview.isLocalFile()) {
        // Only decode the small cached preview, never the original file here.
        QImageReader reader(preview.toLocalFile());
        const auto dimensions = reader.size();
        if (dimensions.isValid() && dimensions.width() <= 256 && dimensions.height() <= 256)
            pixmap = QPixmap::fromImage(reader.read());
    }
    if (pixmap.isNull()) {
        // A launcher's own icon may be a path; a missing one reads as a program.
        auto icon = QDir::isAbsolutePath(iconName) ? QIcon(iconName) : QIcon::fromTheme(iconName);
        if (icon.isNull()) icon = QIcon::fromTheme(QStringLiteral("application-x-executable"));
        pixmap = icon.pixmap(size);
    }
    else pixmap = pixmap.scaled(size, Qt::KeepAspectRatio, Qt::SmoothTransformation);
    pixmap.setDevicePixelRatio(dpr);
    drag->setPixmap(pixmap);
    drag->setHotSpot(QPoint(qRound(pixmap.width()/dpr/2), qRound(pixmap.height()/dpr/2)));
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
