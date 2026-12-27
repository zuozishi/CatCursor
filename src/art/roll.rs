//! Head-on somersault. Y points down, Z towards the user. The projection
//! rotates around the left–right axis. A depth buffer lets the curled paws,
//! ears and tail pass behind one another without swapping whole layers.
use super::{coat::*, ink::*};
use crate::{Theme, motion::Pose};
use std::{f32::consts::TAU, sync::OnceLock};
use tiny_skia::Pixmap;

#[derive(Clone, Copy)]
struct Point(f32, f32, f32);

#[derive(Clone, Copy)]
struct Pitch {
    sin: f32,
    cos: f32,
}

impl Pitch {
    fn at(angle: f32) -> Self {
        let (sin, cos) = angle.sin_cos();
        Self { sin, cos }
    }
    fn rotate(self, Point(x, y, z): Point) -> Point {
        Point(x, y * self.cos + z * self.sin, z * self.cos - y * self.sin)
    }
    fn inverse(self, x: f32, y: f32, z: f32) -> Point {
        Point(x, y * self.cos - z * self.sin, y * self.sin + z * self.cos)
    }
}

#[derive(Clone, Copy)]
struct Pixel {
    depth: f32,
    part: u8,
    color: Color,
}

const EMPTY: Pixel = Pixel {
    depth: f32::NEG_INFINITY,
    part: 0,
    color: 0,
};
const BODY: u8 = 1;
const HEAD: u8 = 2;
const TAIL: u8 = 3;
const FRONT: u8 = 4;
const REAR: u8 = 6;

struct Ball {
    pitch: Pitch,
    bottom: f32,
    scale: f32,
    samples: usize,
    size: usize,
    pixels: Vec<Pixel>,
}

impl Ball {
    fn new(side: usize, angle: f32) -> Self {
        // More subsamples for small pointer sizes, fewer for the GPUI zoom.
        let samples = (360_usize.div_ceil(side)).clamp(2, 5);
        let size = side * samples;
        let scale = size as f32 / 200.;
        Self {
            pitch: Pitch::at(angle),
            bottom: 0.,
            scale,
            samples,
            size,
            pixels: vec![EMPTY; size * size],
        }
    }

    fn joint(&self, pt: Point) -> Pt {
        let Point(x, y, _) = self.pitch.rotate(pt);
        (100. + x, 100. + y)
    }

    // The circular YZ cross-section stays circular when pitched. Find the
    // visible surface, then rotate it back into coat space for the markings.
    fn blob(&mut self, part: u8, center: Point, rx: f32, r: f32, paint: impl Fn(Point) -> Color) {
        let Point(x, y, z) = self.pitch.rotate(center);
        self.bottom = self.bottom.max(y + r);
        let sx = (100. + x) * self.scale;
        let sy = (100. + y) * self.scale;
        let k = 1. / self.scale;
        let x0 = (sx - rx * self.scale) as usize;
        let x1 = ((sx + rx * self.scale).ceil() as usize).min(self.size);
        let y0 = (sy - r * self.scale) as usize;
        let y1 = ((sy + r * self.scale).ceil() as usize).min(self.size);
        let ratio = (r / rx).powi(2);
        for row in y0..y1 {
            let dy = (row as f32 + 0.5 - sy) * k;
            let rr = r * r - dy * dy;
            let start = row * self.size;
            for (column, pixel) in self.pixels[start + x0..start + x1].iter_mut().enumerate() {
                let dx = ((column + x0) as f32 + 0.5 - sx) * k;
                let sq = rr - dx * dx * ratio;
                if sq <= 0. {
                    continue;
                }
                let dz = sq.sqrt();
                let depth = z + dz;
                if depth <= pixel.depth {
                    continue;
                }
                let mut color = paint(self.pitch.inverse(dx, dy, dz));
                // Soft cel shadow on the lower rim, fixed to the light.
                if dy + dx * 0.12 > r * 0.64 && dz < r * 0.68 {
                    color = shade(color);
                }
                *pixel = Pixel { depth, part, color };
            }
        }
    }

    // Ink both the visible seams and the outside contour after occlusion.
    // The white border is left out of the shadow and the guide overlay.
    fn finish(self, d: &mut Ink, ink: Color, bounce: f32) {
        let n = self.samples;
        let side = self.size / n;
        let stride = self.size as isize;
        let ring = |radius: f32, count: usize| -> Vec<isize> {
            (0..count)
                .map(|i| {
                    let (s, c) = (TAU * i as f32 / count as f32).sin_cos();
                    let r = self.scale * radius;
                    (s * r).round() as isize * stride + (c * r).round() as isize
                })
                .collect()
        };
        let seam = ring(1.12, 8);
        let halo = ring(1.12 + d.border, 16);
        // Ground the lowest point of the actual pose. During the tuck the
        // point of contact moves from the feet to the head, back and tail.
        let rise = 155. - 3.5 * bounce - (100. + self.bottom);
        let shift = (self.scale * rise).round() as isize;
        d.shift_guides(shift as f32 / self.scale);
        let out = d.foreground().data_mut();
        let total = (n * n) as u32;
        // All projected geometry is within 75 units of the centre.
        for y in side / 10..side - side / 10 {
            for x in side / 5..side - side / 5 {
                let mut sum = [0_u32; 4];
                for j in 0..n {
                    let row = (y * n + j).wrapping_add_signed(-shift);
                    if row >= self.size {
                        continue;
                    }
                    let start = row * self.size + x * n;
                    for i in start..start + n {
                        let sample = self.pixels[i];
                        let touches = |offsets: &[isize]| {
                            offsets.iter().any(|&off| {
                                self.pixels
                                    .get(i.wrapping_add_signed(off))
                                    .is_some_and(|neighbor| neighbor.part != sample.part)
                            })
                        };
                        let color = if touches(&seam) {
                            ink
                        } else if sample.part != 0 {
                            sample.color
                        } else if touches(&halo) {
                            0xfffdf8
                        } else {
                            continue;
                        };
                        sum[0] += color >> 16;
                        sum[1] += (color >> 8) & 255;
                        sum[2] += color & 255;
                        sum[3] += 255;
                    }
                }
                let dst = 4 * (y * side + x);
                out[dst..dst + 4].copy_from_slice(&sum.map(|s| ((s + total / 2) / total) as u8));
            }
        }
    }
}

fn shade(c: Color) -> Color {
    // Mix a small amount of warm violet into the underlying coat colour.
    (((c & 0xff00ff) * 7 + 0x5e0049) >> 3 & 0xff00ff) | (((c & 0xff00) * 7 + 0x3500) >> 3 & 0xff00)
}

// Local normals stay attached to the cat through a complete revolution.
fn back(cat: Coat, Point(x, y, z): Point) -> Color {
    match cat.theme {
        Theme::Dahuang => {
            if z > 22. {
                CREAM
            } else {
                cat.fur
            }
        }
        Theme::Erbao => {
            if z > 30. + 0.22 * y {
                return SOCK;
            }
            if z < -20. {
                // Tiny chevrons break up Erbao's solid grey back.
                for (dx, dy) in [(-16., -15.), (13., -4.), (20., -10.)] {
                    let u = (x - dx).abs();
                    if u < 5. && (y - dy + 0.42 * u).abs() < 1.6 - 0.22 * u {
                        return 0x5f667c;
                    }
                }
            }
            cat.fur
        }
        Theme::Sanbao => {
            if z > 26. + 0.12 * y {
                return CREAM;
            }
            let u = x.abs();
            if z < 0. && u < 4. - y * 0.03 {
                return STRIPE;
            }
            for (h, width) in [(-26., 4.7), (-12., 5.5), (3., 3.5), (16., 4.6), (30., 3.7)] {
                if (y - h + 0.006 * x * x).abs() < width * (0.54 - z * 0.017) {
                    return STRIPE;
                }
            }
            cat.fur
        }
        Theme::Taozi => {
            if ((x + 19.) * 0.89 - y * 0.36).powi(2) + (y + 5.).powi(2) * 0.62 < 230. && z < 0.
                || (x - 33.).powi(2) + (y + 18.).powi(2) < 295. && z < 20.
                || (y - 17.).powi(2) + (z - 1.).powi(2) < 238. && x > 0.
            {
                PEACH
            } else if z < 3. + 0.5 * x - 0.011 * y * y {
                BLACK
            } else {
                SOCK
            }
        }
    }
}

fn face_texture(cat: Coat) -> &'static Pixmap {
    static FACES: [OnceLock<Pixmap>; Theme::ALL.len()] =
        [const { OnceLock::new() }; Theme::ALL.len()];
    FACES[cat.theme as usize].get_or_init(|| cat.curled_face())
}

fn head(ball: &mut Ball, d: &mut Ink, cat: Coat, center: Point, angle: f32) {
    let face = face_texture(cat);
    let width = face.width() as usize;
    let texels = width as f32 / 100.;
    let nod = Pitch::at(0.045 + 0.045 * angle.sin());
    ball.blob(HEAD, center, 39., 30., |Point(x, y, z)| {
        let Point(x, y, z) = nod.inverse(x, y, z);
        if z > 0. {
            let i = ((50. + x * 1.04) * texels) as usize;
            let j = ((50. + y * 1.07) * texels) as usize;
            let t = face.pixels()[j * width + i];
            return u32::from_be_bytes([0, t.red(), t.green(), t.blue()]);
        }
        match cat.theme {
            Theme::Taozi if x < -14. && y < -4. => PEACH,
            Theme::Taozi if y < 11. + x * 0.28 => BLACK,
            Theme::Sanbao if (x.abs() - 12.).abs() < 3. && y < -4. || x.abs() < 3. && y < 6. => {
                STRIPE
            }
            _ => cat.fur,
        }
    });
    let mut tips = [(0., 0.); 2];
    let fold = ease((-angle.cos() - 0.03) / 0.68);
    let length = 21. - 15. * fold;
    let tilt = 7. + 3. * angle.sin() + 10. * fold;
    for (i, side) in [-1., 1.].into_iter().enumerate() {
        let color = if cat.theme == Theme::Taozi {
            BLACK
        } else {
            cat.fur
        };
        for j in 0..=15 {
            let h = j as f32 / 15.;
            let radius = 12. - 9.6 * h;
            let ear = Point(
                side * (23. + (9. - 7. * fold) * h),
                center.1 - 18. - length * h,
                center.2 - 1. - tilt * h,
            );
            ball.blob(HEAD, ear, radius * 1.18, radius, |Point(x, y, z)| {
                // Paint one continuous triangle in ear space across the
                // tapered volume. The tips fold back before ground contact.
                let u = h - y / length;
                let across = (x + ear.0) * side;
                if z - tilt * (h - u) > 3.
                    && u > (26. - across) * 0.015
                    && (across - 24. - u * 8.).abs() < 9. * (0.90 - u)
                {
                    0xf39b92
                } else {
                    color
                }
            });
            tips[i] = ball.joint(ear);
        }
    }
    d.bones(0x50e396, &[tips[0], ball.joint(center), tips[1]]);
}

fn pads(Point(x, y, z): Point) -> Color {
    if z > 0. {
        if (x / 5.0).powi(2) + ((y - 2.) / 3.9).powi(2) < 1. {
            return 0xef8c90;
        }
        for i in [-4.5_f32, 0., 4.5] {
            if ((x - i) / 1.8).powi(2) + ((y + 5.4 - i.abs() * 0.4) / 2.2).powi(2) < 1. {
                return 0xfa9e9c;
            }
        }
    }
    SOCK
}

fn paws(ball: &mut Ball, d: &mut Ink, cat: Coat, angle: f32) {
    for (i, s) in [-1., 1.].into_iter().enumerate() {
        let i = i as u8;
        let tuck = (2. * angle + s * 0.55).sin();
        let shoulder = Point(31. * s, 9., 20.);
        let forepaw = Point(s * (13. + tuck), 16. + 2. * tuck, 42. - 1.5 * tuck);
        let haunch = Point(s * 31., 19., 3.);
        let foot = Point(s * 29., 30. - 1.5 * tuck, 27.);
        for j in 0..=10 {
            let u = j as f32 / 10.;
            let between =
                |a: Point, b: Point| Point(mix(a.0, b.0, u), mix(a.1, b.1, u), mix(a.2, b.2, u));
            let paw_color = match cat.theme {
                Theme::Erbao if s < 0. => SOCK,
                Theme::Sanbao if (0.4..0.58).contains(&u) => STRIPE,
                _ => cat.fur,
            };
            ball.blob(FRONT + i, between(shoulder, forepaw), 9., 9., |_| paw_color);
            let r = mix(15., 9., u);
            ball.blob(REAR + i, between(haunch, foot), r, r, |_| {
                if cat.theme == Theme::Taozi {
                    PEACH
                } else {
                    cat.fur
                }
            });
        }
        ball.blob(FRONT + i, forepaw, 10., 10.2, pads);
        let tip = Pitch::at(-0.23 + 0.12 * tuck);
        ball.blob(REAR + i, foot, 10.5, 10.5, |Point(x, y, z)| {
            pads(tip.inverse(x, y, z))
        });
        let tone = if s > 0. { 0xff6078 } else { 0x43d8ff };
        d.bones(tone, &[ball.joint(shoulder), ball.joint(forepaw)]);
        d.bones(tone, &[ball.joint(haunch), ball.joint(foot)]);
    }
}

fn tail(ball: &mut Ball, d: &mut Ink, cat: Coat, angle: f32) {
    let mut chain = Vec::new();
    for i in 0..=80 {
        let t = i as f32 / 80.;
        // Curl from the rump around the outer thigh, wrapping below the feet.
        let arc = 4.23 * t - 0.30;
        let sweep = 0.32 + 1.83 * ease((t - 0.14) / 0.54);
        let x = 43. * arc.sin();
        let radius = (49. * 49. - x * x).sqrt() - 7. * (1. - ease(t * 6.));
        let tip = t.powi(4);
        let p = Point(
            x,
            4. + radius * sweep.sin() + tip * 4. * angle.sin(),
            -5. - radius * sweep.cos() + tip * 5. * angle.cos(),
        );
        let color = match cat.theme {
            Theme::Dahuang if t > 0.68 => CREAM,
            Theme::Dahuang => cat.fur,
            Theme::Erbao if t > 0.87 => cat.shade,
            Theme::Erbao => cat.fur,
            Theme::Sanbao if (t * 4.5).fract() < 0.41 || t > 0.9 => STRIPE,
            Theme::Sanbao => cat.shade,
            Theme::Taozi if (0.28..0.46).contains(&t) || (0.71..0.81).contains(&t) => 0xe6893e,
            Theme::Taozi => 0x413d4b,
        };
        let r = if cat.theme == Theme::Sanbao { 8.8 } else { 7.6 };
        ball.blob(TAIL, p, r, r, |_| color);
        if d.guides && i % 8 == 0 {
            chain.push(ball.joint(p));
        }
    }
    if d.guides {
        d.bones(0xcb87ff, &chain);
    }
}

pub(super) fn draw(d: &mut Ink, cat: Coat, pose: Pose) {
    let p = pose.forward_phase();
    // Give the tucked face time to read before accelerating over the back.
    let angle = p * TAU - 0.31 * (p * TAU).sin();
    let bounce = (2. * angle).sin().powi(2);
    d.hot_at(100., 163.);
    d.shadow(100., 158., 55. - 6. * bounce, 11., 1. - 0.22 * bounce);
    let mut ball = Ball::new(d.foreground().width() as usize, angle);
    let torso = Point(0., 4., -7.);
    let tuck = ease((-angle.cos() - 0.22) / 0.75);
    let skull = Point(0., -17. + 1.4 * angle.sin() + 9. * tuck, 23.);
    d.bones(0xffc533, &[ball.joint(torso), ball.joint(skull)]);
    ball.blob(BODY, torso, 44., 45., |point| back(cat, point));
    tail(&mut ball, d, cat, angle);
    paws(&mut ball, d, cat, angle);
    head(&mut ball, d, cat, skull, angle);
    ball.finish(d, cat.ink, bounce);
}
