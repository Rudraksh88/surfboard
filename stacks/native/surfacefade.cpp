#include "surfacefade.h"
#include <QGuiApplication>
#include <QPlatformSurfaceEvent>
#include <QQuickWindow>
#include <QVariant>
#include <QtWaylandClient/QWaylandClientExtensionTemplate>
#include <qpa/qplatformnativeinterface.h>
#include "qwayland-alpha-modifier-v1.h"
#include <wayland-client.h>
#include <unistd.h>
#include <algorithm>
#include <cmath>
#include <limits>

// Protocol requests are safe only from the process that made the objects and
// while its connection lives. A forked copy of the helper once tore itself
// down and crashed destroying the alpha-modifier global: a child shares the
// parent's Wayland socket, so its requests would land on the parent's
// connection. Without a live connection the process is exiting anyway.
static bool connectionUsable(pid_t owner) {
    if (getpid() != owner) return false;
    auto *native = QGuiApplication::platformNativeInterface();
    auto *display = native ? static_cast<wl_display *>(native->nativeResourceForIntegration("wl_display")) : nullptr;
    return display && wl_display_get_error(display) == 0;
}

class AlphaManager : public QWaylandClientExtensionTemplate<AlphaManager>,
                     public QtWayland::wp_alpha_modifier_v1 {
public:
    AlphaManager() : QWaylandClientExtensionTemplate(1), owner(getpid()) { initialize(); }
    ~AlphaManager() override { if (isInitialized() && connectionUsable(owner)) destroy(); }
    const pid_t owner;
};

SurfaceFade::SurfaceFade(QQuickItem *parent) : QQuickItem(parent) {
    if (QGuiApplication::platformName() == QStringLiteral("wayland")) {
        m_manager = std::make_unique<AlphaManager>();
        connect(m_manager.get(), &QWaylandClientExtension::activeChanged, this, [this] {
            emit availableChanged();
            if (m_window) m_window->update();
        });
    }
    connect(this, &QQuickItem::windowChanged, this, &SurfaceFade::attachWindow);
    if (window()) attachWindow(window());
}

SurfaceFade::~SurfaceFade() {
    disconnect(m_syncConnection);
    release();
}

bool SurfaceFade::available() const { return m_manager && m_manager->isActive(); }

void SurfaceFade::setMultiplier(qreal value) {
    value = std::isfinite(value) ? std::clamp(value, qreal(0), qreal(1)) : 0;
    if (m_multiplier == value) return;
    m_multiplier = value;
    emit multiplierChanged();
    if (m_window) m_window->update();
}

void SurfaceFade::attachWindow(QQuickWindow *window) {
    disconnect(m_syncConnection);
    if (m_window) m_window->removeEventFilter(this);
    release();
    m_window = window;
    if (!window) return;
    window->installEventFilter(this);
    m_syncConnection = connect(window, &QQuickWindow::beforeSynchronizing,
        this, &SurfaceFade::stage, Qt::DirectConnection);
}

void SurfaceFade::stage() {
    // The GUI is blocked during sync: the QML multiplier and this commit's
    // geometry belong to the same animation step. No independent commit/clock.
    if (!available() || !m_window) return;
    if (!m_surface) {
        auto *surface = static_cast<wl_surface *>(QGuiApplication::platformNativeInterface()
            ->nativeResourceForWindow("surface", m_window));
        if (!surface) return;
        // Quickshell may preserve its native window across a live QML reload.
        // Retire the previous owner before attaching another protocol object.
        auto *old = qobject_cast<SurfaceFade *>(m_window->property("surfboardStackFadeOwner").value<QObject *>());
        if (old && old != this) old->release();
        m_window->setProperty("surfboardStackFadeOwner", QVariant::fromValue<QObject *>(this));
        m_surface = m_manager->get_surface(surface);
    }
    if (m_sent == m_multiplier) return;
    const auto factor = static_cast<uint32_t>(std::llround(
        m_multiplier * std::numeric_limits<uint32_t>::max()));
    wp_alpha_modifier_surface_v1_set_multiplier(m_surface, factor);
    m_sent = m_multiplier;
}

void SurfaceFade::release() {
    if (m_surface) {
        if (connectionUsable(m_manager->owner)) wp_alpha_modifier_surface_v1_destroy(m_surface);
        m_surface = nullptr;
    }
    m_sent = -1;
    if (m_window && m_window->property("surfboardStackFadeOwner").value<QObject *>() == this)
        m_window->setProperty("surfboardStackFadeOwner", QVariant());
}

bool SurfaceFade::eventFilter(QObject *watched, QEvent *event) {
    if (event->type() == QEvent::PlatformSurface &&
        static_cast<QPlatformSurfaceEvent *>(event)->surfaceEventType() ==
            QPlatformSurfaceEvent::SurfaceAboutToBeDestroyed)
        release(); // protocol object must be destroyed before wl_surface
    return QQuickItem::eventFilter(watched, event);
}
