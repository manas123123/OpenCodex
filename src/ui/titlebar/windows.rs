use std::{cell::Cell, mem::size_of};

use gpui::{App, Bounds, Pixels, Window, WindowControlArea};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::ScreenToClient,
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
    button: Cell<Option<WindowControlArea>>,
    bounds: [Cell<RECT>; 3],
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
        button: Cell::new(None),
        bounds: Default::default(),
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

fn with_hover<T>(window: &Window, read: impl FnOnce(&Hover) -> T) -> Option<T> {
    let hwnd = hwnd(window)?;
    let mut state = 0;
    // Read the registered box on its owning thread without retaining a reference.
    unsafe {
        GetWindowSubclass(hwnd, Some(window_message), SUBCLASS_ID, Some(&mut state))
            .as_bool()
            .then(|| read(&*(state as *const Hover)))
    }
}

pub(super) fn hovered(window: &Window) -> Option<WindowControlArea> {
    with_hover(window, |hover| hover.button.get()).flatten()
}

const BUTTONS: [(WindowControlArea, u32); 3] = [
    (WindowControlArea::Min, HTMINBUTTON),
    (WindowControlArea::Max, HTMAXBUTTON),
    (WindowControlArea::Close, HTCLOSE),
];

pub(super) fn record_bounds(window: &Window, area: WindowControlArea, bounds: Bounds<Pixels>) {
    let Some(index) = BUTTONS.iter().position(|(button, _)| *button == area) else {
        return;
    };
    let edge = |pixel: Pixels| (f32::from(pixel) * window.scale_factor()).round() as i32;
    with_hover(window, |hover| {
        hover.bounds[index].set(RECT {
            left: edge(bounds.left()),
            top: edge(bounds.top()),
            right: edge(bounds.right()),
            bottom: edge(bounds.bottom()),
        });
    });
}

fn button_at(hover: &Hover, point: POINT) -> Option<(WindowControlArea, u32)> {
    hover
        .bounds
        .iter()
        .zip(BUTTONS)
        .find_map(|(bounds, button)| {
            let bounds = bounds.get();
            ((bounds.left..bounds.right).contains(&point.x)
                && (bounds.top..bounds.bottom).contains(&point.y))
            .then_some(button)
        })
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
        let button = match message {
            WM_NCHITTEST | WM_MOUSEMOVE | WM_NCMOUSEMOVE => {
                let mut point = POINT {
                    x: lparam.0 as i16 as i32,
                    y: (lparam.0 >> 16) as i16 as i32,
                };
                if message == WM_MOUSEMOVE || unsafe { ScreenToClient(hwnd, &mut point) }.as_bool()
                {
                    button_at(hover, point)
                } else {
                    None
                }
            }
            _ => None,
        };
        if message == WM_NCHITTEST {
            // GPUI uses its last pointer position. Windows supplies the exact
            // signed screen coordinates of this hit test.
            let fallback = unsafe { DefSubclassProc(hwnd, message, wparam, lparam) };
            if let Some((_, hit)) = button
                && !matches!(fallback.0 as u32, HTTOP | HTTOPLEFT | HTTOPRIGHT | HTRIGHT)
            {
                return LRESULT(hit as isize);
            }
            return fallback;
        }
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
        }
        let next = match message {
            WM_MOUSEMOVE | WM_NCMOUSEMOVE if hover.region.get().is_some() => {
                button.map(|(area, _)| area)
            }
            _ if hover.region.get().is_none() => None,
            _ => hover.button.get(),
        };
        if hover.button.replace(next) != next {
            let _ = hover.changed.try_send(());
        }
    }
    // GPUI and Windows still handle caption actions and Snap Layouts.
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caption_hit_follows_the_pointer_across_adjacent_buttons() {
        let (changed, _) = async_channel::bounded(1);
        let hover = Hover {
            region: Cell::new(None),
            button: Cell::new(Some(WindowControlArea::Min)),
            bounds: std::array::from_fn(|index| {
                let left = 44 * index as i32;
                Cell::new(RECT {
                    left,
                    right: left + 44,
                    top: 0,
                    bottom: 38,
                })
            }),
            changed,
        };
        assert_eq!(button_at(&hover, POINT { x: 43, y: 20 }), Some(BUTTONS[0]));
        assert_eq!(button_at(&hover, POINT { x: 44, y: 20 }), Some(BUTTONS[1]));
        assert_eq!(button_at(&hover, POINT { x: 88, y: 20 }), Some(BUTTONS[2]));
        assert_eq!(button_at(&hover, POINT { x: 132, y: 20 }), None);
    }
}
