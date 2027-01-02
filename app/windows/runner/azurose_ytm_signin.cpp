#include "azurose_ytm_signin.h"

#include <objbase.h>
#include <shellapi.h>

#include <algorithm>
#include <atomic>
#include <cmath>
#include <cstdint>
#include <cwchar>
#include <cwctype>
#include <new>
#include <string>
#include <thread>
#include <utility>

#include "utils.h"

#if defined(AZUROSE_HAS_WEBVIEW2) && AZUROSE_HAS_WEBVIEW2
#include <WebView2.h>
#endif

namespace {

void RemoveDirectoryTreeBestEffort(const std::wstring& dir) {
  if (dir.empty()) {
    return;
  }
  const DWORD root_attrs = ::GetFileAttributesW(dir.c_str());
  if (root_attrs == INVALID_FILE_ATTRIBUTES) {
    return;
  }
  // Never recurse into a junction or directory symlink.
  if ((root_attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0) {
    ::RemoveDirectoryW(dir.c_str());
    return;
  }
  std::wstring pattern = dir + L"\\*";
  WIN32_FIND_DATAW fd{};
  HANDLE find = ::FindFirstFileW(pattern.c_str(), &fd);
  if (find != INVALID_HANDLE_VALUE) {
    do {
      if (wcscmp(fd.cFileName, L".") == 0 || wcscmp(fd.cFileName, L"..") == 0) {
        continue;
      }
      std::wstring child = dir + L"\\" + fd.cFileName;
      if ((fd.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0) {
        if ((fd.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0) {
          ::RemoveDirectoryW(child.c_str());
        } else {
          ::DeleteFileW(child.c_str());
        }
      } else if ((fd.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0) {
        RemoveDirectoryTreeBestEffort(child);
      } else {
        ::SetFileAttributesW(child.c_str(), FILE_ATTRIBUTE_NORMAL);
        ::DeleteFileW(child.c_str());
      }
    } while (::FindNextFileW(find, &fd));
    ::FindClose(find);
  }
  ::SetFileAttributesW(dir.c_str(), FILE_ATTRIBUTE_NORMAL);
  ::RemoveDirectoryW(dir.c_str());
}

void ScheduleProfileCleanup(std::wstring dir) {
  if (dir.empty()) {
    return;
  }
  // WebView2 browser sub-processes can hold file handles briefly after
  // `ICoreWebView2Controller::Close()`, so retry off the UI thread.
  std::thread([path = std::move(dir)]() {
    for (int attempt = 0; attempt < 20; ++attempt) {
      RemoveDirectoryTreeBestEffort(path);
      if (::GetFileAttributesW(path.c_str()) == INVALID_FILE_ATTRIBUTES) {
        break;
      }
      ::Sleep(250);
    }
  }).detach();
}

#if defined(AZUROSE_HAS_WEBVIEW2) && AZUROSE_HAS_WEBVIEW2

constexpr wchar_t kSignInWindowClass[] = L"AZUROSE_YTM_SIGNIN_WINDOW";
constexpr wchar_t kSignInBaseTitle[] = L"Sign in to YouTube Music";
constexpr wchar_t kTempProfilePrefix[] = L"azurose-ytm-signin-";
constexpr wchar_t kStartUrl[] =
    L"https://accounts.google.com/ServiceLogin?ltmpl=music&service=youtube"
    L"&hl=en&continue=https%3A%2F%2Fmusic.youtube.com%2F";
constexpr wchar_t kMusicCookieUrl[] = L"https://music.youtube.com";
constexpr UINT kMsgDeferredFinish = WM_APP + 0x41;

std::atomic<uint64_t> g_profile_seq{1};

wchar_t ToLowerAscii(wchar_t ch) {
  return (ch >= L'A' && ch <= L'Z') ? static_cast<wchar_t>(ch + (L'a' - L'A'))
                                    : ch;
}

bool IsHttpsUrl(const wchar_t* uri) {
  if (uri == nullptr) {
    return false;
  }
  constexpr wchar_t kPrefix[] = L"https://";
  for (size_t i = 0; i < 8; ++i) {
    if (uri[i] == L'\0' || ToLowerAscii(uri[i]) != kPrefix[i]) {
      return false;
    }
  }
  return true;
}

bool IsAboutBlankUrl(const wchar_t* uri) {
  if (uri == nullptr) {
    return false;
  }
  constexpr wchar_t kTarget[] = L"about:blank";
  for (size_t i = 0; i < 11; ++i) {
    if (uri[i] == L'\0' || ToLowerAscii(uri[i]) != kTarget[i]) {
      return false;
    }
  }
  return uri[11] == L'\0';
}

std::wstring ExtractHttpsHost(const wchar_t* uri) {
  if (!IsHttpsUrl(uri)) {
    return {};
  }
  const wchar_t* start = uri + 8;
  const wchar_t* end = start;
  while (*end != L'\0' && *end != L'/' && *end != L'\\' && *end != L'?' &&
         *end != L'#' && *end != L':') {
    ++end;
  }
  std::wstring host(start, static_cast<size_t>(end - start));
  for (wchar_t& ch : host) {
    ch = ToLowerAscii(ch);
  }
  return host;
}

bool IsCaptureHost(const std::wstring& host) {
  return host == L"music.youtube.com" || host == L"www.youtube.com" ||
         host == L"m.youtube.com";
}

void SweepStaleTempProfiles(const std::wstring& keep_dir) {
  wchar_t temp_root[MAX_PATH] = {};
  DWORD len = ::GetTempPathW(MAX_PATH, temp_root);
  if (len == 0 || len >= MAX_PATH) {
    return;
  }
  std::wstring base(temp_root, len);
  if (!base.empty() && base.back() != L'\\' && base.back() != L'/') {
    base.push_back(L'\\');
  }
  std::wstring pattern = base + kTempProfilePrefix + L"*";
  WIN32_FIND_DATAW fd{};
  HANDLE find = ::FindFirstFileW(pattern.c_str(), &fd);
  if (find == INVALID_HANDLE_VALUE) {
    return;
  }
  do {
    if ((fd.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) == 0) {
      continue;
    }
    std::wstring candidate = base + fd.cFileName;
    if (candidate != keep_dir) {
      RemoveDirectoryTreeBestEffort(candidate);
    }
  } while (::FindNextFileW(find, &fd));
  ::FindClose(find);
}

std::wstring MakeTempProfileDir() {
  wchar_t temp_root[MAX_PATH] = {};
  DWORD len = ::GetTempPathW(MAX_PATH, temp_root);
  if (len == 0 || len >= MAX_PATH) {
    return {};
  }
  const uint64_t seq = g_profile_seq.fetch_add(1, std::memory_order_relaxed);
  std::wstring dir(temp_root, len);
  if (!dir.empty() && dir.back() != L'\\' && dir.back() != L'/') {
    dir.push_back(L'\\');
  }
  dir += kTempProfilePrefix;
  dir += std::to_wstring(::GetCurrentProcessId());
  dir += L"-";
  dir += std::to_wstring(seq);
  if (::CreateDirectoryW(dir.c_str(), nullptr) == 0 &&
      ::GetLastError() != ERROR_ALREADY_EXISTS) {
    return {};
  }
  return dir;
}

// Lightweight single-interface COM callback adapter (no WRL/WIL, no exceptions).
template <typename Interface, typename Arg1, typename Arg2, typename Fn>
class WebView2Callback final : public Interface {
 public:
  explicit WebView2Callback(Fn fn) : fn_(std::move(fn)) {}

  HRESULT STDMETHODCALLTYPE QueryInterface(REFIID riid, void** ppv) override {
    if (ppv == nullptr) {
      return E_POINTER;
    }
    if (riid == IID_IUnknown || riid == __uuidof(Interface)) {
      *ppv = static_cast<Interface*>(this);
      AddRef();
      return S_OK;
    }
    *ppv = nullptr;
    return E_NOINTERFACE;
  }

  ULONG STDMETHODCALLTYPE AddRef() override {
    return ref_count_.fetch_add(1, std::memory_order_relaxed) + 1;
  }

  ULONG STDMETHODCALLTYPE Release() override {
    const ULONG count =
        ref_count_.fetch_sub(1, std::memory_order_acq_rel) - 1;
    if (count == 0) {
      delete this;
    }
    return count;
  }

  HRESULT STDMETHODCALLTYPE Invoke(Arg1 a1, Arg2 a2) override {
    return fn_(a1, a2);
  }

 private:
  ~WebView2Callback() = default;
  std::atomic<ULONG> ref_count_{1};
  Fn fn_;
};

template <typename Interface, typename Arg1, typename Arg2, typename Fn>
Interface* MakeCallback(Fn fn) {
  return new (std::nothrow)
      WebView2Callback<Interface, Arg1, Arg2, Fn>(std::move(fn));
}

bool EnsureWindowClassRegistered() {
  static bool registered = []() -> bool {
    WNDCLASSEXW wc{};
    wc.cbSize = sizeof(wc);
    wc.style = CS_HREDRAW | CS_VREDRAW;
    wc.hInstance = ::GetModuleHandleW(nullptr);
    wc.hCursor = ::LoadCursorW(nullptr, IDC_ARROW);
    wc.hbrBackground = reinterpret_cast<HBRUSH>(COLOR_WINDOW + 1);
    wc.lpszClassName = kSignInWindowClass;
    wc.lpfnWndProc = [](HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) -> LRESULT {
      auto* self =
          reinterpret_cast<void*>(::GetWindowLongPtrW(hwnd, GWLP_USERDATA));
      if (msg == WM_NCCREATE) {
        auto* cs = reinterpret_cast<CREATESTRUCTW*>(lp);
        ::SetWindowLongPtrW(hwnd, GWLP_USERDATA,
                            reinterpret_cast<LONG_PTR>(cs->lpCreateParams));
        return ::DefWindowProcW(hwnd, msg, wp, lp);
      }
      if (self != nullptr) {
        auto* handler =
            reinterpret_cast<LRESULT (*)(void*, HWND, UINT, WPARAM, LPARAM)>(
                ::GetPropW(hwnd, L"AzuroseYtmDispatch"));
        if (handler != nullptr) {
          return handler(self, hwnd, msg, wp, lp);
        }
      }
      return ::DefWindowProcW(hwnd, msg, wp, lp);
    };
    return ::RegisterClassExW(&wc) != 0 ||
           ::GetLastError() == ERROR_CLASS_ALREADY_EXISTS;
  }();
  return registered;
}

bool HasNonWhitespace(LPCWSTR s) {
  if (s == nullptr) {
    return false;
  }
  for (LPCWSTR p = s; *p != L'\0'; ++p) {
    if (!std::iswspace(static_cast<wint_t>(*p))) {
      return true;
    }
  }
  return false;
}

// STA UI-thread-only queue for closing a WebView2 controller outside its own
// creation callback if the sign-in session already finished before the async
// CreateCoreWebView2Controller completed.
struct DeferredControllerClose {
  UINT_PTR timer_id = 0;
  ICoreWebView2Controller* controller = nullptr;
  DeferredControllerClose* next = nullptr;
};

DeferredControllerClose* g_deferred_closes = nullptr;

VOID CALLBACK DeferredCloseTimerProc(HWND, UINT, UINT_PTR id, DWORD) {
  ::KillTimer(nullptr, id);
  DeferredControllerClose** link = &g_deferred_closes;
  while (*link != nullptr) {
    DeferredControllerClose* node = *link;
    if (node->timer_id == id) {
      *link = node->next;
      if (node->controller != nullptr) {
        node->controller->Close();
        node->controller->Release();
      }
      delete node;
      return;
    }
    link = &node->next;
  }
}

void ScheduleDeferredControllerClose(ICoreWebView2Controller* controller) {
  if (controller == nullptr) {
    return;
  }
  auto* node = new (std::nothrow) DeferredControllerClose{};
  if (node == nullptr) {
    return;
  }
  const UINT_PTR timer_id = ::SetTimer(nullptr, 0, 1, DeferredCloseTimerProc);
  if (timer_id == 0) {
    delete node;
    return;
  }
  controller->AddRef();
  node->timer_id = timer_id;
  node->controller = controller;
  node->next = g_deferred_closes;
  g_deferred_closes = node;
}

#endif  // AZUROSE_HAS_WEBVIEW2

}  // namespace

struct AzuroseYtmSignIn::Session
    : public std::enable_shared_from_this<AzuroseYtmSignIn::Session> {
  enum class OutcomeKind {
    kNone,
    kSuccess,
    kCancel,
    kError,
  };

  AzuroseYtmSignIn* host = nullptr;
  HWND owner_hwnd = nullptr;
  HWND popup_hwnd = nullptr;
  std::wstring user_data_dir;
  std::unique_ptr<flutter::MethodResult<flutter::EncodableValue>> result;
  bool finished = false;
  bool finish_queued = false;
  bool capture_in_flight = false;
  OutcomeKind outcome_kind = OutcomeKind::kNone;
  std::string outcome_payload;
  std::string outcome_error_code;

#if defined(AZUROSE_HAS_WEBVIEW2) && AZUROSE_HAS_WEBVIEW2
  ICoreWebView2Environment* env = nullptr;
  ICoreWebView2Controller* controller = nullptr;
  ICoreWebView2* webview = nullptr;
  ICoreWebView2_2* webview2 = nullptr;
  EventRegistrationToken nav_starting_token{};
  EventRegistrationToken frame_nav_starting_token{};
  EventRegistrationToken new_window_token{};
  EventRegistrationToken nav_completed_token{};
  EventRegistrationToken history_changed_token{};
  bool has_nav_starting = false;
  bool has_frame_nav_starting = false;
  bool has_new_window = false;
  bool has_nav_completed = false;
  bool has_history_changed = false;

  void ReleaseComObjects() {
    if (webview != nullptr) {
      if (has_nav_starting) {
        webview->remove_NavigationStarting(nav_starting_token);
        has_nav_starting = false;
      }
      if (has_frame_nav_starting) {
        webview->remove_FrameNavigationStarting(frame_nav_starting_token);
        has_frame_nav_starting = false;
      }
      if (has_new_window) {
        webview->remove_NewWindowRequested(new_window_token);
        has_new_window = false;
      }
      if (has_nav_completed) {
        webview->remove_NavigationCompleted(nav_completed_token);
        has_nav_completed = false;
      }
      if (has_history_changed) {
        webview->remove_HistoryChanged(history_changed_token);
        has_history_changed = false;
      }
    }
    if (webview2 != nullptr) {
      ICoreWebView2CookieManager* cm = nullptr;
      if (SUCCEEDED(webview2->get_CookieManager(&cm)) && cm != nullptr) {
        cm->DeleteAllCookies();
        cm->Release();
      }
      webview2->Release();
      webview2 = nullptr;
    }
    if (webview != nullptr) {
      webview->Release();
      webview = nullptr;
    }
    if (controller != nullptr) {
      // Detach before Close() so any synchronous WM_SIZE dispatched during
      // teardown cannot call put_Bounds() on a closing controller.
      ICoreWebView2Controller* ctrl = controller;
      controller = nullptr;
      ctrl->Close();
      ctrl->Release();
    }
    if (env != nullptr) {
      env->Release();
      env = nullptr;
    }
  }

  void ResizeController() {
    if (controller == nullptr || popup_hwnd == nullptr) {
      return;
    }
    RECT bounds{};
    if (::GetClientRect(popup_hwnd, &bounds)) {
      controller->put_Bounds(bounds);
    }
  }

  void UpdateTitleForUri(const wchar_t* uri) {
    if (popup_hwnd == nullptr) {
      return;
    }
    std::wstring host_name = ExtractHttpsHost(uri);
    if (host_name.empty()) {
      ::SetWindowTextW(popup_hwnd, kSignInBaseTitle);
    } else {
      std::wstring title =
          std::wstring(kSignInBaseTitle) + L" \u2014 " + host_name;
      ::SetWindowTextW(popup_hwnd, title.c_str());
    }
  }

  void MaybeCaptureForCurrentUrl() {
    if (finished || finish_queued || capture_in_flight || webview == nullptr ||
        webview2 == nullptr) {
      return;
    }
    LPWSTR raw_uri = nullptr;
    const HRESULT uri_hr = webview->get_Source(&raw_uri);
    if (FAILED(uri_hr) || raw_uri == nullptr) {
      if (raw_uri != nullptr) {
        ::CoTaskMemFree(raw_uri);
      }
      return;
    }
    UpdateTitleForUri(raw_uri);
    const std::wstring current_host = ExtractHttpsHost(raw_uri);
    ::CoTaskMemFree(raw_uri);
    if (!IsCaptureHost(current_host)) {
      return;
    }

    ICoreWebView2CookieManager* cm = nullptr;
    if (FAILED(webview2->get_CookieManager(&cm)) || cm == nullptr) {
      return;
    }

    capture_in_flight = true;
    auto self = shared_from_this();
    auto* cb = MakeCallback<ICoreWebView2GetCookiesCompletedHandler, HRESULT,
                            ICoreWebView2CookieList*>(
        [self](HRESULT hr, ICoreWebView2CookieList* list) -> HRESULT {
          self->capture_in_flight = false;
          if (self->finished || self->finish_queued || FAILED(hr) ||
              list == nullptr) {
            return S_OK;
          }
          UINT32 count = 0;
          if (FAILED(list->get_Count(&count)) || count == 0) {
            return S_OK;
          }
          std::string cookie_header;
          bool has_auth = false;
          for (UINT32 i = 0; i < count; ++i) {
            ICoreWebView2Cookie* cookie = nullptr;
            if (FAILED(list->GetValueAtIndex(i, &cookie)) ||
                cookie == nullptr) {
              continue;
            }
            LPWSTR raw_name = nullptr;
            LPWSTR raw_value = nullptr;
            const HRESULT hr_name = cookie->get_Name(&raw_name);
            const HRESULT hr_val = cookie->get_Value(&raw_value);
            if (SUCCEEDED(hr_name) && SUCCEEDED(hr_val) &&
                raw_name != nullptr && raw_value != nullptr) {
              // RFC 6265 cookie names are case-sensitive (matches auth.rs).
              if (HasNonWhitespace(raw_value) &&
                  (wcscmp(raw_name, L"SAPISID") == 0 ||
                   wcscmp(raw_name, L"__Secure-3PAPISID") == 0 ||
                   wcscmp(raw_name, L"__Secure-1PAPISID") == 0)) {
                has_auth = true;
              }
              std::string name = Utf8FromUtf16(raw_name);
              std::string val = Utf8FromUtf16(raw_value);
              if (!name.empty()) {
                if (!cookie_header.empty()) {
                  cookie_header += "; ";
                }
                cookie_header += name;
                cookie_header += '=';
                cookie_header += val;
              }
            }
            if (raw_name != nullptr) {
              ::CoTaskMemFree(raw_name);
            }
            if (raw_value != nullptr) {
              ::CoTaskMemFree(raw_value);
            }
            cookie->Release();
          }

          if (has_auth && !cookie_header.empty()) {
            // Defer Close()/DestroyWindow() out of the WebView2 COM callback
            // stack to avoid WebView2 re-entrancy crashes on teardown.
            self->ScheduleSuccess(std::move(cookie_header));
          }
          return S_OK;
        });
    if (cb != nullptr) {
      if (FAILED(cm->GetCookies(kMusicCookieUrl, cb))) {
        capture_in_flight = false;
      }
      cb->Release();
    } else {
      capture_in_flight = false;
    }
    cm->Release();
  }

  static LRESULT DispatchWindowMessage(void* ctx,
                                       HWND hwnd,
                                       UINT msg,
                                       WPARAM wp,
                                       LPARAM lp) {
    auto* raw = static_cast<Session*>(ctx);
    // Keep `Session` alive across any re-entrant DestroyWindow / DetachFromHost.
    auto self = raw->shared_from_this();
    switch (msg) {
      case kMsgDeferredFinish:
        self->CompleteFinishNow();
        return 0;
      case WM_SIZE:
        self->ResizeController();
        return 0;
      case WM_KEYDOWN:
        if (wp == VK_ESCAPE) {
          self->ScheduleCancel();
          return 0;
        }
        break;
      case WM_CLOSE:
        self->ScheduleCancel();
        return 0;
      case WM_DESTROY:
        ::RemovePropW(hwnd, L"AzuroseYtmDispatch");
        ::SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        self->popup_hwnd = nullptr;
        if (!self->finished) {
          if (!self->finish_queued) {
            self->outcome_kind = OutcomeKind::kCancel;
          }
          self->CompleteFinishNow();
        }
        return 0;
    }
    return ::DefWindowProcW(hwnd, msg, wp, lp);
  }
#endif

  void DetachFromHost() {
    if (host != nullptr && host->active_session_.get() == this) {
      host->active_session_.reset();
    }
    host = nullptr;
  }

  void CleanupResources() {
#if defined(AZUROSE_HAS_WEBVIEW2) && AZUROSE_HAS_WEBVIEW2
    ReleaseComObjects();
#endif
    if (popup_hwnd != nullptr) {
      HWND to_destroy = popup_hwnd;
      popup_hwnd = nullptr;
      ::RemovePropW(to_destroy, L"AzuroseYtmDispatch");
      ::SetWindowLongPtrW(to_destroy, GWLP_USERDATA, 0);
      ::DestroyWindow(to_destroy);
    }
    if (!user_data_dir.empty()) {
      ScheduleProfileCleanup(std::move(user_data_dir));
      user_data_dir.clear();
    }
  }

  void ScheduleSuccess(std::string cookie_header) {
    ScheduleFinish(OutcomeKind::kSuccess, {}, std::move(cookie_header));
  }

  void ScheduleCancel() { ScheduleFinish(OutcomeKind::kCancel); }

  void ScheduleError(std::string code, std::string message) {
    ScheduleFinish(OutcomeKind::kError, std::move(code), std::move(message));
  }

  void ScheduleFinish(OutcomeKind kind,
                      std::string error_code = {},
                      std::string payload = {}) {
    auto keep_alive = shared_from_this();
    if (finished || finish_queued) {
      return;
    }
    finish_queued = true;
    outcome_kind = kind;
    outcome_error_code = std::move(error_code);
    outcome_payload = std::move(payload);

#if defined(AZUROSE_HAS_WEBVIEW2) && AZUROSE_HAS_WEBVIEW2
    if (popup_hwnd != nullptr &&
        ::PostMessageW(popup_hwnd, kMsgDeferredFinish, 0, 0) != 0) {
      return;
    }
#endif
    CompleteFinishNow();
  }

  void CompleteFinishNow() {
    auto keep_alive = shared_from_this();
    if (finished) {
      return;
    }
    finished = true;
    finish_queued = true;
    const OutcomeKind kind = outcome_kind;
    std::string payload = std::move(outcome_payload);
    std::string error_code = std::move(outcome_error_code);
    auto pending = std::move(result);
    if (popup_hwnd != nullptr) {
      ::ShowWindow(popup_hwnd, SW_HIDE);
    }
    CleanupResources();
    DetachFromHost();
    if (pending) {
      switch (kind) {
        case OutcomeKind::kSuccess:
          pending->Success(flutter::EncodableValue(std::move(payload)));
          break;
        case OutcomeKind::kError:
          pending->Error(error_code, payload);
          break;
        case OutcomeKind::kCancel:
        case OutcomeKind::kNone:
          pending->Success();
          break;
      }
    }
  }

  void FinishCancelNow() {
    if (finished) {
      return;
    }
    outcome_kind = OutcomeKind::kCancel;
    outcome_payload.clear();
    outcome_error_code.clear();
    CompleteFinishNow();
  }

  void FinishErrorNow(const std::string& code, const std::string& message) {
    if (finished) {
      return;
    }
    if (!finish_queued) {
      outcome_kind = OutcomeKind::kError;
      outcome_error_code = code;
      outcome_payload = message;
    }
    CompleteFinishNow();
  }
};

AzuroseYtmSignIn::AzuroseYtmSignIn(HWND owner_hwnd) : owner_hwnd_(owner_hwnd) {}

AzuroseYtmSignIn::~AzuroseYtmSignIn() { Cancel(); }

void AzuroseYtmSignIn::Cancel() {
  if (active_session_) {
    auto session = active_session_;
    session->FinishCancelNow();
  }
}

void AzuroseYtmSignIn::Start(
    std::unique_ptr<flutter::MethodResult<flutter::EncodableValue>> result) {
  if (active_session_ && !active_session_->finished) {
    if (!active_session_->finish_queued &&
        active_session_->popup_hwnd != nullptr) {
      ::ShowWindow(
          active_session_->popup_hwnd,
          ::IsIconic(active_session_->popup_hwnd) ? SW_RESTORE : SW_SHOW);
      ::SetForegroundWindow(active_session_->popup_hwnd);
    }
    result->Success();
    return;
  }

#if !(defined(AZUROSE_HAS_WEBVIEW2) && AZUROSE_HAS_WEBVIEW2)
  result->Error("webview2_unavailable",
                "WebView2 SDK was not enabled in this build.");
  return;
#else
  if (!EnsureWindowClassRegistered()) {
    result->Error("webview2_unavailable",
                  "Could not register sign-in window class.");
    return;
  }

  // Fail closed if we cannot create an isolated ephemeral profile directory
  // (never pass nullptr, which would persist cookies next to azurose.exe).
  std::wstring profile_dir = MakeTempProfileDir();
  if (profile_dir.empty()) {
    result->Error("webview2_unavailable",
                  "Could not create temporary WebView2 profile directory.");
    return;
  }
  SweepStaleTempProfiles(profile_dir);

  // Compute DPI-scaled popup bounds centered over the owner window.
  HMONITOR mon = owner_hwnd_ != nullptr
                     ? ::MonitorFromWindow(owner_hwnd_, MONITOR_DEFAULTTONEAREST)
                     : ::MonitorFromPoint(POINT{0, 0}, MONITOR_DEFAULTTOPRIMARY);
  UINT dpi = 96;
  if (owner_hwnd_ != nullptr) {
    dpi = ::GetDpiForWindow(owner_hwnd_);
    if (dpi == 0) {
      dpi = 96;
    }
  }
  const double scale = static_cast<double>(dpi) / 96.0;
  const int width = static_cast<int>(std::lround(520.0 * scale));
  const int height = static_cast<int>(std::lround(720.0 * scale));

  int x = CW_USEDEFAULT;
  int y = CW_USEDEFAULT;
  RECT owner_rect{};
  if (owner_hwnd_ != nullptr && ::GetWindowRect(owner_hwnd_, &owner_rect)) {
    x = owner_rect.left + ((owner_rect.right - owner_rect.left) - width) / 2;
    y = owner_rect.top + ((owner_rect.bottom - owner_rect.top) - height) / 2;
    MONITORINFO mi{};
    mi.cbSize = sizeof(mi);
    if (::GetMonitorInfoW(mon, &mi)) {
      const RECT& wa = mi.rcWork;
      const int max_x = std::max<int>(wa.left, wa.right - width);
      const int max_y = std::max<int>(wa.top, wa.bottom - height);
      x = std::clamp(x, static_cast<int>(wa.left), max_x);
      y = std::clamp(y, static_cast<int>(wa.top), max_y);
    }
  }

  auto session = std::make_shared<Session>();
  session->host = this;
  session->owner_hwnd = owner_hwnd_;
  session->result = std::move(result);
  session->user_data_dir = std::move(profile_dir);

  HWND popup = ::CreateWindowExW(
      WS_EX_DLGMODALFRAME, kSignInWindowClass, kSignInBaseTitle,
      WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, x, y, width, height, owner_hwnd_,
      nullptr, ::GetModuleHandleW(nullptr), session.get());
  if (popup == nullptr) {
    session->FinishErrorNow("webview2_unavailable",
                            "Could not create WebView2 sign-in window.");
    return;
  }

  ::SetPropW(popup, L"AzuroseYtmDispatch",
             reinterpret_cast<HANDLE>(&Session::DispatchWindowMessage));
  session->popup_hwnd = popup;
  active_session_ = session;

  ::ShowWindow(popup, SW_SHOWNORMAL);
  ::UpdateWindow(popup);

  auto* env_cb = MakeCallback<
      ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler, HRESULT,
      ICoreWebView2Environment*>(
      [session](HRESULT env_hr, ICoreWebView2Environment* env) -> HRESULT {
        if (session->finished || session->finish_queued) {
          return S_OK;
        }
        if (FAILED(env_hr) || env == nullptr ||
            session->popup_hwnd == nullptr) {
          session->ScheduleError(
              "webview2_unavailable",
              "Microsoft Edge WebView2 Runtime is unavailable.");
          return S_OK;
        }
        env->AddRef();
        session->env = env;

        auto* ctrl_cb = MakeCallback<
            ICoreWebView2CreateCoreWebView2ControllerCompletedHandler, HRESULT,
            ICoreWebView2Controller*>(
            [session](HRESULT ctrl_hr,
                      ICoreWebView2Controller* controller) -> HRESULT {
              if (session->finished || session->finish_queued) {
                if (controller != nullptr) {
                  if (!session->finished && session->controller == nullptr) {
                    // `CompleteFinishNow()` is already queued and will close it
                    // once this COM callback unwinds.
                    controller->AddRef();
                    session->controller = controller;
                  } else {
                    ScheduleDeferredControllerClose(controller);
                  }
                }
                return S_OK;
              }
              if (FAILED(ctrl_hr) || controller == nullptr ||
                  session->popup_hwnd == nullptr) {
                session->ScheduleError(
                    "webview2_unavailable",
                    "Could not create WebView2 sign-in controller.");
                return S_OK;
              }
              controller->AddRef();
              session->controller = controller;
              session->ResizeController();
              controller->put_IsVisible(TRUE);

              ICoreWebView2* wv = nullptr;
              if (FAILED(controller->get_CoreWebView2(&wv)) || wv == nullptr) {
                session->ScheduleError("webview2_unavailable",
                                       "Could not access WebView2 view.");
                return S_OK;
              }
              session->webview = wv;

              ICoreWebView2_2* wv2 = nullptr;
              if (SUCCEEDED(wv->QueryInterface(IID_PPV_ARGS(&wv2))) &&
                  wv2 != nullptr) {
                session->webview2 = wv2;
              }

              ICoreWebView2Settings* settings = nullptr;
              if (SUCCEEDED(wv->get_Settings(&settings)) &&
                  settings != nullptr) {
                settings->put_AreDefaultContextMenusEnabled(FALSE);
                settings->put_AreDevToolsEnabled(FALSE);
                settings->put_IsStatusBarEnabled(FALSE);
                settings->Release();
              }

              // Block non-HTTPS navigations. Subframes also permit about:blank
              // because Google 2FA / YouTube Music session-sync uses hidden
              // about:blank iframes during post-login redirects.
              auto make_nav_guard = [](bool allow_about_blank) {
                return MakeCallback<ICoreWebView2NavigationStartingEventHandler,
                                    ICoreWebView2*,
                                    ICoreWebView2NavigationStartingEventArgs*>(
                    [allow_about_blank](
                        ICoreWebView2* /*sender*/,
                        ICoreWebView2NavigationStartingEventArgs* args)
                        -> HRESULT {
                      if (args == nullptr) {
                        return S_OK;
                      }
                      LPWSTR raw_uri = nullptr;
                      if (SUCCEEDED(args->get_Uri(&raw_uri)) &&
                          raw_uri != nullptr) {
                        const bool allowed =
                            IsHttpsUrl(raw_uri) ||
                            (allow_about_blank && IsAboutBlankUrl(raw_uri));
                        if (!allowed) {
                          args->put_Cancel(TRUE);
                        }
                        ::CoTaskMemFree(raw_uri);
                      }
                      return S_OK;
                    });
              };

              if (auto* nav_start_cb = make_nav_guard(false)) {
                if (SUCCEEDED(wv->add_NavigationStarting(
                        nav_start_cb, &session->nav_starting_token))) {
                  session->has_nav_starting = true;
                }
                nav_start_cb->Release();
              }

              if (auto* frame_nav_cb = make_nav_guard(true)) {
                if (SUCCEEDED(wv->add_FrameNavigationStarting(
                        frame_nav_cb, &session->frame_nav_starting_token))) {
                  session->has_frame_nav_starting = true;
                }
                frame_nav_cb->Release();
              }

              // Keep HTTPS popups (`target="_blank"` / `window.open`) inside
              // this view and block non-HTTPS popup escapes.
              auto* new_win_cb = MakeCallback<
                  ICoreWebView2NewWindowRequestedEventHandler, ICoreWebView2*,
                  ICoreWebView2NewWindowRequestedEventArgs*>(
                  [](ICoreWebView2* sender,
                     ICoreWebView2NewWindowRequestedEventArgs* args)
                      -> HRESULT {
                    if (args == nullptr) {
                      return S_OK;
                    }
                    args->put_Handled(TRUE);
                    LPWSTR raw_uri = nullptr;
                    if (SUCCEEDED(args->get_Uri(&raw_uri)) &&
                        raw_uri != nullptr) {
                      if (sender != nullptr && IsHttpsUrl(raw_uri)) {
                        sender->Navigate(raw_uri);
                      }
                      ::CoTaskMemFree(raw_uri);
                    }
                    return S_OK;
                  });
              if (new_win_cb != nullptr) {
                if (SUCCEEDED(wv->add_NewWindowRequested(
                        new_win_cb, &session->new_window_token))) {
                  session->has_new_window = true;
                }
                new_win_cb->Release();
              }

              auto* nav_done_cb = MakeCallback<
                  ICoreWebView2NavigationCompletedEventHandler, ICoreWebView2*,
                  ICoreWebView2NavigationCompletedEventArgs*>(
                  [session](
                      ICoreWebView2* /*sender*/,
                      ICoreWebView2NavigationCompletedEventArgs* /*args*/)
                      -> HRESULT {
                    session->MaybeCaptureForCurrentUrl();
                    return S_OK;
                  });
              if (nav_done_cb != nullptr) {
                if (SUCCEEDED(wv->add_NavigationCompleted(
                        nav_done_cb, &session->nav_completed_token))) {
                  session->has_nav_completed = true;
                }
                nav_done_cb->Release();
              }

              auto* history_cb = MakeCallback<
                  ICoreWebView2HistoryChangedEventHandler, ICoreWebView2*,
                  IUnknown*>(
                  [session](ICoreWebView2* /*sender*/,
                            IUnknown* /*args*/) -> HRESULT {
                    session->MaybeCaptureForCurrentUrl();
                    return S_OK;
                  });
              if (history_cb != nullptr) {
                if (SUCCEEDED(wv->add_HistoryChanged(
                        history_cb, &session->history_changed_token))) {
                  session->has_history_changed = true;
                }
                history_cb->Release();
              }

              wv->Navigate(kStartUrl);
              return S_OK;
            });

        if (ctrl_cb == nullptr) {
          session->ScheduleError("webview2_unavailable",
                                 "Out of memory initializing WebView2.");
          return S_OK;
        }
        const HRESULT create_hr =
            env->CreateCoreWebView2Controller(session->popup_hwnd, ctrl_cb);
        ctrl_cb->Release();
        if (FAILED(create_hr)) {
          session->ScheduleError("webview2_unavailable",
                                 "CreateCoreWebView2Controller failed.");
        }
        return S_OK;
      });

  if (env_cb == nullptr) {
    session->FinishErrorNow("webview2_unavailable",
                            "Out of memory initializing WebView2.");
    return;
  }
  const HRESULT hr = ::CreateCoreWebView2EnvironmentWithOptions(
      nullptr, session->user_data_dir.c_str(), nullptr, env_cb);
  env_cb->Release();
  if (FAILED(hr)) {
    session->FinishErrorNow(
        "webview2_unavailable",
        "Microsoft Edge WebView2 Runtime is not installed.");
  }
#endif
}
