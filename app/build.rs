// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! Puts the picture and the name of the program into it. A .res file is simple enough to write by hand, so no resource
//! compiler is needed.
pub fn main() {
    println!("cargo:rerun-if-changed=icon.ico");
    println!("cargo:rerun-if-changed=ui");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") { return; }
    let ico = std::fs::read("icon.ico").expect("icon.ico");
    let two = |i: usize| u16::from_le_bytes([ico[i], ico[i + 1]]);
    let four = |i: usize| u32::from_le_bytes([ico[i], ico[i + 1], ico[i + 2], ico[i + 3]]) as usize;
    let mut res = vec![];
    let mut put = |kind: u16, id: u16, data: &[u8]| {
        res.extend((data.len() as u32).to_le_bytes());
        res.extend(32u32.to_le_bytes());
        for v in [0xffff, kind, 0xffff, id] { res.extend(v.to_le_bytes()); }
        for v in [0u16, 0, 0x1010, 0x409, 0, 0, 0, 0] { res.extend(v.to_le_bytes()); }
        res.extend(data);
        while res.len() % 4 != 0 { res.push(0); }
    };
    put(0, 0, &[]);
    let mut group = ico[..6].to_vec();
    for n in 0..two(4) {
        let e = 6 + 16 * n as usize;
        put(3, n + 1, &ico[four(e + 12)..four(e + 12) + four(e + 8)]);
        group.extend(&ico[e..e + 12]);
        group.extend((n + 1).to_le_bytes());
    }
    put(14, 1, &group);
    put(16, 1, &about());
    let to = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("icon.res");
    std::fs::write(&to, res).unwrap();
    println!("cargo:rustc-link-arg-bins={}", to.display());
}

/// What Windows shows about the file: in its properties, in the Task Manager, and when it asks for permission.
fn about() -> Vec<u8> {
    fn wide(s: &str) -> Vec<u8> { s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect() }
    fn pad(v: &mut Vec<u8>) { while !v.len().is_multiple_of(4) { v.push(0); } }
    // Length, length of the value (text is counted in letters), kind, name, value, and what is inside.
    fn node(key: &str, text: bool, value: &[u8], inside: &[Vec<u8>]) -> Vec<u8> {
        let mut v = vec![0, 0];
        v.extend(((if text { value.len() / 2 } else { value.len() }) as u16).to_le_bytes());
        v.extend((text as u16).to_le_bytes());
        v.extend(wide(key));
        pad(&mut v);
        v.extend(value);
        for i in inside { pad(&mut v); v.extend(i); }
        let n = (v.len() as u16).to_le_bytes();
        v[..2].copy_from_slice(&n);
        v
    }
    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    let mut n = version.split('.').map(|n| n.parse::<u32>().unwrap_or(0));
    let (high, low) = (n.next().unwrap_or(0) << 16 | n.next().unwrap_or(0), n.next().unwrap_or(0) << 16);
    let fixed: Vec<u8> = [0xfeef_04bd, 0x1_0000, high, low, high, low, 0x3f, 0, 0x4_0004, 1, 0, 0, 0].iter().flat_map(|v: &u32| v.to_le_bytes()).collect();
    let texts: Vec<_> = [("FileDescription", "PcPiper"), ("ProductName", "PcPiper"), ("FileVersion", &*version), ("ProductVersion", &*version)].iter().map(|(k, v)| node(k, true, &wide(v), &[])).collect();
    node("VS_VERSION_INFO", false, &fixed, &[node("StringFileInfo", true, &[], &[node("040904b0", true, &[], &texts)]), node("VarFileInfo", true, &[], &[node("Translation", false, &[9, 4, 0xb0, 4], &[])])])
}
