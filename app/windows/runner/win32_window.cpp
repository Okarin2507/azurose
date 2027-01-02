#include "win32_window.h"

#include <dwmapi.h>
#include <flutter_windows.h>
#include <windowsx.h>

#include <cmath>

#include "resource.h"

namespace {

#ifndef DWMWA_USE_IMMERSIVE_DARK_MODE
#define DWMWA_USE_IMMERSIVE_DARK_MODE 20
#endif

#ifndef DWMWA_WINDOW_CORNER_PREFERENCE
#define DWMWA_WINDOW_CORNER_PREFERENCE 33
#endif

#ifndef DWMWCP_ROUND
#define DWMWCP_ROUND 2
#endif

constexpr const wchar_t kWindowClassName[] = L"FLUTTER_RUNNER_WIN32_WINDOW";
constexpr const wchar_t kGetPreferredBrightnessRegKey[] =
    L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";
constexpr const wchar_t kGetPreferredBrightnessRegValue[] =
    L"AppsUseLightTheme";

// Minimum logical window size (UX-D3: 480x560).
constexpr int kMinLogicalWidth = 480;
constexpr int kMinLogicalHeight = 560;

static int g_active_window_count = 0;

using EnableNonClientDpiScaling = BOOL __stdcall(HWND hwnd);
using GetSystemMetricsForDpiFn = int __stdcall(int nIndex, UINT dpi);

int GetSystemMetricsForDpiCompat(int index, UINT dpi) {
  HMODULE user32 = GetModuleHandleW(L"user32.dll");
  if (user32 != nullptr) {
    auto fn = reinterpret_cast<GetSystemMetricsForDpiFn*>(
        GetProcAddress(user32, "GetSystemMetricsForDpi"));
    if (fn != nullptr) {
      return fn(index, dpi);
    }
  }
  return GetSystemMetrics(index);
}

int Scale(int source, double scale_factor) {
  return static_cast<int>(std::lround(source * scale_factor));
}

void EnableFullDpiSupportIfAvailable(HWND hwnd) {
  HMODULE user32_module = LoadLibraryA("User32.dll");
  if (!user32_module) {
    return;
  }
  auto enable_non_client_dpi_scaling =
      reinterpret_cast<EnableNonClientDpiScaling*>(
          GetProcAddress(user32_module, "EnableNonClientDpiScaling"));
  if (enable_non_client_dpi_scaling != nullptr) {
    enable_non_client_dpi_scaling(hwnd);
  }
  FreeLibrary(user32_module);
}

}  // namespace

class WindowClassRegistrar {
 public:
  ~WindowClassRegistrar() = default;

  static WindowClassRegistrar* GetInstance() {
    if (!instance_) {
      instance_ = new WindowClassRegistrar();
    }
    return instance_;
  }

  const wchar_t* GetWindowClass();
  void UnregisterWindowClass();

 private:
  WindowClassRegistrar() = default;

  static WindowClassRegistrar* instance_;
  bool class_registered_ = false;
};

WindowClassRegistrar* WindowClassRegistrar::instance_ = nullptr;

const wchar_t* WindowClassRegistrar::GetWindowClass() {
  if (!class_registered_) {
    WNDCLASS window_class{};
    window_class.hCursor = LoadCursor(nullptr, IDC_ARROW);
    window_class.lpszClassName = kWindowClassName;
    window_class.style = CS_HREDRAW | CS_VREDRAW;
    window_class.cbClsExtra = 0;
    window_class.cbWndExtra = 0;
    window_class.hInstance = GetModuleHandle(nullptr);
    window_class.hIcon =
        LoadIcon(window_class.hInstance, MAKEINTRESOURCE(IDI_APP_ICON));
    window_class.hbrBackground = 0;
    window_class.lpszMenuName = nullptr;
    window_class.lpfnWndProc = Win32Window::WndProc;
    RegisterClass(&window_class);
    class_registered_ = true;
  }
  return kWindowClassName;
}

void WindowClassRegistrar::UnregisterWindowClass() {
  UnregisterClass(kWindowClassName, nullptr);
  class_registered_ = false;
}

Win32Window::Win32Window() {
  ++g_active_window_count;
}

Win32Window::~Win32Window() {
  --g_active_window_count;
  Destroy();
  if (bg_brush_ != nullptr) {
    DeleteObject(bg_brush_);
    bg_brush_ = nullptr;
  }
}

bool Win32Window::Create(const std::wstring& title,
                         const Point& origin,
                         const Size& size) {
  Destroy();

  const wchar_t* window_class =
      WindowClassRegistrar::GetInstance()->GetWindowClass();

  const POINT target_point = {static_cast<LONG>(origin.x),
                              static_cast<LONG>(origin.y)};
  HMONITOR monitor = MonitorFromPoint(target_point, MONITOR_DEFAULTTONEAREST);
  UINT dpi = FlutterDesktopGetDpiForMonitor(monitor);
  if (dpi == 0) {
    dpi = 96;
  }
  double scale_factor = dpi / 96.0;

  HWND window = CreateWindow(
      window_class, title.c_str(), WS_OVERLAPPEDWINDOW,
      Scale(static_cast<int>(origin.x), scale_factor),
      Scale(static_cast<int>(origin.y), scale_factor),
      Scale(static_cast<int>(size.width), scale_factor),
      Scale(static_cast<int>(size.height), scale_factor),
      nullptr, nullptr, GetModuleHandle(nullptr), this);

  if (!window) {
    return false;
  }

  UpdateTheme(window);
  ConfigureDwmFrame(window);
  SetWindowPos(window, nullptr, 0, 0, 0, 0,
               SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);

  return OnCreate();
}

bool Win32Window::OnCreate() {
  return true;
}

void Win32Window::OnDestroy() {}

void Win32Window::Destroy() {
  OnDestroy();

  if (window_handle_) {
    DestroyWindow(window_handle_);
    window_handle_ = nullptr;
  }
  if (g_active_window_count == 0) {
    WindowClassRegistrar::GetInstance()->UnregisterWindowClass();
  }
}

Win32Window* Win32Window::GetThisFromHandle(HWND const window) noexcept {
  return reinterpret_cast<Win32Window*>(
      GetWindowLongPtr(window, GWLP_USERDATA));
}

void Win32Window::SetChildContent(HWND content) {
  child_content_ = content;
  SetParent(content, window_handle_);
  RECT frame = GetClientArea();

  MoveWindow(content, frame.left, frame.top, frame.right - frame.left,
             frame.bottom - frame.top, true);

  SetFocus(child_content_);
}

RECT Win32Window::GetClientArea() {
  RECT frame;
  GetClientRect(window_handle_, &frame);
  return frame;
}

HWND Win32Window::GetHandle() {
  return window_handle_;
}

void Win32Window::SetQuitOnClose(bool quit_on_close) {
  quit_on_close_ = quit_on_close;
}

void Win32Window::SetInitialDark(bool dark) {
  initial_dark_ = dark;
  RefreshBackgroundBrush();
}

void Win32Window::RefreshBackgroundBrush() {
  if (bg_brush_ != nullptr) {
    DeleteObject(bg_brush_);
  }
  bg_brush_ = CreateSolidBrush(
      initial_dark_ ? RGB(18, 18, 18) : RGB(250, 250, 250));
}

void Win32Window::SetMiniModeBounds(bool enabled,
                                    int width_logical,
                                    int height_logical) {
  mini_mode_ = enabled;
  mini_width_logical_ = width_logical;
  mini_height_logical_ = height_logical;
}

LRESULT CALLBACK Win32Window::WndProc(HWND const window,
                                      UINT const message,
                                      WPARAM const wparam,
                                      LPARAM const lparam) noexcept {
  if (message == WM_NCCREATE) {
    auto window_struct = reinterpret_cast<CREATESTRUCT*>(lparam);
    SetWindowLongPtr(window, GWLP_USERDATA,
                     reinterpret_cast<LONG_PTR>(window_struct->lpCreateParams));

    auto that = static_cast<Win32Window*>(window_struct->lpCreateParams);
    EnableFullDpiSupportIfAvailable(window);
    that->window_handle_ = window;
  } else if (Win32Window* that = GetThisFromHandle(window)) {
    return that->MessageHandler(window, message, wparam, lparam);
  }

  return DefWindowProc(window, message, wparam, lparam);
}

LRESULT Win32Window::MessageHandler(HWND hwnd,
                                    UINT const message,
                                    WPARAM const wparam,
                                    LPARAM const lparam) noexcept {
  switch (message) {
    case WM_DESTROY:
      window_handle_ = nullptr;
      Destroy();
      if (quit_on_close_) {
        PostQuitMessage(0);
      }
      return 0;

    case WM_NCCALCSIZE: {
      if (wparam == TRUE) {
        auto* params = reinterpret_cast<NCCALCSIZE_PARAMS*>(lparam);
        UINT dpi = FlutterDesktopGetDpiForHWND(hwnd);
        if (dpi == 0) {
          dpi = 96;
        }
        const int frame_x = GetSystemMetricsForDpiCompat(SM_CXFRAME, dpi) +
                            GetSystemMetricsForDpiCompat(SM_CXPADDEDBORDER, dpi);
        const int frame_y = GetSystemMetricsForDpiCompat(SM_CYFRAME, dpi) +
                            GetSystemMetricsForDpiCompat(SM_CXPADDEDBORDER, dpi);
        if (IsZoomed(hwnd)) {
          // Keep maximized borderless window strictly inside the monitor work area.
          params->rgrc[0].left += frame_x;
          params->rgrc[0].right -= frame_x;
          params->rgrc[0].top += frame_y;
          params->rgrc[0].bottom -= frame_y;
        } else if (!mini_mode_) {
          // Preserve invisible DWM outer resize borders on left/right/bottom
          // while removing the native top title bar.
          params->rgrc[0].left += frame_x;
          params->rgrc[0].right -= frame_x;
          params->rgrc[0].bottom -= frame_y;
        }
        return 0;
      }
      break;
    }

    case WM_NCHITTEST: {
      LRESULT hit = DefWindowProc(hwnd, message, wparam, lparam);
      if (hit == HTCLIENT && !IsZoomed(hwnd) && !mini_mode_) {
        POINT pt = {GET_X_LPARAM(lparam), GET_Y_LPARAM(lparam)};
        RECT win_rect{};
        if (GetWindowRect(hwnd, &win_rect)) {
          UINT dpi = FlutterDesktopGetDpiForHWND(hwnd);
          if (dpi == 0) {
            dpi = 96;
          }
          const int border = GetSystemMetricsForDpiCompat(SM_CYFRAME, dpi) +
                             GetSystemMetricsForDpiCompat(SM_CXPADDEDBORDER, dpi);
          const int corner = border * 2;
          if (pt.y >= win_rect.top && pt.y < win_rect.top + border) {
            if (pt.x < win_rect.left + corner) {
              return HTTOPLEFT;
            }
            if (pt.x >= win_rect.right - corner) {
              return HTTOPRIGHT;
            }
            return HTTOP;
          }
        }
      }
      return hit;
    }

    case WM_ERASEBKGND: {
      HDC hdc = reinterpret_cast<HDC>(wparam);
      RECT rect;
      GetClientRect(hwnd, &rect);
      if (bg_brush_ == nullptr) {
        RefreshBackgroundBrush();
      }
      if (bg_brush_ != nullptr) {
        FillRect(hdc, &rect, bg_brush_);
      }
      return 1;
    }

    case WM_DPICHANGED: {
      auto newRectSize = reinterpret_cast<RECT*>(lparam);
      LONG newWidth = newRectSize->right - newRectSize->left;
      LONG newHeight = newRectSize->bottom - newRectSize->top;

      SetWindowPos(hwnd, nullptr, newRectSize->left, newRectSize->top, newWidth,
                   newHeight, SWP_NOZORDER | SWP_NOACTIVATE);
      return 0;
    }

    case WM_GETMINMAXINFO: {
      auto* info = reinterpret_cast<MINMAXINFO*>(lparam);
      UINT dpi = FlutterDesktopGetDpiForHWND(hwnd);
      if (dpi == 0) {
        dpi = 96;
      }
      double scale_factor = dpi / 96.0;
      if (mini_mode_) {
        const int w = Scale(mini_width_logical_, scale_factor);
        const int h = Scale(mini_height_logical_, scale_factor);
        info->ptMinTrackSize.x = w;
        info->ptMinTrackSize.y = h;
        info->ptMaxTrackSize.x = w;
        info->ptMaxTrackSize.y = h;
      } else {
        const int frame_x = GetSystemMetricsForDpiCompat(SM_CXFRAME, dpi) +
                            GetSystemMetricsForDpiCompat(SM_CXPADDEDBORDER, dpi);
        const int frame_y = GetSystemMetricsForDpiCompat(SM_CYFRAME, dpi) +
                            GetSystemMetricsForDpiCompat(SM_CXPADDEDBORDER, dpi);
        info->ptMinTrackSize.x =
            Scale(kMinLogicalWidth, scale_factor) + 2 * frame_x;
        info->ptMinTrackSize.y =
            Scale(kMinLogicalHeight, scale_factor) + frame_y;
      }
      return 0;
    }

    case WM_SIZE: {
      RECT rect = GetClientArea();
      if (child_content_ != nullptr) {
        MoveWindow(child_content_, rect.left, rect.top, rect.right - rect.left,
                   rect.bottom - rect.top, TRUE);
      }
      return 0;
    }

    case WM_ACTIVATE:
      if (child_content_ != nullptr) {
        SetFocus(child_content_);
      }
      return 0;

    case WM_DWMCOLORIZATIONCOLORCHANGED:
      UpdateTheme(hwnd);
      return 0;
  }

  return DefWindowProc(hwnd, message, wparam, lparam);
}

void Win32Window::ConfigureDwmFrame(HWND const window) {
  // Extend 1px into the client area so DWM keeps the drop shadow and Win11 border.
  const MARGINS margins = {0, 0, 1, 0};
  DwmExtendFrameIntoClientArea(window, &margins);

  // Request Windows 11 rounded corners (gracefully ignored on Windows 10).
  const DWORD corner_pref = DWMWCP_ROUND;
  DwmSetWindowAttribute(window, DWMWA_WINDOW_CORNER_PREFERENCE, &corner_pref,
                        sizeof(corner_pref));
}

void Win32Window::UpdateTheme(HWND const window) {
  DWORD light_mode = 0;
  DWORD light_mode_size = sizeof(light_mode);
  LSTATUS result = RegGetValue(HKEY_CURRENT_USER, kGetPreferredBrightnessRegKey,
                               kGetPreferredBrightnessRegValue,
                               RRF_RT_REG_DWORD, nullptr, &light_mode,
                               &light_mode_size);

  if (result == ERROR_SUCCESS) {
    BOOL enable_dark_mode = light_mode == 0;
    initial_dark_ = (enable_dark_mode != FALSE);
    RefreshBackgroundBrush();
    DwmSetWindowAttribute(window, DWMWA_USE_IMMERSIVE_DARK_MODE,
                          &enable_dark_mode, sizeof(enable_dark_mode));
  }
}
