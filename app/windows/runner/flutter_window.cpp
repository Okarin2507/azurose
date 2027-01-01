#include "flutter_window.h"

#include <flutter/standard_method_codec.h>

#include <algorithm>
#include <cmath>
#include <optional>
#include <string>
#include <vector>

#include "azurose_preinit.h"
#include "flutter/generated_plugin_registrant.h"
#include "utils.h"

namespace {

constexpr const char kWindowChannelName[] = "azurose/window";
constexpr const char kPlatformChannelName[] = "dev.okarin.azurose/platform";

bool ReadIntArg(const flutter::EncodableMap& map, const char* key, int* out) {
  auto it = map.find(flutter::EncodableValue(key));
  if (it == map.end()) {
    return false;
  }
  if (const auto* val = std::get_if<int32_t>(&it->second)) {
    *out = *val;
    return true;
  }
  if (const auto* val = std::get_if<int64_t>(&it->second)) {
    *out = static_cast<int>(*val);
    return true;
  }
  if (const auto* val = std::get_if<double>(&it->second)) {
    *out = static_cast<int>(std::lround(*val));
    return true;
  }
  return false;
}

double ScaleFactorForMonitor(HMONITOR monitor) {
  UINT dpi = FlutterDesktopGetDpiForMonitor(monitor);
  return (dpi == 0 ? 96.0 : static_cast<double>(dpi)) / 96.0;
}

flutter::EncodableMap QueryWallpaperInfo() {
  flutter::EncodableMap map;

  // 1. Desktop wallpaper image path via SystemParametersInfoW (4096-wchar buffer
  //    avoids MAX_PATH truncation on long-path-enabled Windows installations).
  std::vector<wchar_t> wallpaper_buf(4096, L'\0');
  if (SystemParametersInfoW(SPI_GETDESKWALLPAPER,
                            static_cast<UINT>(wallpaper_buf.size()),
                            wallpaper_buf.data(), 0) &&
      wallpaper_buf[0] != L'\0') {
    std::string utf8 = Utf8FromUtf16(wallpaper_buf.data());
    if (!utf8.empty()) {
      map[flutter::EncodableValue("path")] = flutter::EncodableValue(utf8);
    }
  }

  // 2. DWM AccentColor registry fallback (stored as 0xAABBGGRR -> 0xRRGGBB).
  DWORD abgr = 0;
  DWORD size = sizeof(abgr);
  LSTATUS status = RegGetValueW(
      HKEY_CURRENT_USER, L"Software\\Microsoft\\Windows\\DWM", L"AccentColor",
      RRF_RT_REG_DWORD, nullptr, &abgr, &size);
  if (status == ERROR_SUCCESS) {
    int64_t r = abgr & 0xFF;
    int64_t g = (abgr >> 8) & 0xFF;
    int64_t b = (abgr >> 16) & 0xFF;
    int64_t rgb = (r << 16) | (g << 8) | b;
    map[flutter::EncodableValue("accentRgb")] = flutter::EncodableValue(rgb);
  }
  return map;
}

}  // namespace

FlutterWindow::FlutterWindow(const flutter::DartProject& project)
    : project_(project) {}

FlutterWindow::~FlutterWindow() {}

bool FlutterWindow::OnCreate() {
  if (!Win32Window::OnCreate()) {
    return false;
  }

  azurose::RegisterMainHwnd(GetHandle());

  RECT frame = GetClientArea();

  flutter_controller_ = std::make_unique<flutter::FlutterViewController>(
      frame.right - frame.left, frame.bottom - frame.top, project_);
  if (!flutter_controller_->engine() || !flutter_controller_->view()) {
    return false;
  }
  RegisterPlugins(flutter_controller_->engine());
  SetupWindowChannel();
  SetupPlatformChannel();
  video_session_ = std::make_unique<AzuroseVideoSession>(
      GetHandle(), flutter_controller_->engine());
  ytm_sign_in_ = std::make_unique<AzuroseYtmSignIn>(GetHandle());
  SetChildContent(flutter_controller_->view()->GetNativeWindow());

  flutter_controller_->engine()->SetNextFrameCallback([this]() {
    HWND hwnd = GetHandle();
    if (hwnd != nullptr) {
      ShowWindow(hwnd, SW_SHOWMAXIMIZED);
      NotifyWindowState(true);
      NotifyWindowVisibility(true);
    }
  });

  // Trigger the first frame so SetNextFrameCallback runs even while hidden.
  flutter_controller_->ForceRedraw();

  return true;
}

void FlutterWindow::OnDestroy() {
  azurose::RegisterMainHwnd(nullptr);
  if (ytm_sign_in_) {
    ytm_sign_in_->Cancel();
    ytm_sign_in_.reset();
  }
  video_session_.reset();
  if (platform_channel_) {
    platform_channel_->SetMethodCallHandler(nullptr);
    platform_channel_.reset();
  }
  if (window_channel_) {
    window_channel_->SetMethodCallHandler(nullptr);
    window_channel_.reset();
  }
  if (flutter_controller_) {
    flutter_controller_ = nullptr;
  }

  Win32Window::OnDestroy();
}

void FlutterWindow::SetupWindowChannel() {
  window_channel_ =
      std::make_unique<flutter::MethodChannel<flutter::EncodableValue>>(
          flutter_controller_->engine()->messenger(), kWindowChannelName,
          &flutter::StandardMethodCodec::GetInstance());
  window_channel_->SetMethodCallHandler(
      [this](const flutter::MethodCall<flutter::EncodableValue>& call,
             std::unique_ptr<flutter::MethodResult<flutter::EncodableValue>>
                 result) { HandleWindowMethodCall(call, std::move(result)); });
}

void FlutterWindow::SetupPlatformChannel() {
  platform_channel_ =
      std::make_unique<flutter::MethodChannel<flutter::EncodableValue>>(
          flutter_controller_->engine()->messenger(), kPlatformChannelName,
          &flutter::StandardMethodCodec::GetInstance());
  platform_channel_->SetMethodCallHandler(
      [this](const flutter::MethodCall<flutter::EncodableValue>& call,
             std::unique_ptr<flutter::MethodResult<flutter::EncodableValue>>
                 result) {
        HandlePlatformMethodCall(call, std::move(result));
      });
}

void FlutterWindow::HandlePlatformMethodCall(
    const flutter::MethodCall<flutter::EncodableValue>& call,
    std::unique_ptr<flutter::MethodResult<flutter::EncodableValue>> result) {
  if (call.method_name() == "signInYtm") {
    if (ytm_sign_in_) {
      ytm_sign_in_->Start(std::move(result));
    } else {
      result->Error("webview2_unavailable", "Sign-in host is unavailable.");
    }
    return;
  }
  result->NotImplemented();
}

void FlutterWindow::NotifyWindowState(bool maximized) {
  last_maximized_ = maximized;
  if (!window_channel_) {
    return;
  }
  flutter::EncodableMap payload;
  payload[flutter::EncodableValue("maximized")] =
      flutter::EncodableValue(maximized);
  window_channel_->InvokeMethod(
      "windowStateChanged",
      std::make_unique<flutter::EncodableValue>(std::move(payload)));
}

void FlutterWindow::NotifyWindowVisibility(bool visible) {
  if (last_visible_ == visible) {
    return;
  }
  last_visible_ = visible;
  if (video_session_) {
    video_session_->SetSuspended(!visible);
  }
  if (!window_channel_) {
    return;
  }
  flutter::EncodableMap payload;
  payload[flutter::EncodableValue("visible")] =
      flutter::EncodableValue(visible);
  window_channel_->InvokeMethod(
      "windowVisibilityChanged",
      std::make_unique<flutter::EncodableValue>(std::move(payload)));
}

bool FlutterWindow::EnterMiniMode(int width,
                                  int height,
                                  bool has_pos,
                                  int x,
                                  int y) {
  HWND hwnd = GetHandle();
  if (hwnd == nullptr) {
    return false;
  }

  const int target_w = std::clamp(width, 340, 520);
  const int target_h = std::clamp(height, 110, 220);

  in_mini_transition_ = true;
  if (!IsMiniMode()) {
    saved_placement_.length = sizeof(WINDOWPLACEMENT);
    has_saved_placement_ = GetWindowPlacement(hwnd, &saved_placement_) != FALSE;
    saved_maximized_ = IsZoomed(hwnd) != FALSE;
  }

  SetMiniModeBounds(true, target_w, target_h);

  LONG_PTR style = GetWindowLongPtr(hwnd, GWL_STYLE);
  style &= ~(WS_THICKFRAME | WS_MAXIMIZEBOX);
  SetWindowLongPtr(hwnd, GWL_STYLE, style);

  if (IsZoomed(hwnd)) {
    ShowWindow(hwnd, SW_RESTORE);
  }

  SetWindowTextW(hwnd, L"Azurose Mini");

  // Resolve target monitor first so width/height scale with that monitor's DPI
  // on mixed-DPI multi-monitor setups; (x, y) stay in virtual-screen pixels.
  HMONITOR mon = nullptr;
  if (has_pos) {
    POINT pt = {x, y};
    mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
  } else {
    mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
  }
  const double scale = ScaleFactorForMonitor(mon);
  const int phys_w = static_cast<int>(std::lround(target_w * scale));
  const int phys_h = static_cast<int>(std::lround(target_h * scale));

  UINT flags = SWP_FRAMECHANGED | SWP_SHOWWINDOW;
  int phys_x = x;
  int phys_y = y;
  if (has_pos) {
    MONITORINFO mi{};
    mi.cbSize = sizeof(MONITORINFO);
    if (GetMonitorInfoW(mon, &mi)) {
      const RECT& wa = mi.rcWork;
      int max_x = std::max<int>(wa.left, wa.right - phys_w);
      int max_y = std::max<int>(wa.top, wa.bottom - phys_h);
      phys_x = std::clamp(phys_x, static_cast<int>(wa.left), max_x);
      phys_y = std::clamp(phys_y, static_cast<int>(wa.top), max_y);
    }
  } else {
    flags |= SWP_NOMOVE;
  }

  SetWindowPos(hwnd, HWND_TOPMOST, phys_x, phys_y, phys_w, phys_h, flags);
  SetForegroundWindow(hwnd);
  in_mini_transition_ = false;
  NotifyWindowState(false);
  NotifyWindowVisibility(true);
  return true;
}

flutter::EncodableMap FlutterWindow::ExitMiniMode() {
  flutter::EncodableMap pos;
  HWND hwnd = GetHandle();
  if (hwnd == nullptr || !IsMiniMode()) {
    return pos;
  }

  RECT cur{};
  if (GetWindowRect(hwnd, &cur)) {
    // Store raw Win32 virtual-screen coordinates so mixed-DPI monitors never drift.
    pos[flutter::EncodableValue("x")] =
        flutter::EncodableValue(static_cast<int>(cur.left));
    pos[flutter::EncodableValue("y")] =
        flutter::EncodableValue(static_cast<int>(cur.top));
  }

  in_mini_transition_ = true;
  SetMiniModeBounds(false, 400, 122);

  LONG_PTR style = GetWindowLongPtr(hwnd, GWL_STYLE);
  style |= (WS_THICKFRAME | WS_MAXIMIZEBOX);
  SetWindowLongPtr(hwnd, GWL_STYLE, style);

  SetWindowTextW(hwnd, L"Azurose");
  SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, 0, 0,
               SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED);

  if (has_saved_placement_) {
    WINDOWPLACEMENT wp = saved_placement_;
    wp.showCmd = saved_maximized_ ? SW_SHOWMAXIMIZED : SW_SHOWNORMAL;
    SetWindowPlacement(hwnd, &wp);
  } else {
    ShowWindow(hwnd, saved_maximized_ ? SW_SHOWMAXIMIZED : SW_SHOWNORMAL);
  }

  in_mini_transition_ = false;
  NotifyWindowState(IsZoomed(hwnd) != FALSE);
  NotifyWindowVisibility(true);
  return pos;
}

void FlutterWindow::HandleWindowMethodCall(
    const flutter::MethodCall<flutter::EncodableValue>& call,
    std::unique_ptr<flutter::MethodResult<flutter::EncodableValue>> result) {
  HWND hwnd = GetHandle();
  const std::string& method = call.method_name();

  if (method == "minimize") {
    if (hwnd != nullptr) {
      ShowWindow(hwnd, SW_MINIMIZE);
    }
    result->Success();
  } else if (method == "raiseWindow") {
    if (hwnd != nullptr) {
      ShowWindow(hwnd, IsIconic(hwnd) ? SW_RESTORE : SW_SHOW);
      BringWindowToTop(hwnd);
      SetForegroundWindow(hwnd);
      NotifyWindowVisibility(true);
    }
    result->Success();
  } else if (method == "hideWindow") {
    if (hwnd != nullptr) {
      ShowWindow(hwnd, SW_HIDE);
      NotifyWindowVisibility(false);
    }
    result->Success();
  } else if (method == "toggleMaximized") {
    if (hwnd != nullptr && !IsMiniMode()) {
      ShowWindow(hwnd, IsZoomed(hwnd) ? SW_RESTORE : SW_MAXIMIZE);
    }
    result->Success();
  } else if (method == "isMaximized") {
    const bool maximized = hwnd != nullptr && IsZoomed(hwnd) != FALSE;
    result->Success(flutter::EncodableValue(maximized));
  } else if (method == "startMove") {
    if (hwnd != nullptr) {
      ReleaseCapture();
      SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION, 0);
    }
    result->Success();
  } else if (method == "enterMiniMode") {
    int width = 400;
    int height = 122;
    int x = 0;
    int y = 0;
    bool has_pos = false;
    if (const auto* args =
            std::get_if<flutter::EncodableMap>(call.arguments())) {
      ReadIntArg(*args, "width", &width);
      ReadIntArg(*args, "height", &height);
      int rx = 0;
      int ry = 0;
      if (ReadIntArg(*args, "x", &rx) && ReadIntArg(*args, "y", &ry)) {
        x = rx;
        y = ry;
        has_pos = true;
      }
    }
    bool entered = EnterMiniMode(width, height, has_pos, x, y);
    result->Success(flutter::EncodableValue(entered));
  } else if (method == "exitMiniMode") {
    flutter::EncodableMap pos = ExitMiniMode();
    if (pos.empty()) {
      result->Success();
    } else {
      result->Success(flutter::EncodableValue(std::move(pos)));
    }
  } else if (method == "getWallpaperInfo") {
    flutter::EncodableMap info = QueryWallpaperInfo();
    result->Success(flutter::EncodableValue(std::move(info)));
  } else {
    result->NotImplemented();
  }
}

LRESULT FlutterWindow::MessageHandler(HWND hwnd,
                                      UINT const message,
                                      WPARAM const wparam,
                                      LPARAM const lparam) noexcept {
  if (video_session_ && video_session_->HandleMessage(message, wparam)) {
    return 0;
  }
  if (flutter_controller_) {
    std::optional<LRESULT> result =
        flutter_controller_->HandleTopLevelWindowProc(hwnd, message, wparam,
                                                      lparam);
    if (result) {
      return *result;
    }
  }

  switch (message) {
    case WM_FONTCHANGE:
      if (flutter_controller_ && flutter_controller_->engine()) {
        flutter_controller_->engine()->ReloadSystemFonts();
      }
      break;

    case WM_SIZE:
      if (!in_mini_transition_) {
        if (wparam == SIZE_MINIMIZED) {
          NotifyWindowVisibility(false);
        } else {
          if (wparam == SIZE_MAXIMIZED || wparam == SIZE_RESTORED) {
            const bool maximized = (wparam == SIZE_MAXIMIZED);
            if (maximized != last_maximized_) {
              NotifyWindowState(maximized);
            }
            if (IsWindowVisible(hwnd)) {
              NotifyWindowVisibility(true);
            }
          }
        }
      }
      break;

    case WM_SHOWWINDOW:
      if (!in_mini_transition_) {
        NotifyWindowVisibility(wparam != FALSE && !IsIconic(hwnd));
      }
      break;
  }

  return Win32Window::MessageHandler(hwnd, message, wparam, lparam);
}
