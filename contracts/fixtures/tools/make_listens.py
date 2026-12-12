#!/usr/bin/env python3
"""Write a synthetic ListenBrainz JSONL file with listens of the synthetic music set over two years.

Both 1.x apps import it through their own "Import listening history" flow, so the listens stored in
`listens/<year>.jsonl` are written by the apps themselves.

    python3 -I contracts/fixtures/tools/make_listens.py <out.jsonl>

Deterministic: 47 listens, two per month from 2025-01 to 2026-12 (none after 2026-12-10), cycling through the tracks of
`make_music.py`.
"""

import calendar
import json
import sys

TRACKS = [
    ("A440 Sine", "Synthetic Ensemble", "Test Tones Vol. 1"),
    ("C523 Sine", "Synthetic Ensemble", "Test Tones Vol. 1"),
    ("E659 Sine", "Synthetic Ensemble", "Test Tones Vol. 1"),
    ("Low Hum", "Synthetic Ensemble", "Test Tones Vol. 1"),
    ("Root Note", "Sine Wave Collective", "Square Roots"),
    ("Fifth Above", "Sine Wave Collective", "Square Roots"),
    ("Octave Drift", "Sine Wave Collective", "Square Roots"),
    ("Quiet Carrier", "Noise Lab", "Opus Sampler"),
    ("Loud Carrier", "Noise Lab", "Opus Sampler"),
    ("Guest Tone", "Synthetic Ensemble", "Mixed Signals"),
    ("Second Guest", "Sine Wave Collective", "Mixed Signals"),
]


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    lines = []
    i = 0
    for year in (2025, 2026):
        for month in range(1, 13):
            for day, hour in ((3, 9), (17, 21)):
                if (year, month, day) > (2026, 12, 10):
                    continue  # no listens in the future of the fixture date
                title, artist, album = TRACKS[i % len(TRACKS)]
                ts = calendar.timegm((year, month, day, hour, 15, 0, 0, 0, 0))
                lines.append({
                    "listened_at": ts,
                    "track_metadata": {
                        "track_name": title,
                        "artist_name": artist,
                        "release_name": album,
                        "additional_info": {"duration_ms": 3000},
                    },
                })
                i += 1
    with open(sys.argv[1], "w", encoding="utf-8") as f:
        for line in lines:
            f.write(json.dumps(line, ensure_ascii=False) + "\n")
    print(f"{len(lines)} listens -> {sys.argv[1]}")


if __name__ == "__main__":
    main()
