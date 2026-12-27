//! Windows has an I-beam slot but no zoom slots. Inspect only the active
//! cursor bitmap, never a window's contents. Most handles are stable across
//! many frames, so cache misses (including non-zoom cursors) as well as hits.
use super::overlay::cursor_values;
use crate::motion::Tool;
use std::{collections::VecDeque, f32::consts::TAU};
use windows_sys::Win32::{
    Foundation::SIZE,
    Graphics::Gdi::{BITMAP, DeleteObject, GetObjectW},
    UI::WindowsAndMessaging::{GetIconInfo, HCURSOR, ICONINFO},
};

#[derive(Default)]
pub(super) struct Shapes(VecDeque<(HCURSOR, Option<Tool>)>);

impl Shapes {
    pub fn recognize(&mut self, cursor: HCURSOR) -> Option<Tool> {
        if let Some((_, tool)) = self.0.iter().find(|(key, _)| *key == cursor) {
            return *tool;
        }
        let image = Shape::read(cursor)?;
        let tool = image.identify();
        self.0.truncate(23);
        self.0.push_front((cursor, tool));
        tool
    }
}

struct Shape {
    width: i32,
    height: i32,
    x: i32,
    y: i32,
    values: Vec<u8>,
}

impl Shape {
    fn read(cursor: HCURSOR) -> Option<Self> {
        let mut info = ICONINFO::default();
        let mut mask = BITMAP::default();
        unsafe {
            if GetIconInfo(cursor, &mut info) == 0 {
                return None;
            }
            // The two bitmaps are copies owned by us. The HCURSOR belongs
            // to the foreground application, even when its shape changes.
            let got = GetObjectW(
                info.hbmMask,
                size_of::<BITMAP>() as i32,
                (&raw mut mask).cast(),
            );
            DeleteObject(info.hbmMask);
            if !info.hbmColor.is_null() {
                DeleteObject(info.hbmColor);
            }
            if got == 0 {
                return None;
            }
        }
        let width = mask.bmWidth;
        let height = mask.bmHeight / if info.hbmColor.is_null() { 2 } else { 1 };
        if !(8..=256).contains(&width)
            || !(8..=256).contains(&height)
            || info.xHotspot >= width as u32
            || info.yHotspot >= height as u32
        {
            return None;
        }
        Some(Self {
            width,
            height,
            x: info.xHotspot as i32,
            y: info.yHotspot as i32,
            values: cursor_values(
                cursor,
                SIZE {
                    cx: width,
                    cy: height,
                },
            )?,
        })
    }

    fn at(&self, x: i32, y: i32) -> u8 {
        if x < 0 || x >= self.width || y < 0 || y >= self.height {
            return 128;
        }
        self.values[(y * self.width + x) as usize]
    }

    fn identify(&self) -> Option<Tool> {
        let visible = |x, y| self.at(x, y).abs_diff(128) > 40;
        // Radial bounds through the hotspot exclude the diagonal handle.
        let left = (0..=self.x).find(|&x| visible(x, self.y))?;
        let right = (self.x..self.width).rev().find(|&x| visible(x, self.y))?;
        let top = (0..=self.y).find(|&y| visible(self.x, y))?;
        let bottom = (self.y..self.height).rev().find(|&y| visible(self.x, y))?;
        let w = right + 1 - left;
        let h = bottom + 1 - top;
        let cx = (left + right) as f32 * 0.5;
        let cy = (top + bottom) as f32 * 0.5;
        let r = (w + h) as f32 * 0.25;
        if (cx - self.x as f32).abs() > 1. + r * 0.18 || (cy - self.y as f32).abs() > 1. + r * 0.18
        {
            return None;
        }
        // Non-system text cursors drawn by some editors. Require both
        // horizontal caps and a clean, narrow vertical stem.
        if w * 3 <= h && h >= 10 {
            let span = |y| (0..self.width).filter(|&x| visible(x, y)).count() as i32;
            let cap = |y| (-1..=1).map(|i| span(y + i)).max().unwrap_or(0);
            let stem = top + h / 4..=bottom - h / 4;
            if cap(top).min(cap(bottom)) >= w.max(2) * 2
                && stem
                    .into_iter()
                    .all(|y| visible(self.x, y) && span(y) <= w + 1)
            {
                return Some(Tool::Text);
            }
            return None;
        }
        if !(4.5..=66.).contains(&r) || (w - h).abs() as f32 > 0.35 * r {
            return None;
        }
        let sample =
            |x: f32, y: f32| self.at((cx + x * r).round() as i32, (cy + y * r).round() as i32);
        let marked = |x, y| sample(x, y).abs_diff(128) > 40;
        // A round rim surrounding the hot point. Crosshairs, resize arrows,
        // empty hands and the plain plus cursor must not pass this test.
        let rim = (0..24)
            .filter(|&i| {
                let (s, c) = (TAU * i as f32 / 24.).sin_cos();
                [0.80, 0.9, 1., 1.08]
                    .into_iter()
                    .any(|a| marked(a * c, a * s))
            })
            .count();
        if rim < 21 {
            return None;
        }
        let extension = |x: f32, y: f32| {
            [1.00, 1.12, 1.24, 1.36, 1.48]
                .into_iter()
                .filter(|&a| {
                    [-0.10, 0., 0.10]
                        .into_iter()
                        .any(|offset| marked(x * (a + offset), y * (a - offset)))
                })
                .count()
        };
        let stems = [
            extension(1., 1.),
            extension(-1., 1.),
            extension(1., -1.),
            extension(-1., -1.),
        ];
        if stems.iter().filter(|&&n| n >= 2).count() != 1 {
            return None;
        }
        // Compare strokes to the inside of the lens, independent of whether
        // that area is light, dark or transparent.
        let mut bg = [
            sample(-0.4, -0.4),
            sample(0.4, -0.4),
            sample(-0.4, 0.4),
            sample(0.4, 0.4),
        ];
        // A bright glint or the handle can intrude into one quadrant of a
        // small lens. Use the median and require agreement in the other three.
        bg.sort_unstable();
        let fill = bg[1].midpoint(bg[2]);
        if bg.iter().filter(|&&v| v.abs_diff(fill) <= 53).count() < 3 {
            return None;
        }
        let ink = |x, y| sample(x, y).abs_diff(fill) > 62 && marked(x, y);
        let stroke = |x: f32, y: f32| {
            [-0.1, 0., 0.1].into_iter().any(|offset| {
                if x == 0. {
                    ink(offset, y)
                } else {
                    ink(x, offset)
                }
            })
        };
        if !stroke(-0.32, 0.) || !stroke(0.32, 0.) || !stroke(0., 0.) {
            return None;
        }
        match (stroke(0., -0.36), stroke(0., 0.36)) {
            (true, true) => Some(Tool::ZoomIn(r.round() as u16)),
            (false, false) => Some(Tool::ZoomOut(r.round() as u16)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bitmap(side: i32, pixel: impl Fn(i32, i32) -> u8) -> Shape {
        let center = side / 2;
        let values = (0..side * side)
            .map(|i| pixel(i % side - center, i / side - center))
            .collect();
        Shape {
            width: side,
            height: side,
            x: center,
            y: center,
            values,
        }
    }

    #[test]
    fn lens_requires_a_ring_a_handle_and_a_signed_center() {
        for r in [6, 9, 12, 18, 24] {
            for plus in [true, false] {
                for paper in [0, 128, 255] {
                    let ink = if paper == 0 { 255 } else { 0 };
                    let lens = |handle: bool, sign: bool| {
                        bitmap(4 * r, |x, y| {
                            let d = x * x + y * y;
                            if handle && x >= r / 2 && x <= r * 3 / 2 && (x - y).abs() <= r / 5 {
                                return ink;
                            }
                            if d > r * r {
                                return 128;
                            }
                            if d * 100 >= r * r * 65
                                || (sign
                                    && ((y.abs() <= r / 8 && x.abs() <= r / 2)
                                        || (plus && x.abs() <= r / 8 && y.abs() <= r / 2)))
                            {
                                ink
                            } else {
                                paper
                            }
                        })
                    };
                    let observed = lens(true, true).identify();
                    assert!(
                        matches!(
                            (plus, observed),
                            (true, Some(Tool::ZoomIn(_))) | (false, Some(Tool::ZoomOut(_)))
                        ),
                        "radius {r} plus {plus} fill {paper} got {observed:?}"
                    );
                    assert!(lens(false, true).identify().is_none());
                    assert!(lens(true, false).identify().is_none());
                }
            }
        }
    }

    #[test]
    fn custom_text_stem_is_distinct_from_crosshairs_and_resize_handles() {
        let beam = bitmap(32, |x, y| {
            if (x == 0 && y.abs() <= 10) || (y.abs() == 10 && x.abs() <= 4) {
                255
            } else {
                128
            }
        });
        assert_eq!(beam.identify(), Some(Tool::Text));
        for cursor in [
            bitmap(32, |x, y| if x == 0 || y == 0 { 0 } else { 128 }),
            bitmap(32, |x, _| if x == 0 { 255 } else { 128 }),
            bitmap(32, |x, y| {
                if x == 0 || x.abs() + y.abs() == 14 && y.abs() > 8 {
                    0
                } else {
                    128
                }
            }),
        ] {
            assert_eq!(cursor.identify(), None);
        }
    }
}
