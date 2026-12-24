//! Tea hills: every row is a ring around its hill, laid like the sheets of a paper model, so the rows
//! close up towards the crest on their own.
use super::ridge::{cloud, strip};
use crate::{kit::*, Hour};
use std::f32::consts::PI;
use tiny_skia::PathBuilder;

const INK: Ink = Ink::hex(0x1D2529);
const PITCH: Ink = Ink::hex(0x11181C);
const PAPER: Ink = Ink::hex(0xF1E8D6);
const CHALK: Ink = Ink::hex(0xFBF6EA);
const STRAW: Ink = Ink::hex(0xE8CF9A);
const MARIGOLD: Ink = Ink::hex(0xE3A136);
const BRICK: Ink = Ink::hex(0xC24A32);
const BLUSH: Ink = Ink::hex(0xEBB99A);
const PINE: Ink = Ink::hex(0x2C5648);
const MOSS: Ink = Ink::hex(0x7E8F55);
const SEA: Ink = Ink::hex(0x23607E);
const SKY: Ink = Ink::hex(0x8DB9C6);
const SLATE: Ink = Ink::hex(0x4C5B63);

struct Inks {
    sky: Ink,
    band: Ink,
    orb: Ink,
    cloud: Ink,
    far: [Ink; 2],
    /// Bushes in the light, bushes in the shade, the gap between rows: far, middle, near.
    tea: [[Ink; 3]; 3],
    glint: Ink,
    trail: Ink,
    tree: [Ink; 2],
    tin: [Ink; 2],
    wall: [Ink; 2],
    rust: Ink,
    lamp: Ink,
    /// How high the light stands: low makes long shade.
    light: f32,
}
/// Seven inks an hour. Every other colour is two of them printed over each other.
fn inks(hour: Hour) -> Inks {
    match hour {
        Hour::Dawn => Inks {
            sky: BLUSH.mix(CHALK, 0.55),
            band: CHALK,
            orb: BRICK.mix(BLUSH, 0.6),
            cloud: CHALK,
            far: [SKY.mix(BLUSH, 0.45), SKY.mix(PINE, 0.2)],
            tea: [
                [SKY.mix(MOSS, 0.45), SKY.mix(PINE, 0.5), PINE.mix(SKY, 0.35)],
                [MOSS.mix(CHALK, 0.22), PINE.mix(MOSS, 0.35), PINE],
                [MOSS.mix(CHALK, 0.3), PINE.mix(MOSS, 0.2), PINE.mix(INK, 0.45)],
            ],
            glint: CHALK,
            trail: BLUSH,
            tree: [PINE.mix(MOSS, 0.4), PINE.mix(INK, 0.4)],
            tin: [CHALK, SKY],
            wall: [BRICK.mix(BLUSH, 0.4), BRICK.mix(INK, 0.5)],
            rust: BRICK,
            lamp: INK,
            light: 0.3,
        },
        Hour::Day => Inks {
            sky: SKY.mix(CHALK, 0.62),
            band: CHALK,
            orb: CHALK,
            cloud: CHALK,
            far: [SKY.mix(CHALK, 0.25), SKY.mix(SEA, 0.22)],
            tea: [
                [SKY.mix(MOSS, 0.6), PINE.mix(SKY, 0.45), PINE.mix(SKY, 0.25)],
                [MOSS.mix(CHALK, 0.22), PINE.mix(MOSS, 0.45), PINE],
                [MOSS.mix(CHALK, 0.34), PINE.mix(MOSS, 0.3), PINE.mix(INK, 0.3)],
            ],
            glint: MOSS.mix(CHALK, 0.7),
            trail: CHALK.mix(BRICK, 0.28),
            tree: [PINE.mix(MOSS, 0.45), PINE.mix(INK, 0.35)],
            tin: [CHALK, SKY],
            wall: [BRICK.mix(CHALK, 0.25), BRICK.mix(INK, 0.5)],
            rust: BRICK,
            lamp: INK,
            light: 0.5,
        },
        Hour::Dusk => Inks {
            sky: STRAW.mix(MARIGOLD, 0.3),
            band: STRAW,
            orb: BRICK,
            cloud: BLUSH,
            far: [BRICK.mix(STRAW, 0.6), BRICK.mix(PINE, 0.5)],
            tea: [
                [MARIGOLD.mix(PINE, 0.35), PINE.mix(MARIGOLD, 0.18), PINE.mix(INK, 0.2)],
                [MARIGOLD.mix(PINE, 0.42), PINE.mix(INK, 0.15), PINE.mix(INK, 0.6)],
                [MARIGOLD.mix(PINE, 0.48), PINE.mix(INK, 0.35), INK],
            ],
            glint: STRAW,
            trail: BLUSH,
            tree: [PINE, INK],
            tin: [BLUSH, SEA.mix(BLUSH, 0.3)],
            wall: [BRICK, BRICK.mix(INK, 0.6)],
            rust: BRICK.mix(INK, 0.2),
            lamp: MARIGOLD,
            light: 0.26,
        },
        Hour::Night => Inks {
            sky: PITCH.mix(SEA, 0.34),
            band: PITCH.mix(SEA, 0.42),
            orb: PAPER,
            cloud: PITCH.mix(SEA, 0.5),
            far: [PITCH.mix(SEA, 0.5), PITCH.mix(SEA, 0.2)],
            tea: [
                [PINE.mix(SLATE, 0.3), PITCH.mix(PINE, 0.4), PITCH.mix(PINE, 0.2)],
                [PINE.mix(PITCH, 0.12), PITCH.mix(PINE, 0.34), PITCH.mix(PINE, 0.1)],
                [PINE.mix(PITCH, 0.3), PITCH.mix(PINE, 0.25), PITCH],
            ],
            glint: SLATE.mix(PAPER, 0.2),
            trail: SLATE,
            tree: [PITCH.mix(PINE, 0.5), PITCH],
            tin: [SLATE.mix(PAPER, 0.3), SLATE.mix(PITCH, 0.35)],
            wall: [PITCH.mix(BRICK, 0.4), PITCH.mix(BRICK, 0.15)],
            rust: PITCH.mix(BRICK, 0.5),
            lamp: MARIGOLD,
            light: 0.36,
        },
    }
}

/// Where the painter stands.
struct Eye {
    x: f32,
    horizon: f32,
    high: f32,
    zoom: f32,
}
impl Eye {
    fn see(&self, (x, y, z): (f32, f32, f32)) -> P {
        let s = self.zoom / z.max(60.0);
        (self.x + x * s, self.horizon + (self.high - y) * s)
    }
}
struct Hill {
    x: f32,
    z: f32,
    wide: f32,
    deep: f32,
    high: f32,
    /// The crest does not stand over the middle of the foot.
    lean: P,
    wobble: [f32; 3],
}
impl Hill {
    /// A place on the hill: `k` is 1 at the foot and 0 on the crest, `t` goes around it, -PI/2 is nearest to us.
    fn at(&self, k: f32, t: f32) -> (f32, f32, f32) {
        let w = &self.wobble;
        let edge = k
            * (1.0
                + 0.13 * (2.0 * t + w[0]).sin()
                + 0.07 * (3.0 * t + w[1] + k * 1.6).sin()
                + 0.03 * (5.0 * t + w[2] - k * 2.0).sin());
        (
            self.x + self.lean.0 * (1.0 - k) + self.wide * edge * t.cos(),
            self.high * (0.5 + 0.5 * (PI * k).cos()),
            self.z + self.lean.1 * (1.0 - k) + self.deep * edge * t.sin(),
        )
    }
}

pub fn draw(p: &mut Press, hour: Hour, seed: u32) {
    let c = inks(hour);
    let (w, h, u) = (p.w, p.h, p.u);
    let r = &mut Rng::new(seed.wrapping_add(500));
    let tall = p.shape() < 1.0;
    let side = if r.chance(0.65) { 1.0 } else { -1.0 };
    let horizon = h * 0.47;
    let room = ((h - horizon) / (400.0 * u)).sqrt();
    let eye = Eye { x: w * 0.5, horizon, high: 430.0 * room, zoom: 1000.0 * u * room };

    // Sky, and two lines of hills too far away to have rows.
    p.paper(c.sky);
    let edge = hills(w, 40.0 * u, |x| h * 0.37 + fbm(x / (320.0 * u), 2.0, seed, 2) * 18.0 * u);
    p.fill(below(&edge, h), c.band);
    let sun = if matches!(hour, Hour::Night | Hour::Day) { p.aloft(r) } else { (w * r.range(0.16, 0.34), h * 0.375) };
    p.fill(circle(sun.0, sun.1, 46.0 * u), c.orb);
    if hour == Hour::Night {
        for q in [(-13.0, -8.0, 9.0), (12.0, 13.0, 7.0), (-4.0, 18.0, 4.5)] {
            p.fill(oval(sun.0 + q.0 * u, sun.1 + q.1 * u, q.2 * u, q.2 * 0.75 * u), c.orb.mix(SLATE, 0.3));
        }
    }
    for i in 0..2 {
        cloud(
            p,
            (w * (0.3 + 0.42 * i as f32 + r.range(-0.12, 0.12)), h * r.range(0.2, 0.33)),
            r.range(140.0, 230.0) * u,
            8.0 * u,
            c.cloud,
            r,
        );
    }
    for (i, ink) in c.far.into_iter().enumerate() {
        let k = i as f32;
        let line = hills(w, 9.0 * u, |x| {
            h * (0.41 + 0.045 * k) + fbm(x / ((230.0 - 60.0 * k) * u), k * 5.0, seed + 3, 4) * (62.0 - 22.0 * k) * u
        });
        p.fill(below(&line, h), ink);
    }

    // Hills in ranks, far to near. The last one is ours: the path, the shed and most of the work are on it.
    let floor = eye.see((0.0, 0.0, 6200.0)).1;
    p.fill(rect(0.0, floor, w, h - floor), c.tea[0][1]);
    p.fill(rect(0.0, eye.see((0.0, 0.0, 2600.0)).1, w, h), c.tea[1][1]);
    for (z, wide, high, tone) in
        [(4900.0, 640.0, 250.0, 0), (3500.0, 600.0, 270.0, 0), (2500.0, 520.0, 260.0, 1), (1750.0, 470.0, 230.0, 1)]
    {
        let half = w * 0.5 * z / eye.zoom + wide * 0.6;
        let mut x = -half + r.range(0.0, wide * 0.8);
        while x < half {
            let hill =
                Hill::new((x, z + r.range(-0.05, 0.05) * z), wide * r.range(0.75, 1.4), high * r.range(0.6, 1.1), r);
            rows(p, &eye, &hill, &c, tone, r);
            for _ in 0..r.int(0, 2) {
                let at = hill.at(r.range(0.1, 0.5), -PI / 2.0 + r.range(-1.2, 1.2));
                tree(p, eye.see(at), r.range(110.0, 150.0) * eye.zoom / at.2, c.tree, r);
            }
            if hour == Hour::Dawn && r.chance(0.7) {
                let q = eye.see(hill.at(0.95, -PI / 2.0 + 0.8));
                p.fill(strip(q.0, q.1 - 4.0 * u, wide * 0.9 * eye.zoom / z, 9.0 * u, r), c.cloud);
            }
            x += hill.wide * r.range(0.9, 1.25);
        }
    }
    let small = Hill::new((-side * r.range(330.0, 420.0) * w / (1330.0 * u), 1130.0), 400.0, 150.0, r);
    rows(p, &eye, &small, &c, 2, r);
    let ours =
        Hill::new((side * r.range(150.0, 260.0) * if tall { 0.3 } else { w / (1330.0 * u) }, 1080.0), 520.0, 265.0, r);
    rows(p, &eye, &ours, &c, 2, r);
    let turn = |t: f32| -PI / 2.0 + side * t;
    let way = [
        (1.05, turn(-0.5)),
        (0.86, turn(-0.1)),
        (0.68, turn(-0.22)),
        (0.55, turn(-0.62)),
        (0.42, turn(-0.7)),
        (0.3, turn(-0.45)),
    ];
    let yard = eye.see(ours.at(0.27, turn(-0.5)));
    let k = 1.3 * u * if tall { 1.25 } else { 1.0 };
    p.fill(oval(yard.0 + 20.0 * k, yard.1 + 1.0 * k, 46.0 * k, 8.0 * k), c.trail);
    p.fill(walk(&eye, &ours, &way, 17.0), c.trail);
    if hour == Hour::Day || hour == Hour::Dawn {
        for _ in 0..4 {
            let at = ours.at(r.range(0.5, 0.85), turn(r.range(0.15, 0.6)));
            picker(p, eye.see(at), 0.95 * u, &c, r);
        }
    }
    let shade = eye.see(ours.at(0.2, turn(-1.1)));
    tree(p, shade, 105.0 * u, c.tree, r);
    shed(p, yard, k, hour, &c, r);
}
/// A path laid on the hill through the given places, drawn as wide as it would look from here.
fn walk(eye: &Eye, hill: &Hill, way: &[P], wide: f32) -> Option<tiny_skia::Path> {
    let at = |s: f32| {
        let i = (s as usize).min(way.len() - 2);
        let (t, q) = (s - i as f32, |j: usize| way[j.min(way.len() - 1)]);
        let (a, b, c, d) = (q(i.saturating_sub(1)), q(i), q(i + 1), q(i + 2));
        let f = |a: f32, b: f32, c: f32, d: f32| {
            0.5 * (2.0 * b
                + (c - a) * t
                + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                + (3.0 * b - a - 3.0 * c + d) * t * t * t)
        };
        (f(a.0, b.0, c.0, d.0), f(a.1, b.1, c.1, d.1))
    };
    let (mut left, mut right) = (vec![], vec![]);
    let n = (way.len() - 1) * 12;
    for i in 0..=n {
        let s = i as f32 * 0.0833;
        let ((k, t), b) = (at(s), at(s + 0.05));
        let (out, round) = (hill.wide * (b.0 - k), hill.wide * k * (b.1 - t));
        let m = wide / 2.0 / out.hypot(round).max(0.01) / hill.wide;
        let (dk, dt) = (-round * m, out * m / k.max(0.1));
        left.push(eye.see(hill.at(k + dk, t + dt)));
        right.push(eye.see(hill.at(k - dk, t - dt)));
    }
    right.reverse();
    left.extend(right);
    poly(&left)
}
/// Someone picking, with the basket hung from her head.
fn picker(p: &mut Press, at: P, k: f32, c: &Inks, r: &mut Rng) {
    let q = |x: f32, y: f32| (at.0 + x * k, at.1 + y * k);
    let cloth = r.pick(&[c.rust, c.tin[0], c.wall[0]]);
    p.fill(poly(&[q(3.0, -13.0), q(8.5, -14.0), q(7.5, -4.0), q(3.5, -4.0)]), c.trail);
    p.fill(poly(&[q(-4.5, 0.0), q(-3.0, -12.0), q(1.5, -15.0), q(4.0, -10.0), q(4.5, 0.0)]), cloth);
    p.fill(poly(&[q(-3.0, -11.5), q(-7.5, -6.5), q(-6.6, -5.4), q(-1.5, -8.6)]), cloth);
    p.fill(circle(at.0 + 0.2 * k, at.1 - 16.6 * k, 2.6 * k), c.tree[1]);
    p.fill(poly(&[q(-2.4, -17.6), q(1.0, -19.8), q(3.6, -16.6), q(2.4, -13.6), q(0.9, -16.6)]), cloth);
}
/// The shed: a lean-to under corrugated tin. One sheet has been changed and one corner has lifted.
fn shed(p: &mut Press, at: P, k: f32, hour: Hour, c: &Inks, r: &mut Rng) {
    let q = |x: f32, y: f32| (at.0 + x * k, at.1 + y * k);
    let lit = matches!(hour, Hour::Dusk | Hour::Night);
    p.fill(poly(&[q(-15.0, -5.0), q(0.0, 1.0), q(0.0, -14.0), q(-15.0, -30.0)]), c.wall[0]);
    p.fill(poly(&[q(0.0, 1.0), q(48.0, -1.0), q(48.0, -17.0), q(0.0, -15.0)]), c.wall[1]);
    for i in 1..4 {
        let x = -3.8 * i as f32;
        p.line(trace(&[q(x, 0.6 + x * 0.4), q(x, -14.0 + x * 1.05)]), c.wall[1], 0.6 * k, false);
    }
    p.fill(poly(&[q(9.0, 0.6), q(9.0, -12.0), q(18.0, -12.4), q(18.0, 0.2)]), if lit { c.lamp } else { c.tree[1] });
    p.fill(poly(&[q(28.0, -5.6), q(28.0, -11.2), q(37.0, -11.6), q(37.0, -6.0)]), if lit { c.lamp } else { c.tree[1] });
    p.line(trace(&[q(32.5, -5.0), q(32.5, -12.0)]), c.wall[1], 0.9 * k, false);
    if lit {
        p.fill(poly(&[q(9.0, 1.6), q(18.0, 1.2), q(24.0, 8.0), q(8.0, 9.0)]), c.lamp.mix(PINE, 0.4));
        p.fill(poly(&[q(11.5, 0.5), q(11.8, -7.0), q(13.6, -9.4), q(15.0, -7.0), q(15.4, 0.4)]), c.wall[1]);
    }
    // Tin: light ink, then a dark rib for each fold.
    let (a, b) = ([(-4.0, -11.5), (53.0, -14.4)], [(-19.5, -31.5), (40.0, -33.5)]);
    let on = |v: [P; 2], t: f32| (v[0].0 + (v[1].0 - v[0].0) * t, v[0].1 + (v[1].1 - v[0].1) * t);
    let sheet = |t0: f32, t1: f32| [on(a, t0), on(a, t1), on(b, t1), on(b, t0)].map(|v| q(v.0, v.1));
    p.fill(poly(&sheet(0.0, 1.0)), c.tin[0]);
    p.fill(poly(&sheet(0.58, 0.74)), c.rust);
    for i in 1..19 {
        let t = i as f32 / 19.0;
        p.line(trace(&[on(a, t), on(b, t)].map(|v| q(v.0, v.1))), c.tin[1], 0.75 * k, false);
    }
    p.fill(poly(&[q(46.0, -14.1), q(53.0, -14.4), q(50.6, -18.0)]), c.tin[1]);
    p.fill(poly(&[q(-4.0, -11.5), q(46.0, -14.0), q(46.0, -12.8), q(-4.0, -10.2)]), c.tin[1]);
    for i in 0..3 {
        let x = [6.0, 25.0, 41.0][i] + r.range(-2.0, 2.0);
        p.fill(oval(at.0 + (x - 9.0) * k, at.1 - 24.0 * k, 2.0 * k, 1.3 * k), c.wall[1]);
    }
    // Two baskets by the wall.
    for x in [22.0, 41.0] {
        p.fill(poly(&[q(x, -5.6), q(x + 6.0, -5.8), q(x + 4.8, 1.0), q(x + 1.2, 1.2)]), c.trail);
        p.fill(oval(at.0 + (x + 3.0) * k, at.1 - 5.7 * k, 3.0 * k, 1.1 * k), c.tea[2][0]);
    }
}

impl Hill {
    fn new((x, z): P, wide: f32, high: f32, r: &mut Rng) -> Hill {
        let lean = (r.range(-0.25, 0.25) * wide, r.range(-0.12, 0.1) * wide);
        Hill {
            x,
            z,
            wide,
            deep: wide * r.range(0.65, 0.85),
            high,
            lean,
            wobble: [r.range(0.0, 6.3), r.range(0.0, 6.3), r.range(0.0, 6.3)],
        }
    }
}
/// The rows of one hill, foot to crest. Each ring hides the back of the one below it.
fn rows(p: &mut Press, eye: &Eye, hill: &Hill, c: &Inks, tone: usize, r: &mut Rng) {
    let ink = c.tea[tone];
    let scale = eye.zoom / hill.z / p.u;
    let row = 21.0 * scale.powf(-0.45);
    let step = row / hill.wide;
    let bushes = (hill.wide * 5.4 / 17.0).round();
    let near = tone == 2;
    let n = if near { bushes as usize * 6 } else { (hill.wide * scale * 0.32) as usize + 30 };
    let away = 0.42f32;
    let mut k = 1.0;
    let mut lights = PathBuilder::new();
    while k > step * 0.4 {
        // Low rings only need the half that faces us.
        let half = if k > 0.5 { PI / 2.0 + 0.45 } else { PI };
        let turn = |i: usize| -PI / 2.0 - half + 2.0 * half * i as f32 / n as f32;
        let ring = |k: f32, lift: f32, dx: f32, bump: f32| -> Vec<P> {
            (0..=n)
                .map(|i| {
                    let t = turn(i);
                    let (x, y, z) = hill.at(k - bump * (t * bushes / 2.0).sin().abs(), t);
                    eye.see((x + dx, y + lift, z))
                })
                .collect()
        };
        let tilt = (hill.high * PI / 2.0 * (PI * k).sin() / hill.wide).atan();
        let rise = row * (0.05 + if near { 0.2 } else { 0.24 } * tilt.sin());
        p.fill(poly(&ring(k, 0.0, 0.0, 0.0)), ink[2]);
        let bush = ring(k - step * 0.1, rise, -row * 0.08, if near { step * 0.2 } else { 0.0 });
        p.fill(poly(&bush), ink[0]);
        // The side that turns away from the light, worked out from the slope at this height.
        let q = (tilt.cos() * c.light - 0.16) / (0.87 * tilt.sin()).max(0.001);
        if q < 1.0 {
            let arc = q.max(-1.0).acos();
            let (a, b) = (away - arc + r.range(-0.09, 0.09), away + arc);
            let mut v: Vec<P> = (0..=n).filter(|i| (a..b).contains(&turn(*i))).map(|i| bush[i]).collect();
            v.push(eye.see(hill.at(0.0, 0.0)));
            p.fill(poly(&v), ink[1]);
            if near {
                // Light caught on top of the bushes, in broken strokes.
                let mut t = -PI + r.range(0.0, 0.2);
                while t < a - 0.12 {
                    let long = r.range(0.03, 0.16) / k.max(0.25);
                    for i in 0..=5 {
                        let (x, y, z) = hill.at(k - step * 0.62, t + long * i as f32 / 5.0);
                        let q = eye.see((x, y + rise, z));
                        if i == 0 {
                            lights.move_to(q.0, q.1)
                        } else {
                            lights.line_to(q.0, q.1)
                        }
                    }
                    t += long + r.range(0.05, 0.4) / k.max(0.25);
                }
            }
        }
        if near {
            p.line(std::mem::take(&mut lights).finish(), c.glint, row * 0.1 * scale * p.u, false);
        }
        k -= step;
    }
}
/// A shade tree: a forked trunk and flat clouds of leaf, each lit from the upper left.
fn tree(p: &mut Press, at: P, s: f32, ink: [Ink; 2], r: &mut Rng) {
    let q = |x: f32, y: f32| (at.0 + x * s, at.1 - y * s);
    let bend = r.range(-0.06, 0.06);
    let fork = (bend, r.range(0.4, 0.5));
    p.fill(poly(&[q(-0.022, 0.0), q(fork.0 - 0.014, fork.1), q(fork.0 + 0.014, fork.1), q(0.024, 0.0)]), ink[1]);
    let mut leaves = vec![];
    for (x, y, wide) in [(-0.2, 0.68, 0.3), (0.22, 0.74, 0.3), (0.02, 0.9, 0.36)] {
        let (x, y) = (fork.0 + x * r.range(0.7, 1.25), y + r.range(-0.05, 0.05));
        p.line(trace(&[q(fork.0, fork.1), q(x * 0.7, (y + fork.1) * 0.52), q(x, y)]), ink[1], s * 0.022, false);
        leaves.push((x, y, wide * r.range(0.8, 1.15)));
    }
    for (x, y, wide) in leaves {
        for (dx, dy, m, ink) in [(0.0, 0.0, 1.0, ink[1]), (-0.02, 0.022, 0.72, ink[0])] {
            let dome = [
                (-0.5, 0.0),
                (-0.42, 0.14),
                (-0.2, 0.26),
                (0.05, 0.3),
                (0.3, 0.2),
                (0.47, 0.06),
                (0.4, -0.05),
                (0.1, -0.03),
                (-0.2, -0.07),
            ];
            let v: Vec<P> = dome
                .iter()
                .map(|d| {
                    q(
                        x + dx + (d.0 + r.range(-0.04, 0.04)) * wide * m,
                        y + dy + (d.1 + r.range(-0.03, 0.03)) * wide * m,
                    )
                })
                .collect();
            p.fill(curve(&v, true), ink);
        }
    }
}
#[cfg(any())]
fn old() {
    let mut clumps = vec![];
    for i in 0..6 {
        let t = i as f32 / 5.0;
        let wide = s * (0.19 - 0.11 * t) * r.range(0.8, 1.2);
        clumps.push((at.0 + bend * 0.6 + r.range(-0.09, 0.09) * s, at.1 - s * (0.42 + 0.52 * t), wide));
    }
    for (dx, dy, k, ink) in [(0.03, 0.02, 1.0, ink[1]), (-0.035, -0.03, 0.68, ink[0])] {
        for q in &clumps {
            let v: Vec<P> = (0..7)
                .map(|i| {
                    let a = i as f32 / 7.0 * 2.0 * PI;
                    (
                        q.0 + dx * s + a.cos() * q.2 * k * r.range(0.8, 1.2),
                        q.1 + dy * s + a.sin() * q.2 * 0.62 * k * r.range(0.8, 1.2),
                    )
                })
                .collect();
            p.fill(curve(&v, true), ink);
        }
    }
}
