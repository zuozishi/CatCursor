//! A click stays at its screen position while the pet can move, turn or drag.
//! The small, click-through window is owned by the pet and stays above it.
use super::overlay::Overlay;
use crate::{
    art::pointer::{RING_RADIUS, ring},
    motion::{Input, Tool},
};
use std::{
    io,
    time::{Duration, Instant},
};
use tiny_skia::{Color, Pixmap, Point};
use windows_sys::Win32::Foundation::{HWND, POINT};

const DURATION: Duration = Duration::from_millis(390);

pub(super) struct Feedback {
    layer: Overlay,
    click: Option<Click>,
}

struct Click {
    start: Instant,
    position: POINT,
    scale: f32,
    image: Pixmap,
}

impl Feedback {
    pub fn new(owner: HWND) -> io::Result<Self> {
        Ok(Self {
            layer: Overlay::new(owner)?,
            click: None,
        })
    }

    pub fn clear(&mut self) {
        self.click = None;
        self.layer.hide();
    }

    pub fn step(&mut self, now: Instant, input: Input, press_at: Option<POINT>) -> io::Result<()> {
        // Trigger on a down edge only. Keep text and native magnifiers clear.
        if input.pressed != 0 && matches!(input.tool, None | Some(Tool::Resize(_))) {
            let half = ((RING_RADIUS + 3.) * input.scale).ceil() as u32;
            let side = 2 * half + 1;
            self.click = Some(Click {
                start: now,
                position: press_at.unwrap_or(POINT {
                    x: input.x,
                    y: input.y,
                }),
                scale: input.scale,
                image: Pixmap::new(side, side).unwrap(),
            });
        }
        let Some(click) = &mut self.click else {
            return Ok(());
        };
        let elapsed = now.duration_since(click.start);
        if elapsed >= DURATION {
            self.clear();
            return Ok(());
        }
        let side = click.image.width();
        let half = (side / 2) as i32;
        let center = half as f32 + 0.5;
        click.image.fill(Color::TRANSPARENT);
        ring(
            &mut click.image,
            Point::from_xy(center, center),
            click.scale,
            elapsed.div_duration_f32(DURATION),
        );
        self.layer.present(
            click.position.x - half,
            click.position.y - half,
            None,
            (side, side),
            click.image.data(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::null_mut;
    use windows_sys::Win32::{Foundation::RECT, UI::WindowsAndMessaging::*};

    // Use real layered windows outside the desktop. No global input is sent
    // and neither the system cursor nor a running CatCursor instance changes.
    #[test]
    fn click_stays_at_the_down_event_until_expiry_even_when_dragging() -> io::Result<()> {
        let owner = Overlay::new(null_mut())?;
        let mut feedback = Feedback::new(owner.hwnd)?;
        let hwnd = feedback.layer.hwnd;
        let now = Instant::now();
        let origin = POINT {
            x: unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) } - 600,
            y: unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) } - 600,
        };
        let mut sample = Input {
            x: origin.x + 40,
            y: origin.y + 90,
            pressed: 1,
            down: 1,
            scale: 1.5,
            ..Default::default()
        };
        feedback.step(now, sample, Some(origin))?;
        unsafe {
            assert_ne!(IsWindowVisible(hwnd), 0);
            assert_eq!(GetAncestor(hwnd, GA_ROOTOWNER), owner.hwnd);
            assert_eq!(
                SendMessageW(hwnd, WM_NCHITTEST, 0, 0),
                HTTRANSPARENT as isize
            );
            assert_eq!(
                SendMessageW(hwnd, WM_MOUSEACTIVATE, 0, 0),
                MA_NOACTIVATE as isize
            );
        }
        sample.pressed = 0;
        sample.scale = 2.;
        sample.x += 180;
        for ms in [90, 240, 380] {
            feedback.step(now + Duration::from_millis(ms), sample, None)?;
            let mut rect = RECT::default();
            assert_ne!(unsafe { GetWindowRect(hwnd, &mut rect) }, 0);
            assert_eq!((rect.left + 41, rect.top + 41), (origin.x, origin.y));
            assert_eq!((rect.right - rect.left, rect.bottom - rect.top), (83, 83));
        }
        feedback.step(now + DURATION, sample, None)?;
        assert_eq!(unsafe { IsWindowVisible(hwnd) }, 0);
        feedback.step(now + 2 * DURATION, sample, None)?;
        assert!(feedback.click.is_none());
        Ok(())
    }

    #[test]
    fn quick_presses_restart_but_wheel_and_text_do_not_start_a_ring() -> io::Result<()> {
        let owner = Overlay::new(null_mut())?;
        let mut feedback = Feedback::new(owner.hwnd)?;
        let mut now = Instant::now();
        let mut input = Input {
            x: -20000,
            y: -20000,
            wheel: 120,
            ..Default::default()
        };
        feedback.step(now, input, None)?;
        assert!(feedback.click.is_none());
        input.wheel = 0;
        for button in [1, 1, 2, 4, 3] {
            now += Duration::from_millis(120);
            input.pressed = button;
            input.x += 16;
            feedback.step(now, input, None)?;
            let click = feedback.click.as_ref().unwrap();
            assert_eq!(click.start, now);
            assert_eq!(click.position.x, input.x);
        }
        feedback.clear();
        assert_eq!(unsafe { IsWindowVisible(feedback.layer.hwnd) }, 0);
        for tool in [Tool::Text, Tool::ZoomIn(12), Tool::ZoomOut(12)] {
            input.tool = Some(tool);
            feedback.step(now, input, None)?;
            assert!(feedback.click.is_none());
        }
        Ok(())
    }
}
