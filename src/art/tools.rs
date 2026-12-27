//! Tool poses use the pointer as the fixed joint. The handle pivots about the
//! lens centre or nib, then both forepaws follow their own grip on the handle.
use super::{body::Leg, coat::*, ink::*};
use crate::motion::{Action, Pose};
use std::f32::consts::TAU;

const METAL: Color = 0x343344;
const GOLD: Color = 0xffbf57;
const HONEY: Color = 0xb96826;
const RED: Color = 0xcd4840;
const WOOD: Color = 0x743924;

pub(super) fn draw(d: &mut Ink, cat: Coat, pose: Pose, preview: bool, lens: u16) {
    let brush = pose.action == Action::Brush;
    let raised = brush && matches!(pose.direction, 5 | 7);
    let mirrored = matches!(pose.direction, 0 | 7);
    let base = if mirrored {
        d.origin.pre_translate(200., 0.).pre_scale(-1., 1.)
    } else {
        d.origin
    };
    d.tr = base;
    let t = TAU * pose.phase;
    let breath = t.sin();
    let swing = (2. * t).sin();
    let bob = 1.6 * breath;
    let hip = (135., 127.);
    let chest = (107., 108. + bob);
    let head = (120. - 2. * breath, 75. + bob);
    let pivot = if raised {
        (36., 25.)
    } else if brush {
        (39., 158.)
    } else {
        (44., 68.)
    };
    d.hot_at(pivot.0, pivot.1);
    d.shadow(123., 159., 62., 10., 1.);
    cat.tail(
        d,
        [
            hip,
            (191., 170.),
            (189. - 4. * breath, 99.),
            (175. + 8. * breath, 81. + 6. * swing),
        ],
    );
    cat.leg(
        d,
        hip,
        (103., 149.),
        Leg {
            far: true,
            ..Default::default()
        },
    );
    d.tr = base.pre_translate(200., 0.).pre_scale(-1., 1.);
    cat.body(
        d,
        (200. - hip.0, hip.1),
        (200. - chest.0, chest.1),
        1.04,
        false,
    );
    d.tr = base;
    cat.leg(
        d,
        (143., 129.),
        (129., 150.),
        Leg {
            left: true,
            ..Default::default()
        },
    );
    d.bones(0xffc533, &[chest, head]);
    let tilt = if raised {
        10. + 2. * swing
    } else if brush {
        -10. + 3. * swing
    } else {
        5. + 4. * breath
    };
    d.tr = base
        .pre_translate(head.0, head.1)
        .pre_rotate(tilt)
        .pre_scale(-1., 1.);
    cat.head(
        d,
        Face {
            turn: if brush { 0.54 } else { 0.50 + 0.07 * breath },
            blink: (1. - 29. * (pose.phase - 0.74).abs()).max(0.),
            twitch: swing.max(0.).powi(5),
            ..Default::default()
        },
    );
    d.tr = base;
    let angle = if raised {
        153. + 2.8 * swing
    } else if brush {
        18. + 3.8 * swing
    } else {
        45. + 2.6 * breath
    };
    let grip = |r: f32| {
        let (sin, cos) = angle.to_radians().sin_cos();
        (
            pivot.0 + sin * r,
            pivot.1 + if brush { -cos * r } else { cos * r },
        )
    };
    let (far, near) = if brush {
        brush_pen(d, pivot, angle, swing, preview && !raised);
        if raised {
            (grip(80.), grip(106.))
        } else {
            (grip(65.), grip(39.))
        }
    } else {
        magnifier(d, pivot, angle, pose.action == Action::ZoomIn, breath, lens);
        (grip(43.), grip(67.))
    };
    d.tr = base;
    for (left, root, foot) in [
        (false, (96., 105. + bob), far),
        (true, (120., 117. + bob), near),
    ] {
        let left = left != mirrored;
        d.bones(if left { 0xff6078 } else { 0x43d8ff }, &[chest, root]);
        cat.leg(
            d,
            root,
            foot,
            Leg {
                left,
                front: true,
                ..Default::default()
            },
        );
    }
    d.bones(0x8baaff, &[pivot, far, near]);
}

fn magnifier(d: &mut Ink, pivot: Pt, angle: f32, zoom_in: bool, breath: f32, native: u16) {
    let lens = d.tr.pre_translate(pivot.0, pivot.1);
    let radius = if native == 0 {
        20.8
    } else {
        (native as f32 / d.origin.sx).clamp(5., 25.)
    };
    d.tr = lens.pre_rotate(-angle);
    let handle = at(0., radius + 2.).l(0., 83.).open();
    d.limb(&handle, 0x6d4432, METAL, 10.);
    d.line(&at(-2., radius + 6.).l(-2., 80.).open(), 0xd68a52, 2.6);
    for y in [radius + 7., 80.] {
        let cuff = at(-6., y).l(6., y).open();
        d.line(&cuff, METAL, 7.);
        d.line(&cuff, GOLD, 3.5);
    }
    d.tr = lens;
    if native != 0 {
        // Fit a brass bezel around the application's own lens. Preserve
        // its single rim and sign instead of placing two glasses together.
        let outer = radius + 5.5;
        d.form(&oval(0., 0., outer, outer), GOLD, METAL, 2.3);
        let r = radius + 2.5;
        d.line(
            &at(-r, -0.08 * r)
                .q(-0.9 * r, -0.9 * r, -0.17 * r, -r)
                .open(),
            0xfff3be,
            2.,
        );
        d.line(
            &at(r, 0.13 * r).q(0.84 * r, 0.84 * r, 0.2 * r, r).open(),
            HONEY,
            1.8,
        );
        d.spot(
            0.,
            0.,
            radius,
            radius,
            if zoom_in { 0xd2f9f5 } else { 0xdcedff },
        );
        return;
    }
    d.form(&oval(0., 0., 26., 26.), GOLD, METAL, 2.6);
    d.line(&at(-23., -3.).q(-20., -19., -5., -22.).open(), 0xffefae, 2.);
    d.line(&at(22., 6.).q(17., 20., 4., 23.).open(), HONEY, 2.);
    let glass = oval(0., 0., 20.8, 20.8);
    d.fill(&glass, if zoom_in { 0x95deda } else { 0x9ecbef });
    d.clip(&glass);
    d.spot(
        -2.,
        -4.5,
        21.,
        21.,
        if zoom_in { 0xd2f9f5 } else { 0xdcedff },
    );
    d.tr = lens.pre_rotate(13. * breath);
    d.line(
        &at(-16., -4.).q(-13., -14., -4., -16.).open(),
        0xffffff,
        3.4,
    );
    d.spot(14., 7., 2.3, 2.3, 0xffffff);
    d.unclip();
    d.tr = lens;
    d.line(&glass, METAL, 2.);
    d.line(&at(-9., 0.).l(9., 0.).open(), METAL, 4.8);
    if zoom_in {
        d.line(&at(0., -9.).l(0., 9.).open(), METAL, 4.8);
    }
}

fn brush_pen(d: &mut Ink, pivot: Pt, angle: f32, swing: f32, preview: bool) {
    let tip = d.tr.pre_translate(pivot.0, pivot.1);
    if preview {
        // This sample stroke belongs to the GPUI stage, never to the desktop.
        let dab = at(0., 0.)
            .q(-8., 7., -26., 6.)
            .q(-19., 11., -11., 10.)
            .q(-3., 8., 0., 0.)
            .close();
        d.tr = tip;
        d.fill(&dab, 0x34313e);
        d.spot(-23., 12., 2., 1.6, 0x413b48);
    }
    d.tr = tip.pre_rotate(angle);
    // A silk hanging loop and a lacquered bamboo shaft.
    let silk = at(0., -130.).c(-10., -152., 16., -149., 0., -130.).open();
    d.outline(&silk, 3.);
    d.line(&silk, 0x782632, 4.);
    d.line(&silk, RED, 2.);
    let shaft = at(0., -28.).l(0., -132.).open();
    d.limb(&shaft, 0xd9883a, WOOD, 10.);
    d.line(&at(-2., -30.).l(-2., -129.).open(), 0xffcc77, 2.6);
    for (y, len) in [(-134., 10.), (-84., 4.), (-39., 13.)] {
        let wrap = at(-6., y).l(6., y).l(6., y + len).l(-6., y + len).close();
        d.form(&wrap, 0x39313b, WOOD, 1.5);
        d.line(&at(-5., y + 1.5).l(5., y + 1.5).open(), GOLD, 1.8);
    }
    let knot = at(0., -122.)
        .c(-4., -116., -18., -114., -16., -107. + swing * 2.)
        .open();
    d.line(&knot, 0x88352d, 3.4);
    d.line(&knot, RED, 1.8);
    let dx = swing * 3.;
    d.form(
        &at(-16., -109. + swing * 2.)
            .q(-10., -106., -11. + dx, -94.)
            .l(-21. + dx, -95.)
            .q(-20., -103., -16., -109. + swing * 2.)
            .close(),
        RED,
        0x83312d,
        1.5,
    );
    d.spot(-16., -107. + swing * 2., 3., 3., GOLD);
    // Tapered bristles bend about a stationary, inked point.
    let bend = 1.8 * swing;
    let tuft = at(-5.7, -26.)
        .l(5.7, -26.)
        .c(12., -14., 5. + bend, -8., 0., 0.)
        .c(-2. + bend, -9., -14., -12., -5.7, -26.)
        .close();
    d.form(&tuft, 0xffedce, METAL, 1.9);
    d.clip(&tuft);
    d.fill(
        &at(-10., -18.)
            .q(-5., -13., -4., -18.)
            .q(-1., -12., 1., -18.)
            .q(4., -14., 10., -20.)
            .l(12., 3.)
            .l(-10., 3.)
            .close(),
        0x302938,
    );
    d.line(&at(-4., -15.).q(-5., -13., -2., -8.).open(), 0x74687a, 1.6);
    d.unclip();
    d.line(&tuft, METAL, 1.7);
}
