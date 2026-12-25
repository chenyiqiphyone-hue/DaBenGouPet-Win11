use std::mem::size_of;

use tauri::window::Monitor;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};
use windows_sys::Win32::Graphics::Gdi::{EnumDisplayDevicesW, DISPLAY_DEVICEW};
use windows_sys::Win32::UI::WindowsAndMessaging::EDD_GET_DEVICE_INTERFACE_NAME;

use crate::config::{save_settings, AppSettings};
use crate::{window_dimensions, AppState};


#[derive(Clone, PartialEq)]
struct Display {
    id: String,
    name: String,
    origin: PhysicalPosition<i32>,
    work_size: PhysicalSize<u32>,
    scale_factor: f64,
    primary: bool,
}

#[derive(Clone, Copy)]
pub struct Placement {
    pub position: PhysicalPosition<i32>,
    pub size: PhysicalSize<u32>,
}


fn decode_windows_string(value: &[u16]) -> String {
    let end = value
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(value.len());
    String::from_utf16_lossy(&value[..end])
}

fn display_identity(name: &str) -> (String, String) {
    let device_name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let mut target: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
    target.cb = size_of::<DISPLAY_DEVICEW>() as u32;
    // The interface path identifies the attached display rather than its current DISPLAY number.
    let found = unsafe {
        EnumDisplayDevicesW(
            device_name.as_ptr(),
            0,
            &mut target,
            EDD_GET_DEVICE_INTERFACE_NAME,
        )
    };
    let path = decode_windows_string(&target.DeviceID);
    let label = decode_windows_string(&target.DeviceString);
    let id = if found != 0 && !path.is_empty() {
        path
    } else {
        name.to_owned()
    };
    (id, label)
}

fn connected_displays(window: &WebviewWindow) -> Vec<Display> {
    let primary = window.primary_monitor().ok().flatten();
    let mut displays: Vec<_> = window
        .available_monitors()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|monitor| {
            let name = monitor.name()?;
            let (id, name) = display_identity(name);
            let work_area = monitor.work_area();
            let (origin, work_size) = if work_area.size.width > 0 && work_area.size.height > 0 {
                (work_area.position, work_area.size)
            } else {
                (*monitor.position(), *monitor.size())
            };
            Some(Display {
                id,
                name,
                origin,
                work_size,
                scale_factor: monitor.scale_factor(),
                primary: primary.as_ref().and_then(Monitor::name) == monitor.name()
                    && primary.is_some(),
            })
        })
        .collect();
    displays.sort_by_key(|display| (!display.primary, display.origin.x, display.origin.y));
    displays
}

fn target_display<'a>(displays: &'a [Display], preferred: Option<&str>) -> Option<&'a Display> {
    preferred
        .and_then(|id| displays.iter().find(|display| display.id == id))
        .or_else(|| displays.first())
}

fn bottom_right(display: &Display, width: f64, height: f64) -> Placement {
    let scale = display.scale_factor;
    let size = PhysicalSize::new(
        (width * scale).round() as u32,
        (height * scale).round() as u32,
    );
    let right_padding = (28.0 * scale).round() as u32;
    let bottom_padding = (16.0 * scale).round() as u32;
    let x = display.origin.x
        + display
            .work_size
            .width
            .saturating_sub(size.width + right_padding) as i32;
    let y = display.origin.y
        + display
            .work_size
            .height
            .saturating_sub(size.height + bottom_padding) as i32;
    Placement {
        position: PhysicalPosition::new(x, y),
        size,
    }
}

fn placement(
    displays: &[Display],
    preferred: Option<&str>,
    settings: &AppSettings,
) -> Option<Placement> {
    let (width, height) = window_dimensions(&settings.keyboard_layout, settings.scale);
    Some(bottom_right(
        target_display(displays, preferred)?,
        width,
        height,
    ))
}

pub fn initial_placement(window: &WebviewWindow, settings: &AppSettings) -> Option<Placement> {
    let preferred = settings.windows_display_id.as_deref();
    if preferred.is_none() && settings.x.is_some() && settings.y.is_some() {
        return None;
    }
    placement(&connected_displays(window), preferred, settings)
}

fn apply(window: &WebviewWindow, target: Placement) -> tauri::Result<()> {
    {
        window.set_position(target.position)?;
        window.set_size(target.size)?;
    }
    Ok(())
}

pub fn resize_pinned(
    window: &WebviewWindow,
    preferred: &str,
    width: f64,
    height: f64,
) -> Option<(i32, i32)> {
    let displays = connected_displays(window);
    let target = bottom_right(target_display(&displays, Some(preferred))?, width, height);
    apply(window, target).ok()?;
    Some((target.position.x, target.position.y))
}

pub fn reset_position(app: &AppHandle, window: &WebviewWindow) -> bool {
    let state = app.state::<AppState>();
    let mut settings = state.settings.lock().unwrap();
    let Some(target) = placement(
        &connected_displays(window),
        settings.windows_display_id.as_deref(),
        &settings,
    ) else {
        return false;
    };
    if apply(window, target).is_err() {
        return false;
    }
    settings.x = Some(target.position.x);
    settings.y = Some(target.position.y);
    save_settings(&settings);
    true
}

pub fn remember_dragged_position(app: &AppHandle, position: PhysicalPosition<i32>) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(window) = handle.get_webview_window("main") else {
            return;
        };
        let state = handle.state::<AppState>();
        let snapshot = state.settings.lock().unwrap().clone();
        let should_unpin = snapshot.windows_display_id.as_deref().is_some_and(|id| {
            placement(&connected_displays(&window), Some(id), &snapshot).is_some_and(|target| {
                position.x.abs_diff(target.position.x) > 1
                    || position.y.abs_diff(target.position.y) > 1
            })
        });
        let updated = {
            let mut settings = state.settings.lock().unwrap();
            let unpinned =
                should_unpin && settings.windows_display_id == snapshot.windows_display_id;
            if unpinned {
                settings.windows_display_id = None;
            }
            if unpinned || settings.x != Some(position.x) || settings.y != Some(position.y) {
                settings.x = Some(position.x);
                settings.y = Some(position.y);
                save_settings(&settings);
            }
            unpinned.then(|| settings.clone())
        };
        if let Some(settings) = updated {
            let _ = handle.emit("kuro-settings", settings);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display(id: &str, x: i32, primary: bool, scale_factor: f64) -> Display {
        Display {
            id: id.into(),
            name: id.into(),
            origin: PhysicalPosition::new(x, -100),
            work_size: PhysicalSize::new(1920, 1040),
            scale_factor,
            primary,
        }
    }

    #[test]
    fn uses_target_dpi_and_work_area_on_a_display_left_of_primary() {
        let placement = bottom_right(&display("external", -1920, false, 1.5), 420.0, 440.0);
        assert_eq!(placement.size, PhysicalSize::new(630, 660));
        assert_eq!(placement.position, PhysicalPosition::new(-672, 256));
    }

    #[test]
    fn missing_preference_falls_back_to_primary() {
        let connected = [
            display("main", 0, true, 1.0),
            display("external", -1920, false, 1.5),
        ];
        assert_eq!(
            target_display(&connected, Some("external")).unwrap().id,
            "external"
        );
        assert_eq!(
            target_display(&connected, Some("unplugged")).unwrap().id,
            "main"
        );
    }
}
