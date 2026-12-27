//! The two paws grip a telescoping ruler. The brass halves move equal
//! distances about the fixed pointer. Only the skeleton changes sides.
use super::{body::Leg, coat::*, ink::*};
use crate::motion::{Pose, ResizeAxis};
use std::f32::consts::TAU;

const EDGE: Color = 0x322c40;
const BRASS: Color = 0xffb433;

pub(super) fn draw(d: &mut Ink, cat: Coat, axis: ResizeAxis, pose: Pose, preview: bool) {
    let t = pose.phase * TAU;
    let wave = 0.5 - 0.5 * t.cos();
    // The preview demonstrates one grip, pull and release. On the desktop
    // tension is driven by the button and movement along the actual axis.
    let pull = if preview {
        ease((pose.phase - 0.12) * 4.) * ease((0.86 - pose.phase) * 4.)
    } else {
        pose.pull.clamp(0., 1.)
    };
    let reach = 3.8 * wave + 11. * pull;
    let high = matches!(pose.direction, 5 | 7);
    let across = axis == ResizeAxis::Horizontal;
    let diagonal = matches!(axis, ResizeAxis::NwSe | ResizeAxis::NeSw);
    let mirror = match axis {
        ResizeAxis::NwSe => high,
        ResizeAxis::NeSw => !high,
        _ => matches!(pose.direction, 0 | 7),
    };
    let base = if mirror {
        d.origin.pre_translate(200., 0.).pre_scale(-1., 1.)
    } else {
        d.origin
    };
    d.tr = base;
    let (vx, vy) = axis.vector();
    let (vx, vy) = if mirror { (-vx, vy) } else { (vx, vy) };
    // Work from screen left to right (top to bottom for vertical).
    let (vx, vy) = if vx < 0. { (-vx, -vy) } else { (vx, vy) };
    let pivot = match (axis, high) {
        (ResizeAxis::Horizontal, false) => (100., 126.),
        (ResizeAxis::Horizontal, true) => (100., 38.),
        (ResizeAxis::Vertical, false) => (54., 102.),
        (ResizeAxis::Vertical, true) => (54., 80.),
        (_, false) => (73., 115.),
        (_, true) => (68., 68.),
    };
    d.hot_at(pivot.0, pivot.1);
    let grip = |k: f32| {
        let r = k * (20. + reach);
        (pivot.0 + vx * r, pivot.1 + vy * r)
    };
    let bob = t.sin() * 1.8 - pull * 3.;
    let wag = (t + 0.6).sin() * 7.;
    let (hip, chest, head, tilt, shoulders) = if across {
        let lift = if high { 24. } else { 0. };
        let y = 104. + bob + lift;
        (
            (100., 137. + lift * 0.6),
            (100., y),
            (100. + t.sin() * 2., 70. + bob + lift * 1.52),
            -3. * t.sin(),
            [(83., y + 2.), (117., y + 2.)],
        )
    } else if high && diagonal {
        (
            (129., 149.),
            (107., 129. + bob),
            (126. + pull * 3., 104. + bob),
            -11. + 3. * wave,
            [(94., 125. + bob), (117., 119. + bob)],
        )
    } else {
        let lift = if high { 12. } else { 0. };
        let dx = if diagonal { 12. } else { 0. };
        (
            (132. + dx * 0.4, 134. + lift),
            (105. + dx, 112. + bob + lift),
            (112. + dx + pull * 4., 72. + bob + lift),
            -7. + wave * 4. - pull * 5.,
            [
                (92. + dx * 0.5, 111. + bob + lift),
                (116. + dx, 119. + bob + lift),
            ],
        )
    };

    d.shadow(hip.0, hip.1 + 27., 55., 9., 1.);
    let tail = if across {
        [
            hip,
            (161., 185.),
            (178., 118.),
            (169. + wag, 84. + 5. * t.cos()),
        ]
    } else {
        [
            hip,
            (184., hip.1 + 29.),
            (182., 124.),
            (176. + wag * 0.7, 95. + wag),
        ]
    };
    cat.tail(d, tail);
    let hind = |k: f32| (hip.0 + 22. * k, hip.1 + 21.);
    if !across {
        cat.leg(
            d,
            hip,
            hind(-1.),
            Leg {
                far: true,
                left: mirror,
                ..Default::default()
            },
        );
    }
    d.tr = base.pre_translate(200., 0.).pre_scale(-1., 1.);
    cat.body(
        d,
        (200. - hip.0, hip.1),
        (200. - chest.0, chest.1),
        1.1,
        false,
    );
    d.tr = base;
    if across {
        d.spot(hip.0, hip.1 - 12., 21., 31., SOCK);
        cat.leg(
            d,
            (hip.0 - 20., hip.1),
            hind(-1.),
            Leg {
                left: mirror,
                ..Default::default()
            },
        );
    }
    cat.leg(
        d,
        (hip.0 + 20., hip.1),
        hind(1.),
        Leg {
            left: !mirror,
            ..Default::default()
        },
    );
    d.bones(0xffc533, &[chest, head]);

    let face = |d: &mut Ink| {
        d.tr = base
            .pre_translate(head.0, head.1)
            .pre_rotate(tilt)
            .pre_scale(-1., 1.);
        cat.head(
            d,
            Face {
                turn: if across { 0. } else { 0.4 + 0.09 * pull },
                blink: (1. - 24. * (pose.phase - 0.77).abs()).max(0.),
                twitch: wave * wave,
                happy: true,
                mouth: pull * 0.42,
                ..Default::default()
            },
        );
        d.tr = base;
    };
    // The upper grip passes behind the ear when the handle is near the
    // monitor's top edge. The paw itself always wraps over the ruler.
    for (i, root) in shoulders.into_iter().enumerate() {
        let left = (i == 1) != mirror;
        let side = if i == 0 { -1. } else { 1. };
        let hand = grip(side);
        d.bones(if left { 0xff6078 } else { 0x43d8ff }, &[chest, root]);
        cat.leg(
            d,
            root,
            hand,
            Leg {
                front: true,
                left,
                ..Default::default()
            },
        );
    }
    face(d);
    d.tr = base
        .pre_translate(pivot.0, pivot.1)
        .pre_rotate(vy.atan2(vx).to_degrees());
    ruler(d, reach);
    let rail = d.tr;
    for side in [-1., 1.] {
        d.tr = rail.pre_translate(side * (20. + reach), 0.);
        d.form(&oval(0., 0., 10.4, 9.7), SOCK, cat.ink, 2.1);
        d.line(&at(-7., 3.).q(0., 11., 7., 3.).open(), 0xe8d6c8, 2.7);
        for x in [-2.9, 2.9] {
            d.line(&at(x, 4.3).l(x, 8.2).open(), 0xab857c, 1.5);
        }
    }
    d.tr = base;
    d.bones(0x8baaff, &[grip(-1.), pivot, grip(1.)]);
}

fn ruler(d: &mut Ink, reach: f32) {
    let rail = d.tr;
    let end = 54. + reach;
    let neck = end - 18.;
    let shape = at(-end, 0.)
        .l(-neck, -15.)
        .l(-neck, -6.5)
        .l(neck, -6.5)
        .l(neck, -15.)
        .l(end, 0.)
        .l(neck, 15.)
        .l(neck, 6.5)
        .l(-neck, 6.5)
        .l(-neck, 15.)
        .close();
    d.form(&shape, BRASS, EDGE, 3.);
    for k in [-1., 1.] {
        d.tr = rail.pre_scale(k, 1.);
        d.fill(
            &at(neck + 1.4, 0.)
                .l(end - 2.6, 0.)
                .l(neck + 1.4, 11.7)
                .close(),
            0xf57e27,
        );
        d.line(&at(neck + 3., -8.7).l(end - 6., -1.7).open(), 0xffef9b, 2.4);
        d.line(&at(1., -3.9).l(neck - 1., -3.9).open(), 0xffeb91, 2.);
        for i in 0..5 {
            let x = 12. + 5. * i as f32;
            if x < neck {
                d.line(
                    &at(x, 5.).l(x, if i % 2 == 0 { 0. } else { 2.3 }).open(),
                    0x704023,
                    1.65,
                );
            }
        }
    }
    d.tr = rail;
    // A white eyelet under the real black-and-white Windows hotspot.
    d.form(&oval(0., 0., 8.5, 8.5), 0xffffff, EDGE, 2.8);
    d.spot(0., 0., 3.8, 3.8, EDGE);
}
