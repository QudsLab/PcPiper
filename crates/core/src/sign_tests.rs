// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
use super::*;
fn bytes(s: &str) -> Vec<u8> { (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect() }
#[test]
fn only_the_same_words_fit() {
    let k = make().unwrap(); let (p, s) = sign(&k, b"/api/alive\n1\nab\n{}").unwrap(); assert!(fits(&p, b"/api/alive\n1\nab\n{}", &s) && !fits(&p, b"/api/error\n1\nab\n{}", &s));
    assert_eq!(sign(&k, b"x").unwrap().0, p); let other = sign(&make().unwrap(), b"/api/alive\n1\nab\n{}").unwrap(); assert!(other.0 != p && !fits(&other.0, b"/api/alive\n1\nab\n{}", &s)); assert!(sign(b"no key", b"x").is_none() && !fits(b"no key", b"x", &s));
}
/// The example of RFC 6979, A.2.5, so every system and the server mean the same.
#[test]
fn reads_what_others_signed() {
    let p = bytes("60FED4BA255A9D31C961EB74C6356D68C049B8923B61FA6CE669622E60F29FB67903FE1008B8BC99A41AE9E95628BC64F2F1B20C2D7E9F5177A3C294D4462299");
    let s = bytes("EFD48B2AACB6A8FD1140DD9CD45E81D69D2C877B56AAF991C34D0EA84EAF3716F7CB1C942D657C41D436C7A1B6E29F65F3E900DBB9AFF4064DC4AB2F843ACDA8"); assert!(fits(&p, b"sample", &s) && !fits(&p, b"Sample", &s));
}
