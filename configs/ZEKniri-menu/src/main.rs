mod config;
mod easing;
mod ffi;
mod ipc;
mod rows;
use config::{Action, MenuConfig};
use ffi::*;
use std::{
    ffi::{CStr, CString},
    io::Read,
    os::unix::{fs::PermissionsExt, process::CommandExt},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
thread_local! { static QUIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
fn quit(reason: &str) {
    eprintln!("ZEK-menu: {reason}");
    QUIT.set(true);
}
fn c(s: &str) -> CString {
    CString::new(s.replace('\0', "�")).unwrap()
}
fn detached(program: &str, args: &[&std::ffi::OsStr]) {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    if let Err(e) = command.spawn() {
        eprintln!("ZEK-menu: {program}: {e}");
    }
}
fn available(name: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| {
        std::env::split_paths(&p).any(|dir| {
            let p = dir.join(name);
            p.is_file() && std::fs::metadata(p).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
        })
    })
}
fn launch(action: &Action) {
    match action {
        Action::App(path) => {
            if path.is_file() {
                if let Ok(m) = path.metadata() {
                    let _ = std::fs::set_permissions(
                        path,
                        std::fs::Permissions::from_mode(m.permissions().mode() | 0o111),
                    );
                }
                detached(&path.to_string_lossy(), &[]);
            }
        }
        Action::Memo(path) => {
            if path.is_dir() {
                detached("xdg-open", &[path.as_os_str()]);
                return;
            }
            let result = (|| -> std::io::Result<()> {
                if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)?;
                Ok(())
            })();
            if let Err(e) = result {
                eprintln!("ZEK-menu: {e}");
                return;
            }
            if available("kitty") {
                detached("kitty", &["nano".as_ref(), path.as_os_str()]);
            } else if available("alacritty") {
                detached(
                    "alacritty",
                    &["-e".as_ref(), "nano".as_ref(), path.as_os_str()],
                );
            } else {
                eprintln!("ZEK-menu: 打开备忘录需要 kitty 或 alacritty，以及 nano");
            }
        }
        Action::None => (),
    }
}
struct Surface {
    window: Ptr,
    fixed: Ptr,
    search_button: Ptr,
    search_entry: Ptr,
    search_engine: String,
    search_origin: (i32, i32),
    search_width: i32,
    cards: Vec<Card>,
    popovers: Vec<Ptr>,
    page: usize,
    last_scroll: Option<Instant>,
    width: i32,
    height: i32,
    x: i32,
    y: i32,
    positioned: bool,
    confirmed: bool,
    last_probe: Instant,
    probe_steps: u32,
    animation_start_us: Option<i64>,
    row_frames: [Option<(i32, u8)>; rows::PAGE_SIZE],
    opened: Instant,
}
struct Card {
    slot: Ptr,
    button: Ptr,
}
const ROW_STAGGER_MS: f64 = 54.0;
const ROW_DURATION_MS: f64 = 260.0;
const SEARCH_EXPAND_MS: f64 = 260.0;
const FIRST_ROW_ALPHA: f64 = 0.75;

unsafe fn page_model(entries: &[config::Entry]) -> Ptr {
    let model = g_menu_new();
    for (index, entry) in entries.iter().enumerate() {
        let item = g_menu_item_new(c(&entry.title).as_ptr(), std::ptr::null());
        let id = c(&format!("row-{index}"));
        g_menu_item_set_attribute_value(
            item,
            c("custom").as_ptr(),
            g_variant_new_string(id.as_ptr()),
        );
        g_menu_append_item(model, item);
        g_object_unref(item);
    }
    model
}

#[test]
fn page_model_preserves_custom_row_order() {
    let config = config::parse(
        "appimage_path=/one\nmemo_path=/two",
        std::path::Path::new("/tmp"),
    );
    unsafe {
        let model = page_model(&config.entries);
        assert_eq!(g_menu_model_get_n_items(model), 2);
        for (index, label) in ["one", "打开 two"].iter().enumerate() {
            for (key, expected) in [
                ("label", label.to_string()),
                ("custom", format!("row-{index}")),
            ] {
                let value = g_menu_model_get_item_attribute_value(
                    model,
                    index as i32,
                    c(key).as_ptr(),
                    std::ptr::null(),
                );
                assert!(!value.is_null());
                assert_eq!(
                    CStr::from_ptr(g_variant_get_string(value, std::ptr::null_mut()))
                        .to_str()
                        .unwrap(),
                    expected
                );
                g_variant_unref(value);
            }
        }
        g_object_unref(model);
    }
}

unsafe fn popup_page(s: &Surface) {
    let menu = s.popovers[s.page];
    let count = (s.cards.len() - s.page * rows::PAGE_SIZE).min(rows::PAGE_SIZE) as i32;
    let height = count * rows::HEIGHT + (count - 1) * rows::GAP;
    // GTK_POS_RIGHT centers the popover vertically on its pointing rectangle.
    let rect = Rectangle {
        x: s.x.saturating_sub(1),
        y: s.y + height / 2,
        width: 1,
        height: 1,
    };
    gtk_popover_set_pointing_to(menu, &rect);
    let first = &s.cards[s.page * rows::PAGE_SIZE];
    gtk_fixed_move(first.slot, first.button, f64::from(rows::SLIDE), 0.0);
    gtk_widget_set_opacity(first.button, FIRST_ROW_ALPHA);
    gtk_widget_show(first.button);
    gtk_popover_popup(menu);
}
fn search_url(engine: &str, query: &str) -> Option<String> {
    use std::fmt::Write;
    let query = query.trim();
    if query.is_empty() {
        return None;
    }
    let path = match engine.strip_prefix("www.").unwrap_or(engine) {
        "baidu.com" => "/s?wd=",
        "duckduckgo.com" => "/?q=",
        "search.yahoo.com" => "/search?p=",
        "sogou.com" => "/web?query=",
        _ => "/search?q=",
    };
    let mut url = format!("https://{engine}{path}");
    for byte in query.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            url.push(char::from(byte));
        } else {
            write!(url, "%{byte:02X}").unwrap();
        }
    }
    Some(url)
}

#[test]
fn encodes_one_search_parameter() {
    assert!(search_url(config::DEFAULT_ENGINE, "   ").is_none());
    assert_eq!(
        search_url(config::DEFAULT_ENGINE, " 茶 & C++ ").unwrap(),
        "https://www.bing.com/search?q=%E8%8C%B6%20%26%20C%2B%2B"
    );
    assert_eq!(
        search_url("www.baidu.com", "C++").unwrap(),
        "https://www.baidu.com/s?wd=C%2B%2B"
    );
    assert_eq!(
        search_url("search.example.org", "a b").unwrap(),
        "https://search.example.org/search?q=a%20b"
    );
}

unsafe extern "C" fn open_search(_: Ptr, data: Ptr) {
    let s = &mut *(data as *mut Surface);
    s.confirmed = true;
    gtk_popover_popdown(s.popovers[s.page]);
    gtk_widget_hide(s.search_button);
    gtk_widget_show(s.search_entry);
    gtk_widget_grab_focus(s.search_entry);
    start_animation(s);
}

unsafe extern "C" fn submit_search(entry: Ptr, data: Ptr) {
    let text = CStr::from_ptr(gtk_editable_get_text(entry)).to_string_lossy();
    let surface = &*(data as *const Surface);
    if let Some(url) = search_url(&surface.search_engine, &text) {
        detached("xdg-open", &[url.as_ref()]);
        quit("已提交搜索");
    }
}

unsafe fn connect_action(
    widget: Ptr,
    signal: &str,
    handler: unsafe extern "C" fn(Ptr, Ptr),
    data: Ptr,
) {
    g_signal_connect_data(
        widget,
        c(signal).as_ptr(),
        Some(std::mem::transmute::<
            unsafe extern "C" fn(Ptr, Ptr),
            unsafe extern "C" fn(),
        >(handler)),
        data,
        std::ptr::null_mut(),
        0,
    );
}
// Signals have different GTK callback signatures. GObject stores them as GCallback.
unsafe fn signal(object: Ptr, name: &str, callback: *const (), data: Ptr) {
    g_signal_connect_data(
        object,
        c(name).as_ptr(),
        Some(std::mem::transmute::<*const (), unsafe extern "C" fn()>(
            callback,
        )),
        data,
        std::ptr::null_mut(),
        0,
    );
}
unsafe extern "C" fn pointer(_: Ptr, x: f64, y: f64, data: Ptr) {
    let s = &mut *(data as *mut Surface);
    show_at(s, x, y);
}

unsafe fn show_at(s: &mut Surface, x: f64, y: f64) {
    if !s.confirmed
        && refresh_size(s)
        && x.is_finite()
        && y.is_finite()
        && (0.0..f64::from(s.width)).contains(&x)
        && (0.0..f64::from(s.height)).contains(&y)
        && gtk_widget_get_mapped(s.window) != 0
    {
        s.confirmed = true;
        place_menu(s, x, y);
    }
}

unsafe fn place_menu(s: &mut Surface, x: f64, y: f64) {
    let icon_x = (x as i32 - rows::HEIGHT / 2).clamp(0, (s.width - rows::HEIGHT).max(0));
    let top = (y as i32 - rows::HEIGHT / 2).clamp(0, (s.height - rows::HEIGHT).max(0));
    s.search_origin = (icon_x, top);
    gtk_fixed_move(s.fixed, s.search_entry, f64::from(icon_x), f64::from(top));
    gtk_fixed_move(s.fixed, s.search_button, f64::from(icon_x), f64::from(top));
    gtk_widget_show(s.search_button);
    (s.x, s.y) = rows::anchor(
        x as i32,
        y as i32,
        s.width,
        s.height,
        s.cards.len().min(rows::PAGE_SIZE),
    );
    s.positioned = true;
    popup_page(s);
    start_animation(s);
    gtk_layer_set_keyboard_mode(s.window, 1);
    gtk_widget_grab_focus(s.window);
}
unsafe extern "C" fn key(_: Ptr, key: u32, _: u32, _: u32, _: Ptr) -> i32 {
    if key == 0xff1b {
        quit("收到 Esc");
        return 1;
    }
    0
}
unsafe extern "C" fn released(gesture: Ptr, _: i32, x: f64, y: f64, data: Ptr) {
    let s = &*(data as *const Surface);
    if s.opened.elapsed() < Duration::from_millis(220) {
        return;
    }
    let target = gtk_widget_pick(s.window, x, y, 0);
    let over = |w| !target.is_null() && (target == w || gtk_widget_is_ancestor(target, w) != 0);
    if over(s.search_entry) || over(s.search_button) {
        return;
    }
    let button = gtk_gesture_single_get_current_button(gesture);
    if (1..=3).contains(&button) && (button != 1 || !s.cards.iter().any(|card| over(card.button))) {
        quit("收到关闭菜单的鼠标释放事件");
    }
}
unsafe extern "C" fn next_page(_: Ptr, dx: f64, dy: f64, data: Ptr) -> i32 {
    let s = &mut *(data as *mut Surface);
    let pages = s.cards.len().div_ceil(rows::PAGE_SIZE);
    if gtk_widget_get_visible(s.search_entry) != 0
        || pages <= 1
        || !s.positioned
        || s.last_scroll
            .is_some_and(|t| t.elapsed() < Duration::from_millis(240))
    {
        return 1;
    }
    let delta = if dy.abs() > 0.01 { dy } else { dx };
    if delta.abs() <= 0.01 {
        return 1;
    }
    let step = if delta < 0.0 { -1 } else { 1 };
    gtk_popover_popdown(s.popovers[s.page]);
    s.page = (s.page as isize + step).rem_euclid(pages as isize) as usize;
    s.last_scroll = Some(Instant::now());
    for card in s
        .cards
        .iter()
        .skip(s.page * rows::PAGE_SIZE)
        .take(rows::PAGE_SIZE)
    {
        gtk_widget_hide(card.button);
    }
    popup_page(s);
    start_animation(s);
    1
}
unsafe extern "C" fn activate_card(_: Ptr, data: Ptr) {
    launch(&*(data as *const Action));
    quit("已触发菜单项");
}
unsafe fn class(w: Ptr, name: &str) {
    gtk_widget_add_css_class(w, c(name).as_ptr());
}
// Boxes keep the GTK callback data at stable addresses.
#[allow(clippy::vec_box)]
struct App {
    instance: ipc::Instance,
    surface: Option<Box<Surface>>,
    actions: Vec<Box<Action>>,
}
impl App {
    unsafe fn build(&mut self, config: &MenuConfig) -> Result<(), &'static str> {
        let w = gtk_window_new();
        gtk_window_set_decorated(w, 0);
        gtk_window_set_resizable(w, 1);
        gtk_widget_set_focusable(w, 1);
        gtk_layer_init_for_window(w);
        gtk_layer_set_namespace(w, c("zekniri-menu").as_ptr());
        gtk_layer_set_layer(w, 3);
        gtk_layer_set_keyboard_mode(w, 0);
        for edge in 0..4 {
            gtk_layer_set_anchor(w, edge, 1);
        }
        gtk_layer_set_exclusive_zone(w, -1);
        let fixed = gtk_fixed_new();
        gtk_window_set_child(w, fixed);
        let search_button = gtk_button_new_from_icon_name(c("system-search-symbolic").as_ptr());
        class(search_button, "search-button");
        gtk_widget_set_size_request(search_button, rows::HEIGHT, rows::HEIGHT);
        gtk_widget_set_tooltip_text(search_button, c("搜索网页").as_ptr());
        let search_entry = gtk_entry_new();
        class(search_entry, "search-field");
        let engine_label = if config.search_engine == config::DEFAULT_ENGINE {
            "Bing"
        } else {
            &config.search_engine
        };
        gtk_entry_set_placeholder_text(
            search_entry,
            c(&format!("当前搜索:{engine_label}")).as_ptr(),
        );
        gtk_entry_set_icon_from_icon_name(search_entry, 0, c("system-search-symbolic").as_ptr());
        gtk_editable_set_width_chars(search_entry, 1);
        gtk_editable_set_max_width_chars(search_entry, 1);
        gtk_widget_set_size_request(search_entry, rows::HEIGHT, rows::HEIGHT);
        for widget in [search_button, search_entry] {
            gtk_widget_hide(widget);
            gtk_fixed_put(fixed, widget, 0.0, 0.0);
        }
        let mut s = Box::new(Surface {
            window: w,
            fixed,
            search_button,
            search_entry,
            search_engine: config.search_engine.clone(),
            search_origin: (0, 0),
            search_width: rows::HEIGHT,
            cards: Vec::new(),
            popovers: Vec::new(),
            page: 0,
            last_scroll: None,
            width: 0,
            height: 0,
            x: 0,
            y: 0,
            positioned: false,
            confirmed: false,
            last_probe: Instant::now(),
            probe_steps: 0,
            animation_start_us: None,
            row_frames: [None; rows::PAGE_SIZE],
            opened: Instant::now(),
        });
        for entries in config.entries.chunks(rows::PAGE_SIZE) {
            let model = page_model(entries);
            let menu = gtk_popover_menu_new_from_model(model);
            g_object_unref(model);
            class(menu, "zek-menu");
            gtk_popover_set_has_arrow(menu, 0);
            gtk_popover_set_autohide(menu, 0);
            gtk_popover_set_position(menu, 1); // GTK_POS_RIGHT
            gtk_widget_set_parent(menu, fixed);
            s.popovers.push(menu);
            for (index, entry) in entries.iter().enumerate() {
                let card = gtk_button_new();
                class(card, "card");
                gtk_widget_set_size_request(card, rows::WIDTH, rows::HEIGHT);
                gtk_widget_hide(card);
                gtk_widget_set_tooltip_text(card, c(&entry.title).as_ptr());
                gtk_widget_set_opacity(card, 0.0);
                let row = gtk_box_new(0, 5);
                gtk_widget_set_margin_start(row, 10);
                gtk_widget_set_margin_end(row, 10);
                gtk_widget_set_valign(row, 3);
                let icon = match &entry.action {
                    Action::App(_) => "apps-symbolic",
                    Action::Memo(p) if p.is_dir() => "folder-symbolic",
                    Action::Memo(_) => "document-edit-symbolic",
                    Action::None => "preferences-system-symbolic",
                };
                let number = gtk_image_new_from_icon_name(c(icon).as_ptr());
                gtk_image_set_pixel_size(number, 16);
                class(number, "card-index");
                let label = gtk_label_new(c(&entry.title).as_ptr());
                class(label, "card-label");
                gtk_label_set_xalign(label, 0.0);
                gtk_label_set_max_width_chars(label, 14);
                gtk_label_set_ellipsize(label, 3);
                gtk_box_append(row, number);
                gtk_widget_set_hexpand(label, 1);
                gtk_box_append(row, label);
                gtk_button_set_child(card, row);
                let mut action = Box::new(entry.action.clone());
                connect_action(
                    card,
                    "clicked",
                    activate_card,
                    (&mut *action as *mut Action).cast(),
                );
                self.actions.push(action);
                let slot = gtk_fixed_new();
                let gap = if index + 1 == entries.len() {
                    0
                } else {
                    rows::GAP
                };
                gtk_widget_set_size_request(slot, rows::WIDTH + rows::SLIDE, rows::HEIGHT + gap);
                gtk_fixed_put(slot, card, 0.0, 0.0);
                if gtk_popover_menu_add_child(menu, slot, c(&format!("row-{index}")).as_ptr()) == 0
                {
                    return Err("无法绑定弹出菜单的配置项");
                }
                s.cards.push(Card { slot, button: card });
            }
        }
        let ptr = (&mut *s as *mut Surface).cast();
        connect_action(search_button, "clicked", open_search, ptr);
        connect_action(search_entry, "activate", submit_search, ptr);
        let motion = gtk_event_controller_motion_new();
        gtk_event_controller_set_propagation_phase(motion, 1);
        for name in ["enter", "motion"] {
            signal(motion, name, pointer as *const (), ptr);
        }
        gtk_widget_add_controller(w, motion);
        let keyboard = gtk_event_controller_key_new();
        gtk_event_controller_set_propagation_phase(keyboard, 1);
        signal(keyboard, "key-pressed", key as *const (), ptr);
        gtk_widget_add_controller(w, keyboard);
        let scroll = gtk_event_controller_scroll_new(3);
        gtk_event_controller_set_propagation_phase(scroll, 1);
        signal(scroll, "scroll", next_page as *const (), ptr);
        gtk_widget_add_controller(w, scroll);
        let gesture = gtk_gesture_click_new();
        gtk_gesture_single_set_button(gesture, 0);
        signal(gesture, "released", released as *const (), ptr);
        gtk_widget_add_controller(w, gesture);
        self.surface = Some(s);
        signal(
            w,
            "close-request",
            close_window as *const (),
            std::ptr::null_mut(),
        );
        gtk_widget_realize(w);
        let renderer = gtk_native_get_renderer(w);
        if renderer.is_null()
            || g_type_check_instance_is_a(renderer, gsk_cairo_renderer_get_type()) != 0
        {
            return Err("无法创建 GSK GPU 渲染器，请检查 Vulkan/OpenGL 驱动和 GSK_RENDERER 设置");
        }
        Ok(())
    }
}
unsafe extern "C" fn tick(data: Ptr) -> i32 {
    let app = &mut *(data as *mut App);
    // Accept without reading: a connected client must never block the GTK thread.
    if let Ok((mut stream, _)) = app.instance.listener.accept() {
        let _ = stream.set_nonblocking(true);
        let mut buf = [0; 32];
        let _ = stream.read(&mut buf);
        quit("单实例套接字收到连接，关闭当前菜单");
        return 0;
    }
    update_placement(app);
    1
}

unsafe extern "C" fn first_frame(_: Ptr, _: Ptr, data: Ptr) -> i32 {
    update_placement(&mut *(data as *mut App));
    0
}

unsafe extern "C" fn close_window(_: Ptr, _: Ptr) -> i32 {
    quit("菜单窗口已关闭");
    1
}

unsafe fn refresh_size(s: &mut Surface) -> bool {
    let width = gtk_widget_get_width(s.window);
    let height = gtk_widget_get_height(s.window);
    if width <= 0 || height <= 0 {
        return false;
    }
    (s.width, s.height) = (width, height);
    true
}

// Visit each other output once, wrapping back to the compositor's initial
// choice before falling back. Coordinates never cross output-local spaces.
fn next_probe(current: u32, count: u32, steps: u32) -> Option<u32> {
    (count > 1 && current < count && steps < count).then(|| (current + 1) % count)
}

#[test]
fn probe_wraps_once_and_skips_single_output() {
    assert_eq!(next_probe(0, 1, 0), None);
    assert_eq!(next_probe(1, 3, 0), Some(2));
    assert_eq!(next_probe(2, 3, 1), Some(0));
    assert_eq!(next_probe(0, 3, 2), Some(1));
    assert_eq!(next_probe(1, 3, 3), None);
}

unsafe fn update_placement(app: &mut App) {
    let Some(s) = app.surface.as_deref_mut() else {
        return;
    };
    if gtk_widget_get_mapped(s.window) == 0 || s.confirmed || !refresh_size(s) {
        return;
    }
    let display = gdk_display_get_default();
    let native = gtk_native_get_surface(s.window);
    if native.is_null() {
        return;
    }
    let seat = gdk_display_get_default_seat(display);
    if !seat.is_null() {
        let device = gdk_seat_get_pointer(seat);
        let (mut x, mut y) = (0.0, 0.0);
        if !device.is_null()
            && gdk_surface_get_device_position(native, device, &mut x, &mut y, std::ptr::null_mut())
                != 0
        {
            show_at(s, x, y);
            if s.confirmed {
                return;
            }
        }
    }
    if s.positioned {
        return;
    }
    let monitors = gdk_display_get_monitors(display);
    let count = g_list_model_get_n_items(monitors);
    if count > 1 && s.probe_steps < count {
        // Allow Wayland's configure/enter events to arrive before remapping.
        if s.last_probe.elapsed() < Duration::from_millis(64) {
            return;
        }
        let current = gdk_display_get_monitor_at_surface(display, native);
        let index = (0..count).find(|&i| {
            let item = g_list_model_get_item(monitors, i);
            let matches = item == current;
            g_object_unref(item);
            matches
        });
        // Before wl_surface.enter the compositor's initial output may still be
        // unknown. Start at output zero instead of abandoning multi-screen probing.
        if let Some(next) = next_probe(index.unwrap_or(count - 1), count, s.probe_steps) {
            let target = g_list_model_get_item(monitors, next);
            s.probe_steps += 1;
            s.last_probe = Instant::now();
            gtk_layer_set_monitor(s.window, target);
            g_object_unref(target);
            return;
        }
    }
    place_menu(s, f64::from(s.width) / 2.0, f64::from(s.height) / 2.0);
}
unsafe fn start_animation(s: &mut Surface) {
    let clock = gtk_widget_get_frame_clock(s.window);
    if clock.is_null() {
        return;
    }
    s.row_frames.fill(None);
    if s.animation_start_us
        .replace(gdk_frame_clock_get_frame_time(clock))
        .is_none()
    {
        gtk_widget_add_tick_callback(s.window, Some(animate), (s as *mut Surface).cast(), None);
    }
}
unsafe extern "C" fn animate(_: Ptr, clock: Ptr, data: Ptr) -> i32 {
    let s = &mut *(data as *mut Surface);
    let Some(start) = s.animation_start_us else {
        return 0;
    };
    let elapsed = (gdk_frame_clock_get_frame_time(clock) - start).max(0) as f64 / 1000.0;
    if gtk_widget_get_visible(s.search_entry) != 0 {
        let progress = (elapsed / SEARCH_EXPAND_MS).clamp(0.0, 1.0);
        let eased = easing::ease_out_cubic(progress);
        let end_width = 300.min(s.width);
        let width = rows::HEIGHT + ((end_width - rows::HEIGHT) as f64 * eased).round() as i32;
        if width != s.search_width {
            let (left, top) = s.search_origin;
            let x_for = |w: i32| (left - (w - rows::HEIGHT) / 2).clamp(0, (s.width - w).max(0));
            if x_for(width) != x_for(s.search_width) {
                gtk_fixed_move(
                    s.fixed,
                    s.search_entry,
                    f64::from(x_for(width)),
                    f64::from(top),
                );
            }
            gtk_widget_set_size_request(s.search_entry, width, rows::HEIGHT);
            s.search_width = width;
        }
        if progress < 1.0 {
            return 1;
        }
        s.animation_start_us = None;
        return 0;
    }
    let begin = s.page * rows::PAGE_SIZE;
    let count = (s.cards.len() - begin).min(rows::PAGE_SIZE);
    for (index, card) in s.cards[begin..begin + count].iter().enumerate() {
        let progress =
            ((elapsed - index as f64 * ROW_STAGGER_MS) / ROW_DURATION_MS).clamp(0.0, 1.0);
        let eased = easing::ease_out_cubic(progress);
        if progress == 0.0 {
            continue;
        }
        let (x, _) = rows::position(0, (0, 0), eased);
        let opacity = if index == 0 {
            FIRST_ROW_ALPHA + (1.0 - FIRST_ROW_ALPHA) * eased
        } else {
            eased
        };
        let alpha = (opacity * 255.0).round() as u8;
        let last = s.row_frames[index];
        if last.map(|frame| frame.0) != Some(x) {
            gtk_fixed_move(card.slot, card.button, f64::from(x), 0.0);
        }
        if last.map(|frame| frame.1) != Some(alpha) {
            gtk_widget_set_opacity(card.button, f64::from(alpha) / 255.0);
        }
        if last.is_none() {
            gtk_widget_show(card.button);
        }
        s.row_frames[index] = Some((x, alpha));
    }
    if elapsed < ((count - 1) as f64 * ROW_STAGGER_MS + ROW_DURATION_MS) {
        return 1;
    }
    s.animation_start_us = None;
    0
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().any(|s| s == "--version") {
        println!("ZEK-menu {} (Rust)", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let Some(instance) = ipc::acquire()? else {
        eprintln!("ZEK-menu: 已向已有菜单发送关闭请求");
        return Ok(());
    };
    std::env::set_var("GDK_BACKEND", "wayland");
    let middle = std::env::args().any(|s| s == "--middle");
    let eligibility = std::thread::spawn(move || ipc::blocked_reason(middle));
    unsafe {
        if gtk_init_check() == 0 {
            return Err("无法连接 Wayland 显示服务".into());
        }
        if gtk_layer_is_supported() == 0 {
            return Err("合成器不支持 layer-shell".into());
        }
        let mut app = Box::new(App {
            instance,
            surface: None,
            actions: Vec::new(),
        });
        let display = gdk_display_get_default();
        let config = config::read();
        let provider = gtk_css_provider_new();
        gtk_css_provider_load_from_string(provider, c(include_str!("style.css")).as_ptr());
        gtk_style_context_add_provider_for_display(display, provider, 600);
        g_object_unref(provider);
        let monitors = gdk_display_get_monitors(display);
        if g_list_model_get_n_items(monitors) == 0 {
            return Err("没有可用显示器".into());
        }
        app.build(&config)?;
        // Prepare widgets and the GPU renderer during the policy check, but
        // never map an overlay until the check allows it.
        if let Some(reason) = eligibility.join().map_err(|_| "窗口状态查询中断")? {
            eprintln!("ZEK-menu: {reason}");
            return Ok(());
        }
        let data = (&mut *app as *mut App).cast();
        if let Some(s) = &mut app.surface {
            s.opened = Instant::now();
            s.last_probe = s.opened;
            gtk_widget_add_tick_callback(s.window, Some(first_frame), data, None);
            gtk_widget_show(s.window);
        }
        g_timeout_add(32, Some(tick), data);
        while !QUIT.get() {
            g_main_context_iteration(std::ptr::null_mut(), 1);
        }
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("ZEK-menu: {e}");
        std::process::exit(1);
    }
}
