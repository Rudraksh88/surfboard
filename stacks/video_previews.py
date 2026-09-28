"""Bounded, cancellable extraction of one local video frame, off the UI thread."""
import json
import math
from pathlib import Path
import subprocess
import time

MAX_VIDEO_BYTES = 500_000_000
MAX_VIDEO_PIXELS = 40_000_000
VIDEO_TIMEOUT = 4.0
VIDEO_BATCH_SECONDS = 20.0


def _run(command, deadline, capture=False):
    remaining = deadline - time.monotonic()
    if remaining <= 0:
        return None
    # No shell, stdin, network protocols, or inherited playback session. Killing
    # the adapter raises SystemExit; finally kills/reaps its active child too.
    process = subprocess.Popen(command, stdin=subprocess.DEVNULL,
                               stdout=subprocess.PIPE if capture else subprocess.DEVNULL,
                               stderr=subprocess.DEVNULL)
    try:
        output, _ = process.communicate(timeout=remaining)
        return (output if capture else b"") if process.returncode == 0 else None
    finally:
        if process.poll() is None:
            process.kill()
        process.wait()


def within_limit(size, max_bytes):
    """Video sources above `max_bytes` keep their icon; None has no limit."""
    return max_bytes is None or size <= max_bytes


def extract_frame(source, destination, edge, timeout=VIDEO_TIMEOUT, max_bytes=MAX_VIDEO_BYTES):
    """Write one PNG; missing tools, malformed files and slow decoders fall back."""
    source = Path(source).absolute()
    deadline = time.monotonic() + timeout
    try:
        if not within_limit(source.stat().st_size, max_bytes):
            return False
        data = _run([
            "ffprobe", "-v", "error", "-protocol_whitelist", "file",
            "-probesize", "4194304", "-analyzeduration", "2000000",
            "-select_streams", "V:0", "-show_entries",
            "stream=width,height,duration:format=duration", "-of", "json", str(source),
        ], deadline, capture=True)
        if not data:
            return False
        metadata = json.loads(data)
        streams = metadata.get("streams", [])
        if not streams:
            return False
        stream = streams[0]
        width, height = int(stream.get("width", 0)), int(stream.get("height", 0))
        if min(width, height) <= 0 or width * height > MAX_VIDEO_PIXELS:
            return False
        seek = 0.0
        for duration in (stream.get("duration"), metadata.get("format", {}).get("duration")):
            try:
                seconds = float(duration)
                if math.isfinite(seconds) and seconds > 0:
                    seek = min(seconds * 0.1, 30.0)
                    break
            except (TypeError, ValueError):
                pass
        # Like thumbfast's fast seek, choose a nearby keyframe rather than
        # decoding forward to an exact time. Passthrough timestamps avoid
        # dropping that earlier frame and needlessly decoding another GOP.
        # Autorotation and square-pixel scaling preserve display aspect.
        command = [
            "ffmpeg", "-v", "error", "-nostdin", "-y", "-threads", "1",
            "-filter_threads", "1", "-protocol_whitelist", "file",
            "-probesize", "4194304", "-analyzeduration", "2000000",
            "-ss", str(seek), "-noaccurate_seek", "-skip_loop_filter", "all",
            "-flags2", "+fast", "-skip_frame", "nokey",
            "-i", str(source), "-map", "0:V:0",
            "-an", "-sn", "-dn", "-frames:v", "1", "-vf",
            f"scale={edge}:{edge}:force_original_aspect_ratio=decrease:reset_sar=1:flags=fast_bilinear",
            "-threads", "1", "-c:v", "png", "-f", "image2", "-update", "1",
            "-fps_mode", "passthrough", str(destination),
        ]
        if _run(command, deadline) is None:
            return False
        return destination.is_file() and destination.stat().st_size > 0
    except (OSError, ValueError, TypeError, KeyError, subprocess.TimeoutExpired):
        return False
