"""Resident helper integration on real Wayland; opt in with STACKS_TEST_OUTPUT.

STACKS_TEST_OUTPUT=eDP-1 python3 -m unittest discover -s stacks -p test_hosted.py
All folder/cache state is disposable. The helper briefly maps real Fan windows.
The helper starts as the dock starts it, through `surfboard --stacks --host`;
STACKS_TEST_SURFBOARD selects a staged/installed surfboard binary (default: the
checkout's debug build).
STACKS_TEST_UNPLUG_OUTPUT names a second output that the outputs test disables
and re-enables with kscreen-doctor: set it only in a disposable compositor
(the headless KWin rig), never in a desktop session.
"""
import json
import os
from pathlib import Path
import queue
import subprocess
import tempfile
import threading
import time
import unittest


def surfboard():
    return Path(os.environ.get("STACKS_TEST_SURFBOARD")
                or Path(__file__).resolve().parents[1] / "target/debug/surfboard")


def runtime():
    """The runtime surfboard resolves: quickshell `binary`, `backend`, `ui`."""
    return json.loads(subprocess.run([str(surfboard()), "--stacks", "--check"], check=True,
                                     capture_output=True, text=True).stdout)


class Helper:
    """A resident helper (surfboard --stacks --host) on disposable state in `root`, with
    its event stream. Use as a context manager; `finish` checks a clean exit."""

    def __init__(self, test, root):
        self.test = test
        env = dict(os.environ, SURFBOARD_STACK_TOOLTIP="{}", SURFBOARD_STACK_PLATE="{}",
                   SURFBOARD_STACK_STATE=str(root / "state.json"))
        self.errors = (root / "stderr").open("w+")
        self.process = subprocess.Popen([str(surfboard()), "--stacks", "--host", "--cache", str(root / "cache")],
                                        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.errors,
                                        text=True, env=env)
        self.messages = queue.Queue()
        self.lines = []
        self.reader = threading.Thread(target=self.read, daemon=True)
        self.reader.start()

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        if self.process.poll() is None:
            self.process.terminate()
            self.process.wait(timeout=5)
        if not self.process.stdin.closed:
            self.process.stdin.close()
        self.process.stdout.close()
        self.errors.close()

    def read(self):
        for line in self.process.stdout:
            self.lines.append(line)
            try:
                self.messages.put(json.loads(line))
            except ValueError:
                pass
        self.messages.put({"event": "EOF"})

    def send(self, **message):
        self.process.stdin.write(json.dumps(message) + "\n")
        self.process.stdin.flush()

    def diagnostics(self):
        self.errors.flush()
        self.errors.seek(0)
        return "".join(self.lines) + self.errors.read()

    def wait(self, event, token=None):
        """The next `event` (or one of a tuple of events) for `token`."""
        events = (event,) if isinstance(event, str) else event
        end = time.monotonic() + 8
        while time.monotonic() < end:
            try:
                message = self.messages.get(timeout=max(.01, end - time.monotonic()))
            except queue.Empty:
                break
            self.test.assertNotEqual(message.get("event"), "EOF", "helper exited: " + "".join(self.lines))
            if message.get("event") in events and (token is None or message.get("token") == token):
                return message
        self.test.fail(f"No {event}/{token}: {self.diagnostics()}")

    def quiet(self, seconds):
        """Events arriving within `seconds`."""
        end, events = time.monotonic() + seconds, []
        while True:
            try:
                events.append(self.messages.get(timeout=max(.01, end - time.monotonic())))
            except queue.Empty:
                return events

    def finish(self):
        self.process.stdin.close()
        self.test.assertEqual(self.process.wait(timeout=8), 0)
        self.reader.join(timeout=2)
        diagnostics = self.diagnostics()
        for problem in ("ReferenceError", "TypeError", "Cannot assign", "is not a type"):
            self.test.assertNotIn(problem, diagnostics)


@unittest.skipUnless(os.environ.get("STACKS_TEST_OUTPUT"), "requires explicit Wayland output")
class HostedTests(unittest.TestCase):
    def run_shell_test(self, qml, root, passed, **extra):
        """Run a QtTest scene over the production shell with disposable paths
        in `root`; it must exit cleanly and print `passed`."""
        repo = Path(__file__).resolve().parents[1]
        env = dict(os.environ, QML_IMPORT_PATH=str(repo / "build/stacks-native"),
                   SURFBOARD_STACK_HOST="1", SURFBOARD_STACK_VIEW="fan",
                   SURFBOARD_STACK_FOLDER=str(root), SURFBOARD_STACK_TOOLTIP="{}",
                   SURFBOARD_STACK_PLATE="{}", SURFBOARD_STACK_CACHE=str(root / "cache"),
                   SURFBOARD_STACK_BACKEND=runtime()["backend"], **extra)
        with tempfile.TemporaryFile(mode="w+") as output:
            process = subprocess.Popen([
                runtime()["binary"], "--path",
                str(repo / "stacks/ui" / qml)],
                stdin=subprocess.PIPE, stdout=output, stderr=output, env=env)
            try:
                code = process.wait(timeout=20)
                output.seek(0)
                diagnostics = output.read()
                self.assertEqual(code, 0, diagnostics)
                self.assertIn("PASS: " + passed, diagnostics)
                for problem in ("ReferenceError", "TypeError", "Cannot assign", "is not a type"):
                    self.assertNotIn(problem, diagnostics)
            finally:
                if process.poll() is None:
                    process.kill()
                    process.wait(timeout=5)
                process.stdin.close()

    def test_shell_keyboard_lifecycle(self):
        with tempfile.TemporaryDirectory(prefix="surfboard-keyboard-") as directory:
            root = Path(directory)
            (root / "one.txt").write_text("fixture")
            state = root / "state.json"
            state.write_text(json.dumps({"gridSubtitle": 2}))
            self.run_shell_test("ShellKeyboardTest.qml", root,
                                "production Fan/Grid keyboard focus and Escape lifecycle",
                                SURFBOARD_STACK_STATE=str(state))
            # The Grid's subtitle choice was saved for the next run.
            self.assertEqual(json.loads(state.read_text())["gridSubtitle"], 3)

    def test_shell_style(self):
        with tempfile.TemporaryDirectory(prefix="surfboard-style-") as directory:
            root = Path(directory)
            (root / "one.txt").write_text("fixture")
            self.run_shell_test("ShellStyleTest.qml", root, "production shell applies the host's stack style",
                                SURFBOARD_STACK_STATE=str(root / "state.json"))

    def test_reuse_reversal_transfer_cancellation_and_host_exit(self):
        with tempfile.TemporaryDirectory(prefix="surfboard-hosted-") as directory:
            root = Path(directory)
            first, second = root / "first ' folder", root / "second"
            first.mkdir()
            second.mkdir()
            (first / "one.txt").write_text("one")
            for i in range(60):
                (first / f"file-{i}.txt").write_text("fixture")
            (second / "two.txt").write_text("two")
            with Helper(self, root) as helper:
                send, wait = helper.send, helper.wait

                def opening(token, folder=first, screen=None, view="fan", limit=None):
                    send(op="open", token=token, folder=str(folder),
                         screen=screen or os.environ["STACKS_TEST_OUTPUT"], x=1400, bottom=90, view=view, limit=limit)

                wait("ready")
                opening("1")
                opened = wait("opened", "1")
                shown = wait("shown", "1")
                # The dock hides tooltips under this zone (relative to the
                # anchor x). Fan: the whole panel until items arrive, then
                # just the bottom row: its pill left of the icon, the icon's
                # right edge (half of 64) right of the anchor.
                self.assertGreater(opened["zone"][1] - opened["zone"][0], shown["zone"][1] - shown["zone"][0])
                self.assertAlmostEqual(shown["zone"][1], 32, delta=1)
                self.assertLess(shown["zone"][0], -32 - 14)
                send(op="close", token="1")
                wait("closing", "1")
                opening("2")  # reverse the closing motion before its final commit
                wait("shown", "2")
                opening("3", second)
                wait("closed", "2")
                wait("shown", "3")
                opening("4", first)
                send(op="close", token="4")  # cancel a pending folder transfer
                wait("closed", "4")
                opening("5", second)
                wait("shown", "5")
                send(op="close", token="5")
                wait("closed", "5")
                self.assertIsNone(helper.process.poll(), "closed helper must remain reusable")
                opening("6", screen="nonexistent-output")
                wait("unavailable", "6")
                opening("7", view="grid", limit=5)
                shown = wait("shown", "7")
                self.assertEqual((shown["view"], shown["items"]), ("grid", 5))
                left, right = shown["zone"]  # Grid: its whole panel, centred on the anchor
                self.assertLess(left, 0)
                self.assertGreater(right, 0)
                self.assertGreater(right - left, 400)
                opening("8", view="grid", limit=99)
                shown = wait("shown", "8")
                self.assertEqual((shown["limit"], shown["items"]), (50, 50))
                opening("9", view="fan", limit=3)
                shown = wait("shown", "9")
                self.assertEqual((shown["view"], shown["items"]), ("fan", 3))
                opening("10", root / "missing")
                wait("shown", "10")  # unavailable folder is a visible error, not a crash
                helper.finish()

    def test_warm_prepares_silently_and_the_next_opening_shows(self):
        # The dock sends a fresh helper the last Grid opening as "warm"
        # (src/stacks.rs): it prepares that folder without mapping or
        # reporting anything, and only while idle.
        with tempfile.TemporaryDirectory(prefix="surfboard-hosted-warm-") as directory:
            root = Path(directory)
            folder = root / "warm folder"
            folder.mkdir()
            for i in range(8):
                (folder / f"file-{i}.txt").write_text("fixture")
            with Helper(self, root) as helper:
                send, wait, quiet = helper.send, helper.wait, helper.quiet
                output = os.environ["STACKS_TEST_OUTPUT"]

                def request(op, token=None, target=folder, screen=output):
                    message = dict(op=op, folder=str(target), screen=screen, x=1400, bottom=90,
                                   view="grid", limit=5, scale=1.5)
                    if token:
                        message["token"] = token
                    send(**message)

                wait("ready")
                request("warm")
                request("warm", target=root / "missing")
                request("warm", screen="nonexistent-output")
                self.assertEqual(quiet(1.5), [], "a warm-up reports nothing")
                request("open", "1")
                shown = wait("shown", "1")
                self.assertEqual((shown["view"], shown["items"]), ("grid", 5))
                request("warm", target=root)  # not while a stack is open
                self.assertEqual([m for m in quiet(1.0) if m.get("event") != "opened"], [])
                send(op="close", token="1")
                wait("closed", "1")
                request("open", "2")
                shown = wait("shown", "2")
                self.assertEqual(shown["items"], 5, "the ignored warm-up left the folder alone")
                send(op="close", token="2")
                wait("closed", "2")
                helper.finish()

    @unittest.skipUnless(os.environ.get("STACKS_TEST_UNPLUG_OUTPUT"),
                         "requires a second output it may disable (a disposable compositor only)")
    def test_outputs_transfer_and_unplug(self):
        """A stack moves between outputs; it closes when its output goes away
        while shown, opening or closing, stays when the other one goes, and
        opens there again once the output returns."""
        stay, gone = os.environ["STACKS_TEST_OUTPUT"], os.environ["STACKS_TEST_UNPLUG_OUTPUT"]

        def output(state):
            subprocess.run(["kscreen-doctor", f"output.{gone}.{state}"], check=True,
                           capture_output=True, timeout=10)

        with tempfile.TemporaryDirectory(prefix="surfboard-outputs-") as directory:
            root = Path(directory)
            folder = root / "folder"
            folder.mkdir()
            for i in range(30):
                (folder / f"file-{i}.txt").write_text("fixture")
            with Helper(self, root) as helper:
                send, wait = helper.send, helper.wait

                def opening(token, screen, view="grid"):
                    send(op="open", token=token, folder=str(folder), screen=screen, x=600, bottom=90,
                         view=view, limit=20)

                def replug(token):
                    # The helper learns of the returning output a moment later.
                    output("enable")
                    for attempt in range(20):
                        opening(f"{token}.{attempt}", gone)
                        if wait(("shown", "unavailable"), f"{token}.{attempt}")["event"] == "shown":
                            send(op="close", token=f"{token}.{attempt}")
                            wait("closed", f"{token}.{attempt}")
                            return
                        time.sleep(.25)
                    self.fail("the returning output never took a stack")

                try:
                    wait("ready")
                    opening("1", gone)
                    wait("shown", "1")
                    opening("2", stay, "fan")  # transfer: closes on the old output first
                    wait("closed", "1")
                    wait("shown", "2")
                    opening("3", gone)
                    wait("closed", "2")
                    wait("shown", "3")
                    output("disable")  # while shown
                    wait("closed", "3")
                    opening("4", stay)
                    wait("shown", "4")
                    send(op="close", token="4")
                    wait("closed", "4")
                    opening("5", gone)
                    wait("unavailable", "5")
                    replug("6")
                    opening("7", gone)
                    wait("opened", "7")
                    output("disable")  # while opening
                    wait("closed", "7")
                    replug("8")
                    opening("9", gone)
                    wait("shown", "9")
                    send(op="close", token="9")
                    wait("closing", "9")
                    output("disable")  # while closing
                    wait("closed", "9")
                    self.assertFalse([m for m in helper.quiet(1) if m.get("event") == "closed"], "closed once")
                    replug("10")
                    opening("11", stay)
                    wait("shown", "11")
                    output("disable")  # the other output
                    self.assertFalse([m for m in helper.quiet(1.5) if m.get("event") in ("closing", "closed")],
                                     "a stack stays open when another output goes away")
                    send(op="close", token="11")
                    wait("closed", "11")
                    replug("12")
                    helper.finish()
                finally:
                    subprocess.run(["kscreen-doctor", f"output.{gone}.enable"], capture_output=True, timeout=10)
