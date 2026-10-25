#pragma once
#include <KService>
#include <KServiceAction>
#include <QQuickItem>
#include <QPointer>
#include <QUrl>
#include <QtQml/qqmlregistration.h>

class ItemLookup;
class KFileItemList;
class QMenu;

class FileActions : public QQuickItem {
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(bool interacting READ interacting NOTIFY interactingChanged)
    Q_PROPERTY(bool dragging READ dragging NOTIFY interactingChanged)
    // Whether menus offer Add to Dock (only a dock-hosted stack).
    Q_PROPERTY(bool pinnable MEMBER m_pinnable NOTIFY pinnableChanged)
public:
    explicit FileActions(QQuickItem *parent = nullptr);
    ~FileActions() override;
    bool interacting() const;
    bool dragging() const { return m_dragging; }
    Q_INVOKABLE void showMenu(QQuickItem *anchor, const QUrl &url, const QPointF &point);
    Q_INVOKABLE void open(const QUrl &url);
    Q_INVOKABLE void startDrag(const QUrl &url, const QString &iconName, const QUrl &preview = {});
    // Several items, the Grid's selection, as encoded URIs in its order (each
    // with its icon and cached preview for a drag). Every one must be a valid
    // target, or nothing happens. Opening more than five asks first.
    Q_INVOKABLE void showItemsMenu(QQuickItem *anchor, const QStringList &uris, const QPointF &point);
    Q_INVOKABLE void openItems(const QStringList &uris);
    Q_INVOKABLE void startItemsDrag(const QStringList &uris, const QStringList &icons, const QStringList &previews);
    Q_INVOKABLE void dismissPopup();
    Q_INVOKABLE void finishPopup();
    // The application a desktop entry file launches when opened, or null when
    // it opens like any file (links, other types, no command, any other file).
    static KService::Ptr applicationFor(const QString &path);
    // Its Desktop Actions as KDE lists them: with a command, not NoDisplay,
    // no separators, each name once.
    static QList<KServiceAction> launcherActions(const KService::Ptr &service);
    // Whether the dock can pin it: the dock pins apps by desktop id, so the
    // file must be named as an installed app is (src/pinning.rs).
    static bool installedLauncher(const QString &path);
    // The program a launcher's TryExec names when it is not found, as
    // KDesktopFile::tryExec checks; empty when the app is installed or the
    // file is not an application launcher.
    static QString missingProgram(const QString &path);
signals:
    void interactingChanged();
    void pinnableChanged();
    void actionAccepted();
    // Add to Dock on launchers and folders: their encoded file URIs, for the
    // host to pin.
    void pinRequested(const QStringList &uris);
    // accepted: a target took the drop; false when it was cancelled or refused.
    void dragFinished(bool accepted);
    void finished();
    // For a notification through the dock: what failed, and KIO's reason.
    void failed(const QString &summary, const QString &message);
    // A launcher's app started, with its processes, for the dock to watch.
    void launched(const QString &name, const QVariantList &pids);
protected:
    bool eventFilter(QObject *watched, QEvent *event) override;
private:
    // A click on a launcher whose app is not installed explains instead.
    bool explainMissing(const QUrl &url);
    void showMenuFor(QQuickItem *anchor, const QList<QUrl> &urls, const QPointF &point);
    void buildMenu(QQuickItem *anchor, const KFileItemList &items, const QPointF &point);
    void openSelection(const QList<QUrl> &urls);
    void openUrls(const QList<QUrl> &urls);
    void runDrag(const QList<QUrl> &urls, const QPixmap &pixmap, const QPoint &hotSpot);
    void checkFinished();
    void cancelLookup();
    bool validTarget(const QUrl &url) const;
    QList<QUrl> targets(const QStringList &uris) const;
    QPointer<ItemLookup> m_lookup;
    QPointer<QMenu> m_menu;
    quint64 m_revision = 0;
    bool m_dragging = false;
    bool m_pinnable = false;
    bool m_closing = false;
    bool m_finished = false;
};
