use std::ffi::{c_int, c_ulong, c_void, CStr};
use std::ptr;

use x11_dl::{dpms, xlib, xrandr};

const DPMS_MODE_ON: u16 = 0;

#[repr(C)]
struct XScreenSaverInfo {
    window: c_ulong,
    state: c_int,
    kind: c_int,
    til_or_since: c_ulong,
    idle: c_ulong,
    event_mask: c_ulong,
}

type QueryInfo = unsafe extern "C" fn(*mut xlib::Display, xlib::Drawable, *mut XScreenSaverInfo) -> c_int;

pub struct Monitor {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// One Xlib connection, with idle time (MIT-SCREEN-SAVER) and monitor power (DPMS) read from the server.
pub struct X {
    pub xlib: xlib::Xlib,
    pub display: *mut xlib::Display,
    pub root: xlib::Window,
    dpms: dpms::Xext,
    query_info: QueryInfo,
    info: XScreenSaverInfo,
}

impl X {
    pub fn open() -> Result<Self, String> {
        let xlib = xlib::Xlib::open().map_err(|e| format!("matrix-saver: libX11: {e}"))?;
        let dpms = dpms::Xext::open().map_err(|e| format!("matrix-saver: libXext: {e}"))?;
        // x11-dl looks for libXss.so.2, but distributions ship libXss.so.1.
        let query_info = unsafe {
            let lib = libc::dlopen(c"libXss.so.1".as_ptr(), libc::RTLD_NOW);
            let sym = if lib.is_null() { ptr::null_mut() } else { libc::dlsym(lib, c"XScreenSaverQueryInfo".as_ptr()) };
            if sym.is_null() {
                return Err("matrix-saver: libXss.so.1 not found".into());
            }
            std::mem::transmute::<*mut c_void, QueryInfo>(sym)
        };
        let display = unsafe { (xlib.XOpenDisplay)(ptr::null()) };
        if display.is_null() {
            return Err("matrix-saver: cannot open X display".into());
        }
        let root = unsafe { (xlib.XDefaultRootWindow)(display) };
        let info = XScreenSaverInfo { window: 0, state: 0, kind: 0, til_or_since: 0, idle: 0, event_mask: 0 };
        Ok(X { xlib, display, root, dpms, query_info, info })
    }

    pub fn idle_seconds(&mut self) -> f64 {
        unsafe { (self.query_info)(self.display, self.root, &mut self.info) };
        self.info.idle as f64 / 1000.0
    }

    pub fn monitors_on(&self) -> bool {
        let (mut level, mut enabled) = (0u16, 0u8);
        unsafe { (self.dpms.DPMSInfo)(self.display, &mut level, &mut enabled) };
        enabled == 0 || level == DPMS_MODE_ON
    }

    /// X id of i3lock's window, or None when the screen is not locked. Asks for root's map and destroy events,
    /// which `follow_lock` then reads, so this full scan runs once.
    pub fn watch_lock(&self) -> Option<xlib::Window> {
        let (mut root, mut parent, mut children, mut count) = (0, 0, ptr::null_mut(), 0u32);
        unsafe {
            (self.xlib.XSelectInput)(self.display, self.root, xlib::SubstructureNotifyMask);
            if (self.xlib.XQueryTree)(self.display, self.root, &mut root, &mut parent, &mut children, &mut count) == 0 {
                return None;
            }
            let windows = std::slice::from_raw_parts(children, count as usize).to_vec();
            if !children.is_null() {
                (self.xlib.XFree)(children.cast());
            }
            windows.into_iter().rev().find(|&w| self.is_lock(w))
        }
    }

    /// i3lock's window after the map, unmap and destroy events since the last call, given the one before them.
    pub fn follow_lock(&self, mut lock: Option<xlib::Window>) -> Option<xlib::Window> {
        let mut event: xlib::XEvent = unsafe { std::mem::zeroed() };
        unsafe {
            while (self.xlib.XPending)(self.display) > 0 {
                (self.xlib.XNextEvent)(self.display, &mut event);
                match event.get_type() {
                    xlib::MapNotify if self.is_lock(event.map.window) => lock = Some(event.map.window),
                    xlib::UnmapNotify if lock == Some(event.unmap.window) => lock = None,
                    xlib::DestroyNotify if lock == Some(event.destroy_window.window) => lock = None,
                    _ => {}
                }
            }
        }
        lock
    }

    fn is_lock(&self, window: xlib::Window) -> bool {
        self.name(window).as_deref() == Some("i3lock")
    }

    fn name(&self, window: xlib::Window) -> Option<String> {
        let mut name = ptr::null_mut();
        unsafe {
            if (self.xlib.XFetchName)(self.display, window, &mut name) == 0 || name.is_null() {
                return None;
            }
            let text = CStr::from_ptr(name).to_string_lossy().into_owned();
            (self.xlib.XFree)(name.cast());
            Some(text)
        }
    }

    pub fn monitors(&self) -> Result<Vec<Monitor>, String> {
        let randr = xrandr::Xrandr::open().map_err(|e| format!("matrix-saver: libXrandr: {e}"))?;
        let mut count = 0;
        unsafe {
            let list = (randr.XRRGetMonitors)(self.display, self.root, xlib::True, &mut count);
            if list.is_null() {
                return Err("matrix-saver: no monitors".into());
            }
            let monitors = std::slice::from_raw_parts(list, count as usize)
                .iter()
                .map(|m| Monitor { x: m.x, y: m.y, width: m.width as u32, height: m.height as u32 })
                .collect();
            (randr.XRRFreeMonitors)(list);
            Ok(monitors)
        }
    }
}
