// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Pages that browsers refuse. The way to a page is encrypted, so nobody outside the browser sees which one it is, and PcPiper
//! does not open that encryption. Browsers have a list of their own for this, which computers of companies use too.
//! What somebody else wrote there stays: PcPiper remembers each line of its own and takes away only those.
use super::{text, wide};
use std::ptr::{null, null_mut};
use windows_sys::Win32::System::Registry::*;

const LISTS: [&str; 6] = [r"SOFTWARE\Policies\Google\Chrome\URLBlocklist", r"SOFTWARE\Policies\Microsoft\Edge\URLBlocklist", r"SOFTWARE\Policies\BraveSoftware\Brave\URLBlocklist", r"SOFTWARE\Policies\Vivaldi\URLBlocklist", r"SOFTWARE\Policies\Chromium\URLBlocklist", r"SOFTWARE\Policies\Mozilla\Firefox\WebsiteFilter\Block"];
const OURS: &str = r"SOFTWARE\PcPiper\Pages";
/// `example.com` or `example.com/news` as a browser wants to have it. The host counts exactly, a page with all that begins like it.
fn rule(site: &str, firefox: bool) -> String { match (firefox, site.contains('/')) { (true, true) => format!("*://{site}*"), (true, false) => format!("*://{site}/*"), _ => format!(".{site}") } }

struct Reg { hive: HKEY, /** Before every path, for tests. */ base: String }
impl Reg {
    fn at(&self, path: &str) -> Vec<u16> { wide(&format!("{}{path}", self.base)) }
    fn all(&self, path: &str) -> Vec<(String, String)> {
        let mut out = vec![];
        unsafe {
            let mut k = null_mut(); if RegOpenKeyExW(self.hive, self.at(path).as_ptr(), 0, KEY_READ, &mut k) != 0 { return out; }
            for i in 0.. {
                let (mut name, mut data) = (vec![0u16; 1024], vec![0u16; 4096]); let (mut n, mut size, mut kind) = (1024u32, 8190u32, 0u32);
                match RegEnumValueW(k, i, name.as_mut_ptr(), &mut n, null(), &mut kind, data.as_mut_ptr().cast(), &mut size) { 0 => out.push((text(&name), if kind == REG_SZ { text(&data) } else { String::new() })), 234 => out.push((text(&name), String::new())), _ => break }
            }
            RegCloseKey(k);
        }
        out
    }
    fn set(&self, path: &str, name: &str, v: &str) -> Result<(), String> { let w = wide(v); match unsafe { RegSetKeyValueW(self.hive, self.at(path).as_ptr(), wide(name).as_ptr(), REG_SZ, w.as_ptr().cast(), w.len() as u32 * 2) } { 0 => Ok(()), 5 => Err("The list of the browsers may only be changed by an administrator.".into()), e => Err(format!("The list of the browsers could not be written: {}", std::io::Error::from_raw_os_error(e as i32))) } }
    fn unset(&self, path: &str, name: &str) -> Result<(), String> { match unsafe { RegDeleteKeyValueW(self.hive, self.at(path).as_ptr(), wide(name).as_ptr()) } { 0 | 2 | 3 => Ok(()), e => Err(format!("The list of the browsers could not be changed: {}", std::io::Error::from_raw_os_error(e as i32))) } }
    /// Takes away a key without anything in it, and those above it, but nothing of the system.
    fn tidy(&self, path: &str) {
        let mut at = path; while !at.eq_ignore_ascii_case(r"SOFTWARE\Policies") && at.contains('\\') {
            unsafe { let mut k = null_mut(); if RegOpenKeyExW(self.hive, self.at(at).as_ptr(), 0, KEY_READ, &mut k) == 0 { let (mut keys, mut values) = (1u32, 1u32); let r = RegQueryInfoKeyW(k, null_mut(), null_mut(), null(), &mut keys, null_mut(), null_mut(), &mut values, null_mut(), null_mut(), null_mut(), null_mut()); RegCloseKey(k); if r != 0 || keys + values > 0 || RegDeleteKeyW(self.hive, self.at(at).as_ptr()) != 0 { return; } } }
            at = at.rsplit_once('\\').map_or("", |p| p.0);
        }
    }
    fn put(&self, sites: &[&str]) -> Result<(), String> {
        let was = self.all(OURS);
        for (mark, v) in &was { let Some((path, name)) = mark.split_once('|') else { continue }; if !LISTS.contains(&path) { continue; } if self.all(path).iter().any(|x| x.0 == name && x.1 == *v) { self.unset(path, name)?; } self.unset(OURS, mark)?; }
        if !sites.is_empty() { for path in LISTS {
            let there = self.all(path); let mut free = (1..).map(|n: u32| n.to_string()).filter(|n| !there.iter().any(|x| x.0 == *n));
            for s in sites { let v = rule(s, path.contains("Firefox")); if there.iter().any(|x| x.1 == v) { continue; } let Some(n) = free.next() else { break }; self.set(OURS, &format!("{path}|{n}"), &v)?; self.set(path, &n, &v)?; }
        } }
        for path in LISTS.iter().filter(|p| was.iter().any(|w| w.0.starts_with(**p))) { self.tidy(path); } self.tidy(OURS); Ok(())
    }
}
/// From now on browsers refuse these and no others.
pub fn put(sites: &[&str]) -> Result<(), String> { Reg { hive: HKEY_LOCAL_MACHINE, base: String::new() }.put(sites) }

#[cfg(test)]
mod tests {
    use super::*;
    /// In a corner of its own that no browser reads.
    #[test]
    fn leaves_the_lines_of_others() {
        let top = format!(r"Software\PcPiperTest-{}", std::process::id()); let g = Reg { hive: HKEY_CURRENT_USER, base: format!(r"{top}\") }; let (edge, fox, chrome) = (LISTS[1], LISTS[5], LISTS[0]);
        g.set(edge, "1", "games.example").unwrap(); g.set(r"SOFTWARE\Policies\Mozilla\Firefox\Certificates", "a", "b").unwrap();
        g.put(&["example.com", "example.org/news?id=1"]).unwrap();
        assert_eq!(g.all(edge), [("1", "games.example"), ("2", ".example.com"), ("3", ".example.org/news?id=1")].map(|(a, b)| (a.to_string(), b.to_string()))); assert_eq!(g.all(fox), [("1", "*://example.com/*"), ("2", "*://example.org/news?id=1*")].map(|(a, b)| (a.to_string(), b.to_string())));
        // Somebody else put their own in the place of one of ours.
        g.set(chrome, "2", "theirs.example").unwrap(); g.put(&["example.com"]).unwrap(); assert_eq!(g.all(edge).len(), 2); assert!(g.all(chrome).iter().any(|x| x.1 == "theirs.example"));
        g.put(&[]).unwrap(); assert_eq!(g.all(edge), [("1".to_string(), "games.example".to_string())]); assert_eq!(g.all(chrome).len(), 1); assert!(g.all(fox).is_empty() && g.all(OURS).is_empty());
        let there = |p: &str| unsafe { let mut k = null_mut(); let r = RegOpenKeyExW(g.hive, g.at(p).as_ptr(), 0, KEY_READ, &mut k); if r == 0 { RegCloseKey(k); } r == 0 };
        assert!(!there(LISTS[2]) && !there(r"SOFTWARE\Policies\BraveSoftware") && !there(r"SOFTWARE\Policies\Mozilla\Firefox\WebsiteFilter") && there(r"SOFTWARE\Policies\Mozilla\Firefox\Certificates") && !there(r"SOFTWARE\PcPiper"));
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(&top).as_ptr()); }
    }
}
