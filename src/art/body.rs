use super::{coat::*, ink::*};
use crate::Theme;
use tiny_skia::Path;

impl Coat {
    /// The torso follows the spine. Its local x axis always points towards the shoulders.
    pub fn body(self, d: &mut Ink, hip: Pt, chest: Pt, fluff: f32, back: bool) {
        d.bones(0xffc533, &[hip, between(hip, chest, 0.5), chest]);
        let save = d.tr;
        let dx = chest.0 - hip.0;
        let dy = chest.1 - hip.1;
        let len = dx.hypot(dy).max(0.1);
        let h = len * 0.5;
        d.tr = save
            .pre_translate(hip.0, hip.1)
            .pre_rotate(dy.atan2(dx).to_degrees())
            .pre_translate(h, 0.)
            .pre_scale(1., fluff);
        let path = at(-h, -29.)
            .c(-h - 37., -29., -h - 38., 28., -h, 29.)
            .q(0., 31., h, 28.)
            .c(h + 35., 26., h + 34., -28., h, -28.)
            .q(0., -26., -h, -29.)
            .close();
        d.form(&path, self.fur, self.ink, 2.);
        d.clip(&path);
        match self.theme {
            Theme::Erbao | Theme::Dahuang => {
                if !back {
                    d.fill(
                        &at(-h - 8., 31.)
                            .q(h, 15., h + 1., -12.)
                            .l(h + 13., -34.)
                            .l(h + 34., -29.)
                            .l(h + 33., 34.)
                            .l(-h - 3., 34.)
                            .close(),
                        SOCK,
                    );
                }
            }
            Theme::Sanbao => {
                for (x, len) in [
                    (-h - 6., 13.),
                    (-h + 6., 9.),
                    (0., 15.),
                    (h - 7., 6.),
                    (h + 4., 0.),
                ] {
                    d.fill(
                        &at(x - 7., -32.)
                            .q(x - 3., len, x + 8., len)
                            .q(x + 3., len - 8., x + 4., -32.)
                            .close(),
                        STRIPE,
                    );
                }
                d.spot(-h - 12., 11., 4., 2.8, STRIPE);
                if !back {
                    d.fill(
                        &at(-h - 6., 33.)
                            .q(h + 4., 25., h + 8., -10.)
                            .l(h + 33., -29.)
                            .l(h + 34., 36.)
                            .close(),
                        CREAM,
                    );
                }
            }
            Theme::Taozi => {
                d.fill(
                    &at(-h - 30., -35.)
                        .l(h + 22., -35.)
                        .q(h + 16., 8., h - 1., 7.)
                        .c(h - 19., 2., -h + 10., 28., -h - 9., 17.)
                        .q(-h - 30., 9., -h - 30., -35.)
                        .close(),
                    BLACK,
                );
                d.fill(
                    &at(-h - 4., -30.)
                        .q(-h + 6., -18., -h + 3., -10.)
                        .c(-h + 2., 4., -h + 24., 8., -h + 26., -7.)
                        .q(-h + 27., -21., -h + 19., -31.)
                        .close(),
                    PEACH,
                );
                d.spot(-h - 24., -4., 10., 12., PEACH);
                d.spot(h + 10., -19., 10., 18., PEACH);
            }
        }
        d.translucent(
            &at(-h - 34., -5.)
                .c(-h - 20., 27., h + 14., 31., h + 30., -4.)
                .l(h + 34., 35.)
                .l(-h - 34., 35.)
                .close(),
            0x442137,
            40,
        );
        d.unclip();
        d.line(&path, self.ink, 2.);
        d.tr = save;
    }

    pub fn tail(self, d: &mut Ink, points: [Pt; 4]) {
        let [a, b, c, e] = points;
        if self.theme == Theme::Dahuang {
            let save = d.tr;
            // Curl around the rump. The moving tip of the original spline
            // controls the wag, keeping the root attached in all poses.
            d.tr = save
                .pre_translate(a.0, a.1)
                .pre_rotate(((e.0 - a.0) * 0.32).clamp(-18., 9.));
            let spiral = at(0., 0.)
                .c(-38., 0., -49., -45., -21., -49.)
                .c(3., -53., 3., -24., -14., -28.)
                .open();
            d.limb(&spiral, self.fur, self.ink, 20.);
            d.line(
                &at(-32., -38.).c(-24., -53., 1., -28., -14., -28.).open(),
                CREAM,
                11.,
            );
            d.bones(
                0xffc533,
                &[(0., 0.), (-32., -22.), (-21., -49.), (-14., -28.)],
            );
            d.tr = save;
            return;
        }
        let path = at(a.0, a.1).c(b.0, b.1, c.0, c.1, e.0, e.1).open();
        let (col, w) = match self.theme {
            Theme::Erbao | Theme::Dahuang => (self.fur, 15.),
            Theme::Sanbao => (self.shade, 18.),
            Theme::Taozi => (BLACK, 14.),
        };
        d.limb(&path, col, self.ink, w);
        // Rings follow the tangent of the cubic, so they stay on the tail
        // through sharp bends and the seated swish.
        let pt = |t: f32| {
            let x = between(a, b, t);
            let y = between(b, c, t);
            let z = between(c, e, t);
            between(between(x, y, t), between(y, z, t), t)
        };
        if d.guides {
            let chain: [Pt; 11] = std::array::from_fn(|i| pt(i as f32 / 10.));
            d.bones(0xcb87ff, &chain);
        }
        let piece = |lo: f32, hi: f32| -> Path {
            let p = pt(lo);
            let q = pt(hi);
            let mid = pt((lo + hi) * 0.5);
            at(p.0, p.1)
                .q(
                    mid.0 * 2. - (p.0 + q.0) * 0.5,
                    mid.1 * 2. - (p.1 + q.1) * 0.5,
                    q.0,
                    q.1,
                )
                .open()
        };
        if self.theme != Theme::Erbao {
            let (ranges, ring): (&[(f32, f32)], _) = if self.theme == Theme::Sanbao {
                (
                    &[(0.12, 0.21), (0.34, 0.43), (0.57, 0.67), (0.81, 1.)],
                    STRIPE,
                )
            } else {
                (&[(0.18, 0.36), (0.68, 0.78)], 0xe6893e)
            };
            for &(a, b) in ranges {
                d.band(&piece(a, b), ring, w + 0.45);
            }
            if self.theme == Theme::Sanbao {
                d.spot(e.0, e.1, w * 0.5, w * 0.5, ring);
            }
        } else {
            d.line(&piece(0.89, 1.), self.shade, w);
        }
    }

    pub fn leg(self, d: &mut Ink, root: Pt, foot: Pt, kind: Leg) {
        let Leg {
            far,
            front,
            left,
            show_pad,
        } = kind;
        let midpoint = between(root, foot, 0.46);
        let knee = if front { -3. } else { 9. };
        d.bones(
            if left { 0xff6078 } else { 0x43d8ff },
            &[root, (midpoint.0 + knee * 0.5, midpoint.1 - 2.), foot],
        );
        let path = at(root.0, root.1)
            .q(midpoint.0 + knee, midpoint.1 - 4., foot.0, foot.1)
            .open();
        let (fur, edge) = match self.theme {
            Theme::Erbao if front && !left => (SOCK, 0x5a5360),
            Theme::Taozi if front => (SOCK, 0x66545a),
            Theme::Taozi if !front => (PEACH, self.ink),
            _ => (self.fur, self.ink),
        };
        let w = if far { 15. } else { 17. };
        d.limb(&path, fur, edge, w);
        if self.theme == Theme::Sanbao {
            let a = between(root, midpoint, 0.93);
            let b = between(foot, midpoint, 0.84);
            d.band(
                &at(a.0 + knee * 0.5, a.1 - 2.)
                    .l(b.0 + knee * 0.5, b.1 - 2.)
                    .open(),
                STRIPE,
                w,
            );
        }
        let (x, y) = foot;
        let paw = oval(x + 0.9, y, 0.57 * w, if show_pad { 10.5 } else { 8. });
        d.form(&paw, SOCK, edge, 1.6);
        // Join paw and forearm with a small cuff.
        if !show_pad {
            let end = between(foot, midpoint, 0.29);
            d.line(&at(end.0, end.1).l(x, y - 0.8).open(), SOCK, w * 0.8);
            for delta in [-2., 3.] {
                d.line(
                    &at(x + delta, y + 6.).l(x + delta - 0.4, y + 3.6).open(),
                    0xba9890,
                    1.25,
                );
            }
        } else {
            d.spot(x + 1., y + 2., 4.9, 3.7, 0xef8c90);
            for delta in [-4., 0., 4.] {
                d.spot(
                    x + 1. + delta,
                    y - 5. + delta.abs() * 0.4,
                    1.7,
                    2.1,
                    0xfa9e9c,
                );
            }
        }
        if far {
            d.translucent(&paw, 0x54324c, 45);
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Leg {
    pub far: bool,
    pub front: bool,
    pub left: bool,
    pub show_pad: bool,
}
