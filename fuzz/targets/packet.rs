// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! A packet as anybody in the network could send it. Whatever stands in it, reading it must not end the program.
#![no_main]
use whoisthere_core::win::sniff;
libfuzzer_sys::fuzz_target!(|b: &[u8]| { let _ = sniff::read(b); let _ = sniff::foreign(b, 0.0); });
