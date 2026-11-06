#include "windowmodel.h"

int WindowModel::rowCount(const QModelIndex &parent) const
{
    return parent.isValid() ? 0 : static_cast<int>(m_rows.size());
}

QVariant WindowModel::data(const QModelIndex &index, int role) const
{
    if (!index.isValid() || index.row() < 0 || index.row() >= m_rows.size())
        return {};
    const WindowRow &r = m_rows.at(index.row());
    switch (role) {
    case UuidRole:
        return r.uuid;
    case TitleRole:
        return r.title;
    case AppIconRole:
        return r.appIcon;
    case MinimizedRole:
        return r.minimized;
    case ActiveRole:
        return r.active;
    case SerialRole:
        return QVariant::fromValue(r.serial);
    case NodeRole:
        return r.node;
    case FailedRole:
        return r.failed;
    case MaximizedRole:
        return r.maximized;
    case CloseableRole:
        return r.closeable;
    case MinimizableRole:
        return r.minimizable;
    case MaximizableRole:
        return r.maximizable;
    }
    return {};
}

QHash<int, QByteArray> WindowModel::roleNames() const
{
    return {
        {UuidRole, QByteArrayLiteral("uuid")},
        {TitleRole, QByteArrayLiteral("title")},
        {AppIconRole, QByteArrayLiteral("appIcon")},
        {MinimizedRole, QByteArrayLiteral("minimized")},
        {ActiveRole, QByteArrayLiteral("active")},
        {SerialRole, QByteArrayLiteral("serial")},
        {NodeRole, QByteArrayLiteral("node")},
        {FailedRole, QByteArrayLiteral("failed")},
        {MaximizedRole, QByteArrayLiteral("maximized")},
        {CloseableRole, QByteArrayLiteral("closeable")},
        {MinimizableRole, QByteArrayLiteral("minimizable")},
        {MaximizableRole, QByteArrayLiteral("maximizable")},
    };
}

int WindowModel::indexOf(const QString &uuid) const
{
    for (int i = 0; i < m_rows.size(); ++i) {
        if (m_rows.at(i).uuid == uuid)
            return i;
    }
    return -1;
}

QStringList WindowModel::sync(const QList<WindowRow> &next)
{
    QStringList added;

    // drop rows that vanished
    for (int i = static_cast<int>(m_rows.size()) - 1; i >= 0; --i) {
        const auto match = [this, i](const WindowRow &n) { return n.uuid == m_rows.at(i).uuid; };
        if (std::none_of(next.cbegin(), next.cend(), match)) {
            beginRemoveRows({}, i, i);
            m_rows.removeAt(i);
            endRemoveRows();
        }
    }

    // insert new / update existing, walking into spec order
    for (int target = 0; target < next.size(); ++target) {
        const WindowRow &n = next.at(target);
        int cur = indexOf(n.uuid);
        if (cur < 0) {
            WindowRow fresh = n; // serial/node/failed start at defaults
            beginInsertRows({}, target, target);
            m_rows.insert(target, fresh);
            endInsertRows();
            added << n.uuid;
            continue;
        }
        if (cur != target) {
            beginMoveRows({}, cur, cur, {}, target > cur ? target + 1 : target);
            m_rows.move(cur, target);
            endMoveRows();
        }
        WindowRow &row = m_rows[target];
        if (row.title != n.title || row.minimized != n.minimized || row.active != n.active
            || row.appIcon != n.appIcon || row.maximized != n.maximized
            || row.closeable != n.closeable || row.minimizable != n.minimizable
            || row.maximizable != n.maximizable) {
            row.title = n.title;
            row.minimized = n.minimized;
            row.active = n.active;
            row.appIcon = n.appIcon;
            row.maximized = n.maximized;
            row.closeable = n.closeable;
            row.minimizable = n.minimizable;
            row.maximizable = n.maximizable;
            const QModelIndex idx = index(target);
            Q_EMIT dataChanged(idx, idx,
                               {TitleRole, MinimizedRole, ActiveRole, AppIconRole, MaximizedRole,
                                CloseableRole, MinimizableRole, MaximizableRole});
        }
    }
    return added;
}

void WindowModel::setStreamSerial(const QString &uuid, quint64 serial)
{
    const int i = indexOf(uuid);
    if (i < 0)
        return;
    m_rows[i].serial = serial;
    m_rows[i].failed = false;
    const QModelIndex idx = index(i);
    Q_EMIT dataChanged(idx, idx, {SerialRole, FailedRole});
}

void WindowModel::setStreamNode(const QString &uuid, quint32 node)
{
    const int i = indexOf(uuid);
    if (i < 0)
        return;
    m_rows[i].node = node;
    m_rows[i].failed = false;
    const QModelIndex idx = index(i);
    Q_EMIT dataChanged(idx, idx, {NodeRole, FailedRole});
}

void WindowModel::setStreamFailed(const QString &uuid)
{
    const int i = indexOf(uuid);
    if (i < 0)
        return;
    m_rows[i].failed = true;
    const QModelIndex idx = index(i);
    Q_EMIT dataChanged(idx, idx, {FailedRole});
}
