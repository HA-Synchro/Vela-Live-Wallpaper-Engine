//! Desktop attachment: monitor layout and the WorkerW probe.
//!
//! Every Win32 call that touches Explorer or the desktop window lives in this
//! module. Attaching behind desktop icons depends on Explorer behavior that is
//! not a documented public API, so the probe runs again on every attach and
//! walks the fallback chain:
//!   1. the icon-worker WorkerW (behind SHELLDLL_DefView)
//!   2. a WorkerW child of Progman
//!   3. Progman itself
//!   4. a bottom-most borderless window (handled in surface.rs)

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use windows::core::{BOOL, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW, DISPLAY_DEVICEW, HDC, HMONITOR,
    MONITORINFO, MONITORINFOEXW,
};
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    MDT_EFFECTIVE_DPI,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, SendMessageTimeoutW, MONITORINFOF_PRIMARY, SMTO_NORMAL,
};

/// Explorer message that makes Progman create the wallpaper WorkerW.
const WM_SPAWN_WORKER: u32 = 0x052C;

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct MonitorInfo {
    /// Stable key sent between Core and Host, e.g. "display-1".
    pub key: String,
    /// Device name, e.g. "\\.\DISPLAY1".
    pub device: String,
    /// Friendly monitor name, e.g. "DELL U2720Q".
    pub friendly_name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub dpi: u32,
    pub primary: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachKind {
    /// WorkerW behind the desktop icons.
    WorkerW,
    /// WorkerW child of Progman, or Progman itself.
    Progman,
    /// A bottom-most borderless window that stays below icons.
    Fallback,
}

#[derive(Debug, Clone, Copy)]
pub struct AttachTarget {
    pub hwnd: HWND,
    pub kind: AttachKind,
}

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

/// Turn "\\.\DISPLAY1" into "display-1". Stable across restarts for a monitor
/// that stays on the same port.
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

/// Work in per-monitor DPI-aware pixels for the whole process.
pub fn enable_per_monitor_dpi_awareness() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub fn enumerate_monitors() -> Vec<MonitorInfo> {
    let mut monitors: Vec<MonitorInfo> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(enum_monitor_proc),
            LPARAM(&mut monitors as *mut Vec<MonitorInfo> as isize),
        );
    }
    monitors
}

unsafe extern "system" fn enum_monitor_proc(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let monitors = &mut *(lparam.0 as *mut Vec<MonitorInfo>);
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

        let rect = info.monitorInfo.rcMonitor;
        let primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;
        let fallback_name = format!("Display {}", monitors.len() + 1);
        monitors.push(MonitorInfo {
            key,
            device,
            friendly_name: if friendly.trim().is_empty() {
                fallback_name
            } else {
                friendly
            },
            x: rect.left,
            y: rect.top,
            width: rect.right - rect.left,
            height: rect.bottom - rect.top,
            dpi: dpi_x.max(96),
            primary,
        });
    }
    BOOL(1)
}

fn valid(hwnd: Option<HWND>) -> Option<HWND> {
    hwnd.filter(|h| !h.0.is_null())
}

fn find_ex(
    parent: Option<HWND>,
    after: Option<HWND>,
    class: &str,
    title: Option<&str>,
) -> Option<HWND> {
    let class_w = to_wide(class);
    let title_w = title.map(to_wide);
    let class_ptr = PCWSTR(class_w.as_ptr());
    let title_ptr = title_w
        .as_ref()
        .map(|t| PCWSTR(t.as_ptr()))
        .unwrap_or(PCWSTR::null());
    valid(unsafe { FindWindowExW(parent, after, class_ptr, title_ptr) }.ok())
}

/// Find the window to parent surfaces to. Runs the probe again on every call;
/// handles are never cached between attaches.
pub fn find_desktop_host() -> Option<AttachTarget> {
    let progman =
        valid(unsafe { FindWindowW(PCWSTR(to_wide("Progman").as_ptr()), PCWSTR::null()) }.ok());

    let Some(progman) = progman else {
        return Some(AttachTarget {
            hwnd: HWND::default(),
            kind: AttachKind::Fallback,
        });
    };

    unsafe {
        // Ask Explorer to create the wallpaper WorkerW. Explorer accepts
        // different parameter pairs across Windows builds, so try both.
        let _ = SendMessageTimeoutW(
            progman,
            WM_SPAWN_WORKER,
            windows::Win32::Foundation::WPARAM(0xD),
            LPARAM(1),
            SMTO_NORMAL,
            1000,
            None,
        );
        let _ = SendMessageTimeoutW(
            progman,
            WM_SPAWN_WORKER,
            windows::Win32::Foundation::WPARAM(0),
            LPARAM(0),
            SMTO_NORMAL,
            1000,
            None,
        );
    }

    // 1. WorkerW that sits behind the icon view (SHELLDLL_DefView).
    let mut found: Option<HWND> = None;
    unsafe {
        let _ = EnumWindows(
            Some(probe_for_icon_worker),
            LPARAM(&mut found as *mut Option<HWND> as isize),
        );
    }
    if let Some(worker) = found {
        return Some(AttachTarget {
            hwnd: worker,
            kind: AttachKind::WorkerW,
        });
    }

    // 2. A WorkerW child of Progman.
    if let Some(worker) = find_ex(Some(progman), None, "WorkerW", None) {
        return Some(AttachTarget {
            hwnd: worker,
            kind: AttachKind::Progman,
        });
    }

    // 3. Progman itself.
    Some(AttachTarget {
        hwnd: progman,
        kind: AttachKind::Progman,
    })
}

unsafe extern "system" fn probe_for_icon_worker(top: HWND, lparam: LPARAM) -> BOOL {
    let found = &mut *(lparam.0 as *mut Option<HWND>);
    let def_view = find_ex(Some(top), None, "SHELLDLL_DefView", None);
    if def_view.is_some() {
        if let Some(worker) = find_ex(None, Some(top), "WorkerW", None) {
            *found = Some(worker);
            return BOOL(0); // stop enumeration
        }
    }
    BOOL(1)
}
