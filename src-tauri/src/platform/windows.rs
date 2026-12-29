//! Windows platform calls: monitors, power, session lock, remote desktop and
//! foreground fullscreen detection. No admin rights are needed for any of it.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use windows::core::{BOOL, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW, MonitorFromWindow, DISPLAY_DEVICEW,
    HDC, HMONITOR, MONITORINFO, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, OpenInputDesktop, DESKTOP_ACCESS_FLAGS, DESKTOP_CONTROL_FLAGS,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetSystemMetrics, GetWindowRect, GetWindowThreadProcessId,
    IsIconic, IsWindowVisible, MONITORINFOF_PRIMARY, SM_REMOTESESSION,
};

use super::{DisplayInfo, PlatformSample};
use crate::error::{ApiError, ApiResult};
use crate::policy::Environment;

const AUTOSTART_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const AUTOSTART_VALUE: &str = "Vela";

/// Shell and system windows that are never treated as a fullscreen app.
const SHELL_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Windows.UI.Core.CoreWindow",
    "ApplicationFrameWindow",
    "MultitaskingViewFrame",
    "XamlExplorerHostIslandWindow",
    "ForegroundStaging",
    "TaskListThumbnailWnd",
    "SysListView32",
];

fn to_wide(value: &str) -> Vec<u16> {
    OsStr::new(value)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn from_wide(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

pub fn monitor_key(device: &str) -> String {
    let clean = device.trim_start_matches("\\\\.\\").trim();
    let digits: String = clean.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        let slug: String = clean
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect();
        format!("display-{slug}")
    } else {
        format!("display-{}", digits.trim_start_matches('0'))
    }
}

pub fn enumerate_displays() -> Vec<DisplayInfo> {
    let mut displays: Vec<DisplayInfo> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(enum_monitor_proc),
            LPARAM(&mut displays as *mut Vec<DisplayInfo> as isize),
        );
    }
    // Keep a stable primary-first order.
    displays.sort_by_key(|display| (!display.primary, display.x, display.y));
    displays
}

unsafe extern "system" fn enum_monitor_proc(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let displays = &mut *(lparam.0 as *mut Vec<DisplayInfo>);
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(hmonitor, &mut info.monitorInfo as *mut MONITORINFO).as_bool() {
        let device = from_wide(&info.szDevice);
        let key = monitor_key(&device);

        let mut friendly = String::new();
        let device_w = to_wide(&device);
        let mut display = DISPLAY_DEVICEW {
            cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        if EnumDisplayDevicesW(PCWSTR(device_w.as_ptr()), 0, &mut display, 0).as_bool() {
            friendly = from_wide(&display.DeviceString);
        }

        let mut dpi_x = 96u32;
        let mut dpi_y = 96u32;
        let _ = GetDpiForMonitor(hmonitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
        let dpi = dpi_x.max(96);
        let rect = info.monitorInfo.rcMonitor;
        let primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;
        let fallback_name = format!("Display {}", displays.len() + 1);
        displays.push(DisplayInfo {
            key,
            name: if friendly.trim().is_empty() {
                fallback_name
            } else {
                friendly.trim().to_string()
            },
            width: rect.right - rect.left,
            height: rect.bottom - rect.top,
            dpi,
            scale: dpi as f32 / 96.0,
            primary,
            x: rect.left,
            y: rect.top,
        });
    }
    BOOL(1)
}

fn is_on_battery() -> bool {
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe {
        if GetSystemPowerStatus(&mut status).is_err() {
            return false;
        }
    }
    // 0 = on battery, 1 = plugged in, 255 = unknown.
    status.ACLineStatus == 0
}

fn is_remote_session() -> bool {
    unsafe { GetSystemMetrics(SM_REMOTESESSION) != 0 }
}

/// The input desktop can only be opened while the session is unlocked.
fn is_session_locked() -> bool {
    unsafe {
        let desktop = OpenInputDesktop(
            DESKTOP_CONTROL_FLAGS(0),
            false,
            DESKTOP_ACCESS_FLAGS(0x0100),
        ); // DESKTOP_SWITCHDESKTOP
        match desktop {
            Ok(handle) if !handle.is_invalid() => {
                let _ = CloseDesktop(handle);
                false
            }
            _ => true,
        }
    }
}

fn monitor_rect(hwnd: HWND) -> Option<(i32, i32, i32, i32, String)> {
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if !GetMonitorInfoW(monitor, &mut info.monitorInfo as *mut MONITORINFO).as_bool() {
            return None;
        }
        let r = info.monitorInfo.rcMonitor;
        let device = from_wide(&info.szDevice);
        Some((r.left, r.top, r.right, r.bottom, monitor_key(&device)))
    }
}

/// A foreground window that covers a whole monitor, is visible, not minimized
/// and is not the shell, taskbar, desktop or Vela itself.
fn fullscreen_display() -> Option<String> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() || !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return None;
        }

        let mut class_buffer = [0u16; 256];
        let length = GetClassNameW(hwnd, &mut class_buffer);
        let class_name = if length > 0 {
            String::from_utf16_lossy(&class_buffer[..length as usize])
        } else {
            String::new()
        };
        if SHELL_CLASSES
            .iter()
            .any(|shell| class_name.eq_ignore_ascii_case(shell))
        {
            return None;
        }

        let mut process_id = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut process_id));
        if process_id == std::process::id() {
            return None;
        }
        // vela-host.exe is our own renderer, never a game.
        if let Some(name) = process_name(process_id) {
            if name.eq_ignore_ascii_case("vela-host.exe") || name.eq_ignore_ascii_case("vela.exe") {
                return None;
            }
        }

        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_err() {
            return None;
        }
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        if width < 320 || height < 240 {
            return None;
        }

        let (left, top, right, bottom, key) = monitor_rect(hwnd)?;
        let tolerance = 2;
        let covers = rect.left <= left + tolerance
            && rect.top <= top + tolerance
            && rect.right >= right - tolerance
            && rect.bottom >= bottom - tolerance;
        if covers {
            Some(key)
        } else {
            None
        }
    }
}

fn process_name(process_id: u32) -> Option<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id).ok()?;
        let mut buffer = [0u16; 512];
        let mut size = buffer.len() as u32;
        let result = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buffer.as_mut_ptr()),
            &mut size,
        );
        let _ = CloseHandle(handle);
        if result.is_err() {
            return None;
        }
        let path = String::from_utf16_lossy(&buffer[..size as usize]);
        path.rsplit(['\\', '/']).next().map(|name| name.to_string())
    }
}

pub fn sample_environment() -> PlatformSample {
    let fullscreen = fullscreen_display();
    PlatformSample {
        environment: Environment {
            fullscreen: fullscreen.is_some(),
            on_battery: is_on_battery(),
            locked: is_session_locked(),
            remote: is_remote_session(),
        },
        fullscreen_display: fullscreen,
    }
}

/// Start with Windows: HKCU\...\Run\Vela. On by user choice only.
pub fn set_autostart(enabled: bool, exe_path: &str) -> ApiResult<()> {
    let key_path = to_wide(AUTOSTART_KEY);
    let value_name = to_wide(AUTOSTART_VALUE);
    unsafe {
        let mut key = HKEY::default();
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(key_path.as_ptr()),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        );
        if status != windows::Win32::Foundation::ERROR_SUCCESS {
            return Err(ApiError::new(
                "AUTOSTART_FAILED",
                "Vela could not change the Windows startup entry.",
            ));
        }
        let result = if enabled {
            let command = format!("\"{exe_path}\"");
            let data = to_wide(&command);
            let bytes = std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 2);
            RegSetValueExW(key, PCWSTR(value_name.as_ptr()), None, REG_SZ, Some(bytes))
        } else {
            RegDeleteValueW(key, PCWSTR(value_name.as_ptr()))
        };
        let _ = RegCloseKey(key);
        if result != windows::Win32::Foundation::ERROR_SUCCESS
            && result != windows::Win32::Foundation::ERROR_FILE_NOT_FOUND
        {
            return Err(ApiError::new(
                "AUTOSTART_FAILED",
                "Vela could not change the Windows startup entry.",
            )
            .retryable());
        }
    }
    Ok(())
}

/// Open a folder in Explorer. Used by "Open logs".
pub fn open_folder(path: &std::path::Path) -> ApiResult<()> {
    std::fs::create_dir_all(path)?;
    std::process::Command::new("explorer.exe")
        .arg(path)
        .spawn()
        .map_err(|error| {
            ApiError::new("IO_ERROR", format!("Could not open the folder: {error}"))
        })?;
    Ok(())
}
