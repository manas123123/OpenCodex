//! Windows notification area. The live window owns the icon and menu lifecycle.

use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::w,
};

const ICON_ID: u32 = 1;
const SUBCLASS_ID: usize = 1;
const TRAY_MESSAGE: u32 = WM_APP + 57;
const QUIT_MESSAGE: u32 = WM_APP + 58;
const OPEN: usize = 101;
const HIDE: usize = 102;
const QUIT: usize = 103;

pub(super) fn install(window: &Window) -> Result<(), String> {
    let handle = HasWindowHandle::window_handle(window).map_err(|err| err.to_string())?;
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return Err("Expected a Windows window handle".into());
    };
    let hwnd = HWND(handle.hwnd.get() as *mut _);
    // The live window belongs to this UI thread. The subclass holds no Rust pointer
    // and removes itself when Windows destroys the window.
    unsafe {
        let taskbar_created = RegisterWindowMessageW(w!("TaskbarCreated"));
        if !SetWindowSubclass(
            hwnd,
            Some(window_message),
            SUBCLASS_ID,
            taskbar_created as usize,
        )
        .as_bool()
        {
            return Err("Failed to install the notification callback".into());
        }
        if let Err(error) = add_icon(hwnd) {
            let _ = RemoveWindowSubclass(hwnd, Some(window_message), SUBCLASS_ID);
            return Err(error);
        }
    }
    Ok(())
}

fn icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: ICON_ID,
        ..Default::default()
    }
}

fn add_icon(hwnd: HWND) -> Result<(), String> {
    let mut data = icon_data(hwnd);
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = TRAY_MESSAGE;
    // The standard application icon is shared by Windows and needs no destruction.
    data.hIcon = unsafe { LoadIconW(None, IDI_APPLICATION) }.map_err(|err| err.to_string())?;
    for (target, value) in data.szTip.iter_mut().zip("OpenCodex".encode_utf16()) {
        *target = value;
    }
    if unsafe { Shell_NotifyIconW(NIM_ADD, &data) }.as_bool() {
        Ok(())
    } else {
        Err("Windows rejected the notification icon".into())
    }
}

unsafe extern "system" fn window_message(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    taskbar_created: usize,
) -> LRESULT {
    if msg == TRAY_MESSAGE {
        match lparam.0 as u32 {
            WM_LBUTTONDBLCLK => show(hwnd),
            WM_RBUTTONUP | WM_CONTEXTMENU => menu(hwnd),
            _ => {}
        }
        return LRESULT(0);
    }
    if msg == WM_CLOSE {
        // Keep the app and its server alive when the main window is closed.
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        return LRESULT(0);
    }
    if msg == QUIT_MESSAGE {
        // Bypass the hide handler and let GPUI perform its normal shutdown.
        return unsafe { DefSubclassProc(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
    if msg == WM_NCDESTROY {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &icon_data(hwnd));
            let _ = RemoveWindowSubclass(hwnd, Some(window_message), subclass);
        }
    } else if taskbar_created != 0 && msg as usize == taskbar_created && add_icon(hwnd).is_err() {
        // Explorer can restart while the window is hidden. Keep it reachable if
        // the icon cannot be restored.
        unsafe {
            let _ = RemoveWindowSubclass(hwnd, Some(window_message), subclass);
        }
        show(hwnd);
    }
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

fn show(hwnd: HWND) {
    // The UI thread owns this live HWND.
    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let _ = SetForegroundWindow(hwnd);
    }
}

fn menu(hwnd: HWND) {
    // Windows tracks the popup synchronously. Destroy the menu on every path.
    unsafe {
        let mut point = POINT::default();
        if GetCursorPos(&mut point).is_err() {
            return;
        }
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        let items = AppendMenuW(menu, MF_STRING, OPEN, w!("Open"))
            .and_then(|()| AppendMenuW(menu, MF_STRING, HIDE, w!("Minimize to tray")))
            .and_then(|()| AppendMenuW(menu, MF_STRING, QUIT, w!("Quit")));
        if items.is_ok() {
            let _ = SetForegroundWindow(hwnd);
            let command = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                None,
                hwnd,
                None,
            );
            match command.0 as usize {
                OPEN => show(hwnd),
                HIDE => {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                QUIT => {
                    let _ = PostMessageW(Some(hwnd), QUIT_MESSAGE, WPARAM(0), LPARAM(0));
                }
                _ => {}
            }
            let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        }
        let _ = DestroyMenu(menu);
    }
}
