//! Swell: long waves, one behind the other, each cut from a stack of sheets that grow darker downwards.
use crate::{kit::*, Hour};
use std::f32::consts::TAU;

const CHALK: Ink = Ink::hex(0xFBF6EA);

struct Inks {
    sky: [Ink; 3],
    orb: Ink,
    /// Far to near.
    row: [Ink; 7],
    light: Ink,
    deep: Ink,
}
/// Four sets of inks. The seed picks one.
fn inks(hour: Hour, set: u32) -> Inks {
    let i = Ink::hex;
    let mut k = match set {
        1 => Inks {
            sky: [i(0xBFDDEB), i(0xDDE9E6), i(0xF9E7CD)],
            orb: i(0xFFF7E4),
            row: [i(0xF4CE9E), i(0xEFA56F), i(0xE27650), i(0xC04D45), i(0x35708F), i(0x1F5277), i(0x143757)],
            light: i(0xFFE9C9),
            deep: i(0x0D2743),
        },
        2 => Inks {
            sky: [i(0xE9DDCB), i(0xF1E6D4), i(0xF8EFE0)],
            orb: i(0xFDF9EF),
            row: [i(0xE7CFA8), i(0xDDB483), i(0xCF9466), i(0xB5714C), i(0x8E5540), i(0x5F4238), i(0x3C2F2E)],
            light: i(0xFFF1D6),
            deep: i(0x2A2022),
        },
        3 => Inks {
            sky: [i(0xDDEBF2), i(0xE9F2F4), i(0xF6F4EA)],
            orb: i(0xFFFFFF),
            row: [i(0xC3DDEB), i(0x97C4DF), i(0x68A5D0), i(0x3F83BA), i(0x29659D), i(0x1C4A7C), i(0x12325B)],
            light: i(0xF2FAFD),
            deep: i(0x0B2142),
        },
        _ => Inks {
            sky: [i(0xD6EAE4), i(0xE7F1E6), i(0xF6F2DF)],
            orb: i(0xFFFCF0),
            row: [i(0xC9DDB5), i(0x9FC49E), i(0x6BA58D), i(0x3F8479), i(0x286665), i(0x1D4B50), i(0x15343C)],
            light: i(0xF6F7D8),
            deep: i(0x0D2429),
        },
    };
    let (over, by, sky, sky_by) = match hour {
        Hour::Dawn => (i(0xF6C9AE), 0.22, i(0xF9D9C3), 0.6),
        Hour::Day => (CHALK, 0.0, CHALK, 0.0),
        Hour::Dusk => (i(0x47263A), 0.3, i(0xD9774F), 0.52),
        Hour::Night => (i(0x0A1424), 0.6, i(0x0B1628), 0.9),
    };
    k.row = k.row.map(|c| c.mix(over, by));
    k.sky = k.sky.map(|c| c.mix(sky, sky_by));
    if hour == Hour::Dusk {
        k.sky[0] = k.sky[0].mix(i(0x3A3557), 0.5);
        k.orb = i(0xFBD9A0);
    }
    k.light = k.light.mix(over, by * 0.8);
    k.deep = k.deep.mix(over, by * 0.5);
    k
}

pub fn draw(p: &mut Press, hour: Hour, seed: u32) {
    let k = inks(hour, seed % 4);
    let mut r = Rng::new(seed);
    let (w, h, u) = (p.w, p.h, p.u);
    p.paper(k.sky[0]);
    for i in 1..24 {
        let t = i as f32 / 24.0;
        p.fill(rect(0.0, h * 0.52 * t, w, h), ramp(&k.sky, t));
    }
    if matches!(hour, Hour::Night) {
        for _ in 0..70 {
            let s = r.range(0.7, 1.7) * u;
            p.fill(circle(r.range(0.0, w), r.range(0.0, h * 0.42), s), k.orb.mix(k.sky[0], r.range(0.1, 0.6)));
        }
    }
    let (x, y) = p.aloft(&mut r);
    // By day the sun is a pale disc above the water, morning and evening it stands low.
    let low = matches!(hour, Hour::Dawn | Hour::Dusk);
    p.fill(circle(x, if low { h * 0.33 } else { y }, if low { 62.0 } else { 40.0 } * u), k.orb);

    let n = k.row.len();
    let wide = w.max(h * 0.95);
    for i in 0..n {
        let t = i as f32 / (n - 1) as f32;
        let base = h * (0.4 + 0.53 * t.powf(1.12));
        let tall = h * (0.115 - 0.03 * t);
        let (len, at) = (wide * r.range(0.95, 1.55), r.unit());
        let line = |x: f32| {
            let a = (x / len + at) * TAU;
            // A wave leans: it rises slowly and falls fast.
            base + tall
                * ((a + 0.45 * a.sin()).sin() * 0.72
                    + 0.5 * noise2(x / len * 1.9 + 7.0 * i as f32, 0.5, seed.wrapping_add(i as u32 * 13)))
        };
        let top = hills(w, 9.0 * u, line);
        let ink = k.row[i];
        const SHEETS: usize = 11;
        for s in 0..SHEETS {
            let f = s as f32 / (SHEETS - 1) as f32;
            let deep = f.powf(1.5) * h * (0.15 + 0.03 * t);
            let edge: Vec<P> = top
                .iter()
                .map(|q| (q.0, q.1 + deep * (0.62 + 0.38 * ((q.0 / len * 1.6 + at * 2.3) * TAU).sin())))
                .collect();
            p.fill(
                below(&edge, h + 9.0),
                if s == 0 {
                    ink.mix(k.light, 0.6)
                } else {
                    ramp(&[ink.mix(k.light, 0.34), ink, ink.mix(k.deep, 0.3)], f)
                },
            );
        }
    }
}
