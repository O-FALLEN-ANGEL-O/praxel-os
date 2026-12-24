//! Ember: a camp fire on a hill. Its light goes out in rings, from orange to aubergine.
use crate::{kit::*, Hour};
use std::f32::consts::TAU;

const CHALK: Ink = Ink::hex(0xFBF6EA);

struct Inks {
    /// From the fire outwards.
    glow: [Ink; 6],
    /// Far to near.
    hill: [Ink; 4],
    lit: Ink,
    flame: [Ink; 3],
    spark: Ink,
    tent: [Ink; 2],
    stars: bool,
}
fn inks(hour: Hour) -> Inks {
    let i = Ink::hex;
    let g = |a: [u32; 6]| a.map(Ink::hex);
    let f = |a: [u32; 4]| a.map(Ink::hex);
    match hour {
        Hour::Dawn => Inks {
            glow: g([0xFFF3DA, 0xFCD3A4, 0xF5A777, 0xE07F66, 0xB45C63, 0x8A4660]),
            hill: f([0xA04B5B, 0x7A3650, 0x552545, 0x381836]),
            lit: i(0xF8B27F),
            flame: [i(0xF05A28), i(0xFBA53B), CHALK],
            spark: i(0xFFE7B8),
            tent: [i(0xF2D9B5), i(0xB9805F)],
            stars: false,
        },
        Hour::Day => Inks {
            glow: g([0xFFF0D2, 0xFBC98E, 0xF29A62, 0xDD6A45, 0xAF4447, 0x7C2C48]),
            hill: f([0x8E3247, 0x67233F, 0x441735, 0x2C0E28]),
            lit: i(0xF5A468),
            flame: [i(0xE95420), i(0xFBA53B), CHALK],
            spark: i(0xFFE3AE),
            tent: [i(0xF2D3A6), i(0xA9684F)],
            stars: false,
        },
        Hour::Dusk => Inks {
            glow: g([0xFFDDA0, 0xF5A15A, 0xE4642F, 0xA93A3F, 0x64214A, 0x37123A]),
            hill: f([0x55193F, 0x3D1235, 0x290C28, 0x19071A]),
            lit: i(0xE77A3F),
            flame: [i(0xE95420), i(0xFBA53B), CHALK],
            spark: i(0xFFD591),
            tent: [i(0xE9B27C), i(0x7F3E3D)],
            stars: true,
        },
        Hour::Night => Inks {
            glow: g([0xF9C77C, 0xDB7436, 0x9C3A34, 0x561D3E, 0x2E1031, 0x1A0A20]),
            hill: f([0x2F0F2D, 0x220A23, 0x170619, 0x0D030F]),
            lit: i(0xC9602F),
            flame: [i(0xE95420), i(0xFBA53B), CHALK],
            spark: i(0xFFC777),
            tent: [i(0xD08F5C), i(0x5A2A30)],
            stars: true,
        },
    }
}

/// Someone sitting by the fire, seen from the side. `s` is their size; a negative one looks the other way.
fn sitting(p: &mut Press, x: f32, y: f32, s: f32, dark: Ink, lit: Ink) {
    let a = s.abs();
    p.fill(
        curve(
            &[
                (x - 0.3 * s, y),
                (x - 0.34 * s, y - 0.5 * a),
                (x - 0.1 * s, y - 0.78 * a),
                (x + 0.12 * s, y - 0.62 * a),
                (x + 0.16 * s, y - 0.3 * a),
                (x + 0.5 * s, y - 0.34 * a),
                (x + 0.62 * s, y - 0.04 * a),
                (x + 0.6 * s, y),
            ],
            true,
        ),
        dark,
    );
    p.fill(circle(x + 0.04 * s, y - 0.96 * a, 0.19 * a), dark);
    p.line(
        curve(
            &[
                (x + 0.13 * s, y - 0.66 * a),
                (x + 0.19 * s, y - 0.36 * a),
                (x + 0.5 * s, y - 0.36 * a),
                (x + 0.62 * s, y - 0.06 * a),
            ],
            false,
        ),
        lit,
        0.06 * a,
        true,
    );
    p.line(
        curve(&[(x + 0.15 * s, y - 1.09 * a), (x + 0.22 * s, y - 0.98 * a), (x + 0.17 * s, y - 0.85 * a)], false),
        lit,
        0.055 * a,
        true,
    );
}
fn pine(p: &mut Press, x: f32, y: f32, s: f32, c: Ink, r: &mut Rng) {
    p.fill(rect(x - 0.035 * s, y - 0.2 * s, 0.07 * s, 0.24 * s), c);
    for i in 0..5 {
        let (f, top) = (1.0 - i as f32 / 5.6, y - s * (0.12 + 0.17 * i as f32));
        let (a, b) = (0.27 * s * f * r.range(0.86, 1.12), 0.27 * s * f * r.range(0.86, 1.12));
        p.fill(
            poly(&[
                (x - a, top + 0.03 * s),
                (x - 0.02 * s, top - 0.27 * s),
                (x + 0.02 * s, top - 0.27 * s),
                (x + b, top + 0.03 * s),
                (x + 0.3 * b, top - 0.02 * s),
                (x - 0.3 * a, top - 0.02 * s),
            ]),
            c,
        );
    }
}

pub fn draw(p: &mut Press, hour: Hour, seed: u32) {
    let k = inks(hour);
    let mut r = Rng::new(seed);
    let (w, h, u) = (p.w, p.h, p.u);
    let tall = p.shape() < 0.8;
    let c = (w * if tall { r.range(0.4, 0.56) } else { r.range(0.52, 0.62) }, h * if tall { 0.74 } else { 0.735 });
    let reach =
        [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].iter().map(|q| (q.0 - c.0).hypot(q.1 - c.1)).fold(0.0, f32::max)
            * 1.03;
    p.paper(k.glow[5]);
    const RINGS: usize = 26;
    for i in (0..RINGS).rev() {
        let t = (i + 1) as f32 / RINGS as f32;
        let ring: Vec<P> = (0..44)
            .map(|j| {
                let a = j as f32 / 44.0 * TAU;
                let d =
                    reach * t.powf(1.42) * (1.0 + 0.05 * noise2(a.cos() * 1.6 + i as f32 * 0.21, a.sin() * 1.6, seed));
                (c.0 + a.cos() * d, c.1 + a.sin() * d * 0.94)
            })
            .collect();
        p.fill(curve(&ring, true), ramp(&k.glow, (i as f32 / (RINGS - 1) as f32).powf(0.86)));
    }
    if k.stars {
        for _ in 0..110 {
            let q = (r.range(0.0, w), r.range(0.0, h * 0.56));
            if (q.0 - c.0).hypot(q.1 - c.1) > reach * 0.52 {
                p.fill(circle(q.0, q.1, r.range(0.6, 1.8) * u), k.glow[5].mix(CHALK, r.range(0.25, 0.8)));
            }
        }
    }
    // Hills. The fire stands on the third, at its highest place.
    let far = |x: f32| h * 0.68 + h * 0.07 * fbm(x / w * 3.1 + 2.0, 1.0, seed ^ 5, 3) - h * 0.02;
    let mid = |x: f32| h * 0.755 + h * 0.06 * fbm(x / w * 2.3 + 8.0, 4.0, seed ^ 9, 3);
    let own = |x: f32| {
        let d = (x - c.0) / (0.34 * w.max(h * 0.8));
        c.1 + h * 0.012 + h * 0.13 * (1.0 - (-d * d * 1.3).exp()) + h * 0.012 * noise2(x / w * 7.0, 2.0, seed)
    };
    p.fill(below(&hills(w, 7.0 * u, far), h + 9.0), k.hill[0]);
    p.fill(below(&hills(w, 7.0 * u, mid), h + 9.0), k.hill[1]);
    let top = hills(w, 5.0 * u, own);
    p.fill(below(&top, h + 9.0), k.hill[2]);
    // The ground near the fire is lit.
    let lit: Vec<P> = (0..=40).map(|i| c.0 + (i as f32 / 20.0 - 1.0) * 118.0 * u).map(|x| (x, own(x))).collect();
    let back = lit.iter().rev().map(|q| (q.0, q.1 + (9.0 * u) * (1.0 - ((q.0 - c.0) / (118.0 * u)).powi(2)).max(0.0)));
    p.fill(poly(&lit.iter().copied().chain(back).collect::<Vec<_>>()), k.lit);

    // The tent, its side to the fire in the light.
    let (tx, ts) = (c.0 - 150.0 * u, 74.0 * u);
    let ty = own(tx) + 5.0 * u;
    p.fill(
        poly(&[
            (tx - 0.95 * ts, ty + 3.0 * u),
            (tx - 0.12 * ts, ty - 0.92 * ts),
            (tx + 0.2 * ts, ty - 0.92 * ts),
            (tx + 0.62 * ts, ty),
        ]),
        k.tent[1],
    );
    p.fill(
        poly(&[(tx - 0.1 * ts, ty + 2.0 * u), (tx + 0.2 * ts, ty - 0.94 * ts), (tx + 0.86 * ts, ty - 1.0 * u)]),
        k.tent[0],
    );
    p.fill(poly(&[(tx + 0.22 * ts, ty), (tx + 0.2 * ts, ty - 0.72 * ts), (tx + 0.46 * ts, ty)]), k.hill[2]);
    p.line(trace(&[(tx + 0.2 * ts, ty - 0.92 * ts), (tx + 0.2 * ts, ty - 1.06 * ts)]), k.tent[0], 2.2 * u, false);
    // Two people, one on each side.
    sitting(p, c.0 - 58.0 * u, own(c.0 - 58.0 * u) + 2.0 * u, 34.0 * u, k.hill[3], k.lit);
    sitting(p, c.0 + 60.0 * u, own(c.0 + 60.0 * u) + 2.0 * u, -31.0 * u, k.hill[3], k.lit);
    // Logs and flames.
    let y = own(c.0) + 1.0 * u;
    for (a, b) in [(-22.0, 17.0), (20.0, -19.0)] {
        p.line(trace(&[(c.0 + a * u, y + 1.5 * u), (c.0 + b * u, y - 6.0 * u)]), k.hill[3], 6.5 * u, true);
    }
    for (i, s) in [1.0f32, 0.68, 0.38].into_iter().enumerate() {
        let (f, lean) = (44.0 * u * s, r.range(-0.12, 0.12) * 44.0 * u);
        p.fill(
            curve(
                &[
                    (c.0 - 0.42 * f, y - 5.0 * u),
                    (c.0 - 0.46 * f, y - 0.42 * f),
                    (c.0 - 0.16 * f, y - 0.8 * f),
                    (c.0 + lean, y - 1.5 * f - 4.0 * u),
                    (c.0 + 0.2 * f, y - 0.86 * f),
                    (c.0 + 0.44 * f, y - 0.46 * f),
                    (c.0 + 0.4 * f, y - 5.0 * u),
                ],
                true,
            ),
            k.flame[i],
        );
    }
    // Sparks go up and drift with the wind.
    let wind = r.range(0.25, 0.6) * if r.chance(0.5) { 1.0 } else { -1.0 };
    for _ in 0..64 {
        let t = r.unit().powf(1.3);
        let up = t * h * 0.56;
        let x = c.0
            + r.range(-10.0, 10.0) * u
            + wind * up * t
            + 34.0 * u * t * noise2(up / h * 9.0, r.range(0.0, 9.0), seed);
        p.fill(circle(x, y - 56.0 * u - up, r.range(1.0, 2.9) * u * (1.0 - 0.62 * t)), k.spark.mix(k.glow[3], t * 0.5));
    }
    // Pines at the edges, in front of everything.
    let front = |x: f32| {
        h * 0.955 - h * 0.075 * ((x / w - 0.5).abs() * 2.0).powi(2) + h * 0.012 * noise2(x / w * 9.0, 7.0, seed)
    };
    for i in 0..26 {
        let e = r.unit().powf(1.5) * 0.36;
        let x = w * if i % 2 == 0 { e } else { 1.0 - e };
        let s = r.range(120.0, 215.0) * u * (1.0 - e * 1.5);
        pine(p, x, front(x) + 8.0 * u, s, k.hill[3], &mut r);
    }
    p.fill(below(&hills(w, 6.0 * u, front), h + 9.0), k.hill[3]);
}
