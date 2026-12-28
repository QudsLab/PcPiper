// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The picture of a program, from the file its package brought along.
const SIZE: u32 = 48;

/// None when the program has no picture.
pub fn png(path: &str) -> Option<Vec<u8>> {
    let f = whoisthere_core::win::apps::picture_of(path)?; if std::fs::metadata(&f).ok()?.len() > 16 << 20 { return None; } let b = std::fs::read(&f).ok()?;
    match f.extension()?.to_str()? { "svg" => drawn(&b), "icns" => small(best(&b)?), _ => small(&b) }
}
fn small(b: &[u8]) -> Option<Vec<u8>> {
    let i = image::load_from_memory_with_format(b, image::ImageFormat::Png).ok()?; let i = if i.width() > SIZE || i.height() > SIZE { i.resize(SIZE, SIZE, image::imageops::FilterType::Triangle) } else { i };
    let mut o = std::io::Cursor::new(vec![]); i.to_rgba8().write_to(&mut o, image::ImageFormat::Png).ok()?; Some(o.into_inner())
}
fn drawn(b: &[u8]) -> Option<Vec<u8>> {
    use resvg::{tiny_skia::{Pixmap, Transform}, usvg}; let t = usvg::Tree::from_data(b, &usvg::Options::default()).ok()?; let s = t.size(); let k = SIZE as f32 / s.width().max(s.height()); let mut m = Pixmap::new(SIZE, SIZE)?;
    resvg::render(&t, Transform::from_scale(k, k).post_translate((SIZE as f32 - s.width() * k) / 2.0, (SIZE as f32 - s.height() * k) / 2.0), &mut m.as_mut()); m.encode_png().ok()
}
/// A file of macOS holds the picture in many sizes. The smallest PNG that is large enough is taken, else the largest.
fn best(b: &[u8]) -> Option<&[u8]> {
    if !b.starts_with(b"icns") { return None; } let (mut at, mut l) = (8, vec![]);
    while let Some(h) = b.get(at..at + 8) { let n = u32::from_be_bytes(h[4..8].try_into().unwrap()) as usize; if n < 8 { break; } if let Some(d) = b.get(at + 8..at + n) { if d.starts_with(b"\x89PNG\r\n\x1a\n") && d.len() > 24 { l.push((u32::from_be_bytes(d[16..20].try_into().unwrap()), d)); } } at += n; }
    l.sort_by_key(|x| x.0); l.iter().find(|x| x.0 >= SIZE * 2).or(l.last()).map(|x| x.1)
}
#[test]
fn takes_the_right_size() {
    let png = |n: u32| { let mut o = std::io::Cursor::new(vec![]); image::RgbaImage::new(n, n).write_to(&mut o, image::ImageFormat::Png).unwrap(); o.into_inner() }; let mut b = b"icns\0\0\0\0".to_vec();
    for (k, n) in [(b"ic07", 128u32), (b"ic10", 1024), (b"ic11", 32)] { let p = png(n); b.extend(k); b.extend((p.len() as u32 + 8).to_be_bytes()); b.extend(p); }
    let wide = |b: &[u8]| image::load_from_memory(b).unwrap().width(); assert_eq!(wide(best(&b).unwrap()), 128); assert_eq!(wide(&small(best(&b).unwrap()).unwrap()), SIZE); assert!(best(b"icns\0\0\0\0ic07\0\0\0\0").is_none());
    assert_eq!(wide(&drawn(br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="8"><rect width="16" height="8" fill="red"/></svg>"#).unwrap()), SIZE);
}
