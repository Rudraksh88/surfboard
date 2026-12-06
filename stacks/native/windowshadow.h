#pragma once

#include "shadowrecipe.h"

#include <QObject>
#include <QPointer>
#include <QQmlEngine>
#include <QQmlParserStatus>
#include <QVariantAnimation>
#include <QWindow>
#include <memory>

class KWindowShadow;

// The window decoration's drop shadow on a window without one (Settings'
// frameless toplevel), drawn by KWin through its shadow protocol
// (KWindowShadow): the decoration's own recipe and settings
// (ShadowRecipe), the window's squircle cut out of it, and, as Sierra Breeze
// Enhanced does, a smaller, fainter shadow while the window is inactive with
// the decoration's animated switch between the two
// (docs/settings-window-shadow.md).
class WindowShadow : public QObject, public QQmlParserStatus {
    Q_OBJECT
    QML_ELEMENT
    Q_INTERFACES(QQmlParserStatus)
    // the window to shadow (not `window`, which in QML would read as the
    // enclosing window's id)
    Q_PROPERTY(QWindow *target READ window WRITE setWindow NOTIFY windowChanged)
    // the window's corner radius and squircle k (lib/squircle.mjs)
    Q_PROPERTY(qreal radius READ radius WRITE setRadius NOTIFY radiusChanged)
    Q_PROPERTY(qreal cornerK READ cornerK WRITE setCornerK NOTIFY cornerKChanged)
    // false: no shadow (Settings maximized or fullscreen)
    Q_PROPERTY(bool enabled READ enabled WRITE setEnabled NOTIFY enabledChanged)
    // the shadow KWin has, as the share of the way from the inactive shadow
    // to the active one (read-only; tests)
    Q_PROPERTY(qreal progress READ progress NOTIFY progressChanged)

public:
    explicit WindowShadow(QObject *parent = nullptr);
    ~WindowShadow() override;

    QWindow *window() const { return m_window; }
    void setWindow(QWindow *window);
    qreal radius() const { return m_radius; }
    void setRadius(qreal radius);
    qreal cornerK() const { return m_k; }
    void setCornerK(qreal k);
    bool enabled() const { return m_enabled; }
    void setEnabled(bool enabled);
    qreal progress() const { return m_progress; }

    void classBegin() override {}
    void componentComplete() override;

protected:
    bool eventFilter(QObject *watched, QEvent *event) override;

Q_SIGNALS:
    void windowChanged();
    void radiusChanged();
    void cornerKChanged();
    void enabledChanged();
    void progressChanged();

private:
    struct Frame;
    void activeChanged();
    void showFrame(int frame);
    void apply();
    std::shared_ptr<Frame> frame(int index);
    void invalidate();
    void scaleChanged();

    QPointer<QWindow> m_window;
    qreal m_radius = 0;
    qreal m_k = 0.8;
    bool m_enabled = true;
    bool m_complete = false;
    qreal m_progress = 1;
    // ShadowRecipe::gridFor the window's scale
    int m_grid = 1;
    int m_shown = -1;
    ShadowRecipe::Settings m_settings;
    std::unique_ptr<KWindowShadow> m_shadow;
    QVariantAnimation m_animation;
    // The resting shadows (inactive, active), kept; transition frames are
    // made as the switch reaches them.
    std::shared_ptr<Frame> m_resting[2];
    std::shared_ptr<Frame> m_current;
};
