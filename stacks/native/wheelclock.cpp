#include "wheelclock.h"

#include <QCoreApplication>
#include <QWheelEvent>

// An application filter sees each event before the window delivers it to the
// item handlers, so `time` is the current event's when a handler reads it.
WheelClock::WheelClock(QObject *parent) : QObject(parent) {
    m_monotonic.start();
    if (QCoreApplication *app = QCoreApplication::instance()) app->installEventFilter(this);
}

double WheelClock::now() const {
    return (monotonicMs() - (m_synced ? m_offset : 0)) / 1000.0;
}

bool WheelClock::eventFilter(QObject *watched, QEvent *event) {
    if (event->type() == QEvent::Wheel) {
        const ulong stamp = static_cast<QWheelEvent *>(event)->timestamp();
        if (stamp == 0) {
            m_time = now();
        } else {
            // The least delay is the truest offset; a jump of a second either
            // way (the 32-bit millisecond clock wrapping, a new clock) resyncs.
            const double offset = monotonicMs() - double(stamp);
            if (!m_synced || offset < m_offset || offset - m_offset > 1000) m_offset = offset;
            m_synced = true;
            m_time = stamp / 1000.0;
        }
    }
    return QObject::eventFilter(watched, event);
}
