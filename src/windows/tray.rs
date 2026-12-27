//! The tray window lives on GPUI's message loop. Native popup menus can
//! therefore stay open without stalling mouse sampling on the overlay thread.
use crate::{Pet, Shared};
use async_channel::Sender;
use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};
use std::{
    cell::Cell,
    io,
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::w,
};

const CLASS: *const u16 = w!("CatCursor.Tray");
const NOTIFY: u32 = WM_APP + 1;
const SHOW: u32 = WM_APP + 2;
const KEY_SELECT: u32 = NIN_SELECT | NINF_KEY;
const MENU_OPEN: usize = 1;
const MENU_PAUSE: usize = 2;
const MENU_EXIT: usize = 3;
const MENU_THEME: usize = 10;
const RETRY: usize = 1;

pub enum Event {
    Open,
    Exit,
}

/// The controller has its own hidden, top-level HWND even before the first
/// settings window. It also receives TaskbarCreated when Explorer restarts.
pub struct Tray {
    hwnd: HWND,
    state: Box<State>,
}

struct State {
    shared: Shared,
    events: Sender<Event>,
    taskbar_created: u32,
    registered: Cell<bool>,
    icon: Cell<HICON>,
    modern: Cell<bool>,
}

pub fn show_existing() {
    unsafe {
        let hwnd = FindWindowW(CLASS, null());
        if !hwnd.is_null() {
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid != 0 {
                AllowSetForegroundWindow(pid);
            }
            PostMessageW(hwnd, SHOW, 0, 0);
        } else {
            // Includes recovery if a notification window could not be created.
            let panel = FindWindowW(w!("Zed::Window"), w!("宠物光标"));
            if !panel.is_null() {
                if IsIconic(panel) != 0 {
                    ShowWindowAsync(panel, SW_RESTORE);
                }
                SetForegroundWindow(panel);
            }
        }
    }
}

impl Tray {
    pub fn install(shared: Shared, events: Sender<Event>) -> io::Result<Self> {
        unsafe {
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: GetModuleHandleW(null()),
                lpszClassName: CLASS,
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err(io::Error::last_os_error());
            }
            let state = Box::new(State {
                shared,
                events,
                registered: Cell::new(false),
                icon: Cell::new(null_mut()),
                taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
                modern: Cell::new(false),
            });
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                CLASS,
                w!("CatCursor.Tray"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                class.hInstance,
                null(),
            );
            if hwnd.is_null() {
                return Err(io::Error::last_os_error());
            }
            // The heap allocation stays at a stable address until Drop clears
            // the HWND association. No mutable reference crosses a message pump.
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, std::ptr::from_ref(&*state) as isize);
            state.add_icon(hwnd);
            Ok(Self { hwnd, state })
        }
    }

    pub fn registered(&self) -> bool {
        self.state.registered.get()
    }

    pub fn refresh(&self) {
        self.state.add_icon(self.hwnd);
    }
}

fn icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as _,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    }
}

fn avatar_icon(pet: &Pet, side: i32) -> HICON {
    let mut bytes = Vec::new();
    let avatar = pet.avatar(side as u32);
    if PngEncoder::new(&mut bytes)
        .write_image(
            &avatar,
            avatar.width(),
            avatar.height(),
            ExtendedColorType::Rgba8,
        )
        .is_err()
    {
        return null_mut();
    }
    // A PNG is a valid 32-bit RT_ICON resource. This handle is private,
    // so it may be released when replaced or after NIM_DELETE.
    unsafe {
        CreateIconFromResourceEx(
            bytes.as_ptr(),
            bytes.len() as u32,
            1,
            0x30000,
            side,
            side,
            LR_DEFAULTCOLOR,
        )
    }
}

impl State {
    fn add_icon(&self, hwnd: HWND) {
        unsafe {
            let mut data = icon_data(hwnd);
            data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
            data.uCallbackMessage = NOTIFY;
            let (_, pet) = self.shared.snapshot();
            let side = GetSystemMetrics(SM_CXSMICON).clamp(16, 256);
            data.hIcon = avatar_icon(&pet, side);
            if data.hIcon.is_null() {
                data.hIcon = LoadImageW(
                    GetModuleHandleW(null()),
                    32512_usize as _,
                    IMAGE_ICON,
                    side,
                    side,
                    LR_DEFAULTCOLOR,
                );
            }
            let tip = format!("宠物光标 · {}", pet.name);
            for (slot, c) in data.szTip.iter_mut().zip(tip.encode_utf16()) {
                *slot = c;
            }
            let (first, retry) = if self.registered.get() {
                (NIM_MODIFY, NIM_ADD)
            } else {
                (NIM_ADD, NIM_MODIFY)
            };
            let ok = !data.hIcon.is_null()
                && (Shell_NotifyIconW(first, &data) != 0 || Shell_NotifyIconW(retry, &data) != 0);
            self.registered.set(ok);
            if ok {
                let old = self.icon.replace(data.hIcon);
                if !old.is_null() {
                    DestroyIcon(old);
                }
                KillTimer(hwnd, RETRY);
                data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                self.modern
                    .set(Shell_NotifyIconW(NIM_SETVERSION, &data) != 0);
            } else {
                if !data.hIcon.is_null() {
                    DestroyIcon(data.hIcon);
                }
                // Login can launch the process before the notification area.
                SetTimer(hwnd, RETRY, 2000, None);
            }
        }
    }

    fn command(&self, hwnd: HWND, id: usize) {
        match id {
            MENU_OPEN => {
                let _ = self.events.try_send(Event::Open);
            }
            MENU_PAUSE => self.shared.toggle(),
            MENU_EXIT => {
                let _ = self.events.try_send(Event::Exit);
            }
            id if id >= MENU_THEME => {
                if let Some(pet) = self.shared.pets().get(id - MENU_THEME)
                    && self.shared.select_pet(&pet.id).is_ok()
                {
                    self.add_icon(hwnd);
                }
            }
            _ => {}
        }
    }

    fn menu(&self, hwnd: HWND, coords: WPARAM) {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            let (settings, selected) = self.shared.snapshot();
            let toggle = if settings.enabled {
                w!("暂停宠物光标")
            } else {
                w!("启用宠物光标")
            };
            AppendMenuW(menu, MF_STRING, MENU_OPEN, w!("打开设置"));
            AppendMenuW(menu, MF_STRING, MENU_PAUSE, toggle);
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            for (i, pet) in self.shared.pets().iter().enumerate() {
                let label: Vec<u16> = pet
                    .name
                    .replace('&', "&&")
                    .encode_utf16()
                    .chain([0])
                    .collect();
                let flags = if selected.id == pet.id {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                };
                AppendMenuW(menu, MF_STRING | flags, MENU_THEME + i, label.as_ptr());
            }
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(menu, MF_STRING, MENU_EXIT, w!("退出宠物光标"));
            SetMenuDefaultItem(menu, MENU_OPEN as _, 0);
            let mut at = POINT {
                x: coords as i16 as i32,
                y: (coords >> 16) as i16 as i32,
            };
            if !self.modern.get() || (at.x == -1 && at.y == -1) {
                GetCursorPos(&mut at);
            }
            SetForegroundWindow(hwnd);
            let id = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
                at.x,
                at.y,
                0,
                hwnd,
                null(),
            );
            PostMessageW(hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);
            self.command(hwnd, id as usize);
        }
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // All access is confined to the UI thread. Tray owns this pointer.
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const State;
    let Some(state) = (unsafe { ptr.as_ref() }) else {
        return unsafe { DefWindowProcW(hwnd, msg, w, l) };
    };
    if msg != 0 && msg == state.taskbar_created {
        state.add_icon(hwnd);
        return 0;
    }
    match msg {
        NOTIFY => match l as u32 & 0xffff {
            NIN_SELECT | KEY_SELECT => state.command(hwnd, MENU_OPEN),
            WM_CONTEXTMENU => state.menu(hwnd, w),
            WM_LBUTTONUP if !state.modern.get() => state.command(hwnd, MENU_OPEN),
            WM_RBUTTONUP if !state.modern.get() => state.menu(hwnd, w),
            _ => {}
        },
        WM_TIMER if w == RETRY => state.add_icon(hwnd),
        WM_GETICON => return state.icon.get() as LRESULT,
        SHOW => state.command(hwnd, MENU_OPEN),
        WM_COMMAND => state.command(hwnd, w & 0xffff),
        WM_CLOSE => state.command(hwnd, MENU_EXIT),
        WM_ENDSESSION if w != 0 => {
            state.shared.quit();
            state.command(hwnd, MENU_EXIT);
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
    0
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            KillTimer(self.hwnd, RETRY);
            Shell_NotifyIconW(NIM_DELETE, &icon_data(self.hwnd));
            let icon = self.state.icon.take();
            if !icon.is_null() {
                DestroyIcon(icon);
            }
            self.state.registered.set(false);
            DestroyWindow(self.hwnd);
        }
    }
}
