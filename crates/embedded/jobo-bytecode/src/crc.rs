//! CRC-32 (IEEE 802.3, the zlib one), bit by bit: no table, so the
//! device's code stays small. It runs once, when the device starts.

const POLY: u32 = 0xEDB8_8320;

fn update(mut crc: u32, byte: u8) -> u32 {
    crc ^= byte as u32;
    for _ in 0..8 {
        crc = if crc & 1 != 0 {
            (crc >> 1) ^ POLY
        } else {
            crc >> 1
        };
    }
    crc
}

/// The CRC-32 of `bytes`.
pub fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |c, b| update(c, *b))
}

/// The CRC-32 of the little-endian bytes of `words`.
pub(crate) fn crc32_words(words: &[u32]) -> u32 {
    !words.iter().flat_map(|w| w.to_le_bytes()).fold(!0, update)
}
