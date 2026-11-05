#include "processenv.h"
#include <QTest>

// processenv.cpp runs when the module's library loads, before main: CTest
// starts this binary with the variables already set. Taking the function's
// address (never calling it) keeps the library linked under
// -Wl,--as-needed, which makepkg uses; the dock's QML plugin needs it anyway.
class ProcessEnvTest : public QObject {
    Q_OBJECT
private slots:
    void theModuleLibraryIsLoaded() {
        void (*volatile drop)() = &surfboard::dropDockMallocConf;
        QVERIFY(drop != nullptr);
    }
    void dropsOnlyTheDocksOwnMallocConf() {
        if (qEnvironmentVariable("EXPECT_MALLOC_CONF") == QLatin1String("kept")) {
            QCOMPARE(qEnvironmentVariable("MALLOC_CONF"), QStringLiteral("narenas:3"));
        } else {
            QVERIFY(!qEnvironmentVariableIsSet("MALLOC_CONF"));
            QVERIFY(!qEnvironmentVariableIsSet("SURFBOARD_MALLOC_CONF"));
        }
    }
};

QTEST_GUILESS_MAIN(ProcessEnvTest)
#include "processenv_test.moc"
