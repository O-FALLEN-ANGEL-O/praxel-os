//! Houses stacked up a hill beside the water, a quay with a light at its end, a few small boats.
use crate::{kit::*, Hour};
use tiny_skia::{Path, PathBuilder, PixmapPaint, Transform};

struct Inks {
    sky: [Ink; 3], // high, low, and the strip above the sea
    disc: Ink,
    far: [Ink; 2],
    hill: Ink,
    walls: [Ink; 4],
    roofs: [Ink; 2],
    trim: [Ink; 3],
    skin: Ink,
    dark: Ink,
    pale: Ink,
    stone: Ink,
    water: Ink,
    cool: Ink, // a shade is any ink with some of this in it
    lamp: Ink,
    lit: f32, // how many windows have a lamp behind them
}
fn inks(hour: Hour) -> Inks {
    let [pitch, ink, paper, chalk, straw, marigold, brick] =
        [0x11181C, 0x1D2529, 0xF1E8D6, 0xFBF6EA, 0xE8CF9A, 0xE3A136, 0xC24A32].map(Ink::hex);
    let [clay, blush, pine, sea, sky, slate, steel] =
        [0xD9855B, 0xEBB99A, 0x2C5648, 0x23607E, 0x8DB9C6, 0x4C5B63, 0x93A1A3].map(Ink::hex);
    let dim = |a: Ink, t: f32| pitch.mix(a, t);
    let i = hour as usize; // in every row: dawn, day, dusk, night
    Inks {
        sky: [
            [sky.mix(paper, 0.62), sky.mix(chalk, 0.35), clay.mix(blush, 0.66), dim(sea, 0.24)][i],
            [paper.mix(sky, 0.12), sky.mix(chalk, 0.55), blush.mix(straw, 0.35), dim(sea, 0.34)][i],
            [blush.mix(paper, 0.35), chalk, straw, dim(sea, 0.46)][i],
        ],
        disc: [chalk, chalk, brick, straw][i],
        far: [
            [steel.mix(blush, 0.55), sky.mix(sea, 0.18), clay.mix(sea, 0.3), dim(sea, 0.28)][i],
            [steel.mix(blush, 0.2), sky.mix(sea, 0.42), clay.mix(sea, 0.55), dim(sea, 0.18)][i],
        ],
        hill: [slate.mix(steel, 0.2), pine, sea.mix(ink, 0.65), dim(sea, 0.1)][i],
        walls: match hour {
            Hour::Dawn => [paper, blush, paper.mix(steel, 0.4), clay.mix(blush, 0.45)],
            Hour::Day => [chalk, straw, straw.mix(brick, 0.32), chalk.mix(sky, 0.4)],
            Hour::Dusk => [blush, straw, clay, blush.mix(sea, 0.35)],
            Hour::Night => [dim(slate, 0.7), dim(sea, 0.55), dim(slate, 0.5), dim(brick, 0.3)],
        },
        roofs: [
            [clay.mix(slate, 0.2), brick, brick, dim(brick, 0.42)][i],
            [slate.mix(clay, 0.45), brick.mix(straw, 0.25), brick.mix(ink, 0.35), dim(slate, 0.32)][i],
        ],
        trim: [
            [sea, sea, sea, dim(sea, 0.4)][i],
            [slate, pine, ink.mix(sea, 0.5), pitch][i],
            [clay, brick, brick, dim(brick, 0.6)][i],
        ],
        skin: [clay.mix(blush, 0.5), clay.mix(blush, 0.4), clay, dim(clay, 0.5)][i],
        dark: [slate.mix(ink, 0.5), ink.mix(sea, 0.2), ink, pitch][i],
        pale: [chalk, chalk, straw, slate.mix(straw, 0.25)][i],
        stone: [steel.mix(paper, 0.25), straw.mix(sea, 0.25), clay.mix(ink, 0.45), dim(slate, 0.45)][i],
        water: [steel.mix(sky, 0.5), sea.mix(sky, 0.35), sea.mix(ink, 0.25), dim(sea, 0.2)][i],
        cool: [slate, sea, ink.mix(sea, 0.5), pitch][i],
        lamp: [straw, straw, marigold, marigold][i],
        lit: [0.05, 0.0, 0.16, 0.36][i],
    }
}

/// A corner to draw from: `a` units along and `b` units up, `k` pixels to the unit.
#[derive(Clone, Copy)]
struct From {
    x: f32,
    y: f32,
    k: f32,
    lean: f32,
    way: f32, // -1 turns it round
}
fn from(x: f32, y: f32, k: f32) -> From {
    From { x, y, k, lean: 0.0, way: 1.0 }
}
impl From {
    fn at(&self, a: f32, b: f32) -> P {
        (self.x + (a * self.way + self.lean * b) * self.k, self.y - b * self.k)
    }
    fn all(&self, v: &[P]) -> Vec<P> {
        v.iter().map(|q| self.at(q.0, q.1)).collect()
    }
    fn shape(&self, v: &[P]) -> Option<Path> {
        poly(&self.all(v))
    }
    fn quad(&self, a: f32, b: f32, c: f32, d: f32) -> Option<Path> {
        self.shape(&[(a, b), (c, b), (c, d), (a, d)])
    }
    fn arch(&self, a: f32, b: f32, c: f32, d: f32) -> Option<Path> {
        let m = (c - a) / 2.0;
        let round = (0..=8)
            .map(|i| (i as f32 / 8.0 * std::f32::consts::PI).sin_cos())
            .map(|(s, c)| (a + m - c * m, d - m + s * m));
        self.shape(&[(c, b), (a, b)].into_iter().chain(round).collect::<Vec<_>>())
    }
    fn disc(&self, a: f32, b: f32, r: f32) -> Option<Path> {
        circle(self.at(a, b).0, self.at(a, b).1, r * self.k)
    }
    /// Separate strokes, each from one point to another.
    fn strokes(&self, v: &[(P, P)]) -> Option<Path> {
        let mut b = PathBuilder::new();
        for (s, e) in v.iter().map(|(s, e)| (self.at(s.0, s.1), self.at(e.0, e.1))) {
            b.move_to(s.0, s.1);
            b.line_to(e.0, e.1);
        }
        b.finish()
    }
}
/// A sliver of light on the water, pointed at both ends.
fn sliver(x: f32, y: f32, long: f32, thick: f32) -> Option<Path> {
    from(x, y, 1.0).shape(&[
        (-long * 0.5, 0.0),
        (-long * 0.2, thick * 0.5),
        (long * 0.24, thick * 0.4),
        (long * 0.5, 0.0),
        (long * 0.15, -thick * 0.5),
        (-long * 0.3, -thick * 0.4),
    ])
}

struct Plot {
    wide: f32,
    floors: i32,
    roof: i32,
    row: i32,
    extra: i32, // what this house has and its neighbours have not
}
fn house(p: &mut Press, g: &Inks, r: &mut Rng, o: From, s: Plot, wall: Ink, lamps: &mut Vec<P>) {
    let (k, wd, ht, side, rise) = (o.k, s.wide, s.floors as f32 * 28.0 + 8.0, 13.0, r.range(15.0, 21.0));
    let roof = g.roofs[r.int(0, 1) as usize].mix(g.sky[1], s.row as f32 * 0.07);
    let (shade, roof_shade) = (wall.mix(g.cool, 0.48), roof.mix(g.cool, 0.5));
    let chimney = |p: &mut Press, a: f32, b: f32| {
        p.fill(o.quad(a, b, a + 7.0, ht + rise + 8.0), wall);
        p.fill(o.quad(a + 4.0, b, a + 7.0, ht + rise + 8.0), shade);
        p.fill(o.quad(a - 1.0, ht + rise + 8.0, a + 8.0, ht + rise + 10.5), roof_shade);
    };
    p.fill(o.shape(&[(wd, 0.0), (wd + side, 4.0), (wd + side, ht + 4.0), (wd, ht)]), shade);
    let mut face = vec![(0.0, 0.0), (0.0, ht), (wd, ht), (wd, 0.0)];
    let mut slope: Vec<P> = vec![];
    match s.roof {
        // The ridge runs along the street, and sags a little.
        0 => {
            p.fill(o.shape(&[(wd, ht - 1.0), (wd + side, ht + 3.0), (wd + side * 0.5, ht + rise)]), shade);
            slope = vec![
                (-3.0, ht - 2.0),
                (3.0, ht + rise),
                (wd * 0.55, ht + rise - 1.6),
                (wd + side * 0.5, ht + rise),
                (wd + 2.5, ht - 2.0),
            ];
        }
        // The gable looks at the water.
        1 => {
            let top = ht + rise * 1.4;
            chimney(p, wd * 0.72, ht);
            p.fill(
                o.shape(&[
                    (wd / 2.0, top + 2.0),
                    (wd / 2.0 + side, top + 5.0),
                    (wd + side + 3.0, ht),
                    (wd + 3.0, ht - 4.0),
                ]),
                roof_shade,
            );
            face.insert(2, (wd / 2.0, top));
        }
        // Hipped, the right end in shade.
        2 => {
            p.fill(o.shape(&[(wd * 0.7, ht + rise), (wd + 2.0, ht - 2.0), (wd + side + 2.0, ht + 2.0)]), roof_shade);
            slope = vec![(-3.0, ht - 2.0), (wd * 0.28, ht + rise), (wd * 0.72, ht + rise), (wd + 3.0, ht - 2.0)];
        }
        _ => {}
    }
    p.fill(poly(&cut(&o.all(&face), 0.7 * k, r)), wall);
    if let [low, high, .., high2, low2] = slope[..] {
        p.fill(o.quad(0.0, ht - 6.0, wd, ht), shade);
        p.fill(poly(&cut(&o.all(&slope), 0.8 * k, r)), roof);
        // Rows of round tiles, some of them worn away.
        let n = (wd / 5.5) as i32;
        let mut v = vec![];
        for t in (1..n).map(|i| i as f32 / n as f32) {
            let on = |b: f32| {
                (
                    (low.0 + t * (low2.0 - low.0)) * (1.0 - b) + (high.0 + t * (high2.0 - high.0)) * b,
                    ht - 2.0 + b * (rise + 2.0),
                )
            };
            v.push((on(r.range(-0.2, 0.3).max(0.0)), on(r.range(0.6, 1.1).min(0.92))));
        }
        p.line(o.strokes(&v), roof.mix(g.cool, 0.26), 1.2 * k, false);
        if r.chance(0.75) {
            chimney(p, r.range(0.25, 0.7) * wd, ht + 5.0);
        }
    } else if s.roof == 1 {
        p.line(
            trace(&o.all(&[(-3.0, ht - 3.0), (wd / 2.0, ht + rise * 1.4 + 1.0), (wd + 3.0, ht - 3.0)])),
            roof,
            3.6 * k,
            false,
        );
        p.fill(o.arch(wd / 2.0 - 3.0, ht, wd / 2.0 + 3.0, ht + 9.0), g.dark);
    } else {
        p.fill(o.quad(-1.5, ht - 1.0, wd + 1.5, ht + 3.0), g.pale);
        p.fill(o.quad(0.0, ht - 4.0, wd, ht - 1.0), shade);
    }
    // The next house up the street throws its shadow here.
    if s.extra % 3 == 1 {
        p.fill(o.shape(&[(0.0, 0.0), (0.0, ht * 0.8), (wd * 0.22, ht * 0.62), (wd * 0.22, 0.0)]), shade);
    }
    let cols = (wd / 22.0).round().max(1.0) as i32;
    let (trim, style) = (g.trim[r.int(0, 2) as usize], r.int(0, 2));
    for (f, c) in (0..s.floors).flat_map(|f| (0..cols).map(move |c| (f, c))) {
        let (a, b) = (wd * (c as f32 + 0.5) / cols as f32 - 4.5 + r.range(-0.8, 0.8), f as f32 * 28.0 + 12.0);
        let on = r.chance(g.lit);
        let glass = if on { g.lamp } else { g.dark };
        if f == 0 && s.row == 0 && (c == 0 || s.extra == 4) {
            if s.extra != 4 {
                p.fill(o.arch(a - 3.5, 0.0, a + 12.5, 25.0), g.pale);
                p.fill(o.arch(a - 1.5, 0.0, a + 10.5, 23.0), if on { g.lamp } else { trim });
            }
            continue;
        }
        if r.chance(0.08) {
            continue;
        }
        if on && s.row < 2 {
            lamps.push(o.at(a + 4.0, b + 6.0));
        }
        if style == 1 {
            p.fill(o.quad(a - 1.8, b - 1.8, a + 10.8, b + 15.8), g.pale);
            p.fill(o.quad(a, b, a + 9.0, b + 14.0), glass);
            p.line(
                o.strokes(&[((a + 4.5, b), (a + 4.5, b + 14.0)), ((a, b + 9.0), (a + 9.0, b + 9.0))]),
                g.pale,
                0.9 * k,
                false,
            );
        } else {
            p.fill(if style == 2 { o.arch(a, b, a + 9.0, b + 16.0) } else { o.quad(a, b, a + 9.0, b + 14.0) }, glass);
            let shut = if !on && r.chance(0.2) { 4.6 } else { 0.0 };
            p.fill(o.quad(a - 5.4 + shut, b - 0.5, a - 0.8 + shut, b + 14.5), trim);
            p.fill(o.quad(a + 9.8 - shut, b - 0.5, a + 14.4 - shut, b + 14.5), trim);
        }
        p.fill(o.quad(a - 2.0, b - 3.2, a + 11.0, b - 1.2), g.pale);
        if f == 1 && c == cols / 2 && s.row < 2 && s.extra == 2 {
            // A balcony, with a rug out to air.
            p.fill(o.quad(a - 9.0, b - 6.0, a + 18.0, b - 3.0), g.pale);
            p.fill(o.quad(a - 7.0, b - 9.0, a + 18.0, b - 6.0), shade);
            let v: Vec<_> = (0..9)
                .map(|i| a - 8.0 + i as f32 * 3.1)
                .map(|q| ((q, b - 3.0), (q, b + 5.0)))
                .chain([((a - 9.0, b + 5.0), (a + 18.0, b + 5.0))])
                .collect();
            p.line(o.strokes(&v), g.dark, k, false);
            p.fill(o.quad(a - 6.0, b - 5.0, a + 1.0, b + 5.8), g.trim[2]);
        }
    }
    match s.extra {
        // Plaster gone at the corner, bricks showing.
        3 => {
            let a = wd - 14.0;
            p.fill(
                poly(&cut(
                    &o.all(&[(a, 0.0), (a + 2.0, 12.0), (a + 7.0, 14.0), (a + 9.0, 22.0), (wd, 25.0), (wd, 0.0)]),
                    k,
                    r,
                )),
                wall.mix(g.roofs[0], 0.5),
            );
            let v: Vec<_> = (0..5)
                .map(|i| (a + 2.0 + (i / 2) as f32 * 3.0, 4.0 + i as f32 * 4.0, (i % 2) as f32 * 3.0 + 3.0))
                .flat_map(|(a, b, i)| [((a, b), (wd, b)), ((a + i, b), (a + i, b - 4.0))])
                .collect();
            p.line(o.strokes(&v), wall, 0.9 * k, false);
        }
        // A shop with its awning out.
        4 if s.row == 0 => {
            p.fill(o.quad(5.0, 0.0, wd - 5.0, 22.0), g.dark);
            p.fill(o.quad(5.0, 0.0, wd - 5.0, 7.0), trim);
            let (n, d) = (7, (wd - 4.0) / 7.0);
            for (i, a) in (0..n).map(|i| (i, 2.0 + i as f32 * d)) {
                p.fill(
                    o.shape(&[(a, 28.0), (a + d, 28.0), (a + d - 1.5, 17.0), (a - 1.5, 17.0)]),
                    if i % 2 == 0 { g.trim[2] } else { g.pale },
                );
            }
        }
        // Washing.
        5 => {
            p.line(trace(&o.all(&[(0.0, 39.0), (wd * 0.5, 37.0), (wd, 39.5)])), g.dark, 0.8 * k, false);
            for i in 0..4 {
                let (a, low) = (4.0 + i as f32 * (wd - 9.0) / 4.0, r.range(24.0, 31.0));
                p.fill(
                    poly(&cut(&o.all(&[(a, 38.0), (a + 7.0, 37.6), (a + 7.0, low), (a, low)]), 0.5 * k, r)),
                    [g.pale, g.trim[2], g.pale, g.trim[0]][i],
                );
            }
        }
        _ => {}
    }
}
/// The bell tower, the one thing taller than the washing.
fn tower(p: &mut Press, g: &Inks, o: From) {
    let (wall, shade, roof) = (g.walls[0], g.walls[0].mix(g.cool, 0.5), g.roofs[0]);
    p.fill(o.shape(&[(24.0, 0.0), (35.0, 3.0), (35.0, 173.0), (24.0, 170.0)]), shade);
    p.fill(o.shape(&[(0.0, 0.0), (0.6, 170.0), (24.0, 170.0), (24.0, 0.0)]), wall);
    for b in [128.0, 168.0] {
        p.fill(o.quad(-2.0, b, 26.0, b + 4.0), g.pale);
        p.fill(o.shape(&[(26.0, b), (37.0, b + 3.0), (37.0, b + 7.0), (26.0, b + 4.0)]), shade);
        p.fill(o.quad(0.6, b - 3.0, 24.0, b), shade);
    }
    p.fill(o.arch(6.5, 137.0, 17.5, 160.0), g.dark);
    p.fill(o.shape(&[(8.6, 143.0), (10.3, 152.0), (13.7, 152.0), (15.4, 143.0)]), g.lamp);
    p.fill(o.disc(12.0, 114.0, 8.0), g.dark);
    p.fill(o.disc(12.0, 114.0, 6.6), g.pale);
    p.line(trace(&o.all(&[(12.0, 119.0), (12.0, 114.0), (15.4, 112.0)])), g.dark, 1.3 * o.k, false);
    p.fill(o.shape(&[(-2.0, 172.0), (12.0, 204.0), (26.0, 172.0)]), roof);
    p.fill(o.shape(&[(26.0, 172.0), (12.0, 204.0), (37.0, 175.0)]), roof.mix(g.cool, 0.5));
    p.line(trace(&o.all(&[(12.0, 202.0), (12.0, 216.0), (17.0, 213.5), (12.0, 211.0)])), g.dark, 1.2 * o.k, false);
}
fn person(p: &mut Press, g: &Inks, o: From, coat: Ink) {
    p.line(o.strokes(&[((-1.8, 0.0), (-1.4, 11.0)), ((2.0, 0.0), (1.4, 11.0))]), g.dark, 2.6 * o.k, false);
    p.fill(o.shape(&[(-4.6, 9.0), (-3.4, 20.0), (3.4, 20.0), (4.8, 9.0)]), coat);
    p.fill(o.disc(0.4, 22.4, 2.7), g.skin);
    p.fill(o.shape(&[(-4.4, 23.6), (-2.2, 24.4), (-1.8, 27.0), (2.0, 27.0), (2.4, 24.4), (4.8, 23.6)]), g.dark);
}
/// A small wooden boat about a hundred units long, afloat at the corner it is given.
fn boat(p: &mut Press, g: &Inks, o: From, kind: usize, hull: Ink) {
    let k = o.k;
    p.fill(
        o.shape(&[
            (-52.0, 31.0),
            (-30.0, 25.0),
            (0.0, 21.5),
            (30.0, 22.0),
            (47.0, 25.0),
            (30.0, 13.0),
            (0.0, 11.0),
            (-34.0, 16.0),
        ]),
        g.dark,
    );
    for a in [-12.0, 20.0] {
        p.fill(o.shape(&[(a, 13.0), (a + 6.0, 13.0), (a + 7.0, 20.5), (a + 1.0, 20.5)]), hull.mix(g.pale, 0.55));
    }
    match kind {
        // A fishing boat with a wheelhouse.
        1 => {
            p.line(o.strokes(&[((-14.0, 12.0), (-14.0, 84.0))]), g.dark, 2.2 * k, false);
            p.line(
                o.strokes(&[
                    ((-14.0, 82.0), (-50.0, 29.0)),
                    ((-14.0, 82.0), (46.0, 24.0)),
                    ((-14.0, 34.0), (9.0, 58.0)),
                ]),
                g.dark,
                0.9 * k,
                false,
            );
            p.fill(o.quad(6.0, 14.0, 36.0, 44.0), g.pale);
            let right = if o.way > 0.0 { 27.0 } else { 6.0 };
            p.fill(o.quad(right, 14.0, right + 9.0, 44.0), g.pale.mix(g.cool, 0.45));
            p.fill(o.shape(&[(3.0, 44.0), (39.0, 44.0), (38.0, 48.5), (4.0, 48.5)]), g.trim[2]);
            for a in [10.0, 18.5] {
                p.fill(o.quad(a, 28.0, a + 6.0, 38.0), if g.lit > 0.1 { g.lamp } else { g.dark });
            }
        }
        // Coming home under sail.
        2 => {
            let edge = [(-6.0, 124.0), (8.0, 96.0), (24.0, 62.0), (44.0, 32.0)];
            p.line(o.strokes(&[((-8.0, 12.0), (-8.0, 128.0))]), g.dark, 1.8 * k, false);
            p.fill(o.shape(&[&edge[..], &[(18.0, 27.0), (-6.0, 28.0)]].concat()), g.pale);
            p.fill(
                o.shape(&[&edge[..], &[(31.0, 29.5), (14.0, 58.0), (1.0, 92.0)]].concat()),
                g.pale.mix(g.cool, 0.35),
            );
            p.fill(o.shape(&[(-11.0, 112.0), (-48.0, 33.0), (-28.0, 33.0), (-12.0, 30.0)]), g.trim[2]);
        }
        // Somebody with a rod, in no hurry.
        3 => {
            p.line(
                curve(&o.all(&[(10.0, 28.0), (-22.0, 58.0), (-52.0, 78.0), (-72.0, 80.0)]), false),
                g.dark,
                1.3 * k,
                false,
            );
            p.line(o.strokes(&[((-72.0, 80.0), (-73.0, 0.0))]), g.dark, 0.6 * k, false);
            person(p, g, From { x: o.at(16.0, 0.0).0, y: o.y - 9.0 * k, k: k * 1.5, ..o }, g.trim[2]);
            p.line(o.strokes(&[((15.0, 37.0), (6.0, 32.0))]), g.trim[2], 4.0 * k, false);
        }
        _ => {}
    }
    let sheer = [(-54.0, 33.0), (-36.0, 20.0), (-14.0, 14.0), (8.0, 12.5), (28.0, 15.0), (48.0, 25.0)];
    p.fill(o.shape(&[&sheer[..], &[(46.0, 10.0), (42.0, 0.0), (-36.0, 0.0), (-47.0, 13.0)]].concat()), hull);
    let right = if o.way > 0.0 {
        vec![(14.0, 13.0), (28.0, 15.0), (48.0, 25.0), (46.0, 10.0), (42.0, 0.0), (24.0, 0.0)]
    } else {
        vec![(-54.0, 33.0), (-36.0, 20.0), (-24.0, 16.5), (-20.0, 0.0), (-36.0, 0.0), (-47.0, 13.0)]
    };
    p.fill(o.shape(&right), hull.mix(g.cool, 0.5));
    p.fill(
        o.shape(
            &sheer.into_iter().chain(sheer.into_iter().rev().map(|q| (q.0 * 0.985, q.1 - 4.0))).collect::<Vec<_>>(),
        ),
        g.pale,
    );
    p.fill(o.shape(&[(43.0, 2.6), (-38.2, 2.6), (-36.0, 0.0), (42.0, 0.0)]), g.dark);
}

/// Lay a cut-out on the page with its corner at (ox, oy) and print it upside down on the water below `line`, in strips.
fn float(p: &mut Press, l: &Press, ox: i32, oy: i32, line: f32, seed: u32) {
    p.map.draw_pixmap(ox, oy, l.map.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    let (w, h, u, lw, lh) = (p.w as i32, p.h as i32, p.u, l.w as i32, l.h as i32);
    let (src, dst) = (l.map.data(), p.map.data_mut());
    // Near the wall the strips are thin and whole; further down they thicken, break up and slide about.
    let strip = |n: f32| 62.0 * ((n / 10.0).exp() - 1.0);
    for n in (0..30).map(|n| n as f32) {
        let (a, b) = (strip(n), strip(n + 1.0));
        let (mid, slide) = ((a + b) / 2.0, noise2(n * 7.31, 0.5, seed) * (2.0 + a * 0.08) * u);
        let (y0, deep) = (line + a * u, (b - a) * u);
        if y0 >= h as f32 || line - mid * u < oy as f32 {
            break;
        }
        for x in ox.max(0)..(ox + lw).min(w) {
            let (sx, t) = (x - ox + slide as i32, x as f32 / (90.0 * u));
            if sx < 0 || sx >= lw {
                continue;
            }
            let top = y0 + noise2(t, n * 3.7, seed) * deep * 0.09;
            let end = top
                + deep
                    * (0.84 - (a / 420.0).min(0.3)
                        + 0.75 * (a / 80.0).min(1.0) * noise2(t * 1.6, n * 5.1 + 40.0, seed))
                    .min(0.92);
            for y in (top.floor() as i32).max(line.ceil() as i32)..=(end.ceil() as i32).min(h - 1) {
                let k = (y as f32 + 1.0 - top).min(end - y as f32).clamp(0.0, 1.0) * 0.66;
                let sy = (line - (mid + ((y as f32 - line) / u - mid) * 0.3) * u) as i32 - oy;
                if k <= 0.0 || sy < 0 || sy >= lh {
                    continue;
                }
                let (from, to) = (((sy * lw + sx) * 4) as usize, ((y * w + x) * 4) as usize);
                let keep = 1.0 - src[from + 3] as f32 / 255.0 * k;
                for i in 0..3 {
                    dst[to + i] = (dst[to + i] as f32 * keep + src[from + i] as f32 * k).round() as u8;
                }
            }
        }
    }
}

pub fn draw(p: &mut Press, hour: Hour, seed: u32) {
    let (g, mut r) = (inks(hour), Rng::new(seed ^ 0x4A12));
    let (w, h, u) = (p.w, p.h, p.u);
    let (tall, night) = (p.shape() < 0.8, hour == Hour::Night);
    let line = h * if tall { 0.77 } else { 0.8 };
    let sea = line - 52.0 * u;
    // Where the village begins.
    let edge = (w - r.range(570.0, 720.0) * u).max(w * r.range(0.14, 0.19));
    p.paper(g.sky[0]);
    let mut band = |y: f32, c: Ink| {
        let top: Vec<P> =
            (-1..14).map(|i| (i as f32 / 12.0 * w + r.range(-20.0, 20.0) * u, y + r.range(-5.0, 5.0) * u)).collect();
        p.fill(below(&top, h), c);
    };
    band(sea - 165.0 * u, g.sky[1]);
    band(sea - 57.0 * u, g.sky[2]);
    let sun = if night { p.aloft(&mut r) } else { (edge * r.range(0.25, 0.75), sea - r.range(16.0, 62.0) * u) };
    p.fill(circle(sun.0, sun.1, 32.0 * u), g.disc);
    // Long flat clouds, each cut with a few strokes of the knife. At night one of them crosses the moon.
    for i in 0..3 {
        let (long, x, y) = (
            r.range(150.0, 330.0) * u,
            w * r.range(0.05, 0.75),
            sea - (220.0 + i as f32 * if tall { 210.0 } else { 62.0 } + r.range(0.0, 40.0)) * u,
        );
        let (x, y) = if night && i == 0 { (sun.0 - long * 0.3, sun.1 + 13.0 * u) } else { (x, y) };
        let high = [0.0, 0.35, 0.8, 0.7, 1.0, 0.75, 0.3, 0.0].map(|b| b * long * r.range(0.04, 0.055));
        let mut v: Vec<P> = high.into_iter().enumerate().map(|(i, b)| (x + i as f32 / 7.0 * long, y - b)).collect();
        v.extend([0.8, 0.45, 0.2].map(|t| (x + t * long, y + long * 0.012)));
        p.fill(poly(&v), g.sky[1]);
    }
    // Two headlands across the bay, the near one with a lighthouse.
    for (i, (up, x0)) in [(44.0, 0.45), (26.0, 0.1)].into_iter().enumerate() {
        let (s, end) = (r.int(1, 9999) as u32, edge * r.range(x0, x0 + 0.25));
        let top = hills(w, 14.0 * u, |x| {
            sea - ((x - end) / (90.0 * u)).clamp(0.0, 1.0).sqrt()
                * up
                * u
                * (1.0 + 0.45 * fbm(x / (120.0 * u), 2.0, s, 3))
        });
        p.fill(below(&top, sea + 2.0 * u), g.far[i]);
        if i == 1 {
            let o = from(end + 16.0 * u, sea - 8.0 * u, u);
            p.fill(
                o.shape(&[(-3.0, 0.0), (-2.0, 22.0), (2.0, 22.0), (3.0, 0.0)]),
                g.pale.mix(g.far[1], if night { 0.4 } else { 0.0 }),
            );
            p.fill(o.quad(-2.2, 22.0, 2.2, 27.0), if night { g.lamp } else { g.trim[2] });
        }
    }
    p.fill(rect(0.0, sea, w, h - sea), g.water);
    p.fill(rect(0.0, sea, w, 9.0 * u), g.water.mix(g.sky[2], 0.3));
    for i in (0..16).map(|i| i as f32) {
        let (x, y) = (sun.0 + r.range(-14.0, 14.0) * u, sea + (4.0 + i * i * 0.9 + r.range(0.0, 6.0)) * u);
        p.fill(sliver(x, y, r.range(20.0, 70.0) * u, (1.6 + i * 0.2) * u), g.disc.mix(g.water, 0.25));
    }

    // Everything on land goes on its own sheet, so the water can have it upside down.
    let Some(mut l) = Press::new(w as u32, h as u32) else { return };
    let (climb, step, s) = (0.42, 58.0, r.int(1, 9999) as u32);
    let ridge = |x: f32| {
        let d = ((x - edge) / u + 50.0).max(0.0);
        line - (d * 0.45
            + 56.0 * (d / 46.0).min(1.0)
            + d.min(100.0) * 0.24 * fbm(x / (110.0 * u), 0.0, s, 2)
            + d.min(40.0) * 0.28 * noise2(x / (13.0 * u), 0.0, s).abs())
            * u
    };
    let top: Vec<P> = hills(w, 5.0 * u, ridge).into_iter().filter(|q| q.0 > edge - 56.0 * u).collect();
    l.fill(below(&top, line), g.hill);
    for _ in 0..7 {
        let q = r.pick(&top[top.len() / 3..]);
        let o = from(q.0, q.1 + 8.0 * u, u * r.range(0.8, 1.2));
        l.line(o.strokes(&[((0.0, 0.0), (2.0, 34.0))]), g.hill, 3.0 * u, false);
        l.fill(
            curve(
                &o.all(&[
                    (-22.0, 34.0),
                    (-14.0, 42.0),
                    (2.0, 46.0),
                    (18.0, 43.0),
                    (25.0, 35.0),
                    (10.0, 31.0),
                    (-10.0, 32.0),
                ]),
                true,
            ),
            g.hill,
        );
    }
    let mut lamps = vec![];
    let rows = ((((w - edge) / u * climb) / step) as i32 + 1).min(4);
    let (leaning, bells, shift) = (r.int(1, 3), r.range(0.3, 0.66), r.int(0, 41));
    for row in (0..rows).rev() {
        let (k, mut x, mut last, mut n) =
            (u * (1.36 - row as f32 * 0.09), edge + (row as f32 * step / climb + r.range(-8.0, 14.0)) * u, 9, 0);
        while x < w {
            let (wide, mut c) = (r.range(36.0, 58.0), r.int(0, 3));
            if c == last {
                c = (c + 1) % 4;
            }
            last = c;
            let bent = row == 0 && n == leaning;
            let y = line - (30.0 + row as f32 * (step + (x - edge) / u * 0.01)) * u;
            let o = From { lean: if bent { r.pick(&[-0.08, 0.08]) } else { r.range(-0.01, 0.01) }, ..from(x, y, k) };
            let s = Plot {
                wide,
                floors: if row == 0 { r.int(2, 3) } else { 3 },
                roof: [1, 0, 2, 0, 1, 3, 0][((n + shift + row * 2) % 7) as usize],
                row,
                extra: (n + shift + row) % 6,
            };
            house(&mut l, &g, &mut r, o, s, g.walls[c as usize].mix(g.sky[1], row as f32 * 0.08), &mut lamps);
            if bent {
                l.line(
                    o.strokes(&[((wide * 0.82, 62.0), (wide * 0.82 + o.lean.signum() * 25.0, 0.0))]),
                    g.hill,
                    3.0 * k,
                    false,
                );
            }
            x += (wide + r.pick(&[0.0, 1.0, 2.0, 14.0])) * k;
            n += 1;
        }
        if row == 2 {
            tower(&mut l, &g, from(edge + (w - edge) * bells, line - 110.0 * u, 1.3 * u));
        }
    }
    // The quay: stone blocks, old tyres for the boats, its own small light, and somebody about.
    let o = from((edge - 90.0 * u).max(18.0 * u), line, u);
    let wide = (w - o.x) / u + 9.0;
    let joint = g.stone.mix(g.cool, 0.35);
    l.fill(o.shape(&[(0.0, 0.0), (3.0, 28.0), (wide, 28.0), (wide, 0.0)]), g.stone);
    l.fill(o.quad(-1.0, 25.0, wide, 31.5), g.stone.mix(g.pale, 0.6));
    let mut v = vec![];
    for _ in 0..(wide / 12.0) as i32 {
        let (a, b, long) = (r.range(6.0, wide), r.int(1, 3) as f32 * 7.0, r.range(9.0, 22.0));
        v.extend([((a, b), (a + long, b)), ((a, b), (a, b - 6.5))]);
    }
    l.line(o.strokes(&v), joint, 1.2 * u, false);
    for a in [150.0, 186.0, 218.0, 251.0] {
        l.fill(o.disc(a, 13.0, 7.0), g.dark);
        l.fill(o.disc(a, 13.0, 3.0), joint);
    }
    l.fill(o.shape(&[(10.0, 31.0), (13.0, 68.0), (27.0, 68.0), (30.0, 31.0)]), g.pale);
    l.fill(o.shape(&[(21.0, 31.0), (21.0, 68.0), (27.0, 68.0), (30.0, 31.0)]), g.pale.mix(g.cool, 0.45));
    l.fill(o.quad(10.0, 68.0, 30.0, 71.0), g.dark);
    l.fill(o.quad(14.0, 71.0, 26.0, 80.0), if g.lit > 0.1 { g.lamp } else { g.trim[2] });
    l.fill(o.shape(&[(11.0, 80.0), (20.0, 88.0), (29.0, 80.0)]), g.dark);
    for (i, a) in [64.0, r.range(180.0, 230.0), r.range(270.0, 400.0)].into_iter().enumerate() {
        person(
            &mut l,
            &g,
            From { way: r.pick(&[-1.0, 1.0]), ..from(o.at(a, 0.0).0, line - 30.0 * u, 1.15 * u) },
            g.trim[(i + 2) % 3],
        );
    }
    float(p, &l, 0, 0, line, seed);
    if night {
        lamps.push(o.at(20.0, 75.0));
        for (x, y) in lamps {
            let d = (line - y) / u;
            for i in 0..5 {
                p.fill(
                    sliver(
                        x + r.range(-4.0, 4.0) * u,
                        line + (d * 0.4 + i as f32 * d * 0.16) * u,
                        r.range(8.0, 20.0) * u,
                        2.4 * u,
                    ),
                    g.lamp,
                );
            }
        }
    }
    let (moored, second) =
        ((edge + r.range(90.0, 180.0) * u, 28.0, 1.1), (edge + r.range(330.0, 440.0) * u, 44.0, 0.8));
    let (sail, angler) = if tall {
        ((w * r.range(0.74, 0.86), 118.0, 1.0), (w * r.range(0.28, 0.4), 176.0, 1.5))
    } else {
        ((edge * r.range(0.5, 0.78), -28.0, 0.62), (edge * r.range(0.4, 0.78), 88.0, 1.5))
    };
    let spots = [sail, moored, second, angler];
    for (kind, (x, y, k)) in [2, 1, 0, 3].into_iter().zip(spots.map(|s| (s.0, line + s.1 * u, s.2 * u))) {
        let Some(mut l) = Press::new((160.0 * k) as u32 + 8, (140.0 * k) as u32 + 8) else { continue };
        boat(
            &mut l,
            &g,
            From { way: r.pick(&[1.0, -1.0]), ..from(80.0 * k, 139.0 * k, k) },
            kind,
            g.trim[[2, 1, 0, 0][kind]],
        );
        float(p, &l, (x - 80.0 * k) as i32, (y - 139.0 * k) as i32, y, seed + kind as u32);
    }
}
