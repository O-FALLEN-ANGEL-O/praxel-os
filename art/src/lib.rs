//! PraxelOS wallpapers. Each scene is drawn like a screen print: a few flat inks, cut edges, no fades.
//! The server and the Windows app share this crate, so a wallpaper fits any screen exactly.
pub mod kit;
pub mod png;
mod scenes;
pub use kit::{Ink, Press};
pub use tiny_skia::Pixmap;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hour {
    Dawn,
    Day,
    Dusk,
    Night,
}
impl Hour {
    pub const ALL: [Hour; 4] = [Hour::Dawn, Hour::Day, Hour::Dusk, Hour::Night];
    pub fn parse(s: &str) -> Option<Hour> {
        Some(match s {
            "dawn" => Hour::Dawn,
            "day" => Hour::Day,
            "dusk" => Hour::Dusk,
            "night" => Hour::Night,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        ["dawn", "day", "dusk", "night"][self as usize]
    }
    /// The light at an hour of the day, 0 to 23.
    pub fn at(hour: u32) -> Hour {
        match hour {
            5..=7 => Hour::Dawn,
            8..=16 => Hour::Day,
            17..=19 => Hour::Dusk,
            _ => Hour::Night,
        }
    }
}
pub struct Scene {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    draw: fn(&mut Press, Hour, u32),
}
pub const SCENES: [Scene; 10] = [
    Scene {
        id: "ridge",
        name: "Ridge hut",
        about: "Mountain ridges, pines and one hut with its lamp on",
        draw: scenes::ridge::draw,
    },
    Scene { id: "tea", name: "Tea hills", about: "Rows of tea following the hills", draw: scenes::tea::draw },
    Scene {
        id: "harbour",
        name: "Harbour",
        about: "Stacked houses, boats and their reflections",
        draw: scenes::harbour::draw,
    },
    Scene {
        id: "rooftops",
        name: "Rooftops",
        about: "Water tanks, washing lines and kites",
        draw: scenes::rooftops::draw,
    },
    Scene {
        id: "meadow",
        name: "Meadow",
        about: "A green hill, white clouds and one tree",
        draw: scenes::meadow::draw,
    },
    Scene { id: "folds", name: "Folds", about: "Pleated paper, opened like a fan", draw: scenes::folds::draw },
    Scene { id: "swell", name: "Swell", about: "Long waves, one behind the other", draw: scenes::swell::draw },
    Scene {
        id: "ember",
        name: "Ember",
        about: "A camp fire on a hill and its rings of light",
        draw: scenes::ember::draw,
    },
    Scene { id: "facets", name: "Facets", about: "Mountains folded from paper triangles", draw: scenes::facets::draw },
    Scene { id: "pebbles", name: "Pebbles", about: "Smooth stones in raked sand", draw: scenes::pebbles::draw },
];
/// The largest picture this will draw, which keeps a wrong number from eating all the memory.
pub const MAX: u32 = 5120;

pub fn draw(id: &str, hour: Hour, seed: u32, w: u32, h: u32) -> Option<Pixmap> {
    let s = SCENES.iter().find(|s| s.id == id)?;
    let mut p = Press::new(w.clamp(64, MAX), h.clamp(64, MAX))?;
    (s.draw)(&mut p, hour, seed);
    Some(p.map)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_scene_covers_the_page_at_any_shape() {
        for s in &SCENES {
            for (n, h) in Hour::ALL.into_iter().enumerate() {
                for (w, t) in [(320, 200), (150, 320), (420, 180)] {
                    let m = draw(s.id, h, n as u32 + 1, w, t).unwrap();
                    assert!(
                        m.pixels().iter().all(|p| p.alpha() == 255),
                        "{} {} leaves a hole at {w}x{t}",
                        s.id,
                        h.name()
                    );
                }
            }
        }
        assert!(draw("nothing", Hour::Day, 1, 100, 100).is_none());
    }
    #[test]
    fn the_moon_keeps_clear_of_the_clock() {
        for (w, h) in [(1366, 768), (390, 844), (820, 1180), (844, 390)] {
            let p = Press::new(w, h).unwrap();
            for seed in 0..200 {
                let (x, _) = p.aloft(&mut kit::Rng::new(seed));
                assert!(x > p.w * 0.36, "{w}x{h}");
            }
        }
    }
    #[test]
    fn a_small_picture_looks_like_the_big_one() {
        for s in &SCENES {
            let m = draw(s.id, Hour::Dusk, 4, 480, 300).unwrap();
            let small = png::small(&m).unwrap();
            assert!(small.len() * 2 < m.encode_png().unwrap().len(), "{} did not get smaller", s.id);
            let back = Pixmap::decode_png(&small).unwrap();
            let far = |a: u8, b: u8| (a as i32 - b as i32).abs();
            let off: i64 = m.data().iter().zip(back.data()).map(|(a, b)| far(*a, *b) as i64).sum();
            assert!(off < m.data().len() as i64, "{} changed colour", s.id);
        }
    }
    #[test]
    fn the_same_seed_gives_the_same_picture() {
        let a = |s| draw("ridge", Hour::Dusk, s, 200, 120).unwrap();
        assert_eq!(a(7).data(), a(7).data());
    }
}
