use super::ink::*;
use std::f32::consts::TAU;

const GOLD: Color = 0xffb529;
const EDGE: Color = 0x553239;

pub fn yarn(d: &mut Ink, p: f32) {
    let save = d.tr;
    let s = (p * TAU).sin();
    d.tr = save.pre_translate(60., 54. + s * 2.);
    let string = at(-10., 12.)
        .c(-21., 27., -41., 8. + s * 5., -53., 20.)
        .c(-62., 30., -72., 19., -84., 22. + s * 3.)
        .open();
    d.outline(&string, 2.);
    d.line(&string, 0xe79824, 3.);
    d.tr = d.tr.pre_rotate(-12. + s * 7.);
    let ball = oval(0., 0., 21., 21.);
    d.form(&ball, 0xf8b731, 0xb96922, 2.);
    d.clip(&ball);
    for i in -3..=4 {
        let v = i as f32 * 5.;
        d.line(
            &at(-24., v - 4.).q(-3., v + 8., 24., v - 4.).open(),
            0xe08a1d,
            1.9,
        );
    }
    let wrap = at(11., -22.)
        .q(-13., -14., -21., 11.)
        .l(-10., 24.)
        .q(-7., -4., 25., -9.)
        .close();
    d.fill(&wrap, 0xffd46a);
    for i in 0..4 {
        let v = i as f32 * 4.;
        d.line(
            &at(14. + v, -21. + v)
                .q(-14. + v, -10. + v, -21. + v, 20.)
                .open(),
            0xe6981d,
            1.7,
        );
    }
    d.unclip();
    d.line(&ball, 0xb96922, 2.);
    d.tr = save;
}

pub fn hearts(d: &mut Ink, p: f32) {
    let save = d.tr;
    for (i, x) in [35., 158., 49., 172.].into_iter().enumerate() {
        let t = (p + i as f32 * 0.31).fract();
        let s = (t * std::f32::consts::PI).sin();
        if s < 0.07 {
            continue;
        }
        d.tr = save
            .pre_translate(x + 4. * (TAU * t).sin(), 93. - 71. * t)
            .pre_scale(s, s)
            .pre_rotate((x - 110.) * 0.24);
        let heart = at(0., 9.)
            .c(-23., -4., -9., -15., 0., -6.)
            .c(9., -15., 23., -4., 0., 9.)
            .close();
        d.form(&heart, 0xff6f78, 0xa33d51, 1.6);
        d.spot(-5., -4., 1.8, 1.6, 0xffddcf);
    }
    d.tr = save;
}

pub fn snore(d: &mut Ink, p: f32) {
    let save = d.tr;
    for i in 0..3 {
        let t = (p + i as f32 / 3.).fract();
        let s = (t * std::f32::consts::PI).sin() * (0.58 + t);
        if s < 0.06 {
            continue;
        }
        d.tr = save
            .pre_translate(137. + 29. * t + (t * TAU).sin() * 6., 88. - 66. * t)
            .pre_scale(s, s)
            .pre_rotate(-7. + (p * TAU).sin() * 6.);
        let z = at(-6., -6.).l(6., -6.).l(-6., 6.).l(6., 6.).open();
        d.outline(&z, 3.);
        d.line(&z, 0x494456, 3.8);
    }
    d.tr = save;
}

pub fn stars(d: &mut Ink, p: f32, x: f32, y: f32) {
    let save = d.tr;
    for i in 0..3 {
        let t = (p * 2. + i as f32 / 3.) * TAU;
        d.tr = save
            .pre_translate(x + t.cos() * 34., y + t.sin() * 9.)
            .pre_rotate(t.to_degrees());
        let mut star = at(0., -8.);
        for j in 1..10 {
            let a = j as f32 * TAU / 10.;
            let r = if j % 2 == 0 { 8. } else { 3.8 };
            star = star.l(a.sin() * r, -a.cos() * r);
        }
        d.form(&star.close(), GOLD, 0xba6626, 1.3);
    }
    d.tr = save;
}

pub fn burst(d: &mut Ink, p: f32, x: f32, y: f32) {
    let t = (p - 0.21) * 2.6;
    if !(0.0..1.).contains(&t) {
        return;
    }
    for (dx, dy) in [(0.93, -0.35), (0.95, 0.32), (0.37, 0.93), (-0.29, 0.98)] {
        let r = 12. + t * 12.;
        let a = r + (1. - t) * 10.;
        let ray = at(x + dx * r, y + dy * r).l(x + dx * a, y + dy * a).open();
        d.outline(&ray, 3.);
        d.line(&ray, 0xffa022, 4. - 2. * t);
    }
}

pub fn loading(d: &mut Ink, p: f32) {
    let rim = oval(0., -17., 12.2, 12.2);
    d.form(&rim, 0x35313c, 0xfff2d3, 1.8);
    for i in 0..8 {
        let a = (i as f32 / 8. + p) * TAU;
        let r = 1.1 + i as f32 * 0.2;
        let col = if i >= 6 { 0xffda58 } else { 0xfffcf1 };
        d.translucent(
            &oval(a.cos() * 8., a.sin() * 8. - 17., r, r),
            col,
            50 + i * 29,
        );
    }
}

pub fn meow(d: &mut Ink, p: f32) {
    let t = ease(p * 7.) * ease((1. - p) * 6.);
    if t < 0.04 {
        return;
    }
    let save = d.tr;
    d.tr = d
        .origin
        .pre_translate(98., 28. + (p * TAU).sin() * 1.6)
        .pre_scale(t * 0.88, t * 0.88)
        .pre_rotate(-5.);
    let bubble = at(-30., -15.)
        .c(-57., -14., -60., 17., -25., 16.)
        .l(9., 16.)
        .q(18., 23., 27., 22.)
        .l(23., 15.)
        .c(60., 17., 56., -16., 29., -16.)
        .close();
    d.form(&bubble, 0xfffdfa, EDGE, 2.6);
    for letter in [
        at(-36., 7.)
            .l(-35., -7.)
            .l(-29., 2.)
            .l(-23., -7.)
            .l(-22., 7.),
        at(-7., -7.).l(-16., -7.).l(-16., 7.).l(-7., 7.),
        at(-15., 0.).l(-9., 0.),
        at(4., -7.)
            .c(-5., -7., -5., 7., 4., 7.)
            .c(13., 7., 13., -7., 4., -7.),
        at(15., -7.).l(18., 7.).l(23., -3.).l(27., 7.).l(31., -7.),
        at(37., -7.).l(36., 2.),
    ] {
        d.line(&letter.open(), EDGE, 3.6);
    }
    d.spot(35., 7., 2., 2., EDGE);
    d.tr = save;
}
