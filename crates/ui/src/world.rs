//! The countries, as `tools/geo.mjs` made them: a flat picture of a round world, and its land as dots.
use std::{collections::HashMap, sync::OnceLock};

/// Natural Earth projection: round enough to look like a globe, flat enough to read.
pub fn flat(lon: f64, lat: f64) -> (f32, f32) {
    let (l, p) = (lon.to_radians(), lat.to_radians()); let q = p * p; let s = q * q;
    ((l * (0.8707 - 0.131979 * q + s * (-0.013791 + s * (0.003971 * q - 0.001529 * s)))) as f32, (-p * (1.007226 + q * (0.015085 + s * (-0.044475 + 0.028874 * q - 0.005916 * s)))) as f32)
}
pub struct Land { pub code: &'static str, pub mid: (f32, f32), pub rings: Vec<Vec<(f32, f32)>>, /** Left, top, right, bottom. */ pub edges: [f32; 4] }
pub fn lands() -> &'static [Land] {
    static ALL: OnceLock<Vec<Land>> = OnceLock::new();
    ALL.get_or_init(|| {
        const DATA: &[u8] = include_bytes!("../assets/world.bin"); let mut at = 0; let mut out = vec![];
        let two = |at: &mut usize| { *at += 2; [DATA[*at - 2], DATA[*at - 1]] }; let deg = |b| i16::from_le_bytes(b) as f64 / 100.0;
        while at < DATA.len() {
            let code = std::str::from_utf8(&DATA[at..at + 2]).unwrap_or("??"); at += 2; let mid = flat(deg(two(&mut at)), deg(two(&mut at))); let n = u16::from_le_bytes(two(&mut at)); let mut edges = [9f32, 9.0, -9.0, -9.0];
            let rings = (0..n).map(|_| { let n = u16::from_le_bytes(two(&mut at)); (0..n).map(|_| { let p = flat(deg(two(&mut at)), deg(two(&mut at))); edges = [edges[0].min(p.0), edges[1].min(p.1), edges[2].max(p.0), edges[3].max(p.1)]; p }).collect() }).collect();
            out.push(Land { code, mid, rings, edges });
        }
        out.sort_by_key(|l: &Land| l.code);
        // Places without a code share one name: one land with all their borders.
        out.dedup_by(|b, a| a.code == b.code && { a.rings.append(&mut b.rings); a.edges = [a.edges[0].min(b.edges[0]), a.edges[1].min(b.edges[1]), a.edges[2].max(b.edges[2]), a.edges[3].max(b.edges[3])]; true }); out
    })
}
pub fn land(code: &str) -> Option<&'static Land> { let l = lands(); l.binary_search_by(|a| a.code.cmp(code)).ok().map(|i| &l[i]) }
impl Land {
    pub fn has(&self, x: f32, y: f32) -> bool {
        if x < self.edges[0] || x > self.edges[2] || y < self.edges[1] || y > self.edges[3] { return false; }
        let mut is = false; for r in &self.rings { let mut b = r[r.len() - 1]; for a in r { if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 { is = !is; } b = *a; } } is
    }
    /// Its dots in a grid where `gap` is the distance of two. Row by row between the borders it crosses.
    fn dots(&self, gap: f32) -> Vec<(f32, f32)> {
        let first = (self.edges[1] / gap).ceil() as i32; let n = ((self.edges[3] / gap).floor() as i32 - first + 1).max(0) as usize; let mut rows = vec![vec![]; n];
        for r in &self.rings { let mut b = r[r.len() - 1]; for a in r { if a.1 != b.1 { let (lo, hi) = (a.1.min(b.1), a.1.max(b.1)); let mut j = (lo / gap).ceil() as i32; while (j as f32) * gap < hi { if let Some(row) = rows.get_mut((j - first) as usize) { row.push(b.0 + (j as f32 * gap - b.1) / (a.1 - b.1) * (a.0 - b.0)); } j += 1; } } b = *a; } }
        let mut out = vec![]; for (j, mut x) in rows.into_iter().enumerate() { x.sort_by(f32::total_cmp); for p in x.chunks_exact(2) { let mut i = (p[0] / gap).ceil() as i32; while i as f32 * gap <= p[1] { out.push((i as f32 * gap, (j as i32 + first) as f32 * gap)); i += 1; } } }
        if out.is_empty() { out.push(self.mid); } out // too small for the grid, but it is there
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
