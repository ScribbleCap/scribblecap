//! Editable payload in a top-level ISOBMFF `uuid` box (HEIF/AVIF).
//!
//! The box is appended after every other top-level box, so no `iloc` offsets
//! move and readers that do not know the UUID skip it (ISO/IEC 14496-12 §4.2).

use super::containers::Extracted;
use super::{EditableError, MAX_PAYLOAD_BYTES};

/// Our extended type, `b987ba5a-34e7-45ce-bb7f-d84a1940a9bb`.
pub(super) const UUID: [u8; 16] = [
    0xb9, 0x87, 0xba, 0x5a, 0x34, 0xe7, 0x45, 0xce, 0xbb, 0x7f, 0xd8, 0x4a, 0x19, 0x40, 0xa9, 0xbb,
];
const HEADER: usize = 8 + UUID.len();

pub(super) fn embed(mut flat: Vec<u8>, payload: &[u8]) -> Result<Vec<u8>, EditableError> {
    let size = u32::try_from(HEADER + payload.len()).map_err(|_| EditableError::Limits)?;
    flat.try_reserve(HEADER + payload.len())
        .map_err(|_| EditableError::Limits)?;
    flat.extend_from_slice(&size.to_be_bytes());
    flat.extend_from_slice(b"uuid");
    flat.extend_from_slice(&UUID);
    flat.extend_from_slice(payload);
    Ok(flat)
}

/// Walk the top-level boxes, checking that their sizes tile the file exactly.
/// The preview fingerprint covers every byte except our `uuid` box.
pub(super) fn extract(bytes: &[u8]) -> Result<Extracted<'_>, EditableError> {
    let mut position = 0usize;
    let mut payload = None;
    let mut fingerprint = crc32fast::Hasher::new();
    while position < bytes.len() {
        let header = bytes
            .get(position..position + 8)
            .ok_or_else(|| invalid("truncated box header"))?;
        let kind = &header[4..8];
        let (header_length, size) =
            match u32::from_be_bytes([header[0], header[1], header[2], header[3]]) {
                0 => (8, bytes.len() - position),
                1 => {
                    let large = bytes
                        .get(position + 8..position + 16)
                        .ok_or_else(|| invalid("truncated large box size"))?;
                    let large =
                        u64::from_be_bytes(large.try_into().map_err(|_| invalid("box size"))?);
                    (
                        16,
                        usize::try_from(large).map_err(|_| invalid("box size exceeds file"))?,
                    )
                }
                size => (8, size as usize),
            };
        let end = position
            .checked_add(size)
            .filter(|end| size >= header_length && *end <= bytes.len())
            .ok_or_else(|| invalid("box size exceeds file or is too small"))?;
        if position == 0 && kind != b"ftyp" {
            return Err(invalid("HEIF must begin with ftyp"));
        }
        let body = &bytes[position + header_length..end];
        if kind == b"uuid" && body.starts_with(&UUID) {
            if size - header_length - UUID.len() > MAX_PAYLOAD_BYTES {
                return Err(EditableError::Limits);
            }
            if payload.replace(&body[UUID.len()..]).is_some() {
                return Err(invalid("duplicate editable uuid boxes"));
            }
        } else {
            fingerprint.update(&bytes[position..end]);
        }
        position = end;
    }
    Ok(Extracted {
        payload,
        dimensions: None,
        fingerprint: fingerprint.finalize(),
    })
}

fn invalid(reason: &'static str) -> EditableError {
    EditableError::InvalidContainer(reason)
}
