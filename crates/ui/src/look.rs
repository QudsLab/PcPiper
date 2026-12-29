// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The themes and colour pairs, the same as in `app/ui/look.js`.
use slint::{Color, ComponentHandle, Global};

/// First the dark ones, then as many light ones: page, panel, bar, raise, line inside, border, ink, text, soft text, faint text, land, empty part of a chart
pub const THEMES: [(&str, bool, [u32; 12]); 12] = [
    ("ash", true, [0x191919, 0x212121, 0x1d1d1d, 0x2a2a2a, 0x2d2d2d, 0x454545, 0xf2f2f2, 0xd0d0d0, 0xa0a0a0, 0x868686, 0x404040, 0x2e2e2e]),
    ("coal", true, [0x0d0d0d, 0x151515, 0x111111, 0x1f1f1f, 0x222222, 0x3a3a3a, 0xf2f2f2, 0xcccccc, 0x999999, 0x7f7f7f, 0x343434, 0x222222]),
    ("black", true, [0x000000, 0x0b0b0b, 0x060606, 0x181818, 0x1b1b1b, 0x343434, 0xf4f4f4, 0xcecece, 0x9a9a9a, 0x808080, 0x2f2f2f, 0x1c1c1c]),
    ("cocoa", true, [0x1c1713, 0x251e1b, 0x201b17, 0x312823, 0x342b26, 0x4e423c, 0xf4f1f0, 0xd4cfcc, 0xa59f9b, 0x8c8480, 0x493d37, 0x352c27]),
    ("moss", true, [0x141a15, 0x1c221d, 0x181e19, 0x242d26, 0x273029, 0x3d493f, 0xf0f3f1, 0xcdd1ce, 0x9ca29d, 0x818882, 0x38443a, 0x28312a]),
    ("plum", true, [0x1c161b, 0x241d23, 0x201a1f, 0x30272f, 0x332a32, 0x4d404c, 0xf4f1f4, 0xd3ced3, 0xa59da4, 0x8b838a, 0x483b47, 0x342b33]),
    ("paper", false, [0xf3f4f5, 0xffffff, 0xf3f4f5, 0xeeeff0, 0xe8e9ea, 0xcfd1d4, 0x131415, 0x333537, 0x5e6165, 0x797c80, 0xd5d7da, 0xe9eaec]),
    ("sand", false, [0xf4f1ec, 0xfffefc, 0xf3f0ea, 0xeeeae2, 0xeae6dd, 0xd3ccc0, 0x191612, 0x39342d, 0x686055, 0x837a6d, 0xdbd4c8, 0xebe7de]),
    ("mint", false, [0xeaf4ef, 0xfafdfc, 0xeaf4ef, 0xe5f3ec, 0xdfede6, 0xc2d7cd, 0x0f1612, 0x2f3733, 0x59645f, 0x737f79, 0xc8ddd3, 0xdfefe7]),
    ("rose", false, [0xf9eeef, 0xfffbfc, 0xf9eeef, 0xf8ebec, 0xf3e5e6, 0xdfcbcd, 0x191213, 0x3a3333, 0x685e5f, 0x847879, 0xe5d1d3, 0xf5e6e7]),
    ("cloud", false, [0xeaf3f8, 0xfafdff, 0xeaf3f8, 0xe6f1f8, 0xdfebf3, 0xc3d4df, 0x0f1519, 0x2f363a, 0x596268, 0x737e84, 0xc9dae5, 0xdfecf5]),
    ("lilac", false, [0xf4eff8, 0xfdfcff, 0xf4eff8, 0xf2ecf7, 0xece6f2, 0xd6cddd, 0x161218, 0x37333a, 0x635f67, 0x7f7983, 0xdcd3e3, 0xeee7f3]),
];
pub fn is_dark(theme: &str) -> bool { THEMES.iter().find(|t| t.0 == theme).unwrap_or(&THEMES[0]).1 }
/// Received and sent, for dark and then for light.
pub const PAIRS: [(&str, [u32; 2], [u32; 2]); 8] = [
    ("sky", [0x3f93f0, 0xd9801f], [0x0a78d1, 0xc25a06]), ("iris", [0x7b6cf6, 0x16a89a], [0x5b4be0, 0x0a8f80]), ("rose", [0x2a9fd0, 0xe0568a], [0x0a7fae, 0xc2346c]),
    ("grey", [0xe4e6e9, 0x7c8086], [0x33373d, 0x9a9fa6]),
    ("violet", [0x9068f0, 0xd9801f], [0x6d42d8, 0xb85a08]), ("aqua", [0x1baeae, 0xe5803c], [0x008f89, 0xc45a16]), ("lime", [0x7a9f1c, 0x6d8cff], [0x5a8200, 0x3f5fd8]), ("jade", [0x1fa37a, 0x9a6cf0], [0x0b8560, 0x7a44d8]),
];

/// Lines of liquid chrome: silver that mirrors many colours. Sent is the thinner and cooler one, so the two differ.
/// `middle`, for dark and light: what stands for all of it where there is room for one colour only.
pub struct Ramp { pub name: &'static str, pub dark: [&'static [u32]; 2], pub light: [&'static [u32]; 2], pub middle: [[u32; 2]; 2] }
pub const RAMPS: [Ramp; 8] = [
    Ramp { name: "holo", dark: [&[0xff6ac8, 0xd840ff, 0x5a2ac0, 0x2a6cff, 0x20d8f0, 0x60f0c0, 0xf0f060, 0xffa83a, 0xff4a70, 0x6a2a90, 0xc8c8e0, 0xffffff, 0x8a78ff, 0x3a3aa8, 0xff80d8], &[0x3a5cd8, 0x58c8f0, 0xc8f4f4, 0xffffff, 0xb0a8e8, 0x8a6ad8, 0x5a5ab8, 0x7ad8d8, 0xdfe6ea, 0x9aa4c4]], light: [&[0xcd3a9c, 0xb200d7, 0x5826bd, 0x1455e6, 0x019daf, 0x07ae84, 0xa7a505, 0xbf7603, 0xd61650, 0x6e2e94, 0x8e8ea4, 0xababab, 0x6d57db, 0x3e40ae, 0xc94ea6], &[0x2f4ec9, 0x0095bc, 0x7fa9a9, 0xababab, 0x8374cb, 0x7351bd, 0x4f4eab, 0x00a2a3, 0x989fa2, 0x727c9a]], middle: [[0xf060c0, 0x3a9cff], [0xbe2f93, 0x0175d2]] },
    Ramp { name: "liquid", dark: [&[0xff3ca8, 0xff6a3a, 0xffb020, 0xffe85a, 0x8a5a30, 0x20e8ff, 0x1a7cff, 0x4a24c0, 0xa83cff, 0xf03cd8, 0x7a1c60, 0xff5a2a, 0xffc83a, 0x1c5a90, 0x30c8e0], &[0x2a6ab0, 0x2ac8e8, 0x5a5cff, 0x9a3cf0, 0x5a4ab0, 0x2f8cd8, 0x5af0f0, 0x9a9ac8]], light: [&[0xd20084, 0xd14100, 0xba7e00, 0xb39f00, 0x884a00, 0x04a5b6, 0x0063da, 0x4d29c4, 0x8f0ee2, 0xc500b0, 0x85276a, 0xd03800, 0xb88c00, 0x005694, 0x0395a8], &[0x1b5ea3, 0x0694ad, 0x4a45e7, 0x861cd8, 0x5443a8, 0x0071bb, 0x06abac, 0x726dc3]], middle: [[0xff9a2f, 0x5a7aff], [0xa95f00, 0x4865e8]] },
    Ramp { name: "pearl", dark: [&[0xf090ff, 0xa050ff, 0x4a50c0, 0x50b8ff, 0x40f0d8, 0xb8f060, 0xffd850, 0xff9850, 0xb04890, 0xff80c8, 0xffffff, 0xc8b8e0, 0x7a60c0], &[0x6a5ac8, 0x8ab0ff, 0xa0f0f0, 0xffffff, 0xd0b8ff, 0x9a7ae0, 0x5a8ac8, 0xc8d8e8]], light: [&[0xb95cc7, 0x872fe1, 0x4347b6, 0x0e89cd, 0x0bab98, 0x79ab03, 0xb69502, 0xc96711, 0x9c357e, 0xca5098, 0xababab, 0x9283a8, 0x694eac], &[0x5c4ab7, 0x5b80d1, 0x0ab0b2, 0xababab, 0x9a7ad1, 0x7c5bbe, 0x346eb7, 0x8998a7]], middle: [[0xc07aff, 0x20b8c8], [0x924bcc, 0x028490]] },
    Ramp { name: "glass", dark: [&[0xb8c4c4, 0x6a7878, 0x40d8d8, 0x1a8ab0, 0x34408c, 0x7a3a98, 0xd8542a, 0xffa030, 0xf0e880, 0xffffff, 0xa0acac, 0x4a8a98], &[0x7a8a8a, 0xa8b8b8, 0x4ab0c8, 0x3a6ab0, 0x6a5ab0, 0xb8a8d8, 0xffffff, 0x9aaaaa]], light: [&[0x828e8e, 0x596767, 0x019e9f, 0x017395, 0x3c4999, 0x743491, 0xba3801, 0xc07202, 0xa9a02f, 0xababab, 0x768181, 0x067688], &[0x617070, 0x798888, 0x0689a1, 0x295ca6, 0x5e4da2, 0x906fc5, 0xababab, 0x728181]], middle: [[0xffa04a, 0x3aaac8], [0xab5e00, 0x02829d]] },
    Ramp { name: "blade", dark: [&[0x5a48f0, 0x9a88ff, 0xd8d0ff, 0xffffff, 0x8a98a8, 0x2a4a70, 0xff5a2a, 0xffc070, 0x70f0ff, 0x1a5a80, 0xa8b8c8, 0x4a5ae0, 0x8070ff], &[0x2a6a90, 0x4a9ab8, 0xa8d0d8, 0xffffff, 0x8a9aa8, 0x4a5a90, 0x6a7ac8, 0x7ad8e8]], light: [&[0x4f36df, 0x7762d5, 0x9a86df, 0xababab, 0x697786, 0x0d5298, 0xd03800, 0xc28222, 0x01acbb, 0x015884, 0x788796, 0x3e4acf, 0x6752de], &[0x01618d, 0x017d9f, 0x70969e, 0xababab, 0x697885, 0x3c4f9e, 0x5361b4, 0x00a0b3]], middle: [[0x8a7aff, 0x22b4c8], [0x6e5bdd, 0x038393]] },
    Ramp { name: "magma", dark: [&[0xff3a2a, 0xff8a1a, 0xffd83a, 0xffffff, 0xff70c0, 0xc82890, 0x5a2aa0, 0xff3a4a, 0xffa84a, 0x8a4a40, 0xff6a1a, 0x9a2418], &[0x4a4ab8, 0x6a3ad8, 0xc05af0, 0xff9ad8, 0xffffff, 0x7ab0ff, 0x3a5ad8, 0x8a8ac0]], light: [&[0xd60200, 0xc16503, 0xb49600, 0xababab, 0xcd4193, 0xb1007d, 0x5f31a6, 0xd6022e, 0xc37401, 0x923428, 0xc84d01, 0x962014], &[0x4543b1, 0x612ccc, 0x9f36cd, 0xc464a1, 0xababab, 0x4d82ce, 0x304cca, 0x6a65ba]], middle: [[0xff6a3a, 0x7a7aff], [0xc83d00, 0x635ee1]] },
    Ramp { name: "aurora", dark: [&[0x20e098, 0x80ffb8, 0xe8ff70, 0xffffff, 0x50e8f0, 0x1a78c0, 0x5040d8, 0xb060ff, 0xff80c0, 0x2a7a80, 0x40e0a8, 0x128070], &[0x4a4ac0, 0x8a5af0, 0xe08aff, 0xffd0f0, 0xffffff, 0xa0c8ff, 0x5a7ae0, 0x8a7ac0]], light: [&[0x06a36d, 0x2bb774, 0x9cb005, 0xababab, 0x03a7ae, 0x0066ab, 0x4936ce, 0x913cdb, 0xca5091, 0x036d73, 0x03a476, 0x047061], &[0x4442b8, 0x7440d5, 0xae5acb, 0xce7ab7, 0xababab, 0x568edb, 0x4461c5, 0x725bb0]], middle: [[0x2ed99a, 0xa06aff], [0x028a5e, 0x854cdf]] },
    Ramp { name: "gold", dark: [&[0xb87818, 0xffd048, 0xfff8d0, 0xffffff, 0xff9080, 0xc850a8, 0x5a3a90, 0x60b8e8, 0xe0e870, 0xffb830, 0x8a5410, 0xffd870], &[0x5a6a9a, 0x8aa0d8, 0xd0e0ff, 0xffffff, 0xe0c0f0, 0xa080d0, 0x6ab8d0, 0x8090b0]], light: [&[0x975f00, 0xb89000, 0xaea882, 0xababab, 0xc96052, 0xab348d, 0x5d3d93, 0x068bc1, 0x9ca21e, 0xba8202, 0x804b00, 0xb99421], &[0x4258a8, 0x5976c8, 0x8c9bb8, 0xababab, 0xaf78c9, 0x815eb2, 0x068eac, 0x627290]], middle: [[0xe2a430, 0x7680ff], [0x9a6a00, 0x5c62de]] },
];
/// How lines are drawn. Bars and dots keep one colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Hash)]
pub struct Fx { pub ramps: Option<[&'static [u32]; 2]>, /** The colours follow the time, not the height. */ pub along: bool, /** Thinner than usual, or thicker. */ pub thick: i8 }
/// What a graph is about, by the name that is kept and the one that is shown. Each may have colours of its own.
pub const PARTS: [(&str, &str, &str); 6] = [("net", "Network", "map"), ("cpu", "Processor", "system"), ("ram", "Memory", "ram"), ("gpu", "Graphics", "gpu"), ("disk", "Disk", "ssd"), ("heat", "Heat and power", "heat")];
pub const NET: usize = 0; pub const CPU: usize = 1; pub const DISK: usize = 4;
/// Which of them a chart with this sign belongs to.
pub fn part_of(sign: &str) -> usize { match sign { "system" => CPU, "ram" => 2, "gpu" | "chip" => 3, "ssd" | "drive" => DISK, "heat" | "power" | "usage" | "battery" => 5, _ => NET } }
/// `3f93f0`, with or without the sign before it.
pub fn hex(s: &str) -> Option<u32> { let s = s.trim().trim_start_matches('#'); (s.len() == 6).then(|| u32::from_str_radix(s, 16).ok()).flatten() }
/// Two colours of one's own, `#3f93f0 #d9801f`.
pub fn own_pair(pair: &str) -> Option<[u32; 2]> { let (a, b) = pair.split_once(' ')?; Some([hex(a)?, hex(b)?]) }
/// Whether both are next to no colours: then all else that has one only to tell things apart is grey too.
pub fn is_bare(c: [u32; 2]) -> bool { c.iter().all(|c| { let v = [c >> 16 & 255, c >> 8 & 255, c & 255]; v.iter().max().unwrap() - v.iter().min().unwrap() < 16 }) }
/// A colour by its place in the rainbow, its strength and its light, each from 0 to 1.
pub fn hsl(h: f32, s: f32, l: f32) -> u32 {
    let a = s * l.min(1.0 - l); let f = |n: f32| { let k = (n + h * 12.0).rem_euclid(12.0); ((l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255.0).round() as u32 }; f(0.0) << 16 | f(8.0) << 8 | f(4.0)
}
/// How well words of one colour are seen on another, from 1 to 21.
pub fn contrast(a: u32, b: u32) -> f32 {
    let light = |c: u32| [(16, 0.2126), (8, 0.7152), (0, 0.0722)].into_iter().map(|(s, k)| { let v = (c >> s & 255) as f32 / 255.0; k * if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }).sum::<f32>();
    let (a, b) = (light(a), light(b)); (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Colours { pub rx: u32, pub tx: u32, pub line: u32, /** Dots without a value. */ pub grid: u32, pub fx: Fx }

/// Unknown names, from a newer version perhaps, give the first of each.
/// `fx`: has the word "height" when the colours of a line follow its height instead of the time, and "thin" or "thick".
pub fn colours(theme: &str, pair: &str, fx: &str) -> (&'static [u32; 12], Colours) {
    let t = THEMES.iter().find(|t| t.0 == theme).unwrap_or(&THEMES[0]);
    let ramp = RAMPS.iter().find(|r| r.name == pair);
    let p = PAIRS.iter().find(|p| p.0 == pair).unwrap_or(&PAIRS[0]);
    let [rx, tx] = own_pair(pair).unwrap_or(ramp.map_or(if t.1 { p.1 } else { p.2 }, |r| r.middle[usize::from(!t.1)]));
    (&t.2, Colours { rx, tx, line: t.2[5], grid: t.2[11], fx: Fx { ramps: ramp.map(|r| if t.1 { r.dark } else { r.light }), along: !fx.contains("height"), thick: if fx.contains("thin") { -1 } else { i8::from(fx.contains("thick")) } } })
}
pub fn dress<'a, W: ComponentHandle>(window: &'a W, theme: &str, pair: &str, fx: &str) -> Colours where crate::Look<'a>: Global<'a, W> {
    let (t, c) = colours(theme, pair, fx);
    let l = window.global::<crate::Look>();
    let of = |v: u32| Color::from_argb_encoded(0xff00_0000 | v);
    l.set_page(of(t[0])); l.set_panel(of(t[1])); l.set_bar(of(t[2])); l.set_raise(of(t[3])); l.set_hair(of(t[4])); l.set_hair2(of(t[5]));
    l.set_ink(of(t[6])); l.set_body(of(t[7])); l.set_soft(of(t[8])); l.set_faint(of(t[9])); l.set_land(of(t[10])); l.set_grid(of(t[11]));
    l.set_rx(of(c.rx)); l.set_tx(of(c.tx));
    let light = |s: u32| (c.rx >> s & 255) as f32; l.set_on_rx(of(if light(16) * 0.299 + light(8) * 0.587 + light(0) * 0.114 > 150.0 { 0x0c0c0d } else { 0xffffff }));
    // What is chosen: the ink, a tenth of it.
    l.set_chosen(of(t[6]).with_alpha(0.1));
    c
}

#[test]
fn takes_colours_of_ones_own() {
    let c = colours("ash", "#ff0000 #00ff80", "height thick").1; assert_eq!((c.rx, c.tx, c.fx), (0xff0000, 0x00ff80, Fx { ramps: None, along: false, thick: 1 }));
    for (n, d, l) in PAIRS { assert_eq!((is_bare(d), is_bare(l)), (n == "grey", n == "grey"), "{n}"); } for t in ["coal", "paper"] { let t = crate::scene::Tones::of(t, "grey", ""); assert!(t.bare && t.kinds.iter().chain([&t.good, &t.fresh, &crate::kit::land_colour("US", &t)]).all(|c| is_bare([*c, *c]))); } assert_eq!((own_pair("sky"), own_pair("#12 #34"), hex("#0A0b0c")), (None, None, Some(0x0a0b0c))); assert_eq!((hsl(0.0, 1.0, 0.5), hsl(1.0 / 3.0, 1.0, 0.5), hsl(0.6, 0.0, 1.0)), (0xff0000, 0x00ff00, 0xffffff));
    assert!((contrast(0, 0xffffff) - 21.0).abs() < 0.01 && (contrast(0x777777, 0x777777) - 1.0).abs() < 0.01);
}
