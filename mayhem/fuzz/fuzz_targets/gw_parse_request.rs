//! Mongo wire-protocol frame parser of the DocumentDB gateway (pre-auth network input).
//!
//! Input = one raw wire frame as a client sends it: 16-byte header (length, requestId,
//! responseTo, opCode) + body. Mirrors the gateway's own read path
//! (`reader::read_header_with_timeout` / `read_request_with_timeout`, minus the tokio idle
//! timeout): `Header::read_from`, then the body of `message_length - 16` bytes, with the
//! pre-auth size limit, into `RequestMessage`, then `parse_request` and the
//! `parse_request_payload` error-path parser, and the accessors the gateway logs.
#![no_main]

use documentdb_gateway_core::{
    protocol::{bson_text, header::Header, reader, MAX_PRE_AUTH_MESSAGE_SIZE_BYTES},
    requests::{RequestMessage, RequestObservation},
};
use libfuzzer_sys::{fuzz_target, Corpus};

fuzz_target!(|data: &[u8]| -> Corpus {
    let mut cursor: &[u8] = data;
    let Ok(header) = futures::executor::block_on(Header::read_from(&mut cursor)) else {
        return Corpus::Reject;
    };
    // The gateway refuses frames over the pre-auth limit before reading the body
    // (reader::request_message_size with authenticated = false).
    if header.message_length() > MAX_PRE_AUTH_MESSAGE_SIZE_BYTES {
        return Corpus::Reject;
    }
    let body_len = header.message_length() as usize - Header::LENGTH;
    // read_exact on the socket: a short frame never becomes a request.
    let Some(body) = cursor.get(..body_len) else {
        return Corpus::Reject;
    };
    let message = RequestMessage::new(
        bytes::Bytes::copy_from_slice(body),
        header.op_code(),
        header.request_id(),
        header.response_to(),
    );

    let _ = reader::requires_response_from_parsed_message(&message);

    let mut requires_response = true;
    match reader::parse_request(&message, &mut requires_response, true, true) {
        Ok(request) => {
            let obs = RequestObservation::strict(&request);
            let _ = obs.request_type();
            let _ = obs.operation_name();
            let _ = obs.db();
            let _ = obs.collection();
            let _ = bson_text::render_bounded_document(obs.document_bytes(), 4096);
            let _ = request.explain_target();
        }
        Err(_) => {
            let mut requires_response = true;
            if let Ok(preview) = reader::parse_request_payload(&message, &mut requires_response) {
                let obs = RequestObservation::preview(&preview);
                let _ = obs.request_type();
                let _ = obs.db();
                let _ = obs.collection();
                let _ = bson_text::render_bounded_document(obs.document_bytes(), 4096);
            }
        }
    }
    Corpus::Keep
});
