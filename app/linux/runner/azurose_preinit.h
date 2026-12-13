#ifndef RUNNER_AZUROSE_PREINIT_H_
#define RUNNER_AZUROSE_PREINIT_H_

#ifdef __cplusplus
extern "C" {
#endif

// WP4.3: the pre-GTK half of the app, implemented in Rust (`crates/azurose-bridge/src/preinit.rs`).
// `main.cc` must call `azurose_preinit` before `gtk_init`, because it applies the graphics
// environment and the single-instance check there.

// Returned by `azurose_preinit`: start the app.
#define AZUROSE_PREINIT_PRIMARY 0
// Returned by `azurose_preinit`: another instance handled this launch; exit without a window.
#define AZUROSE_PREINIT_SECONDARY 1

// Single instance, allocator cap, hybrid-GPU environment and the first-frame colour scheme.
// Returns AZUROSE_PREINIT_PRIMARY or AZUROSE_PREINIT_SECONDARY.
int azurose_preinit(int argc, char** argv);

// 1 when the first frame should be dark, 0 for light. Valid after `azurose_preinit`.
int azurose_preinit_initial_dark(void);

#ifdef __cplusplus
}
#endif

#endif  // RUNNER_AZUROSE_PREINIT_H_
