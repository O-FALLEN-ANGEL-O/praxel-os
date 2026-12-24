//! The press: flat inks on paper, and the few tools the scenes share. Nothing here can fade, blur or glow.
use tiny_skia::*;

pub type P = (f32, f32);

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Ink(pub u8, pub u8, pub u8);
impl Ink {
    pub const fn hex(v: u32) -> Ink {
        Ink((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }
    /// `t` of the way to another ink: 0 is this one, 1 is the other. For mixing a new flat ink, never for a fade.
    pub fn mix(self, o: Ink, t: f32) -> Ink {
        let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t.clamp(0.0, 1.0)).round() as u8;
        Ink(f(self.0, o.0), f(self.1, o.1), f(self.2, o.2))
    }
}

/// Small and repeatable: the same seed always draws the same picture.
#[derive(Clone)]
pub struct Rng(u32);
impl Rng {
    pub fn new(seed: u32) -> Rng {
        let mut r = Rng(seed.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995);
        if r.0 == 0 {
            r.0 = 1;
        }
        for _ in 0..4 {
            r.unit();
        }
        r
    }
    /// 0 up to 1.
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }
    pub fn int(&mut self, a: i32, b: i32) -> i32 {
        a + (self.unit() * (b - a + 1) as f32) as i32
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }
    pub fn pick<T: Copy>(&mut self, v: &[T]) -> T {
        v[(self.unit() * v.len() as f32) as usize % v.len()]
    }
}
fn lattice(x: i32, y: i32, seed: u32) -> f32 {
    let mut n =
        (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ seed.wrapping_mul(2_147_483_647);
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) >> 8) as f32 / (1u32 << 24) as f32
}
/// Smooth random heights between -1 and 1.
pub fn noise2(x: f32, y: f32, seed: u32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (s(x - i), s(y - j));
    let (i, j) = (i as i32, j as i32);
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    l(l(lattice(i, j, seed), lattice(i + 1, j, seed), u), l(lattice(i, j + 1, seed), lattice(i + 1, j + 1, seed), u), v)
        * 2.0
        - 1.0
}
/// Several sizes of noise together: more `octaves`, rougher ground.
pub fn fbm(x: f32, y: f32, seed: u32, octaves: u32) -> f32 {
    let (mut sum, mut a, mut f, mut all) = (0.0, 1.0, 1.0, 0.0);
    for o in 0..octaves {
        sum += a * noise2(x * f, y * f, seed.wrapping_add(o * 101));
        all += a;
        a *= 0.5;
        f *= 2.03;
    }
    sum / all
}

/// The ink at `t` (0 to 1) along a row of inks.
pub fn ramp(row: &[Ink], t: f32) -> Ink {
    let x = t.clamp(0.0, 1.0) * (row.len() - 1) as f32;
    let i = (x as usize).min(row.len().saturating_sub(2));
    row[i].mix(row[(i + 1).min(row.len() - 1)], x - i as f32)
}

pub struct Press {
    pub map: Pixmap,
    pub w: f32,
    pub h: f32,
    /// One unit: a thousandth of the page's average side. Size things in units and they suit every screen.
    pub u: f32,
    clips: Vec<Mask>,
}
impl Press {
    pub fn new(w: u32, h: u32) -> Option<Press> {
        Some(Press {
            map: Pixmap::new(w, h)?,
            w: w as f32,
            h: h as f32,
            u: ((w * h) as f32).sqrt() / 1000.0,
            clips: vec![],
        })
    }
    /// Wider than it is tall by this much: about 1.7 on a computer, 0.46 on a phone.
    pub fn shape(&self) -> f32 {
        self.w / self.h
    }
    /// Where a high sun or moon hangs: beside the clock at the upper left of the desktop, never behind it.
    pub fn aloft(&self, r: &mut Rng) -> P {
        if self.shape() < 0.8 {
            (self.w * r.range(0.74, 0.86), self.h * r.range(0.115, 0.15))
        } else if self.shape() > 2.0 {
            // A phone on its side: the clock and the date stand in one line.
            (self.w * r.range(0.54, 0.68), self.h * r.range(0.19, 0.23))
        } else {
            (self.w * r.range(0.37, 0.5), self.h * r.range(0.13, 0.19))
        }
    }
    pub fn paper(&mut self, c: Ink) {
        self.map.fill(Color::from_rgba8(c.0, c.1, c.2, 255));
    }
    pub fn fill(&mut self, p: Option<Path>, c: Ink) {
        if let Some(p) = p {
            let mut paint = Paint { anti_alias: true, ..Default::default() };
            paint.set_color_rgba8(c.0, c.1, c.2, 255);
            self.map.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), self.clips.last());
        }
    }
    /// A drawn line. `round` ends suit a brush, square ends a cutter.
    pub fn line(&mut self, p: Option<Path>, c: Ink, width: f32, round: bool) {
        if let Some(p) = p {
            let mut paint = Paint { anti_alias: true, ..Default::default() };
            paint.set_color_rgba8(c.0, c.1, c.2, 255);
            let s = Stroke {
                width,
                line_cap: if round { LineCap::Round } else { LineCap::Butt },
                line_join: if round { LineJoin::Round } else { LineJoin::Miter },
                ..Default::default()
            };
            self.map.stroke_path(&p, &paint, &s, Transform::identity(), self.clips.last());
        }
    }
    /// From here on, only draw inside this shape. End it with `unclip`.
    pub fn clip(&mut self, p: Option<Path>) {
        let (w, h) = (self.map.width(), self.map.height());
        let mut m = self.clips.last().cloned().unwrap_or_else(|| {
            let mut m = Mask::new(w, h).unwrap();
            m.data_mut().fill(255);
            m
        });
        match p {
            Some(p) => m.intersect_path(&p, FillRule::Winding, true, Transform::identity()),
            None => m.data_mut().fill(0),
        }
        self.clips.push(m);
    }
    pub fn unclip(&mut self) {
        self.clips.pop();
    }
    /// Engraver's shading: straight lines at `angle` degrees, `gap` apart, only inside the shape.
    pub fn hatch(&mut self, shape: Option<Path>, c: Ink, angle: f32, gap: f32, width: f32) {
        let Some(p) = shape else { return };
        let b = p.bounds();
        let (cx, cy, r) =
            ((b.left() + b.right()) / 2.0, (b.top() + b.bottom()) / 2.0, b.width().hypot(b.height()) / 2.0);
        let (s, k) = angle.to_radians().sin_cos();
        let mut out = PathBuilder::new();
        let mut d = -r;
        while d <= r {
            let (x, y) = (cx - s * d, cy + k * d);
            out.move_to(x - k * r, y - s * r);
            out.line_to(x + k * r, y + s * r);
            d += gap.max(0.5);
        }
        self.clip(Some(p));
        self.line(out.finish(), c, width, false);
        self.unclip();
    }
}

// ---- Shapes ----
pub fn poly(p: &[P]) -> Option<Path> {
    let mut b = PathBuilder::new();
    b.move_to(p.first()?.0, p.first()?.1);
    p[1..].iter().for_each(|q| b.line_to(q.0, q.1));
    b.close();
    b.finish()
}
pub fn trace(p: &[P]) -> Option<Path> {
    let mut b = PathBuilder::new();
    b.move_to(p.first()?.0, p.first()?.1);
    p[1..].iter().for_each(|q| b.line_to(q.0, q.1));
    b.finish()
}
/// A soft curve through all the points.
pub fn curve(p: &[P], closed: bool) -> Option<Path> {
    let n = p.len();
    if n < 3 {
        return trace(p);
    }
    let at = |i: i32| if closed { p[i.rem_euclid(n as i32) as usize] } else { p[i.clamp(0, n as i32 - 1) as usize] };
    let mut b = PathBuilder::new();
    b.move_to(p[0].0, p[0].1);
    for i in 0..if closed { n } else { n - 1 } as i32 {
        let (a, c, d, e) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        b.cubic_to(
            c.0 + (d.0 - a.0) / 6.0,
            c.1 + (d.1 - a.1) / 6.0,
            d.0 - (e.0 - c.0) / 6.0,
            d.1 - (e.1 - c.1) / 6.0,
            d.0,
            d.1,
        );
    }
    if closed {
        b.close();
    }
    b.finish()
}
/// Everything below a line of hills, down to `bottom`.
pub fn below(top: &[P], bottom: f32) -> Option<Path> {
    let mut v = top.to_vec();
    v.push((top.last()?.0, bottom));
    v.push((top.first()?.0, bottom));
    poly(&v)
}
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Option<Path> {
    Some(PathBuilder::from_rect(Rect::from_xywh(x, y, w.max(0.01), h.max(0.01))?))
}
pub fn circle(x: f32, y: f32, r: f32) -> Option<Path> {
    PathBuilder::from_circle(x, y, r)
}
pub fn oval(x: f32, y: f32, rx: f32, ry: f32) -> Option<Path> {
    PathBuilder::from_oval(Rect::from_ltrb(x - rx, y - ry, x + rx, y + ry)?)
}
/// The same corners, cut by hand: each one a little off.
pub fn cut(p: &[P], by: f32, r: &mut Rng) -> Vec<P> {
    p.iter().map(|q| (q.0 + r.range(-by, by), q.1 + r.range(-by, by))).collect()
}
/// A skyline of hills from the left edge to the right: `height` gives the y for each x.
pub fn hills(w: f32, step: f32, height: impl Fn(f32) -> f32) -> Vec<P> {
    let n = (w / step.max(1.0)).ceil() as i32 + 2;
    (-1..=n).map(|i| i as f32 * step.max(1.0)).map(|x| (x, height(x))).collect()
}
