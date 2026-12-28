// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The countries, as `tools/geo.mjs` made them: a flat picture of a round world, and its land as dots.
use std::{collections::HashMap, sync::OnceLock};

/// The map ends in the strait between Asia and America, so no land is cut in two. What lies west of it stands at the right.
pub const CUT: f64 = -169.0;
/// The projection of Miller: north is up everywhere, so no country leans, and the shapes are the ones people know.
pub fn flat(lon: f64, lat: f64) -> (f32, f32) { on(if lon < CUT { lon + 360.0 } else { lon }, lat) }
fn on(lon: f64, lat: f64) -> (f32, f32) {
    const WIDE: f64 = 0.8707; let p = lat.to_radians();
    ((lon.to_radians() * WIDE) as f32, (-1.25 * (std::f64::consts::FRAC_PI_4 + 0.4 * p).tan().ln() * WIDE) as f32)
}
pub struct Land { pub code: &'static str, pub mid: (f32, f32), pub rings: Vec<Vec<(f32, f32)>>, /** Left, top, right, bottom. */ pub edges: [f32; 4], /** The same for each part. */ boxes: Vec<[f32; 4]> }
pub fn lands() -> &'static [Land] {
    static ALL: OnceLock<Vec<Land>> = OnceLock::new();
    ALL.get_or_init(|| {
        const DATA: &[u8] = include_bytes!("../assets/world.bin"); let mut at = 0; let mut out = vec![];
        let two = |at: &mut usize| { *at += 2; [DATA[*at - 2], DATA[*at - 1]] }; let deg = |b| i16::from_le_bytes(b) as f64 / 100.0;
        while at < DATA.len() {
            let code = std::str::from_utf8(&DATA[at..at + 2]).unwrap_or("??"); at += 2; let mid = flat(deg(two(&mut at)), deg(two(&mut at))); let n = u16::from_le_bytes(two(&mut at)); let mut edges = [9f32, 9.0, -9.0, -9.0];
            let rings: Vec<Vec<(f32, f32)>> = (0..n).map(|_| { let n = u16::from_le_bytes(two(&mut at)); let l: Vec<(f64, f64)> = (0..n).map(|_| (deg(two(&mut at)), deg(two(&mut at)))).collect();
                // A part goes to the other side as a whole, also when the strait runs through it.
                let (lo, hi) = l.iter().fold((999.0, -999.0), |e: (f64, f64), p| (e.0.min(p.0), e.1.max(p.0))); let by = if (lo + hi) / 2.0 < CUT { 360.0 } else { 0.0 };
                l.into_iter().map(|p| { let p = on(p.0 + by, p.1); edges = [edges[0].min(p.0), edges[1].min(p.1), edges[2].max(p.0), edges[3].max(p.1)]; p }).collect() }).collect();
            let boxes = rings.iter().map(|r| r.iter().fold([9f32, 9.0, -9.0, -9.0], |e, p| [e[0].min(p.0), e[1].min(p.1), e[2].max(p.0), e[3].max(p.1)])).collect(); out.push(Land { code, mid, rings, edges, boxes });
        }
        out.sort_by_key(|l: &Land| l.code);
        debug_assert!(out.windows(2).all(|w: &[Land]| w[0].code != w[1].code)); out
    })
}
/// Which country is meant by a pointer at `x`, `y`, when `near` is as far as a hand misses. Small states win where they are hard to hit:
/// without that the sea around them, or a large neighbour, would answer for them.
pub fn under(x: f32, y: f32, near: f32) -> Option<&'static Land> {
    let away = |e: &[f32; 4]| (e[0] - x).max(x - e[2]).max(0.0).hypot((e[1] - y).max(y - e[3]).max(0.0));
    let size = |l: &Land| (l.edges[2] - l.edges[0]) * (l.edges[3] - l.edges[1]); let own = lands().iter().filter(|l| l.has(x, y)).min_by(|a, b| size(a).total_cmp(&size(b))); // Lesotho lies inside South Africa
    let tiny = |l: &Land| (l.edges[2] - l.edges[0]).max(l.edges[3] - l.edges[1]) < near * 2.5;
    if own.is_some_and(tiny) { return own; }
    let close = |far: f32, only: bool| lands().iter().filter(|l| (!only || tiny(l)) && away(&l.edges) < far).filter_map(|l| { let d = l.rings.iter().zip(&l.boxes).filter(|(_, b)| away(b) < far).flat_map(|(r, _)| (0..r.len()).map(move |i| part(r[i], r[(i + 1) % r.len()], (x, y)))).fold(9f32, f32::min); (d < far).then_some((d, l)) }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|p| p.1);
    close(near * 0.6, true).or(own).or_else(|| close(near, false))
}
/// How far `p` is from the line between `a` and `b`.
fn part(a: (f32, f32), b: (f32, f32), p: (f32, f32)) -> f32 { let d = (b.0 - a.0, b.1 - a.1); let l = d.0 * d.0 + d.1 * d.1; let f = if l > 0.0 { (((p.0 - a.0) * d.0 + (p.1 - a.1) * d.1) / l).clamp(0.0, 1.0) } else { 0.0 }; (a.0 + d.0 * f - p.0).hypot(a.1 + d.1 * f - p.1) }
pub fn land(code: &str) -> Option<&'static Land> { let l = lands(); l.binary_search_by(|a| a.code.cmp(code)).ok().map(|i| &l[i]) }
impl Land {
    /// Its middle as degrees: east, north.
    pub fn degrees(&self) -> (f64, f64) { const WIDE: f64 = 0.8707; let (x, y) = (self.mid.0 as f64 / WIDE, self.mid.1 as f64 / WIDE); (x.to_degrees(), ((((-y / 1.25).exp()).atan() - std::f64::consts::FRAC_PI_4) / 0.4).to_degrees()) }
    pub fn has(&self, x: f32, y: f32) -> bool {
        if x < self.edges[0] || x > self.edges[2] || y < self.edges[1] || y > self.edges[3] { return false; }
        let mut is = false; for r in &self.rings { let mut b = r[r.len() - 1]; for a in r { if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 { is = !is; } b = *a; } } is
    }
    /// Its dots in a grid where `gap` is the distance of two. Row by row between the borders it crosses.
    fn dots(&self, gap: f32) -> Vec<(f32, f32)> {
        let first = (self.edges[1] / gap).ceil() as i32; let n = ((self.edges[3] / gap).floor() as i32 - first + 1).max(0) as usize; let mut rows = vec![vec![]; n];
        for r in &self.rings { let mut b = r[r.len() - 1]; for a in r { if a.1 != b.1 { let (lo, hi) = (a.1.min(b.1), a.1.max(b.1)); let mut j = (lo / gap).ceil() as i32; while (j as f32) * gap < hi { if let Some(row) = rows.get_mut((j - first) as usize) { row.push(b.0 + (j as f32 * gap - b.1) / (a.1 - b.1) * (a.0 - b.0)); } j += 1; } } b = *a; } }
        let mut out = vec![]; for (j, mut x) in rows.into_iter().enumerate() { x.sort_by(f32::total_cmp); for p in x.chunks_exact(2) { let mut i = (p[0] / gap).ceil() as i32; while i as f32 * gap <= p[1] { out.push((i as f32 * gap, (j as i32 + first) as f32 * gap)); i += 1; } } }
        // Islands too small for the grid are there too, one dot for all that would lie on each other.
        for b in &self.boxes { if b[2] - b[0] > gap * 1.5 || b[3] - b[1] > gap * 1.5 { continue; } let c = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0); if out.iter().all(|d: &(f32, f32)| (d.0 - c.0).hypot(d.1 - c.1) >= gap * 0.95) { out.push(c); } } if out.is_empty() { out.push(self.mid); } out
    }
}
/// The dots of the last few distances. Coming closer shows more of them.
#[derive(Default)]
pub struct Dots { all: Vec<(f32, HashMap<&'static str, Vec<(f32, f32)>>)> }
impl Dots {
    pub fn gap(k: f32) -> f32 { [0.0022f32, 0.003, 0.0042, 0.006, 0.0085, 0.012, 0.017, 0.024, 0.034].into_iter().min_by(|a, b| (a * k - 4.5).abs().total_cmp(&(b * k - 4.5).abs())).unwrap() }
    pub fn of(&mut self, l: &'static Land, gap: f32) -> &[(f32, f32)] {
        let i = match self.all.iter().position(|a| a.0 == gap) { Some(i) => i, None => { if self.all.len() > 2 { self.all.remove(0); } self.all.push((gap, HashMap::new())); self.all.len() - 1 } };
        self.all[i].1.entry(l.code).or_insert_with(|| l.dots(gap))
    }
}
#[test]
fn knows_where_a_place_is() {
    assert!(lands().windows(2).all(|w| w[0].code < w[1].code)); let find = |lon, lat| { let (x, y) = flat(lon, lat); lands().iter().find(|l| l.has(x, y)).map(|l| l.code) };
    assert_eq!([find(90.4, 23.8), find(10.0, 51.0), find(-100.0, 40.0), find(-30.0, 40.0)], [Some("BD"), Some("DE"), Some("US"), None]);
    let mut d = Dots::default(); assert!(d.of(land("US").unwrap(), 0.017).len() > 200); assert_eq!(d.of(land("SG").unwrap(), 0.017).len(), 1);
}
#[test]
fn small_states_answer_for_themselves() {
    // At the size of the whole world on a screen, and from a hand's breadth beside them.
    for (code, lon, lat) in [("MV", 73.51, 4.18), ("MV", 73.1, -0.6), ("LK", 80.6, 7.5), ("IN", 77.2, 28.6), ("IN", 76.9, 8.6), ("NP", 85.3, 27.7), ("BT", 90.4, 27.4), ("BD", 90.4, 23.8), ("SG", 103.8, 1.35), ("MT", 14.4, 35.9), ("BH", 50.55, 26.0), ("GF", -53.0, 4.0), ("RE", 55.5, -21.1), ("SJ", 16.0, 78.5), ("CY", 33.4, 35.3), ("LU", 6.1, 49.8), ("MU", 57.5, -20.3), ("TV", 179.2, -8.5), ("NL", 5.3, 52.2), ("BE", 4.6, 50.6), ("CH", 8.2, 46.8), ("IL", 34.9, 31.6), ("PS", 35.25, 32.0), ("HK", 114.1, 22.4)] {
        let (x, y) = flat(lon, lat); assert_eq!(under(x, y, 8.0 / 230.0).map(|l| l.code), Some(code), "{lon} {lat} on the whole world"); assert_eq!(under(x, y, 8.0 / 2000.0).map(|l| l.code), Some(code), "{lon} {lat} from near");
    }
    // Every country is found where its line ends.
    for l in lands() { assert!(l.mid.0 >= l.edges[0] - 0.001 && l.mid.0 <= l.edges[2] + 0.001 && l.mid.1 >= l.edges[1] - 0.001 && l.mid.1 <= l.edges[3] + 0.001, "{}", l.code); let f = under(l.mid.0, l.mid.1, 0.0005).map(|l| l.code); assert!(f == Some(l.code) || f.is_none(), "{} is {f:?}", l.code); }
}
