//! One resident Vela per interactive Windows session. A second launch only
//! signals the existing UI. It never opens a DAC or restores a preset.
use serde::Deserialize;
use std::{
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    sync::Mutex,
    thread,
};
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, State, WindowEvent,
};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HANDLE, WAIT_OBJECT_0},
        System::Threading::{CreateEventW, SetEvent, WaitForSingleObject, INFINITE},
        UI::Shell::SetCurrentProcessExplicitAppUserModelID,
    },
};

const TRAY: &str = "vela-tray";
const INSTANCE: PCWSTR = w!("Local\\audio.vela.dac.activate.v1");

pub struct Activation(OwnedHandle);
impl Activation {
    fn acquire(name: PCWSTR) -> windows::core::Result<Option<Self>> {
        // The event is auto-reset. A notification during startup remains pending
        // until the first instance enters its wait loop.
        unsafe {
            let h = CreateEventW(None, false, false, name)?;
            let existing = GetLastError() == ERROR_ALREADY_EXISTS;
            let owned = OwnedHandle::from_raw_handle(h.0);
            if existing {
                SetEvent(h)?;
                Ok(None)
            } else {
                Ok(Some(Self(owned)))
            }
        }
    }
    pub fn primary() -> windows::core::Result<Option<Self>> {
        let owner = Self::acquire(INSTANCE)?;
        if owner.is_some() {
            // Match the AppUserModelID written by the NSIS shortcut.
            unsafe {
                let _ = SetCurrentProcessExplicitAppUserModelID(w!("audio.vela.dac"));
            }
        }
        Ok(owner)
    }
    fn watch(self, app: AppHandle) -> std::io::Result<()> {
        // A blocked OS wait uses no polling timer. The handle lives for the app
        // lifetime and is closed by Windows on exit.
        thread::Builder::new()
            .name("Vela activation".into())
            .spawn(move || {
                let h = HANDLE(self.0.as_raw_handle());
                while unsafe { WaitForSingleObject(h, INFINITE) } == WAIT_OBJECT_0 {
                    let handle = app.clone();
                    if app
                        .run_on_main_thread(move || reveal(&handle, None))
                        .is_err()
                    {
                        break;
                    }
                }
            })?;
        Ok(())
    }
}

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum CloseMode {
    #[default]
    Taskbar,
    Tray,
    Quit,
}

#[derive(Default)]
pub struct Options(Mutex<CloseMode>);

fn effective(mode: CloseMode, has_tray: bool) -> CloseMode {
    if mode == CloseMode::Tray && !has_tray {
        CloseMode::Taskbar
    } else {
        mode
    }
}

#[tauri::command]
pub fn close_behavior(
    app: AppHandle,
    options: State<'_, Options>,
    mode: CloseMode,
) -> Result<bool, String> {
    let available = app.tray_by_id(TRAY).is_some();
    *options
        .0
        .lock()
        .map_err(|_| "Window preferences unavailable")? = effective(mode, available);
    Ok(available)
}

#[tauri::command]
pub fn quit_vela(app: AppHandle) {
    app.exit(0);
}

fn reveal(app: &AppHandle, page: Option<&str>) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let _ = win.show();
    if win.is_minimized().unwrap_or(false) {
        let _ = win.unminimize();
    }
    let _ = win.set_focus();
    if let Some(page) = page {
        let _ = win.emit("vela-navigate", page);
    }
}

fn suspend_meter(window: &AppHandle) {
    let _ = window.emit("vela-background", ());
    let _ = window.state::<crate::monitor::Loopback>().observe(None);
}

fn park(app: &AppHandle, mode: CloseMode) -> bool {
    let Some(window) = app.get_webview_window("main") else {
        return false;
    };
    let action = match mode {
        CloseMode::Taskbar => window.minimize(),
        CloseMode::Tray => window.hide().or_else(|_| window.minimize()),
        CloseMode::Quit => return false,
    };
    if action.is_err() {
        return false;
    }
    suspend_meter(app);
    true
}

pub fn on_window_event(window: &tauri::Window, event: &WindowEvent) {
    if window.label() != "main" {
        return;
    }
    match event {
        WindowEvent::CloseRequested { api, .. } => {
            let mode = window
                .state::<Options>()
                .0
                .lock()
                .map(|v| *v)
                .unwrap_or(CloseMode::Quit);
            if park(
                window.app_handle(),
                effective(mode, window.app_handle().tray_by_id(TRAY).is_some()),
            ) {
                api.prevent_close();
            }
        }
        WindowEvent::Resized(_) if window.is_minimized().unwrap_or(false) => {
            suspend_meter(window.app_handle())
        }
        _ => {}
    }
}

fn icon(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::new(app)?;
    for (id, label) in [
        ("show", "Open Vela"),
        ("", ""),
        ("equalizer", "Equalizer"),
        ("spatial", "Spatial audio"),
        ("studio", "Sound studio"),
        ("filters", "DSP && Filters"),
        ("devices", "Devices"),
        ("settings", "Settings"),
        ("", ""),
        ("hide", "Hide to tray"),
        ("quit", "Quit Vela"),
    ] {
        if id.is_empty() {
            menu.append(&PredefinedMenuItem::separator(app)?)?;
        } else {
            menu.append(&MenuItem::with_id(app, id, label, true, None::<&str>)?)?;
        }
    }
    let Some(icon) = app.default_window_icon() else {
        return Ok(());
    };
    TrayIconBuilder::with_id(TRAY)
        .icon(icon.clone())
        .tooltip("Vela • DAC Control")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                }
            ) {
                reveal(tray.app_handle(), None);
            }
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => reveal(app, None),
            "hide" => {
                park(app, CloseMode::Tray);
            }
            "quit" => app.exit(0),
            page @ ("equalizer" | "spatial" | "studio" | "filters" | "devices" | "settings") => {
                reveal(app, Some(page))
            }
            _ => {}
        })
        .build(app)?;
    Ok(())
}

pub fn setup(app: &AppHandle, activation: Activation) -> std::io::Result<()> {
    activation.watch(app.clone())?;
    // Keep the main window usable if Explorer cannot create a notification icon.
    if let Err(e) = icon(app) {
        eprintln!("Vela tray unavailable: {e}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_keeps_a_visible_taskbar_button() {
        assert_eq!(CloseMode::default(), CloseMode::Taskbar);
        assert_eq!(effective(CloseMode::Tray, false), CloseMode::Taskbar);
        assert_eq!(effective(CloseMode::Tray, true), CloseMode::Tray);
        assert_eq!(effective(CloseMode::Quit, false), CloseMode::Quit);
        assert!(serde_json::from_str::<CloseMode>("\"invalid\"").is_err());
    }

    #[test]
    fn duplicate_signals_once_before_audio_initialization() {
        let name =
            windows::core::HSTRING::from(format!("Local\\audio.vela.test.{}", std::process::id()));
        let key = PCWSTR(name.as_ptr());
        let first = Activation::acquire(key).unwrap().unwrap();
        assert!(Activation::acquire(key).unwrap().is_none());
        let h = HANDLE(first.0.as_raw_handle());
        assert_eq!(unsafe { WaitForSingleObject(h, 0) }, WAIT_OBJECT_0);
        assert_eq!(
            unsafe { WaitForSingleObject(h, 0) },
            windows::Win32::Foundation::WAIT_TIMEOUT
        );
        drop(first);
        assert!(Activation::acquire(key).unwrap().is_some());
    }
}
