//! The roofs of an old quarter, seen from another roof, on a good day for kites.
use crate::{kit::*, Hour};
use tiny_skia::{Path, PathBuilder};

struct Inks {
    sky: Ink,
    low: Ink,
    disc: Ink,
    far: Ink,
    walls: [Ink; 5],
    cool: Ink, // a shade is any ink with some of this in it
    floor: Ink,
    dark: Ink,
    pale: Ink,
    tank: Ink,
    cloth: [Ink; 4],
    skin: Ink,
    lamp: Ink,
    lit: f32,
}
fn inks(hour: Hour) -> Inks {
    let [pitch, ink, paper, chalk, straw, marigold, brick] =
        [0x11181C, 0x1D2529, 0xF1E8D6, 0xFBF6EA, 0xE8CF9A, 0xE3A136, 0xC24A32].map(Ink::hex);
    let [clay, blush, pine, sea, sky, ice, slate, steel, umber] =
        [0xD9855B, 0xEBB99A, 0x2C5648, 0x23607E, 0x8DB9C6, 0xCFE0DE, 0x4C5B63, 0x93A1A3, 0x5A3A2E].map(Ink::hex);
    let dim = |a: Ink, t: f32| pitch.mix(a, t);
    let i = hour as usize; // in every row: dawn, day, dusk, night
    Inks {
        sky: [blush.mix(paper, 0.4), ice, marigold.mix(straw, 0.45), dim(sea, 0.2)][i],
        low: [paper.mix(blush, 0.15), ice.mix(paper, 0.6), straw, dim(sea, 0.33)][i],
        disc: [chalk, chalk, brick, straw][i],
        far: [steel.mix(blush, 0.5), steel.mix(ice, 0.4), clay.mix(straw, 0.3), dim(sea, 0.14)][i],
        walls: match hour {
            Hour::Dawn => [paper, blush, steel.mix(paper, 0.45), clay.mix(blush, 0.5), sky.mix(paper, 0.3)],
            Hour::Day => [chalk, blush, sky, straw, clay.mix(blush, 0.4)],
            Hour::Dusk => {
                [clay, blush.mix(clay, 0.4), brick.mix(umber, 0.25), straw.mix(clay, 0.35), clay.mix(umber, 0.35)]
            }
            Hour::Night => [dim(slate, 0.62), dim(sea, 0.5), dim(slate, 0.42), dim(umber, 0.62), dim(sea, 0.36)],
        },
        cool: [slate, slate.mix(sea, 0.5), umber.mix(ink, 0.3), pitch][i],
        floor: [paper.mix(steel, 0.25), paper.mix(steel, 0.12), clay.mix(straw, 0.5), dim(slate, 0.34)][i],
        dark: [slate.mix(ink, 0.55), ink, umber.mix(ink, 0.65), pitch][i],
        pale: [chalk, chalk, straw, slate.mix(straw, 0.22)][i],
        tank: [slate.mix(ink, 0.4), ink.mix(slate, 0.2), umber.mix(ink, 0.7), dim(ink, 0.6)][i],
        cloth: [
            [clay, chalk, sea, marigold.mix(blush, 0.3)],
            [brick, chalk, sea, marigold],
            [brick, straw, pine, marigold],
            [dim(brick, 0.7), slate.mix(straw, 0.3), dim(sea, 0.7), dim(marigold, 0.6)],
        ][i],
        skin: [clay.mix(umber, 0.4), clay.mix(umber, 0.45), umber.mix(clay, 0.3), dim(clay, 0.4)][i],
        lamp: [straw, straw, straw, marigold][i],
        lit: [0.04, 0.0, 0.14, 0.34][i],
    }
}
/// Separate strokes, each from one point to another.
fn strokes(v: &[(P, P)]) -> Option<Path> {
    let mut b = PathBuilder::new();
    for (s, e) in v {
        b.move_to(s.0, s.1);
        b.line_to(e.0, e.1);
    }
    b.finish()
}
/// A line that hangs between two points.
fn hang(a: P, b: P, sag: f32) -> Vec<P> {
    (0..=16)
        .map(|i| i as f32 / 16.0)
        .map(|t| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t + sag * 4.0 * t * (1.0 - t)))
        .collect()
}
/// A block with its front's top left corner at (x, y), `w` across and `t` tall, going back by `d`.
fn block(p: &mut Press, r: &mut Rng, (x, y): P, w: f32, t: f32, d: P, inks: [Ink; 3]) {
    let v = cut(
        &[
            (x, y),
            (x + w, y),
            (x + w + d.0, y - d.1),
            (x + d.0, y - d.1),
            (x, y + t),
            (x + w, y + t),
            (x + w + d.0, y - d.1 + t),
        ],
        0.5 * p.u,
        r,
    );
    p.fill(poly(&[v[1], v[2], v[6], v[5]]), inks[1]);
    p.fill(poly(&v[..4]), inks[2]);
    p.fill(poly(&[v[0], v[1], v[5], v[4]]), inks[0]);
}
fn tank(p: &mut Press, g: &Inks, x: f32, y: f32, k: f32) {
    let (rx, ry, t) = (13.0 * k, 4.0 * k, 27.0 * k);
    let edge = g.tank.mix(g.pale, 0.28);
    p.fill(oval(x, y, rx, ry), g.tank);
    p.fill(rect(x - rx, y - t, rx * 2.0, t), g.tank);
    p.fill(
        poly(&[
            (x - rx * 0.8, y + ry * 0.4),
            (x - rx * 0.8, y - t),
            (x - rx * 0.5, y - t),
            (x - rx * 0.5, y + ry * 0.7),
        ]),
        edge,
    );
    for i in 1..4 {
        let b = y - t * i as f32 / 4.0;
        p.line(curve(&[(x - rx, b), (x, b + ry), (x + rx, b)], false), edge, 0.9 * k, false);
    }
    p.fill(oval(x, y - t, rx, ry), edge);
    p.fill(rect(x - 5.0 * k, y - t - 4.0 * k, 10.0 * k, 4.0 * k), g.tank);
    p.fill(oval(x, y - t - 4.0 * k, 5.0 * k, 1.8 * k), g.tank.mix(g.pale, 0.4));
}
fn antenna(p: &mut Press, g: &Inks, x: f32, y: f32, k: f32, way: f32) {
    let at = |a: f32, b: f32| (x + a * way * k, y - b * k);
    p.line(trace(&[at(0.0, 0.0), at(0.6, 46.0)]), g.dark, 1.5 * k, false);
    let mut v = vec![(at(-14.0, 38.0), at(16.0, 43.0))];
    v.extend(
        (0..7).map(|i| i as f32).map(|i| (at(-13.0 + i * 4.6, 43.6 - i * 0.2), at(-12.0 + i * 4.6, 33.0 + i * 1.6))),
    );
    p.line(strokes(&v), g.dark, 1.1 * k, false);
}
/// A cloth on the line: a towel, a shirt, a pair of trousers or a sari folded long.
fn cloth(p: &mut Press, g: &Inks, r: &mut Rng, (x, y): P, k: f32, kind: i32) -> f32 {
    let at = |a: f32, b: f32| (x + a * k, y + b * k);
    let c = r.pick(&g.cloth);
    let (v, wide): (Vec<P>, f32) = match kind {
        0 => (vec![(0.0, 0.0), (12.0, 0.0), (12.6, 18.0), (0.5, 17.0)], 12.0),
        1 => (
            vec![
                (3.0, 0.0),
                (6.0, 1.6),
                (9.0, 0.0),
                (12.0, 0.4),
                (16.0, 8.0),
                (13.0, 10.0),
                (11.4, 7.0),
                (11.6, 19.0),
                (1.0, 19.6),
                (1.0, 7.0),
                (-1.0, 10.0),
                (-4.0, 8.0),
                (0.0, 0.4),
            ],
            15.0,
        ),
        2 => (vec![(0.0, 0.0), (10.0, 0.0), (11.4, 23.0), (7.0, 23.4), (5.2, 6.0), (4.0, 23.0), (-0.6, 22.6)], 11.0),
        _ => (vec![(0.0, 0.0), (26.0, 0.0), (26.8, 29.0), (18.0, 27.4), (9.0, 30.0), (0.4, 28.0)], 26.0),
    };
    let v: Vec<P> = v.into_iter().map(|q| at(q.0, q.1)).collect();
    p.fill(poly(&v), c);
    if kind == 0 || kind == 3 {
        let low = if kind == 0 { 14.0 } else { 24.0 };
        p.line(
            trace(&[at(0.3, low), at(wide + 0.3, low + 0.6)]),
            if c == g.pale || c == g.cloth[1] { g.cloth[0] } else { g.pale },
            2.0 * k,
            false,
        );
    }
    p.fill(poly(&[at(wide * 0.7, 0.4), at(wide * 0.84, 0.4), at(wide * 0.8, 13.0)]), c.mix(g.cool, 0.3));
    (wide + 3.0) * k
}
fn person(p: &mut Press, g: &Inks, x: f32, y: f32, k: f32, way: f32, coat: Ink, up: bool) -> P {
    let at = |a: f32, b: f32| (x + a * way * k, y - b * k);
    p.line(strokes(&[(at(-3.0, 0.0), at(-1.0, 12.0)), (at(3.4, 0.0), at(1.0, 12.0))]), g.dark, 2.8 * k, false);
    p.fill(poly(&[at(-4.0, 9.0), at(-3.6, 20.0), at(3.6, 20.4), at(4.2, 9.0)]), coat);
    let hand = if up { at(9.0, 27.0) } else { at(9.0, 15.0) };
    p.line(trace(&[at(2.4, 19.0), if up { at(6.4, 21.0) } else { at(6.0, 13.5) }, hand]), g.skin, 1.9 * k, true);
    p.line(trace(&[at(-2.4, 19.0), at(3.0, 15.5), at(7.6, 18.0)]), coat.mix(g.cool, 0.35), 2.1 * k, true);
    p.fill(circle(at(0.8, 24.0).0, at(0.8, 24.0).1, 2.9 * k), g.skin);
    p.fill(
        poly(&[
            at(-2.6, 23.0),
            at(-2.4, 26.4),
            at(0.4, 27.6),
            at(3.4, 26.4),
            at(2.0, 25.2),
            at(-0.4, 25.0),
            at(-1.4, 22.0),
        ]),
        g.dark,
    );
    hand
}
/// A paper kite: two sticks, two colours and a stub of a tail.
fn kite(p: &mut Press, g: &Inks, (x, y): P, k: f32, tilt: f32, a: Ink, b: Ink) {
    let (s, c) = tilt.sin_cos();
    let at = |q: P| (x + (q.0 * c - q.1 * s) * k, y + (q.0 * s + q.1 * c) * k);
    let all = |v: &[P]| v.iter().map(|q| at(*q)).collect::<Vec<_>>();
    p.fill(poly(&all(&[(-4.0, 22.0), (0.0, 17.0), (4.0, 22.0), (0.0, 24.0)])), b);
    p.fill(poly(&all(&[(0.0, -20.0), (-10.0, -11.0), (-22.0, -1.0), (0.0, 20.0)])), a);
    p.fill(poly(&all(&[(0.0, -20.0), (10.0, -11.0), (22.0, -1.0), (0.0, 20.0)])), b);
    p.line(trace(&all(&[(0.0, -20.0), (0.0, 20.0)])), g.dark, 0.9 * k, false);
    p.line(
        curve(&all(&[(-22.0, -1.0), (-11.0, -8.0), (0.0, -10.0), (11.0, -8.0), (22.0, -1.0)]), false),
        g.dark,
        0.8 * k,
        false,
    );
}
fn palm(p: &mut Press, c: Ink, x: f32, y: f32, k: f32, lean: f32) {
    let top = (x + lean * k, y - 62.0 * k);
    p.line(curve(&[(x, y), (x + lean * 0.2 * k, y - 34.0 * k), top], false), c, 2.6 * k, false);
    for i in 0..9 {
        let a = (i as f32 / 8.0 * 220.0 - 200.0).to_radians();
        let (s, d) = a.sin_cos();
        let tip = (top.0 + d * 21.0 * k, top.1 + (s * 13.0 + 9.0) * k);
        let mid = (top.0 + d * 12.0 * k, top.1 + s * 13.0 * k);
        p.fill(curve(&[top, mid, tip, (mid.0 - d * 2.0 * k, mid.1 + 4.0 * k)], true), c);
    }
}
/// What stands on the horizon: a temple tower, a mosque with its two minarets, some palms.
fn skyline(p: &mut Press, g: &Inks, r: &mut Rng, y: f32) {
    let (w, u, c, lit) = (p.w, p.u, g.far, g.far.mix(g.low, 0.35));
    let mut x = -10.0 * u;
    while x < w {
        let (wd, t) = (r.range(24.0, 70.0) * u, r.range(4.0, 20.0) * u);
        p.fill(rect(x, y - t, wd + u, t + 40.0 * u), c);
        if r.chance(0.3) {
            p.fill(rect(x + wd * 0.3, y - t - 7.0 * u, 8.0 * u, 8.0 * u), c);
        }
        x += wd;
    }
    let (left, k) = (r.chance(0.5), 1.05 * u);
    let (tx, mx) =
        if left { (r.range(0.1, 0.28), r.range(0.5, 0.64)) } else { (r.range(0.46, 0.62), r.range(0.12, 0.28)) };
    let at = |x: f32, v: &[P]| v.iter().map(|q| (x + q.0 * k, y - q.1 * k)).collect::<Vec<_>>();
    let x = tx * w;
    p.fill(poly(&at(x, &[(-58.0, 0.0), (-58.0, 24.0), (-50.0, 26.0), (-34.0, 42.0), (-18.0, 26.0), (-14.0, 0.0)])), c);
    p.fill(
        curve(
            &at(
                x,
                &[
                    (-19.0, -6.0),
                    (-18.5, 24.0),
                    (-15.0, 50.0),
                    (-8.0, 70.0),
                    (-4.0, 78.0),
                    (4.0, 78.0),
                    (8.0, 70.0),
                    (15.0, 50.0),
                    (18.5, 24.0),
                    (19.0, -6.0),
                ],
            ),
            true,
        ),
        c,
    );
    p.line(
        strokes(&[
            (at(x, &[(-10.0, 6.0)])[0], at(x, &[(-3.4, 72.0)])[0]),
            (at(x, &[(-2.0, 6.0)])[0], at(x, &[(-0.6, 74.0)])[0]),
        ]),
        lit,
        1.6 * k,
        false,
    );
    p.fill(oval(x, y - 80.0 * k, 7.0 * k, 2.8 * k), c);
    p.fill(poly(&at(x, &[(-2.6, 82.0), (-3.0, 86.0), (0.0, 95.0), (3.0, 86.0), (2.6, 82.0)])), c);
    p.line(trace(&at(x, &[(4.0, 78.0), (9.0, 104.0)])), c, 1.0 * k, false);
    p.fill(poly(&at(x, &[(8.6, 104.0), (-4.0, 100.0), (7.6, 96.0)])), g.cloth[0].mix(g.far, 0.3));
    let x = mx * w;
    p.fill(poly(&at(x, &[(-34.0, 0.0), (-34.0, 30.0), (34.0, 30.0), (34.0, 0.0)])), c);
    p.fill(
        curve(
            &at(
                x,
                &[
                    (-17.0, 28.0),
                    (-21.0, 40.0),
                    (-15.0, 54.0),
                    (-4.0, 63.0),
                    (0.0, 72.0),
                    (4.0, 63.0),
                    (15.0, 54.0),
                    (21.0, 40.0),
                    (17.0, 28.0),
                ],
            ),
            true,
        ),
        c,
    );
    p.line(curve(&at(x, &[(-11.0, 32.0), (-14.0, 41.0), (-10.0, 51.0)]), false), lit, 1.6 * k, false);
    for a in [-44.0, 44.0] {
        p.fill(poly(&at(x, &[(a - 3.4, 0.0), (a - 2.4, 74.0), (a + 2.4, 74.0), (a + 3.4, 0.0)])), c);
        p.fill(poly(&at(x, &[(a - 5.0, 52.0), (a - 5.0, 55.0), (a + 5.0, 55.0), (a + 5.0, 52.0)])), c);
        p.fill(
            curve(&at(x, &[(a - 3.0, 74.0), (a - 4.0, 79.0), (a, 88.0), (a + 4.0, 79.0), (a + 3.0, 74.0)]), true),
            c,
        );
    }
    for _ in 0..5 {
        palm(p, c, r.range(0.0, 1.0) * w, y, u * r.range(0.6, 0.95), r.range(-9.0, 9.0));
    }
}

/// One house top with its parapet, seen from a little above.
#[derive(Clone, Copy)]
struct Roof {
    x: f32,
    y: f32,
    w: f32,
    k: f32,
}
impl Roof {
    fn back(&self) -> P {
        (30.0 * self.k, 17.0 * self.k)
    }
    /// A place on the floor: `a` along the front, `b` towards the back, both from 0 to 1.
    fn on(&self, a: f32, b: f32) -> P {
        let (d, t) = (self.back(), 4.0 * self.k);
        (self.x + t + a * (self.w - 2.0 * t) + b * d.0, self.y - b * d.1 + 2.0 * self.k)
    }
    fn draw(&self, p: &mut Press, g: &Inks, r: &mut Rng, wall: Ink, plain: bool) {
        let (Roof { x, y, w, k }, d, t) = (*self, self.back(), 2.6 * self.k);
        let shade = wall.mix(g.cool, 0.46);
        block(p, r, (x, y), w, p.h - y, d, [wall, shade, wall.mix(g.pale, 0.55)]);
        // Inside the parapet: the floor, the lit back wall, the left wall and the shadow it throws.
        let (s, ph) = (d.0 / d.1, 6.0 * k);
        let (a, b) = ((x + t + 1.0 * k, y - 1.2 * k), (x + w - t + 1.0 * k, y - 1.2 * k));
        let up = d.1 - 2.6 * k;
        let (c, e) = ((b.0 + up * s, b.1 - up), (a.0 + up * s, a.1 - up));
        p.fill(poly(&[a, b, c, e]), g.floor.mix(wall, 0.15));
        p.fill(poly(&[e, c, (c.0, c.1 + ph), (e.0, e.1 + ph)]), wall);
        let foot = (a.0 + ph * s, a.1);
        p.fill(
            poly(&[foot, (e.0, e.1 + ph), (e.0 + 9.0 * k, e.1 + ph), (foot.0 + 9.0 * k, foot.1)]),
            g.floor.mix(g.cool, 0.35),
        );
        p.fill(poly(&[a, e, (e.0, e.1 + ph), foot]), shade);
        if plain {
            return;
        }
        // Windows under their little slabs, a drain pipe, somebody's unfinished pillar.
        p.fill(rect(x, y + 5.0 * k, w, 2.0 * k), shade);
        let n = (w / (34.0 * k)).round().max(1.0) as i32;
        for (row, i) in (0..4).flat_map(|row| (0..n).map(move |i| (row, i))) {
            let (a, b) = (x + (i as f32 + 0.5) * w / n as f32 - 5.0 * k, y + (17.0 + row as f32 * 34.0) * k);
            if r.chance(0.18) {
                continue;
            }
            let glass = if r.chance(g.lit) { g.lamp } else { g.dark };
            p.fill(rect(a, b, 10.0 * k, 15.0 * k), glass);
            p.fill(rect(a - 3.0 * k, b - 3.4 * k, 16.0 * k, 2.4 * k), g.pale);
            p.fill(rect(a - 1.0 * k, b - 1.0 * k, 13.0 * k, 2.2 * k), shade);
            if r.chance(0.5) {
                p.fill(rect(a, b, 4.2 * k, 15.0 * k), g.cloth[if (i + row) % 2 == 0 { 2 } else { 0 }].mix(wall, 0.25));
            }
        }
    }
}

pub fn draw(p: &mut Press, hour: Hour, seed: u32) {
    let (g, mut r) = (inks(hour), Rng::new(seed ^ 0x70F5));
    let (w, h, u) = (p.w, p.h, p.u);
    let (tall, night) = (p.shape() < 0.8, hour == Hour::Night);
    let ground = h * if tall { 0.66 } else { 0.68 };
    p.paper(g.sky);
    let mut edge = |y: f32| -> Vec<P> {
        (-1..14).map(|i| (i as f32 / 12.0 * w + r.range(-20.0, 20.0) * u, y + r.range(-5.0, 5.0) * u)).collect()
    };
    let top = edge(ground - 118.0 * u);
    p.fill(below(&top, h), g.low);
    let sun = if night { p.aloft(&mut r) } else { (w * r.range(0.2, 0.42), ground - r.range(70.0, 130.0) * u) };
    p.fill(circle(sun.0, sun.1, 34.0 * u), g.disc);
    if night {
        p.fill(circle(sun.0 + 14.0 * u, sun.1 - 7.0 * u, 30.0 * u), g.sky);
    }
    skyline(p, &g, &mut r, ground);

    // Kites in the quiet sky; most of their strings end behind some other roof.
    let many = if tall { 4 } else { 5 };
    let mut mine = (w * 0.3, h * 0.2);
    for i in 0..many {
        let x = w * (0.08 + (i as f32 + r.range(0.1, 0.9)) / many as f32 * 0.86);
        let q = (x, h * r.range(0.12, 0.44));
        let k = u * [1.3, 0.5, 0.75, 0.4, 0.6][i % 5];
        let (a, b) = (i % 4, (i + 1 + i / 2) % 4);
        if i == 0 {
            mine = q;
            continue;
        }
        let end = (x + r.range(-0.2, 0.2) * w, ground + 30.0 * u);
        p.line(curve(&hang(q, end, 50.0 * u), false), g.far.mix(g.sky, 0.25), 0.8 * u, false);
        kite(p, &g, q, k, r.range(-0.5, 0.5), g.cloth[a], g.cloth[b]);
    }

    let (mut y, mut k, mut hand) = (ground + 2.0 * u, 0.36, (w * 0.7, h * 0.8));
    let mut n = 0;
    while y < h - 30.0 * u {
        let next = y + 66.0 * k * u;
        let last = next >= h - 30.0 * u;
        let s = k * u;
        let haze = (0.55 - n as f32 * 0.17).max(0.0);
        let mut x = -r.range(0.0, 70.0) * s;
        while x < w {
            let wd = r.range(90.0, 190.0) * s;
            let q = Roof { x, y: y + r.range(-20.0, 16.0) * s, w: wd, k: s };
            let wall = r.clone().pick(&g.walls).mix(g.low, haze);
            q.draw(p, &g, &mut r, wall, n < 2);
            r.unit();
            let (a, b) = q.on(r.range(0.1, 0.3), 0.6);
            match r.int(0, 5) {
                0 | 1 => tank(p, &g, a, b, s),
                2 => antenna(p, &g, a, b, s, 1.0),
                3 | 4 => {
                    let c = r.pick(&g.walls).mix(g.low, haze);
                    block(
                        p,
                        &mut r,
                        (a, b - 36.0 * s),
                        34.0 * s,
                        36.0 * s,
                        (15.0 * s, 8.5 * s),
                        [c, c.mix(g.cool, 0.46), c.mix(g.pale, 0.55)],
                    );
                    p.fill(
                        rect(a + 9.0 * s, b - 25.0 * s, 12.0 * s, 25.0 * s),
                        if r.chance(g.lit) { g.lamp } else { g.dark },
                    );
                    if r.chance(0.6) {
                        tank(p, &g, a + 24.0 * s, b - 40.0 * s, s * 0.8);
                    }
                }
                _ => {}
            }
            x += wd + r.pick(&[0.0, 0.0, 10.0]) * s;
        }
        if last {
            hand = person(p, &g, w * 0.66, y - 4.0 * s, s, -1.0, g.cloth[0], true);
        }
        y = next;
        k = (k * 1.4).min(1.7);
        n += 1;
    }
    p.line(curve(&hang(mine, hand, 70.0 * u), false), g.dark, 0.9 * u, false);
    kite(p, &g, mine, 1.3 * u, 0.3, g.cloth[0], g.cloth[1]);
    let _ = cloth;
}
