#!/usr/bin/env python3
"""Copy a raw app-data capture into a fixture folder, rewriting machine paths to neutral roots.

    python3 -I contracts/fixtures/tools/scrub.py <src-dir> <dst-dir> <old-prefix>=<new-prefix> ...

- Text files (.json, .jsonl, .m3u, .m3u8, .txt, .log) get every `<old-prefix>` replaced by
  `<new-prefix>`; nothing else in them changes.
- ZIP files are rebuilt entry by entry in the original order with the original names, dates,
  compression methods and attributes; text entries are rewritten as above, every other entry
  keeps its exact bytes. Only entry sizes, CRCs and offsets change.
- Every other file is copied byte for byte.

Fails if any `<old-prefix>` (raw or percent-encoded) is still present anywhere in the output.
Prefixes are plain byte matches without a path-boundary check, so pass whole directory roots that
no other path extends (for example `<scratch>/Music`, not `<scratch>/Mus`).
"""

import os
import shutil
import sys
import urllib.parse
import zipfile

TEXT_EXT = {".json", ".jsonl", ".m3u", ".m3u8", ".txt", ".log"}


def rewrite(data: bytes, pairs) -> bytes:
    for old, new in pairs:
        data = data.replace(old, new)
    return data


def is_text(name: str) -> bool:
    return os.path.splitext(name)[1].lower() in TEXT_EXT


def scrub_zip(src: str, dst: str, pairs) -> None:
    with zipfile.ZipFile(src) as zin, zipfile.ZipFile(dst, "w") as zout:
        for info in zin.infolist():
            data = zin.read(info)
            if is_text(info.filename):
                data = rewrite(data, pairs)
            out = zipfile.ZipInfo(info.filename, date_time=info.date_time)
            out.compress_type = info.compress_type
            out.external_attr = info.external_attr
            out.create_system = info.create_system
            out.comment = info.comment
            out.extra = info.extra
            zout.writestr(out, data)


def main() -> None:
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    src, dst = sys.argv[1], sys.argv[2]
    pairs = []
    for arg in sys.argv[3:]:
        old, new = arg.split("=", 1)
        pairs.append((old.encode(), new.encode()))
    # Longest prefix first, so a nested root is not half-rewritten by its parent.
    pairs.sort(key=lambda p: -len(p[0]))
    for root, _dirs, files in os.walk(src):
        for f in files:
            s = os.path.join(root, f)
            d = os.path.join(dst, os.path.relpath(s, src))
            os.makedirs(os.path.dirname(d), exist_ok=True)
            if f.lower().endswith(".zip"):
                scrub_zip(s, d, pairs)
            elif is_text(f):
                with open(s, "rb") as fh:
                    data = rewrite(fh.read(), pairs)
                with open(d, "wb") as fh:
                    fh.write(data)
            else:
                shutil.copy2(s, d)
    leaks = []
    for root, _dirs, files in os.walk(dst):
        for f in files:
            p = os.path.join(root, f)
            blobs = [open(p, "rb").read()]
            if f.lower().endswith(".zip"):
                with zipfile.ZipFile(p) as z:
                    blobs += [z.read(i) for i in z.infolist()]
            for old, _ in pairs:
                # Also catch the percent-encoded form used inside file:// URLs.
                encoded = urllib.parse.quote(old.decode(), safe="/").encode()
                if any(old in b or encoded in b for b in blobs):
                    leaks.append(f"{p}: {old.decode()}")
    if leaks:
        sys.exit("unscrubbed paths remain:\n  " + "\n  ".join(leaks))


if __name__ == "__main__":
    main()
