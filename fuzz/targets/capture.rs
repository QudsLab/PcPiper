// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! A file of packets (pcap, pcapng) as somebody could hand it over.
#![no_main]
use whoisthere_core::{record, win::sniff};
libfuzzer_sys::fuzz_target!(|b: &[u8]| {
    let d = std::env::temp_dir().join(format!("capture{}", std::process::id())); let f = d.with_extension("pcap"); let _ = std::fs::write(&f, b);
    let _ = record::open(&f, &d, sniff::foreign); let _ = std::fs::remove_dir_all(&d);
});
