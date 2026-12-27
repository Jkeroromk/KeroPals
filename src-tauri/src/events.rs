//! Geometry/focus notifications only. Keep the WinEvent callback short: no
//! accessibility traversal, waiting, rendering or calls into a webview here.
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering},
        OnceLock,
    },
    thread::Thread,
};
use windows::Win32::{
    Foundation::HWND,
    UI::{Accessibility::*, WindowsAndMessaging::*},
};

static TRACKER: OnceLock<Thread> = OnceLock::new();
static HOSTS: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];
static LAYOUT: AtomicBool = AtomicBool::new(false);
static LAST_LOCATION: AtomicU32 = AtomicU32::new(0);
static SCAN: AtomicBool = AtomicBool::new(true);
static HOOKED: AtomicBool = AtomicBool::new(false);

pub fn bind() {
    let _ = TRACKER.set(std::thread::current());
}
pub fn clients(windows: [HWND; 2]) {
    for (slot, h) in HOSTS.iter().zip(windows) {
        slot.store(h.0 as usize, Ordering::Relaxed)
    }
}
pub fn wake() {
    if let Some(worker) = TRACKER.get() {
        worker.unpark()
    }
}
pub fn layout() {
    LAYOUT.store(true, Ordering::Relaxed);
    wake()
}
pub fn take_layout() -> bool {
    LAYOUT.swap(false, Ordering::Relaxed)
}
pub fn take_scan() -> bool {
    SCAN.swap(false, Ordering::Relaxed)
}
pub fn hooked() -> bool {
    HOOKED.load(Ordering::Relaxed)
}

unsafe extern "system" fn notify(
    _: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _: u32,
    time: u32,
) {
    if event == EVENT_SYSTEM_FOREGROUND {
        super::caret::focus_changed();
        wake();
        return;
    }
    if hwnd.0.is_null() {
        return;
    }
    if event == EVENT_OBJECT_FOCUS {
        if super::caret::observes(hwnd) {
            super::caret::focus_changed()
        }
        return;
    }
    // The WinEvent hook skips our own process. Accept child layout changes
    // only inside the selected chat host. Chromium may report a render widget
    // instead of the top-level HWND. Coalesce layout bursts, never edits.
    if event == EVENT_OBJECT_LOCATIONCHANGE && (object != OBJID_WINDOW.0 || child != 0) {
        let active = super::ACTIVE.load(Ordering::Relaxed);
        if active != 0
            && time.wrapping_sub(LAST_LOCATION.load(Ordering::Relaxed)) >= 65
            && (hwnd.0 as usize == active || GetAncestor(hwnd, GA_ROOT).0 as usize == active)
        {
            LAST_LOCATION.store(time, Ordering::Relaxed);
            layout();
        }
        return;
    }
    if object != OBJID_WINDOW.0 || child != 0 {
        return;
    }
    let known = HOSTS
        .iter()
        .any(|h| h.load(Ordering::Relaxed) == hwnd.0 as usize);
    if !known && event != EVENT_SYSTEM_MINIMIZEEND {
        return;
    }
    match event {
        EVENT_OBJECT_DESTROY
        | EVENT_OBJECT_HIDE
        | EVENT_SYSTEM_MINIMIZESTART
        | EVENT_SYSTEM_MINIMIZEEND => SCAN.store(true, Ordering::Relaxed),
        _ => {}
    }
    // Unlike a focus change, moving a window does not invalidate an editor
    // subscription. Its location is checked again on every incoming edit.
    wake();
}

// Out-of-context hooks are owned by the installing message-loop thread. Keep
// the guard there so shutdown unregisters them from the same thread.
pub struct Hooks(Vec<HWINEVENTHOOK>);
impl Hooks {
    pub unsafe fn install() -> Self {
        let mut handles = Vec::new();
        for (start, end, flags) in [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, 0),
            (
                EVENT_SYSTEM_MOVESIZESTART,
                EVENT_SYSTEM_MOVESIZEEND,
                WINEVENT_SKIPOWNPROCESS,
            ),
            (
                EVENT_SYSTEM_MINIMIZESTART,
                EVENT_SYSTEM_MINIMIZEEND,
                WINEVENT_SKIPOWNPROCESS,
            ),
            (
                EVENT_OBJECT_LOCATIONCHANGE,
                EVENT_OBJECT_LOCATIONCHANGE,
                WINEVENT_SKIPOWNPROCESS,
            ),
            (
                EVENT_OBJECT_DESTROY,
                EVENT_OBJECT_HIDE,
                WINEVENT_SKIPOWNPROCESS,
            ),
            (
                EVENT_OBJECT_FOCUS,
                EVENT_OBJECT_FOCUS,
                WINEVENT_SKIPOWNPROCESS,
            ),
        ] {
            let hook = SetWinEventHook(
                start,
                end,
                None,
                Some(notify),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | flags,
            );
            if !hook.0.is_null() {
                handles.push(hook)
            }
        }
        HOOKED.store(handles.len() == 6, Ordering::Relaxed);
        Self(handles)
    }
}
impl Drop for Hooks {
    fn drop(&mut self) {
        HOOKED.store(false, Ordering::Relaxed);
        for hook in self.0.drain(..) {
            unsafe {
                let _ = UnhookWinEvent(hook);
            }
        }
    }
}
