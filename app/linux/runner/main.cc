#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

#include <clocale>
#include <string>
#include <vector>

#include "azurose_preinit.h"
#include "my_application.h"

// WP4.5 shot-mode guard: it runs before azurose_preinit, which creates the app dir, takes
// .instance.lock and reads settings. A refused run must not write anything (least of all into
// ~/.azurose). The Dart guard in app/lib/main.dart stays as a second line of defence.

static bool shot_mode_requested() {
  const char* shot = getenv("AZUROSE_SHOT");
  return shot != nullptr && shot[0] != '\0';
}

static std::string lexical_normalize(const std::string& path) {
  const bool absolute = !path.empty() && path[0] == '/';
  std::vector<std::string> parts;
  std::string::size_type start = 0;
  while (start <= path.size()) {
    const std::string::size_type slash = path.find('/', start);
    const std::string part = path.substr(
        start, slash == std::string::npos ? std::string::npos : slash - start);
    if (!part.empty() && part != ".") {
      if (part == "..") {
        if (!parts.empty() && parts.back() != "..") {
          parts.pop_back();
        } else if (!absolute) {
          parts.push_back(part);
        }
      } else {
        parts.push_back(part);
      }
    }
    if (slash == std::string::npos) {
      break;
    }
    start = slash + 1;
  }
  std::string result = absolute ? "/" : "";
  for (size_t i = 0; i < parts.size(); ++i) {
    if (i > 0) {
      result += '/';
    }
    result += parts[i];
  }
  if (result.empty()) {
    result = absolute ? "/" : ".";
  }
  return result;
}

static std::string absolute_path(const std::string& path) {
  if (!path.empty() && path[0] == '/') {
    return path;
  }
  char cwd[PATH_MAX];
  if (getcwd(cwd, sizeof(cwd)) == nullptr) {
    return path;
  }
  return std::string(cwd) + "/" + path;
}

// realpath() the longest existing prefix (nothing is created) and re-append the missing
// components; then normalise `.`/`..` lexically. Works for an app dir that does not exist yet.
static std::string resolve_path(const std::string& path) {
  std::string current = absolute_path(path);
  std::vector<std::string> missing;
  while (!current.empty()) {
    char resolved[PATH_MAX];
    if (realpath(current.c_str(), resolved) != nullptr) {
      std::string result(resolved);
      for (auto it = missing.rbegin(); it != missing.rend(); ++it) {
        if (result.empty() || result.back() != '/') {
          result += '/';
        }
        result += *it;
      }
      return lexical_normalize(result);
    }
    const std::string::size_type slash = current.find_last_of('/');
    if (slash == std::string::npos) {
      break;
    }
    const std::string tail = current.substr(slash + 1);
    if (!tail.empty()) {
      missing.push_back(tail);
    }
    current = (slash == 0) ? "/" : current.substr(0, slash);
  }
  return lexical_normalize(absolute_path(path));
}

static bool is_same_or_below(const std::string& path, const std::string& root) {
  if (path == root) {
    return true;
  }
  if (root == "/") {
    return !path.empty() && path[0] == '/';
  }
  return path.size() > root.size() &&
         path.compare(0, root.size(), root) == 0 && path[root.size()] == '/';
}

static bool shot_appdir_is_safe() {
  if (!shot_mode_requested()) {
    return true;
  }
  const char* appdir = getenv("AZUROSE_APPDIR");
  if (appdir == nullptr || appdir[0] == '\0') {
    fprintf(stderr,
            "azurose: AZUROSE_SHOT requires AZUROSE_APPDIR set to a scratch directory "
            "(never ~/.azurose)\n");
    return false;
  }
  const char* home = getenv("HOME");
  if (home == nullptr || home[0] == '\0') {
    fprintf(stderr, "azurose: AZUROSE_SHOT requires HOME to validate AZUROSE_APPDIR\n");
    return false;
  }
  const std::string app = resolve_path(appdir);
  const std::string real = resolve_path(std::string(home) + "/.azurose");
  if (app == "/" || app == real || is_same_or_below(app, real) ||
      is_same_or_below(real, app)) {
    fprintf(stderr,
            "azurose: AZUROSE_APPDIR must not be ~/.azurose, inside it or above it; "
            "choose a scratch directory\n");
    return false;
  }
  return true;
}

int main(int argc, char** argv) {
  // libmpv refuses to create a client while the C numeric locale uses a decimal comma
  // (`mpv_create` returns null, and the engine reports "the audio engine could not be
  // started"). Flutter's Linux embedder asks for the same. Flutter formats its own numbers,
  // so the UI language is unaffected.
  setlocale(LC_NUMERIC, "C");

  // WP4.5: refuse a dangerous shot run before azurose_preinit writes anything.
  if (!shot_appdir_is_safe()) {
    return 2;
  }

  // WP4.3: single instance, allocator, hybrid-GPU policy and the colour scheme run before GTK
  // exists. A secondary launch has already forwarded its paths to the running primary.
  if (azurose_preinit(argc, argv) == AZUROSE_PREINIT_SECONDARY) {
    if (shot_mode_requested()) {
      fprintf(stderr,
              "azurose: AZUROSE_SHOT cannot attach to a running instance; use a unique "
              "scratch AZUROSE_APPDIR\n");
      return 3;
    }
    return 0;
  }

  g_autoptr(MyApplication) app = my_application_new();
  return g_application_run(G_APPLICATION(app), argc, argv);
}
