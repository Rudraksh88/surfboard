pragma Singleton
import QtQuick

// Test stand-in for Quickshell's singleton, whose QML plugin lives inside the
// quickshell binary: the stack surfaces only read the environment, which is
// empty here, so they take their defaults.
QtObject {
    function env(name) { return ""; }
}
