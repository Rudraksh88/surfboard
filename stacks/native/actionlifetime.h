#pragma once
#include <QObject>
#include <QSet>

class KJob;
namespace KIO { class JobUiDelegateFactory; }

// Process lifetime for accepted KDE work, independent of the popup window.
class ActionLifetime : public QObject {
    Q_OBJECT
public:
    static ActionLifetime *instance();
    // The job property naming what a job opens ("Couldn't open <subject>").
    static constexpr const char *subject = "surfboardSubject";
    void track(QObject *object);
    // A KIO job's error or warning, for the dock's notification instead of
    // KIO's message box.
    void reportJob(KJob *job, const QString &message);
    void keepClipboard();
    bool busy() const;
    ~ActionLifetime() override;
signals:
    void changed();
    void failed(const QString &summary, const QString &message);
protected:
    bool eventFilter(QObject *object, QEvent *event) override;
private:
    explicit ActionLifetime(QObject *parent);
    QSet<QObject *> m_objects;
    bool m_clipboard = false;
    KIO::JobUiDelegateFactory *m_previousFactory = nullptr;
    KIO::JobUiDelegateFactory *m_factory = nullptr;
};
