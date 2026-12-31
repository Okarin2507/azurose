# Decoder fixtures

Synthetic sweeps for the Symphonia-based decoders: `replaygain::decode` here and `IosPcmDecoder` in
`azurose-bridge`. The signal is `0.4 * sin(2π(200t + 60t²))`, so a test can compute every sample and notice a
decoder that starts a few frames early or late. The files span several Ogg pages, so a seek has something to find.

- `sweep.opus`: 7.51 s, 48 kHz mono.
- `sweep.ogg`: 7.51 s, 22.05 kHz mono Vorbis.
- `surround-back-right.opus`: 0.5 s, 5.1, sound in the back-right channel only.

Generated with ffmpeg; the tests read the committed files and never need it:

```sh
ff(){ ffmpeg -y -f lavfi -i "aevalsrc=0.4*sin(2*PI*(200*t+60*t*t)):s=$1:d=$2" "${@:3}" \
  -map_metadata -1 -fflags +bitexact -flags:a +bitexact; }
ff 48000 7.51 -c:a libopus -b:a 24k sweep.opus
ff 22050 7.51 -c:a libvorbis -q:a 1 sweep.ogg
ff 48000 0.5 -af "pan=5.1|FL=0*c0|FR=0*c0|FC=0*c0|LFE=0*c0|BL=0*c0|BR=c0" -c:a libopus -b:a 256k \
  surround-back-right.opus
```
