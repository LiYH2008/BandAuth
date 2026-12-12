use crate::{
    MAX_ENTRIES,
    wire::{self, Frame},
};

pub const SIDE: usize = 52;
pub const PIXELS: usize = SIDE * SIDE * 4;
pub const HEADER: [u8; 12] = [0x19, 0x10, 0, 0, 52, 0, 52, 0, 208, 0, 0, 0];
pub const CHUNK: usize = 468;
pub const LAST: u8 = PIXELS.div_ceil(CHUNK) as u8;
pub const MISSING: u8 = 0;
pub const PRESENT: u8 = 1;
pub const FAILED: u8 = 2;

pub fn path(issuer: &str) -> [u8; 43] {
    use sha2::{Digest, Sha256};
    let hash = Sha256::digest(issuer.as_bytes());
    let mut path = *b"brand-00000000000000000000000000000000.bin\0";
    let hex = b"0123456789abcdef";
    for (index, byte) in hash[..16].iter().copied().enumerate() {
        path[6 + 2 * index] = hex[usize::from(byte >> 4)];
        path[7 + 2 * index] = hex[usize::from(byte & 15)];
    }
    path
}

pub fn range(part: u8) -> core::ops::Range<usize> {
    let offset = usize::from(part.saturating_sub(1)) * CHUNK;
    offset..(offset + CHUNK).min(PIXELS)
}

pub fn request(tx: u32, index: u8, part: u8, pixels: &[u8]) -> Frame {
    let mut body = heapless::Vec::<u8, { CHUNK + 2 }>::new();
    body.extend_from_slice(&[index, part]).unwrap();
    body.extend_from_slice(pixels).unwrap();
    wire::frame(13, tx, &body)
}

pub fn read_request(bytes: &[u8]) -> Option<(u32, u8, u8, &[u8])> {
    let (tx, body) = wire::payload(bytes, 13)?;
    let [index, part, pixels @ ..] = body else {
        return None;
    };
    if usize::from(*index) >= MAX_ENTRIES || *part > LAST {
        return None;
    }
    let expected = if *part == 0 { 0 } else { range(*part).len() };
    (pixels.len() == expected).then_some((tx, *index, *part, pixels))
}

pub fn reply(tx: u32, index: u8, part: u8, status: u8) -> Frame {
    wire::frame(14, tx, &[index, part, status])
}

pub fn read_reply(bytes: &[u8]) -> Option<(u32, u8, u8, u8)> {
    let (tx, body) = wire::payload(bytes, 14)?;
    let [index, part, status @ 0..=FAILED] = *body else {
        return None;
    };
    Some((tx, index, part, status))
}
