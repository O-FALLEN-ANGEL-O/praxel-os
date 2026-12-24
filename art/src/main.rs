//! praxel-art <scene> <dawn|day|dusk|night> <seed> <width> <height> <out.png>
//! praxel-art sheet <out.png> [scene,scene] : every scene at every hour, small, on one page.
use praxel_art::{draw, Hour, Pixmap, SCENES};
use tiny_skia::{PixmapPaint, Transform};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let done = if a.first().is_some_and(|x| x == "sheet") { sheet(&a) } else { one(&a) };
    if done.is_none() {
        eprintln!("praxel-art <scene> <dawn|day|dusk|night> <seed> <width> <height> <out.png>\npraxel-art sheet <out.png> [scene,scene]");
        std::process::exit(1);
    }
}
fn one(a: &[String]) -> Option<()> {
    let n = |i: usize| a.get(i)?.parse::<u32>().ok();
    let t = std::time::Instant::now();
    let m = draw(a.first()?, Hour::parse(a.get(1)?)?, n(2)?, n(3)?, n(4)?)?;
    let ms = t.elapsed().as_millis();
    std::fs::write(a.get(5)?, praxel_art::png::small(&m)?).ok()?;
    println!("{} drawn in {ms} ms", a[5]);
    Some(())
}
fn sheet(a: &[String]) -> Option<()> {
    let want: Vec<_> = SCENES.iter().filter(|s| a.get(2).is_none_or(|w| w.split(',').any(|x| x == s.id))).collect();
    let (w, h, g) = (400u32, 250u32, 10u32);
    let (pw, ph) = (120u32, 250u32);
    let mut out = Pixmap::new((w + g) * 4 + (pw + g) * 2 + g, (h + g) * want.len() as u32 + g)?;
    out.fill(tiny_skia::Color::from_rgba8(60, 60, 60, 255));
    for (row, s) in want.iter().enumerate() {
        let y = (g + row as u32 * (h + g)) as i32;
        let mut x = g as i32;
        for (i, hr) in Hour::ALL.into_iter().enumerate() {
            let m = draw(s.id, hr, 3 + i as u32, w, h)?;
            out.draw_pixmap(x, y, m.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
            x += (w + g) as i32;
        }
        for hr in [Hour::Day, Hour::Night] {
            let m = draw(s.id, hr, 11, pw, ph)?;
            out.draw_pixmap(x, y, m.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
            x += (pw + g) as i32;
        }
    }
    out.save_png(a.get(1)?).ok()
}
