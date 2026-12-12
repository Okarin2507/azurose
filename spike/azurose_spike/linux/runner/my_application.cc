#include "my_application.h"

#include <flutter_linux/flutter_linux.h>

#include <clocale>
#include <cstdlib>
#include <cstring>

#include "flutter/generated_plugin_registrant.h"

// ---- Azurose spike (WP1.3): borderless window + "azurose/window" method channel ----
// AZUROSE_SPIKE_BORDERLESS=1 removes the decorations; Dart then drives move/resize/min/max/close
// through the channel. GTK needs the pointer press that started a drag (button, root position,
// time; on Wayland the serial behind it), so the last press is kept from a global event handler.

static GtkWindow* g_window = nullptr;
static GdkEvent* g_last_press = nullptr;

static void spike_event_handler(GdkEvent* event, gpointer) {
  if (event->type == GDK_BUTTON_PRESS) {
    g_clear_pointer(&g_last_press, gdk_event_free);
    g_last_press = gdk_event_copy(event);
  }
  gtk_main_do_event(event);
}

static GdkWindowEdge edge_from_name(const gchar* name) {
  static const struct {
    const char* name;
    GdkWindowEdge edge;
  } kEdges[] = {
      {"n", GDK_WINDOW_EDGE_NORTH},      {"s", GDK_WINDOW_EDGE_SOUTH},
      {"e", GDK_WINDOW_EDGE_EAST},       {"w", GDK_WINDOW_EDGE_WEST},
      {"ne", GDK_WINDOW_EDGE_NORTH_EAST}, {"nw", GDK_WINDOW_EDGE_NORTH_WEST},
      {"se", GDK_WINDOW_EDGE_SOUTH_EAST}, {"sw", GDK_WINDOW_EDGE_SOUTH_WEST},
  };
  for (const auto& e : kEdges) {
    if (name != nullptr && strcmp(name, e.name) == 0) return e.edge;
  }
  return GDK_WINDOW_EDGE_SOUTH_EAST;
}

static void window_method_cb(FlMethodChannel* channel, FlMethodCall* call,
                             gpointer) {
  const gchar* method = fl_method_call_get_name(call);
  FlValue* args = fl_method_call_get_args(call);
  g_autoptr(FlMethodResponse) response = nullptr;
  GdkEventButton* press =
      g_last_press != nullptr ? &g_last_press->button : nullptr;

  if (strcmp(method, "isBorderless") == 0) {
    response = FL_METHOD_RESPONSE(fl_method_success_response_new(
        fl_value_new_bool(!gtk_window_get_decorated(g_window))));
  } else if (strcmp(method, "startMove") == 0 && press != nullptr) {
    gtk_window_begin_move_drag(g_window, press->button, press->x_root,
                               press->y_root, press->time);
  } else if (strcmp(method, "startResize") == 0 && press != nullptr) {
    const gchar* edge = (args != nullptr && fl_value_get_type(args) ==
                                                FL_VALUE_TYPE_STRING)
                            ? fl_value_get_string(args)
                            : "se";
    gtk_window_begin_resize_drag(g_window, edge_from_name(edge), press->button,
                                 press->x_root, press->y_root, press->time);
  } else if (strcmp(method, "minimize") == 0) {
    gtk_window_iconify(g_window);
  } else if (strcmp(method, "toggleMaximize") == 0) {
    if (gtk_window_is_maximized(g_window)) {
      gtk_window_unmaximize(g_window);
    } else {
      gtk_window_maximize(g_window);
    }
  } else if (strcmp(method, "close") == 0) {
    gtk_window_close(g_window);
  } else if (strcmp(method, "show") == 0) {
    gtk_widget_show(GTK_WIDGET(g_window));
    gtk_window_present(g_window);
  } else if (strcmp(method, "toggle") == 0) {
    if (gtk_widget_get_visible(GTK_WIDGET(g_window))) {
      gtk_widget_hide(GTK_WIDGET(g_window));
    } else {
      gtk_widget_show(GTK_WIDGET(g_window));
      gtk_window_present(g_window);
    }
  }
  if (response == nullptr) {
    response = FL_METHOD_RESPONSE(fl_method_success_response_new(nullptr));
  }
  fl_method_call_respond(call, response, nullptr);
}

struct _MyApplication {
  GtkApplication parent_instance;
  char** dart_entrypoint_arguments;
};

G_DEFINE_TYPE(MyApplication, my_application, GTK_TYPE_APPLICATION)

// Called when first Flutter frame received.
static void first_frame_cb(MyApplication* self, FlView* view) {
  gtk_widget_show(gtk_widget_get_toplevel(GTK_WIDGET(view)));
}

// Implements GApplication::activate.
static void my_application_activate(GApplication* application) {
  MyApplication* self = MY_APPLICATION(application);

  GtkWindow* window =
      GTK_WINDOW(gtk_application_window_new(GTK_APPLICATION(application)));
  gtk_window_set_default_size(window, 1280, 720);

  // If you want to use a header bar, uncomment the following lines.
  // Header bars are commonly used in GNOME based desktop environments and
  // allow additional widgets to be added to the title bar.
  // See https://docs.gtk.org/gtk3/class.HeaderBar.html
  // GtkHeaderBar* header_bar = GTK_HEADER_BAR(gtk_header_bar_new());
  // gtk_widget_show(GTK_WIDGET(header_bar));
  // gtk_header_bar_set_show_close_button(header_bar, TRUE);
  // gtk_window_set_titlebar(window, GTK_WIDGET(header_bar));

  gtk_window_set_title(window, "azurose_spike");
  g_window = window;
  const char* borderless = getenv("AZUROSE_SPIKE_BORDERLESS");
  if (borderless != nullptr && strcmp(borderless, "1") == 0) {
    gtk_window_set_decorated(window, FALSE);
  }
  gdk_event_handler_set(spike_event_handler, nullptr, nullptr);

  g_autoptr(FlDartProject) project = fl_dart_project_new();
  fl_dart_project_set_dart_entrypoint_arguments(
      project, self->dart_entrypoint_arguments);
  // AZUROSE_SPIKE_SKIA=1: Skia instead of Impeller (renderer comparison, P1 report section 3).
  const char* skia = getenv("AZUROSE_SPIKE_SKIA");
  if (skia != nullptr && strcmp(skia, "1") == 0) {
    fl_dart_project_set_enable_impeller(project, FALSE);
  }

  FlView* view = fl_view_new(project);
  GdkRGBA background_color;
  // Background defaults to black, override it here if necessary, e.g. #00000000
  // for transparent.
  gdk_rgba_parse(&background_color, "#000000");
  fl_view_set_background_color(view, &background_color);
  gtk_widget_show(GTK_WIDGET(view));
  gtk_container_add(GTK_CONTAINER(window), GTK_WIDGET(view));

  // Show the window when Flutter renders.
  // Requires the view to be realized so we can start rendering.
  g_signal_connect_swapped(view, "first-frame", G_CALLBACK(first_frame_cb),
                           self);
  gtk_widget_realize(GTK_WIDGET(view));

  fl_register_plugins(FL_PLUGIN_REGISTRY(view));

  FlEngine* engine = fl_view_get_engine(view);
  g_autoptr(FlStandardMethodCodec) codec = fl_standard_method_codec_new();
  FlMethodChannel* channel = fl_method_channel_new(
      fl_engine_get_binary_messenger(engine), "azurose/window",
      FL_METHOD_CODEC(codec));
  fl_method_channel_set_method_call_handler(channel, window_method_cb, nullptr,
                                            nullptr);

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
  // GTK just set the locale from the environment; libmpv requires LC_NUMERIC=C. Doing it here,
  // before the Flutter engine or any mpv thread exists, avoids a setlocale data race.
  setlocale(LC_NUMERIC, "C");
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
