"""Resident helper integration on real Wayland; opt in with STACKS_TEST_OUTPUT.

STACKS_TEST_OUTPUT=eDP-1 python3 -m unittest discover -s stacks -p test_hosted.py
All folder/cache state is disposable. The helper briefly maps real Fan windows.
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


@unittest.skipUnless(os.environ.get("STACKS_TEST_OUTPUT"), "requires explicit Wayland output")
class HostedTests(unittest.TestCase):
    def test_reuse_reversal_transfer_cancellation_and_host_exit(self):
        with tempfile.TemporaryDirectory(prefix="surfboard-hosted-") as directory:
            root = Path(directory)
            first, second = root / "first ' folder", root / "second"
            first.mkdir()
            second.mkdir()
            (first / "one.txt").write_text("one")
            (second / "two.txt").write_text("two")
            launcher = Path(__file__).resolve().parent / "launch.py"
            env = dict(os.environ, SURFBOARD_STACK_TOOLTIP="{}")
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
                            return
                    errors.flush()
                    errors.seek(0)
                    self.fail(f"No {event}/{token}: {''.join(lines)}\n{errors.read()}")

                def opening(token, folder=first, screen=None):
                    send(op="open", token=token, folder=str(folder),
                         screen=screen or os.environ["STACKS_TEST_OUTPUT"], x=1400, bottom=90)

                try:
                    wait("ready")
                    opening("1")
                    wait("shown", "1")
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
                    opening("7", root / "missing")
                    wait("shown", "7")  # unavailable folder is a visible error, not a crash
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
