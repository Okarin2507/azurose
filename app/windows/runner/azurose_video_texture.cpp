#include "azurose_video_texture.h"

#include <flutter/standard_method_codec.h>

#include <atomic>
#include <cmath>
#include <cstdint>
#include <memory>
#include <mutex>
#include <new>
#include <string>
#include <utility>
#include <vector>

#include "azurose_preinit.h"

namespace {

constexpr const char kVideoChannelName[] = "dev.okarin.azurose/video";
constexpr UINT kFramePumpMs = 8;
constexpr UINT kCropRetryMs = 100;
constexpr uint8_t kMaxCropRetries = 12;
constexpr double kAspectChangeEpsilon = 0.015;
// Hard cap on a single RGBA frame allocation (matches Linux runner).
constexpr size_t kMaxFrameBytes = size_t{512} * 1024 * 1024;
constexpr size_t kMaxPooledBuffers = 2;

using GenerationFn = uint64_t(__cdecl*)();
using AspectFn = float(__cdecl*)();
using CopyRgbaFn =
    int32_t(__cdecl*)(uint8_t*, size_t, uint32_t*, uint32_t*, uint64_t*);
using SetSurfaceSizeFn = void(__cdecl*)(uint32_t, uint32_t);
using SetFrameCallbackFn = void(__cdecl*)(void(__cdecl*)());

struct VideoApi {
  GenerationFn generation = nullptr;
  AspectFn aspect = nullptr;
  CopyRgbaFn copy_rgba = nullptr;
  SetSurfaceSizeFn set_surface_size = nullptr;
  SetFrameCallbackFn set_frame_callback = nullptr;

  VideoApi() {
    HMODULE mod = azurose::detail::LoadBridgeModule();
    if (!mod) {
      return;
    }
    generation = reinterpret_cast<GenerationFn>(
        ::GetProcAddress(mod, "azurose_video_generation"));
    aspect = reinterpret_cast<AspectFn>(
        ::GetProcAddress(mod, "azurose_video_aspect"));
    copy_rgba = reinterpret_cast<CopyRgbaFn>(
        ::GetProcAddress(mod, "azurose_video_copy_rgba"));
    set_surface_size = reinterpret_cast<SetSurfaceSizeFn>(
        ::GetProcAddress(mod, "azurose_video_set_surface_size"));
    set_frame_callback = reinterpret_cast<SetFrameCallbackFn>(
        ::GetProcAddress(mod, "azurose_video_set_frame_callback"));
  }
};

VideoApi& GetVideoApi() {
  static VideoApi api;
  return api;
}

bool ReadDimensionArg(const flutter::EncodableMap& map,
                      const char* key,
                      int64_t* out) {
  auto it = map.find(flutter::EncodableValue(key));
  if (it == map.end()) {
    return false;
  }
  if (const auto* val = std::get_if<int32_t>(&it->second)) {
    *out = static_cast<int64_t>(*val);
    return true;
  }
  if (const auto* val = std::get_if<int64_t>(&it->second)) {
    *out = *val;
    return true;
  }
  if (const auto* val = std::get_if<double>(&it->second)) {
    if (!std::isfinite(*val) || *val < 0.0 || *val > 16384.0) {
      return false;
    }
    *out = static_cast<int64_t>(*val);
    return true;
  }
  return false;
}

// Non-throwing byte buffer safe under `_HAS_EXCEPTIONS=0`: falls back cleanly
// on OOM instead of aborting.
struct PixelBuffer {
  std::unique_ptr<uint8_t[]> data;
  size_t capacity = 0;

  bool EnsureCapacity(size_t required) {
    if (required == 0 || required > kMaxFrameBytes) {
      return false;
    }
    if (capacity >= required && data) {
      return true;
    }
    uint8_t* raw = new (std::nothrow) uint8_t[required];
    if (raw == nullptr) {
      return false;
    }
    data.reset(raw);
    capacity = required;
    return true;
  }
};

// Process-global dispatch slot for the C frame-ready callback invoked from the
// Rust mpv worker thread. Protected by `g_dispatch_mutex` so teardown can
// atomically clear `g_active_hwnd` before `DestroyWindow`.
std::mutex g_dispatch_mutex;
HWND g_active_hwnd = nullptr;
bool g_pump_posted = false;

void __cdecl OnRustFrameReady() {
  HWND target = nullptr;
  {
    std::lock_guard<std::mutex> lock(g_dispatch_mutex);
    if (g_active_hwnd != nullptr && !g_pump_posted) {
      g_pump_posted = true;
      target = g_active_hwnd;
    }
  }
  if (target != nullptr) {
    if (!::PostMessageW(target, kWmAzuroseVideoFrame, 0, 0)) {
      std::lock_guard<std::mutex> lock(g_dispatch_mutex);
      if (g_active_hwnd == target) {
        g_pump_posted = false;
      }
    }
  }
}

// 1x1 transparent RGBA fallback pixel returned while waiting for the first
// decoded frame; static lifetime so `release_callback` stays null.
const uint8_t kEmptyPixel[4] = {0, 0, 0, 0};
const FlutterDesktopPixelBuffer kEmptyBuffer = {
    kEmptyPixel,  // buffer
    1,            // width
    1,            // height
    nullptr,      // release_callback
    nullptr       // release_context
};

}  // namespace

struct AzuroseVideoSession::TextureState
    : public std::enable_shared_from_this<AzuroseVideoSession::TextureState> {
  std::mutex mutex;
  std::vector<PixelBuffer> free_buffers;
  std::atomic<bool> active{true};
  // Packed `(uint64_t{width} << 32) | height` so raster/UI threads never read a
  // torn dimension pair.
  std::atomic<uint64_t> last_size{0};

  void Deactivate() {
    active.store(false, std::memory_order_release);
    last_size.store(0, std::memory_order_release);
    std::lock_guard<std::mutex> lock(mutex);
    free_buffers.clear();
    free_buffers.shrink_to_fit();
  }

  PixelBuffer AcquireBuffer() {
    std::lock_guard<std::mutex> lock(mutex);
    if (!free_buffers.empty()) {
      PixelBuffer buf = std::move(free_buffers.back());
      free_buffers.pop_back();
      return buf;
    }
    return {};
  }

  void RecycleBuffer(PixelBuffer&& buf) {
    if (!buf.data || !active.load(std::memory_order_acquire)) {
      return;
    }
    std::lock_guard<std::mutex> lock(mutex);
    if (active.load(std::memory_order_acquire) &&
        free_buffers.size() < kMaxPooledBuffers &&
        buf.capacity <= kMaxFrameBytes) {
      free_buffers.push_back(std::move(buf));
    }
  }
};

namespace {

struct FrameLease {
  std::shared_ptr<AzuroseVideoSession::TextureState> state;
  PixelBuffer pixels;
  FlutterDesktopPixelBuffer descriptor{};
};

void ReleaseFrameLease(void* context) {
  auto* lease = static_cast<FrameLease*>(context);
  if (lease == nullptr) {
    return;
  }
  if (lease->state) {
    lease->state->RecycleBuffer(std::move(lease->pixels));
  }
  delete lease;
}

const FlutterDesktopPixelBuffer* CopyPixelBufferCallback(size_t /*req_width*/,
                                                         size_t /*req_height*/,
                                                         void* user_data) {
  auto* holder =
      static_cast<std::shared_ptr<AzuroseVideoSession::TextureState>*>(
          user_data);
  if (holder == nullptr || !(*holder)) {
    return &kEmptyBuffer;
  }
  const std::shared_ptr<AzuroseVideoSession::TextureState>& state = *holder;
  if (!state->active.load(std::memory_order_acquire)) {
    return &kEmptyBuffer;
  }
  VideoApi& api = GetVideoApi();
  if (api.copy_rgba == nullptr) {
    return &kEmptyBuffer;
  }

  PixelBuffer pixels = state->AcquireBuffer();
  for (int attempt = 0; attempt < 2; ++attempt) {
    uint32_t frame_width = 0;
    uint32_t frame_height = 0;
    uint64_t generation = 0;
    uint8_t* dst = pixels.data ? pixels.data.get() : nullptr;
    const int32_t res = api.copy_rgba(dst, pixels.capacity, &frame_width,
                                      &frame_height, &generation);
    if (res > 0 && frame_width > 0 && frame_height > 0 && pixels.data &&
        static_cast<size_t>(res) <= pixels.capacity) {
      const uint64_t packed =
          (static_cast<uint64_t>(frame_width) << 32) | frame_height;
      state->last_size.store(packed, std::memory_order_release);

      auto* lease = new (std::nothrow) FrameLease();
      if (lease == nullptr) {
        state->RecycleBuffer(std::move(pixels));
        return &kEmptyBuffer;
      }
      lease->state = state;
      lease->pixels = std::move(pixels);
      lease->descriptor.buffer = lease->pixels.data.get();
      lease->descriptor.width = frame_width;
      lease->descriptor.height = frame_height;
      lease->descriptor.release_callback = ReleaseFrameLease;
      lease->descriptor.release_context = lease;
      return &lease->descriptor;
    }
    if (res < -1) {
      const int64_t signed_required = -static_cast<int64_t>(res);
      if (signed_required <= 0 ||
          !pixels.EnsureCapacity(static_cast<size_t>(signed_required))) {
        break;
      }
      continue;
    }
    break;
  }
  state->RecycleBuffer(std::move(pixels));
  return &kEmptyBuffer;
}

void OnTextureUnregistered(void* user_data) {
  delete static_cast<std::shared_ptr<AzuroseVideoSession::TextureState>*>(
      user_data);
}

}  // namespace

AzuroseVideoSession::AzuroseVideoSession(HWND hwnd,
                                         flutter::FlutterEngine* engine)
    : hwnd_(hwnd) {
  if (engine == nullptr) {
    return;
  }
  FlutterDesktopPluginRegistrarRef plugin_registrar =
      engine->GetRegistrarForPlugin("AzuroseVideoTexture");
  if (plugin_registrar != nullptr) {
    registrar_ = FlutterDesktopRegistrarGetTextureRegistrar(plugin_registrar);
  }
  channel_ = std::make_unique<flutter::MethodChannel<flutter::EncodableValue>>(
      engine->messenger(), kVideoChannelName,
      &flutter::StandardMethodCodec::GetInstance());
  channel_->SetMethodCallHandler(
      [this](const flutter::MethodCall<flutter::EncodableValue>& call,
             std::unique_ptr<flutter::MethodResult<flutter::EncodableValue>>
                 result) { HandleMethodCall(call, std::move(result)); });
}

AzuroseVideoSession::~AzuroseVideoSession() {
  if (channel_) {
    channel_->SetMethodCallHandler(nullptr);
  }
  DropTexture();
  channel_.reset();
}

void AzuroseVideoSession::SetSuspended(bool suspended) {
  if (suspended_ == suspended) {
    return;
  }
  suspended_ = suspended;
  if (suspended_) {
    StopFrameDelivery(true);
  } else {
    StartFrameDelivery();
  }
}

bool AzuroseVideoSession::HandleMessage(UINT message, WPARAM wparam) {
  if (message == kWmAzuroseVideoFrame) {
    PumpFramePush();
    return true;
  }
  if (message == WM_TIMER && wparam == kAzuroseVideoRetryTimerId) {
    PumpFrameRetry();
    return true;
  }
  return false;
}

void AzuroseVideoSession::HandleMethodCall(
    const flutter::MethodCall<flutter::EncodableValue>& call,
    std::unique_ptr<flutter::MethodResult<flutter::EncodableValue>> result) {
  const std::string& method = call.method_name();
  if (method == "attach") {
    Attach(std::move(result));
    return;
  }
  if (method == "setSize") {
    if (const auto* args =
            std::get_if<flutter::EncodableMap>(call.arguments())) {
      int64_t width = 0;
      int64_t height = 0;
      if (ReadDimensionArg(*args, "width", &width) &&
          ReadDimensionArg(*args, "height", &height) && width > 0 &&
          height > 0 && width <= 16384 && height <= 16384) {
        VideoApi& api = GetVideoApi();
        if (api.set_surface_size != nullptr) {
          api.set_surface_size(static_cast<uint32_t>(width),
                               static_cast<uint32_t>(height));
        }
      }
    }
    result->Success();
    return;
  }
  if (method == "detach") {
    DropTexture();
    result->Success();
    return;
  }
  result->NotImplemented();
}

void AzuroseVideoSession::Attach(
    std::unique_ptr<flutter::MethodResult<flutter::EncodableValue>> result) {
  if (registrar_ == nullptr) {
    result->Error("Unavailable", "texture registrar is unavailable");
    return;
  }
  if (texture_id_ >= 0 && texture_state_) {
    result->Success(flutter::EncodableValue(texture_id_));
    return;
  }

  auto state = std::make_shared<TextureState>();
  auto* user_data = new (std::nothrow) std::shared_ptr<TextureState>(state);
  if (user_data == nullptr) {
    state->Deactivate();
    result->Error("Failed", "out of memory registering video texture");
    return;
  }

  FlutterDesktopTextureInfo info{};
  info.type = kFlutterDesktopPixelBufferTexture;
  info.pixel_buffer_config.callback = CopyPixelBufferCallback;
  info.pixel_buffer_config.user_data = user_data;

  const int64_t id =
      FlutterDesktopTextureRegistrarRegisterExternalTexture(registrar_, &info);
  if (id < 0) {
    state->Deactivate();
    delete user_data;
    result->Error("Failed", "could not register video texture");
    return;
  }

  texture_state_ = std::move(state);
  texture_user_data_ = user_data;
  texture_id_ = id;
  last_generation_ = 0;
  metrics_initialized_ = false;
  reported_has_frame_ = false;
  reported_aspect_ = 0.0;

  StopFrameDelivery(false);
  StartFrameDelivery();
  result->Success(flutter::EncodableValue(texture_id_));
}

void AzuroseVideoSession::DropTexture() {
  StopFrameDelivery(true);
  last_generation_ = 0;
  metrics_initialized_ = false;
  reported_has_frame_ = false;
  reported_aspect_ = 0.0;

  if (texture_state_) {
    texture_state_->Deactivate();
  }
  if (texture_id_ >= 0 && registrar_ != nullptr) {
    const int64_t id = texture_id_;
    auto* user_data = texture_user_data_;
    texture_id_ = -1;
    texture_user_data_ = nullptr;
    FlutterDesktopTextureRegistrarUnregisterExternalTexture(
        registrar_, id, OnTextureUnregistered, user_data);
  } else {
    delete texture_user_data_;
    texture_user_data_ = nullptr;
    texture_id_ = -1;
  }
  texture_state_.reset();

  VideoApi& api = GetVideoApi();
  if (api.set_surface_size != nullptr) {
    api.set_surface_size(0, 0);
  }
}

void AzuroseVideoSession::StopRetryTimer() {
  if (retry_timer_active_ && hwnd_ != nullptr) {
    ::KillTimer(hwnd_, kAzuroseVideoRetryTimerId);
  }
  retry_timer_active_ = false;
  retry_timer_fast_ = false;
}

void AzuroseVideoSession::ScheduleRetry(bool retry_fast, bool retry_crop) {
  if ((!retry_fast && !retry_crop) || hwnd_ == nullptr) {
    return;
  }
  if (retry_timer_active_) {
    if (retry_fast && !retry_timer_fast_) {
      StopRetryTimer();
    } else {
      return;
    }
  }
  if (retry_fast) {
    retry_timer_fast_ = true;
    retry_timer_active_ =
        ::SetTimer(hwnd_, kAzuroseVideoRetryTimerId, kFramePumpMs, nullptr) != 0;
  } else if (retry_crop) {
    crop_retry_count_++;
    retry_timer_fast_ = false;
    retry_timer_active_ =
        ::SetTimer(hwnd_, kAzuroseVideoRetryTimerId, kCropRetryMs, nullptr) != 0;
  }
}

void AzuroseVideoSession::StartFrameDelivery() {
  if (texture_id_ < 0 || !texture_state_ || suspended_) {
    return;
  }
  crop_retry_count_ = 0;
  VideoApi& api = GetVideoApi();
  if (api.set_frame_callback != nullptr) {
    StopRetryTimer();
    {
      std::lock_guard<std::mutex> lock(g_dispatch_mutex);
      g_active_hwnd = hwnd_;
      g_pump_posted = false;
    }
    api.set_frame_callback(OnRustFrameReady);
    bool retry_fast = false;
    bool retry_crop = false;
    PumpFrameStep(&retry_fast, &retry_crop);
    ScheduleRetry(retry_fast, retry_crop);
    return;
  }
  // Fallback polling timer if an older bridge DLL lacks the push callback.
  ScheduleRetry(true, false);
}

void AzuroseVideoSession::StopFrameDelivery(bool clear_callback) {
  StopRetryTimer();
  bool was_active = false;
  {
    std::lock_guard<std::mutex> lock(g_dispatch_mutex);
    if (g_active_hwnd == hwnd_) {
      was_active = true;
      g_active_hwnd = nullptr;
      g_pump_posted = false;
    }
  }
  if (clear_callback && was_active) {
    VideoApi& api = GetVideoApi();
    if (api.set_frame_callback != nullptr) {
      api.set_frame_callback(nullptr);
    }
  }
}

void AzuroseVideoSession::PumpFramePush() {
  {
    std::lock_guard<std::mutex> lock(g_dispatch_mutex);
    if (g_active_hwnd == hwnd_) {
      g_pump_posted = false;
    }
  }
  if (texture_id_ < 0 || !texture_state_ || suspended_) {
    return;
  }
  if (!retry_timer_active_) {
    crop_retry_count_ = 0;
  }
  bool retry_fast = false;
  bool retry_crop = false;
  PumpFrameStep(&retry_fast, &retry_crop);
  ScheduleRetry(retry_fast, retry_crop);
}

void AzuroseVideoSession::PumpFrameRetry() {
  StopRetryTimer();
  if (texture_id_ < 0 || !texture_state_ || suspended_) {
    return;
  }
  VideoApi& api = GetVideoApi();
  bool retry_fast = false;
  bool retry_crop = false;
  PumpFrameStep(&retry_fast, &retry_crop);
  if (api.set_frame_callback == nullptr) {
    // Fallback timer mode: keep pumping while attached.
    retry_fast = true;
  }
  ScheduleRetry(retry_fast, retry_crop);
}

void AzuroseVideoSession::PumpFrameStep(bool* out_retry_fast,
                                        bool* out_retry_crop) {
  if (texture_id_ < 0 || !texture_state_) {
    return;
  }
  VideoApi& api = GetVideoApi();
  if (api.generation == nullptr) {
    return;
  }
  const uint64_t generation = api.generation();
  if (generation == 0) {
    last_generation_ = 0;
    texture_state_->last_size.store(0, std::memory_order_release);
    EmitFrameMetrics(false, 0.0, 0, 0);
    if (out_retry_crop != nullptr && crop_retry_count_ < kMaxCropRetries) {
      *out_retry_crop = true;
    }
    return;
  }

  crop_retry_count_ = 0;
  const bool new_generation = generation != last_generation_;
  if (new_generation && registrar_ != nullptr) {
    if (FlutterDesktopTextureRegistrarMarkExternalTextureFrameAvailable(
            registrar_, texture_id_)) {
      last_generation_ = generation;
    } else if (out_retry_fast != nullptr) {
      *out_retry_fast = true;
    }
  }

  const uint64_t packed =
      texture_state_->last_size.load(std::memory_order_acquire);
  const uint32_t frame_width = static_cast<uint32_t>(packed >> 32);
  const uint32_t frame_height = static_cast<uint32_t>(packed & 0xFFFFFFFFu);
  if (frame_width > 0 && frame_height > 0 &&
      (new_generation || !metrics_initialized_ || !reported_has_frame_)) {
    double aspect =
        api.aspect != nullptr ? static_cast<double>(api.aspect()) : 0.0;
    if (!(std::isfinite(aspect) && aspect > 0.0)) {
      aspect = reported_aspect_ > 0.0
                   ? reported_aspect_
                   : static_cast<double>(frame_width) /
                         static_cast<double>(frame_height);
    }
    EmitFrameMetrics(true, aspect, frame_width, frame_height);
  }
}

void AzuroseVideoSession::EmitFrameMetrics(bool has_frame,
                                           double aspect,
                                           uint32_t width,
                                           uint32_t height) {
  if (!channel_) {
    return;
  }
  const double clean_aspect =
      (has_frame && std::isfinite(aspect) && aspect > 0.0) ? aspect : 0.0;
  if (metrics_initialized_ && reported_has_frame_ == has_frame) {
    if (!has_frame) {
      return;
    }
    if (clean_aspect <= 0.0 ||
        (reported_aspect_ > 0.0 &&
         std::fabs(clean_aspect - reported_aspect_) <= kAspectChangeEpsilon)) {
      return;
    }
  }

  metrics_initialized_ = true;
  reported_has_frame_ = has_frame;
  reported_aspect_ = clean_aspect;

  flutter::EncodableMap args;
  args[flutter::EncodableValue("hasFrame")] = flutter::EncodableValue(has_frame);
  args[flutter::EncodableValue("aspect")] =
      flutter::EncodableValue(clean_aspect);
  args[flutter::EncodableValue("width")] =
      flutter::EncodableValue(static_cast<int64_t>(has_frame ? width : 0));
  args[flutter::EncodableValue("height")] =
      flutter::EncodableValue(static_cast<int64_t>(has_frame ? height : 0));
  channel_->InvokeMethod(
      "frameMetrics",
      std::make_unique<flutter::EncodableValue>(std::move(args)));
}
