#include "windowshadow.h"

#include <KWindowShadow>
#include <QEvent>
#include <QtMath>

struct WindowShadow::Frame {
    KWindowShadowTile::Ptr topLeft, top, topRight, right, bottomRight, bottom, bottomLeft, left;
    QMargins padding;
    bool none = true;
};

namespace {

KWindowShadowTile::Ptr tile(const QImage &image)
{
    auto t = KWindowShadowTile::Ptr::create();
    t->setImage(image);
    return t;
}

}

WindowShadow::WindowShadow(QObject *parent)
    : QObject(parent)
{
    // The decoration's switch: linear, over its animation's duration; it
    // shows the frame nearest its progress, of TransitionFrames + 1.
    m_animation.setStartValue(0.0);
    m_animation.setEndValue(1.0);
    m_animation.setEasingCurve(QEasingCurve::Linear);
    connect(&m_animation, &QVariantAnimation::valueChanged, this, [this](const QVariant &value) {
        m_progress = value.toReal();
        Q_EMIT progressChanged();
        showFrame(qRound(m_progress * ShadowRecipe::TransitionFrames));
    });
}

WindowShadow::~WindowShadow() = default;

void WindowShadow::componentComplete()
{
    m_complete = true;
    m_settings = ShadowRecipe::readSettings();
    m_animation.setDuration(m_settings.durationMs);
    m_progress = !m_settings.specificInactive || !m_window || m_window->isActive() ? 1 : 0;
    apply();
}

void WindowShadow::setWindow(QWindow *window)
{
    if (m_window == window)
        return;
    if (m_window)
        disconnect(m_window, nullptr, this, nullptr);
    if (m_shadow)
        m_shadow->destroy();
    m_shadow.reset();
    if (m_window)
        m_window->removeEventFilter(this);
    m_window = window;
    const int grid = m_window ? ShadowRecipe::gridFor(m_window->devicePixelRatio()) : 1;
    if (grid != m_grid) {
        m_grid = grid;
        m_resting[0].reset();
        m_resting[1].reset();
        m_current.reset();
    }
    if (m_window) {
        connect(m_window, &QWindow::activeChanged, this, &WindowShadow::activeChanged);
        // The tiles land on the device pixels of the window's scale.
        connect(m_window, &QWindow::screenChanged, this, &WindowShadow::scaleChanged);
        m_window->installEventFilter(this);
        // A shadow asked for before the window had a surface takes it now.
        connect(m_window, &QWindow::visibleChanged, this, [this] {
            if (m_window && m_window->isVisible() && (!m_shadow || !m_shadow->isCreated()))
                apply();
        });
    }
    Q_EMIT windowChanged();
    if (m_complete) {
        m_progress = !m_settings.specificInactive || !m_window || m_window->isActive() ? 1 : 0;
        apply();
    }
}

void WindowShadow::setRadius(qreal radius)
{
    if (qFuzzyCompare(m_radius, radius))
        return;
    m_radius = radius;
    Q_EMIT radiusChanged();
    invalidate();
}

void WindowShadow::setCornerK(qreal k)
{
    if (qFuzzyCompare(m_k, k))
        return;
    m_k = k;
    Q_EMIT cornerKChanged();
    invalidate();
}

void WindowShadow::setEnabled(bool enabled)
{
    if (m_enabled == enabled)
        return;
    m_enabled = enabled;
    Q_EMIT enabledChanged();
    apply();
}

bool WindowShadow::eventFilter(QObject *watched, QEvent *event)
{
    if (watched == m_window && event->type() == QEvent::DevicePixelRatioChange)
        scaleChanged();
    return QObject::eventFilter(watched, event);
}

void WindowShadow::scaleChanged()
{
    const int grid = m_window ? ShadowRecipe::gridFor(m_window->devicePixelRatio()) : 1;
    if (grid == m_grid)
        return;
    m_grid = grid;
    invalidate();
}

void WindowShadow::invalidate()
{
    m_resting[0].reset();
    m_resting[1].reset();
    m_current.reset();
    m_shown = -1;
    apply();
}

void WindowShadow::activeChanged()
{
    if (!m_window || !m_settings.specificInactive)
        return;
    const bool active = m_window->isActive();
    if (!m_settings.animations || m_settings.durationMs <= 0) {
        m_animation.stop();
        m_progress = active ? 1 : 0;
        Q_EMIT progressChanged();
        showFrame(active ? ShadowRecipe::TransitionFrames : 0);
        return;
    }
    // As the decoration: the running switch turns round where it is.
    m_animation.setDirection(active ? QAbstractAnimation::Forward : QAbstractAnimation::Backward);
    if (m_animation.state() != QAbstractAnimation::Running)
        m_animation.start();
}

std::shared_ptr<WindowShadow::Frame> WindowShadow::frame(int index)
{
    const int last = ShadowRecipe::TransitionFrames;
    const bool resting = index == 0 || index == last;
    if (resting && m_resting[index == last ? 1 : 0])
        return m_resting[index == last ? 1 : 0];

    QColor color;
    qreal strength = 1;
    const ShadowRecipe::Params params = ShadowRecipe::paramsAt(m_settings, qreal(index) / last, &color, &strength);
    const ShadowRecipe::Texture texture = ShadowRecipe::render(params, color, strength, m_radius, m_k, m_grid);
    auto made = std::make_shared<Frame>();
    if (!texture.image.isNull()) {
        const ShadowRecipe::Tiles tiles = ShadowRecipe::split(texture.image, texture.centre);
        made->topLeft = tile(tiles.topLeft);
        made->top = tile(tiles.top);
        made->topRight = tile(tiles.topRight);
        made->right = tile(tiles.right);
        made->bottomRight = tile(tiles.bottomRight);
        made->bottom = tile(tiles.bottom);
        made->bottomLeft = tile(tiles.bottomLeft);
        made->left = tile(tiles.left);
        made->padding = texture.padding;
        made->none = false;
    }
    if (resting)
        m_resting[index == last ? 1 : 0] = made;
    return made;
}

void WindowShadow::showFrame(int index)
{
    if (index == m_shown && m_shadow && m_shadow->isCreated())
        return;
    m_shown = index;
    m_current = frame(index);
    if (!m_shadow) {
        m_shadow = std::make_unique<KWindowShadow>();
        m_shadow->setWindow(m_window);
    }
    // KWindowShadow takes new tiles only while destroyed; both requests apply
    // with the window's next commit, so no frame goes without a shadow.
    m_shadow->destroy();
    if (m_current->none)
        return;
    m_shadow->setTopLeftTile(m_current->topLeft);
    m_shadow->setTopTile(m_current->top);
    m_shadow->setTopRightTile(m_current->topRight);
    m_shadow->setRightTile(m_current->right);
    m_shadow->setBottomRightTile(m_current->bottomRight);
    m_shadow->setBottomTile(m_current->bottom);
    m_shadow->setBottomLeftTile(m_current->bottomLeft);
    m_shadow->setLeftTile(m_current->left);
    m_shadow->setPadding(m_current->padding);
    m_shadow->create();
}

void WindowShadow::apply()
{
    if (!m_complete)
        return;
    if (!m_window || !m_enabled) {
        m_animation.stop();
        if (m_shadow)
            m_shadow->destroy();
        m_shown = -1;
        return;
    }
    m_shown = -1;
    showFrame(qRound(m_progress * ShadowRecipe::TransitionFrames));
}
