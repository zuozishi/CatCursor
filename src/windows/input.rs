use std::{
    io,
    ptr::{null, null_mut},
};

use tiny_skia::{Pixmap, Point};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::{
        CreateBitmap, DeleteObject, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO,
        MonitorFromPoint,
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
        Input::{KeyboardAndMouse::*, *},
        WindowsAndMessaging::*,
    },
};

use super::shape::Shapes;
use crate::{
    Shared,
    art::pointer,
    motion::{Input, ResizeAxis, Tool},
};

const HOTKEY: i32 = 1;

pub(super) struct Hotkey(pub Option<&'static str>);

impl Hotkey {
    pub fn register() -> Self {
        let modifiers = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
        for (vk, label) in [(VK_P, "P"), (VK_F9, "F9"), (VK_F10, "F10"), (VK_F11, "F11")] {
            if unsafe { RegisterHotKey(null_mut(), HOTKEY, modifiers, vk as _) } != 0 {
                return Self(Some(label));
            }
        }
        Self(None)
    }

    pub fn warning(&self) -> Option<String> {
        self.0
            .is_none()
            .then(|| "快捷键已被占用，可在窗口中切换".into())
    }
}

impl Drop for Hotkey {
    fn drop(&mut self) {
        if self.0.is_some() {
            unsafe {
                UnregisterHotKey(null_mut(), HOTKEY);
            }
        }
    }
}

fn register_mouse(hwnd: HWND, flags: RAWINPUTDEVICE_FLAGS) -> io::Result<()> {
    let mouse = RAWINPUTDEVICE {
        usUsagePage: 1, // Generic Desktop
        usUsage: 2,     // Mouse
        dwFlags: flags,
        hwndTarget: hwnd,
    };
    if unsafe { RegisterRawInputDevices(&mouse, 1, size_of::<RAWINPUTDEVICE>() as _) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(super) fn pump(shared: &Shared) -> (Input, Option<POINT>) {
    let mut input = Input::default();
    let mut press_at = None;
    let mut msg = MSG::default();
    // Bound each batch so a high-rate mouse cannot starve the renderer.
    for _ in 0..512 {
        if unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) } == 0 {
            break;
        }
        match msg.message {
            WM_INPUT => {
                let before = input.pressed;
                mouse_message(msg.lParam, &mut input);
                if input.pressed != before {
                    // The pointer can already have moved by the time we sample it.
                    press_at = Some(msg.pt);
                }
            }
            WM_HOTKEY if msg.wParam == HOTKEY as usize => shared.toggle(),
            WM_QUIT => {
                shared.quit();
                break;
            }
            _ => {}
        }
        // DefWindowProc also releases foreground WM_INPUT resources.
        unsafe {
            DispatchMessageW(&msg);
        }
    }
    (input, press_at)
}

fn mouse_message(data: LPARAM, input: &mut Input) {
    let mut packet = RAWINPUT::default();
    let mut bytes = size_of::<RAWINPUT>() as u32;
    let count = unsafe {
        GetRawInputData(
            data as _,
            RID_INPUT,
            (&raw mut packet).cast(),
            &mut bytes,
            size_of::<RAWINPUTHEADER>() as _,
        )
    };
    if count != size_of::<RAWINPUT>() as u32 || packet.header.dwType != RIM_TYPEMOUSE {
        return;
    }
    let event = unsafe { packet.data.mouse.Anonymous.Anonymous };
    record_mouse(input, event.usButtonFlags as u32, event.usButtonData as i16);
}

fn record_mouse(input: &mut Input, flags: u32, delta: i16) {
    for (flag, bit) in [
        (RI_MOUSE_LEFT_BUTTON_DOWN, 1),
        (RI_MOUSE_RIGHT_BUTTON_DOWN, 2),
        (RI_MOUSE_MIDDLE_BUTTON_DOWN, 4),
    ] {
        if flags & flag != 0 {
            input.pressed |= bit;
        }
    }
    if flags & (RI_MOUSE_WHEEL | RI_MOUSE_HWHEEL) != 0 {
        input.wheel += i32::from(delta);
    }
}

/// Read only these keys. No keyboard input sink or global hooks are necessary.
fn down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key as _) < 0 }
}

fn volume_keys() -> (bool, bool) {
    let mut state = 0i16;
    for key in [VK_VOLUME_UP, VK_VOLUME_DOWN, VK_VOLUME_MUTE] {
        state |= unsafe { GetAsyncKeyState(key as _) };
    }
    (state < 0, state & 1 != 0)
}

const SLOTS: [SYSTEM_CURSOR_ID; 9] = [
    OCR_NORMAL,
    OCR_HAND,
    OCR_WAIT,
    OCR_APPSTARTING,
    OCR_IBEAM,
    OCR_SIZENS,
    OCR_SIZEWE,
    OCR_SIZENWSE,
    OCR_SIZENESW,
];
const PRECISE: [SYSTEM_CURSOR_ID; 2] = [OCR_CROSS, OCR_SIZEALL];

fn system_tool(slot: SYSTEM_CURSOR_ID) -> Option<Tool> {
    match slot {
        OCR_IBEAM => Some(Tool::Text),
        OCR_SIZENS => Some(Tool::Resize(ResizeAxis::Vertical)),
        OCR_SIZEWE => Some(Tool::Resize(ResizeAxis::Horizontal)),
        OCR_SIZENWSE => Some(Tool::Resize(ResizeAxis::NwSe)),
        OCR_SIZENESW => Some(Tool::Resize(ResizeAxis::NeSw)),
        _ => None,
    }
}

pub(super) struct Pointer {
    handles: [HCURSOR; SLOTS.len()],
    precise: [HCURSOR; PRECISE.len()],
    custom: Shapes,
    previous: u8,
    volume_down: bool,
    started_drag: bool,
    was_ours: bool,
}

impl Pointer {
    pub fn install(hwnd: HWND, guard: &mut super::Guard) -> io::Result<Self> {
        // RAWINPUT is read-only here. Keep the OS's normal mouse dispatch.
        register_mouse(hwnd, RIDEV_INPUTSINK)?;
        let mut pointer = Self {
            handles: [null_mut(); SLOTS.len()],
            precise: PRECISE.map(|id| unsafe { LoadCursorW(null_mut(), id as usize as _) }),
            custom: Shapes::default(),
            previous: 0,
            volume_down: volume_keys().0,
            started_drag: false,
            was_ours: false,
        };
        guard.arm()?;
        for (slot, handle) in SLOTS.into_iter().zip(&mut pointer.handles) {
            let marker = marker(slot)?;
            unsafe {
                // Windows owns and destroys the passed cursor on success.
                if SetSystemCursor(marker, slot) == 0 {
                    let error = io::Error::last_os_error();
                    DestroyCursor(marker);
                    return Err(error);
                }
                *handle = LoadCursorW(null_mut(), slot as usize as _);
                if handle.is_null() {
                    return Err(io::Error::last_os_error());
                }
            }
        }
        Ok(pointer)
    }

    pub fn sample(&mut self, mut input: Input, overlay: HWND, size: u32) -> Option<Input> {
        let mut cursor = CURSORINFO {
            cbSize: size_of::<CURSORINFO>() as _,
            ..Default::default()
        };
        let visible = unsafe { GetCursorInfo(&mut cursor) } != 0
            && cursor.flags == CURSOR_SHOWING
            && !cursor.hCursor.is_null();
        let (held, pulse) = volume_keys();
        input.volume = !self.volume_down && (held || pulse);
        self.volume_down = held;
        input.down = u8::from(down(VK_LBUTTON))
            | (u8::from(down(VK_RBUTTON)) << 1)
            | (u8::from(down(VK_MBUTTON)) << 2);
        // Raw down events survive a quick down/up between samples. Polling
        // additionally covers held buttons, touchpads and accessibility input.
        input.pressed |= input.down & !self.previous;
        self.previous = input.down;
        if !visible {
            self.started_drag = false;
            self.was_ours = false;
            return None;
        }
        let slot = self
            .handles
            .iter()
            .position(|&h| h == cursor.hCursor)
            .map(|i| SLOTS[i]);
        let precision = self.precise.contains(&cursor.hCursor);
        input.tool = match slot {
            Some(id) => system_tool(id),
            None if !precision => self.custom.recognize(cursor.hCursor),
            _ => None,
        };
        input.busy = matches!(slot, Some(OCR_WAIT | OCR_APPSTARTING));
        let ours = slot.is_some() || input.tool.is_some();
        if input.down == 0 {
            self.started_drag = false;
        } else if input.pressed != 0 {
            // A fast pickup can switch to the OLE shape before this sample.
            self.started_drag = ours || self.was_ours;
        }
        self.was_ours = ours;
        // Explorer switches to a custom OLE cursor during file drags. Leave its
        // copy / move badge visible. Leave crosshairs and four-way move alone.
        if !ours && (!self.started_drag || precision) {
            return None;
        }
        let point = cursor.ptScreenPos;
        unsafe {
            let target = WindowFromPoint(point);
            let mut pid = 0;
            if GetWindowThreadProcessId(target, &mut pid) != 0
                && pid == std::process::id()
                && GetAncestor(target, GA_ROOTOWNER) != overlay
            {
                // Keep GPUI controls and the animation preview unobscured.
                self.started_drag = false;
                self.was_ours = false;
                return None;
            }
            let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
            let (mut dx, mut dy) = (96, 96);
            if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) >= 0 {
                input.scale = (dx as f32 / 96.).clamp(1., 5.);
            }
            if let Some(tool) = input.tool {
                let mut info = MONITORINFO {
                    cbSize: size_of::<MONITORINFO>() as _,
                    ..Default::default()
                };
                if GetMonitorInfoW(monitor, &mut info) != 0 {
                    // The nib is normally near the lower left of the sprite.
                    // In a browser address bar the body fits below the point.
                    let clearance = (size as f32 * input.scale * 1.12).ceil() as i32;
                    let right = info.rcMonitor.right - point.x < clearance;
                    let left = point.x - info.rcMonitor.left < clearance;
                    let mut top = matches!(tool, Tool::Text | Tool::Resize(_))
                        && point.y - info.rcMonitor.top < clearance;
                    // Changing the side of a diagonal must also change the
                    // height of the grip to keep the slope the same.
                    match tool {
                        Tool::Resize(ResizeAxis::NwSe) if right || left => top = right,
                        Tool::Resize(ResizeAxis::NeSw) if right || left => top = left,
                        _ => {}
                    }
                    input.tool_direction = match (right, top) {
                        (false, false) => 4,
                        (true, false) => 0,
                        (false, true) => 5,
                        (true, true) => 7,
                    };
                }
            }
        }
        input.x = point.x;
        input.y = point.y;
        Some(input)
    }
}

impl Drop for Pointer {
    fn drop(&mut self) {
        let _ = register_mouse(null_mut(), RIDEV_REMOVE);
    }
}

fn marker(slot: SYSTEM_CURSOR_ID) -> io::Result<HCURSOR> {
    let (width, height) = unsafe { (GetSystemMetrics(SM_CXCURSOR), GetSystemMetrics(SM_CYCURSOR)) };
    if !(8..=1024).contains(&width) || !(8..=1024).contains(&height) {
        return Err(io::Error::other("系统光标尺寸无效"));
    }
    if slot != OCR_IBEAM {
        return dot_cursor(width, height, slot == OCR_HAND);
    }
    let (and, xor) = text_masks(width as usize, height as usize);
    let handle = unsafe {
        CreateCursor(
            GetModuleHandleW(null()),
            width / 2,
            height / 2,
            width,
            height,
            and.as_ptr().cast(),
            xor.as_ptr().cast(),
        )
    };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(handle)
}

// Install the dot once as a native alpha cursor. Its center follows the
// hardware pointer even between pet frames and while the click ring fades.
fn dot_cursor(width: i32, height: i32, hand: bool) -> io::Result<HCURSOR> {
    let (x, y) = (width / 2, height / 2);
    let center = Point::from_xy(x as f32 + 0.5, y as f32 + 0.5);
    let scale = (width.min(height) as f32 / 32.).min(3.);
    let mut pix = Pixmap::new(width as u32, height as u32)
        .ok_or_else(|| io::Error::other("系统光标尺寸无效"))?;
    pointer::dot(&mut pix, center, scale * if hand { 1.2 } else { 1. });

    // CreateIconIndirect premultiplies the color bitmap itself. Supplying the
    // layered window's premultiplied format here leaves gray fringes on white.
    let mut bgra = pix.take_demultiplied();
    let stride = (width as usize).div_ceil(16) * 2;
    let mut and = vec![0u8; height as usize * stride];
    for (i, pixel) in bgra.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        pixel.swap(0, 2);
        if pixel[3] == 0 {
            let (row, col) = (i / width as usize, i % width as usize);
            and[row * stride + col / 8] |= 0x80 >> (col % 8);
        }
    }
    unsafe {
        let mask = CreateBitmap(width, height, 1, 1, and.as_ptr().cast());
        if mask.is_null() {
            return Err(io::Error::last_os_error());
        }
        let color = CreateBitmap(width, height, 1, 32, bgra.as_ptr().cast());
        if color.is_null() {
            let error = io::Error::last_os_error();
            DeleteObject(mask);
            return Err(error);
        }
        let cursor = CreateIconIndirect(&ICONINFO {
            fIcon: 0,
            xHotspot: x as u32,
            yHotspot: y as u32,
            hbmMask: mask,
            hbmColor: color,
        });
        // CreateIconIndirect copies the bitmaps, even for a shared system slot.
        let result = if cursor.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(cursor)
        };
        DeleteObject(color);
        DeleteObject(mask);
        result
    }
}

fn text_masks(width: usize, height: usize) -> (Vec<u8>, Vec<u8>) {
    let stride = width.div_ceil(16) * 2;
    let mut and = vec![0xff; height * stride];
    let mut xor = vec![0; height * stride];
    let scale = (width.min(height) as f32 / 32.).clamp(1., 3.);
    for y in 0..height {
        for x in 0..width {
            let dx = x.abs_diff(width / 2) as f32 / scale;
            let dy = y.abs_diff(height / 2) as f32 / scale;
            let cap = (dy - 6.).abs();
            let dark = (dx < 0.55 && dy <= 6.) || (cap < 0.55 && dx <= 2.2);
            if (dx < 1.4 && dy <= 7.) || (cap < 1.5 && dx <= 3.1) {
                let index = y * stride + x / 8;
                let bit = 0x80 >> (x % 8);
                and[index] &= !bit;
                if !dark {
                    xor[index] |= bit;
                }
            }
        }
    }
    (and, xor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_border_and_corner_slots_are_distinct() {
        for (id, axis) in [32645, 32644, 32642, 32643]
            .into_iter()
            .zip(ResizeAxis::ALL)
        {
            assert!(SLOTS.contains(&id) && !PRECISE.contains(&id));
            assert_eq!(system_tool(id), Some(Tool::Resize(axis)));
        }
        for id in [OCR_CROSS, OCR_SIZEALL] {
            assert!(!SLOTS.contains(&id) && PRECISE.contains(&id));
        }
    }

    #[test]
    fn fast_clicks_and_signed_scroll_are_preserved() {
        let mut sample = Input::default();
        record_mouse(&mut sample, RI_MOUSE_LEFT_BUTTON_DOWN, 0);
        record_mouse(&mut sample, RI_MOUSE_LEFT_BUTTON_UP, 0);
        record_mouse(
            &mut sample,
            RI_MOUSE_RIGHT_BUTTON_DOWN | RI_MOUSE_MIDDLE_BUTTON_DOWN,
            0,
        );
        record_mouse(&mut sample, RI_MOUSE_WHEEL, -120);
        record_mouse(&mut sample, RI_MOUSE_HWHEEL, 20);
        assert_eq!((sample.pressed, sample.wheel), (7, -100));
    }

    #[test]
    fn text_marker_keeps_a_contrasting_thin_stem_and_caps() {
        let (and, xor) = text_masks(32, 32);
        let pixel = |x: usize, y: usize| {
            let byte = y * 4 + x / 8;
            let bit = 0x80 >> (x % 8);
            (and[byte] & bit != 0, xor[byte] & bit != 0)
        };
        assert_eq!(pixel(16, 16), (false, false));
        assert_eq!(pixel(17, 16), (false, true));
        assert_eq!(pixel(18, 16), (true, false));
        assert_eq!(pixel(18, 10), (false, false));
        assert_eq!(pixel(14, 22), (false, false));
    }

    #[test]
    fn native_dots_have_centered_hotspots_light_rims_and_transparent_corners() {
        use super::super::overlay::{cursor_values, cursor_values_on};
        for width in [32, 40, 48, 64, 96] {
            for hand in [false, true] {
                let cursor = dot_cursor(width, width, hand).unwrap();
                let mut info = ICONINFO::default();
                let size = SIZE {
                    cx: width,
                    cy: width,
                };
                let values = cursor_values(cursor, size);
                let white = cursor_values_on(cursor, size, 255);
                unsafe {
                    let ok = GetIconInfo(cursor, &mut info);
                    DestroyCursor(cursor);
                    assert_ne!(ok, 0);
                    DeleteObject(info.hbmMask);
                    DeleteObject(info.hbmColor);
                }
                let mid = width as u32 / 2;
                assert_eq!((info.fIcon, info.xHotspot, info.yHotspot), (0, mid, mid));
                let values = values.unwrap();
                let white = white.unwrap();
                let center = ((width / 2) * width + width / 2) as usize;
                let rim = (width as f32 / 32. * if hand { 5. } else { 4. }).round() as usize;
                assert_eq!(values[0], 128);
                assert_eq!(values[center], 24);
                assert!(values[center + rim] > 220 && values[center - rim] > 220);
                assert_eq!(values[center + rim * 2], 128);
                // A double-premultiplied cursor leaves a dark outline at the
                // partially transparent boundary of the white rim.
                assert!(
                    white[center + rim + 1..=center + rim * 2]
                        .iter()
                        .all(|&v| v >= 253)
                );
            }
        }
    }
}
