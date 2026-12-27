//! The native cursor, the temporary click window and the paw preview use the
//! same geometry. Only the preview paints both parts into the pet image.
use super::ink::{Ink, ease, oval, paint};
use tiny_skia::{FillRule, Pixmap, Point, Stroke, Transform};

const INK: u32 = 0x161437;
const CREAM: u32 = 0xfff9e9;
pub const RING_RADIUS: f32 = 24.;

pub fn dot(pix: &mut Pixmap, center: Point, scale: f32) {
    // Two thirds of the diameter is the solid dark core.
    for (radius, color) in [(5.25, 0xffffff), (3.5, INK)] {
        let r = radius * scale;
        pix.fill_path(
            &oval(center.x, center.y, r, r),
            &paint(color, 255),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

pub fn ring(pix: &mut Pixmap, center: Point, scale: f32, progress: f32) {
    let remaining = 1. - progress;
    let radius = (RING_RADIUS - (RING_RADIUS - 8.5) * remaining.powi(3)) * scale;
    let width = 1. + 3. * remaining;
    let opacity = ease(remaining / 0.45);
    let circle = oval(center.x, center.y, radius, radius);
    // A fine translucent edge keeps the pale ring visible on white windows.
    for (color, alpha, w) in [(INK, 60., width + 1.6), (CREAM, 255., width)] {
        pix.stroke_path(
            &circle,
            &paint(color, (alpha * opacity).round() as u8),
            &Stroke {
                width: w * scale,
                ..Default::default()
            },
            Transform::identity(),
            None,
        );
    }
}

pub(super) fn preview(d: &mut Ink, phase: f32) {
    let center = d.hot;
    let scale = d.origin.sx;
    ring(d.foreground(), center, scale, phase);
    dot(d.foreground(), center, scale);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_expands_around_a_clear_center_then_fades_without_clipping() {
        for scale in [1., 1.25, 1.5, 2., 3., 5.] {
            let half = ((RING_RADIUS + 3.) * scale).ceil() as u32;
            let side = half * 2 + 1;
            let c = half as f32 + 0.5;
            let sample = |progress| {
                let mut pix = Pixmap::new(side, side).unwrap();
                ring(&mut pix, Point::from_xy(c, c), scale, progress);
                let alpha = |x, y| pix.pixel(x, y).unwrap().alpha();
                assert_eq!(alpha(half, half), 0);
                for i in 0..side {
                    assert_eq!(
                        alpha(i, 0) | alpha(i, side - 1) | alpha(0, i) | alpha(side - 1, i),
                        0
                    );
                }
                (0..=half)
                    .map(|x| alpha(half + x, half))
                    .collect::<Vec<_>>()
            };
            let start = sample(0.);
            let middle = sample(0.5);
            let end = sample(0.9);
            let peak = |row: &[u8]| *row.iter().max().unwrap();
            assert_eq!(peak(&start), 255);
            assert!(middle.iter().position(|&a| a > 0) > start.iter().rposition(|&a| a > 0));
            assert!(peak(&end) > 0 && peak(&end) < peak(&middle) / 2);
            assert_eq!(peak(&sample(1.)), 0);
        }
    }
}
