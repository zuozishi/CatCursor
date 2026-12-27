//! Vector puppet in a 200 × 200 local coordinate system. Angles affect the
//! projected skeleton, gait, depth ordering, markings and face independently.
mod body;
mod coat;
mod effects;
mod ink;
mod photo;
pub(crate) use photo::{photo_avatar, photo_cursor, photo_preview};
pub mod pointer;
mod resize;
mod roll;
mod tools;

use crate::{
    Sprite, Theme,
    motion::{Action, Pose},
};
use body::Leg;
use coat::{Coat, Face};
use image::RgbaImage;
use ink::*;
use std::f32::consts::{PI, TAU};

pub fn avatar(theme: Theme, side: u32) -> RgbaImage {
    let mut d = Ink::new(side, 100.);
    d.border = 1.9;
    d.tr = d.tr.pre_translate(50., 56.);
    Coat::from(theme).head(&mut d, Face::default());
    RgbaImage::from_raw(side, side, d.finish().take_demultiplied()).unwrap()
}

#[derive(Clone, Copy, PartialEq)]
enum View {
    Desktop,
    Settings,
    Export,
}

// Website sprite sheets and video exports supply their own pointer effects.
pub fn preview(theme: Theme, pose: Pose, side: u32) -> RgbaImage {
    let d = draw(theme, pose, side, View::Export, false, 0);
    RgbaImage::from_raw(side, side, d.finish().take_demultiplied()).unwrap()
}

pub fn inspect(theme: Theme, pose: Pose, side: u32, guides: bool) -> RgbaImage {
    let d = draw(theme, pose, side, View::Settings, guides, 0);
    RgbaImage::from_raw(side, side, d.finish().take_demultiplied()).unwrap()
}

pub fn cursor(theme: Theme, pose: Pose, side: u32) -> Sprite {
    cursor_with_lens(theme, pose, side, 0)
}

pub(crate) fn cursor_with_lens(theme: Theme, pose: Pose, side: u32, lens: u16) -> Sprite {
    let d = draw(theme, pose, side, View::Desktop, false, lens);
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

fn draw(theme: Theme, pose: Pose, side: u32, view: View, guides: bool, lens: u16) -> Ink {
    let mut d = Ink::new(side, 200.);
    d.guides = guides;
    let preview = view != View::Desktop;
    let cat = Coat::from(theme);
    match pose.action {
        Action::Resize(axis) => resize::draw(&mut d, cat, axis, pose, preview),
        Action::Roll => roll::draw(&mut d, cat, pose),
        Action::SideRoll => tumble(&mut d, cat, pose),
        Action::Brush | Action::ZoomIn | Action::ZoomOut => {
            tools::draw(&mut d, cat, pose, preview, lens)
        }
        _ => puppet(&mut d, cat, pose, view),
    }
    d
}

/// Lateral roll: the paws move through depth, swap in front of the belly
/// and kick twice while the cat is on its back.
fn tumble(d: &mut Ink, cat: Coat, pose: Pose) {
    let p = pose.phase;
    let t = TAU * p;
    let roll = (t * 0.5).sin().powi(2);
    let facing = if matches!(pose.direction, 3..=5) {
        -1.
    } else {
        1.
    };
    d.tr = d.origin.pre_translate(100., 121.).pre_scale(facing, 1.);
    d.hot_at(59., 41.);
    d.shadow(0., 36., 77., 12., 1.);
    d.tr =
        d.tr.pre_translate(-5. * t.sin(), -5. * roll)
            .pre_scale(0.93, 0.93);
    let base = d.tr;
    let swing = (t * 3.).sin() * 8.;
    cat.tail(
        d,
        [
            (-40., 0.),
            (-77., -20.),
            (-77., 44.),
            (-39., 22. - roll * 45.),
        ],
    );
    for near in [false, true] {
        let k = if near { 1. } else { -1. };
        for front in [false, true] {
            let x = if front { 8. } else { -34. };
            let foot = (x + 17. + swing * k, (30. - roll * 77.) + k * (7. + swing));
            cat.leg(
                d,
                (x, 0.),
                foot,
                Leg {
                    far: !near,
                    front,
                    left: !near,
                    show_pad: roll > 0.34,
                },
            );
        }
        if !near {
            cat.body(d, (-32., 1.), (9., 0.), 1.09, t.sin() < -0.5);
        }
    }
    d.bones(0xffc533, &[(9., 0.), (32., 3. - 10. * roll)]);
    d.tr = base
        .pre_translate(32., 3. - 10. * roll)
        .pre_rotate(13. + 167. * roll);
    cat.head(
        d,
        Face {
            turn: 0.2,
            blink: 1.,
            happy: true,
            ..Default::default()
        },
    );
    if roll > 0.35 {
        d.tr = d.origin;
        effects::hearts(d, p);
    }
}

fn puppet(d: &mut Ink, cat: Coat, pose: Pose, view: View) {
    use Action::*;
    let a = pose.action;
    let p = pose.phase;
    let t = p * TAU;
    let sit = matches!(a, Sit | Loading | Meow);
    let hit = matches!(a, LeftPaw | RightPaw | BothPaws);
    let drag = a == Drag;
    let step = matches!(a, Walk | Run | Drag | Purr);
    let run = a == Run;
    let flop = if a == SpinFall {
        ease((p - 0.36) / 0.23) * (1. - ease((p - 0.84) / 0.16))
    } else {
        0.
    };
    let rest = match a {
        Sleep => 1.,
        LieDown => ease(p),
        Wake => 1. - ease(p * 1.8),
        _ => flop,
    };
    let stretch = match a {
        Stretch => (p * PI).sin().powi(2),
        Wake => ease((p - 0.23) * 4.) * (1. - ease((p - 0.58) * 2.5)),
        _ => 0.,
    };
    let hit_t = if hit {
        ease(p / 0.36) * (1. - ease((p - 0.43) / 0.57))
    } else {
        0.
    };
    let mut theta = (pose.direction % 8) as f32 * PI * 0.25;
    if matches!(a, Purr | SpinFall) {
        theta += TAU * if a == Purr { ease(p) } else { ease(p * 2.25) };
    }
    let flip = if theta.cos() < -0.01 { -1. } else { 1. };
    let mut side = theta.cos().abs();
    let mut depth = theta.sin();
    if sit || hit {
        side *= 0.38;
        depth = (1. - side * side).sqrt();
    }
    if drag || stretch > 0. || rest > 0. {
        let weight = if drag { 1. } else { stretch.max(rest) };
        side = mix(side, 0.91, weight);
        depth = mix(depth, 0.41, weight);
    }
    let back = depth < -0.28;
    let bob = if step {
        -(t * 2.).cos() * if run { 5. } else { 2.4 }
    } else {
        t.sin() * 1.5
    };
    let leap = if run { -9. * t.cos().max(0.) } else { 0. };
    let kick = if run { t.sin() * 7. } else { 0. };
    let sit_amount = if sit { 1. } else { 0. };
    let breath = if rest > 0. { t.sin() * 1.8 } else { 0. };
    let hip = (
        -(28. + kick) * side,
        13. + sit_amount * 12. + rest * 11. - stretch * 6. + bob + leap - depth * 9. + breath,
    );
    let chest = (
        (12. + kick) * side,
        10. - sit_amount * 19. + rest * 12. + stretch * 14. + bob + leap + depth * 9. + breath,
    );
    let nod = if a == Meow {
        5. - 6. * (p * PI).sin()
    } else {
        0.
    };
    let mut head = (
        (33. + kick * 0.4) * side,
        -15. + depth * 6. - sit_amount * 16.
            + bob
            + leap
            + rest * 34.
            + stretch * 27.
            + nod
            + breath,
    );
    if drag {
        head = (27., -4. + bob);
    }
    if hit {
        head = (0., -22. + hit_t * 5.);
    }
    let base = d.origin.pre_translate(100., 100.).pre_scale(flip, 1.);
    d.tr = base;
    d.bones(0xffc533, &[chest, head]);
    d.shadow(-3., 54., 40. + side * 35., 12., 1. + leap * 0.04);

    let wag = if step { t.sin() * 7. } else { t.sin() * 10. };
    let tail = [
        hip,
        (hip.0 - 33., hip.1 - 2.),
        (-56. - side * 10. + wag, -34. - bob),
        (-39. - side * 24. + wag, -56. - t.cos() * 5.),
    ];
    let low_tail = if sit {
        [
            hip,
            (hip.0 - 22., 57.),
            (-56., 52. + wag * 0.4),
            (-77., 38. + wag),
        ]
    } else {
        [hip, (-84., 5.), (-76., 67.), (-17., 48. + breath)]
    };
    let blend = rest.max(sit_amount);
    let mut tail = std::array::from_fn(|i| between(tail[i], low_tail[i], blend));
    if back && side < 0.4 {
        tail[1] = (10., -8.);
        tail[2] = (8. + wag, -44.);
        tail[3] = (21. + wag, -56.);
    }
    if !back && rest < 0.6 {
        cat.tail(d, tail);
    }

    let blink = match a {
        Sleep => 1.,
        LieDown => ease(p * 1.9 - 0.68),
        Wake => 1. - ease(p * 4.),
        Meow => ease(p * 6.) * (1. - ease((p - 0.67) * 3.)),
        Purr => 1.,
        Idle | Sit => (1. - (p - 0.82).abs() * 25.).max(0.),
        Stretch => ease(stretch * 1.2),
        _ => 0.,
    };
    let face = Face {
        turn: if hit { 0. } else { side * 0.88 },
        back,
        blink,
        happy: matches!(a, Purr | Meow),
        mouth: if a == Meow {
            ease(p * 4.) * (1. - ease((p - 0.62) * 3.))
        } else {
            0.
        },
        twitch: if step {
            0.2 * t.cos()
        } else {
            (t * 2.).sin().max(0.).powi(6)
        },
        dizzy: flop > 0.5,
    };
    let draw_head = |d: &mut Ink| {
        let tilt = if drag {
            12.
        } else {
            rest * 12. + stretch * 8. - face.mouth * 9. + step as u8 as f32 * 2. * t.sin()
        };
        d.tr = base.pre_translate(head.0, head.1).pre_rotate(tilt);
        cat.head(d, face);
        if a == Loading {
            effects::loading(d, p);
        }
        d.tr = base;
    };
    if back {
        draw_head(d);
    }

    let hit_x = if a == BothPaws {
        0.
    } else if a == LeftPaw {
        31. * flip
    } else {
        -31. * flip
    };
    let target = match a {
        // Changing heading while turning should pivot around the same point.
        Purr | SpinFall => (0., 60.),
        Drag => (63., 49.),
        _ if hit => (hit_x, 56.),
        _ if sit => (17., 59.),
        _ if back => (side * 51., -53.),
        _ => (side * 58. + 6., 58.),
    };
    d.hot_at(target.0, target.1);

    // Far paws, torso, near paws. Raised forelegs pass over the other legs
    // and under the chin. The native hotspot stays at the input coordinates.
    let mut raised = Vec::with_capacity(2);
    for near in [false, true] {
        let k = if near { 1. } else { -1. };
        for front in [false, true] {
            let left = near == (flip < 0.);
            let joint = if front { chest } else { hip };
            let mut shoulder = (joint.0 - k * depth * 13., joint.1 + k * side * 5. + 4.);
            let phase = t + if run {
                (if near { 0. } else { 0.93 }) + (if front { 0. } else { PI })
            } else if front == near {
                0.
            } else {
                PI
            };
            let stride = if run {
                24.
            } else if step {
                13.
            } else {
                0.
            };
            let swing = phase.sin() * stride;
            let lift = phase.cos().max(0.) * stride * 0.77;
            let foot_x = if front { 24. + swing } else { -27. + swing };
            let foot_y = 43. + depth * (if front { 9. } else { -9. }) + k * side * 6. - lift + leap;
            let mut foot = (
                foot_x * side - k * depth * 14.,
                foot_y + depth * swing * 0.65,
            );
            if sit {
                foot = if front {
                    (side * 24. - k * 12., 50. + k * 3.)
                } else {
                    (-side * 28. - k * 21., 43. + k * 3.)
                };
            }
            if front {
                foot = between(foot, (51. + k * 9., 49. + k * 4.), stretch.max(rest));
            } else if rest > 0. {
                foot = between(foot, (-19. + k * 6., 45. + k * 3.), rest);
            }
            let reaches = front && (drag || a == BothPaws || (hit && (a == LeftPaw) == left));
            if reaches {
                if drag {
                    shoulder = (14. - k * 7., 18. + k * 9. + bob);
                }
                let endpoint = if drag {
                    (59. - k * 9., 43. + k * 8.)
                } else if a == BothPaws {
                    (-k * 9., 49.)
                } else {
                    (hit_x, 49.)
                };
                foot = if drag {
                    endpoint
                } else {
                    let amount = ease((p - 0.11) / 0.25) * (1. - ease((p - 0.56) / 0.44));
                    let high = (p * PI * 2.78).sin().max(0.) * (1. - ease((p - 0.36) * 5.));
                    let (x, y) = between(foot, endpoint, amount);
                    (x + high * endpoint.0 * 0.63, y - high * 31.)
                };
            }
            let leg = Leg {
                far: !near && !reaches,
                front,
                left,
                show_pad: reaches && !drag && p > 0.08 && p < 0.29,
            };
            d.bones(if left { 0xff6078 } else { 0x43d8ff }, &[joint, shoulder]);
            if back && front && near {
                // The shoulders and front limbs are occluded by the rump.
                d.bones(if left { 0xff6078 } else { 0x43d8ff }, &[shoulder, foot]);
                continue;
            }
            if reaches
                || (front && !back && (sit || hit || side < 0.35 || rest > 0.65))
                || (back && !front && !near && side < 0.35)
            {
                raised.push((shoulder, foot, leg));
            } else {
                cat.leg(d, shoulder, foot, leg);
            }
        }
        if !near {
            cat.body(d, hip, chest, 1. + breath * 0.025, back);
            if back || rest >= 0.6 {
                cat.tail(d, tail);
            }
            if !back && (sit || hit || side < 0.35) {
                d.spot(chest.0, chest.1 + 10., 21., 17., coat::SOCK);
            }
        }
    }
    // In the live overlay the item belongs to the application being dragged
    // from. The preview supplies its own lightweight toy to show the grip.
    if view != View::Desktop && drag {
        effects::yarn(d, p);
    }
    for &(a, b, leg) in &raised {
        cat.leg(d, a, b, leg);
    }
    if !back {
        draw_head(d);
    }
    if hit {
        match view {
            View::Desktop => {} // The native cursor and click window draw independently.
            View::Settings => pointer::preview(d, p),
            View::Export => effects::burst(d, p, target.0, target.1),
        }
    }
    if flop > 0.58 {
        effects::stars(d, p, head.0, head.1 - 48.);
    }
    d.tr = d.origin;
    match a {
        Sleep => effects::snore(d, p),
        Meow if cat.theme == Theme::Dahuang => effects::hearts(d, p),
        Meow => effects::meow(d, p),
        Purr => effects::hearts(d, p),
        _ => {}
    }
}
