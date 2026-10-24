#include "actionlifetime.h"
#include <KIO/ApplicationLauncherJob>
#include <KIO/Global>
#include <KIO/JobUiDelegate>
#include <KIO/JobUiDelegateFactory>
#include <KJob>
#include <QApplication>
#include <QClipboard>
#include <QEvent>
#include <QPointer>
#include <QWidget>

namespace {
class TrackedDelegate final : public KIO::JobUiDelegate {
public:
    TrackedDelegate(Flags flags, QWidget *window) : JobUiDelegate(flags, window) {}
    // Errors become notifications through the dock, not message boxes. A
    // cancelled job (the trust prompt's Cancel) is the user's choice.
    void showErrorMessage() override {
        const auto *finished = job();
        if (!finished || finished->error() == KJob::KilledJobError
            || finished->error() == KIO::ERR_USER_CANCELED)
            return;
        ActionLifetime::instance()->reportJob(job(), finished->errorString());
    }
protected:
    void slotWarning(KJob *warned, const QString &message) override {
        if (isAutoWarningHandlingEnabled()) ActionLifetime::instance()->reportJob(warned, message);
    }
    bool setJob(KJob *job) override {
        if (!JobUiDelegate::setJob(job)) return false;
        ActionLifetime::instance()->track(job);
        return true;
    }
};
class DelegateFactory final : public KIO::JobUiDelegateFactory {
public:
    KJobUiDelegate *createDelegate() const override {
        return createDelegate(KJobUiDelegate::AutoHandlingDisabled, nullptr);
    }
    KJobUiDelegate *createDelegate(KJobUiDelegate::Flags flags, QWidget *window) const override {
        return new TrackedDelegate(flags, window);
    }
};
}

ActionLifetime *ActionLifetime::instance() {
    static QPointer<ActionLifetime> value;
    if (!value) value = new ActionLifetime(qApp);
    return value;
}

ActionLifetime::ActionLifetime(QObject *parent) : QObject(parent) {
    // The helper quits only through FileActions::finished. KJobs hold
    // QEventLoopLockers, and Qt quits an app whose last locker goes while no
    // window is visible: a launch ending after the stack hid (a D-Bus
    // activation, an answered trust prompt) quit the resident helper, whose
    // QML teardown then hung (QQmlEngine waiting on a QThread) and the host
    // timed out on it.
    QCoreApplication::setQuitLockEnabled(false);
    m_previousFactory = KIO::defaultJobUiDelegateFactory();
    m_factory = new DelegateFactory;
    KIO::setDefaultJobUiDelegateFactory(m_factory);
    qApp->installEventFilter(this);
    connect(QApplication::clipboard(), &QClipboard::dataChanged, this, &ActionLifetime::changed);
}

ActionLifetime::~ActionLifetime() {
    KIO::setDefaultJobUiDelegateFactory(m_previousFactory);
    delete static_cast<DelegateFactory *>(m_factory);
}

void ActionLifetime::track(QObject *object) {
    if (!object || m_objects.contains(object)) return;
    m_objects.insert(object);
    connect(object, &QObject::destroyed, this, [this, object] {
        m_objects.remove(object);
        emit changed();
    });
    emit changed();
}

void ActionLifetime::reportJob(KJob *job, const QString &message) {
    const auto name = job ? job->property(subject).toString() : QString();
    emit failed(name.isEmpty() ? tr("Folder stack action failed") : tr("Couldn't open %1").arg(name), message);
}

void ActionLifetime::watchLaunch(KIO::ApplicationLauncherJob *job) {
    connect(job, &KJob::result, this, [this, job] {
        if (job->error()) return;
        QVariantList pids;
        for (const qint64 pid : job->pids()) pids.append(pid);
        if (!pids.isEmpty()) emit launched(job->property(subject).toString(), pids);
    });
}

void ActionLifetime::keepClipboard() {
    m_clipboard = true;
    emit changed();
}

bool ActionLifetime::busy() const {
    if (!m_objects.isEmpty()) return true;
    // A Wayland clipboard source must survive until another owner takes over.
    if (m_clipboard && QApplication::clipboard()->ownsClipboard()) return true;
    for (auto *widget : QApplication::topLevelWidgets())
        if (widget->isVisible()) return true;
    return false;
}

bool ActionLifetime::eventFilter(QObject *object, QEvent *event) {
    if ((event->type() == QEvent::Show || event->type() == QEvent::Hide
         || event->type() == QEvent::Destroy) && object->isWidgetType())
        QMetaObject::invokeMethod(this, [this] { emit changed(); }, Qt::QueuedConnection);
    return false;
}
