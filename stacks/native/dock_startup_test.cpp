#include <QQmlEngine>
#include <QtQuickTest/quicktest.h>

// Run the production startup gate with controlled host events and frame ticks.
// Quickshell's plugin is inside its executable; these tests only need env().
class DockStartupSetup : public QObject {
    Q_OBJECT
public slots:
    void qmlEngineAvailable(QQmlEngine *engine) {
        engine->addImportPath(QStringLiteral(STACKS_TEST_IMPORTS));
    }
};

QUICK_TEST_MAIN_WITH_SETUP(dockstartup, DockStartupSetup)
#include "dock_startup_test.moc"
