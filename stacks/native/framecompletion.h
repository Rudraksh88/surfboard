#pragma once

#include <QQuickItem>
#include <QtQml/qqmlregistration.h>
#include <atomic>

// A one-shot completion for the next frame that synchronizes after arm().
// Qt owns rendering/Wayland commits; this item only observes their ordering.
class FrameCompletion : public QQuickItem {
    Q_OBJECT
    QML_ELEMENT
public:
    explicit FrameCompletion(QQuickItem *parent = nullptr);
    Q_INVOKABLE void arm();
    Q_INVOKABLE void cancel();

signals:
    void submitted();

private:
    void attachWindow(QQuickWindow *window);
    std::atomic<quint64> m_requested{0};
    quint64 m_revision = 0;             // GUI thread only
    quint64 m_synchronized = 0;         // render thread only
    quint64 m_queued = 0;               // render thread only
    QMetaObject::Connection m_syncConnection;
    QMetaObject::Connection m_endConnection;
};
