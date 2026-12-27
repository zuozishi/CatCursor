use super::ink::*;
use crate::Theme;

pub const SOCK: Color = 0xfff9eb;
pub const CREAM: Color = 0xffe8bf;
pub const PEACH: Color = 0xf39845;
pub const BLACK: Color = 0x302e39;
pub const STRIPE: Color = 0x593b30;
pub const EYE: Color = 0x241e29;

#[derive(Clone, Copy)]
pub struct Coat {
    pub theme: Theme,
    pub fur: Color,
    pub shade: Color,
    pub ink: Color,
    pub iris: Color,
}

impl From<Theme> for Coat {
    fn from(theme: Theme) -> Self {
        match theme {
            Theme::Erbao => Self {
                theme,
                fur: 0x71788a,
                shade: 0x55596c,
                ink: 0x343444,
                iris: 0xffbd39,
            },
            Theme::Sanbao => Self {
                theme,
                fur: 0xda914f,
                shade: 0xac6439,
                ink: 0x492d29,
                iris: 0xc3cb54,
            },
            Theme::Taozi => Self {
                theme,
                fur: SOCK,
                shade: 0xe9d4c3,
                ink: 0x302533,
                iris: 0xb8b747,
            },
            Theme::Dahuang => Self {
                theme,
                fur: 0xe99536,
                shade: 0xc66a2e,
                ink: 0x563322,
                iris: 0x734428,
            },
        }
    }
}

#[derive(Default, Clone, Copy)]
pub struct Face {
    /// Turn from front view (0) to profile (1). The body transform handles yaw.
    pub turn: f32,
    pub back: bool,
    pub blink: f32,
    pub happy: bool,
    pub mouth: f32,
    pub twitch: f32,
    pub dizzy: bool,
}

impl Coat {
    /// Paint the face on a flat, opaque surface. The forward roll wraps
    /// this around the muzzle and projects the ears as separate volumes.
    pub(super) fn curled_face(self) -> tiny_skia::Pixmap {
        let mut d = Ink::new(400, 100.);
        d.tr = d.origin.pre_translate(50., 50.);
        d.spot(0., 0., 74., 74., self.fur);
        self.markings(&mut d, false, 0., 0., 1.);
        self.expression(
            &mut d,
            Face {
                happy: true,
                blink: 1.,
                ..Default::default()
            },
            0.,
            1.,
        );
        d.finish()
    }

    pub fn head(self, d: &mut Ink, face: Face) {
        let Face {
            turn, back, twitch, ..
        } = face;
        let base = d.tr;
        // Undo body mirroring for the asymmetric patches. Use the determinant
        // so a roll through 90° never swaps the sides of the face.
        let mirrored = base.sx * base.sy - base.kx * base.ky < 0.;
        let handed = if mirrored { -1. } else { 1. };
        let far = 35. - 10. * turn;
        let near = -35. + twitch * 2.;
        let tip = -44. + twitch * 4.;
        d.bones(
            0x50e396,
            &[
                (near, tip),
                (-23., -22.),
                (0., -9.),
                (22. - turn * 4., -22.),
                (far, -44.),
            ],
        );
        d.bones(0x50e396, &[(0., -9.), (0., 0.)]);
        let dog = self.theme == Theme::Dahuang;
        let head = if dog {
            // Broad cheeks, upright round-tipped ears, short crown.
            at(-36., -10.)
                .q(-39., -25., near + 3., tip + 1.)
                .q(near + 6., tip - 6., -14., -30.)
                .q(0., -34., 14., -30.)
                .q(far - 2., -50., far + 1., -41.)
                .q(38., -23., 36., -10.)
                .c(52., 13., 29., 33., 1., 34.)
                .c(-29., 34., -53., 13., -36., -10.)
                .close()
        } else {
            at(-38., -7.)
                .q(-40., -19., near - 3., tip + 4.)
                .q(near - 2., tip - 4., near + 4., tip)
                .q(-22., -38., -14., -29.)
                .q(0., -33., 14., -29.)
                .q(25. - turn * 6., -40., far - 3., -44.)
                .q(far + 2., -47., far + 4., -40.)
                .q(38. - turn * 4., -26., 38., -8.)
                .c(50., 19., 31., 33., 1., 33.)
                .c(-31., 34., -51., 20., -38., -7.)
                .close()
        };
        d.form(&head, self.fur, self.ink, 2.4);
        d.clip(&head);
        let offset = if back { 0. } else { turn * 20. };
        self.markings(d, back, turn, offset, handed);
        d.translucent(
            &at(-43., 4.)
                .c(-34., 37., 29., 32., 44., 5.)
                .l(44., 39.)
                .l(-48., 39.)
                .close(),
            0x5e3549,
            34,
        );
        d.unclip();
        d.line(&head, self.ink, 2.4);
        if back {
            return;
        }
        if dog {
            for s in [-1., 1.] {
                let x = if s < 0. { near } else { far };
                d.fill(
                    &at(x - 4. * s, tip + 6.)
                        .q(x - s, -28., x - 2. * s, -20.)
                        .q(x - 6. * s, -24., x - 14. * s, -26.)
                        .close(),
                    0x9a5235,
                );
            }
            self.expression(d, face, offset, handed);
            return;
        }
        let pink = 0xf39b92;
        d.fill(
            &at(near + 3., tip + 6.)
                .q(near + 10., tip + 9., -20., -26.)
                .q(-28., -23., -32., -17.)
                .q(-34., -28., near + 3., tip + 6.)
                .close(),
            pink,
        );
        if turn < 0.9 {
            d.fill(
                &at(far - 2., -38.)
                    .q(far + 1., -29., 32. - turn * 6., -19.)
                    .q(27. - turn * 4., -24., 20. - turn * 5., -26.)
                    .close(),
                pink,
            );
        }
        self.expression(d, face, offset, handed);
    }

    fn markings(self, d: &mut Ink, back: bool, turn: f32, offset: f32, handed: f32) {
        let base = d.tr;
        match self.theme {
            Theme::Dahuang if back => {
                d.spot(0., 39., 36., 13., CREAM);
            }
            Theme::Dahuang => {
                d.tr = base.pre_translate(offset, 0.);
                d.fill(
                    &at(-66., 2.)
                        .q(-37., -4., -26., 12.)
                        .c(-17., 21., -13., 4., 0., 4.)
                        .c(13., 4., 18., 21., 28., 10.)
                        .q(38., 0., 46., 2.)
                        .l(48., 41.)
                        .l(-66., 41.)
                        .close(),
                    SOCK,
                );
                for s in [-1., 1.] {
                    d.spot(s * (17. - 5.5 * turn), -12., 5.4, 3.6, CREAM);
                }
            }
            Theme::Erbao => {
                // Measured against the eye spacing in the front photos. The
                // blaze is about 15% of an interocular distance to viewer left,
                // with a soft tuft above and a wider right edge at the muzzle.
                if !back {
                    d.tr = base
                        .pre_translate(offset, 0.)
                        .pre_scale(handed * (1. - turn * 0.45), 1.);
                    d.fill(
                        &at(-8.3, -12.8)
                            .q(-8.6, -15.6, -7.1, -16.8)
                            .l(-6.9, -15.7)
                            .q(-5.6, -18.1, -4.5, -17.6)
                            .l(-4.7, -16.4)
                            .q(-3.3, -17.2, -2.9, -16.3)
                            .c(-1.1, -13., -1.9, -5.5, -0.2, 0.5)
                            .c(1.7, 6.6, 7., 8.4, 11., 12.8)
                            .q(15., 18.5, 24., 23.)
                            .l(39., 31.)
                            .l(39., 39.)
                            .l(-42., 39.)
                            .l(-37., 26.)
                            .q(-22., 22., -17., 14.6)
                            .c(-13., 8.3, -7.6, 7.8, -7.2, 0.)
                            .q(-7., -6.2, -8.3, -12.8)
                            .close(),
                        SOCK,
                    );
                }
            }
            Theme::Sanbao => {
                d.fill(
                    &at(-45., -46.)
                        .l(5., -46.)
                        .q(-9., -27., -26., -10.)
                        .q(-35., 0., -46., 3.)
                        .close(),
                    0xaa693e,
                );
                d.spot(31., -15., 18., 26., 0xe9aa64);
                d.tr = base.pre_translate(offset, 0.);
                if !back {
                    d.fill(
                        &at(-43., 19.)
                            .q(-23., 21., -11., 11.)
                            .q(-4., 6., -4., -3.)
                            .q(0., -14., 4., -5.)
                            .q(7., 12., 15., 13.)
                            .q(28., 20., 46., 19.)
                            .l(40., 38.)
                            .l(-40., 38.)
                            .close(),
                        CREAM,
                    );
                }
                // A dark crown and two cheek bars, with the ends tapered.
                for s in [-1., 1.] {
                    d.tr = base.pre_translate(offset, 0.).pre_scale(s, 1.);
                    d.fill(
                        &at(2., -33.)
                            .l(12., -35.)
                            .q(10., -24., 13., -16.)
                            .q(6., -18., 4., -14.)
                            .q(5., -25., 2., -33.)
                            .close(),
                        STRIPE,
                    );
                    d.fill(
                        &at(15., -31.)
                            .l(23., -35.)
                            .q(19., -24., 23., -19.)
                            .q(16., -20., 15., -31.)
                            .close(),
                        STRIPE,
                    );
                    if !back {
                        for y in [2., 10.] {
                            d.fill(
                                &at(43., y - 7.)
                                    .q(40., y - 2., 27., y + 2.)
                                    .q(33., y + 5., 44., y + 1.)
                                    .close(),
                                STRIPE,
                            );
                        }
                    }
                }
                d.tr = base.pre_translate(offset, 0.);
                d.fill(
                    &at(-3., -33.)
                        .l(4., -34.)
                        .q(3., -16., 0., -9.)
                        .q(-3., -18., -3., -33.)
                        .close(),
                    STRIPE,
                );
            }
            Theme::Taozi => {
                // Taozi's black eye patch and ginger lip always stay on her
                // anatomical left, even while the body's heading changes.
                let sign = if back { -handed } else { handed };
                d.tr = base.pre_scale(sign, 1.);
                let shift = offset * sign;
                d.fill(
                    &at(-44., -6.)
                        .q(-22., -22., shift - 8., -19.)
                        .q(shift + 3., -21., shift + 4., -2.)
                        .c(shift + 5., 10., shift + 22., 17., 44., 11.)
                        .l(46., -50.)
                        .l(-45., -50.)
                        .close(),
                    BLACK,
                );
                d.fill(
                    &at(-38., -18.)
                        .q(-16., -18., shift - 7., -13.)
                        .q(shift - 13., -24., shift - 9., -31.)
                        .q(-20., -30., -27., -24.)
                        .close(),
                    PEACH,
                );
                if !back {
                    d.spot(shift + 8., 16., 5.7, 4.9, 0xd47d37);
                    d.spot(shift + 5., 14., 4., 4., 0xd47d37);
                } else {
                    d.spot(16., -1., 35., 26., BLACK);
                    d.spot(-31., -11., 16., 20., PEACH);
                }
            }
        }
        d.tr = base;
    }

    fn expression(self, d: &mut Ink, face: Face, offset: f32, handed: f32) {
        let Face {
            turn,
            blink,
            happy,
            mouth,
            dizzy,
            ..
        } = face;
        let base = d.tr;
        // Keep the far eye visible in profile. Foreshorten it in both axes
        // and preserve the gap between its outer edge and the cheek.
        let spread = 17. - turn * 5.5;
        for s in [-1., 1.] {
            let x = offset + s * spread;
            let depth = if s > 0. { turn * turn } else { 0. };
            d.tr = base
                .pre_translate(x, 4. - depth * 0.8)
                .pre_scale(1. - 0.47 * depth, 1. - 0.31 * depth);
            if dizzy {
                d.line(
                    &at(-5., -4.)
                        .q(3., -11., 7., -3.)
                        .c(13., 10., -11., 12., -6., 0.)
                        .q(-2., -6., 2., 0.)
                        .open(),
                    EYE,
                    3.,
                );
            } else if blink > 0.84 {
                let y = if happy { -7. } else { 7. };
                d.line(&at(-7., 0.).q(0., y, 7., 0.).open(), EYE, 3.4);
            } else {
                d.tr = d.tr.pre_scale(1., 1. - blink);
                d.spot(0., 0., 9.7, 10.5, EYE);
                d.spot(0., 0.6, 8.3, 8.9, self.iris);
                d.spot(1.1 * turn, -0.6, 6.3, 8., EYE);
                d.spot(-2.3 + turn, -4., 2.25, 2.45, 0xffffff);
                d.spot(3.1 + turn, 2.4, 1.05, 1.1, 0xffefc6);
            }
            d.tr = base;
            if !dizzy && (happy || mouth > 0.1) {
                d.translucent(
                    &oval(x + s * 3., 14. - depth * 2., 5. - 2. * depth, 2.6),
                    0xff827f,
                    165,
                );
            }
            if self.theme != Theme::Dahuang && (s < 0. || turn < 0.45) {
                d.tr = base.pre_scale(s, 1.);
                for i in [0., 1.] {
                    d.line(
                        &at(30., 14. + i * 4.)
                            .q(37., 13. + i * 5., 46. - i * 2., 11. + i * 10.)
                            .open(),
                        self.ink,
                        1.65,
                    );
                }
            }
        }
        let muzzle = if self.theme == Theme::Erbao {
            -1.9 * handed * (1. - turn)
        } else {
            0.
        };
        d.tr = base.pre_translate(offset * 1.14 + muzzle, 11.);
        if self.theme == Theme::Dahuang {
            d.spot(0., 3., 12., 8., SOCK);
            if happy || mouth > 0.08 {
                d.form(
                    &oval(0., 7. + mouth * 2., 4.6, 6. + mouth * 2.),
                    0xf58586,
                    self.ink,
                    1.4,
                );
            }
            d.line(
                &at(-10., 3.).q(-6., 9., 0., 3.).q(6., 9., 10., 3.).open(),
                self.ink,
                2.,
            );
            d.fill(
                &at(-6., -2.)
                    .q(0., -5., 6., -2.)
                    .q(7., 1., 0., 5.)
                    .q(-7., 1., -6., -2.)
                    .close(),
                EYE,
            );
            d.spot(-2., -1., 1.6, 0.8, 0x99837e);
            d.tr = base;
            return;
        }
        if mouth > 0.08 {
            let h = 5. + mouth * 10.;
            d.form(
                &at(-7., 3.)
                    .q(0., 0., 7., 3.)
                    .c(7., h + 4., -7., h + 4., -7., 3.)
                    .close(),
                0x673038,
                self.ink,
                1.8,
            );
            d.spot(0., h - 2., 4.2, mouth * 3. + 1., 0xff8993);
        } else {
            d.line(
                &at(-7., 4.).q(-4., 8., 0., 3.).q(4., 8., 7., 4.).open(),
                0x613b40,
                1.8,
            );
        }
        let nose = at(-4.4, -1.)
            .q(0., -3., 4.4, -1.)
            .q(5., 1., 0., 4.)
            .q(-5., 1., -4.4, -1.)
            .close();
        d.fill(&nose, 0xec8e89);
        d.line(&nose, 0x874b53, 1.1);
        d.tr = base;
    }
}
