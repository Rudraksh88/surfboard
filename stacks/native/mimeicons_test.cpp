#include "mimeicons.h"
#include <QTest>

class MimeIconsTest : public QObject {
    Q_OBJECT
private slots:
    void archivesResolveToTheirMimeIconBeforeGenerics() {
        MimeIcons icons;
        const auto names = icons.candidates(QUrl::fromLocalFile(QStringLiteral("/tmp/void-chrome-theme.zip")), false);
        QCOMPARE(names.first(), QStringLiteral("application-zip"));
        QVERIFY(names.contains(QStringLiteral("package-x-generic")));
        QVERIFY(names.indexOf(QStringLiteral("package-x-generic")) < names.indexOf(QStringLiteral("text-x-generic")));
    }
    void imagesAndUnknownsHaveFallbacks() {
        MimeIcons icons;
        QCOMPARE(icons.candidates(QUrl::fromLocalFile(QStringLiteral("/tmp/a.webp")), false).at(1),
                 QStringLiteral("image-x-generic"));
        const auto unknown = icons.candidates(QUrl::fromLocalFile(QStringLiteral("/tmp/no-extension")), false);
        QVERIFY(!unknown.isEmpty() && !unknown.contains(QString()));
        QCOMPARE(icons.candidates(QUrl::fromLocalFile(QStringLiteral("/tmp/dir")), true).first(),
                 QStringLiteral("folder"));
    }
    void descriptionsNameTheTypeLikeDolphin() {
        MimeIcons icons;
        // shared-mime-info's English comments (the test runs with LANGUAGE=C).
        QCOMPARE(icons.description(QUrl::fromLocalFile(QStringLiteral("/tmp/a.jpg")), false), QStringLiteral("JPEG image"));
        QCOMPARE(icons.description(QUrl::fromLocalFile(QStringLiteral("/tmp/a.zip")), false), QStringLiteral("Zip archive"));
        QCOMPARE(icons.description(QUrl::fromLocalFile(QStringLiteral("/tmp/dir")), true), QStringLiteral("Folder"));
        QVERIFY(!icons.description(QUrl::fromLocalFile(QStringLiteral("/tmp/no-extension")), false).isEmpty());
    }
    void themeLookupFallsBackWhenNothingExists() {
        MimeIcons icons;
        // Offscreen has no icon theme; the fallback must come back untouched.
        const auto name = icons.themeIcon(QUrl::fromLocalFile(QStringLiteral("/tmp/x.zip")), false,
                                          QStringLiteral("adapter-icon"));
        QVERIFY(!name.isEmpty());
    }
};

QTEST_GUILESS_MAIN(MimeIconsTest)
#include "mimeicons_test.moc"
