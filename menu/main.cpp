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
#include <QImage>
#include <QPainter>
#include <QSize>
#include <QRect>
#include <QEvent>
#include <QCloseEvent>
#include <QPaintEvent>
#include <QByteArray>
#include <QHash>
#include <QJsonDocument>
#include <QJsonObject>
#include <QJsonArray>

#include <LayerShellQt/Window>

#include <algorithm>
#include <cmath>
#include <utility>
#include <iostream>
#include <string>

// Test hook: SDM_NO_FOCUS_DISMISS=1 keeps the menu up when it loses focus (so a
// screenshot tool grabbing focus doesn't dismiss it). Off in normal use.
static bool g_noFocusDismiss = false;

// Set when the COMPOSITOR dismissed a submenu (xdg_popup popup_done after an
// outside click / broken grab), which Qt delivers as a QCloseEvent on the
// popup window. Qt's own submenu teardown can also send Close, but those events
// are non-spontaneous; that distinction separates "user clicked outside — fold
// everything" from "user is browsing".
static bool g_childPopupDone = false;

constexpr int kMenuMaxWidth = 420;
constexpr int kMenuMinWidth = 260;
constexpr int kMenuLabelMaxWidth = 280;
constexpr int kDetailedLabelMaxWidth = 145;
constexpr int kMenuDetailMaxWidth = 175;
constexpr int kDetailedMenuMinWidth = 390;
constexpr int kMenuDetailRightInset = 16;
constexpr int kDetailLastWordCap = 28;
constexpr char kDetailProperty[] = "dockSecondaryText";
// "Mac white" subtext (MacWhiteLabel.qml recipe): glyphs at #08FFFFFF pushed
// through QtQuick MultiEffect's brightness/contrast stage. Replicated here in
// software — see detailGlyphImage().
constexpr int kDetailTextAlpha = 0x08; // of 255
constexpr qreal kDetailBrightness = 8.8;
constexpr qreal kDetailContrast = 7.0;

// Detail glyphs render at medium weight (the QML recipe's Font.Medium-ish
// wght); eliding must measure with the same font or widths drift.
static QFont detailFont(const QFont &base)
{
    QFont font(base);
    // KDE hands out fonts with an explicit styleName (kdeglobals menuFont ends
    // in e.g. "SemiBold"), and a set styleName pins the face — setWeight() is
    // silently ignored until it is cleared.
    font.setStyleName(QString());
    font.setWeight(QFont::Medium);
    return font;
}

static QString elideDetail(const QFontMetrics &fm, const QString &detail)
{
    const int slash = std::max(detail.lastIndexOf(QLatin1Char('/')),
                               detail.lastIndexOf(QLatin1Char('\\')));
    const QString lastWord = slash >= 0 ? detail.mid(slash + 1) : detail;
    const int lastWidth = fm.horizontalAdvance(lastWord);
    if (slash >= 0 && !lastWord.isEmpty() && lastWord.size() <= kDetailLastWordCap
        && lastWidth < kMenuDetailMaxWidth) {
        // Keep the final component whole, but spend the remaining width on a
        // middle-elided prefix. This retains the root/host and nearby parent
        // context needed to distinguish equal basenames.
        const QString prefix = detail.left(slash + 1);
        const int prefixBudget = kMenuDetailMaxWidth - lastWidth;
        return fm.elidedText(prefix, Qt::ElideMiddle, prefixBudget) + lastWord;
    }
    return fm.elidedText(detail, Qt::ElideMiddle, kMenuDetailMaxWidth);
}

static void setElidedActionText(QAction *action, const QString &label,
                                const QString &detail = QString())
{
    const QFontMetrics fm(action->font());
    if (detail.isEmpty()) {
        const QString elided = fm.elidedText(label, Qt::ElideRight, kMenuLabelMaxWidth);
        action->setText(elided);
        if (elided != label)
            action->setToolTip(label);
        return;
    }

    const QString elidedLabel = fm.elidedText(label, Qt::ElideRight, kDetailedLabelMaxWidth);
    const QString elidedDetail = elideDetail(QFontMetrics(detailFont(action->font())), detail);
    action->setText(elidedLabel);
    action->setProperty(kDetailProperty, elidedDetail);
    if (elidedLabel != label || elidedDetail != detail)
        action->setToolTip(label + QStringLiteral(" — ") + detail);
}

// Render one detail string as a "Mac white" glyph layer: the exact math of
// QtQuick MultiEffect's contrast/brightness stage applied to a premultiplied
// text render (shader: rgb = (rgb - 0.5a)(1+contrast) + 0.5a + brightness*a;
// the recipe's saturation 0.0 is a no-op). For uniform white glyphs rgb == a,
// so it collapses to rgb = gain*a with gain = 0.5*contrast + 1 + brightness.
// The resulting rgb > a is deliberate: composited premultiplied, a glyph
// interior ADDS ~41% white while occluding only ~3% of the frosted menu
// backdrop, so the surface tint underneath bleeds through the letterforms —
// the macOS vibrancy-label look, no compositor features needed.
static QImage detailGlyphImage(const QFont &font, const QString &detail, qreal dpr)
{
    const QFontMetrics fm(font);
    const QSize logical(fm.horizontalAdvance(detail), fm.height());
    QImage img(logical * dpr, QImage::Format_ARGB32_Premultiplied);
    img.setDevicePixelRatio(dpr);
    img.fill(Qt::transparent);
    {
        QPainter p(&img);
        p.setFont(font);
        p.setPen(QColor(255, 255, 255, kDetailTextAlpha));
        p.drawText(QRect(QPoint(0, 0), logical), Qt::AlignLeft | Qt::AlignVCenter, detail);
    }
    const qreal gain = 0.5 * kDetailContrast + 1.0 + kDetailBrightness;
    for (int y = 0; y < img.height(); ++y) {
        QRgb *line = reinterpret_cast<QRgb *>(img.scanLine(y));
        for (int x = 0; x < img.width(); ++x) {
            const int a = qAlpha(line[x]);
            if (a == 0)
                continue;
            const int v = std::min(255, static_cast<int>(std::lround(a * gain)));
            line[x] = qRgba(v, v, v, a);
        }
    }
    return img;
}

// Keep ordinary QActions (native hover, keyboard navigation, icons, checks),
// then paint optional secondary text ourselves. Kvantum's shortcut-column
// painter does not reliably clip to a max-width menu, so using it for paths can
// draw beyond the popup frame.
class DetailMenu : public QMenu
{
public:
    using QMenu::QMenu;

protected:
    void closeEvent(QCloseEvent *e) override
    {
        // A compositor dismissal (popup_done → handleCloseEvent) arrives as a
        // SPONTANEOUS Close; Qt's own submenu teardown also passes through
        // close() (so a bare Close-event check is NOT enough — that folded
        // the root on every hover-swap/Escape) but sends it non-spontaneous.
        // Guarded to submenus (the root has no QMenu parent) so a
        // window-manager close of the root can't leave a stale flag.
        if (e->spontaneous() && qobject_cast<QMenu *>(parent()))
            g_childPopupDone = true;
        QMenu::closeEvent(e);
    }

    void paintEvent(QPaintEvent *e) override
    {
        QMenu::paintEvent(e);
        QPainter painter(this);
        for (QAction *action : actions()) {
            const QString detail = action->property(kDetailProperty).toString();
            if (detail.isEmpty())
                continue;
            const QRect row = actionGeometry(action);
            const QRect detailRect(row.right() - kMenuDetailRightInset - kMenuDetailMaxWidth,
                                   row.top(), kMenuDetailMaxWidth, row.height());

            // glyph layers are static for this one-shot menu process; cache
            auto it = m_glyphCache.find(action);
            if (it == m_glyphCache.end()) {
                it = m_glyphCache.insert(
                    action,
                    detailGlyphImage(detailFont(action->font()), detail, devicePixelRatioF()));
            }
            const QImage &glyphs = *it;
            const QSizeF logical = glyphs.deviceIndependentSize();
            const int x = detailRect.right() - static_cast<int>(logical.width());
            const int y = detailRect.top()
                + (detailRect.height() - static_cast<int>(logical.height())) / 2;

            painter.save();
            painter.setClipRect(row.adjusted(1, 0, -1, 0));
            painter.drawImage(QPoint(x, y), glyphs);
            painter.restore();
        }
    }

private:
    QHash<const QAction *, QImage> m_glyphCache;
};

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

// Leaf/submenu icon from a spec `icon` field: freedesktop theme name, absolute
// file path (KDE bookmark stores hold both), or data: URI. Empty -> no icon.
static QIcon iconFromSpec(const QString &spec)
{
    if (spec.isEmpty())
        return {};
    if (spec.startsWith(QLatin1Char('/')))
        return QIcon(spec);
    if (spec.startsWith(QStringLiteral("data:"))) {
        const QPixmap pixmap = pixmapFromDataUri(spec);
        return pixmap.isNull() ? QIcon() : QIcon(pixmap);
    }
    return QIcon::fromTheme(spec);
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

// NOTE — submenu offset (cosmetic, deferred): the visible gap between a menu
// and its submenu is Kvantum's menu-shadow padding, which lives INSIDE both
// popup surfaces; with the shadow disabled in Kvantum the submenu sits flush.
// Position-compensation attempts that did NOT work on Wayland with the shadow
// on: a PM_SubMenuOverlap QProxyStyle override, a relative move on
// QEvent::Show (xdg_popup already placed), and a pre-show move on the first
// hidden-geometry pass (positioner still wins). Details in
// docs/context-menu.md.

// A QMenu that dismisses itself when its window loses activation (i.e. the user
// clicked/focused something else). We only act after it has been activated once,
// so the initial map doesn't self-close. Submenus complicate this: a child
// popup takes the keyboard/pointer grab, which deactivates THIS window — that
// is browsing, not leaving, so the dismiss is suppressed while any submenu is
// open and re-evaluated once the child closes (see submenu hooks in buildItems).
class DockMenu : public DetailMenu
{
public:
    bool seenActive = false;
    int paints = 0;
    int openSubmenus = 0;

    // A submenu closed: decide whether the whole menu should fold. An outside
    // click while the child held the popup grab never reaches us — KWin
    // consumes the click and only sends the child popup_done, while the root
    // (keyboard-exclusive layer surface) stays the active window. But that
    // popup_done arrives as a QCloseEvent on the child (see
    // DetailMenu::closeEvent), which Qt-internal closes (hover-swap,
    // Escape/Left, pick) never produce — so `byCompositor` IS the outside
    // click, no pointer heuristics needed (underMouse() is unreliable here:
    // Qt suppresses enter events to non-popup windows while a popup is
    // active, so it reads stale-false during hover-walks). The deferred
    // re-check below keeps the original safety net for genuine focus loss
    // while a child was open (the child's grab ate our WindowDeactivate).
    void submenuClosed(bool byCompositor)
    {
        if (byCompositor && !g_noFocusDismiss) {
            hide();
            return;
        }
        QTimer::singleShot(0, this, [this]() {
            if (openSubmenus == 0 && !QApplication::activePopupWidget() && !isActiveWindow()
                && !underMouse() && !g_noFocusDismiss) {
                hide();
            }
        });
    }
protected:
    void paintEvent(QPaintEvent *e) override
    {
        DetailMenu::paintEvent(e);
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
            if (openSubmenus == 0 && !QApplication::activePopupWidget())
                hide();
        }
        return DetailMenu::event(e);
    }
};

// Shared state for the recursive item builder.
struct MenuBuild
{
    DockMenu *root;
    QApplication *app;
    QString *chosen;
    QActionGroup *dotGroup;
    QHash<QString, QActionGroup *> radioGroups;
};

// Build `items` into `menu`. An item with a nested `items` array becomes a
// submenu (one level of nesting is what the dock uses; recursion supports more).
// Leaf ids are globally namespaced by the frontend, so the result protocol is
// unchanged: whichever leaf triggers wins.
static void buildItems(QMenu *menu, const QJsonArray &items, MenuBuild &b)
{
    for (const QJsonValue &v : items) {
        const QJsonObject o = v.toObject();
        const QString type = o.value(QStringLiteral("type")).toString();
        if (type == QLatin1String("sep")) {
            menu->addSeparator();
            continue;
        }
        if (type == QLatin1String("header")) {
            const QString label = o.value(QStringLiteral("label")).toString();
            const QString icon = o.value(QStringLiteral("icon")).toString();
            menu->addAction(createHeaderAction(menu, label, icon));
            continue;
        }
        const QString id = o.value(QStringLiteral("id")).toString();
        const QString label = o.value(QStringLiteral("label")).toString();
        const QString detail = o.value(QStringLiteral("detail")).toString();

        const QJsonArray subItems = o.value(QStringLiteral("items")).toArray();
        if (!subItems.isEmpty()) {
            auto *sub = new DetailMenu(menu);
            menu->addMenu(sub);
            DockMenu *root = b.root;
            setElidedActionText(sub->menuAction(), label);
            // Same translucent + Kvantum treatment as the root; the popup is a
            // child surface of the layer window, KWin blurs it like any menu.
            sub->setAttribute(Qt::WA_TranslucentBackground);
            sub->setMaximumWidth(kMenuMaxWidth);
            if (o.value(QStringLiteral("disabled")).toBool())
                sub->menuAction()->setEnabled(false);
            const QIcon subIcon = iconFromSpec(o.value(QStringLiteral("icon")).toString());
            if (!subIcon.isNull())
                sub->menuAction()->setIcon(subIcon);
            QObject::connect(sub, &QMenu::aboutToShow, root,
                             [root]() { root->openSubmenus++; });
            QObject::connect(sub, &QMenu::aboutToHide, root, [root]() {
                root->openSubmenus = std::max(0, root->openSubmenus - 1);
                root->submenuClosed(std::exchange(g_childPopupDone, false));
            });
            buildItems(sub, subItems, b);
            continue;
        }

        QAction *a = menu->addAction(QString());
        setElidedActionText(a, label, detail);
        // QMenu stretches item rects only from minimumWidth (a sizeHint
        // override widens the popup but leaves actionGeometry at the natural
        // row width, stranding the right-anchored detail column mid-menu).
        if (!detail.isEmpty())
            menu->setMinimumWidth(std::max(menu->minimumWidth(), kDetailedMenuMinWidth));
        if (o.value(QStringLiteral("disabled")).toBool())
            a->setEnabled(false);
        const QIcon leafIcon = iconFromSpec(o.value(QStringLiteral("icon")).toString());
        if (!leafIcon.isNull())
            a->setIcon(leafIcon);
        const QString radio = o.value(QStringLiteral("radio")).toString();
        if (!radio.isEmpty()) {
            // exclusive group -> radio indicator (Kvantum: boxless checkmark)
            QActionGroup *&grp = b.radioGroups[radio];
            if (!grp) {
                grp = new QActionGroup(b.root);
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
            b.dotGroup->addAction(a);
            a->setCheckable(true);
            a->setChecked(true); // running/active window indicator
        }
        // Shown via show() (a plain layer surface), QMenu doesn't auto-close on
        // trigger the way popup()/exec() would, so hide it ourselves → the
        // aboutToHide handler then quits and prints `chosen`. Hiding the root
        // also folds any open submenu.
        DockMenu *root = b.root;
        QString *chosen = b.chosen;
        QObject::connect(a, &QAction::triggered, b.app, [chosen, root, id]() {
            *chosen = id;
            root->hide();
        });
    }
}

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
    // Named exclusive groups (spec `radio: "<group>"`) live in MenuBuild: an
    // exclusive QActionGroup makes the menu draw a radio indicator, which
    // Kvantum styles as a boxless checkmark (macOS-like) — right for mutually-
    // exclusive options like the launch bounce variant, vs a checkbox for
    // independent toggles.
    QString chosen;
    MenuBuild build{&menu, &app, &chosen, &activeWindowIndicatorGroup, {}};
    buildItems(&menu, items, build);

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
