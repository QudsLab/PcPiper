// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The picture of a program, taken from its own file.
use std::ptr::null_mut;
use whoisthere_core::win::wide;
use windows_sys::Win32::{Graphics::Gdi::*, UI::WindowsAndMessaging::*};

/// None when the program has no picture.
pub fn png(path: &str) -> Option<Vec<u8>> {
    let (w, h, px) = unsafe { pixels(path) }?;
    let mut out = vec![];
    let mut e = png::Encoder::new(&mut out, w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().ok()?.write_image_data(&px).ok()?;
    Some(out)
}

unsafe fn pixels(path: &str) -> Option<(u32, u32, Vec<u8>)> {
    let mut icon = null_mut();
    if PrivateExtractIconsW(wide(path).as_ptr(), 0, 48, 48, &mut icon, null_mut(), 1, 0) == 0 || icon.is_null() { return None; }
    let mut i: ICONINFO = std::mem::zeroed();
    let ok = GetIconInfo(icon, &mut i) != 0;
    DestroyIcon(icon);
    if !ok { return None; }
    let mut b: BITMAP = std::mem::zeroed();
    let known = !i.hbmColor.is_null() && GetObjectW(i.hbmColor, size_of::<BITMAP>() as i32, (&mut b as *mut BITMAP).cast()) != 0 && (1..=256).contains(&b.bmWidth) && (1..=256).contains(&b.bmHeight);
    let out = known.then(|| {
        let (w, h) = (b.bmWidth, b.bmHeight);
        let mut head: BITMAPINFO = std::mem::zeroed();
        head.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut read = |bmp| { let mut v = vec![0u8; (w * h * 4) as usize]; let dc = GetDC(null_mut()); GetDIBits(dc, bmp, 0, h as u32, v.as_mut_ptr().cast(), &mut head, DIB_RGB_COLORS); ReleaseDC(null_mut(), dc); v };
        let mut px = read(i.hbmColor);
        if px.chunks_exact(4).all(|p| p[3] == 0) { // an old icon: a second picture says what is see-through
            let mask = read(i.hbmMask);
            for (p, m) in px.chunks_exact_mut(4).zip(mask.chunks_exact(4)) { p[3] = if m[0] == 0 { 255 } else { 0 }; }
        }
        for p in px.chunks_exact_mut(4) { p.swap(0, 2); }
        (w as u32, h as u32, px)
    });
    if !i.hbmColor.is_null() { DeleteObject(i.hbmColor); }
    if !i.hbmMask.is_null() { DeleteObject(i.hbmMask); }
    out
}
