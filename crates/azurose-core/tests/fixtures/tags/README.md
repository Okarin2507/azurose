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

## Chained Ogg fixture (ReplayGain decode)

`chained.ogg` is two 1 s, 22050 Hz mono Vorbis tones (440 Hz at -3 dB, then 1000 Hz at -15 dB) concatenated
as Ogg links; `chained-reference.wav` is the concatenated PCM of the same two tones, so
`replaygain::decode::measure_file` must measure both links to match it. Generated with ffmpeg; the tests
read the committed files and never need ffmpeg:

```sh
ffmpeg -y -f lavfi -i "sine=frequency=440:sample_rate=22050:duration=1" -af "volume=-3dB" -ac 1 \
  -c:a libvorbis -map_metadata -1 -fflags +bitexact -flags:a +bitexact chain-a.ogg
ffmpeg -y -f lavfi -i "sine=frequency=1000:sample_rate=22050:duration=1" -af "volume=-15dB" -ac 1 \
  -c:a libvorbis -map_metadata -1 -fflags +bitexact -flags:a +bitexact chain-b.ogg
cat chain-a.ogg chain-b.ogg > chained.ogg
ffmpeg -y -i chain-a.ogg -i chain-b.ogg -filter_complex "[0:a][1:a]concat=n=2:v=0:a=1" \
  -ac 1 -ar 22050 -c:a pcm_s16le -map_metadata -1 -fflags +bitexact -flags:a +bitexact chained-reference.wav
```
