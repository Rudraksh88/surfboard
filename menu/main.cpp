// surfboard-menu — the dock's native right-click context menu.
//
// The dock proper is a transparent GTK layer-shell overlay; a DOM menu drawn
// inside its webview clips at the plate boundary. This Qt helper renders a
// real QMenu instead, so it (a) picks up the user's QStyle/Kvantum theme and
// (b) can extend past the dock surface.
//
// The process is RESIDENT: spawned once at dock startup so a right-click pays
// only menu construction, not QApplication/Wayland/Kvantum init (~600ms). It
// reads newline-delimited JSON on stdin — a menu spec opens a menu (replacing
// any open one), {"op":"dismiss"} closes the open menu — and reports one line
// of JSON per closed menu on stdout: {"token":"<spec token>","id":"<picked>"}
// with an empty id when dismissed. Stdin EOF means the dock is gone; exit.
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
#include <QUrl>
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
#include <QDateTime>
#include <QCloseEvent>
#include <QPaintEvent>
#include <QByteArray>
#include <QHash>
#include <QJsonDocument>
#include <QJsonObject>
#include <QJsonArray>

#include "menuzone.h"
#include "pointedmenu.h"
#include "tooltippaint.h"
#include <QDBusConnection>
#include <QDBusMessage>
#include <KWindowEffects>
#include <QWindow>

#include <QSocketNotifier>

#include <LayerShellQt/Window>

#include <errno.h>
#include <fcntl.h>
#include <unistd.h>

#include <algorithm>
#include <cmath>
#include <utility>
#include <iostream>
#include <limits>
#include <vector>
#include <string>

// Test hook: SURFBOARD_MENU_NO_FOCUS_DISMISS=1 keeps the menu up when it loses focus (so a
// screenshot tool grabbing focus doesn't dismiss it). Off in normal use.
static bool g_noFocusDismiss = false;
static bool g_pointedStyleInstalled = false;

// ZPR-29 (menu variant): with SURFBOARD_HOVER_DEBUG=1 the dock traces who owns the
// pointer while a menu is up — it has measured the compositor still feeding the DOCK
// motion from a pointer that is over this menu. Our half of that stream is whether
// this window is handed anything at all. Inherited stderr, so it interleaves with the
// dock's own lines.
static bool hoverDebugEnabled()
{
    static const bool on = !qEnvironmentVariableIsEmpty("SURFBOARD_HOVER_DEBUG");
    return on;
}

static void hoverDebug(const QString &message)
{
    if (!hoverDebugEnabled())
        return;
    fprintf(stderr, "[hover menu %lld] %s\n",
            QDateTime::currentMSecsSinceEpoch() % 100000, qUtf8Printable(message));
}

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
constexpr int kDetailTextAlpha = 0x06; // of 255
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

// Kvantum's shadow blur (Kvantum/style/rendering.cpp, blurAlpha): three box
// passes, each a third of the radius, approximating a Gaussian that never
// spreads further than the radius -- so the root's shadow is a menu's.
static void boxBlurPass(const quint8 *src, quint8 *dst, int len, int count, int r, int step, int lineStep)
{
    const int d = 2 * r + 1;
    for (int i = 0; i < count; ++i) {
        const quint8 *s = src + i * lineStep;
        quint8 *t = dst + i * lineStep;
        int sum = 0;
        for (int j = -r; j <= r; ++j)
            sum += s[std::clamp(j, 0, len - 1) * step];
        for (int j = 0; j < len; ++j) {
            t[j * step] = static_cast<quint8>(sum / d);
            sum += s[std::clamp(j + r + 1, 0, len - 1) * step] - s[std::clamp(j - r, 0, len - 1) * step];
        }
    }
}

static void blurAlpha(QImage &img, int radius)
{
    const int w = img.width(), h = img.height();
    if (radius < 1 || w < 1 || h < 1)
        return;
    int r = radius / 3, passes = 3;
    if (r == 0) {
        r = radius;
        passes = 1;
    }
    std::vector<quint8> a(static_cast<size_t>(w) * h), b(a.size());
    for (int y = 0; y < h; ++y) {
        const QRgb *line = reinterpret_cast<const QRgb *>(img.constScanLine(y));
        for (int x = 0; x < w; ++x)
            a[static_cast<size_t>(y) * w + x] = static_cast<quint8>(qAlpha(line[x]));
    }
    for (int i = 0; i < passes; ++i) {
        boxBlurPass(a.data(), b.data(), w, h, r, 1, w);
        boxBlurPass(b.data(), a.data(), h, w, r, w, 1);
    }
    for (int y = 0; y < h; ++y) {
        QRgb *line = reinterpret_cast<QRgb *>(img.scanLine(y));
        for (int x = 0; x < w; ++x)
            line[x] = qRgba(0, 0, 0, a[static_cast<size_t>(y) * w + x]);
    }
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
    void showEvent(QShowEvent *e) override
    {
        QMenu::showEvent(e);
        const auto *parentMenu = qobject_cast<const QMenu *>(parentWidget());
        if (!PointedMenu::Style::pointed(parentMenu) || !windowHandle())
            return;
        const auto *proxy = qobject_cast<const QProxyStyle *>(parentMenu->style());
        if (!proxy)
            return;

        // Kvantum's Show filter has already supplied Qt's Wayland popup anchor.
        // It compensates for both menus' shadows, but our pointed parent may
        // have less shadow padding. Remove only what that parent lacks, keeping
        // the theme's overlap, child shadow, vertical alignment and constraints.
        const QList<int> shadow = proxy->baseStyle()->property("menu_shadow").value<QList<int>>();
        const QRect anchor = windowHandle()->property(kSubmenuAnchorProperty).toRect();
        const Qt::Edges gravity = windowHandle()->property("_q_waylandPopupGravity").value<Qt::Edges>();
        const bool left = gravity.testFlag(Qt::LeftEdge);
        const bool right = gravity.testFlag(Qt::RightEdge);
        if (shadow.size() != 4 || !anchor.isValid() || left == right)
            return; // Other styles / Qt paths retain their own positioning.
        // The root reserves Kvantum's shadow margin too when the theme casts
        // a rendered shadow (Frame::shadowDepth); only the difference is
        // corrected, which is nothing then. With "menu_shadow_compositor",
        // Kvantum reserves no margin and compensates for none, while the root
        // keeps its own (its shadow follows the pointer, which compositor
        // tiles can't); the difference is then negative, and the submenu is
        // drawn in by the root's margin.
        const auto *pointedStyle = dynamic_cast<const PointedMenu::Style *>(proxy);
        const int rootMargin = pointedStyle ? pointedStyle->frame.shadowDepth : 0;
        const int margin = shadow[left ? 0 : 2] - rootMargin;
        if (margin == 0)
            return;

        m_originalSubmenuAnchor = anchor;
        m_adjustedSubmenuAnchor = anchor.translated(left ? -margin : margin, 0);
        windowHandle()->setProperty(kSubmenuAnchorProperty, m_adjustedSubmenuAnchor);
    }

    void hideEvent(QHideEvent *e) override
    {
        // Restore our input so reopening cannot accumulate a correction, even
        // if the style leaves its previous anchor in place on the next Show.
        if (m_originalSubmenuAnchor.isValid()) {
            if (windowHandle()
                && windowHandle()->property(kSubmenuAnchorProperty).toRect() == m_adjustedSubmenuAnchor)
                windowHandle()->setProperty(kSubmenuAnchorProperty, m_originalSubmenuAnchor);
            m_originalSubmenuAnchor = {};
        }
        QMenu::hideEvent(e);
    }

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

            // glyph layers are static for this menu instance; cache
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
    static constexpr char kSubmenuAnchorProperty[] = "_q_waylandPopupAnchorRect";
    QRect m_originalSubmenuAnchor;
    QRect m_adjustedSubmenuAnchor;
    QHash<const QAction *, QImage> m_glyphCache;
};

// A header or item image: a data: URI or a local file:// URL (the dock's
// cached icon masters).
static QPixmap pixmapFromDataUri(const QString &uri)
{
    if (uri.startsWith(QStringLiteral("file://")))
        return QPixmap(QUrl(uri).toLocalFile());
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
    if (spec.startsWith(QStringLiteral("data:")) || spec.startsWith(QStringLiteral("file://"))) {
        const QPixmap pixmap = pixmapFromDataUri(spec);
        return pixmap.isNull() ? QIcon() : QIcon(pixmap);
    }
    return QIcon::fromTheme(spec);
}

// Group subtitles inside a submenu ("Places" / "Remote" / "Devices"): macOS
// section-header look — smaller than the entries, tracked out a touch, and
// drawn with the same "Mac white" subdued glyph treatment as the Recents path
// details, so they read as structure rather than pickable rows.
constexpr qreal kSectionFontScale = 0.9;
constexpr qreal kSectionLetterSpacingPx = 0.3;
// Fractional so the glyph left edge lands on Kvantum's item-label x at 2x
// scale (measured off the composited menu; 12 sat ~1.5 logical px left of it).
constexpr qreal kSectionLeftInset = 13.5;
constexpr int kSectionTopPad = 4;
constexpr int kSectionBottomPad = 4;

static QFont sectionFont(const QFont &base)
{
    QFont font = detailFont(base); // clears the styleName pin so the weight applies
    font.setWeight(QFont::Bold);
    font.setPointSizeF(font.pointSizeF() * kSectionFontScale);
    font.setLetterSpacing(QFont::AbsoluteSpacing, kSectionLetterSpacingPx);
    return font;
}

class SectionLabel : public QWidget
{
public:
    SectionLabel(const QString &text, QWidget *parent)
        : QWidget(parent), m_text(text)
    {
    }

    QSize sizeHint() const override
    {
        const QFontMetrics fm(sectionFont(font()));
        const int inset = static_cast<int>(std::ceil(kSectionLeftInset));
        const int width =
            inset + std::min(fm.horizontalAdvance(m_text), kMenuLabelMaxWidth) + inset;
        return QSize(width, kSectionTopPad + fm.height() + kSectionBottomPad);
    }

protected:
    void paintEvent(QPaintEvent *) override
    {
        const qreal dpr = devicePixelRatioF();
        if (m_glyphs.isNull() || m_dpr != dpr) {
            const QFont f = sectionFont(font());
            m_glyphs = detailGlyphImage(
                f, QFontMetrics(f).elidedText(m_text, Qt::ElideRight, kMenuLabelMaxWidth), dpr);
            m_dpr = dpr;
        }
        QPainter painter(this);
        painter.drawImage(QPointF(kSectionLeftInset, kSectionTopPad), m_glyphs);
    }

private:
    QString m_text;
    QImage m_glyphs;
    qreal m_dpr = 0.0;
};

// The width of the margins Kvantum reserves inside a menu's surface, round the
// menu itself: its "menu_shadow" property, [left, top, right, bottom].
static int kvantumMenuMarginWidth()
{
    const QStyle *style = qApp->style();
    if (const auto *proxy = qobject_cast<const QProxyStyle *>(style))
        style = proxy->baseStyle();
    const QList<int> margins = style ? style->property("menu_shadow").value<QList<int>>() : QList<int>();
    return margins.size() == 4 ? std::max(0, margins.at(0)) + std::max(0, margins.at(2)) : 0;
}

static QWidgetAction *createSectionAction(QMenu *menu, const QString &label)
{
    auto *action = new QWidgetAction(menu);
    action->setDefaultWidget(new SectionLabel(label, menu));
    action->setEnabled(false);
    return action;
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

    // The menu is never narrower than the header: its left padding, the icon,
    // the title and as much padding on the right. QMenu sizes its column to
    // the widget's minimum size as well as its hint, so this holds where the
    // menu's own width would otherwise be just short of the header's.
    header->setMinimumWidth(header->sizeHint().width());

    action->setDefaultWidget(header);
    action->setEnabled(false);
    header->setEnabled(true);
    return action;
}

// NOTE — native-root submenu offset (cosmetic, deferred): the visible gap between a menu
// and its submenu is Kvantum's menu-shadow padding, which lives INSIDE both
// popup surfaces; with the shadow disabled in Kvantum the submenu sits flush.
// Position-compensation attempts that did NOT work on Wayland with the shadow
// on: a PM_SubMenuOverlap QProxyStyle override, a relative move on
// QEvent::Show (xdg_popup already placed), and a pre-show move on the first
// hidden-geometry pass (positioner still wins). Details in
// docs/context-menu.md. The optional pointed root reserves the theme's
// rendered-shadow margin as Kvantum does (DockMenu::shadowMargin); where it has
// less, its submenus take back the difference from Kvantum's parent-shadow
// anchor compensation in DetailMenu::showEvent, preserving the visible overlap.

// A QMenu that dismisses itself when its window loses activation (i.e. the user
// clicked/focused something else). We only act after it has been activated once,
// so the initial map doesn't self-close. Submenus complicate this: a child
// popup takes the keyboard/pointer grab, which deactivates THIS window — that
// is browsing, not leaving, so the dismiss is suppressed while any submenu is
// open and re-evaluated once the child closes (see submenu hooks in buildItems).
static void publishRootInset(const PointedMenu::Frame &frame, qreal scale, bool wait = false);
// The scale the root's inset was last published at: the window's own, once a
// root has painted (DockMenu::paintPointedFrame), else 0.
static qreal g_rootInsetScale = 0;

class DockMenu : public DetailMenu
{
public:
    bool seenActive = false;
    int paints = 0;
    int openSubmenus = 0;

    PointedMenu::Arrow arrow;
    qreal arrowCenter = 0;
    int screenLeft = 0;
    int screenTop = 0;
    int screenWidth = 0;
    int screenHeight = 0;

    // Tooltip obstruction (menuzone.h): the session token the zone reports
    // carry, and the tooltip band's top as a distance from the screen bottom.
    QString token;
    double tooltipTop = std::numeric_limits<double>::infinity();

    void setArrowAnchor(double offset)
    {
        if (!PointedMenu::Style::pointed(this) || !std::isfinite(offset))
            return;
        arrowCenter = screenWidth / 2.0 + offset - screenLeft;
        update();
    }

    // Coalesce every show, hide, move and resize of this menu's surfaces into
    // one zone check once events settle.
    void queueZone()
    {
        if (m_zoneQueued)
            return;
        m_zoneQueued = true;
        QTimer::singleShot(0, this, [this]() {
            m_zoneQueued = false;
            reportZone();
        });
    }

    // One {"token","zone":[[left,right],...]} line whenever the covered spans
    // change. A closed root reports nothing more: its result line follows.
    void reportZone()
    {
        if (!isVisible())
            return;
        // Qt does not know where a layer surface sits on screen, so its root
        // is at `screenLeft/Top` here. Popups sit at their parent's Qt
        // position plus the offset the compositor configured, flips and
        // slides included, so their offset from the root carries over.
        const QPoint origin(screenLeft, screenTop);
        QList<QRect> bodies{QRect(origin, size()).marginsRemoved(
            PointedMenu::Style::pointed(this)
                ? QMargins(shadowMargin(), shadowMargin(), shadowMargin(), shadowMargin())
                : MenuZone::shadow(this))};
        for (const QMenu *sub : findChildren<QMenu *>()) {
            if (sub->isVisible()) {
                const QPoint offset = sub->geometry().topLeft() - geometry().topLeft();
                bodies << QRect(origin + offset, sub->size()).marginsRemoved(MenuZone::shadow(sub));
            }
        }
        const QJsonObject out{
            {QStringLiteral("token"), token},
            {QStringLiteral("zone"),
             MenuZone::spans(bodies, QSize(screenWidth, screenHeight), tooltipTop)}};
        const QByteArray line = QJsonDocument(out).toJson(QJsonDocument::Compact);
        if (line == m_reportedZone)
            return;
        m_reportedZone = line;
        std::cout << line.toStdString() << std::endl;
        hoverDebug(QStringLiteral("zone %1").arg(QString::fromUtf8(line)));
    }

    const PointedMenu::Frame &frame() const
    {
        return static_cast<const PointedMenu::Style *>(style())->frame;
    }

    // The margin round the body that holds its shadow (Frame::shadowDepth):
    // the root reserves it inside its surface as Kvantum does inside every
    // menu, so the two cast the same shadow and Kvantum's submenu placement
    // holds as it is.
    int shadowMargin() const
    {
        return PointedMenu::Style::pointed(this) ? frame().shadowDepth : 0;
    }

    QSize bodyBox() const
    {
        const int m = shadowMargin();
        return size().shrunkBy(QMargins(m, m, m, m));
    }

    // The body's box on whole device pixels at `scale`, as Kvantum places a
    // menu's edges: the shadow margin, the box inside it and the body's inset
    // in that box, each rounded to device pixels and given back in logical
    // ones. Unrounded, a 1px inset is 1.5 device pixels at a scale of 1.5, and
    // the ring and the rim along the edge were spread over two pixels each.
    struct DeviceBox {
        qreal margin;
        QSizeF box;
        qreal inset;
    };
    DeviceBox deviceBox(qreal scale) const
    {
        const int m = shadowMargin();
        const int left = qRound(m * scale);
        const int right = qRound((width() - m) * scale);
        const int bottom = qRound((height() - m) * scale);
        const int inset = std::max(1, qRound(PointedMenu::bodyInset * scale));
        return {left / scale, QSizeF((right - left) / scale, (bottom - left) / scale), inset / scale};
    }

    // bodyOutline() on whole device pixels (deviceBox), for painting.
    PointedMenu::Outline deviceBodyOutline(qreal scale) const
    {
        const DeviceBox d = deviceBox(scale);
        auto shape = PointedMenu::outline(d.box, arrow, frame().radius, arrowCenter - d.margin,
                                          d.inset, frame().k);
        shape.path.translate(d.margin, d.margin);
        shape.center += d.margin;
        return shape;
    }

    // The body and pointer's outline on the surface, inside the shadow margin.
    PointedMenu::Outline bodyOutline(qreal inset = PointedMenu::bodyInset) const
    {
        const int m = shadowMargin();
        auto shape = PointedMenu::outline(bodyBox(), arrow, frame().radius, arrowCenter - m, inset, frame().k);
        shape.path.translate(m, m);
        shape.center += m;
        return shape;
    }

    // The body (Frame::glass) as tooltippaint renders it -- the Grid panel's
    // painter with its pointer, fed the Kvantum theme's glass keys -- and the
    // shadow round it, as Kvantum renders a menu's (Frame::shadow*). The
    // light is added past the fill's alpha, so nothing is composited under
    // it: the shadow is copied onto the cleared surface with the body cut out
    // of it, and the body drawn into that hole. Cached until the size, scale
    // or arrow move: every hover repaints the frame.
    QImage m_glass, m_shadow;
    QSize m_frameSize;
    qreal m_frameScale = 0;
    qreal m_frameArrow = std::numeric_limits<qreal>::quiet_NaN();

    void refreshFrameImages()
    {
        const qreal scale = devicePixelRatioF();
        if (m_frameSize == size() && m_frameScale == scale && m_frameArrow == arrowCenter)
            return;
        m_frameSize = size();
        m_frameScale = scale;
        m_frameArrow = arrowCenter;
        const PointedMenu::Frame &f = frame();
        m_shadow = f.shadowDepth > 0 ? renderShadow(f, scale) : QImage();
        m_glass = f.glass ? renderGlass(f, scale) : QImage();
    }

    QImage renderShadow(const PointedMenu::Frame &f, qreal scale) const
    {
        const QSize device = (QSizeF(size()) * scale).toSize();
        QImage shape(device, QImage::Format_ARGB32_Premultiplied);
        shape.fill(Qt::transparent);
        {
            QPainter p(&shape);
            p.setRenderHint(QPainter::Antialiasing);
            p.scale(scale, scale);
            p.fillPath(deviceBodyOutline(scale).path, Qt::black);
        }
        QImage img(device, QImage::Format_ARGB32_Premultiplied);
        img.fill(Qt::transparent);
        {
            QPainter p(&img);
            p.drawImage(QPoint(qRound(f.shadowX * scale), qRound(f.shadowY * scale)), shape);
        }
        blurAlpha(img, std::max(1, qRound(f.shadowRadius * scale)));
        {
            QPainter p(&img);
            p.setCompositionMode(QPainter::CompositionMode_SourceIn);
            p.fillRect(img.rect(), f.shadowColor);
            // Cut the body out, so a translucent body isn't darkened by it.
            p.setCompositionMode(QPainter::CompositionMode_DestinationOut);
            p.drawImage(QPoint(0, 0), shape);
        }
        img.setDevicePixelRatio(scale);
        return img;
    }

    QImage renderGlass(const PointedMenu::Frame &f, qreal scale) const
    {
        const DeviceBox d = deviceBox(scale);
        // The painter sizes its image as ceil(width * scale): the box is a
        // whole number of device pixels, which a rounding error past it would
        // make a pixel wider.
        const QSizeF box(d.box.width() - 1e-4 / scale, d.box.height() - 1e-4 / scale);
        tooltip::Shape shape;
        shape.radius = f.radius;
        shape.k = f.k;
        shape.arrowHeight = arrow.height;
        shape.arrowHalf = arrow.half;
        shape.shoulder = arrow.shoulder;
        shape.tipRadius = arrow.tipRadius;
        shape.inset = d.inset;
        tooltip::Paint paint;
        paint.outline = tooltip::OutlineStyle::Glass;
        paint.fillRgb[0] = f.fill.redF();
        paint.fillRgb[1] = f.fill.greenF();
        paint.fillRgb[2] = f.fill.blueF();
        paint.fillOpacity = f.fill.alphaF();
        paint.glass.deepDepth = f.glowDepth;
        paint.glass.deepLight = f.glowLight;
        paint.glass.rimDepth = f.rimDepth;
        paint.glass.rimLight = f.rimLight;
        // The ring is a whole number of device pixels wide, with its opacity
        // reduced by as much as the rounding widened it, as Kvantum draws a
        // menu's outlines, so that a fractional width is a real hairline.
        const int ringPixels = f.outerWidth > 0 ? std::max(1, qRound(f.outerWidth * scale)) : 0;
        paint.glass.outerWidth = ringPixels / scale;
        paint.glass.outerOpacity = ringPixels > 0
            ? f.outer.alphaF() * std::min(1.0, f.outerWidth * scale / ringPixels)
            : 0.0;
        paint.glass.outerPlusDarker = true;
        paint.glass.outerCenterStrength = f.outerCenterStrength;
        paint.glass.outerCornerReach = f.outerCornerReach;
        // The Grid panel's rules (light through the pointer, the plate's
        // corners and ring, Rex's bell light), with the ring inside the edge
        // as Kvantum draws a menu's, and the glow bending into the pointer.
        paint.continuousArrowLight = true;
        paint.plateRules = true;
        paint.bellRim = true;
        paint.ringInside = true;
        paint.pointerGlowFollowsOutline = true;
        paint.bellEnds = f.bellEnds;
        paint.sideRim = f.sideRim;
        paint.sideRimMiddle = f.sideRimMiddle;
        paint.sideRimCurve = f.sideRimCurve;
        paint.glowFalloff = f.glowFalloff;
        paint.lightRgba[0] = f.light.redF();
        paint.lightRgba[1] = f.light.greenF();
        paint.lightRgba[2] = f.light.blueF();
        paint.lightRgba[3] = f.light.alphaF();
        QImage img;
        tooltip::render(img, box.width(), box.height(), scale, shape, paint,
                        arrowCenter - d.margin - box.width() / 2.0);
        img.setDevicePixelRatio(scale);
        return img;
    }

    // Where the body is, for Kvantum, which shapes a highlight after the menu
    // it sits in (its "menu_highlight_concentric" nests the highlight's
    // corners in the menu's) and can't tell the body from the surface, which
    // also holds the shadow margin and the pointer. Its body is the rounded
    // rectangle of bodyOutline(), without the pointer below it.
    void publishBodyRect()
    {
        const int m = shadowMargin();
        const qreal inset = PointedMenu::bodyInset;
        const QRect body(QPoint(qRound(m + inset), qRound(m + inset)),
                         QPoint(qRound(width() - m - inset) - 1,
                                qRound(height() - m - arrow.height - inset) - 1));
        if (property("_kv_menu_body").toRect() != body)
            setProperty("_kv_menu_body", body);
    }

    void paintPointedFrame()
    {
        if (!PointedMenu::Style::pointed(this))
            return;
        const auto &frame = this->frame();
        const auto outer = bodyOutline();
        publishBodyRect();
        refreshFrameImages();
        // The inset published at show time was rounded at the last root's
        // scale; this one's is only known now that it paints. Waited for, as
        // this paint's buffer is committed once it returns: the effect has the
        // inset before the frame it shapes, not a frame after it.
        if (m_frameScale != g_rootInsetScale)
            publishRootInset(frame, m_frameScale, true);
        QPainter painter(this);
        painter.setRenderHint(QPainter::Antialiasing);
        painter.save();
        painter.setCompositionMode(QPainter::CompositionMode_Source);
        if (!m_shadow.isNull())
            painter.drawImage(QPointF(0, 0), m_shadow);
        if (!m_glass.isNull()) {
            // Into the shadow's hole, which is clear but for its antialiased
            // rim: Source would wipe that rim, and the shadow is black, so
            // the light can't overflow a channel over it.
            if (!m_shadow.isNull())
                painter.setCompositionMode(QPainter::CompositionMode_SourceOver);
            const qreal at = deviceBox(m_frameScale).margin; // on a device pixel
            painter.drawImage(QPointF(at, at), m_glass);
        }
        painter.restore();
        if (!frame.glass) {
            const auto inner = bodyOutline(2);
            painter.setBrush(frame.fill);
            painter.setPen(frame.outerWidth > 0 ? QPen(frame.outer, frame.outerWidth) : QPen(Qt::NoPen));
            painter.drawPath(outer.path);
            if (frame.innerWidth > 0) {
                painter.setBrush(Qt::NoBrush);
                painter.setPen(QPen(frame.inner, frame.innerWidth));
                painter.drawPath(inner.path);
            }
        }
        if (windowHandle()) {
            windowHandle()->setMask(QRegion(outer.path.toFillPolygon().toPolygon()));
            // The effect recognises the root by this full-surface region
            // (Window::updateBlurRegion) and mines the pointer's centre from
            // it; the published inset (publishSurfaceShape) shrinks its mask
            // onto the body inside the shadow margin.
            KWindowEffects::enableBlurBehind(windowHandle(), true,
                                             PointedMenu::blurMetadata(size(), arrow, outer));
        }
    }

    // Tracing only: which pointer/activation events this window is actually handed,
    // so "the menu never highlights a row" can be told apart from "it highlights the
    // wrong one". Moves are throttled; everything else is an edge.
    void traceEvent(QEvent *e)
    {
        const QEvent::Type t = e->type();
        const bool move = t == QEvent::MouseMove || t == QEvent::HoverMove;
        static qint64 lastMove = 0;
        const qint64 now = QDateTime::currentMSecsSinceEpoch();
        if (move && now - lastMove < 250)
            return;
        switch (t) {
        case QEvent::Enter:
        case QEvent::Leave:
        case QEvent::HoverEnter:
        case QEvent::HoverLeave:
        case QEvent::MouseMove:
        case QEvent::HoverMove:
        case QEvent::WindowActivate:
        case QEvent::WindowDeactivate:
        case QEvent::Show:
        case QEvent::Hide:
            if (move)
                lastMove = now;
            hoverDebug(QStringLiteral("event %1 active=%2 underMouse=%3 activeAction=%4")
                           .arg(int(t))
                           .arg(isActiveWindow())
                           .arg(underMouse())
                           .arg(activeAction() ? activeAction()->text() : QStringLiteral("-")));
            break;
        default:
            break;
        }
    }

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
        paintPointedFrame();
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
        if (hoverDebugEnabled())
            traceEvent(e);
        if (e->type() == QEvent::WindowActivate) {
            seenActive = true;
        } else if (e->type() == QEvent::WindowDeactivate && seenActive && !g_noFocusDismiss) {
            if (openSubmenus == 0 && !QApplication::activePopupWidget())
                hide();
        }
        return DetailMenu::event(e);
    }
    // Installed on every submenu (buildItems): they are separate popup
    // surfaces, placed by the compositor after they show.
    bool eventFilter(QObject *watched, QEvent *e) override
    {
        switch (e->type()) {
        case QEvent::Show:
        case QEvent::Hide:
        case QEvent::Move:
        case QEvent::Resize:
            queueZone();
            break;
        default:
            break;
        }
        return DetailMenu::eventFilter(watched, e);
    }

private:
    bool m_zoneQueued = false;
    QByteArray m_reportedZone;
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
        if (type == QLatin1String("section")) {
            menu->addAction(
                createSectionAction(menu, o.value(QStringLiteral("label")).toString()));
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
            sub->installEventFilter(root);
            setElidedActionText(sub->menuAction(), label);
            // Same translucent + Kvantum treatment as the root; the popup is a
            // child surface of the layer window, KWin blurs it like any menu.
            sub->setAttribute(Qt::WA_TranslucentBackground);
            // The width limit is for the menu, not for the margin Kvantum
            // reserves round it in its surface (its shadow, or with a
            // compositor-drawn shadow only a clearance from screen edges).
            sub->setMaximumWidth(kMenuMaxWidth + kvantumMenuMarginWidth());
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

// One open menu. Sessions are per-request; the current one is superseded by a
// new spec (its report line still goes out, with its own token, and the dock's
// frontend drops it as stale) or closed by {"op":"dismiss"}.
struct MenuSession
{
    DockMenu *menu = nullptr;
    QString chosen;
    QString token;
};
static MenuSession *g_session = nullptr;

// Print the session's result line and destroy it. Queued from aboutToHide (so
// the pick path's triggered handler has set `chosen` by the time we run).
static void reportAndDestroy(MenuSession *s)
{
    if (g_session == s)
        g_session = nullptr;
    const QJsonObject out{{QStringLiteral("token"), s->token},
                          {QStringLiteral("id"), s->chosen}};
    std::cout << QJsonDocument(out).toJson(QJsonDocument::Compact).toStdString() << std::endl;
    std::cout.flush();
    s->menu->deleteLater();
    delete s;
}

// Hand the blur effect the shape the theme paints: the corners' superellipse
// exponent for this helper's class -- the pointed root and, with the effect's
// MenuSquircle, the submenus -- and, for the root alone, the inset of its body
// in its surface, its shadow margin included: the pointed mask is measured
// from the whole surface. The root is a "dock" layer surface, so the typed
// "@dock" key reaches it and not the submenus, which share the class and
// must keep their own mask: kind "inherit" leaves every mask kind alone.
// Sent on every pointed show, without waiting, so a restarted effect (which
// forgets published shapes) is caught up by the next menu.
// `wait` blocks until KWin has taken the shape, for at most a quarter second
// should it not answer; KWin never waits on this helper, so it can't deadlock.
static void publishShape(const PointedMenu::Frame &frame, const QString &key, double inset,
                         bool wait = false)
{
    QDBusMessage call = QDBusMessage::createMethodCall(
        QStringLiteral("org.kde.KWin"), QStringLiteral("/org/kde/KWin/Effects/BetterBlurDX"),
        QStringLiteral("org.kde.KWin.Effects.BetterBlurDX"), QStringLiteral("setSurfaceShape"));
    call << key << QStringLiteral("inherit") << -1.0 << PointedMenu::squircleExponent(frame.k)
         << -1.0 << inset;
    if (wait)
        QDBusConnection::sessionBus().call(call, QDBus::Block, 250);
    else
        QDBusConnection::sessionBus().send(call);
}

// The body's inset as the root paints it, on whole device pixels at `scale`
// (DockMenu::deviceBox), so that the mask meets the ring exactly.
static void publishRootInset(const PointedMenu::Frame &frame, qreal scale, bool wait)
{
    g_rootInsetScale = scale;
    publishShape(frame, QStringLiteral("surfboard-menu@dock"),
                 PointedMenu::surfaceBodyInset(frame.shadowDepth, scale), wait);
}

static void publishSurfaceShape(const PointedMenu::Frame &frame)
{
    publishShape(frame, QStringLiteral("surfboard-menu"), -1.0);
    // At the scale the last root painted at, which the next one is all but
    // certain to share; the screen's ratio is only a first guess, as on
    // Wayland it is the output's whole scale and not the window's fractional
    // one. A root painting at another scale publishes its own.
    publishRootInset(frame, g_rootInsetScale > 0 ? g_rootInsetScale
                            : QGuiApplication::primaryScreen()
                                ? QGuiApplication::primaryScreen()->devicePixelRatio()
                                : 1.0);
}

static void showMenu(const QJsonObject &spec)
{
    if (g_session)
        g_session->menu->hide(); // supersede: its report fires from aboutToHide

    const double offsetX = spec.value(QStringLiteral("offsetX")).toDouble();
    const double bottom = spec.value(QStringLiteral("bottom")).toDouble();
    const QJsonArray items = spec.value(QStringLiteral("items")).toArray();

    const QRect sr = QGuiApplication::primaryScreen()->geometry();
    const QString kind = spec.value(QStringLiteral("kind")).toString();
    const bool pointed = (kind == QLatin1String("icon") || kind == QLatin1String("dock"))
        && spec.value(QStringLiteral("arrow")).isObject();
    if (pointed && !g_pointedStyleInstalled) {
        const auto frame = PointedMenu::Frame::fromTheme();
        qApp->setStyle(new PointedMenu::Style(qApp->style(), frame));
        g_pointedStyleInstalled = true;
    }
    const PointedMenu::Frame *frame =
        pointed ? &static_cast<const PointedMenu::Style *>(qApp->style())->frame : nullptr;
    if (frame)
        publishSurfaceShape(*frame);

    auto *s = new MenuSession;
    g_session = s;
    s->token = spec.value(QStringLiteral("token")).toString();
    s->menu = new DockMenu;
    DockMenu &menu = *s->menu;
    g_childPopupDone = false; // no stale compositor-dismiss flag across menus

    if (pointed) {
        menu.setProperty(PointedMenu::property, true);
        menu.arrow = PointedMenu::Arrow::fromJson(spec.value(QStringLiteral("arrow")).toObject());
        menu.setContentsMargins(0, 0, 0, static_cast<int>(std::ceil(menu.arrow.height)));
    }

    menu.setWindowFlags(Qt::Window | Qt::FramelessWindowHint);
    // The width limits are for the body: the root's surface also holds its
    // shadow margin on both sides (Frame::shadowDepth), which a deep shadow
    // makes wide enough to squeeze the rows under the limit and cut them off.
    const int shadowMarginWidth = frame ? 2 * frame->shadowDepth : 0;
    menu.setMinimumWidth(kMenuMinWidth + shadowMarginWidth);
    menu.setMaximumWidth(kMenuMaxWidth + shadowMarginWidth);
    // Kvantum paints the menu frame translucent by design; KWin's blur effect
    // frosts any translucent surface, giving the native look. (The dock excludes
    // this class from blur *inversion* lists so it IS blurred.)
    menu.setAttribute(Qt::WA_TranslucentBackground);
    auto *activeWindowIndicatorGroup = new QActionGroup(&menu);
    activeWindowIndicatorGroup->setExclusive(true);
    // Named exclusive groups (spec `radio: "<group>"`) live in MenuBuild: an
    // exclusive QActionGroup makes the menu draw a radio indicator, which
    // Kvantum styles as a boxless checkmark (macOS-like) — right for mutually-
    // exclusive options like the launch bounce variant, vs a checkbox for
    // independent toggles.
    MenuBuild build{&menu, qApp, &s->chosen, activeWindowIndicatorGroup, {}};
    buildItems(&menu, items, build);

    // Size the menu, then anchor bottom-left with margins so its bottom edge sits
    // `bottom` px above the screen bottom and it's centred on the icon (opens up).
    menu.ensurePolished();
    menu.adjustSize();
    const QSize sz = menu.size();
    // A root with a shadow margin (Frame::shadowDepth) places its body, not
    // its surface: the surface reaches the margin further out on every side,
    // so the pointer's tip still lands `bottom` above the screen edge and the
    // body keeps its 10px from the sides. Its shadow runs off them: the
    // surface's margins go negative there. Held on screen, a deep margin
    // (Rancho's is 74px) kept the body that far in at the row's ends, and the
    // pointer, stopped at the body's corner, missed the end icons' centres.
    const int shadowMargin = frame ? frame->shadowDepth : 0;
    const int edge = 10 - shadowMargin;
    int left = sr.width() / 2 + static_cast<int>(offsetX) - sz.width() / 2;
    left = std::clamp(left, edge, std::max(edge, sr.width() - sz.width() - edge));
    // Keep the clamp valid even if a future contributor makes the root taller
    // than the screen. Window activations are paginated before they reach us,
    // but std::clamp with hi < lo is undefined regardless of the source.
    int bottomMargin = std::clamp(static_cast<int>(bottom) - shadowMargin, edge,
                                  std::max(edge, sr.height() - sz.height() - edge));

    menu.screenLeft = left;
    menu.screenTop = sr.height() - bottomMargin - sz.height();
    menu.screenWidth = sr.width();
    menu.screenHeight = sr.height();
    menu.setArrowAnchor(spec.value(QStringLiteral("arrowOffsetX")).toDouble(offsetX));
    menu.token = s->token;
    // Without the band (direct helper clients), every surface counts.
    const double tooltipTop = spec.value(QStringLiteral("tooltipTop")).toDouble(-1);
    if (std::isfinite(tooltipTop) && tooltipTop >= 0)
        menu.tooltipTop = tooltipTop;

    menu.winId(); // realise the platform window so LayerShellQt can wrap it
    if (auto *ls = LayerShellQt::Window::get(menu.windowHandle())) {
        ls->setLayer(LayerShellQt::Window::LayerOverlay);
        ls->setAnchors(LayerShellQt::Window::Anchors(
            LayerShellQt::Window::AnchorBottom | LayerShellQt::Window::AnchorLeft));
        ls->setMargins(QMargins(left, 0, 0, bottomMargin));
        ls->setExclusiveZone(-1);
        ls->setKeyboardInteractivity(LayerShellQt::Window::KeyboardInteractivityExclusive);
        // KWin types a layer surface from its namespace, and anything it does not
        // recognise is WindowType::Normal — which lands the menu in Overview /
        // Present Windows' window heap and lets Show Desktop fling it to a corner
        // (a dismissed menu still flashed one restored frame on the way back).
        // "dock" is the panel treatment: left where it is, dismissed on its own
        // terms. Costs kinetic_scale's scale-in, which skips dock-type windows.
        ls->setScope(QStringLiteral("dock"));
    }

    // Any hide (item pick / Escape / focus-out / dismiss op) reports + frees
    // the session; the queued call runs after the triggered handler, so
    // `chosen` is set by then.
    QObject::connect(&menu, &QMenu::aboutToHide, &menu,
                     [s]() { QTimer::singleShot(0, qApp, [s]() { reportAndDestroy(s); }); });

    menu.show(); // blur is kicked from DockMenu::paintEvent (first real frame)
    menu.reportZone(); // the dock hides every tooltip until this first report
}

static void handleRequest(const QByteArray &line)
{
    const QJsonObject request = QJsonDocument::fromJson(line).object();
    if (request.value(QStringLiteral("op")).toString() == QLatin1String("anchor")) {
        if (g_session && g_session->menu->isVisible()
            && request.value(QStringLiteral("token")).toString() == g_session->token
            && request.value(QStringLiteral("arrowOffsetX")).isDouble())
            g_session->menu->setArrowAnchor(request.value(QStringLiteral("arrowOffsetX")).toDouble());
        return; // An anchor update never opens a menu.
    }
    if (request.value(QStringLiteral("op")).toString() == QLatin1String("dismiss")) {
        if (g_session)
            g_session->menu->hide();
        return;
    }
    showMenu(request);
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
    g_noFocusDismiss = qEnvironmentVariableIntValue("SURFBOARD_MENU_NO_FOCUS_DISMISS") != 0;

    fcntl(STDIN_FILENO, F_SETFL, fcntl(STDIN_FILENO, F_GETFL) | O_NONBLOCK);
    static std::string buffer;
    QSocketNotifier notifier(STDIN_FILENO, QSocketNotifier::Read);
    QObject::connect(&notifier, &QSocketNotifier::activated, &app, [&app] {
        char chunk[4096];
        for (;;) {
            const ssize_t n = read(STDIN_FILENO, chunk, sizeof chunk);
            if (n > 0) {
                buffer.append(chunk, static_cast<size_t>(n));
                continue;
            }
            if (n < 0 && (errno == EAGAIN || errno == EWOULDBLOCK))
                break;
            if (n < 0 && errno == EINTR)
                continue;
            app.quit(); // EOF or hard error: the dock is gone
            return;
        }
        size_t start = 0;
        for (size_t nl; (nl = buffer.find('\n', start)) != std::string::npos; start = nl + 1) {
            const QByteArray line(buffer.data() + start, static_cast<int>(nl - start));
            if (!line.trimmed().isEmpty())
                handleRequest(line);
        }
        buffer.erase(0, start);
    });

    return app.exec();
}
