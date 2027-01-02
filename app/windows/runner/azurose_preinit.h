#ifndef RUNNER_AZUROSE_PREINIT_H_
#define RUNNER_AZUROSE_PREINIT_H_

#include <windows.h>

#include <cstdint>
#include <string>
#include <vector>

namespace azurose {

namespace detail {

inline HMODULE LoadBridgeModule() {
  static HMODULE cached = []() -> HMODULE {
    wchar_t exe_path[MAX_PATH] = {};
    DWORD len = ::GetModuleFileNameW(nullptr, exe_path, MAX_PATH);
    if (len > 0 && len < MAX_PATH) {
      std::wstring dir(exe_path, len);
      size_t slash = dir.find_last_of(L"\\/");
      if (slash != std::wstring::npos) {
        std::wstring dll_path = dir.substr(0, slash + 1) + L"azurose_bridge.dll";
        if (HMODULE mod = ::LoadLibraryW(dll_path.c_str())) {
          return mod;
        }
      }
    }
    return ::LoadLibraryW(L"azurose_bridge.dll");
  }();
  return cached;
}

}  // namespace detail

// Runs single-instance claim and first-frame theme probe in azurose_bridge.dll.
// Returns 1 if a primary instance already handled this launch (caller exits),
// or 0 to continue starting the window.
inline int Preinit(const std::vector<std::string>& args) {
  using PreinitFn = int(__cdecl*)(int, const char* const*);
  HMODULE mod = detail::LoadBridgeModule();
  if (!mod) {
    return 0;
  }
  auto fn = reinterpret_cast<PreinitFn>(
      ::GetProcAddress(mod, "azurose_preinit"));
  if (!fn) {
    return 0;
  }

  std::vector<const char*> argv;
  argv.reserve(args.size() + 1);
  argv.push_back("azurose.exe");
  for (const auto& arg : args) {
    argv.push_back(arg.c_str());
  }
  return fn(static_cast<int>(argv.size()), argv.data());
}

// Returns true if the pre-init probe selected a dark first-frame background.
inline bool PreinitInitialDark() {
  using DarkFn = int(__cdecl*)();
  HMODULE mod = detail::LoadBridgeModule();
  if (!mod) {
    return false;
  }
  auto fn = reinterpret_cast<DarkFn>(
      ::GetProcAddress(mod, "azurose_preinit_initial_dark"));
  return fn != nullptr && fn() != 0;
}

// Registers the top-level HWND with azurose_bridge.dll for SMTC and COM pickers.
inline void RegisterMainHwnd(HWND hwnd) {
  using RegisterFn = void(__cdecl*)(intptr_t);
  HMODULE mod = detail::LoadBridgeModule();
  if (!mod) {
    return;
  }
  auto fn = reinterpret_cast<RegisterFn>(
      ::GetProcAddress(mod, "azurose_register_hwnd"));
  if (fn) {
    fn(reinterpret_cast<intptr_t>(hwnd));
  }
}

}  // namespace azurose

#endif  // RUNNER_AZUROSE_PREINIT_H_
