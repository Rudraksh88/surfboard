// svelte-dock-menu — the dock's native right-click context menu.
//
// The dock proper is a transparent GTK layer-shell overlay; a DOM menu drawn
// inside its webview clips at the plate boundary. This tiny Qt helper renders a
// real QMenu instead, so it (a) picks up the user's QStyle/Kvantum theme and
// (b) can extend past the dock surface. It is spawned per right-click by the
// Rust host, reads a JSON spec on stdin, and prints the chosen action id on
// stdout (empty line if dismissed), then exits.
//
// Positioning on Wayland: a client can't place a bare popup at absolute screen
// coords, and a QMenu shown as an xdg-popup needs a parent surface that has
// received pointer input (the right-click happened in the *dock* process, so
// there's no serial here — the popup grab fails). Instead the QMenu is its own
// top-level LayerShellQt surface, anchored via margins. It grabs keyboard focus
// (KeyboardInteractivityExclusive), so it dismisses itself when it loses focus
// (a click anywhere else), on Escape, or on an item pick — no dismiss backdrop,
// which would otherwise flash fullscreen as the compositor fades it out.

#include <QApplication>
#include <QGuiApplication>
#include <QHBoxLayout>
#include <QLabel>
#include <QMenu>
#include <QPixmap>
#include <QScreen>
#include <QWidget>
#include <QWidgetAction>
#include <QAction>
#include <QActionGroup>
#include <QFont>
#include <QFontMetrics>
#include <QTimer>
#include <QMargins>
#include <QSize>
#include <QRect>
#include <QEvent>
#include <QPaintEvent>
#include <QByteArray>
#include <QHash>
#include <QJsonDocument>
#include <QJsonObject>
#include <QJsonArray>

#include <LayerShellQt/Window>

#include <algorithm>
#include <iostream>
#include <string>

// Test hook: SDM_NO_FOCUS_DISMISS=1 keeps the menu up when it loses focus (so a
// screenshot tool grabbing focus doesn't dismiss it). Off in normal use.
static bool g_noFocusDismiss = false;

constexpr int kMenuMaxWidth = 420;
constexpr int kMenuMinWidth = 260;
constexpr int kMenuLabelMaxWidth = 280;

static void setElidedActionText(QAction *action, const QString &label)
{
    const QString elided =
        QFontMetrics(action->font()).elidedText(label, Qt::ElideRight, kMenuLabelMaxWidth);
    action->setText(elided);
    if (elided != label)
        action->setToolTip(label);
}

static QPixmap pixmapFromDataUri(const QString &uri)
{
    if (!uri.startsWith(QStringLiteral("data:")))
        return {};

    const int comma = uri.indexOf(QLatin1Char(','));
    if (comma < 0)
        return {};

    const QByteArray bytes = QByteArray::fromBase64(uri.mid(comma + 1).toUtf8());
    QPixmap pixmap;
    if (!pixmap.loadFromData(bytes))
        return {};

    return pixmap;
}

static QWidgetAction *createHeaderAction(QMenu *menu, const QString &label, const QString &iconUri)
{
    auto *action = new QWidgetAction(menu);
    auto *header = new QWidget(menu);
    auto *layout = new QHBoxLayout(header);
    layout->setContentsMargins(12, 4, 12, 9);
    layout->setSpacing(6);
    layout->setAlignment(Qt::AlignVCenter);

    const QPixmap pixmap = pixmapFromDataUri(iconUri);
    if (!pixmap.isNull()) {
        auto *icon = new QLabel(header);
        constexpr int iconSize = 18;
        constexpr int iconBoxSize = 19;
        const qreal dpr = QGuiApplication::primaryScreen()
                              ? QGuiApplication::primaryScreen()->devicePixelRatio()
                              : 1.0;
        QPixmap scaled =
            pixmap.scaled(QSize(iconSize, iconSize) * dpr,
                          Qt::KeepAspectRatio,
                          Qt::SmoothTransformation);
        scaled.setDevicePixelRatio(dpr);
        icon->setFixedSize(iconBoxSize, iconBoxSize);
        icon->setPixmap(scaled);
        icon->setAlignment(Qt::AlignCenter);
        layout->addWidget(icon, 0, Qt::AlignVCenter);
    }

    auto *title = new QLabel(header);
    QFont f = title->font();
    f.setBold(true);
    title->setFont(f);
    title->setAlignment(Qt::AlignLeft | Qt::AlignVCenter);
    const QString elided =
        QFontMetrics(f).elidedText(label, Qt::ElideRight, kMenuLabelMaxWidth);
    title->setText(elided);
    if (elided != label)
        title->setToolTip(label);
    layout->addWidget(title, 1, Qt::AlignVCenter);

    action->setDefaultWidget(header);
    action->setEnabled(false);
    header->setEnabled(true);
    return action;
}

// A QMenu that dismisses itself when its window loses activation (i.e. the user
// clicked/focused something else). We only act after it has been activated once,
// so the initial map doesn't self-close.
class DockMenu : public QMenu
{
public:
    bool seenActive = false;
    int paints = 0;

protected:
    void paintEvent(QPaintEvent *e) override
    {
        QMenu::paintEvent(e);
        // The first paint means the layer surface is mapped on screen. KWin's
        // blur only registers a translucent surface once it damages *after*
        // being mapped, so force a couple of follow-up repaints now — tying this
        // to the real first frame (not a fixed delay from show()) keeps the blur
        // reliable even when the map lands on a slow frame.
        if (++paints == 1) {
            QTimer::singleShot(0, this, [this]() { update(); });
            QTimer::singleShot(48, this, [this]() { update(); });
        }
    }
    bool event(QEvent *e) override
    {
        if (e->type() == QEvent::WindowActivate) {
            seenActive = true;
        } else if (e->type() == QEvent::WindowDeactivate && seenActive && !g_noFocusDismiss) {
            hide();
        }
        return QMenu::event(e);
    }
};

int main(int argc, char **argv)
{
    // Prefer Wayland + the user's Kvantum QStyle (KDE usually sets this via the
    // platform theme, but force it so a bare QApplication still matches).
    qputenv("QT_QPA_PLATFORM", QByteArrayLiteral("wayland"));
    if (qEnvironmentVariableIsEmpty("QT_STYLE_OVERRIDE"))
        qputenv("QT_STYLE_OVERRIDE", QByteArrayLiteral("kvantum"));

    QApplication app(argc, argv);
    app.setQuitOnLastWindowClosed(false);
    g_noFocusDismiss = qEnvironmentVariableIntValue("SDM_NO_FOCUS_DISMISS") != 0;

    // Spec arrives as a single JSON line on stdin.
    std::string in;
    std::getline(std::cin, in);
    const QJsonObject spec =
        QJsonDocument::fromJson(QByteArray::fromStdString(in)).object();

    const double offsetX = spec.value(QStringLiteral("offsetX")).toDouble();
    const double bottom = spec.value(QStringLiteral("bottom")).toDouble();
    const QJsonArray items = spec.value(QStringLiteral("items")).toArray();

    const QRect sr = QGuiApplication::primaryScreen()->geometry();

    DockMenu menu;
    menu.setWindowFlags(Qt::Window | Qt::FramelessWindowHint);
    menu.setMinimumWidth(kMenuMinWidth);
    menu.setMaximumWidth(kMenuMaxWidth);
    // Kvantum paints the menu frame translucent by design; KWin's blur effect
    // frosts any translucent surface, giving the native look. (The dock excludes
    // this class from blur *inversion* lists so it IS blurred.)
    menu.setAttribute(Qt::WA_TranslucentBackground);
    QActionGroup activeWindowIndicatorGroup(&menu);
    activeWindowIndicatorGroup.setExclusive(true);
    // Named exclusive groups (spec `radio: "<group>"`). An exclusive QActionGroup
    // makes the menu draw a radio indicator, which Kvantum styles as a boxless
    // checkmark (macOS-like) — right for mutually-exclusive options like the launch
    // bounce variant, vs a checkbox for independent toggles.
    QHash<QString, QActionGroup *> radioGroups;
    QString chosen;
    for (const QJsonValue &v : items) {
        const QJsonObject o = v.toObject();
        const QString type = o.value(QStringLiteral("type")).toString();
        if (type == QLatin1String("sep")) {
            menu.addSeparator();
            continue;
        }
        if (type == QLatin1String("header")) {
            const QString label = o.value(QStringLiteral("label")).toString();
            const QString icon = o.value(QStringLiteral("icon")).toString();
            menu.addAction(createHeaderAction(&menu, label, icon));
            continue;
        }
        const QString id = o.value(QStringLiteral("id")).toString();
        const QString label = o.value(QStringLiteral("label")).toString();
        QAction *a = menu.addAction(QString());
        setElidedActionText(a, label);
        if (o.value(QStringLiteral("disabled")).toBool())
            a->setEnabled(false);
        const QString radio = o.value(QStringLiteral("radio")).toString();
        if (!radio.isEmpty()) {
            // exclusive group -> radio indicator (Kvantum: boxless checkmark)
            QActionGroup *&grp = radioGroups[radio];
            if (!grp) {
                grp = new QActionGroup(&menu);
                grp->setExclusive(true);
            }
            grp->addAction(a);
            a->setCheckable(true);
            a->setChecked(o.value(QStringLiteral("checked")).toBool());
        } else if (o.value(QStringLiteral("checkable")).toBool()) {
            // independent on/off toggle -> a checkbox indicator
            a->setCheckable(true);
            a->setChecked(o.value(QStringLiteral("checked")).toBool());
        }
        if (o.value(QStringLiteral("dot")).toBool()) {
            activeWindowIndicatorGroup.addAction(a);
            a->setCheckable(true);
            a->setChecked(true); // running/active window indicator
        }
        // Shown via show() (a plain layer surface), QMenu doesn't auto-close on
        // trigger the way popup()/exec() would, so hide it ourselves → the
        // aboutToHide handler then quits and prints `chosen`.
        QObject::connect(a, &QAction::triggered, &app, [&chosen, &menu, id]() {
            chosen = id;
            menu.hide();
        });
    }

    // Size the menu, then anchor bottom-left with margins so its bottom edge sits
    // `bottom` px above the screen bottom and it's centred on the icon (opens up).
    menu.ensurePolished();
    menu.adjustSize();
    const QSize sz = menu.size();
    int left = sr.width() / 2 + static_cast<int>(offsetX) - sz.width() / 2;
    left = std::clamp(left, 4, std::max(4, sr.width() - sz.width() - 4));
    int bottomMargin = std::clamp(static_cast<int>(bottom), 4, sr.height() - sz.height() - 4);

    menu.winId(); // realise the platform window so LayerShellQt can wrap it
    if (auto *ls = LayerShellQt::Window::get(menu.windowHandle())) {
        ls->setLayer(LayerShellQt::Window::LayerOverlay);
        ls->setAnchors(LayerShellQt::Window::Anchors(
            LayerShellQt::Window::AnchorBottom | LayerShellQt::Window::AnchorLeft));
        ls->setMargins(QMargins(left, 0, 0, bottomMargin));
        ls->setExclusiveZone(-1);
        ls->setKeyboardInteractivity(LayerShellQt::Window::KeyboardInteractivityExclusive);
        ls->setScope(QStringLiteral("svelte-dock-menu"));
    }

    // Any hide (item pick / Escape / focus-out) ends the process. The queued quit
    // runs after the triggered handler, so `chosen` is set by then.
    QObject::connect(&menu, &QMenu::aboutToHide, &app,
                     []() { QTimer::singleShot(0, qApp, &QApplication::quit); });

    menu.show(); // blur is kicked from DockMenu::paintEvent (first real frame)

    const int rc = app.exec();
    std::cout << chosen.toStdString() << std::endl;
    std::cout.flush();
    return rc;
}
