#include "boxshadowrenderer.h"
#include "shadowrecipe.h"

#include <QDir>
#include <QFile>
#include <QTemporaryDir>
#include <QTest>
#include <cmath>

using namespace ShadowRecipe;

// The decoration's shadow recipe for Settings (docs/settings-window-shadow.md):
// the settings read from a fixture config, the texture and its padding, the
// window's squircle cut out of it, the tiles, the claim that a box of the
// blur's minimum size gives the decoration's shadow, and the tiles' offsets on
// the device-pixel grid of a fractional scale.
class WindowShadowTest : public QObject {
    Q_OBJECT

    QTemporaryDir m_config;

    void write(const QString &name, const QByteArray &text)
    {
        QFile file(QDir(m_config.path()).filePath(name));
        QVERIFY(file.open(QIODevice::WriteOnly | QIODevice::Truncate));
        file.write(text);
    }

private Q_SLOTS:
    void initTestCase()
    {
        QVERIFY(m_config.isValid());
        qputenv("XDG_CONFIG_HOME", m_config.path().toLocal8Bit());
    }

    void namesAndTable()
    {
        QCOMPARE(sizeFromName(QStringLiteral("ShadowVeryLarge"), Size::None), Size::VeryLarge);
        QCOMPARE(sizeFromName(QStringLiteral("ShadowSmallInactiveWindows"), Size::None), Size::Small);
        QCOMPARE(sizeFromName(QStringLiteral("ShadowNone"), Size::Large), Size::None);
        QCOMPARE(sizeFromName(QStringLiteral("bogus"), Size::Medium), Size::Medium);
        const Params veryLarge = params(Size::VeryLarge);
        QCOMPARE(veryLarge.offset, QPointF(0, 16));
        QCOMPARE(veryLarge.shadow1.radius, 64.0);
        QCOMPARE(veryLarge.shadow2.offset, QPointF(0, -8));
        QVERIFY(params(Size::None).isNone());
        const Params half = interpolate(params(Size::Small), params(Size::VeryLarge), 0.5);
        QCOMPARE(half.shadow1.radius, 40.0);
        QCOMPARE(half.offset, QPointF(0, 10));
    }

    void settingsFollowTheDecoration()
    {
        write(QStringLiteral("kwinrc"), "[org.kde.kdecoration2]\nlibrary=sierrabreezeenhanced\n");
        write(QStringLiteral("sierrabreezeenhancedrc"),
              "[Common]\nShadowSize=ShadowVeryLarge\nShadowSizeInactiveWindows=ShadowSmallInactiveWindows\n"
              "ShadowStrengthInactiveWindows=26\nSpecificShadowsInactiveWindows=true\nShadowColor=10,20,30\n"
              "[Windeco]\nAnimationsDuration=200\n");
        Settings s = readSettings();
        QCOMPARE(s.active, Size::VeryLarge);
        QCOMPARE(s.activeStrength, 255);
        QCOMPARE(s.activeColor, QColor(10, 20, 30));
        QVERIFY(s.specificInactive);
        QCOMPARE(s.inactive, Size::Small);
        QCOMPARE(s.inactiveStrength, 26);
        QVERIFY(s.animations);
        QCOMPARE(s.durationMs, 200);

        QColor color;
        qreal strength = 0;
        QCOMPARE(paramsAt(s, 0, &color, &strength).offset, QPointF(0, 4));
        QCOMPARE(strength, 26 / 255.0);
        QCOMPARE(paramsAt(s, 1, &color, &strength).offset, QPointF(0, 16));
        QCOMPARE(strength, 1.0);

        // Breeze: its rc, no inactive shadow; the kcfg's defaults where unset
        write(QStringLiteral("kwinrc"), "[org.kde.kdecoration2]\nlibrary=org.kde.breeze\n");
        write(QStringLiteral("breezerc"), "[Common]\nShadowStrength=3\n");
        s = readSettings();
        QCOMPARE(s.active, Size::Large);
        QCOMPARE(s.activeStrength, 25);
        QVERIFY(!s.specificInactive);
        QCOMPARE(paramsAt(s, 0, &color, &strength).offset, QPointF(0, 12));
    }

    void textureAndCutOut()
    {
        const qreal radius = 22, k = 0.8;
        const Texture t = render(params(Size::VeryLarge), Qt::black, 1, radius, k);
        QVERIFY(!t.image.isNull());
        // offset straight down: as wide either side, 32 px more below
        QCOMPARE(t.padding.left(), t.padding.right());
        QCOMPARE(t.padding.bottom() - t.padding.top(), 32);
        const QRect window = t.image.rect() - t.padding;
        auto alpha = [&t](int x, int y) { return qAlpha(t.image.pixel(x, y)); };
        // nothing under the window, inside its squircle
        QCOMPARE(alpha(window.center().x(), window.center().y()), 0);
        QCOMPARE(alpha(window.left() + 1, window.center().y()), 0);
        QCOMPARE(alpha(window.center().x(), window.bottom() - 1), 0);
        // the shadow round it, strongest below
        QVERIFY(alpha(window.center().x(), window.bottom() + 3) > alpha(window.center().x(), window.top() - 3));
        QVERIFY(alpha(window.left() - 3, window.center().y()) > 0);
        // in the corner outside the squircle the shadow shows, not cut away
        QVERIFY(alpha(window.left() + 1, window.bottom() - 1) > 0);
        // the corners lie wholly within their tiles
        const QPoint centre = t.centre.topLeft();
        QCOMPARE(t.centre, QRect(t.image.rect().center(), QSize(1, 1)));
        QVERIFY(window.left() + radius <= centre.x() && window.right() - radius > centre.x());
        QVERIFY(window.top() + radius <= centre.y() && window.bottom() - radius > centre.y());
    }

    void tilesRebuildTheTexture()
    {
        const Texture t = render(params(Size::Large), Qt::black, 1, 22, 0.8);
        const Tiles tiles = split(t.image, t.centre);
        QImage rebuilt(t.image.size(), t.image.format());
        rebuilt.fill(Qt::transparent);
        const QPoint c = t.centre.topLeft();
        const auto at = [&rebuilt](int x, int y, const QImage &tile) {
            for (int j = 0; j < tile.height(); ++j)
                for (int i = 0; i < tile.width(); ++i)
                    rebuilt.setPixel(x + i, y + j, tile.pixel(i, j));
        };
        at(0, 0, tiles.topLeft);
        at(c.x(), 0, tiles.top);
        at(c.x() + 1, 0, tiles.topRight);
        at(c.x() + 1, c.y(), tiles.right);
        at(c.x() + 1, c.y() + 1, tiles.bottomRight);
        at(c.x(), c.y() + 1, tiles.bottom);
        at(0, c.y() + 1, tiles.bottomLeft);
        at(0, c.y(), tiles.left);
        // the centre pixel lies under the window
        rebuilt.setPixel(c, t.image.pixel(c));
        QCOMPARE(rebuilt, t.image);
        QCOMPARE(tiles.top.width(), 1);
        QCOMPARE(tiles.left.height(), 1);
    }

    // The decoration sizes its box from 2 x smallSpacing x the radius (3 for
    // the user's title font): its shadow below a long edge matches ours.
    void theMinimumBoxGivesTheDecorationsShadow()
    {
        const Params p = params(Size::VeryLarge);
        const Texture ours = render(p, Qt::black, 1, 22, 0.8);
        const int smallSpacing = 3;
        const QSize box = Breeze::BoxShadowRenderer::calculateMinimumBoxSize(int(std::ceil(2 * smallSpacing * p.shadow1.radius)))
                              .expandedTo(Breeze::BoxShadowRenderer::calculateMinimumBoxSize(int(std::ceil(2 * smallSpacing * p.shadow2.radius))));
        Breeze::BoxShadowRenderer renderer;
        renderer.setBorderRadius(22);
        renderer.setBoxSize(box);
        QColor c1(Qt::black), c2(Qt::black);
        c1.setAlphaF(float(p.shadow1.opacity));
        c2.setAlphaF(float(p.shadow2.opacity));
        renderer.addShadow(p.shadow1.offset, p.shadow1.radius, c1);
        renderer.addShadow(p.shadow2.offset, p.shadow2.radius, c2);
        const QImage theirs = renderer.render();
        QRect boxRect(QPoint(0, 0), box);
        boxRect.moveCenter(theirs.rect().center());
        const QMargins padding(int(std::ceil(boxRect.left() - 3 - p.offset.x())), int(std::ceil(boxRect.top() - 3 - p.offset.y())),
                               int(std::ceil(theirs.rect().right() - boxRect.right() - 3 + p.offset.x())),
                               int(std::ceil(theirs.rect().bottom() - boxRect.bottom() - 3 + p.offset.y())));
        // the same margins round the window, the same profile out from it
        QCOMPARE(padding, ours.padding);
        const int ourX = ours.centre.x(), theirX = theirs.rect().center().x();
        QCOMPARE(ours.centre.size(), QSize(1, 1));
        for (int d = 1; d <= ours.padding.bottom(); ++d) {
            const int a = qAlpha(ours.image.pixel(ourX, ours.image.height() - d));
            const int b = qAlpha(theirs.pixel(theirX, theirs.height() - d));
            QVERIFY2(std::abs(a - b) <= 1, qPrintable(QStringLiteral("%1 px in: %2 against %3").arg(d).arg(a).arg(b)));
        }
    }

    void gridsForScales()
    {
        QCOMPARE(gridFor(1), 1);
        QCOMPARE(gridFor(2), 1);
        QCOMPARE(gridFor(1.5), 2);
        QCOMPARE(gridFor(1.25), 4);
        QCOMPARE(gridFor(1.75), 4);
        QCOMPARE(gridFor(1.2), 5);
        QCOMPARE(gridFor(1.15), 20);
        QCOMPARE(gridFor(0), 1);
        QCOMPARE(gridFor(qQNaN()), 1);
    }

    // KWin rounds each tile's offset from the window to device pixels: on a
    // grid every one of them is a multiple of it (the padding and the corner
    // tiles' sizes), for every frame of the switch, and the shadow out from
    // the window's edges is the one without a grid.
    void tilesLandOnTheGrid_data()
    {
        QTest::addColumn<int>("grid");
        QTest::newRow("1.5") << 2;
        QTest::newRow("1.25") << 4;
        QTest::newRow("1.2") << 5;
    }

    void tilesLandOnTheGrid()
    {
        QFETCH(int, grid);
        Settings s;
        s.active = Size::VeryLarge;
        s.specificInactive = true;
        s.inactive = Size::Small;
        s.inactiveStrength = 26;
        for (int frame = 0; frame <= TransitionFrames; ++frame) {
            QColor color;
            qreal strength = 0;
            const Params p = paramsAt(s, qreal(frame) / TransitionFrames, &color, &strength);
            const Texture plain = render(p, color, 1, 22, 0.8);
            const Texture t = render(p, color, 1, 22, 0.8, grid);
            const QString where = QStringLiteral("frame %1").arg(frame);
            const QRect c = t.centre;
            const int offsets[] = {t.padding.left(), t.padding.top(), t.padding.right(), t.padding.bottom(),
                                   c.left(), c.top(), t.image.width() - c.right() - 1, t.image.height() - c.bottom() - 1};
            for (int offset : offsets)
                QVERIFY2(offset % grid == 0, qPrintable(where));
            QVERIFY2(c.width() >= 1 && c.width() <= grid && c.height() >= 1 && c.height() <= grid, qPrintable(where));
            // the corners within their tiles
            const QRect window = t.image.rect() - t.padding;
            QVERIFY2(window.left() + 22 <= c.left() && window.right() - 22 > c.right(), qPrintable(where));
            QVERIFY2(window.top() + 22 <= c.top() && window.bottom() - 22 > c.bottom(), qPrintable(where));
            // the same shadow out from each edge, along the centre's row and column
            const auto alpha = [](const Texture &x, int px, int py) { return qAlpha(x.image.pixel(px, py)); };
            for (int d = 1; d <= plain.padding.left(); ++d) {
                const int a = alpha(t, t.padding.left() - d, t.centre.y()), b = alpha(plain, plain.padding.left() - d, plain.centre.y());
                QVERIFY2(std::abs(a - b) <= 1, qPrintable(QStringLiteral("%1, %2 px left: %3 against %4").arg(where).arg(d).arg(a).arg(b)));
            }
            for (int d = 1; d <= plain.padding.top(); ++d) {
                const int a = alpha(t, t.centre.x(), t.padding.top() - d), b = alpha(plain, plain.centre.x(), plain.padding.top() - d);
                QVERIFY2(std::abs(a - b) <= 1, qPrintable(QStringLiteral("%1, %2 px above: %3 against %4").arg(where).arg(d).arg(a).arg(b)));
            }
            for (int d = 1; d <= plain.padding.bottom(); ++d) {
                const int a = alpha(t, t.centre.x(), t.image.height() - t.padding.bottom() + d - 1);
                const int b = alpha(plain, plain.centre.x(), plain.image.height() - plain.padding.bottom() + d - 1);
                QVERIFY2(std::abs(a - b) <= 1, qPrintable(QStringLiteral("%1, %2 px below: %3 against %4").arg(where).arg(d).arg(a).arg(b)));
            }
        }
    }
};

QTEST_GUILESS_MAIN(WindowShadowTest)
#include "windowshadow_test.moc"
