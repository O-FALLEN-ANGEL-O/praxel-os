//! Ridge hut: mountains cut from a light ink and a dark one, pines on the near slope, one lamp.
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

/// Pairs are the side in the light, then the side in the shade.
struct Inks {
    sky: Ink,
    band: Ink,
    orb: Ink,
    far: [Ink; 2],
    mid: [Ink; 2],
    snow: [Ink; 2],
    /// Three spurs, far to near.
    woods: [[Ink; 2]; 3],
    slope: [Ink; 2],
    pine: [Ink; 2],
    wall: [Ink; 2],
    roof: Ink,
    pane: Ink,
    smoke: Ink,
    trail: Ink,
    stone: Ink,
}
/// Seven inks an hour. Every other colour is two of them printed over each other.
fn inks(hour: Hour) -> Inks {
    match hour {
        Hour::Dawn => Inks {
            sky: BLUSH.mix(CHALK, 0.4),
            band: CHALK,
            orb: CHALK,
            far: [BLUSH.mix(CHALK, 0.1), SEA.mix(BLUSH, 0.62)],
            mid: [BRICK.mix(BLUSH, 0.72), SEA.mix(CHALK, 0.28)],
            snow: [CHALK, SEA.mix(CHALK, 0.62)],
            woods: [
                [SEA.mix(CHALK, 0.42), SEA.mix(CHALK, 0.22)],
                [SEA.mix(PINE, 0.2), SEA.mix(PINE, 0.6)],
                [PINE.mix(SEA, 0.25), PINE.mix(INK, 0.25)],
            ],
            slope: [PINE.mix(MARIGOLD, 0.24), PINE],
            pine: [PINE.mix(MARIGOLD, 0.3), PINE.mix(INK, 0.75)],
            wall: [BLUSH, BRICK.mix(INK, 0.6)],
            roof: BRICK,
            pane: MARIGOLD,
            smoke: CHALK.mix(BLUSH, 0.24),
            trail: MARIGOLD.mix(CHALK, 0.55),
            stone: BLUSH.mix(CHALK, 0.4),
        },
        Hour::Day => Inks {
            sky: SKY.mix(CHALK, 0.6),
            band: CHALK,
            orb: CHALK,
            far: [SKY.mix(CHALK, 0.4), SKY.mix(CHALK, 0.12)],
            mid: [SKY.mix(CHALK, 0.22), SEA.mix(SKY, 0.45)],
            snow: [CHALK, SKY.mix(CHALK, 0.2)],
            woods: [
                [SKY.mix(SEA, 0.3), SKY.mix(SEA, 0.6)],
                [SEA.mix(PINE, 0.3), SEA.mix(PINE, 0.7)],
                [PINE.mix(MOSS, 0.35), PINE],
            ],
            slope: [MOSS.mix(CHALK, 0.4), MOSS],
            pine: [PINE.mix(MOSS, 0.5), PINE.mix(INK, 0.75)],
            wall: [CHALK, BRICK.mix(INK, 0.6)],
            roof: BRICK,
            pane: INK,
            smoke: CHALK,
            trail: MOSS.mix(CHALK, 0.8),
            stone: CHALK,
        },
        Hour::Dusk => Inks {
            sky: BRICK.mix(BLUSH, 0.8),
            band: STRAW,
            orb: STRAW,
            far: [BRICK.mix(BLUSH, 0.55), BRICK.mix(SEA, 0.25).mix(BLUSH, 0.35)],
            mid: [BRICK.mix(BLUSH, 0.3), SEA.mix(BRICK, 0.2)],
            snow: [BLUSH, SEA.mix(BLUSH, 0.34)],
            woods: [
                [SEA.mix(BLUSH, 0.2), SEA.mix(INK, 0.1)],
                [SEA.mix(INK, 0.28), SEA.mix(INK, 0.55)],
                [PINE.mix(INK, 0.3), PINE.mix(INK, 0.65)],
            ],
            slope: [PINE.mix(INK, 0.35), INK],
            pine: [PINE.mix(STRAW, 0.2), INK],
            wall: [BRICK.mix(BLUSH, 0.55), BRICK.mix(INK, 0.62)],
            roof: BRICK.mix(INK, 0.35),
            pane: MARIGOLD,
            smoke: BLUSH,
            trail: BRICK.mix(INK, 0.42),
            stone: BRICK.mix(BLUSH, 0.55),
        },
        Hour::Night => Inks {
            sky: PITCH.mix(SEA, 0.34),
            band: PITCH.mix(SEA, 0.34),
            orb: PAPER,
            far: [PITCH.mix(SEA, 0.55), PITCH.mix(SEA, 0.24)],
            mid: [SLATE.mix(SEA, 0.4), PITCH.mix(SEA, 0.16)],
            snow: [SLATE.mix(PAPER, 0.3), SLATE.mix(PITCH, 0.4)],
            woods: [
                [PITCH.mix(SEA, 0.42), PITCH.mix(SEA, 0.22)],
                [PITCH.mix(PINE, 0.42), PITCH.mix(PINE, 0.2)],
                [PITCH.mix(PINE, 0.3), PITCH.mix(PINE, 0.1)],
            ],
            slope: [PITCH.mix(PINE, 0.6), PITCH],
            pine: [PITCH.mix(PINE, 0.95), PITCH],
            wall: [SLATE.mix(PAPER, 0.16), PITCH.mix(SLATE, 0.3)],
            roof: PITCH.mix(BRICK, 0.36),
            pane: MARIGOLD,
            smoke: SLATE,
            trail: PINE.mix(PITCH, 0.12),
            stone: SLATE,
        },
    }
}

pub fn draw(p: &mut Press, hour: Hour, seed: u32) {
    let c = inks(hour);
    let (w, h, u) = (p.w, p.h, p.u);
    let r = &mut Rng::new(seed);
    let tall = p.shape() < 1.0;
    let right = r.chance(0.7);
    let flip = move |x: f32| if right { x } else { w - x };
    let hero = (flip(w * r.range(0.32, 0.42)), h * if tall { 0.4 } else { 0.3 });
    let foot = h * 0.74;
    p.paper(c.sky);
    sky(p, hour, &c, hero, r);

    // The far range is one long saw blade. Then the mountain itself.
    let mut saw = vec![(-80.0 * u, h * 0.58)];
    while saw.last().unwrap().0 < w + 60.0 * u {
        let (x, up) = (saw.last().unwrap().0, saw.len() % 2 == 1);
        saw.push((x + r.range(45.0, 95.0) * u, h * if up { r.range(0.44, 0.53) } else { r.range(0.55, 0.6) }));
    }
    massif(p, &saw, foot, c.far, None, r);
    mist(p, hour, h * 0.545, &c, r);
    let (sx, sy) = (r.range(290.0, 360.0) * u, h * 0.3);
    let lean = if r.chance(0.5) { 1.0 } else { -1.0 };
    let mut keys: Vec<P> = [
        (-2.5, 1.1),
        (-1.7, 0.72),
        (-1.38, 0.86),
        (-0.74, 0.36),
        (-0.55, 0.47),
        (0.0, 0.0),
        (0.3, 0.34),
        (0.52, 0.25),
        (0.95, 0.68),
        (1.3, 0.52),
        (1.75, 0.88),
        (2.2, 0.7),
        (2.9, 1.1),
    ]
    .iter()
    .map(|k: &P| {
        (
            hero.0 + lean * sx * (k.0 + r.range(-0.08, 0.08)),
            hero.1 + sy * (k.1 + if k.1 > 0.0 { r.range(-0.06, 0.06) } else { 0.0 }),
        )
    })
    .collect();
    keys.sort_by(|a, b| a.0.total_cmp(&b.0));
    massif(p, &keys, foot, c.mid, Some(c.snow), r);

    // Wooded spurs come down from the two sides in turn and hide each other's feet.
    let away = flip(0.0) < w * 0.5;
    for (i, (y0, y1, size)) in [(0.6, 0.73, 7.0), (0.62, 0.79, 11.0), (0.72, 0.92, 16.0)].into_iter().enumerate() {
        let from_left = (i % 2 == 0) == away;
        let crest = hills(w, 9.0 * u, |x| {
            let t = if from_left { x / w } else { 1.0 - x / w };
            h * (y0 + (y1 - y0) * (t * 1.25).clamp(0.0, 1.3)) + fbm(x / (170.0 * u), i as f32 * 7.0, seed, 3) * 34.0 * u
        });
        mist(p, hour, h * [0.6, 0.67, 0.755][i], &c, r);
        spur(p, &crest, from_left, c.woods[i], size * u, r);
    }

    // The near slope, with a level place for the hut.
    let hut = (flip(w * if tall { r.range(0.46, 0.58) } else { r.range(0.6, 0.7) }), h * r.range(0.775, 0.8));
    let ground = |x: f32| {
        let d = (flip(x) - flip(hut.0)) / w;
        let run = if d > 0.0 { -0.42 * d * d / (d + 0.12) } else { 0.62 * d * d / (0.13 - d) };
        hut.1 - 5.0 * u + h * run + fbm(x / (110.0 * u), 3.0, seed, 3) * 9.0 * u * (d.abs() * 9.0).min(1.0)
    };
    let top = hills(w, 6.0 * u, ground);
    p.fill(below(&top, h), c.slope[0]);
    // Pines stand in clumps: a shelter belt behind the hut, two groups down the slope.
    let mut trees: Vec<(P, f32)> = vec![];
    let up = if right { 1.0 } else { -1.0 };
    for (at, n, wide, back) in
        [(44.0, 5, 42.0, -20.0), (150.0, 4, 45.0, 0.0), (-140.0, 3, 30.0, 8.0), (-280.0, 5, 60.0, 8.0)]
    {
        for _ in 0..n {
            let x = hut.0 + (up * (at + r.range(-wide, wide)) + if back < 0.0 { 24.0 } else { 0.0 }) * u;
            let y =
                if back < 0.0 { hut.1 + r.range(-16.0, -7.0) * u } else { ground(x) + (back + r.range(0.0, 20.0)) * u };
            trees.push(((x, y), r.range(80.0, 135.0) * u));
        }
    }
    trees.sort_by(|a, b| a.0 .1.total_cmp(&b.0 .1));
    let k = if tall { 1.8 } else { 1.5 } * u;
    p.clip(below(&top, h));
    path(p, hut, up, k, &c, r);
    p.fill(
        poly(
            &[(0.0, 0.0), (46.0, -3.0), (84.0, -4.0), (70.0, 6.0), (16.0, 7.0)]
                .map(|v| (hut.0 + v.0 * k, hut.1 + v.1 * k)),
        ),
        c.slope[1],
    );
    for (q, s) in &trees {
        shadow(p, *q, *s, c.slope[1]);
    }
    p.unclip();
    meadow(p, hut, up, &top, &c, r);
    let behind = trees.iter().filter(|t| t.0 .1 < hut.1).count();
    for (i, (q, s)) in trees.iter().enumerate() {
        if i == behind {
            house(p, hut, k, hour, &c, r);
        }
        pine(p, *q, *s, c.pine, r);
    }
    if behind == trees.len() {
        house(p, hut, k, hour, &c, r);
    }
    for (x, s) in [(1.0, 400.0), (0.9, 270.0), (1.05, 330.0)] {
        pine(p, (flip(w * x), h * 1.05), s * u, c.pine, r);
    }
}

fn sky(p: &mut Press, hour: Hour, c: &Inks, hero: P, r: &mut Rng) {
    let (w, h, u) = (p.w, p.h, p.u);
    let low = h * 0.44;
    if hour != Hour::Night {
        let edge = hills(w, 40.0 * u, |x| low + fbm(x / (300.0 * u), 1.0, 5, 2) * 16.0 * u);
        p.fill(below(&edge, h), c.band);
    }
    match hour {
        Hour::Night => {
            for _ in 0..22 {
                let (x, y, s) = (r.range(0.0, w), h * r.range(0.02, 0.42), r.range(1.1, 2.5) * u);
                let star = [(x, y - s), (x + s * 0.8, y), (x, y + s), (x - s, y)];
                p.fill(poly(&cut(&star, s * 0.25, r)), c.orb);
            }
            let (x, y) = p.aloft(r);
            p.fill(circle(x, y, 34.0 * u), c.orb);
            p.fill(circle(x + 15.0 * u, y - 7.0 * u, 29.0 * u), c.sky);
        }
        Hour::Day => {
            for i in 0..3 {
                cloud(
                    p,
                    (w * (0.12 + 0.36 * i as f32 + r.range(-0.08, 0.08)), h * r.range(0.12, 0.34)),
                    r.range(90.0, 190.0) * u,
                    11.0 * u,
                    c.orb,
                    r,
                );
            }
        }
        _ => {
            let x = hero.0 - 250.0 * u * if hero.0 > w * 0.45 { 1.0 } else { 0.7 };
            p.fill(circle(x.max(70.0 * u), h * 0.43, 46.0 * u), c.orb);
            for i in 0..3 {
                cloud(
                    p,
                    (w * (0.15 + 0.33 * i as f32 + r.range(-0.1, 0.1)), h * r.range(0.24, 0.41)),
                    r.range(120.0, 260.0) * u,
                    6.0 * u,
                    c.band,
                    r,
                );
            }
        }
    }
}
/// A long flat strip with round ends, cut by hand.
pub(super) fn strip(x: f32, y: f32, long: f32, thick: f32, r: &mut Rng) -> Option<tiny_skia::Path> {
    let (l, t) = (long / 2.0, thick / 2.0);
    let mut v = vec![];
    for side in [-1.0f32, 1.0] {
        for k in [-1.0f32, -0.97, -0.5, 0.0, 0.5, 0.97] {
            let fat = if k == -1.0 {
                0.0
            } else if k.abs() > 0.9 {
                0.62
            } else {
                r.range(0.85, 1.15)
            };
            v.push((x - side * k * (l - t * 0.5) + side * if k == -1.0 { t * 0.9 } else { 0.0 }, y + side * t * fat));
        }
    }
    curve(&v, true)
}
pub(super) fn cloud(p: &mut Press, at: P, long: f32, thick: f32, ink: Ink, r: &mut Rng) {
    let side = if r.chance(0.5) { 1.0 } else { -1.0 };
    for (i, (k, dx)) in [(0.42, 0.12), (1.0, 0.0), (0.55, -0.3)].into_iter().enumerate() {
        let shape = strip(
            at.0 + side * long * (dx + r.range(-0.06, 0.06)),
            at.1 + (i as f32 - 1.0) * thick * 0.86,
            long * k,
            thick,
            r,
        );
        p.fill(shape, ink);
    }
}
/// Only at dawn. It fills the valley to one level, a few strips lie loose on top, and the next ridge stands in it.
fn mist(p: &mut Press, hour: Hour, y: f32, c: &Inks, r: &mut Rng) {
    if hour == Hour::Dawn {
        let u = p.u;
        p.fill(rect(0.0, y, p.w, p.h - y), c.smoke);
        for i in 0..4 {
            let long = r.range(180.0, 420.0) * u;
            let shape = strip(r.range(0.0, p.w), y - (3.0 + 8.0 * (i % 2) as f32) * u, long, 11.0 * u, r);
            p.fill(shape, c.smoke);
        }
    }
}

/// A broken line from one point to another, the way a knife follows rock.
fn crag(a: P, b: P, rough: f32, r: &mut Rng) -> Vec<P> {
    let mut v = vec![a, b];
    let mut by = rough * (b.0 - a.0).hypot(b.1 - a.1);
    for _ in 0..3 {
        let mut out = vec![v[0]];
        for s in v.windows(2) {
            let m = r.range(0.36, 0.64);
            out.push((
                s[0].0 + (s[1].0 - s[0].0) * m + r.range(-by, by),
                s[0].1 + (s[1].1 - s[0].1) * m + r.range(-by, by) * 0.6,
            ));
            out.push(s[1]);
        }
        v = out;
        by *= 0.5;
    }
    v
}
/// Mountains under one skyline, given as low, high, low, high, low. The light ink first, then from
/// every summit a wedge of shade with teeth that point down and left, then snow.
fn massif(p: &mut Press, keys: &[P], foot: f32, ink: [Ink; 2], snow: Option<[Ink; 2]>, r: &mut Rng) {
    let runs: Vec<Vec<P>> = keys.windows(2).map(|k| crag(k[0], k[1], 0.05, r)).collect();
    let line: Vec<P> = runs.iter().flatten().copied().collect();
    p.fill(below(&line, foot + 90.0 * p.u), ink[0]);
    let (mut shade, mut cuts) = (PathBuilder::new(), PathBuilder::new());
    let summit = line.iter().fold(foot, |a, q| a.min(q.1));
    for i in (1..keys.len() - 1).step_by(2) {
        let (top, dip) = (keys[i], keys[i + 1]);
        let size = foot - top.1;
        let end = (top.0 + (dip.0 - top.0) * r.range(0.0, 0.7), top.1 + size * r.range(0.85, 1.1));
        let mut wedge = vec![];
        let rib = crag(end, top, 0.07, r);
        for (n, q) in rib.iter().enumerate() {
            if n % 2 == 1 {
                let len = size * r.range(0.1, 0.24) * ((q.1 - top.1) / size + 0.25);
                wedge.push((q.0 - len * r.range(0.45, 0.8), q.1 + len));
            }
            wedge.push(*q);
        }
        wedge.extend(&runs[i][1..]);
        wedge.extend(&crag(dip, end, 0.07, r)[1..]);
        add(&mut shade, &wedge);
        // Gullies in the lit face, each hanging from a notch in the skyline.
        let run = &runs[i - 1];
        for _ in 0..2 {
            let a = run[r.int(2, run.len() as i32 - 2) as usize];
            let len = (foot - a.1) * r.range(0.35, 0.75);
            let b = (a.0 - len * r.range(0.15, 0.45), a.1 + len);
            let mut v = crag(a, b, 0.05, r);
            let belly = (a.0 + (b.0 - a.0) * 0.45 + len * r.range(0.07, 0.13), a.1 + len * r.range(0.3, 0.5));
            v.extend(&crag(b, belly, 0.05, r)[1..]);
            add(&mut cuts, &v);
        }
    }
    let shade = shade.finish();
    p.fill(cuts.finish(), ink[1]);
    p.fill(shade.clone(), ink[1]);
    if let Some(s) = snow {
        let (x0, x1, drop) = (line[0].0, line.last().unwrap().0, foot - summit);
        // Snow is deep near the summit, thin on the shoulders, and runs down in tongues of any length.
        let deep = |x: f32, k: f32| {
            let i = line.partition_point(|q| q.0 < x).clamp(1, line.len() - 1);
            let y = line[i].1;
            y + (summit + drop * 0.5 - y).max(0.0) * k
        };
        let mut cap = vec![(x1, summit - 9.0), (x0, summit - 9.0)];
        let mut x = x0;
        while x < x1 {
            let tongue = if r.chance(0.3) { r.range(0.95, 1.4) } else { r.range(0.6, 0.85) };
            cap.push((x - drop * 0.02, deep(x, tongue)));
            x += drop * r.range(0.02, 0.06);
            cap.push((x, deep(x, r.range(0.3, 0.62))));
            x += drop * r.range(0.02, 0.08);
        }
        p.clip(below(&line, foot));
        p.fill(poly(&cap), s[0]);
        p.clip(shade);
        p.fill(poly(&cap), s[1]);
        p.unclip();
        p.unclip();
    }
}
pub(super) fn add(b: &mut PathBuilder, v: &[P]) {
    b.move_to(v[0].0, v[0].1);
    v[1..].iter().for_each(|q| b.line_to(q.0, q.1));
    b.close();
}
/// The tips of a wood along a line, tree by tree.
fn spires(b: &mut PathBuilder, line: &[P], size: f32, r: &mut Rng) {
    const HALF: [P; 5] = [(0.13, -0.6), (0.07, -0.6), (0.2, -0.22), (0.12, -0.22), (0.27, 0.2)];
    let mut next = 0.0;
    for s in line.windows(2) {
        let len = (s[1].0 - s[0].0).hypot(s[1].1 - s[0].1);
        while next < len {
            let k = next / len;
            let (x, y, t) = (s[0].0 + (s[1].0 - s[0].0) * k, s[0].1 + (s[1].1 - s[0].1) * k, size * r.range(0.6, 1.8));
            let mut v = vec![(x, y - t)];
            v.extend(HALF.iter().map(|e| (x + e.0 * t, y + e.1 * t)));
            v.extend(HALF.iter().rev().map(|e| (x - e.0 * t, y + e.1 * t)));
            add(b, &v);
            next += size * r.range(0.2, 0.7);
        }
        next -= len;
    }
}
/// A wooded spur. One that comes down from the left turns its back to the light, one from the right faces it.
fn spur(p: &mut Press, crest: &[P], from_left: bool, ink: [Ink; 2], size: f32, r: &mut Rng) {
    let (base, fold) = if from_left { (ink[1], ink[0]) } else { (ink[0], ink[1]) };
    let mut b = PathBuilder::new();
    spires(&mut b, crest, size, r);
    p.fill(below(crest, p.h), base);
    p.fill(b.finish(), base);
    let mut i = r.int(4, 12) as usize;
    while i + 8 < crest.len() {
        let n = r.int(4, 11) as usize;
        let j = (i + n).min(crest.len() - 1);
        let deep = r.range(60.0, 130.0) * p.u;
        let end = (crest[i].0 - r.range(0.1, 0.6) * deep, crest[i].1 + deep);
        let mut b = PathBuilder::new();
        let mut v = crag(end, crest[i], 0.05, r);
        v.extend(&crest[i..=j]);
        spires(&mut b, &v[3..], size * 0.8, r);
        v.extend(&crag(crest[j], end, 0.05, r)[1..]);
        add(&mut b, &v);
        p.fill(b.finish(), fold);
        i = j + r.int(6, 18) as usize;
    }
}

/// A drawn pine: boughs that droop, the left ones catching the light.
fn pine(p: &mut Press, at: P, s: f32, ink: [Ink; 2], r: &mut Rng) {
    let n = 6 + (s / p.u / 50.0) as usize;
    let lean = r.range(-0.03, 0.03) * s;
    let tip = (at.0 + lean, at.1 - s);
    p.fill(poly(&[(at.0 - 0.02 * s, at.1), tip, (at.0 + 0.022 * s, at.1)]), ink[1]);
    let (mut left, mut right, mut light) = (vec![tip], vec![], PathBuilder::new());
    for i in 0..n {
        let t = (i as f32 + 0.8) / n as f32;
        let (x, y) = (at.0 + lean * (1.0 - t), at.1 - s * (1.0 - 0.86 * t));
        for side in [-1.0f32, 1.0] {
            let reach = side * s * (0.03 + 0.2 * t.powf(0.85)) * r.range(0.72, 1.2);
            let droop = s * (0.02 + 0.045 * t) * r.range(0.6, 1.3);
            let (end, notch) = ((x + reach, y + droop), (x + reach * r.range(0.3, 0.45), y + droop * 0.55));
            let half = (x + reach * 0.62, y + droop * 1.05);
            if side < 0.0 {
                left.extend([end, half, notch]);
                add(
                    &mut light,
                    &[
                        (x + reach * 0.1, y - s * 0.04),
                        (x + reach * 0.97, y + droop * 0.95),
                        (x + reach * 0.45, y + droop * 0.4),
                    ],
                );
            } else {
                right.extend([end, half, notch]);
            }
        }
    }
    right.reverse();
    left.extend(right);
    p.fill(poly(&left), ink[1]);
    p.fill(light.finish(), ink[0]);
}
/// The same tree lying on the grass, away from the light.
fn shadow(p: &mut Press, at: P, s: f32, ink: Ink) {
    let v: Vec<P> = [
        (0.0, -0.02),
        (0.14, -0.13),
        (0.3, -0.1),
        (0.42, -0.08),
        (0.75, 0.02),
        (0.42, 0.07),
        (0.3, 0.09),
        (0.14, 0.1),
        (0.0, 0.02),
    ]
    .iter()
    .map(|k| (at.0 + k.0 * s, at.1 + k.1 * s * 0.5))
    .collect();
    p.fill(poly(&v), ink);
}
fn path(p: &mut Press, hut: P, up: f32, k: f32, c: &Inks, r: &mut Rng) {
    let (mut a, mut b) = (vec![], vec![]);
    let bend = r.range(34.0, 56.0) * p.u;
    for i in 0..=14 {
        let t = i as f32 / 14.0;
        let x = hut.0 + 11.0 * k - up * ((t.sqrt() * 7.0).sin() * bend * t + 60.0 * t * p.u);
        let y = hut.1 + k + (p.h * 1.01 - hut.1) * t;
        let wide = (2.6 + 10.0 * t * t + r.range(-0.6, 0.6)) * p.u;
        a.push((x - wide, y));
        b.push((x + wide, y));
    }
    b.reverse();
    a.extend(b);
    p.fill(curve(&a, true), c.trail);
}
/// Grass in tufts, a few stones, and a fence that has seen some winters.
fn meadow(p: &mut Press, hut: P, up: f32, top: &[P], c: &Inks, r: &mut Rng) {
    let u = p.u;
    let ground = |x: f32| top[((x / (6.0 * u)) as usize + 1).min(top.len() - 1)].1;
    let mut blades = PathBuilder::new();
    for _ in 0..60 {
        let x = r.range(0.0, p.w);
        let y = ground(x) + (p.h - ground(x)) * r.range(0.12, 1.0);
        for i in -1..=1 {
            blades.move_to(x + i as f32 * 1.6 * u, y);
            blades.line_to(x + i as f32 * 3.6 * u + 1.2 * u, y - r.range(5.0, 9.0) * u);
        }
    }
    p.line(blades.finish(), c.slope[1], 1.1 * u, false);
    for _ in 0..5 {
        let (x, s) = (r.range(0.05, 0.95) * p.w, r.range(5.0, 13.0) * u);
        let y = ground(x) + (p.h - ground(x)) * r.range(0.3, 0.9);
        let rock = cut(
            &[(x - s, y), (x - s * 0.7, y - s * 0.6), (x, y - s * 0.95), (x + s * 0.8, y - s * 0.5), (x + s * 1.1, y)],
            s * 0.12,
            r,
        );
        p.fill(poly(&rock), c.slope[1]);
        p.fill(poly(&[rock[0], rock[1], rock[2], (x + s * 0.1, y - s * 0.3), (x - s * 0.2, y)]), c.trail);
    }
    let (mut posts, mut last) = (vec![], None::<P>);
    for i in 0..7 {
        let x = hut.0 + (62.0 + 17.0 * i as f32 + r.range(-2.0, 2.0)) * u * if up > 0.0 { 1.0 } else { 1.05 };
        let (y, lean) = (ground(x) + (13.0 + 2.5 * i as f32) * u, r.range(-1.8, 1.8) * u);
        posts.push([(x, y), (x + lean, y - 11.0 * u)]);
        if let Some(b) = last.replace((x + lean * 0.8, y - 8.0 * u)) {
            p.line(trace(&[b, (x + lean * 0.8, y - 8.0 * u + r.range(-1.0, 1.0) * u)]), c.stone, 1.1 * u, false);
        }
    }
    for v in posts {
        p.line(trace(&v), c.stone, 2.0 * u, false);
    }
}
/// The hut, seen from its corner: gable in the light, long wall in the shade, stones on the roof against the wind.
fn house(p: &mut Press, at: P, k: f32, hour: Hour, c: &Inks, r: &mut Rng) {
    let q = |x: f32, y: f32| (at.0 + x * k, at.1 + y * k);
    p.fill(poly(&[q(-18.0, -4.0), q(0.0, 2.0), q(0.0, -17.0), q(-9.5, -36.0), q(-18.0, -21.0)]), c.wall[0]);
    p.fill(poly(&[q(0.0, 2.0), q(46.0, -1.0), q(46.0, -19.0), q(0.0, -18.0)]), c.wall[1]);
    for i in 1..4 {
        let x = -18.0 + 4.5 * i as f32;
        p.line(trace(&[q(x, -4.0 + i as f32 * 1.4), q(x + 0.3, -19.0 - i as f32 * 1.2)]), c.wall[1], 0.6 * k, false);
    }
    p.fill(poly(&[q(-12.0, -38.0), q(-23.0, -19.5), q(-20.0, -18.0), q(-9.5, -34.0)]), c.pine[1]);
    p.fill(poly(&[q(26.0, -30.0), q(25.6, -47.0), q(33.0, -47.4), q(33.0, -30.0)]), c.wall[1]);
    p.fill(poly(&[q(26.0, -30.0), q(25.6, -47.0), q(28.0, -47.0), q(28.0, -30.0)]), c.wall[0]);
    p.fill(poly(&[q(-4.0, -13.0), q(51.0, -16.0), q(41.0, -37.0), q(14.0, -36.4), q(-12.0, -38.0)]), c.roof);
    for (a, b) in [((-9.5, -31.5), (43.5, -31.0)), ((-7.0, -24.5), (47.0, -24.0))] {
        p.line(trace(&[q(a.0, a.1), q(16.0, (a.1 + b.1) / 2.0 + 0.8), q(b.0, b.1)]), c.wall[1], 0.7 * k, false);
    }
    p.fill(poly(&[q(30.0, -23.4), q(38.0, -23.3), q(38.6, -17.4), q(30.4, -17.0)]), c.wall[1]);
    for i in 0..7 {
        let (x, s) = (-4.0 + 7.2 * i as f32 + r.range(-2.4, 2.4), r.range(1.1, 1.9));
        let y = if i % 2 == 0 { -29.4 } else { -21.8 } + r.range(-0.6, 0.6);
        p.fill(oval(at.0 + x * k, at.1 + y * k, s * k, s * 0.7 * k), c.stone);
    }
    p.fill(
        poly(&[q(-11.6, -25.0), q(-11.6, -20.6), q(-7.6, -20.0), q(-7.6, -24.6)]),
        if hour == Hour::Day { c.pane } else { c.wall[1] },
    );
    // Door, window with its lamp, one shutter that never closed properly, firewood under the eave.
    p.fill(poly(&[q(7.0, 1.5), q(7.0, -12.0), q(15.0, -12.4), q(15.0, 1.0)]), c.pine[1]);
    p.fill(poly(&[q(22.5, -3.6), q(22.5, -13.6), q(32.5, -14.0), q(32.5, -4.0)]), c.pane);
    if hour != Hour::Day {
        p.fill(oval(at.0 + 27.0 * k, at.1 - 7.6 * k, 1.5 * k, 2.4 * k), CHALK);
    }
    for v in [[(27.5, -13.2), (27.5, -4.3)], [(23.0, -9.0), (32.0, -9.4)]] {
        p.line(trace(&v.map(|v| q(v.0, v.1))), c.wall[1], 0.8 * k, false);
    }
    p.fill(poly(&[q(19.0, -4.0), q(19.0, -13.0), q(22.4, -13.0), q(22.4, -4.0)]), c.roof);
    p.fill(poly(&[q(33.0, -13.6), q(36.2, -12.2), q(35.0, -3.2), q(31.8, -4.6)]), c.roof);
    for i in 0..9 {
        let (x, y) = (38.6 + 2.6 * (i % 3) as f32 + r.range(-0.3, 0.3), 0.6 + 2.5 * (i / 3) as f32);
        p.fill(circle(at.0 + x * k, at.1 - y * k, r.range(1.0, 1.35) * k), c.wall[0]);
    }
    if hour == Hour::Night {
        p.fill(poly(&[q(22.0, 3.0), q(33.0, 2.4), q(43.0, 10.0), q(24.0, 11.0)]), MARIGOLD.mix(PINE, 0.5));
    }
    // A thread of smoke that widens and then gives up.
    let (mut a, mut b) = (vec![], vec![]);
    for i in 0..=18 {
        let t = i as f32 / 18.0;
        let (x, y) = (29.0 + t * 34.0 + (t * 10.0).sin() * 7.0 * t.sqrt(), -48.0 - t * 116.0);
        let wide = 0.5 + 2.1 * (t * PI).sin() * t;
        a.push(q(x - wide, y));
        b.push(q(x + wide, y));
    }
    b.reverse();
    a.extend(b);
    p.fill(curve(&a, true), c.smoke);
}
