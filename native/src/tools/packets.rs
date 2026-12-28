// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! The packets that were kept, read from the disk by the window itself: what the collector sends has to be short.
use crate::*;
use std::path::{Path, PathBuf};
use whoisthere_core::{record::{self, Want}, win::sniff};

/// The list shows the beginning of each; all of one is asked for when it is opened.
const BEGINNING: usize = 160;
/// Those that were kept, or those of a file that was opened.
fn dir(home: &Path, q: &Value) -> PathBuf { if q["file"] == true { opened(home) } else { home.join("packets") } }
fn opened(home: &Path) -> PathBuf { home.join("opened") }
/// A page never waits for a whole year: the newest that fit are looked through, and a part of the time can be chosen.
fn want(v: &Value) -> Result<Want, String> { serde_json::from_value::<Want>(v.clone()).map(|w| Want { look: record::LOOK, ..w }).map_err(|e| e.to_string()) }
/// What was opened the last time has no use any more.
pub fn forget() { let d = opened(&backend::data_dir()); record::clear(&d); let _ = std::fs::remove_dir(d); }
pub fn answer(q: &Value) -> Result<Value, String> { at(&backend::data_dir(), q) }
fn at(home: &Path, q: &Value) -> Result<Value, String> {
    let short = |b: &[u8]| sniff::read(b).map(|(s, h, mut d)| { d.truncate(BEGINNING); (s, h, d) }); let dir = dir(home, q);
    if q["find"].is_object() { return serde_json::to_value(record::find(&dir, &want(&q["find"])?, short)).map_err(|e| e.to_string()); }
    if q["check"].is_object() { return serde_json::to_value(record::check(&dir, &want(&q["check"])?, sniff::read)).map_err(|e| e.to_string()); }
    if q["open"] == true {
        let Some(from) = desk::ask_file("Packets (*.pcap, *.pcapng, *.cap)", "*.pcap;*.pcapng;*.cap")? else { return Ok(Value::Null) };
        return take(home, &from);
    }
    if q["close"] == true { forget(); return Ok(Value::Null); }
    if q["whole"].is_object() {
        let w = want(&q["whole"])?; let one = record::find(&dir, &w, sniff::read).list.pop(); let mut said: Vec<Value> = vec![]; let mut room = 60_000usize;
        // The same two ends, half an hour around it, as far as it can be read.
        let all = record::find(&dir, &Want { from: w.from - 1800.0, to: w.to + 1800.0, most: 400, ..w }, sniff::read);
        for p in all.list { let t = readable(&p.data); if t.is_empty() { let s = meant(&p); if !s.is_empty() && said.last().is_none_or(|l| l["text"] != s || l["out"] != p.out) { said.push(json!({ "out": p.out, "text": s, "told": true })); } continue; } room = room.saturating_sub(t.len()); if room == 0 { break; } match said.last_mut() { Some(l) if l["out"] == p.out && l["told"] != true => { let s = format!("{}{t}", l["text"].as_str().unwrap_or("")); l["text"] = json!(s); } _ => said.push(json!({ "out": p.out, "text": t })) } }
        return Ok(json!({ "packet": one, "said": said }));
    }
    if q["pcap"].is_object() {
        let Some(to) = desk::save_as("packets.pcap", "Packets (*.pcap)", "pcap")? else { return Ok(Value::Null) };
        return record::export(&dir, &Want { look: 0, ..want(&q["pcap"])? }, &to).map(|n| json!({ "n": n })).map_err(|e| format!("The file could not be written: {e}"));
    }
    Err("Nothing was asked.".into())
}
/// The file of another program. It never goes to our own packets: taking one in empties the folder first.
fn take(home: &Path, from: &Path) -> Result<Value, String> { let (n, other) = record::open(from, &opened(home), sniff::foreign).map_err(|e| e.to_string())?; Ok(json!({ "name": from.file_name().unwrap_or_default().to_string_lossy(), "n": n, "other": other })) }
/// What a packet says that is no text, but in a language that is known: a question for a name and its answer, the time, file sharing.
fn meant(p: &whoisthere_core::model::Packet) -> &str { use whoisthere_core::model::packets as t; if t::seal(p.port, p.udp, &p.data) == t::READABLE { &p.says } else { "" } }
/// Text, when most of it is text.
fn readable(d: &[u8]) -> String { if d.len() < 4 { return String::new(); } let good = d.iter().filter(|b| matches!(b, 9 | 10 | 13 | 32..=126)).count(); if good * 10 < d.len() * 9 { return String::new(); } String::from_utf8_lossy(d).chars().filter(|c| *c == '\n' || !c.is_control()).collect() }
#[test]
fn a_file_is_found_where_the_page_looks_and_own_packets_stay() {
    let home = std::env::temp_dir().join(format!("pcpiper-open{}", std::process::id())); let _ = std::fs::remove_dir_all(&home);
    let own = home.join("packets"); std::fs::create_dir_all(&own).unwrap(); for e in ["idx", "pcap", "who"] { std::fs::write(own.join(format!("1700000000.{e}")), b"own").unwrap(); }
    let ip = [&[0x45u8, 0, 0, 33, 0, 0, 0, 0, 64, 17, 0, 0, 192, 168, 0, 5, 1, 2, 3, 4, 0x13, 0x88, 0, 80, 0, 13, 0, 0][..], b"hello"].concat(); let n = (ip.len() as u32).to_le_bytes();
    let from = home.join("a.pcap"); std::fs::write(&from, [&[0xd4, 0xc3, 0xb2, 0xa1, 2, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff, 0, 0, 101, 0, 0, 0][..], &1_700_000_000u32.to_le_bytes(), &[0; 4], &n, &n, &ip].concat()).unwrap();
    assert_eq!(take(&home, &from).unwrap(), json!({ "name": "a.pcap", "n": 1, "other": 0 }));
    let f = at(&home, &json!({ "file": true, "find": { "most": 9 } })).unwrap(); assert_eq!((f["n"].as_u64(), f["list"][0]["ip"].as_str()), (Some(1), Some("1.2.3.4")));
    assert_eq!(std::fs::read(own.join("1700000000.pcap")).unwrap(), b"own"); std::fs::remove_dir_all(home).unwrap();
}
#[test]
fn only_text_is_text() { assert_eq!(readable(b"GET / HTTP/1.1\r\nHost: a\r\n"), "GET / HTTP/1.1\nHost: a\n"); assert_eq!(readable(&[22, 3, 1, 2, 0, 1, 0, 1]), ""); }
#[test]
fn a_question_for_a_name_is_told() { let p = |port: u16, udp: bool, data: &[u8]| whoisthere_core::model::Packet { port, udp, says: "Asks where a.example is".into(), data: data.to_vec(), ..Default::default() }; assert_eq!((meant(&p(53, true, &[0, 7, 1, 0, 0, 1])), meant(&p(443, false, &[23, 3, 3, 0, 1]))), ("Asks where a.example is", "")); }
