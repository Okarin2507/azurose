//! Host-side UniFFI binding generator (WP6.2).
//!
//! Built only on demand (`--features bindgen-cli`), never shipped in the app library: it reads
//! the metadata embedded in a compiled `libazurose_bridge` and writes the Kotlin bindings the
//! Android platform plugin compiles against. See `tools/android/generate-uniffi-bindings.sh`.

fn main() {
    uniffi::uniffi_bindgen_main()
}
