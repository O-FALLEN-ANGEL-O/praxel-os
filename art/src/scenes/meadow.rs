//! Meadow: one green hill, white clouds, a tree and its shadow.
use crate::{kit::*, Hour};

const CHALK: Ink = Ink::hex(0xFBF6EA);

struct Inks {
    /// From the upper edge down to the horizon.
    sky: [Ink; 4],
    cloud: [Ink; 3],
    orb: Ink,
    far: [Ink; 2],
    /// The hill: in the light, as it is, in the shade.
    hill: [Ink; 3],
    front: [Ink; 2],
    leaf: [Ink; 3],
    wood: Ink,
    post: Ink,
    bloom: [Ink; 3],
}
fn inks(hour: Hour) -> Inks {
    let i = Ink::hex;
    match hour {
        Hour::Dawn => Inks {
            sky: [i(0x8DB7D8), i(0xC3CFDC), i(0xF6D9C4), i(0xFCEBD4)],
            cloud: [i(0xFFF6EA), i(0xF7DCCB), i(0xE5BDB0)],
            orb: i(0xFFF7E0),
            far: [i(0xA9BFA4), i(0x86A794)],
            hill: [i(0xC9D38A), i(0x93B56C), i(0x5F8F5D)],
            front: [i(0x6F9C5B), i(0x4F7F52)],
            leaf: [i(0xB7C36B), i(0x5E8A50), i(0x36624A)],
            wood: i(0x6B4B3A),
            post: i(0xF0DDC8),
            bloom: [CHALK, i(0xF3B65B), i(0xE58D7A)],
        },
        Hour::Day => Inks {
            sky: [i(0x3E8DD6), i(0x6BAEE6), i(0xA3D1F0), i(0xDDF0F6)],
            cloud: [i(0xFFFFFF), i(0xE4F1F8), i(0xBCDAEC)],
            orb: i(0xFFF9DE),
            far: [i(0x8DBF7A), i(0x6CA868)],
            hill: [i(0xA9D158), i(0x78B544), i(0x4F9440)],
            front: [i(0x5AA03E), i(0x3C8238)],
            leaf: [i(0x9CCB55), i(0x4C9141), i(0x27643A)],
            wood: i(0x6B4B34),
            post: i(0xF7F1E2),
            bloom: [CHALK, i(0xF7C33F), i(0xE4573D)],
        },
        Hour::Dusk => Inks {
            sky: [i(0x3C4A78), i(0x8C6C86), i(0xE08C69), i(0xF9C98C)],
            cloud: [i(0xFBD2A8), i(0xE79A7C), i(0xA8667A)],
            orb: i(0xFFE7B0),
            far: [i(0x7B6B5D), i(0x5C5B58)],
            hill: [i(0xC79A4F), i(0x7A7F45), i(0x46603F)],
            front: [i(0x4A6240), i(0x314A39)],
            leaf: [i(0xC98B45), i(0x50603A), i(0x263B33)],
            wood: i(0x33262A),
            post: i(0xD9A582),
            bloom: [i(0xF6DCB8), i(0xE9A34B), i(0xC55A45)],
        },
        Hour::Night => Inks {
            sky: [i(0x070E1E), i(0x0D1A33), i(0x15294A), i(0x203E5F)],
            cloud: [i(0x37547A), i(0x263F61), i(0x1A2D4A)],
            orb: i(0xEFF3EA),
            far: [i(0x14312F), i(0x102927)],
            hill: [i(0x2C5B49), i(0x1C443A), i(0x12302D)],
            front: [i(0x11302B), i(0x0B221F)],
            leaf: [i(0x2F5E4A), i(0x143529), i(0x0A1F1A)],
            wood: i(0x0B1614),
            post: i(0x5F7C8A),
            bloom: [i(0x9DB4B8), i(0x8B8A5E), i(0x7B4A4C)],
        },
    }
}

/// A heap of cloud with a flat foot: the same puffs three times, each time smaller and lighter.
fn cloud(p: &mut Press, x: f32, y: f32, s: f32, ink: &[Ink; 3], r: &mut Rng) {
    let n = 7 + (s / (26.0 * p.u)) as usize;
    let puffs: Vec<(f32, f32, f32)> = (0..n)
        .map(|i| {
            let t = (i as f32 + r.range(0.1, 0.9)) / n as f32 * 2.0 - 1.0;
            let up = (1.0 - t * t).max(0.0).sqrt();
            (x + t * s, y - up * s * r.range(0.08, 0.34), s * (0.13 + 0.2 * up * r.range(0.7, 1.15)))
        })
        .collect();
    p.clip(rect(0.0, 0.0, p.w, y + 0.02 * s));
    for (i, c) in [ink[2], ink[1], ink[0]].into_iter().enumerate() {
        let (d, up) = (1.0 - i as f32 * 0.13, i as f32 * 0.052 * s);
        for q in &puffs {
            p.fill(circle(q.0 - up * 0.45, q.1 - up, q.2 * d), c);
        }
        let foot = y - up;
        p.fill(oval(x - up * 0.45, foot - 0.045 * s, s * (1.02 - i as f32 * 0.09), 0.085 * s), c);
    }
    p.unclip();
}

pub fn draw(p: &mut Press, hour: Hour, seed: u32) {
    let k = inks(hour);
    let mut r = Rng::new(seed);
    let (w, h, u) = (p.w, p.h, p.u);
    let tall = p.shape() < 0.8;
    let land = h * if tall { 0.66 } else { 0.62 };
    p.paper(k.sky[0]);
    const BANDS: usize = 30;
    for i in 1..BANDS {
        let t = i as f32 / BANDS as f32;
        p.fill(rect(0.0, (land + h * 0.05) * t, w, h), ramp(&k.sky, t));
    }
    if hour == Hour::Night {
        for _ in 0..130 {
            p.fill(
                circle(r.range(0.0, w), r.range(0.0, land * 0.9), r.range(0.6, 1.8) * u),
                k.sky[1].mix(k.orb, r.range(0.25, 0.9)),
            );
        }
    }
    let (ox, oy) = p.aloft(&mut r);
    if hour != Hour::Day {
        p.fill(circle(ox, if hour == Hour::Night { oy } else { land * 0.8 }, 36.0 * u), k.orb);
    }
    // Clouds: small ones low, big ones high.
    for i in 0..6 {
        let t = (i as f32 + r.range(0.2, 0.8)) / 6.0;
        cloud(
            p,
            w * r.range(0.0, 1.0),
            land * (0.8 + 0.1 * t) - 10.0 * u,
            r.range(38.0, 74.0) * u,
            &[k.cloud[1], k.cloud[1].mix(k.cloud[2], 0.3), k.cloud[2].mix(k.sky[3], 0.3)],
            &mut r,
        );
    }
    let spots: &[(f32, f32, f32)] = if tall {
        &[(0.2, 0.42, 120.0), (0.83, 0.56, 150.0), (0.5, 0.27, 78.0)]
    } else {
        &[(0.71, 0.44, 176.0), (0.3, 0.6, 132.0), (0.97, 0.24, 104.0), (0.5, 0.22, 66.0)]
    };
    for &(x, y, s) in spots {
        cloud(
            p,
            w * (x + r.range(-0.05, 0.05)),
            land * (y + r.range(-0.03, 0.03)),
            s * u * r.range(0.9, 1.12),
            &k.cloud,
            &mut r,
        );
    }
    // Far hills.
    for i in 0..2 {
        let f = |x: f32| {
            land + h * (0.02 + 0.045 * i as f32)
                + h * 0.04 * fbm(x / w * (3.2 - i as f32) + 5.0 * i as f32, 2.0, seed ^ 3, 2)
        };
        p.fill(below(&hills(w, 9.0 * u, f), h + 9.0), k.far[i]);
    }
    // The hill. Its stripes follow its shape and lie closer together towards the ridge, as a mower leaves them.
    let peak = w * if tall { r.range(0.56, 0.72) } else { r.range(0.6, 0.72) };
    let wide = w.max(h * 0.8);
    let hill = |x: f32| {
        let d = (x - peak) / (wide * if x < peak { 0.5 } else { 0.42 });
        h * 1.02 - (h * if tall { 0.36 } else { 0.42 }) * (0.12 + 0.88 * (-d * d * 1.5).exp())
            + h * 0.006 * noise2(x / w * 6.0, 1.0, seed)
    };
    let step = 7.0 * u;
    let top = hills(w, step, hill);
    p.fill(below(&top, h + 9.0), k.hill[0]);
    const ROWS: usize = 17;
    for i in 0..ROWS {
        let t = (i as f32 / ROWS as f32).powf(1.5);
        let edge: Vec<P> = top
            .iter()
            .map(|q| (q.0, q.1 + t * h * 0.5 + (0.012 + t * 0.12) * h * ((q.0 - peak) / wide).powi(2)))
            .collect();
        let c = ramp(&[k.hill[0], k.hill[1], k.hill[2]], t * 1.05);
        p.fill(below(&edge, h + 9.0), if i % 2 == 0 { c } else { c.mix(k.hill[2], 0.13) });
    }
    // The far side of the ridge lies in the shade.
    let dark: Vec<P> = top.iter().copied().filter(|q| q.0 > peak - step).collect();
    if dark.len() > 3 {
        let n = dark.len() as f32;
        let mut edge = dark.clone();
        edge.extend(
            dark.iter()
                .enumerate()
                .rev()
                .map(|(i, q)| (q.0 - 16.0 * u, q.1 + h * 0.3 * (i as f32 / n).powf(0.72) + 1.0)),
        );
        p.fill(poly(&edge), k.hill[1].mix(k.hill[2], 0.55));
    }
    // A fence runs over the ridge.
    let mut last: Option<P> = None;
    let mut x = -10.0 * u;
    while x < w + 40.0 * u {
        let d = (x - peak) / wide;
        let y = hill(x) + 6.0 * u + 46.0 * u * (d * 2.4 + 0.5).clamp(0.0, 1.4);
        if let Some(a) = last {
            for up in [0.42, 0.8] {
                p.line(
                    curve(
                        &[
                            (a.0, a.1 - 19.0 * u * up),
                            ((a.0 + x) / 2.0, (a.1 + y) / 2.0 - 19.0 * u * up + 1.3 * u),
                            (x, y - 19.0 * u * up),
                        ],
                        false,
                    ),
                    k.post,
                    1.7 * u,
                    false,
                );
            }
        }
        p.fill(rect(x - 1.7 * u, y - 20.0 * u, 3.4 * u, 22.0 * u), k.post);
        last = Some((x, y));
        x += 31.0 * u;
    }
    // One tree, and its shadow down the slope.
    let tx = peak - r.range(0.02, 0.06) * w;
    let ty = hill(tx) + 5.0 * u;
    let s = 74.0 * u;
    p.fill(
        curve(
            &[
                (tx, ty - 3.0 * u),
                (tx + 0.8 * s, ty + 0.13 * s),
                (tx + 1.75 * s, ty + 0.3 * s),
                (tx + 2.1 * s, ty + 0.52 * s),
                (tx + 1.35 * s, ty + 0.55 * s),
                (tx + 0.6 * s, ty + 0.27 * s),
                (tx, ty + 3.0 * u),
            ],
            true,
        ),
        k.hill[2],
    );
    p.fill(
        poly(&[(tx - 5.0 * u, ty), (tx - 3.0 * u, ty - 0.9 * s), (tx + 3.0 * u, ty - 0.9 * s), (tx + 6.0 * u, ty)]),
        k.wood,
    );
    p.line(trace(&[(tx, ty - 0.5 * s), (tx + 0.24 * s, ty - 0.86 * s)]), k.wood, 3.0 * u, true);
    let crown: Vec<(f32, f32, f32)> = (0..15)
        .map(|i| {
            let a = i as f32 * 2.4;
            let d = (i as f32 / 15.0).sqrt();
            (a.cos() * d * 0.5, a.sin() * d * 0.4 - 1.18, r.range(0.2, 0.3))
        })
        .collect();
    for (i, c) in [k.leaf[2], k.leaf[1], k.leaf[0]].into_iter().enumerate() {
        let m = i as f32;
        for q in crown.iter().skip(i * 2) {
            p.fill(circle(tx + (q.0 - 0.09 * m) * s, ty + (q.1 - 0.075 * m) * s, q.2 * s * (1.0 - 0.27 * m)), c);
        }
    }
    // Grass in front, with flowers in it.
    let front =
        |x: f32| h * 0.93 - h * 0.05 * (x / w * 2.6 + seed as f32).sin() + h * 0.008 * noise2(x / w * 14.0, 8.0, seed);
    for (i, c) in k.front.into_iter().enumerate() {
        let edge: Vec<P> = hills(w, 4.5 * u, |x| front(x) + i as f32 * 0.035 * h)
            .iter()
            .enumerate()
            .map(|(n, q)| (q.0, q.1 - if n % 2 == 0 { 0.0 } else { r.range(3.0, 11.0) * u }))
            .collect();
        p.fill(below(&edge, h + 9.0), c);
        for _ in 0..42 {
            let x = r.range(0.0, w);
            let y = front(x) + (i as f32 * 0.035 + r.range(0.012, 0.05)) * h;
            let (c, s) = (r.pick(&k.bloom), r.range(2.2, 4.4) * u);
            p.line(trace(&[(x, y), (x + r.range(-2.0, 2.0) * u, y + 9.0 * u)]), k.hill[1], 1.3 * u, false);
            for a in 0..5 {
                let a = a as f32 * 1.2566;
                p.fill(circle(x + a.cos() * s * 0.72, y + a.sin() * s * 0.6, s * 0.52), c);
            }
            p.fill(circle(x, y, s * 0.36), if c == k.bloom[1] { k.wood } else { k.bloom[1] });
        }
    }
}
