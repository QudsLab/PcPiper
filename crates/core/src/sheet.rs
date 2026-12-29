// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! A table as a file of Excel: a zip with a few small files that say how it looks, and one with the lines.
use std::io::{Result, Write};

/// Excel has no more lines than this.
pub const MOST: u64 = 1 << 20;
pub enum Cell<'a> { Text(&'a str), Number(u64), Empty }
type Packer = flate2::write::DeflateEncoder<Vec<u8>>;
pub struct Sheet { out: Packer, crc: flate2::Crc, size: u64, /** Lines so far, with the first one. */ pub n: u64 }
fn packer() -> Packer { Packer::new(vec![], flate2::Compression::fast()) }
/// What XML does not know is left out.
fn clean(s: &str) -> String { let mut o = String::with_capacity(s.len() + 8); for c in s.chars().take(32_000) { match c { '&' => o.push_str("&amp;"), '<' => o.push_str("&lt;"), '>' => o.push_str("&gt;"), '\t' | '\n' => o.push(c), c if (c as u32) < 32 || matches!(c as u32, 0xfffe | 0xffff) => {} c => o.push(c) } } o }
impl Sheet {
    pub fn new(widths: &[u32], heads: &[&str]) -> Result<Sheet> {
        let mut s = Sheet { out: packer(), crc: flate2::Crc::new(), size: 0, n: 0 }; let cols: String = widths.iter().enumerate().map(|(i, w)| format!(r#"<col min="{0}" max="{0}" width="{w}" customWidth="1"/>"#, i + 1)).collect();
        s.put(&format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews><cols>{cols}</cols><sheetData>"#))?;
        let l: Vec<Cell> = heads.iter().map(|h| Cell::Text(h)).collect(); s.row(&l)?; Ok(s)
    }
    fn put(&mut self, t: &str) -> Result<()> { self.crc.update(t.as_bytes()); self.size += t.len() as u64; self.out.write_all(t.as_bytes()) }
    /// False: it is full.
    pub fn row(&mut self, l: &[Cell]) -> Result<bool> {
        if self.n >= MOST { return Ok(false); } self.n += 1; let mut t = String::from("<row>"); for c in l { match c { Cell::Text(s) => { t.push_str(r#"<c t="inlineStr"><is><t xml:space="preserve">"#); t.push_str(&clean(s)); t.push_str("</t></is></c>"); } Cell::Number(n) => t.push_str(&format!("<c><v>{n}</v></c>")), Cell::Empty => t.push_str("<c/>") } } t.push_str("</row>"); self.put(&t)?; Ok(true)
    }
    pub fn end(mut self, to: &mut dyn Write) -> Result<()> {
        self.put("</sheetData></worksheet>")?; const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#; const KIND: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml."; const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"; const PACK: &str = "http://schemas.openxmlformats.org/package/2006";
        let small = |t: String| -> Result<_> { let t = HEAD.to_string() + &t; let mut c = flate2::Crc::new(); c.update(t.as_bytes()); let mut o = packer(); o.write_all(t.as_bytes())?; Ok((c.sum(), t.len() as u64, o.finish()?)) };
        let files = [
            ("[Content_Types].xml", small(format!(r#"<Types xmlns="{PACK}/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/xl/workbook.xml" ContentType="{KIND}sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="{KIND}worksheet+xml"/></Types>"#))?),
            ("_rels/.rels", small(format!(r#"<Relationships xmlns="{PACK}/relationships"><Relationship Id="rId1" Type="{REL}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#))?),
            ("xl/workbook.xml", small(format!(r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="{REL}"><sheets><sheet name="PcPiper" sheetId="1" r:id="rId1"/></sheets></workbook>"#))?),
            ("xl/_rels/workbook.xml.rels", small(format!(r#"<Relationships xmlns="{PACK}/relationships"><Relationship Id="rId1" Type="{REL}/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#))?),
            ("xl/worksheets/sheet1.xml", (self.crc.sum(), self.size, self.out.finish()?)),
        ];
        let (mut at, mut list) = (0u64, vec![]);
        for (name, (crc, size, b)) in &files {
            if at + b.len() as u64 > u32::MAX as u64 || *size > u32::MAX as u64 { return Err(std::io::Error::other("This table is too large for Excel. Take the text table.")); }
            // Version, flags, packed, time and day (1 January 1980), sum, both sizes, length of the name, nothing more.
            let mut h = vec![]; for v in [20u16, 0x800, 8, 0, 33] { h.extend(v.to_le_bytes()); } for v in [*crc, b.len() as u32, *size as u32] { h.extend(v.to_le_bytes()); } for v in [name.len() as u16, 0] { h.extend(v.to_le_bytes()); }
            to.write_all(b"PK\x03\x04")?; to.write_all(&h)?; to.write_all(name.as_bytes())?; to.write_all(b)?;
            list.extend(b"PK\x01\x02\x14\x00"); list.extend(&h); list.extend([0u8; 10]); list.extend((at as u32).to_le_bytes()); list.extend(name.as_bytes()); at += (4 + h.len() + name.len() + b.len()) as u64;
        }
        to.write_all(&list)?; to.write_all(b"PK\x05\x06\0\0\0\0")?; for _ in 0..2 { to.write_all(&(files.len() as u16).to_le_bytes())?; } to.write_all(&(list.len() as u32).to_le_bytes())?; to.write_all(&(at as u32).to_le_bytes())?; to.write_all(&[0, 0])
    }
}
#[test]
fn makes_a_file_for_excel() {
    let mut s = Sheet::new(&[40, 12], &["Path", "Bytes"]).unwrap(); s.row(&[Cell::Text("C:\\a & <b>\u{1}ক"), Cell::Number(12_345_678_901)]).unwrap(); s.row(&[Cell::Empty, Cell::Number(1)]).unwrap(); let mut o = vec![]; s.end(&mut o).unwrap(); assert!(o.starts_with(b"PK\x03\x04") && o[o.len() - 22..].starts_with(b"PK\x05\x06"));
    if let Some(to) = std::env::var_os("PCPIPER_SHEET") { std::fs::write(to, o).unwrap(); }
}
