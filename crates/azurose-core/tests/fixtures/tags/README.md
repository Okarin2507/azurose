# Tag-writer format fixtures

Synthetic 0.2 s, 440 Hz mono tones used by the `tag_writer` write-then-read tests (ADR 0003 R4). Generated
with ffmpeg, no metadata:

```sh
g(){ f=$1; shift; ffmpeg -y -f lavfi -i "sine=frequency=440:duration=0.2:sample_rate=22050" -ac 1 \
  -map_metadata -1 -fflags +bitexact -flags:a +bitexact "$@" "$f"; }
g tone.ogg -c:a libvorbis; g tone.m4a -c:a aac -b:a 32k; g tone-alac.m4a -c:a alac
g tone.wav -c:a pcm_s16le; g tone.aiff -c:a pcm_s16be; g tone.aac -c:a aac -b:a 32k -f adts
g tone.wma -c:a wmav2 -b:a 32k   # not writable by lofty: tests that the file is left untouched
```

FLAC, MP3 and Opus come from `contracts/fixtures/desktop-1.0.0/audio/`. Tests copy fixtures into a temp dir and
never edit them in place.
