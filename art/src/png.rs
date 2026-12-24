//! Writes a scene as a PNG with a palette. Flat inks need few colours, so the file is a quarter of the size.
use std::collections::HashMap;
use tiny_skia::Pixmap;

type Rgb = [u8; 3];
fn apart(a: Rgb, b: Rgb) -> u32 {
    // The eye sees a change in green most and in blue least.
    let d = |i: usize| (a[i] as i32 - b[i] as i32).pow(2) as u32;
    3 * d(0) + 6 * d(1) + 2 * d(2)
}

/// The picture as a PNG file with at most 256 colours. Every pixel of a scene is solid.
pub fn small(m: &Pixmap) -> Option<Vec<u8>> {
    let px = m.data();
    let mut count: HashMap<Rgb, u32> = HashMap::new();
    for p in px.chunks_exact(4) {
        *count.entry([p[0], p[1], p[2]]).or_default() += 1;
    }
    let mut all: Vec<(Rgb, u32)> = count.into_iter().collect();
    all.sort_unstable_by_key(|&(c, n)| (std::cmp::Reverse(n), c));
    // The inks come first, by how much paper they cover. The mixed colours along cut edges join the nearest one.
    let mut palette: Vec<Rgb> = Vec::with_capacity(256);
    for near in [60, 14, 0] {
        for &(c, _) in &all {
            if palette.len() < 256 && palette.iter().all(|&p| apart(p, c) > near) {
                palette.push(c);
            }
        }
    }
    let place: HashMap<Rgb, u8> = all
        .iter()
        .map(|&(c, _)| (c, (0..palette.len()).min_by_key(|&i| apart(palette[i], c)).unwrap_or(0) as u8))
        .collect();
    let spots: Vec<u8> = px.chunks_exact(4).map(|p| place[&[p[0], p[1], p[2]]]).collect();

    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, m.width(), m.height());
    e.set_color(png::ColorType::Indexed);
    e.set_depth(png::BitDepth::Eight);
    e.set_palette(palette.concat());
    e.set_compression(png::Compression::Best);
    e.set_filter(png::FilterType::NoFilter);
    e.write_header().ok()?.write_image_data(&spots).ok()?;
    Some(out)
}
