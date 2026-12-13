#!/usr/bin/env python3
"""Generate a synthetic Azurose app dir for performance runs (P1 spike, WP1.2 / WP1.5; reused by
the WP4.6 CI perf job).

Creates <out>/library.json with N albums, one distinct 300x300 JPEG cover per album
(<out>/covers/), and a few short sine-tone FLAC files the tracks point at (<out>/audio/).
Everything is synthetic (house rule 5). Never point --out at ~/.azurose (or a path inside it).

Usage: gen_library.py --out /tmp/azurose-spike [--albums 1000] [--tracks 10]
Then run the app with AZUROSE_APPDIR=/tmp/azurose-spike.
"""

import argparse
import json
import os
import subprocess
import sys
from pathlib import Path

AUDIO = [
    # (file name, sample rate, sample format, seconds, tone Hz)
    ("tone_a_16_44.flac", 44100, "s16", 90, 440),
    ("tone_c_16_44.flac", 44100, "s16", 90, 523),
    ("tone_e_24_96.flac", 96000, "s32", 90, 659),
]


def run(cmd):
    subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--albums", type=int, default=1000)
    ap.add_argument("--tracks", type=int, default=10)
    args = ap.parse_args()

    out = Path(args.out).expanduser().resolve()
    real_app_dir = (Path.home() / ".azurose").resolve()
    if out == real_app_dir or real_app_dir in out.parents:
        sys.exit(f"refusing to write into ~/.azurose (got {out}); choose a scratch directory")
    covers = out / "covers"
    audio = out / "audio"
    covers.mkdir(parents=True, exist_ok=True)
    audio.mkdir(parents=True, exist_ok=True)

    for name, rate, fmt, secs, hz in AUDIO:
        dst = audio / name
        if not dst.exists():
            bits = ["-bits_per_raw_sample", "24"] if fmt == "s32" else []
            run(["ffmpeg", "-y", "-f", "lavfi", "-i", f"sine=frequency={hz}:sample_rate={rate}:duration={secs}",
                 "-sample_fmt", fmt, *bits, "-c:a", "flac", str(dst)])

    first = covers / "spike_0001.jpg"
    if not first.exists():
        # One ffmpeg call: a test pattern whose hue rotates every frame -> N distinct covers.
        run(["ffmpeg", "-y", "-f", "lavfi", "-i", "testsrc2=size=300x300:rate=1",
             "-vf", "hue=h=t*37:s=1.4", "-frames:v", str(args.albums), "-q:v", "4",
             str(covers / "spike_%04d.jpg")])

    library = {}
    for i in range(args.albums):
        name = f"Spike Album {i + 1:04d}"
        artist = f"Spike Artist {i % 97 + 1:02d}"
        cover = covers / f"spike_{i + 1:04d}.jpg"
        tracks = []
        for t in range(args.tracks):
            fname, rate, fmt, secs, _ = AUDIO[(i + t) % len(AUDIO)]
            tracks.append({
                "id": f"spike-{i + 1:04d}-{t + 1:02d}",
                "title": f"Track {t + 1:02d}",
                "artist": artist,
                "album": name,
                "duration": float(secs),
                "filePath": str(audio / fname),
                "trackNumber": t + 1,
                "discNumber": 1,
                "codec": "FLAC",
                "sampleRate": rate,
                "bitsPerSample": 24 if fmt == "s32" else 16,
                "channels": 1,
            })
        library[name] = {
            "name": name,
            "artist": artist,
            "coverArt": str(cover),
            "coverArtFull": str(cover),
            "year": 1990 + i % 35,
            "addedAt": 1_700_000_000_000 + i * 1000,
            "tracks": tracks,
        }

    tmp = out / "library.json.tmp"
    tmp.write_text(json.dumps(library, ensure_ascii=False))
    os.replace(tmp, out / "library.json")
    print(f"{args.albums} albums, {args.albums * args.tracks} tracks -> {out}")


if __name__ == "__main__":
    main()
