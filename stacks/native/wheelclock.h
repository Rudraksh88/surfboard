#pragma once
#include <QElapsedTimer>
#include <QObject>
#include <QtQml/qqmlregistration.h>

// Wheel events' own times, and the current time on the same clock, for
// MomentumFlickable. QML's WheelEvent has no timestamp, and a touchpad sends
// 125 events a second that a busy GUI thread handles in bursts and that land
// unevenly in 120 Hz frames: the scroll draws the fingers' path between their
// events' times, a little in the past, so it needs both.
//
// `time`: the event now being delivered (seconds on the event clock: Wayland's
// milliseconds from an arbitrary point). now(): the current time on that
// clock, from the monotonic clock and the smallest delivery delay seen. Events
// without a timestamp (some synthetic ones) count as made now.
class WheelClock : public QObject {
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(double time READ time)
public:
    explicit WheelClock(QObject *parent = nullptr);
    double time() const { return m_time; }
    Q_INVOKABLE double now() const;

protected:
    bool eventFilter(QObject *watched, QEvent *event) override;

private:
    double monotonicMs() const { return m_monotonic.nsecsElapsed() / 1e6; }
    QElapsedTimer m_monotonic;
    // Monotonic minus event time (ms), the least seen: delivery with no delay.
    double m_offset = 0;
    bool m_synced = false;
    double m_time = 0;
};
