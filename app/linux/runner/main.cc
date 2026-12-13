#include <clocale>

#include "azurose_preinit.h"
#include "my_application.h"

int main(int argc, char** argv) {
  // libmpv refuses to create a client while the C numeric locale uses a decimal comma
  // (`mpv_create` returns null, and the engine reports "the audio engine could not be
  // started"). Flutter's Linux embedder asks for the same. Flutter formats its own numbers,
  // so the UI language is unaffected.
  setlocale(LC_NUMERIC, "C");

  // WP4.3: single instance, allocator, hybrid-GPU policy and the colour scheme run before GTK
  // exists. A secondary launch has already forwarded its paths to the running primary.
  if (azurose_preinit(argc, argv) == AZUROSE_PREINIT_SECONDARY) {
    return 0;
  }

  g_autoptr(MyApplication) app = my_application_new();
  return g_application_run(G_APPLICATION(app), argc, argv);
}
