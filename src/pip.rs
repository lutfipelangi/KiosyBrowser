//! The place of the small video window. The web engine always opens it at the bottom right; Kiosy puts it where the
//! user left it, or at the top right the first time.
use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::Duration;
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Left, top, width, height, on the screen.
pub type Place = [i32; 4];

/// The window being followed right now.
static NOW: AtomicIsize = AtomicIsize::new(0);

struct Find {
    pid: u32,
    hwnd: HWND,
}

/// The engine has no other window that is always on top and can be resized.
unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
    let f = &mut *(l.0 as *mut Find);
    let mut pid = 0;
    GetWindowThreadProcessId(h, Some(&mut pid));
    let (top, frame) = (GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0, GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_THICKFRAME.0);
    if pid == f.pid && top != 0 && frame != 0 && IsWindowVisible(h).as_bool() {
        f.hwnd = h;
        return false.into();
    }
    true.into()
}

fn find(pid: u32) -> Option<HWND> {
    let mut f = Find { pid, hwnd: HWND::default() };
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut f as *mut _ as isize)) };
    (!f.hwnd.is_invalid()).then_some(f.hwnd)
}

fn place_of(h: HWND) -> Option<Place> {
    let mut r = RECT::default();
    let ok = unsafe { IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut r).is_ok() };
    (ok && r.right > r.left && r.bottom > r.top).then_some([r.left, r.top, r.right - r.left, r.bottom - r.top])
}

/// Top right of the screen Kiosy is on.
fn corner(owner: HWND, w: i32, h: i32) -> Place {
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST), &mut mi) };
    [mi.rcWork.right - w - 16, mi.rcWork.top + 16, w, h]
}

/// The saved place can only be used while its middle is still on a screen.
fn usable(p: &Place) -> bool {
    let mid = POINT { x: p[0] + p[2] / 2, y: p[1] + p[3] / 2 };
    p[2] >= 80 && p[3] >= 60 && !unsafe { MonitorFromPoint(mid, MONITOR_DEFAULTTONULL) }.is_invalid()
}

/// Two numbers in one message parameter.
fn pack(a: i32, b: i32) -> usize {
    (a as u16 as usize) | (b as u16 as usize) << 16
}

pub fn unpack(w: usize, l: isize) -> Place {
    let half = |v: usize, n: u32| (v >> n) as u16 as i16 as i32;
    [half(w, 0), half(w, 16), half(l as usize, 0), half(l as usize, 16)]
}

/// Put the small window of engine process `pid` in its place, and send `msg` with its last place when it closes.
pub fn follow(owner: HWND, pid: u32, saved: Option<Place>, msg: u32) {
    let owner = owner.0 as isize;
    std::thread::spawn(move || {
        let nap = |ms| std::thread::sleep(Duration::from_millis(ms));
        let owner = HWND(owner as _);
        let Some(h) = (0..80).find_map(|_| find(pid).or_else(|| { nap(40); None })) else { return };
        if NOW.swap(h.0 as isize, Ordering::SeqCst) == h.0 as isize {
            return;
        }
        // The engine sets the size once more after the window has appeared.
        for wait in [0, 250] {
            nap(wait);
            let Some(p) = place_of(h) else { break };
            let to = saved.filter(usable).unwrap_or_else(|| corner(owner, p[2], p[3]));
            if p != to {
                let _ = unsafe { SetWindowPos(h, None, to[0], to[1], to[2], to[3], SWP_NOZORDER | SWP_NOACTIVATE) };
            }
        }
        let mut last = None;
        while let Some(p) = place_of(h) {
            last = Some(p);
            nap(400);
        }
        NOW.store(0, Ordering::SeqCst);
        if let Some(p) = last {
            let _ = unsafe { PostMessageW(Some(owner), msg, WPARAM(pack(p[0], p[1])), LPARAM(pack(p[2], p[3]) as isize)) };
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_survives_the_message() {
        for p in [[-1900, 20, 480, 270], [16, -300, 1920, 1080]] {
            assert_eq!(unpack(pack(p[0], p[1]), pack(p[2], p[3]) as isize), p);
        }
    }
}
