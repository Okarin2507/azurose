#include "my_application.h"

#include <flutter_linux/flutter_linux.h>
#ifdef GDK_WINDOWING_X11
#include <gdk/gdkx.h>
#endif
#ifdef GDK_WINDOWING_WAYLAND
#include <gdk/gdkwayland.h>
#endif

#include <clocale>

#include "azurose_preinit.h"
#include "azurose_video_texture.h"
#include "flutter/generated_plugin_registrant.h"

struct _MyApplication {
  GtkApplication parent_instance;
  char** dart_entrypoint_arguments;
  // WP5.1 (O-06): the borderless window and its Dart channel. The window is
  // owned by the application; the channel is owned here and released in
  // dispose. Neither outlives the application object.
  GtkWindow* window;
  FlMethodChannel* window_channel;
  // WP10.4: the music-video texture channel/session (created with the view, disposed
  // on window destroy or application dispose; holds no texture until Dart attaches).
  AzuroseVideoSession* video_session;
  // WP5.20b (S12): the desktop mini-player mode resizes the same window; the
  // normal geometry (and maximized state) is saved here and restored on exit.
  gboolean mini_mode;
  gboolean in_mini_transition;
  gboolean window_hidden;
  gboolean window_iconified;
  int saved_width;
  int saved_height;
  int saved_x;
  int saved_y;
  gboolean saved_maximized;
};

G_DEFINE_TYPE(MyApplication, my_application, GTK_TYPE_APPLICATION)

// WP4.5: whether a window manager/compositor is there to honour gtk_window_maximize. A bare X
// session (no WM) ignores the hint, so main() must also size the window to the monitor itself.
static gboolean session_has_window_manager() {
  GdkScreen* screen = gdk_screen_get_default();
  if (screen == nullptr) {
    return FALSE;
  }
#ifdef GDK_WINDOWING_X11
  if (GDK_IS_X11_SCREEN(screen)) {
    const gchar* name = gdk_x11_screen_get_window_manager_name(screen);
    return name != nullptr && g_strcmp0(name, "unknown") != 0;
  }
#endif
  // Wayland always has a compositor; win32 likewise gives the window a manager.
  return TRUE;
}

// The monitor the window should fill on first launch (primary, else the first monitor).
static GdkMonitor* launch_monitor() {
  GdkDisplay* display = gdk_display_get_default();
  if (display == nullptr) {
    return nullptr;
  }
  GdkMonitor* monitor = gdk_display_get_primary_monitor(display);
  if (monitor == nullptr && gdk_display_get_n_monitors(display) > 0) {
    monitor = gdk_display_get_monitor(display, 0);
  }
  return monitor;
}

// Called when first Flutter frame received.
static void first_frame_cb(MyApplication* self, FlView* view) {
  gtk_widget_show(gtk_widget_get_toplevel(GTK_WIDGET(view)));
}

// WP5.1 (O-06) borderless window channel ("azurose/window", Dart:
// lib/app/shell/window_controls.dart). The Dart title bar owns the chrome;
// these GTK calls are its operations. Every handler answers exactly once.

static bool window_arg_int(FlValue* args, const char* key, int64_t* out) {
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
    *out = static_cast<int64_t>(fl_value_get_float(value));
    return true;
  }
  return false;
}

// Client-side decorations (see remove_system_title_bar): the style class that
// marks such a window, and the width of its shadow on each side, which is also
// the edge resize area. GTK counts that shadow inside size limits, so
// apply_window_size_limits adds it back.
static const char* const kClientDecorationClass = "azurose-csd";
static const int kShadowMargin = 18;

// WP5.20b (S12): normal desktop limits (UX-D3 480x560) versus the compact
// mini-player limits (340x128 .. 520x220). Passing max_w <= 0 leaves the
// maximum unconstrained (GdkGeometry mask has no GDK_HINT_MAX_SIZE).
static void apply_window_size_limits(GtkWindow* window, int min_w, int min_h,
                                     int max_w, int max_h) {
  if (window == nullptr) {
    return;
  }
  if (gtk_style_context_has_class(
          gtk_widget_get_style_context(GTK_WIDGET(window)),
          kClientDecorationClass)) {
    const int shadow = 2 * kShadowMargin;
    min_w += shadow;
    min_h += shadow;
    if (max_w > 0 && max_h > 0) {
      max_w += shadow;
      max_h += shadow;
    }
  }
  gtk_widget_set_size_request(GTK_WIDGET(window), min_w, min_h);
  GdkGeometry geometry = {};
  geometry.min_width = min_w;
  geometry.min_height = min_h;
  GdkWindowHints hints = GDK_HINT_MIN_SIZE;
  if (max_w > 0 && max_h > 0) {
    geometry.max_width = max_w;
    geometry.max_height = max_h;
    hints = static_cast<GdkWindowHints>(hints | GDK_HINT_MAX_SIZE);
  }
  gtk_window_set_geometry_hints(window, nullptr, &geometry, hints);
}

// Clamps a remembered mini-player position so the entire (width x height) card
// stays inside the matched monitor's workarea. Returns FALSE if the coordinate
// does not fall on any known monitor or no monitor info is available.
static gboolean clamp_mini_position(int* x, int* y, int width, int height) {
  GdkDisplay* display = gdk_display_get_default();
  if (display == nullptr) {
    return FALSE;
  }
  const gint monitors = gdk_display_get_n_monitors(display);
  if (monitors <= 0) {
    return FALSE;
  }
  for (gint i = 0; i < monitors; ++i) {
    GdkMonitor* monitor = gdk_display_get_monitor(display, i);
    if (monitor == nullptr) {
      continue;
    }
    GdkRectangle area;
    gdk_monitor_get_workarea(monitor, &area);
    if (area.width <= 0 || area.height <= 0) {
      continue;
    }
    if (*x >= area.x && *x < area.x + area.width && *y >= area.y &&
        *y < area.y + area.height) {
      const int max_x = area.x + (area.width > width ? area.width - width : 0);
      const int max_y =
          area.y + (area.height > height ? area.height - height : 0);
      if (*x > max_x) *x = max_x;
      if (*y > max_y) *y = max_y;
      return TRUE;
    }
  }
  return FALSE;
}

static gboolean is_wayland_display() {
  GdkDisplay* display = gdk_display_get_default();
  if (display == nullptr) {
    return FALSE;
  }
#ifdef GDK_WINDOWING_WAYLAND
  return GDK_IS_WAYLAND_DISPLAY(display);
#else
  return FALSE;
#endif
}

static void window_method_call(FlMethodChannel* channel,
                               FlMethodCall* method_call,
                               gpointer user_data) {
  MyApplication* self = MY_APPLICATION(user_data);
  GtkWindow* window = self->window;
  const char* method = fl_method_call_get_name(method_call);
  FlValue* args = fl_method_call_get_args(method_call);

  // fl_method_success_response_new is transfer-none for its result, so the
  // value is held in an autoptr until the response has taken its own
  // reference (review WP5.1 I1: an unheld fl_value_new_* leaked per call).
  g_autoptr(FlValue) result = nullptr;
  g_autoptr(FlMethodResponse) response = nullptr;
  if (strcmp(method, "minimize") == 0) {
    if (window != nullptr) {
      gtk_window_iconify(window);
    }
    result = fl_value_new_null();
  } else if (strcmp(method, "raiseWindow") == 0) {
    // WP5.8: tray / media-session Raise and a second launch bring the window back.
    // Hiding never destroyed it, so showing + presenting is the whole job.
    if (window != nullptr) {
      gtk_widget_show(GTK_WIDGET(window));
      gtk_window_deiconify(window);
      gtk_window_present(window);
    }
    result = fl_value_new_null();
  } else if (strcmp(method, "hideWindow") == 0) {
    // WP5.8 close-to-tray: hide without closing. The window object and the Flutter
    // engine stay alive (the tray's ToggleWindow/Raise bring it back); GtkApplication
    // keeps running while the hidden window is in its window list.
    if (window != nullptr) {
      gtk_widget_hide(GTK_WIDGET(window));
    }
    result = fl_value_new_null();
  } else if (strcmp(method, "toggleMaximized") == 0) {
    if (window != nullptr) {
      if (gtk_window_is_maximized(window)) {
        gtk_window_unmaximize(window);
      } else {
        gtk_window_maximize(window);
      }
    }
    result = fl_value_new_null();
  } else if (strcmp(method, "isMaximized") == 0) {
    const bool maximized =
        window != nullptr && gtk_window_is_maximized(window);
    result = fl_value_new_bool(maximized);
  } else if (strcmp(method, "startMove") == 0) {
    int64_t x = 0;
    int64_t y = 0;
    int64_t button = 1;
    if (window != nullptr && window_arg_int(args, "x", &x) &&
        window_arg_int(args, "y", &y)) {
      window_arg_int(args, "button", &button);
      // Dart sends view-local logical pixels; begin_move_drag wants root
      // (screen) coordinates, so offset by the window's own position.
      int window_x = 0;
      int window_y = 0;
      gtk_window_get_position(window, &window_x, &window_y);
      // The Dart pan carries no GDK event serial, so the grab is stamped
      // with the current monotonic time. On Wayland a compositor may still
      // refuse a move whose serial it cannot tie to a pointer event; the
      // drag then simply does not start (double-click maximise and the
      // buttons are unaffected).
      gtk_window_begin_move_drag(
          window, static_cast<guint>(button),
          static_cast<int>(x) + window_x, static_cast<int>(y) + window_y,
          static_cast<guint32>(g_get_monotonic_time() / 1000));
    }
    result = fl_value_new_null();
  } else if (strcmp(method, "enterMiniMode") == 0) {
    // WP5.20b (S12): shrink this window into the compact always-on-top
    // mini-player card (legacy iced 400x122 fixed floating size). The normal
    // geometry is saved only on the first entry so a repeated enter never
    // overwrites it with the mini size.
    bool entered = false;
    if (window != nullptr) {
      int64_t width = 400;
      int64_t height = 122;
      window_arg_int(args, "width", &width);
      window_arg_int(args, "height", &height);
      width = width < 340 ? 340 : (width > 520 ? 520 : width);
      height = height < 110 ? 110 : (height > 220 ? 220 : height);
      const int target_w = static_cast<int>(width);
      const int target_h = static_cast<int>(height);
      const gboolean wayland = is_wayland_display();
      if (!self->mini_mode) {
        int current_w = 0;
        int current_h = 0;
        int current_x = 0;
        int current_y = 0;
        gtk_window_get_size(window, &current_w, &current_h);
        gtk_window_get_position(window, &current_x, &current_y);
        self->saved_width = current_w > 0 ? current_w : 1280;
        self->saved_height = current_h > 0 ? current_h : 720;
        self->saved_x = current_x;
        self->saved_y = current_y;
        self->saved_maximized = gtk_window_is_maximized(window);
        self->mini_mode = TRUE;
      }
      // On Wayland, unmapping before applying fixed min==max size and
      // resizable=FALSE creates a fresh xdg_toplevel with fixed-size hints on
      // initial commit so tiling/stacking compositors float and shrink it
      // immediately instead of fighting an async unmaximize/configure cycle.
      if (wayland) {
        self->in_mini_transition = TRUE;
        gtk_widget_hide(GTK_WIDGET(window));
      }
      if (self->saved_maximized) {
        gtk_window_unmaximize(window);
      }
      gtk_window_set_title(window, "Azurose Mini");
      gtk_window_set_resizable(window, FALSE);
      apply_window_size_limits(window, target_w, target_h, target_w, target_h);
      gtk_window_set_default_size(window, target_w, target_h);
      gtk_window_resize(window, target_w, target_h);
      gtk_window_set_keep_above(window, TRUE);
      if (!wayland) {
        int64_t x = 0;
        int64_t y = 0;
        if (window_arg_int(args, "x", &x) && window_arg_int(args, "y", &y)) {
          int clamped_x = static_cast<int>(x);
          int clamped_y = static_cast<int>(y);
          if (clamp_mini_position(&clamped_x, &clamped_y, target_w, target_h)) {
            gtk_window_move(window, clamped_x, clamped_y);
          }
        }
      }
      gtk_widget_show(GTK_WIDGET(window));
      gtk_window_deiconify(window);
      gtk_window_present(window);
      self->in_mini_transition = FALSE;
      entered = true;
    }
    result = fl_value_new_bool(entered);
  } else if (strcmp(method, "exitMiniMode") == 0) {
    // WP5.20b (S12): capture the mini card's position for ui.mini_x/y (X11
    // only; Wayland always reports 0,0), then restore the main window's normal
    // limits, size and maximized state.
    gboolean has_position = FALSE;
    int x = 0;
    int y = 0;
    if (window != nullptr) {
      const gboolean was_mini = self->mini_mode;
      const gboolean wayland = is_wayland_display();
      if (was_mini && !wayland) {
        gtk_window_get_position(window, &x, &y);
        has_position = TRUE;
      }
      if (was_mini && wayland) {
        self->in_mini_transition = TRUE;
        gtk_widget_hide(GTK_WIDGET(window));
      }
      gtk_window_set_keep_above(window, FALSE);
      gtk_window_set_title(window, "Azurose");
      gtk_window_set_resizable(window, TRUE);
      apply_window_size_limits(window, 480, 560, 0, 0);
      if (was_mini) {
        self->mini_mode = FALSE;
        const int restore_w = self->saved_width >= 480 ? self->saved_width : 480;
        const int restore_h =
            self->saved_height >= 560 ? self->saved_height : 560;
        gtk_window_set_default_size(window, restore_w, restore_h);
        gtk_window_resize(window, restore_w, restore_h);
        if (self->saved_maximized) {
          gtk_window_maximize(window);
        } else if (!wayland) {
          gtk_window_move(window, self->saved_x, self->saved_y);
        }
      }
      if (was_mini && wayland) {
        gtk_widget_show(GTK_WIDGET(window));
        self->in_mini_transition = FALSE;
      }
      gtk_window_present(window);
    }
    if (has_position) {
      result = fl_value_new_map();
      fl_value_set_string_take(result, "x", fl_value_new_int(x));
      fl_value_set_string_take(result, "y", fl_value_new_int(y));
    } else {
      result = fl_value_new_null();
    }
  }
  if (result != nullptr) {
    response =
        FL_METHOD_RESPONSE(fl_method_success_response_new(result));
  } else {
    response =
        FL_METHOD_RESPONSE(fl_method_not_implemented_response_new());
  }

  g_autoptr(GError) error = nullptr;
  if (!fl_method_call_respond(method_call, response, &error)) {
    g_warning("azurose/window: failed to respond to %s: %s", method,
              error != nullptr ? error->message : "unknown error");
  }
}

// The window is gone: drop the borrowed pointer so no late channel call or
// state event can touch freed memory (review WP5.1 I3).
static void window_destroyed(GtkWidget* widget, gpointer user_data) {
  MyApplication* self = MY_APPLICATION(user_data);
  self->window = nullptr;
  if (self->video_session != nullptr) {
    azurose_video_session_dispose(self->video_session);
    self->video_session = nullptr;
  }
}

// Pushes shown/hidden changes to Dart (WP5.8), so the tray Toggle the engine asks for
// reads true visibility even when the hide/show came from the window manager.
static void push_window_visibility(MyApplication* self, gboolean visible) {
  if (self->window_channel != nullptr) {
    g_autoptr(FlValue) args = fl_value_new_map();
    fl_value_set_string_take(args, "visible", fl_value_new_bool(visible));
    fl_method_channel_invoke_method(self->window_channel,
                                    "windowVisibilityChanged", args, nullptr,
                                    nullptr, nullptr);
  }
}

static void window_shown(GtkWidget* widget, gpointer user_data) {
  MyApplication* self = MY_APPLICATION(user_data);
  if (!self->in_mini_transition) {
    self->window_hidden = FALSE;
    const gboolean hidden_or_iconified =
        self->window_hidden || self->window_iconified;
    azurose_video_session_set_suspended(self->video_session,
                                        hidden_or_iconified);
    push_window_visibility(self, !hidden_or_iconified);
  }
}

static void window_hidden(GtkWidget* widget, gpointer user_data) {
  MyApplication* self = MY_APPLICATION(user_data);
  if (!self->in_mini_transition) {
    self->window_hidden = TRUE;
    azurose_video_session_set_suspended(self->video_session, TRUE);
    push_window_visibility(self, FALSE);
  }
}

// Pushes maximised changes the window manager makes (keyboard shortcuts,
// tiling) to Dart, so the title bar's glyph never lies.
static gboolean window_state_event(GtkWidget* widget,
                                   GdkEventWindowState* event,
                                   gpointer user_data) {
  MyApplication* self = MY_APPLICATION(user_data);
  if ((event->changed_mask & GDK_WINDOW_STATE_ICONIFIED) != 0) {
    self->window_iconified =
        (event->new_window_state & GDK_WINDOW_STATE_ICONIFIED) != 0;
    const gboolean hidden_or_iconified =
        self->window_hidden || self->window_iconified;
    azurose_video_session_set_suspended(self->video_session,
                                        hidden_or_iconified);
    if (!self->in_mini_transition) {
      push_window_visibility(self, !hidden_or_iconified);
    }
  }
  if (self->window_channel != nullptr &&
      (event->changed_mask & GDK_WINDOW_STATE_MAXIMIZED) != 0) {
    const bool maximized =
        (event->new_window_state & GDK_WINDOW_STATE_MAXIMIZED) != 0;
    g_autoptr(FlValue) args = fl_value_new_map();
    fl_value_set_string_take(args, "maximized", fl_value_new_bool(maximized));
    fl_method_channel_invoke_method(self->window_channel,
                                    "windowStateChanged", args, nullptr,
                                    nullptr, nullptr);
  }
  return FALSE;
}

// WP5.1 (O-06): removes the system title bar; the Dart title bar replaces it.
// Must run before the window is realized.
//
// GTK3 on Wayland asks for server-side decorations unless the window carries its
// own title bar widget, even with decorated=FALSE, so KWin (and any compositor
// that prefers server-side decorations) would still draw its title bar above
// ours. There, a never-shown title bar widget switches the window to client-side
// decorations; the window stays "decorated" so GTK keeps the shadow that holds
// the edge resize handles. Everywhere else decorated=FALSE is honoured.
static void remove_system_title_bar(GtkWindow* window) {
#ifdef GDK_WINDOWING_WAYLAND
  GdkDisplay* display = gtk_widget_get_display(GTK_WIDGET(window));
  if (GDK_IS_WAYLAND_DISPLAY(display) &&
      gdk_wayland_display_prefers_ssd(display)) {
    GtkWidget* no_title_bar = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 0);
    gtk_widget_set_no_show_all(no_title_bar, TRUE);
    gtk_window_set_titlebar(window, no_title_bar);

    // Pin the shadow to a known width, whatever the GTK theme draws.
    gtk_style_context_add_class(
        gtk_widget_get_style_context(GTK_WIDGET(window)),
        kClientDecorationClass);
    g_autofree gchar* css = g_strdup_printf(
        ".%s decoration { margin: %dpx; border: none; border-radius: 0; "
        "box-shadow: 0 0 6px 1px rgba(0, 0, 0, 0.45); }",
        kClientDecorationClass, kShadowMargin);
    g_autoptr(GtkCssProvider) provider = gtk_css_provider_new();
    gtk_css_provider_load_from_data(provider, css, -1, nullptr);
    gtk_style_context_add_provider_for_screen(
        gtk_widget_get_screen(GTK_WIDGET(window)), GTK_STYLE_PROVIDER(provider),
        GTK_STYLE_PROVIDER_PRIORITY_APPLICATION);
    return;
  }
#endif
  gtk_window_set_decorated(window, FALSE);
}

// Implements GApplication::activate.
static void my_application_activate(GApplication* application) {
  MyApplication* self = MY_APPLICATION(application);

  // GTK calls setlocale(LC_ALL, "") when it initialises, which replaces the C numeric locale
  // set in main(). libmpv refuses to create a client under a decimal-comma locale, so pin it
  // again before the Flutter engine and the audio backend start. Flutter formats its own
  // numbers; only C libraries see this.
  setlocale(LC_NUMERIC, "C");

  GtkWindow* window =
      GTK_WINDOW(gtk_application_window_new(GTK_APPLICATION(application)));
  self->window = window;
  // WP4.5: desktop windows are normally maximized on a 1920x1080 monitor. The small default
  // stays as the restore size when a window manager honours the maximize hint; without one,
  // the window is given the monitor's work area below so it still fills the screen.
  gtk_window_set_default_size(window, 1280, 720);

  GdkMonitor* monitor = launch_monitor();
  if (monitor != nullptr) {
    GdkRectangle workarea;
    gdk_monitor_get_workarea(monitor, &workarea);
    if (workarea.width > 0 && workarea.height > 0 &&
        !session_has_window_manager()) {
      gtk_window_set_default_size(window, workarea.width, workarea.height);
      gtk_window_move(window, workarea.x, workarea.y);
    }
  }
  gtk_window_maximize(window);

  gtk_window_set_title(window, "Azurose");

  // WP5.1 (O-06): borderless. The Dart title bar (app/lib/app/shell/
  // title_bar.dart) carries the drag region and the window buttons over the
  // "azurose/window" channel below. Maximise-on-start and the bare-X
  // work-area sizing above are unchanged (D-25).
  remove_system_title_bar(window);
  // UX_SPEC UX-D3: the window may shrink into Compact, but not below 480x560 dp.
  apply_window_size_limits(window, 480, 560, 0, 0);

  g_autoptr(FlDartProject) project = fl_dart_project_new();
  // WP5.1 (O-08, coordinator decision under D-24): Skia/GL is the Linux
  // default renderer. Headless GPU measurements on the real app (30 s idle,
  // album grid, alternating runs): Skia PSS 142.5-145.6 MB vs Impeller
  // 155.5-155.9 MB (-12.2 MB, -7.8%), anonymous -11 MB, cold start
  // equal-or-better (210-245 ms vs 241-306 ms) — the P1 spike agreed, and
  // D-10 puts lightness first. The stock embedder does not read
  // FLUTTER_ENGINE_SWITCHES on this Flutter version (verified headless:
  // Impeller started either way), so the runner applies the tokens itself:
  // `--enable-impeller=true` selects Impeller again for A/B runs.
  bool enable_impeller = false;
  const char* engine_switches = getenv("FLUTTER_ENGINE_SWITCHES");
  if (engine_switches != nullptr &&
      strstr(engine_switches, "enable-impeller=true") != nullptr) {
    enable_impeller = true;
  }
  fl_dart_project_set_enable_impeller(project,
                                       enable_impeller ? TRUE : FALSE);
  fl_dart_project_set_dart_entrypoint_arguments(
      project, self->dart_entrypoint_arguments);

  FlView* view = fl_view_new(project);

  // WP10.4: the music-video texture channel (`dev.okarin.azurose/video`). It stays idle
  // (no texture, no timer, no pixel buffer) until Dart attaches while a video is shown.
  if (self->video_session == nullptr) {
    self->video_session =
        azurose_video_session_new(fl_view_get_engine(view));
  }

  // WP4.3: paint the window in the colour scheme the portal reported before the first frame, so
  // a dark desktop does not flash a white window for a hundred milliseconds. These are the two
  // neutral surfaces of the light/dark schemes; the Flutter theme takes over with the first frame.
  const gboolean dark = azurose_preinit_initial_dark() != 0;
  const char* window_background = dark ? "#101014" : "#FDFCFF";
  GtkCssProvider* css = gtk_css_provider_new();
  g_autofree gchar* css_text = g_strdup_printf(
      "window { background-color: %s; }", window_background);
  gtk_css_provider_load_from_data(css, css_text, -1, nullptr);
  gtk_style_context_add_provider_for_screen(
      gdk_screen_get_default(), GTK_STYLE_PROVIDER(css),
      GTK_STYLE_PROVIDER_PRIORITY_APPLICATION);
  g_object_unref(css);

  GdkRGBA background_color;
  gdk_rgba_parse(&background_color, window_background);
  fl_view_set_background_color(view, &background_color);
  gtk_widget_show(GTK_WIDGET(view));
  gtk_container_add(GTK_CONTAINER(window), GTK_WIDGET(view));

  // Show the window when Flutter renders.
  // Requires the view to be realized so we can start rendering.
  // connect_object (review WP5.1 I3): the handler disconnects itself if the
  // application object goes away first, so it can never fire into a corpse.
  g_signal_connect_object(view, "first-frame", G_CALLBACK(first_frame_cb),
                          G_OBJECT(self), G_CONNECT_SWAPPED);
  gtk_widget_realize(GTK_WIDGET(view));

  fl_register_plugins(FL_PLUGIN_REGISTRY(view));

  // WP5.1 (O-06): the window channel the Dart title bar drives.
  g_autoptr(FlStandardMethodCodec) codec = fl_standard_method_codec_new();
  self->window_channel = fl_method_channel_new(
      fl_engine_get_binary_messenger(fl_view_get_engine(view)),
      "azurose/window", FL_METHOD_CODEC(codec));
  fl_method_channel_set_method_call_handler(self->window_channel,
                                            window_method_call, self, nullptr);
  g_signal_connect_object(window, "window-state-event",
                          G_CALLBACK(window_state_event), G_OBJECT(self),
                          static_cast<GConnectFlags>(0));
  g_signal_connect_object(window, "destroy", G_CALLBACK(window_destroyed),
                          G_OBJECT(self), static_cast<GConnectFlags>(0));
  g_signal_connect_object(window, "show", G_CALLBACK(window_shown),
                          G_OBJECT(self), static_cast<GConnectFlags>(0));
  g_signal_connect_object(window, "hide", G_CALLBACK(window_hidden),
                          G_OBJECT(self), static_cast<GConnectFlags>(0));

  gtk_widget_grab_focus(GTK_WIDGET(view));
}

// Implements GApplication::local_command_line.
static gboolean my_application_local_command_line(GApplication* application,
                                                  gchar*** arguments,
                                                  int* exit_status) {
  MyApplication* self = MY_APPLICATION(application);
  // Strip out the first argument as it is the binary name.
  self->dart_entrypoint_arguments = g_strdupv(*arguments + 1);

  g_autoptr(GError) error = nullptr;
  if (!g_application_register(application, nullptr, &error)) {
    g_warning("Failed to register: %s", error->message);
    *exit_status = 1;
    return TRUE;
  }

  g_application_activate(application);
  *exit_status = 0;

  return TRUE;
}

// Implements GApplication::startup.
static void my_application_startup(GApplication* application) {
  // MyApplication* self = MY_APPLICATION(object);

  // Perform any actions required at application startup.

  G_APPLICATION_CLASS(my_application_parent_class)->startup(application);
}

// Implements GApplication::shutdown.
static void my_application_shutdown(GApplication* application) {
  // MyApplication* self = MY_APPLICATION(object);

  // Perform any actions required at application shutdown.

  G_APPLICATION_CLASS(my_application_parent_class)->shutdown(application);
}

// Implements GObject::dispose.
static void my_application_dispose(GObject* object) {
  MyApplication* self = MY_APPLICATION(object);
  g_clear_pointer(&self->dart_entrypoint_arguments, g_strfreev);
  // Detach the handler before dropping the channel (review WP5.1 I3), so no
  // Dart call can re-enter a disposing application.
  if (self->window_channel != nullptr) {
    fl_method_channel_set_method_call_handler(self->window_channel, nullptr,
                                              nullptr, nullptr);
  }
  g_clear_object(&self->window_channel);
  if (self->video_session != nullptr) {
    azurose_video_session_dispose(self->video_session);
    self->video_session = nullptr;
  }
  self->window = nullptr;
  G_OBJECT_CLASS(my_application_parent_class)->dispose(object);
}

static void my_application_class_init(MyApplicationClass* klass) {
  G_APPLICATION_CLASS(klass)->activate = my_application_activate;
  G_APPLICATION_CLASS(klass)->local_command_line =
      my_application_local_command_line;
  G_APPLICATION_CLASS(klass)->startup = my_application_startup;
  G_APPLICATION_CLASS(klass)->shutdown = my_application_shutdown;
  G_OBJECT_CLASS(klass)->dispose = my_application_dispose;
}

static void my_application_init(MyApplication* self) {
  self->video_session = nullptr;
  self->mini_mode = FALSE;
  self->in_mini_transition = FALSE;
  self->window_hidden = FALSE;
  self->window_iconified = FALSE;
  self->saved_width = 1280;
  self->saved_height = 720;
  self->saved_x = 0;
  self->saved_y = 0;
  self->saved_maximized = FALSE;
}

MyApplication* my_application_new() {
  // Set the program name to the application ID, which helps various systems
  // like GTK and desktop environments map this running application to its
  // corresponding .desktop file. This ensures better integration by allowing
  // the application to be recognized beyond its binary name.
  g_set_prgname(APPLICATION_ID);

  return MY_APPLICATION(g_object_new(my_application_get_type(),
                                     "application-id", APPLICATION_ID, "flags",
                                     G_APPLICATION_NON_UNIQUE, nullptr));
}
