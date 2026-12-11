use std::{cell::Cell, mem::size_of};

use gpui::{App, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    UI::{
        Controls::WM_MOUSELEAVE,
        Input::KeyboardAndMouse::{TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent},
        Shell::{DefSubclassProc, GetWindowSubclass, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

const SUBCLASS_ID: usize = 1;

struct Hover {
    region: Cell<Option<Region>>,
    changed: async_channel::Sender<()>,
}

#[derive(Clone, Copy, PartialEq)]
enum Region {
    Client,
    Caption,
}

pub(crate) fn install(window: &Window, cx: &App) {
    let Some(hwnd) = hwnd(window) else {
        return;
    };
    let (changed, updates) = async_channel::bounded(1);
    let state = Box::into_raw(Box::new(Hover {
        region: Cell::new(None),
        changed,
    }));
    // This window and the callback both belong to the GPUI thread. The subclass
    // owns the box until WM_NCDESTROY if installation succeeds.
    if !unsafe { SetWindowSubclass(hwnd, Some(window_message), SUBCLASS_ID, state as usize) }
        .as_bool()
    {
        unsafe { drop(Box::from_raw(state)) };
        return;
    }
    window
        .spawn(cx, async move |cx| {
            while updates.recv().await.is_ok() {
                if cx.update(|window, _| window.refresh()).is_err() {
                    break;
                }
            }
        })
        .detach();
}

pub(super) fn hovered(window: &Window) -> bool {
    let Some(hwnd) = hwnd(window) else {
        return false;
    };
    let mut state = 0;
    // Read the registered box on its owning thread without retaining a reference.
    unsafe {
        GetWindowSubclass(hwnd, Some(window_message), SUBCLASS_ID, Some(&mut state)).as_bool()
            && (*(state as *const Hover)).region.get().is_some()
    }
}

fn hwnd(window: &Window) -> Option<HWND> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(HWND(handle.hwnd.get() as *mut _)),
        _ => None,
    }
}

unsafe extern "system" fn window_message(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    state: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        unsafe {
            let _ = RemoveWindowSubclass(hwnd, Some(window_message), subclass);
            drop(Box::from_raw(state as *mut Hover));
        }
    } else {
        let hover = unsafe { &*(state as *const Hover) };
        let previous = hover.region.get();
        let region = match message {
            WM_NCMOUSEMOVE => Some(Region::Caption),
            WM_MOUSEMOVE => Some(Region::Client),
            WM_NCMOUSELEAVE if previous == Some(Region::Caption) => None,
            WM_MOUSELEAVE if previous == Some(Region::Client) => None,
            WM_CANCELMODE => None,
            WM_ACTIVATE if wparam.0 as u16 == WA_INACTIVE as u16 => None,
            WM_SHOWWINDOW if wparam.0 == 0 => None,
            _ => previous,
        };
        if region != previous {
            // GPUI shares one tracking flag across both regions. Track each
            // transition here so its last hit test cannot keep a button lit.
            let tracked = region.filter(|region| unsafe {
                let flags = match region {
                    Region::Client => TME_LEAVE,
                    Region::Caption => TME_LEAVE | TME_NONCLIENT,
                };
                TrackMouseEvent(&mut TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: flags,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                })
                .is_ok()
            });
            hover.region.set(tracked);
            if previous.is_some() != tracked.is_some() {
                let _ = hover.changed.try_send(());
            }
        }
    }
    // GPUI and Windows still handle hit testing, caption actions, and Snap Layouts.
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
}
