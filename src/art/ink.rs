//! Small drawing primitives. A separate border layer gives the character one
//! continuous white silhouette even where moving limbs overlap.
use tiny_skia::{
    FillRule, LineCap, LineJoin, Mask, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Point, Rect,
    Stroke, Transform,
};

pub type Color = u32;
pub type Pt = (f32, f32);

pub struct Pen(PathBuilder);
pub fn at(x: f32, y: f32) -> Pen {
    let mut b = PathBuilder::new();
    b.move_to(x, y);
    Pen(b)
}
impl Pen {
    pub fn l(mut self, x: f32, y: f32) -> Self {
        self.0.line_to(x, y);
        self
    }
    pub fn q(mut self, x: f32, y: f32, u: f32, v: f32) -> Self {
        self.0.quad_to(x, y, u, v);
        self
    }
    pub fn c(mut self, x: f32, y: f32, u: f32, v: f32, a: f32, b: f32) -> Self {
        self.0.cubic_to(x, y, u, v, a, b);
        self
    }
    pub fn open(self) -> Path {
        self.0.finish().unwrap()
    }
    pub fn close(mut self) -> Path {
        self.0.close();
        self.open()
    }
}

pub(super) fn paint(color: Color, alpha: u8) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8((color >> 16) as u8, (color >> 8) as u8, color as u8, alpha);
    p
}
fn brush(width: f32) -> Stroke {
    Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }
}
pub fn oval(x: f32, y: f32, rx: f32, ry: f32) -> Path {
    PathBuilder::from_oval(Rect::from_xywh(x - rx, y - ry, 2. * rx, 2. * ry).unwrap()).unwrap()
}

pub struct Ink {
    back: Pixmap,
    pix: Pixmap,
    pub tr: Transform,
    pub origin: Transform,
    mask: Option<Mask>,
    pub border: f32,
    pub hot: Point,
    pub guides: bool,
    joints: Vec<(Color, Vec<Pt>)>,
}

impl Ink {
    pub fn new(side: u32, space: f32) -> Self {
        let scale = side as f32 / space;
        let tr = Transform::from_scale(scale, scale);
        Self {
            back: Pixmap::new(side, side).unwrap(),
            pix: Pixmap::new(side, side).unwrap(),
            tr,
            origin: tr,
            mask: None,
            border: 4.,
            hot: Point::from_xy(0., 0.),
            guides: false,
            joints: Vec::new(),
        }
    }
    pub fn finish(mut self) -> Pixmap {
        // Optional GPUI inspection layer. All joint locations were recorded in
        // their own bone's coordinate space, never on the live cursor.
        if self.guides {
            self.tr = self.origin;
            for (color, points) in std::mem::take(&mut self.joints) {
                let (x, y) = points[0];
                let mut link = at(x, y);
                for &(x, y) in &points[1..] {
                    link = link.l(x, y);
                }
                let link = link.open();
                self.line(&link, 0x292633, 2.9);
                self.line(&link, color, 1.6);
                for (x, y) in points {
                    self.spot(x, y, 2.6, 2.6, 0x292633);
                    self.spot(x, y, 1.8, 1.8, 0xffffff);
                }
            }
        }
        self.back.draw_pixmap(
            0,
            0,
            self.pix.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
        self.back
    }
    /// Premultiplied RGBA foreground for the depth-tested roll renderer.
    pub(super) fn foreground(&mut self) -> &mut Pixmap {
        &mut self.pix
    }
    pub(super) fn shift_guides(&mut self, dy: f32) {
        for (_, points) in &mut self.joints {
            for (_, y) in points {
                *y += dy;
            }
        }
    }
    pub fn bones(&mut self, col: Color, points: &[Pt]) {
        if self.guides {
            let pts = points
                .iter()
                .map(|&(x, y)| {
                    let mut pt = Point::from_xy(x, y);
                    self.tr.map_point(&mut pt);
                    (pt.x / self.origin.sx, pt.y / self.origin.sy)
                })
                .collect();
            self.joints.push((col, pts));
        }
    }
    pub fn hot_at(&mut self, x: f32, y: f32) {
        self.hot = Point::from_xy(x, y);
        self.tr.map_point(&mut self.hot);
    }
    pub fn shadow(&mut self, x: f32, y: f32, w: f32, h: f32, opacity: f32) {
        for i in 0..7 {
            let t = 1. - i as f32 * 0.09;
            self.back.fill_path(
                &oval(x, y, w * t, h * t),
                &paint(0x362031, (opacity * 8.) as u8),
                FillRule::Winding,
                self.tr,
                None,
            );
        }
    }
    pub fn clip(&mut self, p: &Path) {
        let mut mask = Mask::new(self.pix.width(), self.pix.height()).unwrap();
        mask.fill_path(p, FillRule::Winding, true, self.tr);
        self.mask = Some(mask);
    }
    pub fn unclip(&mut self) {
        self.mask = None;
    }
    pub fn fill(&mut self, p: &Path, col: Color) {
        self.translucent(p, col, 255);
    }
    pub fn translucent(&mut self, p: &Path, col: Color, alpha: u8) {
        self.pix.fill_path(
            p,
            &paint(col, alpha),
            FillRule::Winding,
            self.tr,
            self.mask.as_ref(),
        );
    }
    pub fn spot(&mut self, x: f32, y: f32, rx: f32, ry: f32, col: Color) {
        self.fill(&oval(x, y, rx, ry), col);
    }
    pub fn line(&mut self, p: &Path, col: Color, w: f32) {
        self.pix
            .stroke_path(p, &paint(col, 255), &brush(w), self.tr, self.mask.as_ref());
    }
    pub fn band(&mut self, p: &Path, col: Color, w: f32) {
        let style = Stroke {
            line_cap: LineCap::Butt,
            ..brush(w)
        };
        self.pix
            .stroke_path(p, &paint(col, 255), &style, self.tr, self.mask.as_ref());
    }
    pub fn outline(&mut self, p: &Path, w: f32) {
        if self.border > 0. {
            self.back.stroke_path(
                p,
                &paint(0xfffdf8, 250),
                &brush(w + self.border * 2.),
                self.tr,
                None,
            );
        }
    }
    pub fn form(&mut self, p: &Path, col: Color, edge: Color, w: f32) {
        self.outline(p, w);
        self.fill(p, col);
        self.line(p, edge, w);
    }
    pub fn limb(&mut self, p: &Path, col: Color, edge: Color, w: f32) {
        self.outline(p, w + 3.);
        self.line(p, edge, w + 3.);
        self.line(p, col, w);
    }
}

pub fn ease(value: f32) -> f32 {
    let x = value.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
pub fn between(a: Pt, b: Pt, t: f32) -> Pt {
    (mix(a.0, b.0, t), mix(a.1, b.1, t))
}
