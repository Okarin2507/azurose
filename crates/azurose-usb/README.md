# azurose-usb

Userspace USB Audio Class 1.0/2.0 bit-perfect output for Android and Linux, over the kernel's
`usbdevfs` interface. It bypasses AudioFlinger / ALSA entirely: it parses the DAC's descriptors,
switches the hardware clock to the track's exact sample rate, packs PCM bit-for-bit, streams over
multi-URB isochronous transfers with asynchronous feedback, exposes the UAC Feature Unit hardware
volume, and plays native DSD or DoP without altering the bits.

## Platform

The crate talks to `/dev/bus/usb` through `libc` ioctls (`usbdevfs`). It builds for
`aarch64-linux-android` and `x86_64-linux-android` with the NDK, and for a Linux host so
`cargo test --workspace` runs its descriptor/format/timing tests. It is not a Windows or iOS
crate.

## Entry points

- `UsbDeviceControl::open(fd, raw_descriptors, preferred_config)` parses and probes a connected
  DAC; the fd comes from `UsbManager.openDevice(device).fileDescriptor` on Android.
- `UsbStreamControl::configure(..)` / `configure_dsd(..)` select the alternate setting and clock.
- `UsbStreamControl` is the producer side: `start()`, `write_pcm(..)`, `pause`, `flush`,
  `mark_end_of_stream`, and `telemetry()` for drain position, health and disconnects.
- `UsbDeviceControl::hardware_volume()` / `set_hardware_volume(normalized)` /
  `set_replay_gain_db(..)` drive the UAC volume control.

The legacy Android `azurose-ffi` crate re-exports this surface to Kotlin through uniffi (WP6.2
moves that glue to `packages/azurose_platform/android` and `azurose-bridge`).

## Build

```bash
cargo test -p azurose-usb
cargo ndk -t arm64-v8a -t x86_64 build -p azurose-usb
```
