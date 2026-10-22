#pragma once
#include <KService>
#include <QQuickItem>
#include <QPointer>
#include <QUrl>
#include <QtQml/qqmlregistration.h>

class KJob;
class KFileItem;
class QMenu;

class FileActions : public QQuickItem {
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(bool interacting READ interacting NOTIFY interactingChanged)
    Q_PROPERTY(bool dragging READ dragging NOTIFY interactingChanged)
public:
    explicit FileActions(QQuickItem *parent = nullptr);
    ~FileActions() override;
    bool interacting() const;
    bool dragging() const { return m_dragging; }
    Q_INVOKABLE void showMenu(QQuickItem *anchor, const QUrl &url, const QPointF &point);
    Q_INVOKABLE void open(const QUrl &url);
    Q_INVOKABLE void startDrag(const QUrl &url, const QString &iconName, const QUrl &preview = {});
    Q_INVOKABLE void dismissPopup();
    Q_INVOKABLE void finishPopup();
    // The application a desktop entry file launches when opened, or null when
    // it opens like any file (links, other types, no command, any other file).
    static KService::Ptr applicationFor(const QString &path);
signals:
    void interactingChanged();
    void actionAccepted();
    // accepted: a target took the drop; false when it was cancelled or refused.
    void dragFinished(bool accepted);
    void finished();
    void failed(const QString &message);
private:
    void buildMenu(QQuickItem *anchor, const KFileItem &item, const QPointF &point);
    void checkFinished();
    void cancelLookup();
    bool validTarget(const QUrl &url) const;
    QPointer<KJob> m_lookup;
    QPointer<QMenu> m_menu;
    quint64 m_revision = 0;
    bool m_dragging = false;
    bool m_closing = false;
    bool m_finished = false;
};
