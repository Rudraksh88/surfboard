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
    void itemDefaultsToPillAndTracksProperties() {
        TooltipSurface surface;
        QCOMPARE(surface.arrowHeight(), 0.0);
        QCOMPARE(surface.outlineStyle(), QStringLiteral("dual"));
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
