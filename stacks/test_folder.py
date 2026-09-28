import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from PIL import Image
from folder import on_mount, select, unavailable_reason
from previews import PreviewCache


class FolderTests(unittest.TestCase):
    def test_large_folder_selection_and_filter_before_limit(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for i in range(8600):
                file = root / f"entry-{i:05}.txt"
                file.touch()
                os.utime(file, ns=(i * 1000000, i * 1000000))
            result = select(root)
            self.assertEqual(result["entries"], 8600)
            self.assertEqual(len(result["items"]), 50)
            self.assertEqual(result["items"][0]["name"], "entry-08599.txt")
            self.assertEqual(select(root, 8, "00001")["items"][0]["name"], "entry-00001.txt")

    def test_unusual_names_ties_hidden_and_symlink_folder(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            folder = root / "folder"
            folder.mkdir()
            names = ["a\nline.png", " leading space ", "quote'$.png", "日本語.png"]
            for name in names + [".hidden"]:
                path = folder / name
                path.touch()
                os.utime(path, ns=(100, 100))
            link = root / "link"
            link.symlink_to(folder)
            result = select(link)
            self.assertEqual([item["name"] for item in result["items"]], sorted(names))
            self.assertIn("%0A", next(item["uri"] for item in result["items"] if "\n" in item["name"]))
            self.assertEqual(len(select(link, hidden=True)["items"]), 5)

    def test_totals_count_every_match_not_just_the_selection(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for i in range(60):
                (root / f"file-{i:02}.bin").write_bytes(b"x" * i)
            for i in range(3):
                (root / f"dir-{i}").mkdir()
            (root / ".hidden").write_bytes(b"x" * 1000)
            result = select(root, 5)
            self.assertEqual(len(result["items"]), 5)
            self.assertEqual((result["matches"], result["directories"]), (63, 3))
            self.assertEqual(result["bytes"], sum(range(60)))
            filtered = select(root, 5, "dir")
            self.assertEqual((filtered["matches"], filtered["directories"], filtered["bytes"]), (3, 3, 0))

    def test_invalid_limit_and_missing_folder(self):
        with self.assertRaises(ValueError):
            select("/tmp", 51)
        with self.assertRaises(FileNotFoundError):
            select("/nonexistent-surfboard-test-folder")

    def test_unavailable_reasons(self):
        def reason(path):
            try:
                select(path)
            except OSError as error:
                return unavailable_reason(error, path)
            return None
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "file").touch()
            locked = root / "locked"
            locked.mkdir()
            self.assertEqual(reason(root / "gone"), "This folder was moved or deleted.")
            self.assertEqual(reason(root / "file"), "This is no longer a folder.")
            if os.geteuid() != 0:
                locked.chmod(0)
                try:
                    self.assertEqual(reason(locked), "You don't have permission to open this folder.")
                finally:
                    locked.chmod(0o700)
            # A link into a mount location counts as offline when its target is gone.
            (root / "usb").symlink_to("/run/media/nobody/USB/Photos")
            self.assertEqual(reason(root / "usb"), "This folder's drive or network share isn't connected.")
        self.assertEqual(reason("/run/media/nobody/USB/Photos"),
                         "This folder's drive or network share isn't connected.")

    def test_mount_locations(self):
        for path in ("/run/media/me/USB", "/media/disk/a", "/mnt/nas", "/mnt", "/run/user/1000/gvfs/smb-share:server=nas"):
            self.assertTrue(on_mount(path), path)
        for path in ("/home/me/mnt", "/run/mediafoo/x", "/mntx", "/run/user/1000/doc/x", "/run/user/1000", "/"):
            self.assertFalse(on_mount(path), path)


class PreviewTests(unittest.TestCase):
    def test_jpeg_downsamples_before_working_set_limit(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            image = Image.new("RGB", (2048, 1024), "green")
            image.save(root / "photo.jpg")
            image.save(root / "photo.png")
            cache = PreviewCache(root / "cache")
            with patch("previews.MAX_DECODE_PIXELS", 1_000_000):
                self.assertIsNotNone(cache.preview(root / "photo.jpg")[0])
                self.assertEqual(cache.preview(root / "photo.png"), (None, False))

    def test_hit_replacement_and_corrupt_cache(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "image.png"
            Image.new("RGBA", (900, 450), (255, 0, 0, 128)).save(source)
            cache = PreviewCache(root / "cache")
            path, hit = cache.preview(source)
            self.assertFalse(hit)
            with Image.open(path) as preview:
                self.assertEqual(preview.size, (256, 128))
                self.assertEqual(preview.getpixel((0, 0))[3], 128)
            self.assertEqual(cache.preview(source), (path, True))
            path.write_bytes(b"broken")
            self.assertEqual(cache.preview(source), (path, False))
            old = source.stat()
            Image.new("RGB", (100, 200), "blue").save(source)
            self.assertEqual(cache.preview(source, str(old.st_mtime_ns), old.st_size), (None, False))
            self.assertNotEqual(cache.preview(source)[0], path)

    def test_eviction_is_bounded_across_files_and_bad_images_fall_back(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            cache = PreviewCache(root / "cache", entries=2)
            for i in range(5):
                source = root / f"{i}.png"
                Image.new("RGB", (50, 50), (i, 0, 0)).save(source)
                cache.preview(source)
            # Generating does not prune; the adapter prunes once per run.
            self.assertEqual(len(list(cache.root.glob("*.png"))), 5)
            cache.prune()
            self.assertEqual(len(list(cache.root.glob("*.png"))), 2)
            broken = root / "broken.png"
            broken.write_bytes(b"not an image")
            self.assertEqual(cache.preview(broken), (None, False))
            cache.byte_limit = 1
            cache.prune()
            self.assertEqual(list(cache.root.glob("*.png")), [])

    def test_budget_in_mib_bounds_count_and_bytes(self):
        cache = PreviewCache.with_budget("/nonexistent", 64)
        self.assertEqual((cache.entries, cache.byte_limit), (1024, 64 * 1024 * 1024))
        self.assertEqual(PreviewCache.with_budget("/x", 4096).entries, 65536)

    def test_adapter_prunes_once_per_run_with_its_budget(self):
        import contextlib, io, sys
        from unittest.mock import patch
        import folder
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for i in range(4):
                Image.new("RGB", (40, 40), (i, 0, 0)).save(root / f"{i}.png")
            with patch.object(sys, "argv", ["folder.py", str(root), "--cache", str(root / "cache"),
                                            "--cache-mib", "128"]), \
                 patch("previews.PreviewCache.prune") as prune, \
                 patch("folder.signal.signal"), contextlib.redirect_stdout(io.StringIO()) as output:
                self.assertEqual(folder.main(), 0)
            self.assertEqual(prune.call_count, 1)
            done = [line for line in output.getvalue().splitlines() if '"done"' in line]
            self.assertIn('"generated": 4', done[0])
            self.assertEqual(len(list((root / "cache").glob("*.png"))), 4)


if __name__ == "__main__":
    unittest.main()
