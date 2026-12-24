//! Pebbles: smooth stones in raked sand. The rake goes around every stone.
use crate::{kit::*, Hour};
use std::f32::consts::TAU;
use tiny_skia::Path;

struct Inks {
    sand: Ink,
    line: Ink,
    glint: Ink,
    shade: Ink,
    /// The stones: their colour and their vein.
    stones: [[Ink; 2]; 6],
    over: (Ink, f32),
}
fn inks(hour: Hour) -> Inks {
    let i = Ink::hex;
    let stones = [
        [0x8FAA92, 0xDDE8D8],
        [0xD99478, 0xF7DECF],
        [0xF6EFE0, 0xCDBFA4],
        [0x587384, 0xB9CCD5],
        [0x5C7D58, 0xBFD3B0],
        [0xE5C27F, 0xFBF0D2],
    ]
    .map(|s| s.map(Ink::hex));
    match hour {
        Hour::Dawn => Inks {
            sand: i(0xF3E2D3),
            line: i(0xDFC7B4),
            glint: i(0xFFF5EA),
            shade: i(0xC6A996),
            stones,
            over: (i(0xF3B79C), 0.16),
        },
        Hour::Day => Inks {
            sand: i(0xECE6D8),
            line: i(0xD5CCB8),
            glint: i(0xFBF8F0),
            shade: i(0xB9AE98),
            stones,
            over: (i(0xFFFFFF), 0.0),
        },
        Hour::Dusk => Inks {
            sand: i(0x6F5A5C),
            line: i(0x594649),
            glint: i(0x927572),
            shade: i(0x3C2F36),
            stones,
            over: (i(0x3A2A3C), 0.38),
        },
        Hour::Night => Inks {
            sand: i(0x1C2523),
            line: i(0x27322F),
            glint: i(0x33413D),
            shade: i(0x0E1413),
            stones,
            over: (i(0x0D1514), 0.52),
        },
    }
}

struct Stone {
    at: P,
    r: f32,
    /// Its outline as distances from the middle, one for each angle.
    edge: Vec<f32>,
}
impl Stone {
    fn new(at: P, r: f32, long: f32, turn: f32, rng: &mut Rng) -> Stone {
        let seed = rng.int(1, 9999) as u32;
        let edge = (0..36)
            .map(|i| {
                let a = i as f32 / 36.0 * TAU;
                // Between a circle and a rounded box, a little uneven: water made it.
                let (c, s) = ((a - turn).cos().abs() / long, (a - turn).sin().abs() * long);
                (c.powf(2.35) + s.powf(2.35)).powf(-1.0 / 2.35)
                    * (1.0 + 0.055 * noise2(a.cos() * 1.1 + 3.0, a.sin() * 1.1, seed))
            })
            .collect();
        Stone { at, r, edge }
    }
    /// The outline, `grow` further out and moved by `by`.
    fn path(&self, grow: f32, by: P) -> Option<Path> {
        let n = self.edge.len();
        curve(
            &(0..n)
                .map(|i| (i as f32 / n as f32 * TAU, self.edge[i] * self.r + grow))
                .map(|(a, d)| (self.at.0 + by.0 + a.cos() * d, self.at.1 + by.1 + a.sin() * d))
                .collect::<Vec<_>>(),
            true,
        )
    }
    fn draw(&self, p: &mut Press, ink: [Ink; 2], over: (Ink, f32), shade: Ink, rng: &mut Rng) {
        let (c, vein) = (ink[0].mix(over.0, over.1), ink[1].mix(over.0, over.1 * 0.8));
        let (r, u) = (self.r, p.u);
        p.fill(self.path(0.0, (0.055 * r + 3.0 * u, 0.1 * r + 5.0 * u)), shade);
        p.fill(self.path(0.0, (0.0, 0.0)), c.mix(shade, 0.34));
        p.clip(self.path(0.0, (0.0, 0.0)));
        // Lighter towards the upper left, in a few steps.
        for (i, (g, t)) in
            [(-0.02, 0.2), (-0.06, 0.08), (-0.13, 0.0), (-0.3, -0.1), (-0.5, -0.2)].into_iter().enumerate()
        {
            let k = i as f32 * 0.035 + 0.03;
            let c = if t >= 0.0 { c.mix(shade, t) } else { c.mix(vein, -t) };
            p.fill(self.path(g * r, (-k * r, -k * 1.25 * r)), c);
        }
        for _ in 0..rng.int(1, 2) {
            let (a, off) = (rng.range(0.0, TAU), rng.range(-0.4, 0.4) * r);
            let (dx, dy) = (a.cos(), a.sin());
            let line: Vec<P> = (-6..=6)
                .map(|i| i as f32 / 5.0 * r * 1.3)
                .map(|d| (d, off + 0.1 * r * noise2(d / r * 1.5, a, 7)))
                .map(|(d, e)| (self.at.0 + dx * d - dy * e, self.at.1 + dy * d + dx * e))
                .collect();
            p.line(curve(&line, false), vein, rng.range(0.018, 0.045) * r, true);
        }
        for _ in 0..(r / (5.0 * u)) as i32 {
            let (a, d) = (rng.range(0.0, TAU), rng.unit().sqrt() * r * 0.9);
            p.fill(
                circle(self.at.0 + a.cos() * d, self.at.1 + a.sin() * d, rng.range(0.7, 1.7) * u),
                c.mix(if rng.chance(0.5) { vein } else { shade }, 0.5),
            );
        }
        p.unclip();
    }
}

pub fn draw(p: &mut Press, hour: Hour, seed: u32) {
    let k = inks(hour);
    let mut r = Rng::new(seed);
    let (w, h, u) = (p.w, p.h, p.u);
    let tall = p.shape() < 0.8;
    p.paper(k.sand);
    // Where the big ones lie is decided by hand; how they are turned is not. x, y, size, how long.
    let plan: &[(f32, f32, f32, f32)] = if tall {
        &[
            (0.78, 0.8, 190.0, 1.12),
            (0.2, 0.93, 150.0, 1.2),
            (0.3, 0.68, 74.0, 1.1),
            (0.97, 0.56, 88.0, 1.16),
            (0.52, 0.965, 52.0, 1.05),
            (0.08, 0.3, 58.0, 1.12),
        ]
    } else {
        &[
            (0.8, 0.73, 176.0, 1.16),
            (0.555, 0.9, 116.0, 1.22),
            (0.97, 0.34, 100.0, 1.12),
            (0.62, 0.58, 50.0, 1.08),
            (0.36, 1.0, 82.0, 1.14),
            (0.955, 1.0, 70.0, 1.1),
        ]
    };
    let side = seed % 2 == 0;
    let stones: Vec<Stone> = plan
        .iter()
        .map(|&(x, y, s, l)| {
            Stone::new(
                (w * if side { 1.0 - x } else { x } + r.range(-14.0, 14.0) * u, h * y + r.range(-12.0, 12.0) * u),
                s * u * r.range(0.93, 1.07),
                l,
                r.range(0.0, TAU),
                &mut r,
            )
        })
        .collect();
    // The long lines of the rake.
    let gap = 13.0 * u;
    let lean = r.range(-0.12, 0.12);
    let mut y = -h * 0.2;
    while y < h * 1.2 {
        let line: Vec<P> = (-1..=26)
            .map(|i| i as f32 / 25.0 * w)
            .map(|x| (x, y + (x - w / 2.0) * lean + 22.0 * u * noise2(x / w * 2.2, y / h * 1.6, seed)))
            .collect();
        p.line(curve(&line.iter().map(|q| (q.0, q.1 + 2.2 * u)).collect::<Vec<_>>(), false), k.glint, 2.6 * u, false);
        p.line(curve(&line, false), k.line, 3.4 * u, false);
        y += gap;
    }
    // Around each stone the sand is raked in rings. The outermost ring wipes the long lines away.
    let rings = 6;
    for s in &stones {
        p.fill(s.path((rings as f32 + 0.45) * gap, (0.0, 0.0)), k.sand);
    }
    for i in (1..=rings).rev() {
        // All the rings of one size first, then the sand inside them: rings of neighbours join instead of crossing.
        for s in &stones {
            p.line(s.path(i as f32 * gap, (0.0, 2.2 * u)), k.glint, 2.6 * u, true);
            p.line(s.path(i as f32 * gap, (0.0, 0.0)), k.line, 3.4 * u, true);
        }
        for s in &stones {
            p.fill(s.path(i as f32 * gap - 1.4 * u, (0.0, 0.0)), k.sand);
        }
    }
    let first = seed as usize;
    for (i, s) in stones.iter().enumerate() {
        s.draw(p, k.stones[(i + first.wrapping_sub(1)) % 6], k.over, k.shade, &mut r);
    }
}
