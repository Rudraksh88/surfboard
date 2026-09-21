#include "framecompletion.h"
#include <QQuickWindow>

FrameCompletion::FrameCompletion(QQuickItem *parent) : QQuickItem(parent) {
    connect(this, &QQuickItem::windowChanged, this, &FrameCompletion::attachWindow);
    if (window()) attachWindow(window());
}

void FrameCompletion::arm() {
    m_requested.store(++m_revision);
    if (window()) window()->update();
}

void FrameCompletion::cancel() {
    ++m_revision;
    m_requested.store(0);
}

void FrameCompletion::attachWindow(QQuickWindow *window) {
    disconnect(m_syncConnection);
    disconnect(m_endConnection);
    cancel();
    if (!window) return;

    // A frame already rendering when arm() runs must not satisfy the request.
    // Synchronization blocks the GUI thread, so this ticket identifies a frame
    // that includes the terminal QML state and Quickshell's polished blur region.
    m_syncConnection = connect(window, &QQuickWindow::afterSynchronizing, this, [this] {
        m_synchronized = m_requested.load();
    }, Qt::DirectConnection);
    m_endConnection = connect(window, &QQuickWindow::afterFrameEnd, this, [this] {
        const auto revision = m_synchronized;
        if (!revision || revision == m_queued) return;
        m_queued = revision;
        // In the Wayland render loop this follows Qt's buffer commit. Deliver to
        // QML on the GUI thread; cancellation/rearming invalidates queued signals.
        QMetaObject::invokeMethod(this, [this, revision] {
            if (m_requested.load() != revision || m_revision != revision) return;
            m_requested.store(0);
            emit submitted();
        }, Qt::QueuedConnection);
    }, Qt::DirectConnection);
}
