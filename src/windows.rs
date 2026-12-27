//! Native pointer worker. GPUI owns the settings window on the main thread.
//! The normal desktop mouse stream never passes through our renderer.
mod click;
mod guard;
mod input;
mod overlay;
mod shape;
pub mod startup;
pub mod tray;

use std::{
    io,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::{
    HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
    WindowsAndMessaging::{MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, QS_ALLINPUT},
};

use click::Feedback;
use guard::Guard;
pub use guard::supervise_args;
use input::{Hotkey, Pointer, pump};
use overlay::Overlay;

use crate::{Anchor, Engine, Shared};

pub fn prepare_panel(window: &gpui_kit::Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::{System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*};
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    unsafe {
        let hwnd = handle.hwnd.get() as _;
        // Keep native hit testing, caption buttons and accessibility. DWM
        // expects COLORREF (BGR) and may decline colours in high contrast.
        use windows_sys::Win32::Graphics::Dwm::*;
        for (attribute, color) in [
            (DWMWA_CAPTION_COLOR, 0x00e4f6ff_u32),
            (DWMWA_TEXT_COLOR, 0x00262c31),
            (DWMWA_BORDER_COLOR, 0x00d9e3e9),
        ] {
            DwmSetWindowAttribute(hwnd, attribute as u32, std::ptr::from_ref(&color).cast(), 4);
        }
        // Shared handles are owned by the module, including after a DPI change.
        for (slot, size) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
            let width = GetSystemMetrics(size);
            let icon = LoadImageW(
                GetModuleHandleW(null()),
                32512_usize as _,
                IMAGE_ICON,
                width,
                width,
                LR_SHARED,
            );
            if !icon.is_null() {
                SendMessageW(hwnd, WM_SETICON, slot as _, icon as _);
            }
        }
        // A launcher may have supplied SW_HIDE for the first native window.
        // Only an explicit open request constructs this panel. Queue the
        // reveal after GPUI has processed the initial window placement.
        if IsWindowVisible(hwnd) == 0 {
            ShowWindowAsync(hwnd, SW_SHOW);
        }
    }
}

pub fn run(shared: Shared) {
    if let Err(error) = serve(&shared) {
        disable(&shared, error);
    }
}

fn disable(shared: &Shared, error: io::Error) {
    if shared.settings().enabled {
        shared.toggle();
    }
    shared.report(false, Some(format!("无法启用宠物光标 · {error}")));
}

fn wait_for_input(ms: u32) {
    unsafe {
        MsgWaitForMultipleObjectsEx(0, null(), ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
    }
}

fn serve(shared: &Shared) -> io::Result<()> {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let mut overlay = Overlay::new(null_mut())?;
    let hotkey = Hotkey::register();
    shared.set_shortcut(hotkey.0);
    let mut guard = None;
    shared.report(false, hotkey.warning());
    while !shared.should_quit() {
        pump(shared);
        if shared.should_quit() {
            break;
        }
        if !shared.settings().enabled {
            wait_for_input(80);
            continue;
        }
        let result = active(shared, &mut overlay, &hotkey, &mut guard);
        overlay.hide();
        if let Some(guard) = &mut guard {
            // Keep the guard armed and retry after a transient desktop switch.
            while let Err(error) = guard.restore() {
                if shared.should_quit() {
                    return Err(error);
                }
                shared.report(false, Some("正在恢复系统光标".into()));
                std::thread::sleep(Duration::from_millis(200));
                pump(shared);
            }
        }
        if let Err(error) = result {
            disable(shared, error);
        } else {
            shared.report(false, hotkey.warning());
        }
    }
    Ok(())
}

fn active(
    shared: &Shared,
    overlay: &mut Overlay,
    hotkey: &Hotkey,
    guard: &mut Option<Guard>,
) -> io::Result<()> {
    if guard.as_mut().is_none_or(|g| g.check().is_err()) {
        *guard = Some(Guard::start()?);
    }
    let guard = guard.as_mut().unwrap();
    let mut feedback = Feedback::new(overlay.hwnd)?;
    let mut pointer = Pointer::install(overlay.hwnd, guard)?;
    let mut engine = Engine::default();
    let mut anchor = Anchor::default();
    shared.report(true, hotkey.warning());

    let mut last_tick = Instant::now();
    let mut last_motion = last_tick;
    let mut last_check = last_tick;
    let mut previous = None;
    while !shared.should_quit() {
        let (raw, press_at) = pump(shared);
        let (settings, pet) = shared.snapshot();
        if !settings.enabled || shared.should_quit() {
            break;
        }
        let now = Instant::now();
        if now.duration_since(last_check) >= Duration::from_secs(1) {
            guard.check()?;
            last_check = now;
        }
        if let Some(input) = pointer.sample(raw, overlay.hwnd, settings.size) {
            let pos = (input.x, input.y);
            if previous != Some(pos) || input.pressed != 0 || input.wheel != 0 || input.volume {
                last_motion = now;
            }
            previous = Some(pos);
            let dt = now.duration_since(last_tick).as_secs_f32();
            last_tick = now;
            let frame = engine.tick_pet(dt, input, settings, pet);
            let (ox, oy) = anchor.step(dt, frame);
            overlay.present(
                input.x - ox,
                input.y - oy,
                Some(frame.id),
                (frame.width, frame.height),
                &frame.pixels,
            )?;
            feedback.step(now, input, press_at)?;

            if now.duration_since(last_motion) > Duration::from_millis(900) {
                // Wake on input even when the cat is sleeping.
                wait_for_input(32);
            }
        } else {
            feedback.clear();
            overlay.hide();
            anchor = Anchor::default();
            last_tick = now;
            previous = None;
            wait_for_input(40);
        }
        // Bound polling even while moving rapidly over native precision cursors.
        let remaining = Duration::from_millis(10).saturating_sub(now.elapsed());
        if !remaining.is_zero() {
            std::thread::sleep(remaining);
        }
    }
    Ok(())
}
