#ifndef RUNNER_AZUROSE_VIDEO_TEXTURE_H_
#define RUNNER_AZUROSE_VIDEO_TEXTURE_H_

#include <flutter_linux/flutter_linux.h>

G_BEGIN_DECLS

// WP10.4: a FlPixelBufferTexture fed by the engine's active mpv video surface through the
// C-ABI in `azurose-bridge/src/video_ffi.rs`. The texture and its 16 ms generation pump exist
// only between the Dart `attach` and `detach` calls (i.e. while a music video is shown).
#define AZUROSE_TYPE_VIDEO_TEXTURE azurose_video_texture_get_type()
G_DECLARE_FINAL_TYPE(AzuroseVideoTexture,
                     azurose_video_texture,
                     AZUROSE,
                     VIDEO_TEXTURE,
                     FlPixelBufferTexture)

AzuroseVideoTexture* azurose_video_texture_new(void);

// Stops returning frames; the RGBA pixel buffer is freed when the texture is finalized
// (safe from the main thread).
void azurose_video_texture_clear(AzuroseVideoTexture* texture);

G_END_DECLS

#ifdef __cplusplus
extern "C" {
#endif

// Owns the `dev.okarin.azurose/video` method channel, the registered texture and its timer.
// One session per Flutter engine/window; disposed on window destroy and application dispose.
typedef struct _AzuroseVideoSession AzuroseVideoSession;
AzuroseVideoSession* azurose_video_session_new(FlEngine* engine);
void azurose_video_session_set_suspended(AzuroseVideoSession* session,
                                         gboolean suspended);
void azurose_video_session_dispose(AzuroseVideoSession* session);

#ifdef __cplusplus
}
#endif

#endif  // RUNNER_AZUROSE_VIDEO_TEXTURE_H_
