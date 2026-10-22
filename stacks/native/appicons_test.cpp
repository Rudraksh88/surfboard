#include "appicons.h"
#include <KIconTheme>
#include <QDateTime>
#include <QFile>
#include <QGuiApplication>
#include <QImage>
#include <QPalette>
#include <QTemporaryDir>
#include <QTest>
#include <QUrl>

// Disposable XDG data (a theme that follows the color scheme over a hicolor
// with one app icon) and cache, set up before the application exists so
// KIconLoader reads only these.
static QTemporaryDir *root;

class AppIconsTest : public QObject {
    Q_OBJECT
    static QString path(const QString &name) { return root->filePath(name); }
    static void write(const QString &file, const QByteArray &bytes) {
        QFile out(file);
        QVERIFY(out.open(QIODevice::WriteOnly));
        out.write(bytes);
    }
    static void image(const QString &file, QSize size, QColor color) {
        QImage image(size, QImage::Format_ARGB32);
        image.fill(color);
        QVERIFY(image.save(file, "png"));
    }
    static QStringList entries(const AppIcons &icons) {
        return QDir(icons.directory()).entryList({QStringLiteral("*.png")}, QDir::Files);
    }
    static QString local(const QString &url) { return QUrl(url).toLocalFile(); }
private slots:
    void absoluteIconsAreCachedAndEditsMissTheOldEntry() {
        AppIcons icons;
        const auto icon = path(QStringLiteral("icon.png"));
        image(icon, QSize(512, 512), Qt::red);
        // Until it is drawn, the icon's own file.
        QCOMPARE(local(icons.source(icon, 256)), icon);
        QVERIFY(icons.waitForDone());
        QCOMPARE(entries(icons).size(), 1);
        const auto cached = local(icons.source(icon, 256));
        QVERIFY(cached.startsWith(icons.directory()));
        QCOMPARE(QImage(cached).size(), QSize(256, 256));
        // The same file replaced (another time and size): a new entry.
        image(icon, QSize(300, 300), Qt::blue);
        QFile edited(icon);
        QVERIFY(edited.open(QIODevice::ReadWrite));
        QVERIFY(edited.setFileTime(QDateTime::currentDateTime().addSecs(10), QFileDevice::FileModificationTime));
        edited.close();
        QCOMPARE(local(icons.source(icon, 256)), icon);
        QVERIFY(icons.waitForDone());
        const auto replaced = local(icons.source(icon, 256));
        QVERIFY(replaced != cached && replaced.startsWith(icons.directory()));
        QCOMPARE(QImage(replaced).pixelColor(128, 128), QColor(Qt::blue));
        // Another size is another entry.
        icons.source(icon, 128);
        QVERIFY(icons.waitForDone());
        QCOMPARE(QImage(local(icons.source(icon, 128))).size(), QSize(128, 128));
    }
    void vectorIconsFillTheBoxRasterOnesOnlyShrink() {
        AppIcons icons;
        const auto svg = path(QStringLiteral("small.svg"));
        write(svg, "<svg xmlns='http://www.w3.org/2000/svg' width='16' height='8'>"
                   "<rect width='16' height='8' fill='green'/></svg>");
        const auto png = path(QStringLiteral("small.png"));
        image(png, QSize(48, 48), Qt::yellow);
        icons.source(svg, 256);
        icons.source(png, 256);
        QVERIFY(icons.waitForDone());
        QCOMPARE(QImage(local(icons.source(svg, 256))).size(), QSize(256, 128));
        QCOMPARE(QImage(local(icons.source(png, 256))).size(), QSize(48, 48));
    }
    void themeNamesResolveThroughTheIconTheme() {
        AppIcons icons;
        // Until drawn, nothing: the caller shows it through the icon theme.
        QCOMPARE(icons.source(QStringLiteral("surfboard-test-app"), 256), QString());
        QVERIFY(icons.waitForDone());
        const auto cached = local(icons.source(QStringLiteral("surfboard-test-app"), 256));
        QVERIFY(cached.startsWith(icons.directory()));
        QCOMPARE(QImage(cached).pixelColor(128, 128), QColor(Qt::magenta));
    }
    void colorSchemeIconsTakeTheSchemesColors() {
        AppIcons icons;
        const auto name = QStringLiteral("surfboard-recolor");
        const auto center = [&] { return QImage(local(icons.source(name, 64))).pixelColor(32, 32); };
        QCOMPARE(icons.source(name, 64), QString());
        QVERIFY(icons.waitForDone());
        QCOMPARE(center(), QGuiApplication::palette().windowText().color());
        // Another scheme is another entry.
        QPalette palette = QGuiApplication::palette();
        palette.setColor(QPalette::WindowText, Qt::green);
        QGuiApplication::setPalette(palette);
        QCOMPARE(icons.source(name, 64), QString());
        QVERIFY(icons.waitForDone());
        QCOMPARE(center(), QColor(Qt::green));
        // The same file named by its path is drawn as it is, as Image shows it.
        const auto file = path(QStringLiteral("share/icons/surfboard-test/scalable/apps/surfboard-recolor.svg"));
        icons.source(file, 64);
        QVERIFY(icons.waitForDone());
        QCOMPARE(QImage(local(icons.source(file, 64))).pixelColor(32, 32), QColor(Qt::red));
    }
    void missingAndUndecodableIcons() {
        AppIcons icons;
        QCOMPARE(icons.source(path(QStringLiteral("missing.png")), 256), QString());
        QCOMPARE(icons.source(QStringLiteral("surfboard-no-such-icon"), 256), QString());
        QCOMPARE(icons.source(QString(), 256), QString());
        const auto broken = path(QStringLiteral("broken.png"));
        write(broken, "not an image");
        const auto before = entries(icons).size();
        QCOMPARE(local(icons.source(broken, 256)), broken);
        QVERIFY(icons.waitForDone());
        QCOMPARE(local(icons.source(broken, 256)), broken);
        QVERIFY(icons.waitForDone());
        QCOMPARE(entries(icons).size(), before);
        QVERIFY(QDir(icons.directory()).entryList({QStringLiteral("*.tmp")}, QDir::Files).isEmpty());
    }
    void pruneKeepsTheMostRecentlyUsed() {
        AppIcons icons;
        QDir(icons.directory()).mkpath(QStringLiteral("."));
        const auto now = QDateTime::currentDateTime();
        for (int i = 0; i < 6; ++i) {
            const auto file = QDir(icons.directory()).filePath(QStringLiteral("old-%1.png").arg(i));
            image(file, QSize(4, 4), Qt::black);
            QFile entry(file);
            QVERIFY(entry.open(QIODevice::ReadWrite));
            QVERIFY(entry.setFileTime(now.addDays(-10 + i), QFileDevice::FileModificationTime));
        }
        const auto stale = QDir(icons.directory()).filePath(QStringLiteral("x.png.1.tmp"));
        write(stale, "partial");
        QFile temporary(stale);
        QVERIFY(temporary.open(QIODevice::ReadWrite));
        QVERIFY(temporary.setFileTime(now.addDays(-1), QFileDevice::FileModificationTime));
        temporary.close();
        icons.prune(entries(icons).size() - 4);
        const auto left = entries(icons);
        QVERIFY(!left.contains(QStringLiteral("old-0.png")) && !left.contains(QStringLiteral("old-3.png")));
        QVERIFY(left.contains(QStringLiteral("old-4.png")) && left.contains(QStringLiteral("old-5.png")));
        QVERIFY(!QFile::exists(stale));
    }
};

int main(int argc, char **argv) {
    QTemporaryDir dir;
    root = &dir;
    const auto share = dir.filePath(QStringLiteral("share"));
    QDir().mkpath(share + QStringLiteral("/icons/hicolor/256x256/apps"));
    QFile index(share + QStringLiteral("/icons/hicolor/index.theme"));
    if (!index.open(QIODevice::WriteOnly)) return 1;
    index.write("[Icon Theme]\nName=Hicolor\nDirectories=256x256/apps\n\n"
                "[256x256/apps]\nSize=256\nContext=Applications\nType=Fixed\n");
    index.close();
    QImage icon(256, 256, QImage::Format_ARGB32);
    icon.fill(Qt::magenta);
    icon.save(share + QStringLiteral("/icons/hicolor/256x256/apps/surfboard-test-app.png"), "png");
    const auto theme = share + QStringLiteral("/icons/surfboard-test");
    QDir().mkpath(theme + QStringLiteral("/scalable/apps"));
    QFile themeIndex(theme + QStringLiteral("/index.theme"));
    if (!themeIndex.open(QIODevice::WriteOnly)) return 1;
    themeIndex.write("[Icon Theme]\nName=Surfboard test\nInherits=hicolor\nFollowsColorScheme=true\n"
                     "Directories=scalable/apps\n\n[scalable/apps]\nSize=64\nMinSize=8\nMaxSize=512\n"
                     "Type=Scalable\nContext=Applications\n");
    themeIndex.close();
    QFile svg(theme + QStringLiteral("/scalable/apps/surfboard-recolor.svg"));
    if (!svg.open(QIODevice::WriteOnly)) return 1;
    svg.write("<svg xmlns='http://www.w3.org/2000/svg' width='16' height='16'>"
              "<style id='current-color-scheme' type='text/css'>.ColorScheme-Text { color:#ff0000; }</style>"
              "<rect width='16' height='16' class='ColorScheme-Text' fill='currentColor'/></svg>");
    svg.close();
    KIconTheme::forceThemeForTests(QStringLiteral("surfboard-test"));
    qputenv("XDG_DATA_HOME", share.toUtf8());
    qputenv("XDG_DATA_DIRS", share.toUtf8());
    qputenv("XDG_CONFIG_HOME", dir.filePath(QStringLiteral("config")).toUtf8());
    qputenv("SURFBOARD_STACK_ICON_CACHE", dir.filePath(QStringLiteral("cache")).toUtf8());
    QGuiApplication app(argc, argv);
    AppIconsTest test;
    return QTest::qExec(&test, argc, argv);
}

#include "appicons_test.moc"
