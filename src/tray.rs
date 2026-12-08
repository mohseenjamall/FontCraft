//! Windows only: one running copy, the icon by the clock, and "Start with Windows".
//! eframe does not run the UI while the window is hidden, so showing, hiding and quitting go
//! through Win32 directly from the tray's own callbacks.
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst};

use eframe::egui;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};
use windows_sys::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, IsIconic, IsWindowVisible, PostMessageW, SW_HIDE, SW_RESTORE, SW_SHOW, SetForegroundWindow,
    ShowWindow, WM_CLOSE,
};
use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "FontCraft";

static WINDOW: AtomicIsize = AtomicIsize::new(0);
static QUIT: AtomicBool = AtomicBool::new(false);
static SHOWN_AGAIN: AtomicBool = AtomicBool::new(false);

/// The lock for "this copy is the running one", also the signal asking it to show itself.
pub struct Instance(HANDLE);

/// `None` when a copy of this version is already running: it has been asked to show its window.
/// The name carries the version, so a newly downloaded or updated one is not blocked by an old one.
pub fn claim() -> Option<Instance> {
    let name: Vec<u16> = concat!(r"Local\mohseenjamall.FontCraft.show.", env!("CARGO_PKG_VERSION"))
        .encode_utf16()
        .chain(Some(0))
        .collect();
    // SAFETY: a valid NUL-terminated name; the handle stays open for the life of the process.
    unsafe {
        let event = CreateEventW(std::ptr::null(), 0, 0, name.as_ptr());
        if !event.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            AllowSetForegroundWindow(ASFW_ANY);
            SetEvent(event);
            return None;
        }
        Some(Instance(event))
    }
}

/// Remembers the window, listens for other launches and puts the icon by the clock.
/// Keep the returned icon alive: dropping it removes it.
pub fn install(
    cc: &eframe::CreationContext<'_>,
    instance: Instance,
    icon: egui::IconData,
    hidden: bool,
) -> Result<TrayIcon, Box<dyn std::error::Error>> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let RawWindowHandle::Win32(handle) = cc.window_handle()?.as_raw() else {
        return Err("not a Win32 window".into());
    };
    let hwnd = handle.hwnd.get();
    let event = instance.0 as isize;
    if enabled_at_login() {
        // The portable file is renamed with each version, so point the entry at this one.
        set_start_at_login(true)?;
    }

    let menu = Menu::new();
    menu.append(&MenuItem::with_id("open", "Open FontCraft", true, None))?;
    menu.append(&CheckMenuItem::with_id("login", "Start with Windows", true, enabled_at_login(), None))?;
    menu.append(&MenuItem::with_id("quit", "Quit", true, None))?;
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("FontCraft")
        .with_icon(tray_icon::Icon::from_rgba(icon.rgba, icon.width, icon.height)?)
        .build()?;

    // Only once the icon exists: without it a hidden window could never be brought back.
    WINDOW.store(hwnd, SeqCst);
    if hidden {
        // eframe shows the window after its first frame; cloaking keeps that frame off screen.
        cloak(true);
    }
    TrayIconEvent::set_event_handler(Some(|e| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            show();
        }
    }));
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(|e: MenuEvent| match e.id.0.as_str() {
        "open" => show(),
        "login" => {
            if let Err(e) = set_start_at_login(!enabled_at_login()) {
                eprintln!("couldn't change Start with Windows: {e}");
            }
        }
        "quit" => quit(),
        _ => {}
    })));
    std::thread::spawn(move || {
        // SAFETY: the event handle is never closed.
        while unsafe { WaitForSingleObject(event as HANDLE, INFINITE) } == 0 {
            show();
        }
    });
    Ok(tray)
}

fn window() -> Option<windows_sys::Win32::Foundation::HWND> {
    let hwnd = WINDOW.load(SeqCst);
    (hwnd != 0).then_some(hwnd as _)
}

fn cloak(on: bool) {
    let Some(hwnd) = window() else { return };
    let value = i32::from(on);
    // SAFETY: our own window and a BOOL of the size given.
    unsafe { DwmSetWindowAttribute(hwnd, DWMWA_CLOAK as u32, (&raw const value).cast(), 4) };
}

fn show() {
    let Some(hwnd) = window() else { return };
    // SAFETY: our own window.
    if unsafe { IsWindowVisible(hwnd) } == 0 {
        SHOWN_AGAIN.store(true, SeqCst);
    }
    cloak(false);
    // SAFETY: our own window.
    unsafe {
        ShowWindow(hwnd, if IsIconic(hwnd) != 0 { SW_RESTORE } else { SW_SHOW });
        SetForegroundWindow(hwnd);
    }
}

/// True once after the hidden window was brought back.
pub fn take_shown_again() -> bool {
    SHOWN_AGAIN.swap(false, SeqCst)
}

pub fn hide() {
    let Some(hwnd) = window() else { return };
    // SAFETY: our own window.
    unsafe { ShowWindow(hwnd, SW_HIDE) };
    cloak(false);
}

/// Lets the next close really close the program (Quit, or restarting after an update).
pub fn allow_quit() {
    QUIT.store(true, SeqCst);
}

/// True when closing the window should hide it instead.
pub fn close_hides() -> bool {
    window().is_some() && !QUIT.load(SeqCst)
}

fn quit() {
    allow_quit();
    show(); // a hidden window does not process its close
    if let Some(hwnd) = window() {
        // SAFETY: our own window.
        unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
    }
}

fn run_command(exe: &Path) -> String {
    format!("\"{}\" --hidden", exe.display())
}

fn enabled_at_login() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(RUN_KEY)
        .and_then(|k| k.get_value::<String, _>(RUN_VALUE))
        .is_ok()
}

fn set_start_at_login(on: bool) -> std::io::Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN_KEY)?;
    if on {
        key.set_value(RUN_VALUE, &run_command(&std::env::current_exe()?))
    } else {
        key.delete_value(RUN_VALUE)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn login_command_quotes_the_path_and_starts_hidden() {
        let command = super::run_command(std::path::Path::new(r"C:\My Apps\FontCraft.exe"));
        assert_eq!(command, r#""C:\My Apps\FontCraft.exe" --hidden"#);
    }
}
