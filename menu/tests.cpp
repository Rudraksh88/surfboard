// Exercise the real root widget and request handler without a Wayland session.
#define main menuHelperMain
#include "main.cpp"
#undef main

#include <cstdlib>
#include <sstream>

static void check(bool condition, const char *message)
{
    if (!condition) {
        std::cerr << message << std::endl;
        std::exit(1);
    }
}

static void populate(QMenu &menu)
{
    menu.setWindowFlags(Qt::Window | Qt::FramelessWindowHint);
    menu.setMinimumWidth(kMenuMinWidth);
    menu.setAttribute(Qt::WA_TranslucentBackground);
    menu.addAction(QStringLiteral("Open window"));
    menu.addAction(QStringLiteral("Keep in dock"))->setCheckable(true);
    menu.addSeparator();
    menu.addAction(QStringLiteral("Close window"));
    menu.ensurePolished();
    menu.adjustSize();
}

static void checkSubmenuAnchors()
{
    // Model the metadata supplied by Kvantum's Show filter. Asymmetric shadow
    // margins expose using the child's edge instead of the parent's edge.
    auto *baseStyle = qobject_cast<QProxyStyle *>(qApp->style())->baseStyle();
    const QVariant previousShadow = baseStyle->property("menu_shadow");
    baseStyle->setProperty("menu_shadow", QVariant::fromValue(QList<int>{7, 9, 11, 13}));
    const QRect original(100, 40, 1, 1);
    for (bool pointed : {false, true}) {
        QMenu parent;
        parent.setProperty(PointedMenu::property, pointed);
        for (bool left : {false, true}) {
            DetailMenu child(&parent);
            populate(child);
            child.winId();
            const Qt::Edges gravity = Qt::BottomEdge | (left ? Qt::LeftEdge : Qt::RightEdge);
            child.windowHandle()->setProperty("_q_waylandPopupAnchorRect", original);
            child.windowHandle()->setProperty("_q_waylandPopupGravity", QVariant::fromValue(gravity));
            child.windowHandle()->setProperty("_q_waylandPopupConstraintAdjustment", 3u);
            // A root with a shadow margin of its own corrects the anchor by
            // the difference between the opening side's shadow and that
            // margin, either way: a negative one (a compositor-drawn Kvantum
            // shadow, which reserves nothing) draws the submenu in.
            const int rootMargin =
                dynamic_cast<const PointedMenu::Style *>(qApp->style())->frame.shadowDepth;
            const int difference = (left ? 7 : 11) - rootMargin;
            const QRect expected = original.translated(pointed ? (left ? -difference : difference) : 0, 0);
            for (int opening = 0; opening < 2; ++opening) {
                child.show();
                check(child.windowHandle()->property("_q_waylandPopupAnchorRect").toRect() == expected,
                      "Only pointed parents should change the anchor, using the opening side's shadow");
                check(child.windowHandle()->property("_q_waylandPopupGravity").value<Qt::Edges>() == gravity
                          && child.windowHandle()->property("_q_waylandPopupConstraintAdjustment").toUInt() == 3u,
                      "Overlap correction must preserve popup direction and screen constraints");
                child.hide();
                check(child.windowHandle()->property("_q_waylandPopupAnchorRect").toRect() == original,
                      "Reopening a submenu must not accumulate an anchor offset");
            }
            // Grandchildren have native parents even when the root is pointed.
            DetailMenu grandchild(&child);
            populate(grandchild);
            grandchild.winId();
            grandchild.windowHandle()->setProperty("_q_waylandPopupAnchorRect", original);
            grandchild.windowHandle()->setProperty("_q_waylandPopupGravity", QVariant::fromValue(gravity));
            grandchild.show();
            check(grandchild.windowHandle()->property("_q_waylandPopupAnchorRect").toRect() == original,
                  "Nested native submenus must retain their anchor");
            grandchild.hide();

            child.windowHandle()->setProperty("_q_waylandPopupAnchorRect", QVariant());
            child.show();
            check(!child.windowHandle()->property("_q_waylandPopupAnchorRect").isValid(),
                  "Styles without Wayland anchor metadata must keep their normal placement");
            child.hide();
        }
    }
    baseStyle->setProperty("menu_shadow", previousShadow);
}

static void checkZoneSpans()
{
    // A root centred on its icon 110px above the screen bottom, one submenu
    // slid down to the screen edge beside it and one that ends above the band.
    const QSize screen(1920, 1200);
    const QList<QRect> bodies{QRect(830, 834, 260, 256), QRect(1078, 850, 95, 340),
                              QRect(1078, 889, 86, 98)};
    check(MenuZone::spans(bodies, screen, 152)
              == QJsonArray({QJsonArray{-130, 130}, QJsonArray{118, 213}}),
          "Only surfaces reaching into the tooltip band may hide tooltips");
    check(MenuZone::spans(bodies, screen, 110) == QJsonArray({QJsonArray{118, 213}}),
          "A body ending exactly at the band's top clears it");
    check(MenuZone::spans(bodies, screen, std::numeric_limits<double>::infinity()).size() == 3,
          "Without a band every surface counts");
}

// Every stdout line the helper prints while `run` executes.
template <typename Run>
static QStringList printed(Run run)
{
    std::ostringstream capture;
    std::streambuf *previous = std::cout.rdbuf(capture.rdbuf());
    run();
    std::cout.rdbuf(previous);
    return QString::fromStdString(capture.str()).split(QLatin1Char('\n'), Qt::SkipEmptyParts);
}

static void checkZoneReports()
{
    const auto open = [](const char *token, double tooltipTop) {
        const QJsonObject spec{{"token", token}, {"kind", "icon"}, {"offsetX", 0}, {"bottom", 110},
                               {"tooltipTop", tooltipTop},
                               {"items", QJsonArray{QJsonObject{{"id", "a"}, {"label", "Open"}}}}};
        handleRequest(QJsonDocument(spec).toJson(QJsonDocument::Compact));
    };
    const QStringList first = printed([&]() { open("zone-1", 152); });
    DockMenu *root = g_session->menu;
    const double centre = root->screenWidth / 2.0;
    const QMargins shadow = MenuZone::shadow(root);
    const QJsonArray span{root->screenLeft + shadow.left() - centre,
                          root->screenLeft + root->width() - shadow.right() - centre};
    const QJsonObject expected{{"token", "zone-1"}, {"zone", QJsonArray{span}}};
    check(first == QStringList{QString::fromUtf8(QJsonDocument(expected).toJson(QJsonDocument::Compact))},
          "Opening a menu must report the root's painted span at once");
    check(printed([&]() {
              root->reportZone();
              QApplication::processEvents();
          }).isEmpty(),
          "Unchanged spans must not be reported again");
    const QStringList superseded = printed([&]() {
        open("zone-2", 0);
        QApplication::processEvents();
    });
    check(superseded.contains(QStringLiteral(R"({"token":"zone-2","zone":[]})"))
              && superseded.contains(QStringLiteral(R"({"id":"","token":"zone-1"})")),
          "A menu clear of the band reports no spans; the superseded menu still reports its result");
    root = g_session->menu;
    check(printed([&]() {
              handleRequest(R"({"op":"dismiss"})");
              QApplication::processEvents();
              root->reportZone();
          }) == QStringList{QStringLiteral(R"({"id":"","token":"zone-2"})")},
          "A closed menu reports its result and no further spans");
    QApplication::processEvents();
}

int main(int argc, char **argv)
{
    // The root publishes its shape to KWin's blur effect as it paints; a
    // test run in a desktop session must not reshape the live dock menu.
    qputenv("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent/surfboard-menu-test");
    QApplication app(argc, argv);
    app.setQuitOnLastWindowClosed(false);
    g_noFocusDismiss = true;
    QSize ordinarySize;
    int nativeSideMargin = 0;
    const bool kvantum = app.style()->objectName().contains(QLatin1String("kvantum"), Qt::CaseInsensitive);
    {
        DetailMenu ordinary;
        populate(ordinary);
        ordinarySize = ordinary.size();
    }
    if (kvantum) {
        DetailMenu detached;
        detached.setAttribute(Qt::WA_X11NetWmWindowTypeMenu);
        populate(detached);
        nativeSideMargin = detached.actionGeometry(detached.actions().first()).left();
    }
    const auto frame = PointedMenu::Frame::fromTheme();
    app.setStyle(new PointedMenu::Style(app.style(), frame));
    g_pointedStyleInstalled = true;
    {
        DockMenu ordinary;
        populate(ordinary);
        check(ordinary.size() == ordinarySize, "Unmarked menus must retain native geometry");
    }

    DockMenu root;
    root.setProperty(PointedMenu::property, true);
    root.setContentsMargins(0, 0, 0, 8);
    populate(root);
    root.screenWidth = 1920;
    root.screenLeft = 830;
    root.setArrowAnchor(0);
    const QSize stableSize = root.size();
    const QRect firstRow = root.actionGeometry(root.actions().first());
    const QRect lastRow = root.actionGeometry(root.actions().last());
    // A theme with a rendered menu shadow puts its margin round the body.
    const int m = frame.shadowDepth;
    check(root.shadowMargin() == m && root.bodyBox() == root.size().shrunkBy(QMargins(m, m, m, m)),
          "The root must reserve the theme's shadow margin round its body");
    // The inset the effect's mask is measured by is where the root paints its
    // body, at fractional scales too: a 74px shadow at 1.5 is 111 device
    // pixels and the 1px inset 2 of them, so 113, not the 112.5 of 75.
    for (qreal scale : {1.0, 1.25, 1.5, 1.75, 2.0}) {
        const auto d = root.deviceBox(scale);
        check(std::abs(PointedMenu::surfaceBodyInset(m, scale) - (d.margin + d.inset)) < 1e-9,
              "The published body inset must be where the root paints its body");
    }
    check(std::abs(PointedMenu::surfaceBodyInset(74, 1.5) * 1.5 - 113.0) < 1e-9,
          "The body inset must be rounded to device pixels at the window's scale");
    const qreal bodyBottom = root.height() - m - root.arrow.height - PointedMenu::bodyInset;
    check(firstRow.top() - PointedMenu::bodyInset - m == frame.padding
              && bodyBottom - (lastRow.y() + lastRow.height()) == frame.padding,
          "First and last rows must retain the theme padding inside the painted body");
    const int sideMargin = (kvantum ? nativeSideMargin + PointedMenu::bodyInset : frame.padding) + m;
    check(firstRow.left() == sideMargin
              && root.width() - (lastRow.x() + lastRow.width()) == sideMargin,
          "Side clearance must match Kvantum's native margin inside the painted body");
    DetailMenu submenu(&root);
    populate(submenu);
    check(!PointedMenu::Style::pointed(&submenu), "Submenus must never inherit the arrow");
    check(submenu.size() == ordinarySize, "Submenus must retain native layout");
    root.show();
    app.processEvents();
    MenuSession session{&root, {}, QStringLiteral("current")};
    g_session = &session;
    handleRequest(R"({"op":"anchor","token":"stale","arrowOffsetX":200})");
    check(root.arrowCenter == 130, "Stale anchor must not move the current arrow");
    handleRequest(R"({"op":"anchor","token":"current","arrowOffsetX":30})");
    check(root.arrowCenter == 160, "Current anchor must move the pointer");
    check(root.size() == stableSize && root.actionGeometry(root.actions().last()) == lastRow,
          "Moving the arrow must not resize the menu or move its actions");
    const auto outer = root.bodyOutline();
    check(std::abs(outer.center - root.arrowCenter) < 0.001, "The pointer must sit at the anchor on the surface");
    // The effect only takes the full-surface shape as a pointed root's,
    // shadow margin or not; its published inset finds the body.
    const QRegion metadata = PointedMenu::blurMetadata(root.size(), root.arrow, outer);
    check(metadata.rectCount() == 2 && metadata.boundingRect() == root.rect(),
          "Blur metadata must distinguish the full-width body from its arrow band");
    const qreal apex = root.height() - m - 1
        - (std::hypot(6.3, 8.0) - 6.3) / 8.0 * 1.6;
    check(std::abs(outer.path.boundingRect().bottom() - apex) < 0.001,
          "Rounded apex must match the tooltip's tip inset");
    QImage rendered(root.size(), QImage::Format_ARGB32_Premultiplied);
    rendered.fill(Qt::transparent);
    root.render(&rendered);
    const int arrowAlpha = qAlpha(rendered.pixel(160, root.height() - m - 4));
    check(arrowAlpha > 0, "Arrow must be painted");
    const int besideAlpha = qAlpha(rendered.pixel(30, root.height() - m - 4));
    check(m == 0 ? besideAlpha == 0 : besideAlpha < arrowAlpha,
          "Space beside the arrow must hold no more than the shadow");
    if (argc > 1)
        check(rendered.save(QString::fromLocal8Bit(argv[1])), "Could not save render");
    for (qreal height : {0.0, 0.1, 8.0, 32.0}) {
        for (qreal tip : {0.0, 1.6, 32.0}) {
            const PointedMenu::Arrow arrow{height, 6.3, 4, tip};
            const auto left = PointedMenu::outline(root.size(), arrow, frame.radius, -1000);
            const auto right = PointedMenu::outline(root.size(), arrow, frame.radius, 1000);
            check(left.center > frame.radius && right.center < root.width() - frame.radius,
                  "Screen-edge arrows must clamp clear of rounded corners");
            check(left.path.boundingRect().bottom() <= root.height() - 1.0 + 0.001,
                  "Extreme arrow settings must remain within the surface");
        }
    }
    g_session = nullptr;
    root.hide();
    {
        DockMenu nativeAgain;
        populate(nativeAgain);
        check(nativeAgain.size() == ordinarySize,
              "Switching back to native menus must restore the original geometry");
        check(!PointedMenu::Style::pointed(&nativeAgain)
                  && !nativeAgain.testAttribute(Qt::WA_X11NetWmWindowTypeMenu),
              "Pointed frame state must not leak into the next native menu");
    }
    handleRequest(R"({"op":"anchor","token":"old","arrowOffsetX":30})");
    check(g_session == nullptr, "An anchor must not open a closed menu");
    checkSubmenuAnchors();
    checkZoneSpans();
    checkZoneReports();
    std::cout << "Menu geometry, scope, rendering, anchor and zone checks passed\n";
    return 0;
}
