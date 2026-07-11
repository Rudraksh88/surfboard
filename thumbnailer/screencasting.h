// Minimal client for KWin's zkde_screencast_unstable_v1 (the KPipeWire package
// ships only the PipeWire consumers, not this Wayland-side requester). One
// Screencasting extension per process; one ScreencastStream per window feed.
//
// KWin only offers the global to clients whose installed .desktop declares it
// via X-KDE-Wayland-Interfaces (scripts/install-desktop.sh); when it is absent
// the extension simply never activates.

#pragma once

#include <QObject>
#include <QWaylandClientExtension>

#include "qwayland-zkde-screencast-unstable-v1.h"

class ScreencastStream : public QObject, public QtWayland::zkde_screencast_stream_unstable_v1
{
    Q_OBJECT
public:
    explicit ScreencastStream(struct ::zkde_screencast_stream_unstable_v1 *obj,
                              QObject *parent = nullptr);
    ~ScreencastStream() override;

Q_SIGNALS:
    /// PipeWire node id (prone to reuse; prefer objectSerial when present).
    void created(quint32 node);
    /// 64-bit PipeWire object serial (v6; sent before `created`).
    void serial(quint64 objectSerial);
    void failed(const QString &error);
    void closed();

protected:
    void zkde_screencast_stream_unstable_v1_created(uint32_t node) override;
    void zkde_screencast_stream_unstable_v1_serial(uint32_t hi, uint32_t lo) override;
    void zkde_screencast_stream_unstable_v1_failed(const QString &error) override;
    void zkde_screencast_stream_unstable_v1_closed() override;
};

class Screencasting : public QWaylandClientExtensionTemplate<Screencasting>,
                      public QtWayland::zkde_screencast_unstable_v1
{
    Q_OBJECT
public:
    explicit Screencasting(QObject *parent = nullptr);

    /// Requests a feed for a plasma window-management uuid. The stream reports
    /// back via its signals: `failed` is immediate for unknown uuids, `created`
    /// arrives ~100ms later (async in KWin). Caller owns the stream.
    ScreencastStream *streamWindow(const QString &windowUuid, QObject *parent = nullptr);
};
