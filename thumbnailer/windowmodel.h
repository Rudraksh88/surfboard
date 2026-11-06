// Row-stable window list for the popup: spec updates edit rows in place so
// QML delegates (and their PipeWire streams) survive title/state changes —
// tearing a delegate down restarts its stream.

#pragma once

#include <QAbstractListModel>
#include <QList>
#include <QString>

struct WindowRow
{
    QString uuid;
    QString title;
    QString appIcon; // icon for the placeholder (data: URI or theme name)
    bool minimized = false;
    bool active = false; // outline tracks the active window during scroll-cycle
    // Window buttons: the maximize button shows Restore while maximized, and
    // a button the window does not allow is drawn disabled. Defaults keep a
    // spec without these fields fully clickable.
    bool maximized = false;
    bool closeable = true;
    bool minimizable = true;
    bool maximizable = true;
    quint64 serial = 0; // authoritative PipeWire identity from protocol v6
    quint32 node = 0;   // compatibility fallback for compositors below v6
    bool failed = false; // stream_window failed -> permanent placeholder
};

class WindowModel : public QAbstractListModel
{
    Q_OBJECT
public:
    enum Role {
        UuidRole = Qt::UserRole + 1,
        TitleRole,
        AppIconRole,
        MinimizedRole,
        ActiveRole,
        SerialRole,
        NodeRole,
        FailedRole,
        MaximizedRole,
        CloseableRole,
        MinimizableRole,
        MaximizableRole,
    };

    using QAbstractListModel::QAbstractListModel;

    int rowCount(const QModelIndex &parent = QModelIndex()) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

    /// Replace the window set: rows are matched by uuid, updated in place,
    /// inserted or removed as needed, and reordered to the spec's order.
    /// Returns the uuids that are new (caller starts streams for them).
    QStringList sync(const QList<WindowRow> &next);

    void setStreamSerial(const QString &uuid, quint64 serial);
    void setStreamNode(const QString &uuid, quint32 node);
    void setStreamFailed(const QString &uuid);

private:
    int indexOf(const QString &uuid) const;
    QList<WindowRow> m_rows;
};
