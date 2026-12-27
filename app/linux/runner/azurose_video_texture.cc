#include "azurose_video_texture.h"

#include <dlfcn.h>
#include <limits.h>
#include <unistd.h>

#include <cmath>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <string>

namespace {

using GenerationFn = uint64_t (*)();
using AspectFn = float (*)();
using CopyRgbaFn = int32_t (*)(uint8_t*, size_t, uint32_t*, uint32_t*, uint64_t*);
using SetSurfaceSizeFn = void (*)(uint32_t, uint32_t);
using SetFrameCallbackFn = void (*)(void (*)());

constexpr uint32_t kFramePumpMs = 8;
constexpr double kAspectChangeEpsilon = 0.015;
// Hard cap on a single RGBA frame allocation (16384x16384 is already far beyond video use).
constexpr size_t kMaxFrameBytes = size_t{512} * 1024 * 1024;

void* open_bridge_library() {
  char exe[PATH_MAX];
  const ssize_t length = readlink("/proc/self/exe", exe, sizeof(exe) - 1);
  if (length > 0) {
    exe[length] = '\0';
    std::string path(exe);
    const std::string::size_type slash = path.find_last_of('/');
    if (slash != std::string::npos) {
      path = path.substr(0, slash) + "/lib/libazurose_bridge.so";
      if (void* handle = dlopen(path.c_str(), RTLD_LAZY | RTLD_LOCAL)) {
        return handle;
      }
    }
  }
  return dlopen("libazurose_bridge.so", RTLD_LAZY | RTLD_LOCAL);
}

struct VideoApi {
  GenerationFn generation = nullptr;
  AspectFn aspect = nullptr;
  CopyRgbaFn copy_rgba = nullptr;
  SetSurfaceSizeFn set_surface_size = nullptr;
  SetFrameCallbackFn set_frame_callback = nullptr;

  VideoApi() {
    void* handle = nullptr;
    const auto resolve = [&handle](const char* name) -> void* {
      void* symbol = dlsym(RTLD_DEFAULT, name);
      if (symbol == nullptr) {
        if (handle == nullptr) {
          handle = open_bridge_library();
        }
        if (handle != nullptr) {
          symbol = dlsym(handle, name);
        }
      }
      return symbol;
    };
    generation = reinterpret_cast<GenerationFn>(resolve("azurose_video_generation"));
    aspect = reinterpret_cast<AspectFn>(resolve("azurose_video_aspect"));
    copy_rgba = reinterpret_cast<CopyRgbaFn>(resolve("azurose_video_copy_rgba"));
    set_surface_size =
        reinterpret_cast<SetSurfaceSizeFn>(resolve("azurose_video_set_surface_size"));
    set_frame_callback =
        reinterpret_cast<SetFrameCallbackFn>(resolve("azurose_video_set_frame_callback"));
  }
};

VideoApi& video_api() {
  // Thread-safe one-time resolution (C++11 static locals); rendering and the main thread may
  // both reach this on the first frame.
  static VideoApi api;
  return api;
}

bool map_int(FlValue* args, const char* key, int64_t* out) {
  if (args == nullptr || fl_value_get_type(args) != FL_VALUE_TYPE_MAP) {
    return false;
  }
  FlValue* value = fl_value_lookup_string(args, key);
  if (value == nullptr) {
    return false;
  }
  const FlValueType type = fl_value_get_type(value);
  if (type == FL_VALUE_TYPE_INT) {
    *out = fl_value_get_int(value);
    return true;
  }
  if (type == FL_VALUE_TYPE_FLOAT) {
    const double value_double = fl_value_get_float(value);
    if (!std::isfinite(value_double) || value_double < 0.0 ||
        value_double > 16384.0) {
      return false;
    }
    *out = static_cast<int64_t>(value_double);
    return true;
  }
  return false;
}

}  // namespace

struct _AzuroseVideoTexture {
  FlPixelBufferTexture parent_instance;
  GMutex mutex;
  uint8_t* pixels;
  size_t capacity;
  // Packed `(uint64_t{width} << 32) | height` so main/raster threads never read a torn pair.
  uint64_t last_size;
  gboolean active;
};

G_DEFINE_TYPE(AzuroseVideoTexture, azurose_video_texture,
              fl_pixel_buffer_texture_get_type())

// Implements FlPixelBufferTexture::copy_pixels (called on Flutter's render thread).
static gboolean azurose_video_texture_copy_pixels(FlPixelBufferTexture* texture,
                                                  const uint8_t** out_buffer,
                                                  uint32_t* width,
                                                  uint32_t* height,
                                                  GError** error) {
  (void)error;
  AzuroseVideoTexture* self = AZUROSE_VIDEO_TEXTURE(texture);
  VideoApi& api = video_api();
  static const uint8_t kEmptyPixel[4] = {0, 0, 0, 0};

  g_mutex_lock(&self->mutex);
  if (self->active && api.copy_rgba != nullptr) {
    // The C-ABI reports `-required` when our buffer is too small; grow once and retry.
    for (int attempt = 0; attempt < 2; ++attempt) {
      uint32_t frame_width = 0;
      uint32_t frame_height = 0;
      uint64_t generation = 0;
      const int32_t result = api.copy_rgba(self->pixels, self->capacity,
                                           &frame_width, &frame_height, &generation);
      if (result > 0 && self->pixels != nullptr &&
          static_cast<size_t>(result) <= self->capacity) {
        const uint64_t packed_size =
            (static_cast<uint64_t>(frame_width) << 32) | frame_height;
        __atomic_store_n(&self->last_size, packed_size, __ATOMIC_RELEASE);
        *out_buffer = self->pixels;
        *width = frame_width;
        *height = frame_height;
        g_mutex_unlock(&self->mutex);
        return TRUE;
      }
      if (result < -1) {
        const int64_t signed_required = -static_cast<int64_t>(result);
        if (signed_required <= 0 ||
            static_cast<uint64_t>(signed_required) > kMaxFrameBytes) {
          break;
        }
        const size_t required = static_cast<size_t>(signed_required);
        uint8_t* resized = static_cast<uint8_t*>(g_realloc(self->pixels, required));
        if (resized == nullptr) {
          break;
        }
        self->pixels = resized;
        self->capacity = required;
        continue;
      }
      break;
    }
  }
  g_mutex_unlock(&self->mutex);

  // No frame yet (or the API is unavailable): a 1x1 transparent pixel keeps Flutter's
  // renderer happy without allocating a full RGBA buffer. The texture is only marked when a
  // new generation exists, so this is a transient frame at worst.
  *out_buffer = kEmptyPixel;
  *width = 1;
  *height = 1;
  return TRUE;
}

static void azurose_video_texture_dispose(GObject* object) {
  AzuroseVideoTexture* self = AZUROSE_VIDEO_TEXTURE(object);
  azurose_video_texture_clear(self);
  G_OBJECT_CLASS(azurose_video_texture_parent_class)->dispose(object);
}

static void azurose_video_texture_finalize(GObject* object) {
  AzuroseVideoTexture* self = AZUROSE_VIDEO_TEXTURE(object);
  // Flutter's registrar releases its final reference only after the raster thread is done
  // reading the buffer returned by copy_pixels; freeing `pixels` here avoids a UAF that
  // freeing it right after unregister would cause.
  g_free(self->pixels);
  self->pixels = nullptr;
  self->capacity = 0;
  g_mutex_clear(&self->mutex);
  G_OBJECT_CLASS(azurose_video_texture_parent_class)->finalize(object);
}

static void azurose_video_texture_class_init(AzuroseVideoTextureClass* klass) {
  G_OBJECT_CLASS(klass)->dispose = azurose_video_texture_dispose;
  G_OBJECT_CLASS(klass)->finalize = azurose_video_texture_finalize;
  FL_PIXEL_BUFFER_TEXTURE_CLASS(klass)->copy_pixels =
      azurose_video_texture_copy_pixels;
}

static void azurose_video_texture_init(AzuroseVideoTexture* self) {
  g_mutex_init(&self->mutex);
  self->pixels = nullptr;
  self->capacity = 0;
  self->last_size = 0;
  self->active = TRUE;
}

AzuroseVideoTexture* azurose_video_texture_new(void) {
  return AZUROSE_VIDEO_TEXTURE(
      g_object_new(azurose_video_texture_get_type(), nullptr));
}

void azurose_video_texture_clear(AzuroseVideoTexture* texture) {
  if (texture == nullptr) {
    return;
  }
  g_mutex_lock(&texture->mutex);
  // Only stop publishing frames here: the pixel buffer may still be read by Flutter's
  // raster thread and is freed in finalize once the registrar drops its reference.
  texture->active = FALSE;
  __atomic_store_n(&texture->last_size, 0, __ATOMIC_RELEASE);
  g_mutex_unlock(&texture->mutex);
}

struct _AzuroseVideoSession {
  FlMethodChannel* channel;
  FlTextureRegistrar* registrar;
  AzuroseVideoTexture* texture;
  guint timer_id;
  gboolean suspended;
  uint64_t last_generation;
  gboolean metrics_initialized;
  gboolean reported_has_frame;
  double reported_aspect;
  uint8_t crop_retry_count;
  gboolean timer_is_fast;
};

namespace {

void emit_frame_metrics(AzuroseVideoSession* self,
                        gboolean has_frame,
                        double aspect,
                        uint32_t width,
                        uint32_t height) {
  if (self->channel == nullptr) {
    return;
  }
  const double clean_aspect =
      (has_frame && std::isfinite(aspect) && aspect > 0.0) ? aspect : 0.0;
  if (self->metrics_initialized && self->reported_has_frame == has_frame) {
    if (!has_frame) {
      return;
    }
    if (clean_aspect <= 0.0 ||
        (self->reported_aspect > 0.0 &&
         std::fabs(clean_aspect - self->reported_aspect) <= kAspectChangeEpsilon)) {
      return;
    }
  }
  self->metrics_initialized = TRUE;
  self->reported_has_frame = has_frame;
  self->reported_aspect = clean_aspect;
  g_autoptr(FlValue) args = fl_value_new_map();
  fl_value_set_string_take(args, "hasFrame", fl_value_new_bool(has_frame));
  fl_value_set_string_take(args, "aspect", fl_value_new_float(clean_aspect));
  fl_value_set_string_take(args, "width",
                           fl_value_new_int(static_cast<int64_t>(has_frame ? width : 0)));
  fl_value_set_string_take(args, "height",
                           fl_value_new_int(static_cast<int64_t>(has_frame ? height : 0)));
  fl_method_channel_invoke_method(self->channel, "frameMetrics", args, nullptr,
                                  nullptr, nullptr);
}

void stop_timer(AzuroseVideoSession* self) {
  if (self->timer_id != 0) {
    g_source_remove(self->timer_id);
    self->timer_id = 0;
  }
}

gboolean pump_frame_step(AzuroseVideoSession* self,
                         bool* out_retry_fast,
                         bool* out_retry_crop);
gboolean pump_frame(gpointer user_data);

constexpr uint32_t kCropRetryMs = 100;
constexpr uint8_t kMaxCropRetries = 12;

GMutex g_session_mutex;
AzuroseVideoSession* g_active_session = nullptr;
bool g_pump_scheduled = false;

gboolean pump_frame_retry(gpointer user_data) {
  AzuroseVideoSession* self = static_cast<AzuroseVideoSession*>(user_data);
  self->timer_id = 0;
  self->timer_is_fast = FALSE;
  if (self->texture == nullptr || self->suspended) {
    return G_SOURCE_REMOVE;
  }
  bool retry_fast = false;
  bool retry_crop = false;
  pump_frame_step(self, &retry_fast, &retry_crop);
  if (retry_fast) {
    self->timer_is_fast = TRUE;
    self->timer_id = g_timeout_add(kFramePumpMs, pump_frame_retry, self);
  } else if (retry_crop) {
    self->crop_retry_count++;
    self->timer_is_fast = FALSE;
    self->timer_id = g_timeout_add(kCropRetryMs, pump_frame_retry, self);
  }
  return G_SOURCE_REMOVE;
}

void schedule_push_retry(AzuroseVideoSession* self,
                         bool retry_fast,
                         bool retry_crop) {
  if (!retry_fast && !retry_crop) {
    return;
  }
  if (self->timer_id != 0) {
    // Allow an 8 ms fast retry (failed mark) to preempt a pending 100 ms crop retry.
    if (retry_fast && !self->timer_is_fast) {
      stop_timer(self);
    } else {
      return;
    }
  }
  if (retry_fast) {
    self->timer_is_fast = TRUE;
    self->timer_id = g_timeout_add(kFramePumpMs, pump_frame_retry, self);
  } else if (retry_crop) {
    self->crop_retry_count++;
    self->timer_is_fast = FALSE;
    self->timer_id = g_timeout_add(kCropRetryMs, pump_frame_retry, self);
  }
}

gboolean pump_frame_push(gpointer /*user_data*/) {
  g_mutex_lock(&g_session_mutex);
  g_pump_scheduled = false;
  AzuroseVideoSession* self = g_active_session;
  g_mutex_unlock(&g_session_mutex);
  if (self != nullptr && self->texture != nullptr) {
    // Each fresh push notification after going idle gets a full crop-settle window
    // so long startup buffering (>1.2 s) never exhausts retries before frame 1 arrives.
    if (self->timer_id == 0) {
      self->crop_retry_count = 0;
    }
    bool retry_fast = false;
    bool retry_crop = false;
    pump_frame_step(self, &retry_fast, &retry_crop);
    schedule_push_retry(self, retry_fast, retry_crop);
  }
  return G_SOURCE_REMOVE;
}

void on_rust_frame_ready() {
  // `g_active_session` is only non-null while attached and unsuspended under `g_session_mutex`,
  // so we never dereference `session->suspended` from non-GTK threads.
  g_mutex_lock(&g_session_mutex);
  const bool schedule = g_active_session != nullptr && !g_pump_scheduled;
  if (schedule) {
    g_pump_scheduled = true;
  }
  g_mutex_unlock(&g_session_mutex);
  if (schedule) {
    g_idle_add_full(G_PRIORITY_HIGH_IDLE, pump_frame_push, nullptr, nullptr);
  }
}

void start_frame_delivery(AzuroseVideoSession* self) {
  if (self->texture == nullptr || self->suspended) {
    return;
  }
  self->crop_retry_count = 0;
  VideoApi& api = video_api();
  if (api.set_frame_callback != nullptr) {
    stop_timer(self);
    g_mutex_lock(&g_session_mutex);
    g_active_session = self;
    g_mutex_unlock(&g_session_mutex);
    api.set_frame_callback(on_rust_frame_ready);
    bool retry_fast = false;
    bool retry_crop = false;
    pump_frame_step(self, &retry_fast, &retry_crop);
    schedule_push_retry(self, retry_fast, retry_crop);
    return;
  }
  if (self->timer_id == 0) {
    self->timer_id = g_timeout_add(kFramePumpMs, pump_frame, self);
  }
}

void stop_frame_delivery(AzuroseVideoSession* self, bool clear_callback) {
  stop_timer(self);
  g_mutex_lock(&g_session_mutex);
  const bool was_active = (g_active_session == self);
  if (was_active) {
    g_active_session = nullptr;
  }
  g_mutex_unlock(&g_session_mutex);
  if (clear_callback && was_active) {
    VideoApi& api = video_api();
    if (api.set_frame_callback != nullptr) {
      api.set_frame_callback(nullptr);
    }
  }
}

void drop_texture(AzuroseVideoSession* self) {
  stop_frame_delivery(self, true);
  self->last_generation = 0;
  self->metrics_initialized = FALSE;
  self->reported_has_frame = FALSE;
  self->reported_aspect = 0.0;
  if (self->texture == nullptr) {
    return;
  }
  // Stop copy_pixels from touching the buffer before unregistering; the GObject finalizer
  // frees `pixels` once Flutter's registrar releases the texture.
  azurose_video_texture_clear(self->texture);
  if (self->registrar != nullptr) {
    fl_texture_registrar_unregister_texture(self->registrar,
                                            FL_TEXTURE(self->texture));
  }
  g_clear_object(&self->texture);
  // Clears the reported surface size so the renderer stops scaling for a detached view.
  VideoApi& api = video_api();
  if (api.set_surface_size != nullptr) {
    api.set_surface_size(0, 0);
  }
}

gboolean pump_frame_step(AzuroseVideoSession* self,
                         bool* out_retry_fast,
                         bool* out_retry_crop) {
  if (self->texture == nullptr) {
    self->timer_id = 0;
    return G_SOURCE_REMOVE;
  }
  VideoApi& api = video_api();
  if (api.generation == nullptr) {
    return G_SOURCE_CONTINUE;
  }
  const uint64_t generation = api.generation();
  if (generation == 0) {
    // Hidden/pending: reset so showing the same frame again marks it once and Dart
    // restores the glass loading placeholder until the next real frame lands.
    self->last_generation = 0;
    __atomic_store_n(&self->texture->last_size, 0, __ATOMIC_RELEASE);
    emit_frame_metrics(self, FALSE, 0.0, 0, 0);
    if (out_retry_crop != nullptr && self->crop_retry_count < kMaxCropRetries) {
      *out_retry_crop = true;
    }
    return G_SOURCE_CONTINUE;
  }
  self->crop_retry_count = 0;
  const bool new_generation = generation != self->last_generation;
  if (new_generation && self->registrar != nullptr) {
    if (fl_texture_registrar_mark_texture_frame_available(
            self->registrar, FL_TEXTURE(self->texture))) {
      self->last_generation = generation;
    } else if (out_retry_fast != nullptr) {
      *out_retry_fast = true;
    }
  }
  const uint64_t packed_size =
      __atomic_load_n(&self->texture->last_size, __ATOMIC_ACQUIRE);
  const uint32_t frame_width = static_cast<uint32_t>(packed_size >> 32);
  const uint32_t frame_height = static_cast<uint32_t>(packed_size & 0xFFFFFFFFu);
  if (frame_width > 0 && frame_height > 0 &&
      (new_generation || !self->metrics_initialized ||
       !self->reported_has_frame)) {
    // Prefer the surface-size-independent source/cropped aspect from VideoFrameSlot::aspect()
    // so Flutter's layout never oscillates against mpv's even-rounded render_size().
    double aspect =
        api.aspect != nullptr ? static_cast<double>(api.aspect()) : 0.0;
    if (!(std::isfinite(aspect) && aspect > 0.0)) {
      aspect = self->reported_aspect > 0.0
                   ? self->reported_aspect
                   : static_cast<double>(frame_width) /
                         static_cast<double>(frame_height);
    }
    emit_frame_metrics(self, TRUE, aspect, frame_width, frame_height);
  }
  return G_SOURCE_CONTINUE;
}

gboolean pump_frame(gpointer user_data) {
  return pump_frame_step(static_cast<AzuroseVideoSession*>(user_data), nullptr,
                         nullptr);
}

void respond_null(FlMethodCall* method_call) {
  g_autoptr(FlValue) result = fl_value_new_null();
  g_autoptr(FlMethodResponse) response =
      FL_METHOD_RESPONSE(fl_method_success_response_new(result));
  g_autoptr(GError) error = nullptr;
  if (!fl_method_call_respond(method_call, response, &error)) {
    g_warning("azurose/video: failed to respond: %s",
              error != nullptr ? error->message : "unknown error");
  }
}

void video_method_call(FlMethodChannel* channel,
                       FlMethodCall* method_call,
                       gpointer user_data) {
  (void)channel;
  AzuroseVideoSession* self = static_cast<AzuroseVideoSession*>(user_data);
  const char* method = fl_method_call_get_name(method_call);
  FlValue* args = fl_method_call_get_args(method_call);

  if (strcmp(method, "attach") == 0) {
    g_autoptr(FlValue) result = nullptr;
    g_autoptr(FlMethodResponse) response = nullptr;
    if (self->registrar == nullptr) {
      response = FL_METHOD_RESPONSE(fl_method_error_response_new(
          "Unavailable", "texture registrar is unavailable", nullptr));
    } else if (self->texture == nullptr) {
      AzuroseVideoTexture* texture = azurose_video_texture_new();
      if (!fl_texture_registrar_register_texture(self->registrar,
                                                 FL_TEXTURE(texture))) {
        g_clear_object(&texture);
        response = FL_METHOD_RESPONSE(fl_method_error_response_new(
            "Failed", "could not register video texture", nullptr));
      } else {
        self->texture = texture;
        self->last_generation = 0;
        self->metrics_initialized = FALSE;
        self->reported_has_frame = FALSE;
        self->reported_aspect = 0.0;
        stop_frame_delivery(self, false);
        start_frame_delivery(self);
        result = fl_value_new_int(
            fl_texture_get_id(FL_TEXTURE(self->texture)));
        response =
            FL_METHOD_RESPONSE(fl_method_success_response_new(result));
      }
    } else {
      result = fl_value_new_int(fl_texture_get_id(FL_TEXTURE(self->texture)));
      response = FL_METHOD_RESPONSE(fl_method_success_response_new(result));
    }
    g_autoptr(GError) error = nullptr;
    if (!fl_method_call_respond(method_call, response, &error)) {
      g_warning("azurose/video: failed to respond to %s: %s", method,
                error != nullptr ? error->message : "unknown error");
    }
    return;
  }
  if (strcmp(method, "setSize") == 0) {
    int64_t width = 0;
    int64_t height = 0;
    if (map_int(args, "width", &width) && map_int(args, "height", &height) &&
        width > 0 && height > 0 && width <= 16384 && height <= 16384) {
      VideoApi& api = video_api();
      if (api.set_surface_size != nullptr) {
        api.set_surface_size(static_cast<uint32_t>(width),
                             static_cast<uint32_t>(height));
      }
    }
    respond_null(method_call);
    return;
  }
  if (strcmp(method, "detach") == 0) {
    drop_texture(self);
    respond_null(method_call);
    return;
  }

  g_autoptr(FlMethodResponse) response =
      FL_METHOD_RESPONSE(fl_method_not_implemented_response_new());
  g_autoptr(GError) error = nullptr;
  if (!fl_method_call_respond(method_call, response, &error)) {
    g_warning("azurose/video: failed to respond to %s: %s", method,
              error != nullptr ? error->message : "unknown error");
  }
}

}  // namespace

AzuroseVideoSession* azurose_video_session_new(FlEngine* engine) {
  if (engine == nullptr) {
    return nullptr;
  }
  AzuroseVideoSession* self = g_new0(AzuroseVideoSession, 1);
  if (FlTextureRegistrar* registrar = fl_engine_get_texture_registrar(engine)) {
    self->registrar = static_cast<FlTextureRegistrar*>(g_object_ref(registrar));
  }
  g_autoptr(FlStandardMethodCodec) codec = fl_standard_method_codec_new();
  self->channel = fl_method_channel_new(
      fl_engine_get_binary_messenger(engine), "dev.okarin.azurose/video",
      FL_METHOD_CODEC(codec));
  if (self->channel == nullptr) {
    g_clear_object(&self->registrar);
    g_free(self);
    return nullptr;
  }
  fl_method_channel_set_method_call_handler(self->channel, video_method_call,
                                            self, nullptr);
  return self;
}

void azurose_video_session_set_suspended(AzuroseVideoSession* session,
                                         gboolean suspended) {
  if (session == nullptr || session->suspended == suspended) {
    return;
  }
  session->suspended = suspended;
  if (suspended) {
    stop_frame_delivery(session, true);
  } else {
    start_frame_delivery(session);
  }
}

void azurose_video_session_dispose(AzuroseVideoSession* session) {
  if (session == nullptr) {
    return;
  }
  if (session->channel != nullptr) {
    fl_method_channel_set_method_call_handler(session->channel, nullptr,
                                              nullptr, nullptr);
  }
  drop_texture(session);
  g_clear_object(&session->channel);
  g_clear_object(&session->registrar);
  g_free(session);
}
