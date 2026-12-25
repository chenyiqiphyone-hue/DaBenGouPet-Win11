#![recursion_limit = "256"]

mod config;
mod input_hook;
mod privacy;
mod tray;
#[cfg(windows)]
mod windows_display;

use config::{
    load_settings, normalize_keyboard_layout, normalize_keyboard_orientation,
    normalize_tail_key_ids, normalize_tail_key_mode, save_settings, set_windows_autostart,
    AppSettings,
};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, Size, State};

pub const BASE_WIDTH: f64 = 420.0;
pub const BASE_HEIGHT: f64 = 420.0;
pub const BASE_WIDTH_108: f64 = 540.0;
pub const BASE_HEIGHT_108: f64 = 456.0;
pub const MIN_WINDOW_WIDTH: f64 = 100.0;
pub const MIN_WINDOW_HEIGHT: f64 = 100.0;

pub fn base_dimensions(layout: &str) -> (f64, f64) {
    if layout == "108" {
        (BASE_WIDTH_108, BASE_HEIGHT_108)
    } else {
        (BASE_WIDTH, BASE_HEIGHT)
    }
}

pub fn window_dimensions(layout: &str, scale: f64) -> (f64, f64) {
    let (bw, bh) = base_dimensions(layout);
    let s = scale.clamp(0.20, 1.50);
    let (min_w, min_h) = (MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT);
    (
        (bw * s).round().max(min_w),
        (bh * s).round().max(min_h),
    )
}

/// Clamps a dragged pet window's top-left physical position against the virtual desktop bounds
/// while explicitly allowing the transparent headspace above the cat's ears (~17% of window height)
/// to slide above the screen top edge (`y < v_top`), so the cat itself can reach the very top bezel
/// without ever getting lost off-screen.
fn clamp_pet_drag_position(
    x: i32,
    y: i32,
    win_w: i32,
    win_h: i32,
    v_left: i32,
    v_top: i32,
    v_width: i32,
    v_height: i32,
) -> (i32, i32) {
    let v_right = v_left + v_width.max(320);
    let v_bottom = v_top + v_height.max(240);

    // Transparent visual padding around the cat/keyboard inside the window:
    // ~17% empty air above the ears/headset, ~10% side margins, ~8% below keyboard.
    let top_headroom = ((win_h as f64) * 0.17).round() as i32;
    let side_margin = ((win_w as f64) * 0.10).round() as i32;
    let min_visible_h = ((win_h as f64) * 0.68).round() as i32;

    let min_x = v_left - side_margin;
    let max_x = (v_right - win_w + side_margin).max(min_x);
    let min_y = v_top - top_headroom;
    let max_y = (v_bottom - min_visible_h).max(min_y);

    (x.clamp(min_x, max_x), y.clamp(min_y, max_y))
}

fn resize_window_anchored_bottom_right(
    win: &tauri::WebviewWindow,
    layout: &str,
    scale: f64,
) -> Option<(i32, i32)> {
    let (new_w, new_h) = window_dimensions(layout, scale);
    #[cfg(windows)]
    {
        let preferred = win
            .state::<AppState>()
            .settings
            .lock()
            .unwrap()
            .windows_display_id
            .clone();
        if let Some(id) = preferred.as_deref() {
            return windows_display::resize_pinned(win, id, new_w, new_h);
        }
    }
    let sf = win.scale_factor().unwrap_or(1.0);

    let old_pos = win.outer_position().ok();
    let old_size = win.outer_size().ok();
    let _ = win.set_size(Size::Logical(LogicalSize::new(new_w, new_h)));

    if let (Some(pos), Some(sz)) = (old_pos, old_size) {
        let new_pw = (new_w * sf).round() as i32;
        let new_ph = (new_h * sf).round() as i32;
        let (new_x, new_y) = (
            pos.x + sz.width as i32 - new_pw,
            pos.y + sz.height as i32 - new_ph,
        );
        if new_x != pos.x || new_y != pos.y {
            let _ = win.set_position(PhysicalPosition::new(new_x, new_y));
        }
        return Some((new_x, new_y));
    }
    None
}

pub fn is_pet_visible(app: &AppHandle) -> bool {
    app.get_webview_window("main")
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(true)
}

pub fn set_pet_visible(app: &AppHandle, visible: bool) {
    let on_top = app
        .state::<AppState>()
        .settings
        .lock()
        .unwrap()
        .always_on_top;

    if let Some(win) = app.get_webview_window("main") {
        if visible {
            let _ = win.show();
            #[cfg(windows)]
            if on_top {
                win_gentle_reassert_topmost(&win);
            }
        } else {
            let _ = win.hide();
        }
    }
}

pub fn set_pet_always_on_top(app: &AppHandle, on_top: bool) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_always_on_top(on_top);
    }
}

pub struct AppState {
    pub settings: Arc<Mutex<AppSettings>>,
    pub menu_open: Arc<AtomicBool>,
    pub menu_creating: Arc<AtomicBool>,
    pub menu_opened_at: Arc<Mutex<Instant>>,
    pub dragging: Arc<AtomicBool>,
    pub paused_guard: Arc<AtomicBool>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct WindowCursorInfo {
    rel_x: f64,
    rel_y: f64,
    inside_window: bool,
    over_cat: bool,
    alt_override: bool,
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> AppSettings {
    state.settings.lock().unwrap().clone()
}


#[tauri::command]
fn bigdumbdog_kiss(app:AppHandle){let _=app.emit("bigdumbdog-kiss",());}

#[tauri::command]
fn bigdumbdog_jump(app:AppHandle){let _=app.emit("bigdumbdog-jump",());}

#[tauri::command]
fn update_settings(app: AppHandle, state: State<'_, AppState>, mut patch: AppSettings) -> AppSettings {
    patch.render_mode = "2d".to_string();
    patch.sound_enabled = false;
    patch.show_key_bubbles = false;
    patch.keyboard_layout = "65".to_string();
    patch.tail_key_mode = "off".to_string();
    patch.headphone_mode = "off".to_string();
    state.paused_guard.store(patch.listening_paused,Ordering::SeqCst);
    input_hook::set_hooks_paused(patch.listening_paused);
    patch.jump_interval_minutes=patch.jump_interval_minutes.clamp(1,1440);
    patch.kiss_interval_minutes=patch.kiss_interval_minutes.clamp(1,1440);
    patch.jump_repeats=patch.jump_repeats.clamp(1,10);
    patch.kiss_repeats=patch.kiss_repeats.clamp(1,10);
    patch.scale = patch.scale.clamp(0.20, 1.50);
    patch.keyboard_layout = normalize_keyboard_layout(&patch.keyboard_layout);
    patch.keyboard_orientation = normalize_keyboard_orientation(&patch.keyboard_orientation);
    patch.tail_key_mode = normalize_tail_key_mode(&patch.tail_key_mode);
    patch.tail_key_ids = normalize_tail_key_ids(&patch.tail_key_ids);
    patch.render_mode = config::normalize_render_mode(&patch.render_mode);
    patch.collar_color = config::normalize_collar_color(&patch.collar_color);
    patch.headphone_mode = config::normalize_headphone_mode(&patch.headphone_mode);

    let (prev_autostart, prev_scale, prev_layout) = {
        let s = state.settings.lock().unwrap();
        (
            s.autostart,
            s.scale,
            s.keyboard_layout.clone(),
        )
    };
    if patch.autostart != prev_autostart {
        if set_windows_autostart(patch.autostart).is_err() {
            patch.autostart = prev_autostart;
        }
    }


    let size_changed = (patch.scale - prev_scale).abs() > 0.005 || patch.keyboard_layout != prev_layout;
    set_pet_always_on_top(&app, patch.always_on_top);
    if let Some(win) = app.get_webview_window("main") {
        if size_changed {
            if let Some((nx, ny)) =
                resize_window_anchored_bottom_right(&win, &patch.keyboard_layout, patch.scale)
            {
                patch.x = Some(nx);
                patch.y = Some(ny);
            }
        }
    }

    {
        let mut s = state.settings.lock().unwrap();
        #[cfg(windows)]
        {
            patch.windows_display_id = s.windows_display_id.clone();
            if !size_changed {
                patch.x = s.x;
                patch.y = s.y;
            }
        }
        *s = patch.clone();
        save_settings(&s);
    }
    let _ = app.emit("kuro-settings", patch.clone());
    if size_changed {
        reposition_context_menu_if_open(&app);
    }
    patch
}

const SIDE_MENU_LOGICAL_W: f64 = 304.0;

/// Computes a non-overlapping physical position `(mx, my)` for the floating menu popover
/// beside the cat window: prefers LEFT (since the cat defaults to bottom-right), then RIGHT,
/// then ABOVE, never covering the cat when screen space allows.
fn compute_side_menu_pos(
    pet_rect: (i32, i32, i32, i32),
    work_area: (i32, i32, i32, i32),
    menu_size: (i32, i32),
    gap: i32,
    pad: i32,
) -> (i32, i32) {
    let (px, py, pw, ph) = pet_rect;
    let (wx, wy, ww, wh) = work_area;
    let (mw, mh) = menu_size;

    let min_x = wx + pad;
    let max_x = (wx + ww - mw - pad).max(min_x);
    let min_y = wy + pad;
    let max_y = (wy + wh - mh - pad).max(min_y);

    let space_left = (px - gap) - min_x;
    let space_right = (wx + ww - pad) - (px + pw + gap);

    if space_left >= mw {
        let mx = px - mw - gap;
        let my = (py + ph - mh).clamp(min_y, max_y);
        return (mx.clamp(min_x, max_x), my);
    }
    if space_right >= mw {
        let mx = px + pw + gap;
        let my = (py + ph - mh).clamp(min_y, max_y);
        return (mx.clamp(min_x, max_x), my);
    }

    // Tight horizontal screen fallback: try placing directly above the cat
    let space_above = (py - gap) - min_y;
    if space_above >= mh {
        let mx = (px + (pw - mw) / 2).clamp(min_x, max_x);
        let my = (py - mh - gap).clamp(min_y, max_y);
        return (mx, my);
    }

    // Last resort on very small viewports: pick side with more space, clamped on-screen
    let mx = if space_left >= space_right { min_x } else { max_x };
    let my = (py + ph - mh).clamp(min_y, max_y);
    (mx, my)
}

fn current_pet_rect_and_monitor(app: &AppHandle) -> Option<((i32, i32, i32, i32), (i32, i32, i32, i32), f64)> {
    let main_win = app.get_webview_window("main")?;
    let sf = main_win.scale_factor().unwrap_or(1.0);

    let pet_rect = match (main_win.outer_position().ok(), main_win.outer_size().ok()) {
        (Some(p), Some(sz)) => Some((p.x, p.y, sz.width as i32, sz.height as i32)),
        _ => None,
    };

    let pet_rect = pet_rect?;
    let monitor = main_win
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| main_win.primary_monitor().ok().flatten());

    let work_area = if let Some(mon) = monitor {
        let mp = mon.position();
        let ms = mon.size();
        let taskbar_margin = (46.0 * sf).round() as i32;
        (mp.x, mp.y, ms.width as i32, (ms.height as i32 - taskbar_margin).max(320))
    } else {
        (0, 0, (1920.0 * sf).round() as i32, (1030.0 * sf).round() as i32)
    };

    Some((pet_rect, work_area, sf))
}

fn side_menu_geometry(app: &AppHandle) -> Option<(i32, i32, f64, f64)> {
    let (pet_rect, work_area, sf) = current_pet_rect_and_monitor(app)?;
    let mon_logical_h = work_area.3 as f64 / sf.max(0.5);
    let menu_logical_h = (mon_logical_h - 24.0).clamp(360.0, 688.0);
    let mw = (SIDE_MENU_LOGICAL_W * sf).round() as i32;
    let mh = (menu_logical_h * sf).round() as i32;
    let gap = (10.0 * sf).round() as i32;
    let pad = (10.0 * sf).round() as i32;
    let (mx, my) = compute_side_menu_pos(pet_rect, work_area, (mw, mh), gap, pad);
    Some((mx, my, SIDE_MENU_LOGICAL_W, menu_logical_h))
}

fn reposition_context_menu_if_open(app: &AppHandle) {
    let Some(menu_win) = app.get_webview_window("menu") else {
        return;
    };
    if !menu_win.is_visible().unwrap_or(false) {
        return;
    }
    if let Some((mx, my, lw, lh)) = side_menu_geometry(app) {
        let _ = menu_win.set_size(Size::Logical(LogicalSize::new(lw, lh)));
        let _ = menu_win.set_position(PhysicalPosition::new(mx, my));
    }
}

#[cfg(windows)]
fn win_is_menu_still_focused(menu_win: &tauri::WebviewWindow) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsChild};
    let Ok(raw_hwnd) = menu_win.hwnd() else {
        return false;
    };
    let menu_hwnd = raw_hwnd.0 as windows_sys::Win32::Foundation::HWND;
    if menu_hwnd.is_null() {
        return false;
    }
    let fg = unsafe { GetForegroundWindow() };
    if fg.is_null() {
        return false;
    }
    fg == menu_hwnd || unsafe { IsChild(menu_hwnd, fg) != 0 }
}

/// IMPORTANT: Must be `async fn` so Tauri executes it off the Windows UI main thread!
/// Calling `WebviewWindowBuilder::build()` inside a synchronous `#[tauri::command]`
/// deadlocks the Windows WebView2 / tao event loop (freezing right-click, left-drag, and tray exit).
#[tauri::command]
async fn open_context_menu(app: AppHandle) -> Result<(), String> {
    let Some((mx, my, lw, lh)) = side_menu_geometry(&app) else {
        return Err("side_menu_geometry returned None".into());
    };

    struct ResetFlag(Arc<AtomicBool>);
    impl Drop for ResetFlag {
        fn drop(&mut self) {
            self.0.store(false, Ordering::Release);
        }
    }

    let menu_win = if let Some(existing) = app.get_webview_window("menu") {
        existing
    } else {
        let creating_flag = app.state::<AppState>().menu_creating.clone();
        if creating_flag
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Ok(());
        }
        let _reset_guard = ResetFlag(creating_flag);

        // Re-check after acquiring creation guard in case a concurrent call just finished.
        if let Some(existing) = app.get_webview_window("menu") {
            existing
        } else {
            let use_transparent = true;

            let created = match tauri::WebviewWindowBuilder::new(
                &app,
                "menu",
                tauri::WebviewUrl::App("menu.html".into()),
            )
            .title("今天笨了吗？ · 设置")
            .inner_size(lw, lh)
            .decorations(false)
            .resizable(false)
            .transparent(use_transparent)
            .shadow(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .visible(false)
            // MUST match `tauri.conf.json` main window's `additionalBrowserArgs` identically;
            // otherwise Windows WebView2 rejects creating a 2nd window in the same userDataFolder
            // with HRESULT 0x8007139F (ERROR_INVALID_STATE)!
            .additional_browser_args("--autoplay-policy=no-user-gesture-required")
            .build()
            {
                Ok(w) => w,
                Err(err) => {
                    eprintln!("[kurocat] open_context_menu: failed to build menu window: {err}");
                    return Err(err.to_string());
                }
            };

            let app_ev = app.clone();
            created.on_window_event(move |event| match event {
                tauri::WindowEvent::Focused(false) => {
                    let state = app_ev.state::<AppState>();
                    let elapsed = state.menu_opened_at.lock().unwrap().elapsed();
                    if elapsed >= Duration::from_millis(360) {
                        if let Some(w) = app_ev.get_webview_window("menu") {
                            #[cfg(windows)]
                            if win_is_menu_still_focused(&w) {
                                return;
                            }
                            let _ = w.hide();
                        }
                        state.menu_open.store(false, Ordering::Relaxed);
                    }
                }
                tauri::WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    if let Some(w) = app_ev.get_webview_window("menu") {
                        let _ = w.hide();
                    }
                    app_ev
                        .state::<AppState>()
                        .menu_open
                        .store(false, Ordering::Relaxed);
                }
                _ => {}
            });
            created
        }
    };

    let state = app.state::<AppState>();
    *state.menu_opened_at.lock().unwrap() = Instant::now();
    state.menu_open.store(true, Ordering::Relaxed);

    let _ = menu_win.set_size(Size::Logical(LogicalSize::new(lw, lh)));
    let _ = menu_win.set_position(PhysicalPosition::new(mx, my));
    let _ = menu_win.set_always_on_top(true);
    let _ = menu_win.show();
    let _ = menu_win.set_focus();
    let _ = app.emit("kuro-menu-opened", ());
    Ok(())
}

#[tauri::command]
fn close_context_menu(app: AppHandle) {
    if let Some(menu_win) = app.get_webview_window("menu") {
        let _ = menu_win.hide();
    }
    app.state::<AppState>()
        .menu_open
        .store(false, Ordering::Relaxed);
}

#[tauri::command]
fn set_dragging(state: State<'_, AppState>, dragging: bool) {
    state.dragging.store(dragging, Ordering::Relaxed);
}

/// Native 120Hz unclamped pointer drag on Windows:
/// Bypasses Windows' `WM_NCLBUTTONDOWN(HTCAPTION)` titlebar drag loop so Aero Snap never fights
/// the user and the transparent headspace above the cat's ears can smoothly slide above `y = 0`,
/// allowing the cat itself to reach the very top edge of any monitor cleanly.
/// Returns `true` when handled natively (Windows); `false` on other platforms so the frontend
/// falls back to Tauri's `startDragging()`.
#[tauri::command]
async fn start_pet_drag(app: AppHandle) -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::POINT;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetCursorPos, GetSystemMetrics, SetWindowPos, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
            SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
        };

        let Some(win) = app.get_webview_window("main") else {
            return false;
        };
        let hwnd_raw: isize = match win.hwnd() {
            Ok(h) => h.0 as isize,
            Err(_) => return false,
        };
        let (start_wx, start_wy, win_w, win_h) = {
            let Ok(pos) = win.outer_position() else {
                return false;
            };
            let Ok(sz) = win.outer_size() else {
                return false;
            };
            (pos.x, pos.y, sz.width as i32, sz.height as i32)
        };

        let mut start_pt = POINT { x: 0, y: 0 };
        if unsafe { GetCursorPos(&mut start_pt) } == 0 {
            return false;
        }
        let offset_x = start_pt.x - start_wx;
        let offset_y = start_pt.y - start_wy;

        let state = app.state::<AppState>();
        state.dragging.store(true, Ordering::Relaxed);
        let dragging_flag = state.dragging.clone();

        let _ = tauri::async_runtime::spawn_blocking(move || {
            let mut last_x = start_wx;
            let mut last_y = start_wy;
            let hwnd = hwnd_raw as windows_sys::Win32::Foundation::HWND;

            loop {
                let lbtn_down = unsafe { (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0 };
                if !lbtn_down {
                    break;
                }
                let mut pt = POINT { x: 0, y: 0 };
                if unsafe { GetCursorPos(&mut pt) } != 0 {
                    let (v_left, v_top, v_w, v_h) = unsafe {
                        (
                            GetSystemMetrics(SM_XVIRTUALSCREEN),
                            GetSystemMetrics(SM_YVIRTUALSCREEN),
                            GetSystemMetrics(SM_CXVIRTUALSCREEN),
                            GetSystemMetrics(SM_CYVIRTUALSCREEN),
                        )
                    };
                    let (nx, ny) = clamp_pet_drag_position(
                        pt.x - offset_x,
                        pt.y - offset_y,
                        win_w,
                        win_h,
                        v_left,
                        v_top,
                        v_w,
                        v_h,
                    );
                    if nx != last_x || ny != last_y {
                        last_x = nx;
                        last_y = ny;
                        {
                            unsafe {
                                SetWindowPos(
                                    hwnd,
                                    std::ptr::null_mut(),
                                    nx,
                                    ny,
                                    0,
                                    0,
                                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                                );
                            }
                        }
                    }
                }
                std::thread::sleep(Duration::from_millis(8));
            }
            dragging_flag.store(false, Ordering::Relaxed);
        })
        .await;

        save_window_pos(app);
        true
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        false
    }
}

#[tauri::command]
#[cfg(windows)]
fn save_window_pos(app: AppHandle) {
    if let Some(position) = app
        .get_webview_window("main")
        .and_then(|win| win.outer_position().ok())
    {
        windows_display::remember_dragged_position(&app, position);
    }
}

#[tauri::command]
fn reset_position(app: AppHandle) {
    reset_window_position(&app);
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

pub fn reset_window_position(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        #[cfg(windows)]
        if windows_display::reset_position(app, &win) {
            return;
        }
        let size = win.outer_size().unwrap_or(tauri::PhysicalSize::new(420, 440));
        let sf = win.scale_factor().unwrap_or(1.0);
        let (w_px, h_px) = (size.width as i32, size.height as i32);

        let (target_x, target_y) = default_bottom_right_position(w_px, h_px, sf);
            let _ = win.set_position(PhysicalPosition::new(target_x, target_y));

        let state = app.state::<AppState>();
        let mut s = state.settings.lock().unwrap();
        s.x = Some(target_x);
        s.y = Some(target_y);
        save_settings(&s);
    }
}

#[cfg(windows)]
fn default_bottom_right_position(win_w: i32, win_h: i32, _scale_factor: f64) -> (i32, i32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
    unsafe {
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        ((sw - win_w - 28).max(20), (sh - win_h - 68).max(20))
    }
}

#[cfg(windows)]
fn get_cursor_pos(_scale_factor: f64) -> Option<(i32, i32)> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut pt) != 0 {
            Some((pt.x, pt.y))
        } else {
            None
        }
    }
}

#[cfg(windows)]
fn win_is_click_through(win: &tauri::WebviewWindow) -> Option<bool> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, GWL_EXSTYLE, WS_EX_TRANSPARENT,
    };
    let hwnd = win.hwnd().ok()?.0 as windows_sys::Win32::Foundation::HWND;
    let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
    Some((ex & (WS_EX_TRANSPARENT as isize)) != 0)
}

#[cfg(windows)]
fn win_force_click_through(win: &tauri::WebviewWindow, ignore: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WS_EX_LAYERED, WS_EX_TRANSPARENT,
    };
    let Ok(raw_hwnd) = win.hwnd() else {
        return;
    };
    let hwnd = raw_hwnd.0 as windows_sys::Win32::Foundation::HWND;
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let new_ex = if ignore {
            ex | (WS_EX_TRANSPARENT as isize) | (WS_EX_LAYERED as isize)
        } else {
            ex & !(WS_EX_TRANSPARENT as isize)
        };
        if new_ex != ex {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_ex);
            let _ = SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }
}

#[cfg(windows)]
fn win_foreground_hwnd() -> windows_sys::Win32::Foundation::HWND {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    unsafe { GetForegroundWindow() }
}

#[cfg(windows)]
fn win_is_topmost(hwnd: windows_sys::Win32::Foundation::HWND) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, GWL_EXSTYLE, WS_EX_TOPMOST,
    };
    if hwnd.is_null() {
        return false;
    }
    let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
    (ex & (WS_EX_TOPMOST as isize)) != 0
}

#[cfg(windows)]
fn win_is_iconic(hwnd: windows_sys::Win32::Foundation::HWND) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::IsIconic;
    if hwnd.is_null() {
        return false;
    }
    unsafe { IsIconic(hwnd) != 0 }
}

#[cfg(windows)]
fn win_is_ignored_shell_window(hwnd: windows_sys::Win32::Foundation::HWND) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetClassNameW;
    let mut buf = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len <= 0 {
        return false;
    }
    let class_name = String::from_utf16_lossy(&buf[..len as usize]);
    matches!(
        class_name.as_str(),
        "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "Progman"
            | "WorkerW"
            | "Windows.UI.Core.CoreWindow"
            | "XamlExplorerHostIslandWindow"
            | "MultitaskingViewFrame"
            | "TaskListThumbnailWnd"
    )
}

#[cfg(windows)]
fn win_rects_overlap(
    a: windows_sys::Win32::Foundation::HWND,
    b: windows_sys::Win32::Foundation::HWND,
) -> bool {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect;
    let mut ra = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let mut rb = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    unsafe {
        if GetWindowRect(a, &mut ra) == 0 || GetWindowRect(b, &mut rb) == 0 {
            return true;
        }
    }
    ra.left < rb.right && ra.right > rb.left && ra.top < rb.bottom && ra.bottom > rb.top
}

/// Inspired by BongoCat ADR-0096: determine whether the foreground window is
/// currently stacked above our pet window in Windows Z-order using early-exit
/// synchronous EnumWindows (covering both WS_EX_TOPMOST fullscreen windows and
/// Shell-elevated borderless / FSO fullscreen windows on any monitor).
#[cfg(windows)]
fn win_window_is_above(
    candidate: windows_sys::Win32::Foundation::HWND,
    model: windows_sys::Win32::Foundation::HWND,
) -> bool {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::EnumWindows;

    if candidate.is_null() || model.is_null() || candidate == model {
        return false;
    }
    if win_is_ignored_shell_window(candidate) || !win_rects_overlap(candidate, model) {
        return false;
    }

    #[repr(C)]
    struct OrderCtx {
        candidate: HWND,
        model: HWND,
        candidate_above: bool,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam as *mut OrderCtx);
        if hwnd == ctx.candidate {
            ctx.candidate_above = true;
            0
        } else if hwnd == ctx.model {
            0
        } else {
            1
        }
    }

    let mut ctx = OrderCtx {
        candidate,
        model,
        candidate_above: false,
    };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), (&mut ctx as *mut OrderCtx) as LPARAM);
    }
    ctx.candidate_above
}

#[cfg(windows)]
pub fn win_gentle_reassert_topmost(win: &tauri::WebviewWindow) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    };
    let Ok(raw_hwnd) = win.hwnd() else {
        return;
    };
    let hwnd = raw_hwnd.0 as windows_sys::Win32::Foundation::HWND;
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

fn is_over_interactive_silhouette(rx: f64, ry: f64, is_108: bool) -> (bool, bool) {
    // Same scene transform as BigDumbDogRenderer, rather than the old centered cat oval.
    let (w,h) = if is_108 {(540.0,456.0)} else {(420.0,420.0)};
    let x=rx*w/1.75;
    let y=ry*h/1.75;
    let ellipse=|cx:f64,cy:f64,a:f64,b:f64| ((x-cx)/a).powi(2)+((y-cy)/b).powi(2)<=1.0;
    let over_cat=ellipse(120.0,120.0,118.0,118.0);
    let over_desk=x>=0.0&&x<=240.0&&y>=129.0+x*68.0/240.0&&y<=240.0;
    (over_cat || over_desk, over_cat)
}

fn start_hit_test_loop(
    app: AppHandle,
    settings: Arc<Mutex<AppSettings>>,
    menu_open: Arc<AtomicBool>,
    dragging: Arc<AtomicBool>,
    paused_guard: Arc<AtomicBool>,
) {
    std::thread::spawn(move || {
        let mut last_ignore: Option<bool> = None;
        let mut last_cursor: (i32, i32) = (i32::MIN, i32::MIN);
        let mut last_over_cat = false;
        let mut last_inside_pet = false;
        let mut last_alt_override = false;
        let mut last_effective_locked = false;
        let mut last_cursor_emit = Instant::now() - Duration::from_secs(1);
        let mut sleep_ms: u64 = 25;
        #[cfg(windows)]
        let mut drift_ticks: u8 = 0;
        #[cfg(windows)]
        let mut last_drift_check = Instant::now() - Duration::from_secs(1);
        #[cfg(windows)]
        let mut last_fg_hwnd: isize = 0;
        #[cfg(windows)]
        let mut last_topmost_check = Instant::now() - Duration::from_secs(1);
        #[cfg(windows)]
        let mut last_enum_check = Instant::now() - Duration::from_secs(2);
        #[cfg(windows)]
        let mut fg_just_changed = false;
        #[cfg(windows)]
        let mut fg_above_attempts: u8 = 0;
        #[cfg(windows)]
        let mut last_topmost_reassert = Instant::now() - Duration::from_secs(5);

        loop {
            std::thread::sleep(Duration::from_millis(sleep_ms));

            if paused_guard.load(Ordering::Relaxed) {
                sleep_ms = 120;
                continue;
            }
            let Some(win) = app.get_webview_window("main") else {
                sleep_ms = 120;
                continue;
            };
            if !win.is_visible().unwrap_or(false) {
                sleep_ms = 120;
                continue;
            }
            let sf = win.scale_factor().unwrap_or(1.0);
            let Some((cx, cy)) = get_cursor_pos(sf) else {
                continue;
            };

            let (win_x, win_y, w, h) = {
                let Ok(pos) = win.outer_position() else {
                    continue;
                };
                let Ok(size) = win.outer_size() else {
                    continue;
                };
                (pos.x, pos.y, size.width.max(1) as f64, size.height.max(1) as f64)
            };
            let rx = (cx - win_x) as f64 / w;
            let ry = (cy - win_y) as f64 / h;
            let inside = rx >= 0.0 && rx <= 1.0 && ry >= 0.0 && ry <= 1.0;
            let (locked, always_on_top, is_108, cur_scale) = {
                let s = settings.lock().unwrap();
                (
                    s.click_through_locked,
                    s.always_on_top,
                    s.keyboard_layout == "108",
                    s.scale.clamp(0.20, 1.50),
                )
            };
            let layout_str = if is_108 { "108" } else { "65" };

            let is_menu = menu_open.load(Ordering::Relaxed);
            let is_drag = dragging.load(Ordering::Relaxed);

            // Continuous ADR-0096-style Windows Z-order guard for borderless & FSO fullscreen games:
            // - Checks O(1) topmost flag every ~200ms (or promptly ~50ms after foreground switch)
            // - Runs EnumWindows immediately on foreground switches and every ~900ms steady-state
            //   instead of every 150ms, saving CPU during active gameplay.
            #[cfg(windows)]
            if always_on_top && !is_menu && !is_drag {
                let fg_raw = win_foreground_hwnd();
                let fg_id = fg_raw as isize;
                if fg_id != last_fg_hwnd {
                    last_fg_hwnd = fg_id;
                    fg_above_attempts = 0;
                    fg_just_changed = true;
                }
                let need_check =
                    fg_just_changed || last_topmost_check.elapsed() >= Duration::from_millis(200);
                if need_check {
                    let run_enum = fg_just_changed
                        || fg_above_attempts > 0
                        || last_enum_check.elapsed() >= Duration::from_millis(900);
                    fg_just_changed = false;
                    last_topmost_check = Instant::now();
                    let our_hwnd_opt = {
                        win.hwnd()
                            .ok()
                            .map(|h| h.0 as windows_sys::Win32::Foundation::HWND)
                    };
                    if let Some(our_hwnd) = our_hwnd_opt {
                        if !win_is_iconic(our_hwnd) {
                            let lost_topmost = !win_is_topmost(our_hwnd);
                            let fg_above = if !lost_topmost
                                && run_enum
                                && !fg_raw.is_null()
                                && fg_raw != our_hwnd
                            {
                                last_enum_check = Instant::now();
                                win_window_is_above(fg_raw, our_hwnd)
                            } else {
                                false
                            };

                            if !lost_topmost && !fg_above {
                                if run_enum {
                                    fg_above_attempts = 0;
                                }
                            } else if lost_topmost {
                                if last_topmost_reassert.elapsed() >= Duration::from_millis(250) {
                                    {
                                        let app_for_top = app.clone();
                                        let _ = app.run_on_main_thread(move || {
                                            if let Some(w) = app_for_top.get_webview_window("main") {
                                                if w.is_visible().unwrap_or(false) {
                                                    win_gentle_reassert_topmost(&w);
                                                }
                                            }
                                        });
                                    }
                                    last_topmost_reassert = Instant::now();
                                }
                            } else if fg_above_attempts < 3 {
                                let cooldown = match fg_above_attempts {
                                    0 => Duration::from_millis(0),
                                    1 => Duration::from_millis(350),
                                    _ => Duration::from_millis(900),
                                };
                                if last_topmost_reassert.elapsed() >= cooldown {
                                    {
                                        let app_for_top = app.clone();
                                        let _ = app.run_on_main_thread(move || {
                                            if let Some(w) = app_for_top.get_webview_window("main") {
                                                if w.is_visible().unwrap_or(false) {
                                                    win_gentle_reassert_topmost(&w);
                                                }
                                            }
                                        });
                                    }
                                    last_topmost_reassert = Instant::now();
                                    fg_above_attempts = fg_above_attempts.saturating_add(1);
                                }
                            }
                        }
                    }
                }
            } else {
                fg_just_changed = false;
                fg_above_attempts = 0;
            }
            let alt_override = input_hook::is_alt_pressed();
            let effective_locked = locked && !alt_override;

            // Map window-relative (rx, ry) into exact pet-local (pet_rx, pet_ry),
            // since at small scales (20%..90%) the pet is anchored bottom-right inside a min-safe menu window!
            let (bw, bh) = base_dimensions(layout_str);
            let win_log_w = (w / sf).max(1.0);
            let win_log_h = (h / sf).max(1.0);
            let pet_w_frac = ((bw * cur_scale) / win_log_w).clamp(0.05, 1.0);
            let pet_h_frac = ((bh * cur_scale) / win_log_h).clamp(0.05, 1.0);
            let pet_x0 = 1.0 - pet_w_frac;
            let pet_y0 = 1.0 - pet_h_frac;
            let pet_rx = (rx - pet_x0) / pet_w_frac;
            let pet_ry = (ry - pet_y0) / pet_h_frac;
            let inside_pet = pet_rx >= 0.0 && pet_rx <= 1.0 && pet_ry >= 0.0 && pet_ry <= 1.0;

            let (over_interactive, raw_over_cat) = if inside_pet {
                is_over_interactive_silhouette(pet_rx, pet_ry, is_108)
            } else {
                (false, false)
            };
            // While click-through is locked (and Alt is not held), suppress petting hover so users
            // aren't misled by squinting eyes when the cat is intentionally click-through.
            let over_cat = if effective_locked { false } else { raw_over_cat };


            let should_ignore = if is_drag {
                false
            } else if effective_locked {
                true
            } else {
                !over_interactive
            };

            if last_ignore != Some(should_ignore) {
                    let _ = win.set_ignore_cursor_events(should_ignore);
                last_ignore = Some(should_ignore);
                #[cfg(windows)]
                {
                    drift_ticks = 0;
                }
            } else {
                // Self-heal Windows WS_EX_TRANSPARENT if DWM / Wallpaper Engine / Show-Desktop drifted it
                #[cfg(windows)]
                if inside || last_drift_check.elapsed() >= Duration::from_millis(250) {
                    last_drift_check = Instant::now();
                    let actual_opt = win_is_click_through(&win);
                    if let Some(actual_transparent) = actual_opt {
                        if actual_transparent != should_ignore {
                            drift_ticks = drift_ticks.saturating_add(1);
                            if drift_ticks >= 3 {
                                    win_force_click_through(&win, should_ignore);
                                    let _ = win.set_ignore_cursor_events(should_ignore);
                                drift_ticks = 0;
                            }
                        } else {
                            drift_ticks = 0;
                        }
                    }
                }
            }

            let state_changed = over_cat != last_over_cat
                || inside_pet != last_inside_pet
                || alt_override != last_alt_override
                || effective_locked != last_effective_locked;
            let cursor_moved = last_cursor.0 == i32::MIN
                || (cx - last_cursor.0).abs() > 1
                || (cy - last_cursor.1).abs() > 1;
            let min_emit_gap = if inside_pet {
                Duration::from_millis(30)
            } else {
                Duration::from_millis(45)
            };

            if state_changed || (cursor_moved && last_cursor_emit.elapsed() >= min_emit_gap) {
                last_cursor = (cx, cy);
                last_over_cat = over_cat;
                last_inside_pet = inside_pet;
                last_alt_override = alt_override;
                last_effective_locked = effective_locked;
                last_cursor_emit = Instant::now();
                let _ = app.emit(
                    "kuro-cursor",
                    WindowCursorInfo {
                        rel_x: pet_rx,
                        rel_y: pet_ry,
                        inside_window: inside_pet,
                        over_cat,
                        alt_override,
                    },
                );
            }

            // Adaptive polling interval: fast 25ms near/over pet window, low-overhead 50-65ms elsewhere!
            let near_window = rx >= -0.15 && rx <= 1.15 && ry >= -0.15 && ry <= 1.15;
            sleep_ms = if near_window || is_drag || is_menu || alt_override {
                25
            } else {
                50
            };
        }
    });
}

pub fn run() {

    let mut initial_settings = load_settings();
    #[cfg(windows)]
    if let Ok(enabled) = config::windows_autostart_enabled() {
        initial_settings.autostart = enabled;
    }
    initial_settings.render_mode = "2d".to_string();
    initial_settings.sound_enabled = false;
    initial_settings.show_key_bubbles = false;
    // Respect persisted `clickThroughLocked` across restarts (Issue #41).
    // Emergency CLI escape hatch: launching with `--unlock` clears click-through lock immediately.
    if std::env::args().any(|a| a == "--unlock") && initial_settings.click_through_locked {
        initial_settings.click_through_locked = false;
        save_settings(&initial_settings);
    }
    let settings_arc = Arc::new(Mutex::new(initial_settings.clone()));
    let menu_open = Arc::new(AtomicBool::new(false));
    let menu_creating = Arc::new(AtomicBool::new(false));
    let menu_opened_at = Arc::new(Mutex::new(Instant::now() - Duration::from_secs(10)));
    let dragging = Arc::new(AtomicBool::new(false));
    let paused_guard = Arc::new(AtomicBool::new(initial_settings.listening_paused));

    let settings_for_setup = settings_arc.clone();
    let menu_for_setup = menu_open.clone();
    let drag_for_setup = dragging.clone();
    let paused_for_setup = paused_guard.clone();

    tauri::Builder::default()
        .manage(AppState {
            settings: settings_arc,
            menu_open,
            menu_creating,
            menu_opened_at,
            dragging,
            paused_guard,
        })
        .setup(move |app| {
            let handle = app.handle().clone();
            let s = settings_for_setup.lock().unwrap().clone();

            if let Some(win) = app.get_webview_window("main") {
                let (win_w, win_h) = window_dimensions(&s.keyboard_layout, s.scale);
                let _ = win.set_size(Size::Logical(LogicalSize::new(win_w, win_h)));
                let (target_x, target_y, sz) = {
                    let sz = win.outer_size().unwrap_or(tauri::PhysicalSize::new(420, 440));
                    let sf = win.scale_factor().unwrap_or(1.0);
                    let (x, y) = if let (Some(x), Some(y)) = (s.x, s.y) {
                        (x, y)
                    } else {
                        default_bottom_right_position(sz.width as i32, sz.height as i32, sf)
                    };
                    (x, y, sz)
                };
                #[cfg(windows)]
                let (target_x, target_y, sz, anchored) = {
                    match windows_display::initial_placement(&win, &s) {
                        Some(target) => (target.position.x, target.position.y, target.size, true),
                        None => (target_x, target_y, sz, false),
                    }
                };

                    let _ = win.set_always_on_top(s.always_on_top);
                    let _ = win.set_position(PhysicalPosition::new(target_x, target_y));
                    if anchored {
                        let _ = win.set_size(sz);
                    }
            }

            tray::setup_tray(&handle, &s)?;
            input_hook::start_global_hooks(handle.clone());
            input_hook::set_hooks_paused(s.listening_paused);
            privacy::start_password_privacy_watcher(
                handle.clone(),
                settings_for_setup.clone(),
                paused_for_setup.clone(),
            );
            start_hit_test_loop(
                handle.clone(),
                settings_for_setup,
                menu_for_setup,
                drag_for_setup,
                paused_for_setup,
            );
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            bigdumbdog_kiss,
            bigdumbdog_jump,
            expressions::custom_expression,
            update_settings,
            open_context_menu,
            close_context_menu,
            set_dragging,
            start_pet_drag,
            save_window_pos,
            reset_position,
            quit_app,
        ])
        .run(tauri::generate_context!())
        .expect("error while running BigDumbDog");
}

#[cfg(all(test, windows))]
mod windows_zorder_tests {
    use super::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOSIZE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };

    #[test]
    fn detects_and_recovers_topmost_zorder_without_stealing_focus() {
        let class_name: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let title: Vec<u16> = "KuroCatZOrderTest\0".encode_utf16().collect();
        unsafe {
            let hinst = GetModuleHandleW(std::ptr::null());
            let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let model = CreateWindowExW(
                ex,
                class_name.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                100,
                100,
                200,
                200,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinst,
                std::ptr::null(),
            );
            let fg = CreateWindowExW(
                ex,
                class_name.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                120,
                120,
                200,
                200,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinst,
                std::ptr::null(),
            );
            assert!(!model.is_null() && !fg.is_null());
            assert!(win_is_topmost(model));
            assert!(win_is_topmost(fg));

            // Place simulated foreground topmost window above model
            SetWindowPos(
                fg,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
            assert!(
                win_window_is_above(fg, model),
                "expected fg topmost window to be detected above model"
            );

            // Reassert model to HWND_TOPMOST (same call as win_gentle_reassert_topmost)
            SetWindowPos(
                model,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
            assert!(
                !win_window_is_above(fg, model),
                "expected model to sit above fg after HWND_TOPMOST reassert"
            );

            // Move fg away so rectangles no longer overlap (e.g. another monitor)
            SetWindowPos(fg, HWND_TOPMOST, 2000, 2000, 200, 200, SWP_NOACTIVATE);
            assert!(
                !win_window_is_above(fg, model),
                "non-overlapping fg window should never trigger topmost reorder"
            );

            // Verify SetWindowPos allows borderless pet window top headroom above y=0 (no Aero top-edge lock!)
            SetWindowPos(
                model,
                std::ptr::null_mut(),
                300,
                -70,
                0,
                0,
                SWP_NOSIZE
                    | windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOZORDER
                    | SWP_NOACTIVATE,
            );
            let mut rc = windows_sys::Win32::Foundation::RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            assert_ne!(
                windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(model, &mut rc),
                0
            );
            assert_eq!(rc.top, -70, "SetWindowPos should place pet window cleanly at y=-70 without top-edge clamp");

            let _ = DestroyWindow(fg);
            let _ = DestroyWindow(model);
        }

    }

}

#[cfg(test)]
mod side_menu_layout_tests {
    use super::compute_side_menu_pos;

    #[test]
    fn places_menu_to_left_of_bottom_right_cat_with_zero_overlap() {
        // 1920x1040 monitor, cat at bottom-right (1580, 620, 315, 410)
        let pet = (1580, 620, 315, 410);
        let work = (0, 0, 1920, 1040);
        let menu = (266, 620);
        let (mx, my) = compute_side_menu_pos(pet, work, menu, 10, 10);
        assert_eq!(mx, 1580 - 266 - 10, "should open cleanly to the left of the cat");
        assert!(mx + menu.0 <= pet.0, "menu must NOT overlap the cat horizontally");
        assert_eq!(my, 620 + 410 - 620, "should align cleanly to cat bottom edge");
    }

    #[test]
    fn flips_menu_to_right_when_cat_sits_near_left_edge() {
        let pet = (16, 620, 315, 410);
        let work = (0, 0, 1920, 1040);
        let menu = (266, 620);
        let (mx, _my) = compute_side_menu_pos(pet, work, menu, 10, 10);
        assert_eq!(mx, 16 + 315 + 10, "should flip cleanly to the right of the cat");
        assert!(mx >= pet.0 + pet.2, "menu must NOT overlap the cat horizontally");
    }

    #[test]
    fn places_menu_above_cat_when_horizontal_space_is_tight() {
        let pet = (100, 560, 300, 300);
        let work = (0, 0, 520, 900);
        let menu = (266, 400);
        let (_mx, my) = compute_side_menu_pos(pet, work, menu, 10, 10);
        assert!(my + menu.1 <= pet.1, "should open cleanly above the cat");
    }

    #[test]
    fn drag_clamp_allows_cat_ears_to_reach_top_of_screen_without_losing_window() {
        // 1920x1080 virtual desktop, 420x440 window: transparent top headroom (~75px) may go above y=0
        let (x, y) = super::clamp_pet_drag_position(500, -140, 420, 440, 0, 0, 1920, 1080);
        assert_eq!(x, 500);
        assert_eq!(y, -75, "cat window should smoothly slide up by ~17% headroom so ears touch y=0");

        // Trying to drag way off-screen left/right/bottom keeps pet safely reachable
        let (lx, by) = super::clamp_pet_drag_position(-500, 2000, 420, 440, 0, 0, 1920, 1080);
        assert_eq!(lx, -42);
        assert!(by <= 1080 - 290 && by >= 700, "pet body stays safely visible at bottom edge");
    }

    #[test]
    fn click_through_lock_persists_in_settings_json() {
        let mut s = crate::config::AppSettings::default();
        s.click_through_locked = true;
        let json = serde_json::to_string(&s).expect("serialize settings");
        let parsed: crate::config::AppSettings = serde_json::from_str(&json).expect("deserialize settings");
        assert!(parsed.click_through_locked, "clickThroughLocked must round-trip as true");
    }
}

mod expressions;
