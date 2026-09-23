import os
import contextlib
import io
import json
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

from PIL import Image
from previews import PreviewCache
from video_previews import MAX_VIDEO_BYTES, _run, extract_frame
import folder


def fake_frame(source, destination, edge, timeout):
    Image.new('RGB', (edge, edge // 2), 'blue').save(destination, format='PNG')
    return True


class VideoCacheTests(unittest.TestCase):
    def test_large_decoded_frames_and_audio_only_skip_decoder(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / 'clip.mp4'
            source.write_bytes(b'video')
            for metadata in ({'streams': []}, {'streams': [{'width': 10000, 'height': 10000}]}):
                with patch('video_previews._run', return_value=json.dumps(metadata).encode()) as run:
                    self.assertFalse(extract_frame(source, root / 'frame.png', 256))
                    self.assertEqual(run.call_count, 1)  # Probe only, no frame decoding.

    def test_adapter_prioritizes_photos_and_stops_starting_videos_at_deadline(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for name in ('1.mp4', '2.mp4', 'photo.png'):
                (root / name).touch()
            clock = [100.0]
            processed = []
            def preview(source, *args, **kwargs):
                processed.append(source.name)
                if kwargs['kind'] == 'video':
                    clock[0] += 21  # No sleeps: simulate exhaustion of the opening's budget.
                return None, False
            output = io.StringIO()
            with patch.object(sys, 'argv', ['folder.py', str(root), '--cache', str(root / 'cache')]), \
                 patch('previews.PreviewCache.preview', side_effect=preview), \
                 patch('folder.time.monotonic', side_effect=lambda: clock[0]), \
                 patch('folder.signal.signal'), contextlib.redirect_stdout(output):
                self.assertEqual(folder.main(), 0)
            self.assertEqual(processed[0], 'photo.png')
            self.assertEqual(len(processed), 2)
            self.assertEqual(json.loads(output.getvalue().splitlines()[-1])['type'], 'done')

    def test_size_boundary_before_cache_or_extractor(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for size in (MAX_VIDEO_BYTES - 1, MAX_VIDEO_BYTES, MAX_VIDEO_BYTES + 1):
                source = root / f'{size}.mp4'
                with source.open('wb') as file:
                    file.truncate(size)  # Sparse disposable fixtures, not 1.5GB of media.
                cache = PreviewCache(root / f'cache-{size}')
                with patch('previews.extract_frame', side_effect=fake_frame) as extract:
                    preview, hit = cache.preview(source, kind='video')
                    self.assertFalse(hit)
                    self.assertEqual(extract.call_count, int(size <= MAX_VIDEO_BYTES))
                    self.assertEqual(preview is not None, size <= MAX_VIDEO_BYTES)
                    if size > MAX_VIDEO_BYTES:
                        self.assertFalse(cache.root.exists())

    def test_video_hits_growth_replacement_and_shared_eviction(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            first, second = root / 'first', root / 'second'
            first.mkdir(); second.mkdir()
            source = first / 'video.mp4'
            source.write_bytes(b'video')
            cache = PreviewCache(root / 'cache', entries=2)
            with patch('previews.extract_frame', side_effect=fake_frame) as extract:
                path, _ = cache.preview(source, kind='video')
                self.assertEqual(cache.preview(source, kind='video'), (path, True))
                self.assertEqual(extract.call_count, 1)
                before = source.stat()
                source.write_bytes(b'replaced video')
                self.assertEqual(cache.preview(source, str(before.st_mtime_ns), before.st_size,
                                               kind='video'), (None, False))
                replacement, _ = cache.preview(source, kind='video')
                self.assertNotEqual(path, replacement)
                with source.open('r+b') as file:
                    file.truncate(MAX_VIDEO_BYTES + 1)
                self.assertEqual(cache.preview(source, kind='video'), (None, False))
                self.assertEqual(extract.call_count, 2)
                # Reusing a cache across folders/media must retain its global bound.
                photo = second / 'photo.png'
                Image.new('RGB', (32, 32), 'red').save(photo)
                cache.preview(photo)
                self.assertEqual(len(list(cache.root.glob('*.png'))), 2)

    def test_replaced_source_and_failed_extraction_never_publish(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / 'video.mp4'
            source.write_bytes(b'video')
            cache = PreviewCache(root / 'cache')
            def replace(*args):
                fake_frame(*args)
                source.write_bytes(b'replacement')
                return True
            for extractor in (replace, lambda *args: False):
                with patch('previews.extract_frame', side_effect=extractor):
                    self.assertEqual(cache.preview(source, kind='video'), (None, False))
                self.assertEqual(list(cache.root.iterdir()), [])
            with patch('video_previews.subprocess.Popen', side_effect=FileNotFoundError):
                self.assertEqual(cache.preview(source, kind='video'), (None, False))
            self.assertEqual(list(cache.root.iterdir()), [])

    def test_timeout_kills_and_reaps_child(self):
        children = []
        popen = subprocess.Popen
        def launch(*args, **kwargs):
            child = popen(*args, **kwargs)
            children.append(child)
            return child
        with patch('video_previews.subprocess.Popen', side_effect=launch):
            with self.assertRaises(subprocess.TimeoutExpired):
                _run([sys.executable, '-c', 'import time; time.sleep(60)'], time.monotonic() + 0.05)
        self.assertIsNotNone(children[0].poll())

    def test_adapter_cancel_kills_extractor_and_cleans_temporary(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            media, tools = root / 'media', root / 'tools'
            media.mkdir(); tools.mkdir()
            (media / 'clip.mp4').write_bytes(b'fake video')
            probe = tools / 'ffprobe'
            probe.write_text('#!/usr/bin/env python3\nprint(\'{"streams":[{"width":160,"height":90,"duration":"3"}]}\')\n')
            decoder = tools / 'ffmpeg'
            decoder.write_text('#!/usr/bin/env python3\nimport os,time\nfrom pathlib import Path\nPath(os.environ["VIDEO_TEST_PID"]).write_text(str(os.getpid()))\ntime.sleep(60)\n')
            probe.chmod(0o755); decoder.chmod(0o755)
            pidfile = root / 'pid'
            env = dict(os.environ, PATH=str(tools) + os.pathsep + os.environ['PATH'],
                       VIDEO_TEST_PID=str(pidfile))
            adapter = subprocess.Popen([sys.executable, str(Path(__file__).with_name('folder.py')),
                                        str(media), '--cache', str(root / 'cache')],
                                       env=env, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
            try:
                deadline = time.monotonic() + 3
                while not pidfile.exists() and time.monotonic() < deadline:
                    time.sleep(0.01)
                self.assertTrue(pidfile.exists())
                pid = int(pidfile.read_text())
                adapter.send_signal(signal.SIGTERM)
                _, error = adapter.communicate(timeout=3)
                self.assertEqual(adapter.returncode, 0, error)
                with self.assertRaises(ProcessLookupError):
                    os.kill(pid, 0)
                self.assertEqual(list((root / 'cache').iterdir()), [])
            finally:
                if adapter.poll() is None:
                    adapter.kill()
                adapter.communicate()


@unittest.skipUnless(shutil.which('ffmpeg') and shutil.which('ffprobe'), 'FFmpeg tools not installed')
class VideoExtractionTests(unittest.TestCase):
    def test_real_frame_rotation_cache_and_corrupt_fallback(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "video ' $ spaces.mp4"
            subprocess.run(['ffmpeg', '-v', 'error', '-f', 'lavfi', '-i',
                            'testsrc2=size=160x90:rate=10', '-t', '0.3', '-c:v', 'mpeg4',
                            '-threads', '1', str(source)], check=True, timeout=10)
            cache = PreviewCache(root / 'cache')
            path, hit = cache.preview(source, kind='video')
            self.assertFalse(hit)
            self.assertIsNotNone(path)
            with Image.open(path) as image:
                self.assertEqual(image.size, (256, 144))
                self.assertGreater(len(image.getcolors(256 * 256) or []), 10)
            with patch('video_previews.subprocess.Popen', side_effect=AssertionError('cache hit spawned decoder')):
                self.assertEqual(cache.preview(source, kind='video'), (path, True))
            rotated = root / 'portrait.mp4'
            subprocess.run(['ffmpeg', '-v', 'error', '-display_rotation', '90', '-i', str(source),
                            '-c', 'copy', str(rotated)], check=True, timeout=10)
            portrait, _ = cache.preview(rotated, kind='video')
            with Image.open(portrait) as image:
                self.assertEqual(image.size, (144, 256))
            corrupt = root / 'bad.mp4'
            corrupt.write_bytes(b'not a video')
            self.assertEqual(cache.preview(corrupt, kind='video'), (None, False))
            self.assertEqual(list(cache.root.glob('.preview-*')), [])


if __name__ == '__main__':
    unittest.main()
