import QtQuick
import QtTest
import ".." as Dock

// The real Startup.qml, real timers, and a manually advanced frame queue.
// Host stacking and visibility can change independently of a queued frame.
Item {
    id: canvas
    width: 500
    height: 300

    Component {
        id: fixtureComponent
        Item {
            id: fixture
            property alias startup: startup
            property alias dock: dock
            property alias visibility: visibility
            QtObject {
                id: dock
                property bool slideReady: false
                property bool iconsStacked: false
                property var messages: []
                property QtObject frameQueue: QtObject {
                    property var pending: []
                    function after(count, fn) { pending.push({ left: count, fn: fn }); }
                    function tick() {
                        const batch = pending;
                        pending = [];
                        for (const item of batch) {
                            if (--item.left <= 0) item.fn();
                            else pending.push(item);
                        }
                    }
                }
                function send(message) { messages.push(message); }
                function publish() {}
                function iconsDecoded() { return true; }
                function setTimer(fn, ms) {
                    const timer = Qt.createQmlObject('import QtQuick; Timer {}', fixture);
                    timer.interval = ms;
                    timer.triggered.connect(() => { timer.destroy(); fn(); });
                    timer.start();
                    return timer;
                }
                function clearTimer(timer) { if (timer) { timer.stop(); timer.destroy(); } }
            }
            QtObject {
                id: tiles
                property bool ready: true
                property var display: [{ id: "one" }]
                property var revealKeys: null
                function keyOf(tile) { return tile.id; }
                function setRevealKeys(keys) { revealKeys = keys; }
                function enterLate(keys) {}
            }
            QtObject {
                id: motion
                property var hold: null
                property real now: 0
                property int tick: 0
                function start() {}
                function stop() {}
            }
            QtObject { id: magnifier; function replayStartupPointer() {} }
            QtObject {
                id: visibility
                property bool hidden: false
                property bool sliding: false
                property real scheduledAt: 0
            }
            Dock.Startup {
                id: startup
                dock: dock
                tileSet: tiles
                motion: motion
                magnifier: magnifier
                visibility: visibility
            }
        }
    }

    TestCase {
        name: "DockStartup"
        when: windowShown

        function fixture() {
            const result = createTemporaryObject(fixtureComponent, canvas);
            verify(result !== null);
            return result;
        }
        function count(f, kind) { return f.dock.messages.filter(message => message.type === kind).length; }
        function frames(f) { for (let i = 0; i < 3; i++) f.dock.frameQueue.tick(); }

        function test_missedVisibleEvaluation_data() {
            return [{ tag: "already stacked", stacked: true }, { tag: "no stacking wait", stacked: false }];
        }
        function test_missedVisibleEvaluation(data) {
            const f = fixture();
            f.visibility.hidden = true;
            f.dock.slideReady = true;
            f.startup.evaluate();
            verify(f.startup.plateShown);
            f.dock.iconsStacked = data.stacked;
            // Drop the parent's usual onHiddenChanged -> evaluate call.
            f.visibility.hidden = false;
            tryVerify(() => f.startup.reveal || f.startup.done, data.stacked ? 1800 : 3800);
            compare(count(f, "startuprevealstarted"), 1);
        }

        function test_hideWhileWaiting_data() {
            return [
                { tag: "rescue ack", rescue: true, ack: true },
                { tag: "rescue timeout", rescue: true, ack: false },
                { tag: "normal ack", rescue: false, ack: true },
                { tag: "normal timeout", rescue: false, ack: false },
            ];
        }
        function test_hideWhileWaiting(data) {
            const f = fixture();
            f.dock.slideReady = true;
            if (data.rescue) {
                f.startup.pending = true; // a lost attempt
                f.startup.rescue();
            } else f.startup.evaluate();
            f.visibility.hidden = true;
            if (data.ack) f.dock.iconsStacked = true;
            wait(data.ack ? 100 : 2150);
            verify(!f.startup.reveal && !f.startup.done);
            verify(!f.startup.pending);
            compare(count(f, "startuprevealstarted"), 0);

            // The next visible cycle can start normally, with no stale pending
            // flag or old callback consuming its reveal.
            f.dock.iconsStacked = true;
            f.visibility.hidden = false;
            f.startup.evaluate();
            wait(100);
            frames(f);
            verify(f.startup.reveal);
            compare(count(f, "startuprevealstarted"), 1);
        }

        function test_hideThenShowBeforeOldStackingDeadline() {
            // A lifecycle guard, not proof of either release-102 regression:
            // replacing an outstanding wait must still produce just one dance.
            const f = fixture();
            f.dock.slideReady = true;
            f.startup.rescue();
            f.visibility.hidden = true;
            verify(!f.startup.pending);
            f.visibility.hidden = false;
            f.startup.evaluate();
            f.dock.iconsStacked = true;
            wait(100);
            frames(f);
            verify(f.startup.reveal);
            wait(2100);
            compare(count(f, "startuprevealstarted"), 1);
            compare(count(f, "startuprevealdone"), 1);
        }

        function test_oldFramesCannotStartTheNextAttempt() {
            const f = fixture();
            f.dock.iconsStacked = true;
            f.dock.slideReady = true;
            f.startup.evaluate();
            wait(100); // the old attempt's frame continuation is queued
            f.visibility.hidden = true;
            f.visibility.hidden = false;
            f.startup.evaluate();
            frames(f); // old callbacks run before the new plate lead has elapsed
            verify(!f.startup.reveal);
            compare(count(f, "startuprevealstarted"), 0);
            wait(100);
            frames(f);
            verify(f.startup.reveal);
            compare(count(f, "startuprevealstarted"), 1);
        }

        function test_activeStackingWaitKeepsItsDeadline() {
            const f = fixture();
            f.dock.slideReady = true;
            f.startup.evaluate();
            wait(2150);
            frames(f);
            verify(f.startup.reveal, "the watchdog must not replace an active two-second wait");
            compare(count(f, "startuprevealstarted"), 1);
        }
    }
}
