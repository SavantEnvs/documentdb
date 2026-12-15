//! Known-answer probe for mayhem/test.sh: parses fixed wire frames / BSON documents with the
//! gateway's own parser and prints the values it extracted, one `KEY=value` per line.
//!
//! Usage: kat frame <file> | kat text <file>
use documentdb_gateway_core::{
    protocol::{bson_scanner, bson_text, header::Header, reader},
    requests::{RequestMessage, RequestObservation},
};

fn frame(data: &[u8]) {
    let mut cursor: &[u8] = data;
    let header = futures::executor::block_on(Header::read_from(&mut cursor)).expect("header");
    println!("LEN={} OP={:?} ID={}", header.message_length(), header.op_code(), header.request_id());
    let body = &cursor[..header.message_length() as usize - Header::LENGTH];
    let message = RequestMessage::new(
        bytes::Bytes::copy_from_slice(body),
        header.op_code(),
        header.request_id(),
        header.response_to(),
    );
    let mut rr = true;
    let request = reader::parse_request(&message, &mut rr, true, true).expect("parse_request");
    let obs = RequestObservation::strict(&request);
    println!("OPERATION={}", obs.operation_name());
    println!("DB={}", obs.db().unwrap_or("-"));
    println!("COLLECTION={}", obs.collection().unwrap_or("-"));
    println!("REQUIRES_RESPONSE={rr}");
    let text = bson_text::render_bounded_document(obs.document_bytes(), 4096).expect("render");
    println!("TEXT={}", text.as_str());
}

fn text(data: &[u8]) {
    let (first, ty) = bson_scanner::first_field_name(data).expect("first field");
    println!("FIRST={first} TYPE={ty}");
    let mut n = 0;
    let mut ints = 0i64;
    bson_scanner::scan_document(data, |f| {
        n += 1;
        if let Some(v) = f.to_i64() {
            ints += v;
        }
        Ok(())
    })
    .expect("scan");
    println!("FIELDS={n} INTSUM={ints}");
    println!("TEXT={}", bson_text::render_bounded_document(data, 4096).expect("render").as_str());
    println!("TEXT20={}", bson_text::render_bounded_document(data, 20).expect("render").as_str());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&args[2]).expect("read input");
    match args[1].as_str() {
        "frame" => frame(&data),
        "text" => text(&data),
        _ => panic!("usage: kat frame|text <file>"),
    }
}
