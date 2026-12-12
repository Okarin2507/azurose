#!/usr/bin/env python3
"""Generate the synthetic music set used to create the WP2.1 contract fixtures.

Every file is a generated tone (no real recordings), tagged with made-up metadata and an embedded,
generated cover. Needs `ffmpeg` (with libmp3lame and libopus) on PATH.

    python3 -I contracts/fixtures/tools/make_music.py <out-dir>

Layout of <out-dir> (the folder that both apps scan as their music root):

    Synthetic Ensemble/Test Tones Vol. 1/0N - <title>.flac   4 FLAC tracks, 44.1 kHz / 16-bit stereo
    Sine Wave Collective/Square Roots/0N - <title>.mp3       3 MP3 tracks, 48 kHz stereo, 160 kbit/s
    Noise Lab/Opus Sampler/0N - <title>.opus                 2 Opus tracks, 48 kHz stereo, 96 kbit/s
    Various/Mixed Signals/0N - <title>.flac                  2 FLAC tracks, two artists (compilation)
    _covers/playlist-cover-{a,b}.png                         images for custom playlist covers

Each track has a different level, so ReplayGain values differ per track and per album.
"""

import base64
import os
import struct
import subprocess
import sys
import tempfile

DURATION_S = 3

ALBUMS = [
    {
        "artist": "Synthetic Ensemble",
        "album": "Test Tones Vol. 1",
        "year": "2024",
        "genre": "Electronic",
        "ext": "flac",
        "codec": ["-c:a", "flac", "-sample_fmt", "s16", "-ar", "44100"],
        "cover": "0x3355aa",
        "tracks": [
            ("A440 Sine", 440.0, -12.0),
            ("C523 Sine", 523.25, -6.0),
            ("E659 Sine", 659.25, -20.0),
            ("Low Hum", 110.0, -3.0),
        ],
    },
    {
        "artist": "Sine Wave Collective",
        "album": "Square Roots",
        "year": "2025",
        "genre": "Ambient",
        "ext": "mp3",
        "codec": ["-c:a", "libmp3lame", "-b:a", "160k", "-ar", "48000"],
        "cover": "0xaa5533",
        "tracks": [
            ("Root Note", 196.0, -9.0),
            ("Fifth Above", 293.66, -15.0),
            ("Octave Drift", 392.0, -4.0),
        ],
    },
    {
        "artist": "Noise Lab",
        "album": "Opus Sampler",
        "year": "2026",
        "genre": "Experimental",
        "ext": "opus",
        "codec": ["-c:a", "libopus", "-b:a", "96k", "-ar", "48000"],
        "cover": "0x33aa55",
        "tracks": [
            ("Quiet Carrier", 330.0, -24.0),
            ("Loud Carrier", 880.0, -2.0),
        ],
    },
    {
        "artist": "Various Artists",
        "album": "Mixed Signals",
        "year": "2025",
        "genre": "Electronic",
        "ext": "flac",
        "codec": ["-c:a", "flac", "-sample_fmt", "s16", "-ar", "48000"],
        "cover": "0x8833aa",
        "tracks": [
            ("Guest Tone", 261.63, -10.0, "Synthetic Ensemble"),
            ("Second Guest", 349.23, -8.0, "Sine Wave Collective"),
        ],
    },
]


def run(cmd):
    subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def make_cover(path, color, size=300):
    # A solid square with a lighter diagonal band: deterministic and clearly synthetic.
    run([
        "ffmpeg", "-y", "-f", "lavfi", "-i", f"color=c={color}:s={size}x{size}:d=1",
        "-vf", "drawbox=x=0:y=ih/3:w=iw:h=ih/3:color=white@0.35:t=fill",
        "-frames:v", "1", path,
    ])


def flac_picture_block_b64(jpeg_path, width, height):
    """A FLAC METADATA_BLOCK_PICTURE, base64-encoded, for Ogg Opus cover art."""
    data = open(jpeg_path, "rb").read()
    mime = b"image/jpeg"
    desc = b""
    block = (
        struct.pack(">I", 3)  # front cover
        + struct.pack(">I", len(mime)) + mime
        + struct.pack(">I", len(desc)) + desc
        + struct.pack(">IIII", width, height, 24, 0)
        + struct.pack(">I", len(data)) + data
    )
    return base64.b64encode(block).decode("ascii")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    out = os.path.abspath(sys.argv[1])
    os.makedirs(out, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        for a in ALBUMS:
            cover = os.path.join(tmp, f"{a['album']}.jpg")
            make_cover(cover, a["cover"])
            folder = os.path.join(out, a["artist"] if a["artist"] != "Various Artists" else "Various", a["album"])
            os.makedirs(folder, exist_ok=True)
            n = len(a["tracks"])
            for i, t in enumerate(a["tracks"], start=1):
                title, freq, level_db = t[:3]
                artist = t[3] if len(t) > 3 else a["artist"]
                dst = os.path.join(folder, f"{i:02d} - {title}.{a['ext']}")
                tags = {
                    "title": title,
                    "artist": artist,
                    "album_artist": a["artist"],
                    "album": a["album"],
                    "date": a["year"],
                    "genre": a["genre"],
                    "track": f"{i}/{n}",
                    "disc": "1/1",
                }
                # Left = tone, right = tone at +3 Hz (slow beating), level set per track.
                src = (
                    f"sine=f={freq}:d={DURATION_S}:sample_rate=48000[l];"
                    f"sine=f={freq + 3}:d={DURATION_S}:sample_rate=48000[r];"
                    f"[l][r]amerge=inputs=2,volume={level_db}dB[a]"
                )
                cmd = ["ffmpeg", "-y", "-filter_complex", src, "-map", "[a]"]
                if a["ext"] == "opus":
                    cmd += a["codec"]
                    tags["METADATA_BLOCK_PICTURE"] = flac_picture_block_b64(cover, 300, 300)
                else:
                    cmd = ["ffmpeg", "-y", "-filter_complex", src, "-i", cover,
                           "-map", "[a]", "-map", "0:v"] + a["codec"] + [
                        "-c:v", "mjpeg", "-disposition:v", "attached_pic",
                        "-metadata:s:v", "title=Album cover", "-metadata:s:v", "comment=Cover (front)",
                    ]
                    if a["ext"] == "mp3":
                        cmd += ["-id3v2_version", "3"]
                for k, v in tags.items():
                    cmd += ["-metadata", f"{k}={v}"]
                if a["artist"] == "Various Artists":
                    cmd += ["-metadata", "compilation=1"]
                cmd.append(dst)
                run(cmd)
        covers = os.path.join(out, "_covers")
        os.makedirs(covers, exist_ok=True)
        make_cover(os.path.join(covers, "playlist-cover-a.png"), "0xdd8822", 512)
        make_cover(os.path.join(covers, "playlist-cover-b.png"), "0x2288dd", 512)
    print(out)


if __name__ == "__main__":
    main()
