#include "my_application.h"

#include <flutter_linux/flutter_linux.h>
#ifdef GDK_WINDOWING_X11
#include <gdk/gdkx.h>
#endif

#include <clocale>

#include "azurose_preinit.h"
#include "flutter/generated_plugin_registrant.h"

struct _MyApplication {
  GtkApplication parent_instance;
  char** dart_entrypoint_arguments;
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
  // WP4.5: desktop windows are normally maximized on a 1920x1080 monitor. The small default
  // stays as the restore size when a window manager honours the maximize hint; without one,
  // the window is given the monitor's work area below so it still fills the screen.
  gtk_window_set_default_size(window, 1280, 720);
  // UX_SPEC UX-D3: the window may shrink into Compact, but not below 480x560 dp.
  gtk_widget_set_size_request(GTK_WIDGET(window), 480, 560);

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

  // If you want to use a header bar, uncomment the following lines.
  // Header bars are commonly used in GNOME based desktop environments and
  // allow additional widgets to be added to the title bar.
  // See https://docs.gtk.org/gtk3/class.HeaderBar.html
  // GtkHeaderBar* header_bar = GTK_HEADER_BAR(gtk_header_bar_new());
  // gtk_widget_show(GTK_WIDGET(header_bar));
  // gtk_header_bar_set_show_close_button(header_bar, TRUE);
  // gtk_window_set_titlebar(window, GTK_WIDGET(header_bar));

  gtk_window_set_title(window, "Azurose");

  g_autoptr(FlDartProject) project = fl_dart_project_new();
  fl_dart_project_set_dart_entrypoint_arguments(
      project, self->dart_entrypoint_arguments);

  FlView* view = fl_view_new(project);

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
  g_signal_connect_swapped(view, "first-frame", G_CALLBACK(first_frame_cb),
                           self);
  gtk_widget_realize(GTK_WIDGET(view));

  fl_register_plugins(FL_PLUGIN_REGISTRY(view));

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

static void my_application_init(MyApplication* self) {}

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
