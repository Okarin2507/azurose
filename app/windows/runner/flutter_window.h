#ifndef RUNNER_FLUTTER_WINDOW_H_
#define RUNNER_FLUTTER_WINDOW_H_

#include <flutter/dart_project.h>
#include <flutter/encodable_value.h>
#include <flutter/flutter_view_controller.h>
#include <flutter/method_channel.h>

#include <memory>

#include "azurose_video_texture.h"
#include "azurose_ytm_signin.h"
#include "win32_window.h"

// Hosts the Flutter view and the native `azurose/window`,
// `dev.okarin.azurose/video`, and `dev.okarin.azurose/platform` MethodChannels.
class FlutterWindow : public Win32Window {
 public:
  explicit FlutterWindow(const flutter::DartProject& project);
  virtual ~FlutterWindow();

 protected:
  bool OnCreate() override;
  void OnDestroy() override;
  LRESULT MessageHandler(HWND window,
                         UINT const message,
                         WPARAM const wparam,
                         LPARAM const lparam) noexcept override;

 private:
  void SetupWindowChannel();
  void SetupPlatformChannel();
  void HandleWindowMethodCall(
      const flutter::MethodCall<flutter::EncodableValue>& call,
      std::unique_ptr<flutter::MethodResult<flutter::EncodableValue>> result);
  void HandlePlatformMethodCall(
      const flutter::MethodCall<flutter::EncodableValue>& call,
      std::unique_ptr<flutter::MethodResult<flutter::EncodableValue>> result);
  void NotifyWindowState(bool maximized);
  void NotifyWindowVisibility(bool visible);
  bool EnterMiniMode(int width, int height, bool has_pos, int x, int y);
  flutter::EncodableMap ExitMiniMode();

  flutter::DartProject project_;
  std::unique_ptr<flutter::FlutterViewController> flutter_controller_;
  std::unique_ptr<flutter::MethodChannel<flutter::EncodableValue>>
      window_channel_;
  std::unique_ptr<flutter::MethodChannel<flutter::EncodableValue>>
      platform_channel_;
  std::unique_ptr<AzuroseVideoSession> video_session_;
  std::unique_ptr<AzuroseYtmSignIn> ytm_sign_in_;

  bool last_maximized_ = false;
  bool last_visible_ = false;
  bool in_mini_transition_ = false;
  WINDOWPLACEMENT saved_placement_{};
  bool has_saved_placement_ = false;
  bool saved_maximized_ = false;
};

#endif  // RUNNER_FLUTTER_WINDOW_H_
