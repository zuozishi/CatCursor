//! The same source frames feed the cursor, preview, taskbar and chooser.
//! The hardware pointer is always outside the image on the desktop.
use super::{effects, ink::*, pointer};
use crate::{
    Sprite,
    motion::{Action, Pose},
};
use image::RgbaImage;
use std::f32::consts::{PI, TAU};
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint};

fn stamp(d: &mut Ink, image: &Pixmap, size: f32, x: f32, y: f32, mirror: bool) {
    let (w, h) = (image.width() as f32, image.height() as f32);
    let scale = size / w.max(h);
    let transform = d
        .origin
        .pre_translate(x, y)
        .pre_scale(if mirror { -scale } else { scale }, scale)
        .pre_translate(-w / 2., -h / 2.);
    d.foreground().draw_pixmap(
        0,
        0,
        image.as_ref(),
        &PixmapPaint {
            quality: FilterQuality::Bilinear,
            ..Default::default()
        },
        transform,
        None,
    );
}

fn straight(d: Ink, side: u32) -> RgbaImage {
    RgbaImage::from_raw(side, side, d.finish().take_demultiplied()).unwrap()
}

pub(crate) fn photo_avatar(image: &Pixmap, side: u32) -> RgbaImage {
    let mut d = Ink::new(side, 200.);
    stamp(&mut d, image, 196., 100., 100., false);
    straight(d, side)
}

pub(crate) fn photo_cursor(frames: &[Pixmap], pose: Pose, side: u32) -> Sprite {
    let d = draw(frames, pose, side, false);
    Sprite {
        action: pose.action,
        width: side,
        height: side,
        hot_x: d.hot.x.round() as i32,
        hot_y: d.hot.y.round() as i32,
        pixels: d.finish().take(),
        id: 0,
    }
}

pub(crate) fn photo_preview(frames: &[Pixmap], pose: Pose, side: u32, guides: bool) -> RgbaImage {
    let mut d = draw(frames, pose, side, guides);
    if matches!(
        pose.action,
        Action::LeftPaw | Action::RightPaw | Action::BothPaws
    ) {
        pointer::preview(&mut d, pose.phase);
    }
    straight(d, side)
}

fn draw(frames: &[Pixmap], pose: Pose, side: u32, guides: bool) -> Ink {
    use Action::*;
    let mut d = Ink::new(side, 200.);
    d.guides = guides;
    let p = pose.forward_phase();
    let image = &frames[(p * frames.len() as f32) as usize % frames.len()];
    let t = TAU * p;
    let left = matches!(pose.direction, 3..=5);
    let x = if left { 111. } else { 89. };
    let hx = if left { 26. } else { 174. };
    let hy = 164.;
    d.hot_at(hx, hy);
    let y = match pose.action {
        Walk | Drag => 98. - 8. * t.sin().abs(),
        Run => 97. - 17. * t.sin().abs(),
        LeftPaw | RightPaw | BothPaws => 94. + (PI * p).sin() * 8.,
        Sit | Sleep | LieDown => 104. + 2. * t.sin(),
        Roll | SideRoll | SpinFall => 96. - 12. * (PI * p).sin(),
        Stretch | Wake => 100. - 9. * (PI * p).sin(),
        _ => 96. + 2. * t.sin(),
    };
    d.shadow(x, 167., 55., 8., 0.8);
    stamp(&mut d, image, 124., x, y, left);
    d.bones(0xffc533, &[(x, y), (hx, hy)]);
    match pose.action {
        Meow | Purr => effects::hearts(&mut d, p),
        Sleep => effects::snore(&mut d, p),
        SpinFall => effects::stars(&mut d, p, x, 31.),
        Loading => {
            d.tr = d.origin.pre_translate(x, 49.);
            effects::loading(&mut d, p);
        }
        Resize(axis) => {
            let (dx, dy) = axis.vector();
            let r = 14. + 6. * pose.pull;
            let start = (hx - dx * r, hy - dy * r);
            let end = (hx + dx * r, hy + dy * r);
            let shaft = at(start.0, start.1).l(end.0, end.1).open();
            d.limb(&shaft, 0xffc447, 0x392c25, 4.);
            for s in [-1., 1.] {
                let (x, y) = (hx + s * dx * r, hy + s * dy * r);
                let (u, v) = (x - s * dx * 7., y - s * dy * 7.);
                d.line(
                    &at(u + dy * 5., v - dx * 5.)
                        .l(x, y)
                        .l(u - dy * 5., v + dx * 5.)
                        .open(),
                    0x392c25,
                    3.,
                );
            }
        }
        ZoomIn | ZoomOut => {
            d.form(&oval(hx, hy, 14., 14.), 0xfff7e1, 0x392c25, 2.);
            d.line(&at(hx - 7., hy).l(hx + 7., hy).open(), 0x392c25, 2.);
            if pose.action == ZoomIn {
                d.line(&at(hx, hy - 7.).l(hx, hy + 7.).open(), 0x392c25, 2.);
            }
        }
        Brush => {
            d.limb(
                &at(hx, hy - 14.).l(hx, hy + 14.).open(),
                0xfff7e1,
                0x392c25,
                2.,
            );
        }
        _ => {}
    }
    d
}
