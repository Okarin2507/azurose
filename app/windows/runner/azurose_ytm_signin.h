#ifndef RUNNER_AZUROSE_YTM_SIGNIN_H_
#define RUNNER_AZUROSE_YTM_SIGNIN_H_

#include <windows.h>

#include <flutter/encodable_value.h>
#include <flutter/method_result.h>

#include <memory>
#include <string>

// Hosts an isolated, owned Win32 WebView2 popup window for YouTube Music
// Google sign-in (D-34 / WP8.7).
//
// Security & privacy invariants (mirroring Android `YtmSignInActivity`):
// - Uses an ephemeral per-session `%TEMP%` WebView2 user-data directory that
//   is wiped on completion or cancellation.
// - Restricts navigation to `https://` URLs so SSO/2FA stays in-app and
//   custom schemes (`file:`, `ms-edge:`, `javascript:`) are blocked.
// - Auto-captures cookies once navigation reaches `music.youtube.com` /
//   `www.youtube.com` / `m.youtube.com` and `SAPISID`, `__Secure-3PAPISID`, or
//   `__Secure-1PAPISID` is present, deletes all cookies from the session,
//   closes the window, and returns the raw Cookie header via `MethodResult`
//   (never logged or shown).
class AzuroseYtmSignIn {
 public:
  explicit AzuroseYtmSignIn(HWND owner_hwnd);
  ~AzuroseYtmSignIn();

  AzuroseYtmSignIn(const AzuroseYtmSignIn&) = delete;
  AzuroseYtmSignIn& operator=(const AzuroseYtmSignIn&) = delete;

  // Starts a sign-in flow. If one is already open, raises it and completes the
  // duplicate call with `null`.
  void Start(
      std::unique_ptr<flutter::MethodResult<flutter::EncodableValue>> result);

  // Cancels any active sign-in window immediately (called on main window close).
  void Cancel();

 private:
  struct Session;
  HWND owner_hwnd_ = nullptr;
  std::shared_ptr<Session> active_session_;
};

#endif  // RUNNER_AZUROSE_YTM_SIGNIN_H_
