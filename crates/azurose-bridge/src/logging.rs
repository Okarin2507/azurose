//! Platform-specific Rust logging bootstrap for `azurose-bridge`.
//!
//! `flutter_rust_bridge::setup_default_user_utils()` installs a global `LevelFilter::Trace`
//! console logger on Android (`android_logger`) and iOS/macOS (`oslog`), which causes `ureq_proto`
//! and `rustls` to hex-dump every HTTP payload and TLS packet to the system log. This module
//! replaces that logger with an explicit per-target filtered configuration while keeping FRB's
//! backtrace hook.

use std::sync::Once;

use log::LevelFilter;

/// Android debug filter: surface Azurose engine/online diagnostics while silencing noisy HTTP/TLS
/// dependency trace/debug dumps (`ureq`, `ureq_proto`, `rustls`, `rquickjs`).
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub(crate) const ANDROID_DEBUG_FILTER: &str =
    "warn,azurose_online=debug,azurose_engine=debug,azurose_bridge=debug,azurose_core=info,azurose_usb=info";

/// Android release filter: warnings only, suppressing HTTP/TLS dependencies to errors.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub(crate) const ANDROID_RELEASE_FILTER: &str = "warn,ureq_proto=error,rustls=error";

static LOG_INIT: Once = Once::new();

#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub(crate) const fn android_filter_spec(debug: bool) -> &'static str {
    if debug {
        ANDROID_DEBUG_FILTER
    } else {
        ANDROID_RELEASE_FILTER
    }
}

#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub(crate) const fn android_max_level(debug: bool) -> LevelFilter {
    if debug {
        LevelFilter::Debug
    } else {
        LevelFilter::Warn
    }
}

#[cfg_attr(not(any(target_os = "ios", target_os = "macos", test)), allow(dead_code))]
pub(crate) const fn ios_console_level(debug: bool) -> LevelFilter {
    if debug {
        LevelFilter::Info
    } else {
        LevelFilter::Warn
    }
}

/// Idempotently initializes the Rust platform logger (called from both Dart `init_app` and
/// UniFFI `engine_init` so service-only Android cold starts are also covered).
pub(crate) fn init_logging() {
    LOG_INIT.call_once(|| {
        #[cfg(target_os = "android")]
        {
            let debug = cfg!(debug_assertions);
            android_logger::init_once(
                android_logger::Config::default()
                    .with_max_level(android_max_level(debug))
                    .with_filter(
                        android_logger::FilterBuilder::new()
                            .parse(android_filter_spec(debug))
                            .build(),
                    ),
            );
        }

        #[cfg(any(target_os = "ios", target_os = "macos"))]
        {
            flutter_rust_bridge::setup_log_to_console(ios_console_level(cfg!(debug_assertions)));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_levels_never_enable_trace_hex_dumps() {
        assert_eq!(android_max_level(true), LevelFilter::Debug);
        assert_eq!(android_max_level(false), LevelFilter::Warn);
        assert!(android_max_level(true) < LevelFilter::Trace);
        assert!(android_max_level(false) < LevelFilter::Trace);
    }

    #[test]
    fn ios_levels_silence_ureq_debug_and_trace() {
        assert_eq!(ios_console_level(true), LevelFilter::Info);
        assert_eq!(ios_console_level(false), LevelFilter::Warn);
    }

    #[test]
    fn android_filter_specs_default_to_warn_and_gate_azurose_crates() {
        let debug_spec = android_filter_spec(true);
        assert!(debug_spec.starts_with("warn,"));
        assert!(debug_spec.contains("azurose_online=debug"));
        assert!(debug_spec.contains("azurose_engine=debug"));
        assert!(debug_spec.contains("azurose_bridge=debug"));
        assert!(!debug_spec.contains("trace"));
        assert!(!debug_spec.contains("ureq_proto=debug"));
        assert!(!debug_spec.contains("rustls=debug"));

        let release_spec = android_filter_spec(false);
        assert!(release_spec.starts_with("warn,"));
        assert!(release_spec.contains("ureq_proto=error"));
        assert!(release_spec.contains("rustls=error"));
        assert!(!release_spec.contains("debug"));
        assert!(!release_spec.contains("trace"));
    }
}
