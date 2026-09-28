#!/usr/bin/env python3
"""One opening, one bounded selection; newline-delimited JSON, never shell text."""
import argparse
import heapq
import json
import mimetypes
import os
from pathlib import Path
import signal
import stat
import time


def select(folder, limit=50, query="", hidden=False):
    """Scan metadata but retain only limit candidates. No preview or MIME work here."""
    if not 1 <= limit <= 50:
        raise ValueError("limit must be between 1 and 50")
    folder = Path(folder).expanduser().absolute()
    # Totals over every match, for the Grid header: `directories` among them
    # and `bytes` of the regular files. Matches are stat'ed anyway.
    counts = {"entries": 0, "matches": 0, "skipped": 0, "directories": 0, "bytes": 0}
    query = query.casefold()

    def candidates():
        with os.scandir(folder) as entries:
            for entry in entries:
                if not hidden and entry.name.startswith("."):
                    continue
                counts["entries"] += 1
                if query not in entry.name.casefold():
                    continue
                try:
                    info = entry.stat()
                except OSError:
                    counts["skipped"] += 1
                    continue
                directory = stat.S_ISDIR(info.st_mode)
                if not (directory or stat.S_ISREG(info.st_mode)):
                    continue
                counts["matches"] += 1
                if directory:
                    counts["directories"] += 1
                else:
                    counts["bytes"] += info.st_size
                yield (-info.st_mtime_ns, entry.name, entry.path, info)

    best = heapq.nsmallest(limit, candidates(), key=lambda item: item[:2])
    items = []
    for _, name, path, info in best:
        uri = Path(path).as_uri()
        directory = stat.S_ISDIR(info.st_mode)
        mime = "inode/directory" if directory else mimetypes.guess_type(name)[0] or "application/octet-stream"
        category = mime.split("/")[0]
        icon = "folder" if directory else {
            "image": "image-x-generic", "video": "video-x-generic",
            "audio": "audio-x-generic", "text": "text-x-generic",
        }.get(category, "application-pdf" if mime == "application/pdf" else "application-x-generic")
        items.append(dict(id=uri, uri=uri, path=path, name=name, directory=directory,
                          mime=mime, icon=icon, preview="", size=info.st_size,
                          mtime_ns=str(info.st_mtime_ns)))
    return dict(folder=str(folder), uri=folder.as_uri(), items=items, **counts)


# Where drives and network shares come and go: a folder missing under one of
# these is offline rather than moved or deleted.
MOUNT_ROOTS = ("/run/media", "/media", "/mnt")


def on_mount(path):
    """True for a path under a removable or network mount location: the roots
    above, or a GVFS share in /run/user/<uid>/gvfs."""
    for candidate in {os.path.abspath(path), os.path.realpath(path)}:
        parts = Path(candidate).parts
        if any(Path(candidate).is_relative_to(root) for root in MOUNT_ROOTS):
            return True
        if parts[:3] == ("/", "run", "user") and len(parts) > 4 and parts[4] == "gvfs":
            return True
    return False


def unavailable_reason(error, folder):
    """Why a folder cannot be listed, as a sentence that reads on its own (the
    Fan's pill) and under the Grid's Unavailable title."""
    if isinstance(error, FileNotFoundError):
        return ("This folder's drive or network share isn't connected." if on_mount(folder)
                else "This folder was moved or deleted.")
    if isinstance(error, NotADirectoryError):
        return "This is no longer a folder."
    if isinstance(error, PermissionError):
        return "You don't have permission to open this folder."
    return (error.strerror or str(error)).rstrip(".") + "."


def main():
    # Quickshell cancels this one process on replacement/closure. Unwind active
    # preview generation so its temporary cache file is removed as well.
    def terminate(_signal, _frame):
        raise SystemExit(0)

    signal.signal(signal.SIGTERM, terminate)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder")
    parser.add_argument("--limit", type=int, default=50)
    parser.add_argument("--query", default="")
    parser.add_argument("--generation", type=int, default=0)
    parser.add_argument("--hidden", action="store_true")
    parser.add_argument("--no-previews", action="store_true")
    # Settings → Stacks → Video previews: off keeps every video on its icon,
    # cached previews included; sources above the limit (bytes, 0 for none) too.
    parser.add_argument("--no-video-previews", action="store_true")
    parser.add_argument("--video-limit", type=int, default=None)
    # Settings → Stacks → Preview cache, in MiB (about 16 previews per MiB).
    parser.add_argument("--cache-mib", type=int, default=64)
    parser.add_argument("--cache", type=Path, default=Path(os.environ.get(
        "XDG_CACHE_HOME", str(Path.home() / ".cache"))) / "surfboard/stack-previews")
    args = parser.parse_args()
    if args.video_limit is not None and args.video_limit < 0:
        parser.error("--video-limit must be nonnegative (0: no limit)")
    if args.cache_mib < 1:
        parser.error("--cache-mib must be at least 1")

    def emit(kind, **data):
        print(json.dumps(dict(type=kind, generation=args.generation, **data)), flush=True)

    started = time.monotonic()
    try:
        result = select(args.folder, args.limit, args.query, args.hidden)
    except OSError as error:
        emit("error", message=unavailable_reason(error, args.folder))
        return 1
    except ValueError as error:
        emit("error", message=str(error))
        return 1
    emit("selection", **result, elapsed_ms=round((time.monotonic() - started) * 1000, 2))
    hits = generated = 0
    if not args.no_previews:
        from previews import PreviewCache
        from video_previews import MAX_VIDEO_BYTES, VIDEO_BATCH_SECONDS, VIDEO_TIMEOUT, within_limit
        video_limit = MAX_VIDEO_BYTES if args.video_limit is None else (args.video_limit or None)
        cache = PreviewCache.with_budget(args.cache, args.cache_mib, max_video_bytes=video_limit)
        deadline = time.monotonic() + VIDEO_BATCH_SECONDS
        # Deliver photos first; a slow video must not hold up image previews.
        for item in sorted(result["items"], key=lambda row: row["mime"].startswith("video/")):
            kind = item["mime"].split("/")[0]
            if item["directory"] or kind not in ("image", "video"):
                continue
            remaining = deadline - time.monotonic()
            if kind == "video" and (args.no_video_previews or not within_limit(item["size"], video_limit)
                                    or remaining <= 0):
                continue
            try:
                preview, hit = cache.preview(Path(item["path"]), item["mtime_ns"], item["size"],
                                             kind=kind, timeout=min(VIDEO_TIMEOUT, max(0, remaining)))
            except (OSError, ValueError):
                continue  # source changed/disappeared or cache cannot be written
            if preview:
                hits += int(hit)
                generated += int(not hit)
                emit("preview", id=item["id"], uri=preview.as_uri())
        try:
            cache.prune()
        except OSError:
            pass
    emit("done", hits=hits, generated=generated,
         elapsed_ms=round((time.monotonic() - started) * 1000, 2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
