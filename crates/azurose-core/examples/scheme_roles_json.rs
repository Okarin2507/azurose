//! Prints the Material 3 roles of a fixed set of seeds as JSON.
//!
//! This is a fixture generator for the Flutter cross-check test in
//! `packages/azurose_ui/test/crosscheck/` (WP4.4). It is not part of the
//! library surface and changes nothing in it: the Dart test compares its own
//! `ColorScheme.fromSeed` output with this JSON and reports which roles differ.
//!
//! Run from the repository root:
//!
//! ```text
//! cargo run -q -p azurose-core --example scheme_roles_json \
//!   > packages/azurose_ui/test/crosscheck/fixtures/rust_schemes.json
//! ```
//!
//! Re-run it when the `material-colors` version or the seed set changes.

use azurose_core::{MaterialScheme, material_scheme};
use serde_json::{Map, Value, json};

/// Synthetic seeds, all evaluated with `vivid = true` so the accent is used
/// as-is: the default accent, three saturated hues, a muted yellow and a
/// near-grey that pushes Tonal Spot into its low-chroma path.
const SEEDS: [([u8; 3], &str); 6] = [
    ([0xFF, 0x6B, 0x35], "CoverPalette::DEFAULT accent"),
    ([0x3F, 0x8C, 0xFF], "blue"),
    ([0x2E, 0x7D, 0x32], "green"),
    ([0x8E, 0x24, 0xAA], "purple"),
    ([0xF2, 0xC1, 0x4E], "muted yellow"),
    ([0x1D, 0x1F, 0x26], "near-grey"),
];

fn hex(color: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", color[0], color[1], color[2])
}

fn roles(scheme: &MaterialScheme) -> Map<String, Value> {
    let mut map = Map::new();
    for (name, color) in [
        ("primary", scheme.primary),
        ("on_primary", scheme.on_primary),
        ("primary_container", scheme.primary_container),
        ("on_primary_container", scheme.on_primary_container),
        ("inverse_primary", scheme.inverse_primary),
        ("secondary", scheme.secondary),
        ("on_secondary", scheme.on_secondary),
        ("secondary_container", scheme.secondary_container),
        ("on_secondary_container", scheme.on_secondary_container),
        ("tertiary", scheme.tertiary),
        ("on_tertiary", scheme.on_tertiary),
        ("tertiary_container", scheme.tertiary_container),
        ("on_tertiary_container", scheme.on_tertiary_container),
        ("error", scheme.error),
        ("on_error", scheme.on_error),
        ("error_container", scheme.error_container),
        ("on_error_container", scheme.on_error_container),
        ("surface", scheme.surface),
        ("surface_dim", scheme.surface_dim),
        ("surface_bright", scheme.surface_bright),
        ("surface_container_lowest", scheme.surface_container_lowest),
        ("surface_container_low", scheme.surface_container_low),
        ("surface_container", scheme.surface_container),
        ("surface_container_high", scheme.surface_container_high),
        ("surface_container_highest", scheme.surface_container_highest),
        ("on_surface", scheme.on_surface),
        ("on_surface_variant", scheme.on_surface_variant),
        ("outline", scheme.outline),
        ("outline_variant", scheme.outline_variant),
        ("inverse_surface", scheme.inverse_surface),
        ("inverse_on_surface", scheme.inverse_on_surface),
    ] {
        map.insert(name.to_owned(), Value::String(hex(color)));
    }
    map
}

fn main() {
    let mut cases = Vec::with_capacity(SEEDS.len() * 2);
    for (seed, note) in SEEDS {
        for dark in [false, true] {
            let scheme = material_scheme(seed, true, dark);
            cases.push(json!({
                "seed": hex(seed),
                "note": note,
                "dark": dark,
                "roles": roles(&scheme),
            }));
        }
    }
    let document = json!({
        "description": "Material 3 Tonal Spot roles computed by azurose-core (material-colors crate). \
                        Fixture for packages/azurose_ui/test/crosscheck/scheme_crosscheck_test.dart.",
        "generator": "cargo run -q -p azurose-core --example scheme_roles_json",
        "variant": "tonalSpot",
        "contrastLevel": 0.0,
        "cases": cases,
    });
    println!("{}", serde_json::to_string_pretty(&document).expect("serialise"));
}
