#include <QQmlEngine>
#include <QtQuickTest/quicktest.h>

// Run the real Settings controls and overlay layer with delayed host echoes.
// The native import also makes their shader resources available to the engine.
class SettingsControlsSetup : public QObject {
    Q_OBJECT
public slots:
    void qmlEngineAvailable(QQmlEngine *engine) {
        engine->addImportPath(QStringLiteral(STACKS_IMPORTS));
    }
};

QUICK_TEST_MAIN_WITH_SETUP(settingscontrols, SettingsControlsSetup)
#include "settings_controls_test.moc"
