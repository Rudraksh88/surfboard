#include "tooltippaint.h"
#include "tooltipsurface.h"
#include <QImage>
#include <QTest>

// Pixel checks against the ported painter. They pin the pill contract (no
// pointer, inset respected, fill alpha preserved under the light bands) and the
// arrow variant, not the exact appearance, which is a live visual acceptance.
class TooltipSurfaceTest : public QObject {
    Q_OBJECT
    static tooltip::Shape userShape() {
        // The user's active preset (config.json surfaces.tooltip, glass).
        tooltip::Shape s;
        s.radius = 16; s.k = 0.6073; s.arrowHeight = 0; s.arrowHalf = 8; s.shoulder = 4.8;
        s.tipRadius = 3; s.inset = 1;
        return s;
    }
    static tooltip::Paint userGlass() {
        tooltip::Paint p;
        p.outline = tooltip::OutlineStyle::Glass;
        p.fillRgb[0] = p.fillRgb[1] = p.fillRgb[2] = 0x32 / 255.0;
        p.fillOpacity = 0.32;
        p.glass.deepDepth = 5.7; p.glass.deepLight = 0.038; p.glass.rimDepth = 0.8; p.glass.rimLight = 0.208;
        return p;
    }
    static QImage render(double w, double h, double scale, const tooltip::Shape &s, const tooltip::Paint &p) {
        QImage image;
        tooltip::render(image, w, h, scale, s, p, 0.0);
        return image;
    }
    static int alpha(const QImage &i, int x, int y) { return qAlpha(i.pixel(x, y)); }
    // cairo stores colours as 16-bit (`d * 65535 + 0.5`) and pixman keeps the high byte.
    static int cairoAlpha(double a) { return static_cast<int>(a * 65535.0 + 0.5) >> 8; }
    static int red(const QImage &i, int x, int y) { return qRed(i.pixel(x, y)); }
private slots:
    void pillHasNoPointerAndRespectsInset() {
        const auto image = render(200, 31, 1, userShape(), userGlass());
        QCOMPARE(image.size(), QSize(200, 31));
        // The 1px outer ring is centred on the inset path, so the outermost
        // pixel row/column carries only half of it (as in the helper).
        const int ring = cairoAlpha(0.5);
        QVERIFY(alpha(image, 0, 15) > 0 && alpha(image, 0, 15) <= ring);
        QVERIFY(alpha(image, 199, 15) > 0 && alpha(image, 199, 15) <= ring);
        QVERIFY(alpha(image, 100, 0) > 0 && alpha(image, 100, 0) <= ring);
        QVERIFY(alpha(image, 100, 30) > 0 && alpha(image, 100, 30) <= ring);
        QCOMPARE(alpha(image, 100, 15), cairoAlpha(0.32)); // plain fill in the middle
        QCOMPARE(alpha(image, 2, 2), 0);             // pill corner: radius reaches half height
        QCOMPARE(alpha(image, 197, 28), 0);
        QVERIFY(alpha(image, 100, 2) > 0);
    }
    void glassLightAddsColourWithoutAlpha() {
        const auto image = render(200, 31, 1, userShape(), userGlass());
        const int middleAlpha = alpha(image, 100, 15);
        for (int y : {3, 4, 26, 27}) {
            QCOMPARE(alpha(image, 100, y), middleAlpha);
            QVERIFY2(red(image, 100, y) > red(image, 100, 15), qPrintable(QStringLiteral("row %1 unlit").arg(y)));
        }
        // Sides carry the darker ring; the centre top keeps the quieter value.
        QVERIFY(alpha(image, 1, 15) > alpha(image, 100, 1));
    }
    void dualStyleStrokesOuterAndInnerRings() {
        auto shape = userShape();
        shape.radius = 5;
        tooltip::Paint paint; // helper defaults: Dual, #050505 @ 0.5, #121212 / white
        const auto image = render(200, 31, 1, shape, paint);
        QVERIFY(alpha(image, 100, 1) > 200);         // opaque outer stroke on the inset path
        QVERIFY(red(image, 100, 2) > red(image, 100, 15)); // white 0.2 inner stroke lightens
        QCOMPARE(alpha(image, 100, 15), cairoAlpha(0.5));
    }
    void arrowVariantExtendsBelowBody() {
        auto shape = userShape();
        shape.arrowHeight = 8;
        const auto image = render(200, 39, 1, shape, userGlass());
        QVERIFY(alpha(image, 100, 36) > 0);          // inside the pointer
        QCOMPARE(alpha(image, 60, 36), 0);           // beside it
        QCOMPARE(alpha(image, 100, 15), cairoAlpha(0.32));
    }
    void deviceScaleRendersMoreSamplesOfTheSameShape() {
        const auto one = render(120, 31, 1, userShape(), userGlass());
        const auto half = render(120, 31, 1.5, userShape(), userGlass());
        QCOMPARE(half.size(), QSize(180, 47));
        QCOMPARE(alpha(half, 90, 23), alpha(one, 60, 15));
        QCOMPARE(alpha(half, 2, 2), 0);
        QVERIFY(alpha(half, 0, 23) > 0);             // the ring still reaches the edge
    }
    // The Grid panel: plate glass (the user's preset) with the tooltip arrow.
    static tooltip::Shape panelShape() {
        auto s = userShape();
        s.radius = 32; s.k = 0.757; s.arrowHeight = 8;
        return s;
    }
    static tooltip::Paint plateGlass(bool continuous) {
        tooltip::Paint p;
        p.outline = tooltip::OutlineStyle::Glass;
        p.fillRgb[0] = p.fillRgb[1] = p.fillRgb[2] = 0.0;
        p.fillOpacity = 0.3;
        p.glass.deepDepth = 26; p.glass.deepLight = 0.07; p.glass.rimDepth = 1.6; p.glass.rimLight = 0.322;
        p.glass.outerWidth = 0.64; p.glass.outerOpacity = 0.7;
        p.continuousArrowLight = continuous;
        return p;
    }
    void continuousArrowLightLeavesPillsUnchanged() {
        auto continuous = userGlass();
        continuous.continuousArrowLight = true;
        QCOMPARE(render(200, 31, 1.5, userShape(), continuous), render(200, 31, 1.5, userShape(), userGlass()));
    }
    void continuousArrowLightChangesOnlyThePointer() {
        // 400x160 logical at 1.5: pointer centred at x 300 device px, mouth
        // (body bottom) at y 227, tip at 239. Black fill: red is the light.
        const auto helper = render(400, 160, 1.5, panelShape(), plateGlass(false));
        const auto panel = render(400, 160, 1.5, panelShape(), plateGlass(true));
        const int cx = 300, side = cx - 90, mouth = 227;
        // Away from the pointer both modes paint the same pixels.
        for (int y = 0; y < panel.height(); y += 3)
            for (int x : {0, 40, side, 2 * cx - side, 560, 599})
                QCOMPARE(panel.pixel(x, y), helper.pixel(x, y));
        // Above the mouth the glow matches the rest of the lower contour
        // (the helper's cut-out leaves a darker column there). Rows from
        // mouth - 4 down hold the rim, which follows the pointer instead.
        int helperDeficit = 0;
        for (int y = mouth - 36; y <= mouth - 5; ++y) {
            QVERIFY2(qAbs(red(panel, cx, y) - red(panel, side, y)) <= 1, qPrintable(QStringLiteral("row %1").arg(y)));
            QVERIFY(qAbs(red(panel, cx - 15, y) - red(panel, side, y)) <= 1);
            helperDeficit = qMax(helperDeficit, red(helper, side, y) - red(helper, cx - 15, y));
        }
        QVERIFY(helperDeficit >= 3);
        // Down the pointer's centre the light never dips before the tip rim.
        for (int y = mouth - 20; y < mouth + 7; ++y)
            QVERIFY2(red(panel, cx, y + 1) >= red(panel, cx, y) - 1, qPrintable(QStringLiteral("row %1").arg(y)));
        // The rim follows the pointer round its tip.
        int tipRim = 0;
        for (int y = mouth + 6; y <= mouth + 10; ++y) tipRim = qMax(tipRim, red(panel, cx, y));
        QVERIFY(tipRim > red(panel, cx, mouth) + 20);
    }
    void bandsStitchIntoTheFullSurface() {
        // The Grid panel redraws only its pointer's rows when the pointer
        // moves: a top band plus a bottom band must equal one full render.
        QImage full, top, bottom;
        const auto paint = plateGlass(true);
        tooltip::render(full, 400, 160, 1.5, panelShape(), paint, 37.0);
        const int split = 180;
        tooltip::render(top, 400, 160, 1.5, panelShape(), paint, 37.0, 0, split);
        tooltip::render(bottom, 400, 160, 1.5, panelShape(), paint, 37.0, split, full.height());
        QCOMPARE(top.height() + bottom.height(), full.height());
        int worst = 0;
        for (int y = 0; y < full.height(); ++y) {
            const QImage &part = y < split ? top : bottom;
            const int row = y < split ? y : y - split;
            for (int x = 0; x < full.width(); ++x) {
                const QRgb a = full.pixel(x, y), b = part.pixel(x, row);
                worst = std::max({worst, qAbs(qRed(a) - qRed(b)), qAbs(qGreen(a) - qGreen(b)),
                                  qAbs(qBlue(a) - qBlue(b)), qAbs(qAlpha(a) - qAlpha(b))});
            }
        }
        QVERIFY2(worst <= 1, qPrintable(QStringLiteral("stitched bands differ by %1").arg(worst)));
    }
    void rowsAboveThePointerBandDoNotDependOnIt() {
        // What the Grid panel keeps while its pointer follows the dock tile.
        QImage left, right;
        const auto paint = plateGlass(true);
        const int split = 240 - 63; // the band TooltipSurface splits off for plate glass at 1.5
        tooltip::render(left, 400, 160, 1.5, panelShape(), paint, -90.0, 0, split);
        tooltip::render(right, 400, 160, 1.5, panelShape(), paint, 80.0, 0, split);
        QCOMPARE(left, right);
    }
    // The Grid panel follows the dock plate's rules, so every Dock plate row
    // applies to it; tooltip pills keep the tooltip's.
    static int differing(const QImage &a, const QImage &b, const QRect &area) {
        int count = 0;
        for (int y = area.top(); y <= area.bottom(); ++y)
            for (int x = area.left(); x <= area.right(); ++x) count += a.pixel(x, y) != b.pixel(x, y);
        return count;
    }
    void plateRulesGiveDualCornersTheSquircle() {
        auto round = panelShape(), square = panelShape();
        round.k = 0.5523; square.k = 0.95;
        tooltip::Paint dual; // Dual, as the dock plate's other style
        dual.continuousArrowLight = true;
        // The tooltip draws Dual corners as circles whatever k is.
        QCOMPARE(render(400, 160, 1.5, round, dual), render(400, 160, 1.5, square, dual));
        dual.plateRules = true;
        const auto a = render(400, 160, 1.5, round, dual), b = render(400, 160, 1.5, square, dual);
        const QRect corner(0, 0, 60, 60), middle(250, 60, 100, 100);
        QVERIFY(differing(a, b, corner) > 50);
        QCOMPARE(differing(a, b, middle), 0);
    }
    void plateRulesLetCornerReachShapeTheRing() {
        // At the Grid's width the tooltip's 0.05 side stop swallows every reach.
        auto near = plateGlass(true), far = plateGlass(true);
        near.glass.outerCornerReach = 0.0; far.glass.outerCornerReach = 1.0;
        const auto shape = panelShape();
        QCOMPARE(render(1040, 400, 1.5, shape, near), render(1040, 400, 1.5, shape, far));
        near.plateRules = far.plateRules = true;
        const auto a = render(1040, 400, 1.5, shape, near), b = render(1040, 400, 1.5, shape, far);
        // Reaching further darkens the ring further round the corner arc (at
        // most one corner radius, 48 device px), and nothing in the middle.
        const QRect corner(0, 0, 60, 60), centre(500, 200, 560, 200);
        QVERIFY(differing(a, b, corner) > 20);
        QCOMPARE(differing(a, b, centre), 0);
        int darker = 0;
        for (int y = 0; y < 60; ++y)
            for (int x = 0; x < 60; ++x) darker += qAlpha(b.pixel(x, y)) > qAlpha(a.pixel(x, y));
        QVERIFY(darker > 20);
    }
    void plateRulesLeaveTheGlassPanelElsewhereUnchanged() {
        // Glass already takes k; the default reach sits under the old clamp
        // only near the corners, so the two differ only along the ring there.
        auto tooltipRules = plateGlass(true), plate = plateGlass(true);
        plate.plateRules = true;
        const auto a = render(400, 160, 1.5, panelShape(), tooltipRules);
        const auto b = render(400, 160, 1.5, panelShape(), plate);
        QCOMPARE(differing(a, b, QRect(20, 20, 560, 180)), 0);
    }
    void itemDefaultsToPillAndTracksProperties() {
        TooltipSurface surface;
        QCOMPARE(surface.arrowHeight(), 0.0);
        QCOMPARE(surface.outlineStyle(), QStringLiteral("dual"));
        QCOMPARE(surface.plateRules(), false);
        surface.setOutlineStyle(QStringLiteral("glass"));
        surface.setFillColor(QColor::fromRgbF(0x32 / 255.0, 0x32 / 255.0, 0x32 / 255.0, 0.32));
        surface.setRadius(16);
        surface.setSize(QSizeF(200, 31));
        const auto image = surface.renderImage(1);
        QCOMPARE(alpha(image, 100, 15), cairoAlpha(0.32));
        QCOMPARE(alpha(image, 2, 2), 0);
    }
};

QTEST_MAIN(TooltipSurfaceTest)
#include "tooltipsurface_test.moc"
