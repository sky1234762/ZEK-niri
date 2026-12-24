//! Minimal GTK4 C ABI boundary. All widget access stays on GTK's main thread.
#![allow(non_camel_case_types)]
use std::ffi::{c_char, c_int, c_void};
pub type Ptr = *mut c_void;
#[repr(C)]
#[derive(Default)]
pub struct Rectangle {
    pub x: c_int,
    pub y: c_int,
    pub width: c_int,
    pub height: c_int,
}
#[link(name = "gtk4-layer-shell")]
extern "C" {
    pub fn gtk_layer_is_supported() -> c_int;
    pub fn gtk_layer_init_for_window(w: Ptr);
    pub fn gtk_layer_set_monitor(w: Ptr, m: Ptr);
    pub fn gtk_layer_set_namespace(w: Ptr, n: *const c_char);
    pub fn gtk_layer_set_layer(w: Ptr, n: c_int);
    pub fn gtk_layer_set_keyboard_mode(w: Ptr, n: c_int);
    pub fn gtk_layer_set_anchor(w: Ptr, edge: c_int, b: c_int);
    pub fn gtk_layer_set_exclusive_zone(w: Ptr, n: c_int);
}
#[link(name = "gtk-4")]
extern "C" {
    pub fn gtk_init_check() -> c_int;
    pub fn gtk_widget_get_frame_clock(widget: Ptr) -> Ptr;
    pub fn gtk_widget_add_tick_callback(
        widget: Ptr,
        callback: Option<unsafe extern "C" fn(Ptr, Ptr, Ptr) -> c_int>,
        data: Ptr,
        notify: Option<unsafe extern "C" fn(Ptr)>,
    ) -> u32;
    pub fn gtk_window_new() -> Ptr;
    pub fn gtk_window_set_decorated(w: Ptr, b: c_int);
    pub fn gtk_window_set_resizable(w: Ptr, b: c_int);
    pub fn gtk_widget_get_width(w: Ptr) -> c_int;
    pub fn gtk_widget_get_height(w: Ptr) -> c_int;
    pub fn gtk_widget_set_focusable(w: Ptr, b: c_int);
    pub fn gtk_widget_grab_focus(w: Ptr) -> c_int;
    pub fn gtk_widget_set_opacity(w: Ptr, x: f64);
    pub fn gtk_widget_set_size_request(w: Ptr, x: c_int, y: c_int);
    pub fn gtk_widget_set_margin_start(w: Ptr, n: c_int);
    pub fn gtk_widget_set_margin_end(w: Ptr, n: c_int);
    pub fn gtk_widget_set_valign(w: Ptr, n: c_int);
    pub fn gtk_widget_add_css_class(ctx: Ptr, name: *const c_char);
    pub fn gtk_fixed_new() -> Ptr;
    pub fn gtk_popover_menu_new_from_model(model: Ptr) -> Ptr;
    pub fn gtk_popover_menu_add_child(menu: Ptr, child: Ptr, id: *const c_char) -> c_int;
    pub fn gtk_popover_set_has_arrow(menu: Ptr, value: c_int);
    pub fn gtk_popover_set_autohide(menu: Ptr, value: c_int);
    pub fn gtk_popover_set_position(menu: Ptr, position: c_int);
    pub fn gtk_popover_set_pointing_to(menu: Ptr, rect: *const Rectangle);
    pub fn gtk_popover_popup(menu: Ptr);
    pub fn gtk_popover_popdown(menu: Ptr);
    pub fn gtk_widget_set_parent(child: Ptr, parent: Ptr);
    pub fn gtk_event_controller_set_propagation_phase(controller: Ptr, phase: c_int);
    pub fn gtk_fixed_put(w: Ptr, child: Ptr, x: f64, y: f64);
    pub fn gtk_fixed_move(w: Ptr, child: Ptr, x: f64, y: f64);
    pub fn gtk_window_set_child(w: Ptr, child: Ptr);
    pub fn gtk_button_new() -> Ptr;
    pub fn gtk_button_new_from_icon_name(name: *const c_char) -> Ptr;
    pub fn gtk_entry_new() -> Ptr;
    pub fn gtk_editable_set_width_chars(entry: Ptr, chars: c_int);
    pub fn gtk_editable_set_max_width_chars(entry: Ptr, chars: c_int);
    pub fn gtk_entry_set_icon_from_icon_name(entry: Ptr, position: c_int, name: *const c_char);
    pub fn gtk_editable_get_text(entry: Ptr) -> *const c_char;
    pub fn gtk_entry_set_placeholder_text(entry: Ptr, text: *const c_char);
    pub fn gtk_widget_get_visible(w: Ptr) -> c_int;
    pub fn gtk_widget_get_mapped(w: Ptr) -> c_int;
    pub fn gtk_box_new(orientation: c_int, spacing: c_int) -> Ptr;
    pub fn gtk_box_append(w: Ptr, child: Ptr);
    pub fn gtk_widget_hide(w: Ptr);
    pub fn gtk_widget_show(w: Ptr);
    pub fn gtk_widget_set_tooltip_text(w: Ptr, text: *const c_char);
    pub fn gtk_label_set_max_width_chars(w: Ptr, value: c_int);
    pub fn gtk_image_new_from_icon_name(name: *const c_char) -> Ptr;
    pub fn gtk_image_set_pixel_size(w: Ptr, size: c_int);
    pub fn gtk_label_new(text: *const c_char) -> Ptr;
    pub fn gtk_label_set_xalign(w: Ptr, x: f32);
    pub fn gtk_label_set_ellipsize(w: Ptr, mode: c_int);
    pub fn gtk_css_provider_new() -> Ptr;
    pub fn gtk_css_provider_load_from_string(p: Ptr, data: *const c_char);
    pub fn gtk_style_context_add_provider_for_display(screen: Ptr, provider: Ptr, priority: u32);

    pub fn gdk_display_get_default() -> Ptr;
    pub fn gdk_display_get_default_seat(display: Ptr) -> Ptr;
    pub fn gdk_seat_get_pointer(seat: Ptr) -> Ptr;
    pub fn gdk_surface_get_device_position(
        surface: Ptr,
        device: Ptr,
        x: *mut f64,
        y: *mut f64,
        mask: *mut u32,
    ) -> c_int;
    pub fn gtk_native_get_surface(native: Ptr) -> Ptr;
    pub fn gdk_frame_clock_get_frame_time(clock: Ptr) -> i64;
    pub fn gdk_display_get_monitors(display: Ptr) -> Ptr;
    pub fn gdk_display_get_monitor_at_surface(display: Ptr, surface: Ptr) -> Ptr;
    pub fn gtk_native_get_renderer(native: Ptr) -> Ptr;
    pub fn gtk_widget_realize(widget: Ptr);
    pub fn gsk_cairo_renderer_get_type() -> usize;
    pub fn gtk_widget_add_controller(w: Ptr, controller: Ptr);
    pub fn gtk_event_controller_motion_new() -> Ptr;
    pub fn gtk_event_controller_key_new() -> Ptr;
    pub fn gtk_event_controller_scroll_new(flags: u32) -> Ptr;
    pub fn gtk_gesture_click_new() -> Ptr;
    pub fn gtk_gesture_single_set_button(gesture: Ptr, button: u32);
    pub fn gtk_gesture_single_get_current_button(gesture: Ptr) -> u32;
    pub fn gtk_widget_pick(w: Ptr, x: f64, y: f64, flags: u32) -> Ptr;
    pub fn gtk_widget_is_ancestor(w: Ptr, ancestor: Ptr) -> c_int;
    pub fn gtk_button_set_child(w: Ptr, child: Ptr);
    pub fn gtk_widget_set_hexpand(w: Ptr, expand: c_int);
}
#[link(name = "gio-2.0")]
extern "C" {
    pub fn g_menu_new() -> Ptr;
    #[cfg(test)]
    pub fn g_menu_model_get_n_items(model: Ptr) -> c_int;
    #[cfg(test)]
    pub fn g_menu_model_get_item_attribute_value(
        model: Ptr,
        index: c_int,
        name: *const c_char,
        ty: *const c_void,
    ) -> Ptr;
    pub fn g_menu_item_new(label: *const c_char, action: *const c_char) -> Ptr;
    pub fn g_menu_item_set_attribute_value(item: Ptr, name: *const c_char, value: Ptr);
    pub fn g_menu_append_item(menu: Ptr, item: Ptr);
    pub fn g_list_model_get_n_items(model: Ptr) -> u32;
    pub fn g_list_model_get_item(model: Ptr, position: u32) -> Ptr;
}
#[link(name = "gobject-2.0")]
extern "C" {
    pub fn g_signal_connect_data(
        instance: Ptr,
        signal: *const c_char,
        handler: Option<unsafe extern "C" fn()>,
        data: Ptr,
        destroy: Ptr,
        flags: u32,
    ) -> u64;
    pub fn g_type_check_instance_is_a(instance: Ptr, ty: usize) -> c_int;
    pub fn g_object_unref(obj: Ptr);
}
#[link(name = "glib-2.0")]
extern "C" {
    pub fn g_variant_new_string(text: *const c_char) -> Ptr;
    #[cfg(test)]
    pub fn g_variant_get_string(value: Ptr, length: *mut usize) -> *const c_char;
    #[cfg(test)]
    pub fn g_variant_unref(value: Ptr);
    pub fn g_main_context_iteration(context: Ptr, may_block: c_int) -> c_int;
    pub fn g_timeout_add(
        ms: u32,
        callback: Option<unsafe extern "C" fn(Ptr) -> c_int>,
        data: Ptr,
    ) -> u32;
}
