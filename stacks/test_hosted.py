"""Resident helper integration on real Wayland; opt in with STACKS_TEST_OUTPUT.

STACKS_TEST_OUTPUT=eDP-1 python3 -m unittest discover -s stacks -p test_hosted.py
All folder/cache state is disposable. The helper briefly maps real Fan windows.
STACKS_TEST_LAUNCHER selects a staged/installed launcher for the lifecycle test.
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

from runtime import resolve


@unittest.skipUnless(os.environ.get("STACKS_TEST_OUTPUT"), "requires explicit Wayland output")
class HostedTests(unittest.TestCase):
    def test_shell_keyboard_lifecycle(self):
        repo = Path(__file__).resolve().parents[1]
        with tempfile.TemporaryDirectory(prefix="surfboard-keyboard-") as directory:
            root = Path(directory)
            (root / "one.txt").write_text("fixture")
            state = root / "state.json"
            state.write_text(json.dumps({"gridSubtitle": 2}))
            env = dict(os.environ, QML_IMPORT_PATH=str(repo / "build/stacks-native"),
                       SURFBOARD_STACK_HOST="1", SURFBOARD_STACK_VIEW="fan",
                       SURFBOARD_STACK_FOLDER=str(root), SURFBOARD_STACK_TOOLTIP="{}",
                       SURFBOARD_STACK_PLATE="{}", SURFBOARD_STACK_CACHE=str(root / "cache"),
                       SURFBOARD_STACK_STATE=str(state),
                       SURFBOARD_STACK_BACKEND=str(repo / "stacks/folder.py"))
            with tempfile.TemporaryFile(mode="w+") as output:
                process = subprocess.Popen([
                    str(resolve(repo / "stacks", os.environ)["binary"]), "--path",
                    str(repo / "stacks/ui/ShellKeyboardTest.qml")],
                    stdin=subprocess.PIPE, stdout=output, stderr=output, env=env)
                try:
                    code = process.wait(timeout=20)
                    output.seek(0)
                    diagnostics = output.read()
                    self.assertEqual(code, 0, diagnostics)
                    self.assertIn("PASS: production Fan/Grid keyboard focus and Escape lifecycle", diagnostics)
                    for problem in ("ReferenceError", "TypeError", "Cannot assign", "is not a type"):
                        self.assertNotIn(problem, diagnostics)
                    # The Grid's subtitle choice was saved for the next run.
                    self.assertEqual(json.loads(state.read_text())["gridSubtitle"], 3)
                finally:
                    if process.poll() is None:
                        process.kill()
                        process.wait(timeout=5)
                    process.stdin.close()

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
            launcher = Path(os.environ.get("STACKS_TEST_LAUNCHER") or Path(__file__).resolve().parent / "launch.py")
            env = dict(os.environ, SURFBOARD_STACK_TOOLTIP="{}", SURFBOARD_STACK_PLATE="{}",
                       SURFBOARD_STACK_STATE=str(root / "state.json"))
            with (root / "stderr").open("w+") as errors:
                process = subprocess.Popen(["python3", str(launcher), "--host", "--cache", str(root / "cache")],
                                           stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=errors,
                                           text=True, env=env)
                messages = queue.Queue()
                lines = []

                def read():
                    for line in process.stdout:
                        lines.append(line)
                        try:
                            messages.put(json.loads(line))
                        except ValueError:
                            pass
                    messages.put({"event": "EOF"})

                reader = threading.Thread(target=read, daemon=True)
                reader.start()

                def send(**message):
                    process.stdin.write(json.dumps(message) + "\n")
                    process.stdin.flush()

                def wait(event, token=None):
                    end = time.monotonic() + 8
                    while time.monotonic() < end:
                        try:
                            message = messages.get(timeout=max(.01, end - time.monotonic()))
                        except queue.Empty:
                            break
                        self.assertNotEqual(message.get("event"), "EOF", "helper exited: " + "".join(lines))
                        if message.get("event") == event and (token is None or message.get("token") == token):
                            return message
                    errors.flush()
                    errors.seek(0)
                    self.fail(f"No {event}/{token}: {''.join(lines)}\n{errors.read()}")

                def opening(token, folder=first, screen=None, view="fan", limit=None):
                    send(op="open", token=token, folder=str(folder),
                         screen=screen or os.environ["STACKS_TEST_OUTPUT"], x=1400, bottom=90, view=view, limit=limit)

                try:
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
                    self.assertIsNone(process.poll(), "closed helper must remain reusable")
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
                    process.stdin.close()
                    self.assertEqual(process.wait(timeout=8), 0)
                    reader.join(timeout=2)
                    errors.flush()
                    errors.seek(0)
                    diagnostics = "".join(lines) + errors.read()
                    for problem in ("ReferenceError", "TypeError", "Cannot assign", "is not a type"):
                        self.assertNotIn(problem, diagnostics)
                finally:
                    if process.poll() is None:
                        process.terminate()
                        process.wait(timeout=5)
                    if not process.stdin.closed:
                        process.stdin.close()
                    process.stdout.close()
