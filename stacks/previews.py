"""Shared bounded image/video preview cache. Unsupported media keeps its icon."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import tempfile
import time
import warnings

from PIL import Image, ImageOps, UnidentifiedImageError
from video_previews import MAX_VIDEO_BYTES, VIDEO_TIMEOUT, extract_frame, within_limit

# Inspect the header before enforcing the *decoded* working-set limit. JPEG's
# native reduced-resolution decode handles large photos without a full raster.
Image.MAX_IMAGE_PIXELS = None
MAX_DECODE_PIXELS = 40_000_000
VIDEO_FAILURE_TTL = 24 * 60 * 60


def signature(path):
    info = path.stat()
    return (info.st_dev, info.st_ino, info.st_mtime_ns, info.st_size)


# A cached preview averages about 63 KB (the user's cache: 64 files, 4.0 MB,
# the largest 113 KB), so a budget in MiB allows about 16 previews per MiB.
PREVIEWS_PER_MIB = 16


class PreviewCache:
    """Previews across folders, bounded by count and bytes. Callers prune once
    per run (the folder adapter, after its previews): pruning stats every
    cached file, about 8 µs each, so doing it per generated preview would cost
    a large cache that much for every file."""

    @classmethod
    def with_budget(cls, root, mib, **options):
        """Settings → Stacks → Preview cache: `mib` MiB and 16 previews per MiB."""
        mib = max(1, int(mib))
        return cls(root, entries=mib * PREVIEWS_PER_MIB, byte_limit=mib * 1024 * 1024, **options)

    def __init__(self, root, entries=64, byte_limit=32 * 1024 * 1024, edge=256, markers=256,
                 max_video_bytes=MAX_VIDEO_BYTES):
        self.root = Path(root).expanduser().absolute()
        # Settings → Stacks → Video previews; None has no size limit.
        self.max_video_bytes = max_video_bytes
        self.entries = entries
        self.byte_limit = byte_limit
        self.edge = edge
        self.markers = markers
        self._video_tools_available = None

    def preview(self, source, expected_mtime=None, expected_size=None, *, kind="image", timeout=VIDEO_TIMEOUT):
        before = signature(source)
        if expected_mtime is not None and (str(before[2]) != expected_mtime or before[3] != expected_size):
            return None, False
        # Reject before even looking for an old cached video preview.
        if kind not in ("image", "video") or (kind == "video" and not within_limit(before[3], self.max_video_bytes)):
            return None, False
        version = "video-1" if kind == "video" else 1
        key = hashlib.sha256(json.dumps([str(source), before, self.edge, version]).encode()).hexdigest()
        self.root.mkdir(parents=True, exist_ok=True)
        destination = self.root / (key + ".png")
        if destination.is_file():
            try:
                with Image.open(destination) as cached:
                    cached.verify()
                if signature(source) != before:
                    return None, False
                destination.touch()
                return destination, True
            except (OSError, SyntaxError, ValueError):
                destination.unlink(missing_ok=True)
        failure = self.root / (key + ".skip")
        if kind == "video":
            try:
                if time.time() - failure.stat().st_mtime < VIDEO_FAILURE_TTL:
                    return None, False
                failure.unlink(missing_ok=True)
            except FileNotFoundError:
                pass
            # Resolve once per cache/adapter, not once per selected video. Do
            # not remember missing tools as a media failure: installing them
            # must work on the next opening, without waiting for marker expiry.
            if self._video_tools_available is None:
                self._video_tools_available = all([shutil.which("ffmpeg"), shutil.which("ffprobe")])
            if not self._video_tools_available or timeout <= 0:
                return None, False
        temporary = None
        try:
            with tempfile.NamedTemporaryFile(dir=self.root, prefix=".preview-", suffix=".tmp", delete=False) as output:
                temporary = Path(output.name)
            with warnings.catch_warnings():
                warnings.simplefilter("error", Image.DecompressionBombWarning)
                if kind == "video" and not extract_frame(source, temporary, self.edge, timeout,
                                                         max_bytes=self.max_video_bytes):
                    # A shortened end-of-batch attempt is retried next opening.
                    # Full-budget failures expire too, so transient IO/decoder
                    # problems cannot permanently suppress an unchanged file.
                    if timeout >= VIDEO_TIMEOUT and signature(source) == before:
                        failure.touch()
                    return None, False
                with Image.open(temporary if kind == "video" else source) as original:
                    original.draft("RGB", (self.edge, self.edge))
                    if original.width * original.height > MAX_DECODE_PIXELS:
                        return None, False
                    original.seek(0)
                    original.thumbnail((self.edge, self.edge))
                    thumb = ImageOps.exif_transpose(original).convert("RGBA")
                thumb.save(temporary, format="PNG")
            if signature(source) != before:
                return None, False
            temporary.replace(destination)
            return destination, False
        except (OSError, ValueError, SyntaxError, UnidentifiedImageError,
                Image.DecompressionBombError, Image.DecompressionBombWarning):
            return None, False
        finally:
            if temporary:
                temporary.unlink(missing_ok=True)

    def prune(self):
        # Only our own hashed files. Concurrent openings may evict/recreate files;
        # source signatures and atomic rename prevent publishing partial images.
        files = []
        marker_files = []
        for path in self.root.glob("*"):
            if path.suffix not in (".png", ".skip") or len(path.stem) != 64 or any(
                    c not in "0123456789abcdef" for c in path.stem):
                continue
            try:
                info = path.stat()
                if path.suffix == ".skip":
                    marker_files.append((info.st_mtime_ns, path))
                else:
                    files.append((info.st_mtime_ns, path, info.st_size))
            except FileNotFoundError:
                pass
        files.sort(reverse=True)
        used = 0
        for index, (_, path, size) in enumerate(files):
            used += size
            if index >= self.entries or used > self.byte_limit:
                path.unlink(missing_ok=True)
        # Failed media must never displace usable previews from other folders.
        marker_files.sort(reverse=True)
        for index, (_, path) in enumerate(marker_files):
            if index >= self.markers:
                path.unlink(missing_ok=True)
