//! Facets: mountains and a lake, folded from paper triangles. Which way a triangle faces decides how light it is.
use crate::{kit::*, Hour};

const CHALK: Ink = Ink::hex(0xFBF6EA);

struct Inks {
    /// From the upper edge down to the mountains.
    sky: [Ink; 4],
    /// In the light, as it is, in the shade.
    far: [Ink; 3],
    near: [Ink; 3],
    snow: [Ink; 2],
    warm: Ink,
    lake: [Ink; 3],
    orb: Ink,
}
fn inks(hour: Hour) -> Inks {
    let i = Ink::hex;
    match hour {
        Hour::Dawn => Inks {
            sky: [i(0x9DBFD6), i(0xD9CBD0), i(0xF6CDB4), i(0xFBE5CF)],
            far: [i(0xE9B7A2), i(0x9F8FA3), i(0x5F6E8F)],
            near: [i(0xC9705A), i(0x4F5875), i(0x27385A)],
            snow: [CHALK, i(0xD9B9B5)],
            warm: i(0xF29B6C),
            lake: [i(0xF7D5BD), i(0xA9A9BC), i(0x4E6485)],
            orb: i(0xFFF3DC),
        },
        Hour::Day => Inks {
            sky: [i(0x6FB6E6), i(0x9ED0EF), i(0xC9E6F5), i(0xEAF5F7)],
            far: [i(0xA9D3EA), i(0x6CA9D2), i(0x3E7EB0)],
            near: [i(0x5EB2D8), i(0x2576A8), i(0x16476F)],
            snow: [CHALK, i(0xBBD8E8)],
            warm: i(0xF4C27A),
            lake: [i(0xBFE4EE), i(0x4FA5C9), i(0x1F6A97)],
            orb: CHALK,
        },
        Hour::Dusk => Inks {
            sky: [i(0x2B3B63), i(0x6A5A78), i(0xC97668), i(0xF3B07C)],
            far: [i(0xB8707A), i(0x67587F), i(0x3A4066)],
            near: [i(0x8A4F62), i(0x343859), i(0x191F3A)],
            snow: [i(0xF8D2B0), i(0x9A7A8E)],
            warm: i(0xEF8A55),
            lake: [i(0xF0A97E), i(0x7A5F7C), i(0x2D3558)],
            orb: i(0xFCE0AE),
        },
        Hour::Night => Inks {
            sky: [i(0x070D1A), i(0x0D1830), i(0x152A4B), i(0x224369)],
            far: [i(0x2F5A86), i(0x1C3B62), i(0x112643)],
            near: [i(0x1D4B77), i(0x10294A), i(0x081528)],
            snow: [i(0xA9C6DE), i(0x3E6188)],
            warm: i(0x2E6E94),
            lake: [i(0x3B6E98), i(0x17385C), i(0x0A1C34)],
            orb: i(0xE9F1F5),
        },
    }
}

pub fn draw(p: &mut Press, hour: Hour, seed: u32) {
    let k = inks(hour);
    let mut r = Rng::new(seed);
    let (w, h, u) = (p.w, p.h, p.u);
    let tall = p.shape() < 0.8;
    p.paper(k.sky[0]);
    // A sheet of triangles over `x` and `y`: points a little out of line, each square folded along one diagonal.
    let sheet = |p: &mut Press,
                 r: &mut Rng,
                 size: f32,
                 from: f32,
                 to: f32,
                 place: &dyn Fn(f32, f32) -> P,
                 ink: &dyn Fn(P, P, P, f32) -> Option<Ink>| {
        let (nx, ny) = ((w / size).ceil() as usize + 2, ((to - from) / size).ceil().max(1.0) as usize + 1);
        let pts: Vec<Vec<P>> = (0..=ny)
            .map(|j| {
                (0..=nx)
                    .map(|i| {
                        place(
                            (i as f32 - 1.0 + r.range(-0.33, 0.33) + if j % 2 == 0 { 0.0 } else { 0.5 }) * size,
                            from + (j as f32 + if j == 0 || j == ny { 0.0 } else { r.range(-0.3, 0.3) }) * (to - from)
                                / ny as f32,
                        )
                    })
                    .collect()
            })
            .collect();
        for j in 0..ny {
            for i in 0..nx {
                let (a, b, c, d) = (pts[j][i], pts[j][i + 1], pts[j + 1][i], pts[j + 1][i + 1]);
                let two = if j % 2 == 0 { [[a, b, c], [b, d, c]] } else { [[a, b, d], [a, d, c]] };
                for t in two {
                    if let Some(c) = ink(t[0], t[1], t[2], r.unit()) {
                        let path = poly(&t);
                        // The thin line of the same ink closes the seam to the next triangle.
                        p.fill(path.clone(), c);
                        p.line(path, c, 0.9, true);
                    }
                }
            }
        }
    };
    let cell = 118.0 * u;
    let land = h * if tall { 0.6 } else { 0.56 };
    let (ox, oy) = p.aloft(&mut r);
    let orb = (ox, if matches!(hour, Hour::Dawn | Hour::Dusk) { land * 0.78 } else { oy });
    sheet(p, &mut r, cell, -cell * 0.6, h * 0.82, &|x, y| (x, y), &|a, b, c, n| {
        let (x, y) = ((a.0 + b.0 + c.0) / 3.0, (a.1 + b.1 + c.1) / 3.0);
        let near = (1.0 - (x - orb.0).hypot(y - orb.1) / (330.0 * u)).max(0.0);
        Some(
            ramp(&k.sky, y / (h * 0.62) + (n - 0.5) * 0.13)
                .mix(k.orb, near * if hour == Hour::Night { 0.24 } else { 0.55 }),
        )
    });
    // The sun or the moon is folded too: eight sides.
    let s = 38.0 * u;
    let round: Vec<P> = (0..8)
        .map(|i| (i as f32 + 0.5) * std::f32::consts::FRAC_PI_4)
        .map(|a| (orb.0 + a.cos() * s, orb.1 + a.sin() * s))
        .collect();
    p.fill(poly(&round), k.orb);
    p.fill(poly(&[round[0], round[1], round[2], orb]), k.orb.mix(k.sky[2], 0.22));

    // Two ranges. Each point has a height above the shore, and the height gives the slope that the light falls on.
    for (n, (ink, base, high, size)) in
        [(&k.far, land, h * 0.33, 92.0 * u), (&k.near, land + h * 0.075, h * 0.41, 104.0 * u)].into_iter().enumerate()
    {
        let id = seed.wrapping_mul(7).wrapping_add(n as u32 * 31);
        let wide = w.max(h * 0.9);
        let ridge = |x: f32| {
            let t = x / wide * if n == 0 { 4.2 } else { 3.0 } + n as f32 * 5.7;
            // Low in the middle for the near range, so the far one shows.
            let hold = if n == 0 { 1.0 } else { 0.32 + 0.85 * ((x / w - 0.47) * 2.0).abs().powf(1.15) };
            ((1.0 - noise2(t, 0.5, id).abs()) * 0.72 + 0.28 * fbm(t * 2.6, 3.0, id, 2)) * hold
        };
        let top = |x: f32| base - high * ridge(x).max(0.05);
        const ROWS: usize = 5;
        let nx = (w / size).ceil() as usize + 3;
        let pts: Vec<Vec<P>> = (0..=ROWS)
            .map(|j| {
                (0..=nx)
                    .map(|i| {
                        let edge = j == 0 || j == ROWS;
                        let x = (i as f32 - 1.3
                            + if j % 2 == 0 { 0.0 } else { 0.5 }
                            + if edge { r.range(-0.2, 0.2) } else { r.range(-0.36, 0.36) })
                            * size;
                        let t = j as f32 / ROWS as f32;
                        (
                            x,
                            top(x)
                                + (base + 5.0 * u - top(x))
                                    * (t + if edge { 0.0 } else { r.range(-0.07, 0.07) }).powf(1.1),
                        )
                    })
                    .collect()
            })
            .collect();
        for j in 0..ROWS {
            for i in 0..nx {
                let (a, b, c, d) = (pts[j][i], pts[j][i + 1], pts[j + 1][i], pts[j + 1][i + 1]);
                for t in if j % 2 == 0 { [[a, b, c], [b, d, c]] } else { [[a, b, d], [a, d, c]] } {
                    let mid = ((t[0].0 + t[1].0 + t[2].0) / 3.0, (t[0].1 + t[1].1 + t[2].1) / 3.0);
                    // Light comes from the left: a slope that rises to the right lies in it.
                    let slope = (top(mid.0 + size * 0.45) - top(mid.0 - size * 0.45)) / size;
                    let light = (0.5 - slope * 0.62 + r.range(-0.2, 0.2)).clamp(0.0, 1.0);
                    let up = (base - mid.1) / high;
                    let mut c = ramp(&[ink[2], ink[1], ink[0]], light);
                    if up > 0.56 + 0.1 * r.unit() {
                        c = if light > 0.45 { k.snow[0] } else { k.snow[1] };
                    } else if light > 0.66 && n == 1 {
                        c = c.mix(k.warm, 0.3 + 0.35 * r.unit());
                    }
                    let path = poly(&t);
                    p.fill(path.clone(), c);
                    p.line(path, c, 0.9, true);
                }
            }
        }
    }
    // The lake holds the colours of what stands above it.
    let shore = land + h * 0.078;
    p.fill(rect(0.0, shore, w, h - shore), k.lake[1]);
    sheet(p, &mut r, 130.0 * u, shore, h + 20.0 * u, &|x, y| (x, y), &|a, b, c, n| {
        let (x, y) = ((a.0 + b.0 + c.0) / 3.0, (a.1 + b.1 + c.1) / 3.0);
        let t = (y - shore) / (h - shore);
        let shine = (1.0 - (x - orb.0).abs() / (150.0 * u + 150.0 * u * t)).max(0.0) * 0.8;
        Some(
            ramp(&[k.lake[0], k.lake[1], k.lake[2]], (t * 0.92 + (n - 0.5) * 0.34).clamp(0.0, 1.0))
                .mix(k.lake[0], shine * (0.3 + 0.5 * n)),
        )
    });
}
