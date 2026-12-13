#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/stat.h>
#include <unistd.h>

#include <clocale>
#include <deque>
#include <string>

#include "azurose_preinit.h"
#include "my_application.h"

// WP4.5 shot-mode guard: it runs before azurose_preinit, which creates the app dir, takes
// .instance.lock and reads settings. A refused run must not write anything (least of all into
// ~/.azurose). The Dart guard in app/lib/main.dart stays as a second line of defence.

static bool shot_mode_requested() {
  const char* shot = getenv("AZUROSE_SHOT");
  return shot != nullptr && shot[0] != '\0';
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

static std::string parent_path(const std::string& path) {
  if (path.empty() || path == "/") {
    return "/";
  }
  const std::string::size_type slash = path.find_last_of('/');
  if (slash == std::string::npos) {
    return path;
  }
  return slash == 0 ? "/" : path.substr(0, slash);
}

static std::string join_path(const std::string& base, const std::string& part) {
  return base == "/" ? "/" + part : base + "/" + part;
}

static std::deque<std::string> split_path(const std::string& path) {
  std::deque<std::string> parts;
  std::string::size_type start = 0;
  while (start <= path.size()) {
    const std::string::size_type slash = path.find('/', start);
    const std::string part = path.substr(
        start, slash == std::string::npos ? std::string::npos : slash - start);
    if (!part.empty()) {
      parts.push_back(part);
    }
    if (slash == std::string::npos) {
      break;
    }
    start = slash + 1;
  }
  return parts;
}

// `realpath -m` equivalent, component by component: follows symlinks (including dangling ones,
// by reading their target), pops on `..` after resolving, appends missing components, and
// stops after 40 hops. Nothing is created or written. Returns false on a symlink loop.
static bool resolve_path(const std::string& path, std::string* out) {
  std::deque<std::string> queue = split_path(absolute_path(path));
  std::string current = "/";
  int hops = 0;
  while (!queue.empty()) {
    const std::string part = queue.front();
    queue.pop_front();
    if (part == ".") {
      continue;
    }
    if (part == "..") {
      current = parent_path(current);
      continue;
    }
    const std::string candidate = join_path(current, part);
    struct stat st;
    if (lstat(candidate.c_str(), &st) == 0 && S_ISLNK(st.st_mode)) {
      if (++hops > 40) {
        return false;
      }
      // Never trust st_size (/proc links report 64): read into PATH_MAX + 1 and refuse a
      // target that fills the buffer, so a truncated target can't slip past the guard.
      std::string target(static_cast<size_t>(PATH_MAX) + 1, '\0');
      const ssize_t n = readlink(candidate.c_str(), &target[0], target.size());
      if (n < 0 || static_cast<size_t>(n) >= target.size()) {
        return false;
      }
      target.resize(static_cast<size_t>(n));
      if (!target.empty() && target[0] == '/') {
        current = "/";
      }
      std::deque<std::string> target_parts = split_path(target);
      for (auto it = target_parts.rbegin(); it != target_parts.rend(); ++it) {
        queue.push_front(*it);
      }
      continue;
    }
    current = candidate;
  }
  *out = current;
  return true;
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
  std::string app;
  std::string real;
  if (!resolve_path(appdir, &app) ||
      !resolve_path(std::string(home) + "/.azurose", &real)) {
    fprintf(stderr,
            "azurose: AZUROSE_APPDIR could not be resolved safely (symlink loop); "
            "choose a scratch directory\n");
    return false;
  }
  if (app == "/" || app == real || is_same_or_below(app, real) ||
      is_same_or_below(real, app)) {
    fprintf(stderr,
            "azurose: AZUROSE_APPDIR must not be ~/.azurose, inside it or above it; "
            "choose a scratch directory\n");
    return false;
  }
  return true;
}

// WP4.5: an app-level fontconfig policy drops non-scalable (bitmap PCF) fonts, which Skia
// paints as blank for Thai, Arabic, Devanagari, Ethiopic and Tibetan. The config is installed
// next to the bundle at data/fontconfig/azurose-fonts.conf. A user-set FONTCONFIG_FILE wins.
// Child processes inherit it; that is harmless, the config only rejects bitmap fonts and
// otherwise includes the system configuration.
static void configure_fontconfig() {
  if (getenv("FONTCONFIG_FILE") != nullptr) {
    return;
  }
  char exe[PATH_MAX];
  const ssize_t n = readlink("/proc/self/exe", exe, sizeof(exe) - 1);
  if (n <= 0) {
    return;
  }
  exe[n] = '\0';
  std::string path(exe);
  const std::string::size_type slash = path.find_last_of('/');
  if (slash == std::string::npos) {
    return;
  }
  path = path.substr(0, slash) + "/data/fontconfig/azurose-fonts.conf";
  if (access(path.c_str(), R_OK) == 0) {
    setenv("FONTCONFIG_FILE", path.c_str(), 1);
  }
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

  // WP4.5: set FONTCONFIG_FILE before GTK, Flutter or any other library initialises
  // fontconfig. Must run before azurose_preinit/GTK creation.
  configure_fontconfig();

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
