#pragma once
#include <QObject>
#include <QSet>

namespace KIO { class JobUiDelegateFactory; }

// Process lifetime for accepted KDE work, independent of the popup window.
class ActionLifetime : public QObject {
    Q_OBJECT
public:
    static ActionLifetime *instance();
    void track(QObject *object);
    void keepClipboard();
    bool busy() const;
    ~ActionLifetime() override;
signals:
    void changed();
protected:
    bool eventFilter(QObject *object, QEvent *event) override;
private:
    explicit ActionLifetime(QObject *parent);
    QSet<QObject *> m_objects;
    bool m_clipboard = false;
    KIO::JobUiDelegateFactory *m_previousFactory = nullptr;
    KIO::JobUiDelegateFactory *m_factory = nullptr;
};
