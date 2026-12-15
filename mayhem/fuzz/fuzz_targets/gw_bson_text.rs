//! The gateway's hand-written raw BSON scanner and bounded text renderer, over every element
//! type (beyond the fields parse_request inspects).
//!
//! Input = 2 bytes little-endian render budget, then a BSON document.
#![no_main]

use documentdb_gateway_core::protocol::{bson_scanner, bson_text};
use libfuzzer_sys::{fuzz_target, Corpus};

fuzz_target!(|data: &[u8]| -> Corpus {
    if data.len() < 2 {
        return Corpus::Reject;
    }
    let budget = usize::from(u16::from_le_bytes([data[0], data[1]]));
    let doc = &data[2..];

    let _ = bson_scanner::first_field_name(doc);
    let scanned = bson_scanner::scan_document(doc, |f| {
        let _ = f.name_str();
        let _ = f.as_bool();
        let _ = f.as_i32();
        let _ = f.as_i64();
        let _ = f.as_f64();
        let _ = f.as_str();
        let _ = f.to_i64();
        let _ = f.as_binary_data();
        if let Some(sub) = f.as_document_bytes() {
            let _ = bson_scanner::first_field_name(sub);
        }
        if let Some(sub) = f.as_embedded_document_bytes() {
            let _ = bson_scanner::scan_document(sub, |g| {
                let _ = g.as_str();
                Ok(())
            });
        }
        Ok(())
    });
    if let Ok(text) = bson_text::render_bounded_document(doc, budget) {
        let _ = text.as_str().len();
    }
    if scanned.is_err() {
        return Corpus::Keep;
    }
    Corpus::Keep
});
