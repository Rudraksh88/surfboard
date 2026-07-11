#include "screencasting.h"

ScreencastStream::ScreencastStream(struct ::zkde_screencast_stream_unstable_v1 *obj,
                                   QObject *parent)
    : QObject(parent)
    , QtWayland::zkde_screencast_stream_unstable_v1(obj)
{
}

ScreencastStream::~ScreencastStream()
{
    if (object())
        close(); // destructor request: tells KWin we are done with the feed
}

void ScreencastStream::zkde_screencast_stream_unstable_v1_created(uint32_t node)
{
    Q_EMIT created(node);
}

void ScreencastStream::zkde_screencast_stream_unstable_v1_serial(uint32_t hi, uint32_t lo)
{
    Q_EMIT serial((static_cast<quint64>(hi) << 32) | lo);
}

void ScreencastStream::zkde_screencast_stream_unstable_v1_failed(const QString &error)
{
    Q_EMIT failed(error);
}

void ScreencastStream::zkde_screencast_stream_unstable_v1_closed()
{
    Q_EMIT closed();
}

Screencasting::Screencasting(QObject *parent)
    : QWaylandClientExtensionTemplate<Screencasting>(6 /* protocol version cap */)
{
    setParent(parent);
    initialize(); // bind now if the compositor offers the global
}

ScreencastStream *Screencasting::streamWindow(const QString &windowUuid, QObject *parent)
{
    // pointer mode 1 = hidden: thumbnails never want a cursor baked in
    return new ScreencastStream(stream_window(windowUuid, 1), parent);
}
