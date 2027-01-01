#ifndef RUNNER_AZUROSE_VIDEO_TEXTURE_H_
#define RUNNER_AZUROSE_VIDEO_TEXTURE_H_

#include <windows.h>

#include <flutter/encodable_value.h>
#include <flutter/flutter_engine.h>
#include <flutter/method_channel.h>
#include <flutter_plugin_registrar.h>
#include <flutter_texture_registrar.h>

#include <cstdint>
#include <memory>

// Custom Win32 message posted from the Rust mpv frame-ready callback onto the
// main UI thread so MarkTextureFrameAvailable and frameMetrics stay on the
// Flutter platform thread.
constexpr UINT kWmAzuroseVideoFrame = WM_APP + 2;
constexpr UINT_PTR kAzuroseVideoRetryTimerId = 0xA205;

// Owns the `dev.okarin.azurose/video` MethodChannel and the Flutter Windows
// `PixelBufferTexture` fed by `azurose_bridge.dll`'s `azurose_video_*` C ABI.
// Nothing is allocated, registered, or polled while detached.
class AzuroseVideoSession {
 public:
  struct TextureState;

  AzuroseVideoSession(HWND hwnd, flutter::FlutterEngine* engine);
  ~AzuroseVideoSession();

  AzuroseVideoSession(const AzuroseVideoSession&) = delete;
  AzuroseVideoSession& operator=(const AzuroseVideoSession&) = delete;

  // Handles `kWmAzuroseVideoFrame` and `WM_TIMER` (`kAzuroseVideoRetryTimerId`).
  // Returns true if the message was consumed.
  bool HandleMessage(UINT message, WPARAM wparam);

  // Suspends or resumes frame delivery when the window hides or shows.
  void SetSuspended(bool suspended);

 private:
  void HandleMethodCall(
      const flutter::MethodCall<flutter::EncodableValue>& call,
      std::unique_ptr<flutter::MethodResult<flutter::EncodableValue>> result);
  void Attach(
      std::unique_ptr<flutter::MethodResult<flutter::EncodableValue>> result);
  void DropTexture();
  void StartFrameDelivery();
  void StopFrameDelivery(bool clear_callback);
  void StopRetryTimer();
  void ScheduleRetry(bool retry_fast, bool retry_crop);
  void PumpFramePush();
  void PumpFrameRetry();
  void PumpFrameStep(bool* out_retry_fast, bool* out_retry_crop);
  void EmitFrameMetrics(bool has_frame,
                        double aspect,
                        uint32_t width,
                        uint32_t height);

  HWND hwnd_ = nullptr;
  FlutterDesktopTextureRegistrarRef registrar_ = nullptr;
  std::unique_ptr<flutter::MethodChannel<flutter::EncodableValue>> channel_;
  std::shared_ptr<TextureState> texture_state_;
  // Heap-allocated shared_ptr handle passed as Flutter's texture `user_data`
  // and deleted in `OnTextureUnregistered` once Flutter finishes unregistering.
  std::shared_ptr<TextureState>* texture_user_data_ = nullptr;
  int64_t texture_id_ = -1;

  bool suspended_ = false;
  bool retry_timer_active_ = false;
  bool retry_timer_fast_ = false;
  uint64_t last_generation_ = 0;
  bool metrics_initialized_ = false;
  bool reported_has_frame_ = false;
  double reported_aspect_ = 0.0;
  uint8_t crop_retry_count_ = 0;
};

#endif  // RUNNER_AZUROSE_VIDEO_TEXTURE_H_
