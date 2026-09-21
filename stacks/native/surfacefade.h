#pragma once
#include <QPointer>
#include <QQuickItem>
#include <QtQml/qqmlregistration.h>
#include <memory>

class AlphaManager;
struct wp_alpha_modifier_surface_v1;

// One opacity owner for the window. Stage the multiplier with Qt's next buffer.
class SurfaceFade : public QQuickItem {
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(qreal multiplier READ multiplier WRITE setMultiplier NOTIFY multiplierChanged)
    Q_PROPERTY(bool available READ available NOTIFY availableChanged)
public:
    explicit SurfaceFade(QQuickItem *parent = nullptr);
    ~SurfaceFade() override;
    qreal multiplier() const { return m_multiplier; }
    void setMultiplier(qreal value);
    bool available() const;

signals:
    void multiplierChanged();
    void availableChanged();

protected:
    bool eventFilter(QObject *watched, QEvent *event) override;

private:
    void attachWindow(QQuickWindow *window);
    void stage();
    void release();
    std::unique_ptr<AlphaManager> m_manager;
    QPointer<QQuickWindow> m_window;
    QMetaObject::Connection m_syncConnection;
    wp_alpha_modifier_surface_v1 *m_surface = nullptr;
    qreal m_multiplier = 0;
    qreal m_sent = -1;
};
