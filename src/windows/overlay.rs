//! A small, non-activating layered window. All window, DC and bitmap handles
//! belong to the overlay thread. No screen contents are captured.
use std::{
    io,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};

use windows_sys::{
    Win32::{
        Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
    core::w,
};

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_NCHITTEST => HTTRANSPARENT as _,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as _,
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

pub(super) struct Overlay {
    pub hwnd: HWND,
    dib: Option<Dib>,
    frame: Option<(u64, i32, i32)>,
    raised: Instant,
}

impl Overlay {
    pub fn new(owner: HWND) -> io::Result<Self> {
        unsafe {
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: GetModuleHandleW(null()),
                lpszClassName: if owner.is_null() {
                    w!("CatCursor.Overlay")
                } else {
                    w!("CatCursor.Click")
                },
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err(io::Error::last_os_error());
            }
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOOLWINDOW
                    | WS_EX_TRANSPARENT
                    | WS_EX_TOPMOST,
                class.lpszClassName,
                null(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                owner,
                null_mut(),
                class.hInstance,
                null(),
            );
            if hwnd.is_null() {
                return Err(io::Error::last_os_error());
            }
            Ok(Self {
                hwnd,
                dib: None,
                frame: None,
                raised: Instant::now(),
            })
        }
    }

    pub fn hide(&mut self) {
        if self.frame.take().is_some() {
            unsafe {
                ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }

    pub fn present(
        &mut self,
        x: i32,
        y: i32,
        key: Option<u64>,
        (width, height): (u32, u32),
        pixels: &[u8],
    ) -> io::Result<()> {
        // Keep desktop coordinates signed for monitors left of/above the primary.
        // A transient click image has no cache key and is always uploaded.
        let same = self.frame.is_some_and(|(id, _, _)| Some(id) == key);
        let frame = (key.unwrap_or_default(), x, y);
        if !same {
            let size = SIZE {
                cx: width as i32,
                cy: height as i32,
            };
            if self
                .dib
                .as_ref()
                .is_none_or(|d| d.width != size.cx || d.height != size.cy)
            {
                self.dib = Some(Dib::new(size)?);
            }
            let dib = self.dib.as_mut().unwrap();
            dib.copy(pixels)?;
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let ok = unsafe {
                UpdateLayeredWindow(
                    self.hwnd,
                    null_mut(),
                    &POINT { x, y },
                    &size,
                    dib.dc,
                    &POINT::default(),
                    0,
                    &blend,
                    ULW_ALPHA,
                )
            };
            if ok == 0 {
                return Err(io::Error::last_os_error());
            }
        }
        // Most movement samples only need a position update. Renew z-order
        // periodically as other topmost windows (e.g. menus) come and go.
        let moved = same && self.frame != Some(frame);
        if self.frame.is_none() || moved || self.raised.elapsed() >= Duration::from_millis(300) {
            let ok = unsafe {
                SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    x,
                    y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER,
                )
            };
            if ok == 0 {
                return Err(io::Error::last_os_error());
            }
            self.raised = Instant::now();
        }
        self.frame = Some(frame);
        Ok(())
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}

struct Dib {
    dc: HDC,
    bitmap: HBITMAP,
    stock: HGDIOBJ,
    bits: *mut u8,
    width: i32,
    height: i32,
}

// Draw the cursor resource alone. Gray lets the recognizer distinguish
// transparent holes from both light and dark strokes, including AND/XOR cursors.
pub(super) fn cursor_values(cursor: HCURSOR, size: SIZE) -> Option<Vec<u8>> {
    cursor_values_on(cursor, size, 128)
}

pub(super) fn cursor_values_on(cursor: HCURSOR, size: SIZE, background: u8) -> Option<Vec<u8>> {
    let dib = Dib::new(size).ok()?;
    let count = (size.cx * size.cy) as usize;
    unsafe {
        dib.bits.write_bytes(background, count * 4);
        if DrawIconEx(
            dib.dc,
            0,
            0,
            cursor,
            size.cx,
            size.cy,
            0,
            null_mut(),
            DI_NORMAL,
        ) == 0
        {
            return None;
        }
        GdiFlush();
        let pixels = std::slice::from_raw_parts(dib.bits, count * 4);
        Some(
            pixels
                .as_chunks::<4>()
                .0
                .iter()
                .map(|&[b, g, r, _]| {
                    ((u16::from(r) * 3 + u16::from(g) * 6 + u16::from(b)) / 10) as u8
                })
                .collect(),
        )
    }
}

impl Dib {
    fn new(size: SIZE) -> io::Result<Self> {
        if !(1..=4096).contains(&size.cx) || !(1..=4096).contains(&size.cy) {
            return Err(io::Error::other("光标图像尺寸无效"));
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size.cx,
                biHeight: -size.cy, // top-down rows
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return Err(io::Error::last_os_error());
            }
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() {
                let error = io::Error::last_os_error();
                DeleteDC(dc);
                return Err(error);
            }
            let stock = SelectObject(dc, bitmap);
            if stock.is_null() || bits.is_null() {
                let error = io::Error::last_os_error();
                DeleteDC(dc);
                DeleteObject(bitmap);
                return Err(error);
            }
            Ok(Self {
                dc,
                bitmap,
                stock,
                bits: bits.cast(),
                width: size.cx,
                height: size.cy,
            })
        }
    }

    fn copy(&mut self, rgba: &[u8]) -> io::Result<()> {
        let len = (self.width * self.height * 4) as usize;
        if rgba.len() != len {
            return Err(io::Error::other("光标图像长度无效"));
        }
        // 32 bpp DIB rows have no padding. Both formats use premultiplied alpha.
        let bgra = unsafe { std::slice::from_raw_parts_mut(self.bits, len) };
        for (out, &[r, g, b, a]) in bgra
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(rgba.as_chunks::<4>().0)
        {
            *out = [b, g, r, a];
        }
        Ok(())
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.stock);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
