//! Keeps a picture of the desktop (without this window) for the glass to refract.
//! Frames stay in memory on this PC; nothing is saved or sent. Windows 10 2004+.

/// One half-size BGRA picture of the whole desktop.
pub struct Frame {
    pub x: i32,
    pub y: i32,
    pub w: i32, // desktop pixels covered
    pub h: i32,
    pub tw: i32, // picture size
    pub th: i32,
    pub pixels: Vec<u8>,
}

#[cfg(windows)]
pub use win::{show_in_alt_tab, window_handle, Capture};

#[cfg(windows)]
mod win {
    use super::Frame;
    use eframe::CreationContext;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    /// The window is normally visible to screen sharing, recordings and screenshots.
    /// A snapshot of the desktop is taken only now and then (at start, after the window has been
    /// moved, or on request): for a moment the window is hidden from capture, the desktop is
    /// copied, and the window is visible again. Between snapshots the glass refracts the last one.
    pub struct Capture {
        hwnd: HWND,
        latest: Arc<Mutex<Option<Frame>>>,
        want: Arc<AtomicBool>,
        drag: Option<(POINT, RECT)>,
    }

    /// Native window handle for `Capture::new`.
    pub fn window_handle(cc: &CreationContext<'_>) -> Option<isize> {
        let RawWindowHandle::Win32(h) = cc.window_handle().ok()?.as_raw() else { return None };
        Some(h.hwnd.get())
    }

    impl Capture {
        pub fn new(raw: isize) -> Self {
            let hwnd = raw as HWND;
            let latest = Arc::new(Mutex::new(None));
            let want = Arc::new(AtomicBool::new(true)); // first snapshot right away
            let (out, ask) = (latest.clone(), want.clone());
            let raw = hwnd as isize;
            std::thread::spawn(move || {
                let hwnd = raw as HWND;
                let mut grabber: Option<Grabber> = None;
                loop {
                    if ask.swap(false, SeqCst) {
                        // Hide the window from capture so the glass never sees itself. If Windows
                        // refuses (older than Windows 10 2004), skip: no snapshot is better than a
                        // self-reflection.
                        if unsafe { SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) } != 0 {
                            std::thread::sleep(Duration::from_millis(140));
                            let (x, y, w, h) = unsafe {
                                (
                                    GetSystemMetrics(SM_XVIRTUALSCREEN),
                                    GetSystemMetrics(SM_YVIRTUALSCREEN),
                                    GetSystemMetrics(SM_CXVIRTUALSCREEN),
                                    GetSystemMetrics(SM_CYVIRTUALSCREEN),
                                )
                            };
                            if grabber.as_ref().map(|g| g.key) != Some((x, y, w, h)) {
                                grabber = Grabber::new(x, y, w, h);
                            }
                            let frame = grabber.as_ref().and_then(|g| g.grab());
                            unsafe { SetWindowDisplayAffinity(hwnd, WDA_NONE) };
                            if let Some(frame) = frame {
                                *out.lock().unwrap() = Some(frame);
                            }
                        }
                    }
                    std::thread::sleep(Duration::from_millis(30));
                }
            });
            Capture { hwnd, latest, want, drag: None }
        }

        /// Takes a fresh snapshot of the desktop (the window blinks out of screen share briefly).
        pub fn refresh(&self) {
            self.want.store(true, SeqCst);
        }

        /// Call every frame: returns a new picture if there is one.
        pub fn update(&mut self) -> Option<Frame> {
            self.latest.lock().unwrap().take()
        }

        /// Top left of the window's content, in desktop pixels.
        pub fn origin(&self) -> (i32, i32) {
            let mut p = POINT { x: 0, y: 0 };
            unsafe { ClientToScreen(self.hwnd, &mut p) };
            (p.x, p.y)
        }

        /// Moves the window ourselves: the system drag loop stalls repainting.
        /// A new snapshot is requested only when the drag ended with the window somewhere else,
        /// so a plain click (or a tiny jitter) never makes the glass update.
        pub fn drag(&mut self, started: bool, held: bool) {
            let mut finished: Option<RECT> = None;
            unsafe {
                let mut cursor = POINT { x: 0, y: 0 };
                GetCursorPos(&mut cursor);
                if started {
                    let mut r: RECT = std::mem::zeroed();
                    GetWindowRect(self.hwnd, &mut r);
                    self.drag = Some((cursor, r));
                }
                if !held {
                    if let Some((_, r)) = self.drag.take() {
                        finished = Some(r);
                    }
                }
                if let Some((from, r)) = self.drag {
                    SetWindowPos(
                        self.hwnd, std::ptr::null_mut(),
                        r.left + cursor.x - from.x, r.top + cursor.y - from.y, 0, 0,
                        SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
                if let Some(before) = finished {
                    let mut now: RECT = std::mem::zeroed();
                    GetWindowRect(self.hwnd, &mut now);
                    if (now.left - before.left).abs() > 3 || (now.top - before.top).abs() > 3 {
                        self.refresh();
                    }
                }
            }
        }
    }

    /// Makes the window show up in Alt+Tab and on the taskbar.
    pub fn show_in_alt_tab(cc: &CreationContext<'_>) {
        let Ok(handle) = cc.window_handle() else { return };
        let RawWindowHandle::Win32(h) = handle.as_raw() else { return };
        let hwnd = h.hwnd.get() as HWND;
        unsafe {
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as isize;
            let ex = (ex | WS_EX_APPWINDOW as isize) & !(WS_EX_TOOLWINDOW as isize);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex as _);
            SetWindowPos(
                hwnd, std::ptr::null_mut(), 0, 0, 0, 0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
            // A visible window only picks up the new style after being hidden and shown again.
            if IsWindowVisible(hwnd) != 0 {
                ShowWindow(hwnd, SW_HIDE);
                ShowWindow(hwnd, SW_SHOWNA);
            }
        }
    }

    /// Long-lived GDI objects, so each capture is one blit straight into a DIB section.
    struct Grabber {
        key: (i32, i32, i32, i32),
        screen: HDC,
        dc: HDC,
        bitmap: HBITMAP,
        bits: *const u8,
        tw: i32,
        th: i32,
    }

    impl Grabber {
        fn new(x: i32, y: i32, w: i32, h: i32) -> Option<Self> {
            let (tw, th) = (w / 2, h / 2);
            if tw <= 0 || th <= 0 {
                return None;
            }
            unsafe {
                let screen = GetDC(std::ptr::null_mut());
                if screen.is_null() {
                    return None;
                }
                let dc = CreateCompatibleDC(screen);
                let mut info: BITMAPINFO = std::mem::zeroed();
                info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
                info.bmiHeader.biWidth = tw;
                info.bmiHeader.biHeight = -th; // top row first
                info.bmiHeader.biPlanes = 1;
                info.bmiHeader.biBitCount = 32;
                info.bmiHeader.biCompression = BI_RGB;
                let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
                let bitmap = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
                if dc.is_null() || bitmap.is_null() || bits.is_null() {
                    if !bitmap.is_null() {
                        DeleteObject(bitmap);
                    }
                    if !dc.is_null() {
                        DeleteDC(dc);
                    }
                    ReleaseDC(std::ptr::null_mut(), screen);
                    return None;
                }
                SelectObject(dc, bitmap);
                SetStretchBltMode(dc, COLORONCOLOR);
                Some(Grabber { key: (x, y, w, h), screen, dc, bitmap, bits: bits as *const u8, tw, th })
            }
        }

        fn grab(&self) -> Option<Frame> {
            let (x, y, w, h) = self.key;
            unsafe {
                if StretchBlt(self.dc, 0, 0, self.tw, self.th, self.screen, x, y, w, h, SRCCOPY) == 0 {
                    return None;
                }
                GdiFlush();
                let len = (self.tw * self.th * 4) as usize;
                let pixels = std::slice::from_raw_parts(self.bits, len).to_vec();
                Some(Frame { x, y, w, h, tw: self.tw, th: self.th, pixels })
            }
        }
    }

    impl Drop for Grabber {
        fn drop(&mut self) {
            unsafe {
                DeleteDC(self.dc);
                DeleteObject(self.bitmap);
                ReleaseDC(std::ptr::null_mut(), self.screen);
            }
        }
    }
}

/// Other systems: no capture, the glass stays a plain dark pane.
#[cfg(not(windows))]
pub fn show_in_alt_tab(_: &eframe::CreationContext<'_>) {}

#[cfg(not(windows))]
pub fn window_handle(_: &eframe::CreationContext<'_>) -> Option<isize> {
    None
}

#[cfg(not(windows))]
pub struct Capture;

#[cfg(not(windows))]
impl Capture {
    pub fn new(_raw: isize) -> Self {
        Capture
    }
    pub fn update(&mut self) -> Option<Frame> {
        None
    }
    pub fn origin(&self) -> (i32, i32) {
        (0, 0)
    }
    pub fn drag(&mut self, _: bool, _: bool) {}
    pub fn refresh(&self) {}
}
