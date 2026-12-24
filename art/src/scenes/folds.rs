//! Folds: pleated paper, opened like a fan. Every pleat has a side in the light and a side in the shade.
use crate::{kit::*, Hour};
use std::f32::consts::PI;
use tiny_skia::Path;

const CHALK: Ink = Ink::hex(0xFBF6EA);

struct Inks {
    /// Paper behind the fans, top and bottom.
    back: [Ink; 2],
    /// From the hinge to the rim: first the side in the light, then the one in the shade.
    far: [[Ink; 3]; 2],
    near: [[Ink; 3]; 2],
    small: [[Ink; 3]; 2],
    rim: Ink,
    night: Ink,
}
fn inks(hour: Hour) -> Inks {
    let row = |a, b, c| [Ink::hex(a), Ink::hex(b), Ink::hex(c)];
    match hour {
        Hour::Dawn => Inks {
            back: [Ink::hex(0xF9E9DD), Ink::hex(0xF3CDB6)],
            far: [row(0xEDB79C, 0xF5CFB9, 0xFBE6D9), row(0xD99A80, 0xE8B59B, 0xF1CBB5)],
            near: [row(0x123E72, 0x3E7FB4, 0xBFD9E6), row(0x0B2A52, 0x20598F, 0x7FB0CC)],
            small: [row(0x8E2F22, 0xD9654A, 0xF6B596), row(0x64201A, 0xAA4130, 0xDF8468)],
            rim: CHALK,
            night: Ink::hex(0x7C4A44),
        },
        Hour::Day => Inks {
            back: [Ink::hex(0xE4EEF7), Ink::hex(0xBFD7EC)],
            far: [row(0x7FB1DD, 0xB3D3EE, 0xE6F2FB), row(0x5D95C9, 0x8FBBE1, 0xC8DFF3)],
            near: [row(0x0A3A7C, 0x1F78CE, 0x8CCBF5), row(0x072859, 0x11529E, 0x4695DA)],
            small: [row(0x06435E, 0x1C93A8, 0xA7E1DF), row(0x043044, 0x0F6A80, 0x59B6BE)],
            rim: CHALK,
            night: Ink::hex(0x0B2C57),
        },
        Hour::Dusk => Inks {
            back: [Ink::hex(0x22335A), Ink::hex(0x5B5A7C)],
            far: [row(0x31456F, 0x4B6590, 0x7F93B2), row(0x263758, 0x3A5178, 0x5C7398)],
            near: [row(0x0E2A55, 0x2D66A2, 0xF0A673), row(0x091C3C, 0x1B4577, 0xB9623F)],
            small: [row(0x7A2A1D, 0xD8643C, 0xF9C98A), row(0x551C14, 0xA0422A, 0xDD8B55)],
            rim: Ink::hex(0xF6DDB8),
            night: Ink::hex(0x0C1530),
        },
        Hour::Night => Inks {
            back: [Ink::hex(0x0A1220), Ink::hex(0x122240)],
            far: [row(0x122643, 0x1B3A62, 0x2F5A8C), row(0x0D1B32, 0x142C4C, 0x21426C)],
            near: [row(0x07204A, 0x14509C, 0x4F9FE4), row(0x051532, 0x0C3569, 0x2367B4)],
            small: [row(0x05303F, 0x12687A, 0x5CB3B8), row(0x03202B, 0x0B4857, 0x2C808B)],
            rim: Ink::hex(0xA9CDEB),
            night: Ink::hex(0x04080F),
        },
    }
}

struct Fan {
    hinge: P,
    reach: f32,
    /// Angles of its two ends.
    open: (f32, f32),
    pleats: usize,
    /// How far the pleats bend towards the rim.
    twist: f32,
}
impl Fan {
    /// A point on the fold line `edge`, `t` of the way from the hinge to the rim. Ridges reach a little further than valleys.
    fn at(&self, edge: f32, t: f32) -> P {
        let a = self.open.0 + (self.open.1 - self.open.0) * edge / (self.pleats * 2) as f32 + self.twist * t * t;
        let d = edge.rem_euclid(2.0);
        let r = self.reach * t * (1.0 - 0.03 * if d < 1.0 { d } else { 2.0 - d });
        (self.hinge.0 + a.cos() * r, self.hinge.1 + a.sin() * r)
    }
    fn strip(&self, a: f32, b: f32, from: f32, to: f32) -> Option<Path> {
        const N: usize = 4;
        let t = |i: usize| from + (to - from) * i as f32 / N as f32;
        let mut v: Vec<P> = (0..=N).map(|i| self.at(a, t(i))).collect();
        v.extend((0..=N).rev().map(|i| self.at(b, t(i))));
        poly(&v)
    }
    fn outline(&self, by: P) -> Option<Path> {
        let n = self.pleats * 2;
        let mut v: Vec<P> = (0..=20).map(|i| self.at(0.0, i as f32 / 20.0)).collect();
        v.extend((0..=n).map(|e| self.at(e as f32, 1.0)));
        v.extend((0..=20).rev().map(|i| self.at(n as f32, i as f32 / 20.0)));
        poly(&v.iter().map(|q| (q.0 + by.0, q.1 + by.1)).collect::<Vec<_>>())
    }
    fn draw(&self, p: &mut Press, row: &[[Ink; 3]; 2], rim: Option<Ink>, tint: (Ink, f32)) {
        const BANDS: usize = 22;
        for side in 0..2 {
            for e in (side..self.pleats * 2).step_by(2) {
                // The sides in the light lie a little under their neighbours, so no paper shines through the folds.
                let (a, b) = if side == 0 { (e as f32 - 0.1, e as f32 + 1.1) } else { (e as f32, e as f32 + 1.0) };
                let (a, b) = (a.max(0.0), b.min((self.pleats * 2) as f32));
                for k in (0..BANDS).rev() {
                    let (from, to) = (k as f32 / BANDS as f32, (k + 1) as f32 / BANDS as f32);
                    p.fill(
                        self.strip(a, b, (from - 0.02).max(0.0), to),
                        ramp(&row[side], from + 0.02).mix(tint.0, tint.1),
                    );
                }
                if let Some(c) = rim {
                    p.fill(
                        self.strip(a, b, 0.925, 0.945),
                        if side == 0 { c } else { c.mix(row[1][1], 0.35) }.mix(tint.0, tint.1),
                    );
                }
            }
        }
    }
}

pub fn draw(p: &mut Press, hour: Hour, seed: u32) {
    let k = inks(hour);
    let mut r = Rng::new(seed);
    let (w, h, u) = (p.w, p.h, p.u);
    p.paper(k.back[0]);
    for i in 1..18 {
        let t = i as f32 / 18.0;
        p.fill(rect(0.0, h * t, w, h), ramp(&k.back, t));
    }
    let tall = p.shape() < 0.8;
    let side = if r.chance(0.5) || seed == 1 { 1.0 } else { -1.0 };
    let x = |t: f32| w * (0.5 + side * (t - 0.5));
    let far = Fan {
        hinge: (x(0.2), h * 1.22),
        reach: if tall { h * 0.86 } else { h * 1.06 + w * 0.06 },
        open: (-PI * 1.03, -PI * r.range(0.0, 0.05)),
        pleats: r.int(25, 29) as usize,
        twist: side * r.range(0.16, 0.3),
    };
    let near = Fan {
        hinge: (x(if tall { 0.72 } else { 0.63 }), h * 1.16),
        reach: if tall { h * 0.68 } else { h * 0.8 + w * 0.05 },
        open: (-PI * 1.04, PI * 0.04),
        pleats: r.int(20, 23) as usize,
        twist: side * r.range(0.3, 0.48),
    };
    let small = Fan {
        hinge: (x(if tall { 0.12 } else { 0.94 }), h * 1.1),
        reach: if tall { h * 0.3 } else { h * 0.47 },
        open: (-PI * 1.05, PI * 0.05),
        pleats: r.int(15, 17) as usize,
        twist: -side * r.range(0.2, 0.36),
    };
    let none = (k.night, 0.0);
    far.draw(p, &k.far, None, none);
    // Shadows: the same sheets once more in darker inks, cut to the shape of what stands before them.
    p.clip(near.outline((side * 13.0 * u, -9.0 * u)));
    p.fill(rect(0.0, 0.0, w, h), k.back[1].mix(k.night, 0.24));
    far.draw(p, &k.far, None, (k.night, 0.26));
    p.unclip();
    near.draw(p, &k.near, Some(k.rim), none);
    p.clip(small.outline((-side * 11.0 * u, -8.0 * u)));
    near.draw(p, &k.near, Some(k.rim), (k.night, 0.42));
    p.unclip();
    small.draw(p, &k.small, Some(k.rim), none);
}
