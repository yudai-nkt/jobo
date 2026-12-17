//! UF2 files, as Microsoft's UF2 specification defines them
//! (github.com/microsoft/uf2, MIT): 512-byte blocks, each with 256 bytes
//! of payload for one flash address.

const MAGIC_START_0: u32 = 0x0A32_4655;
const MAGIC_START_1: u32 = 0x9E5D_5157;
const MAGIC_END: u32 = 0x0AB1_6F30;
/// The flag saying the block carries a family ID.
const FAMILY_PRESENT: u32 = 0x0000_2000;
const PAYLOAD: usize = 256;
const BLOCK: usize = 512;

/// The UF2 file that writes each part's bytes from its address, for a
/// chip of family `family`. The last block of a part is padded with
/// zeros.
pub fn write(parts: &[(u32, &[u8])], family: u32) -> Vec<u8> {
    let chunks: Vec<(u32, &[u8])> = parts
        .iter()
        .flat_map(|&(address, bytes)| {
            bytes
                .chunks(PAYLOAD)
                .enumerate()
                .map(move |(i, c)| (address + (i * PAYLOAD) as u32, c))
        })
        .collect();
    let total = chunks.len() as u32;
    let mut out = Vec::with_capacity(chunks.len() * BLOCK);
    for (n, (address, payload)) in chunks.into_iter().enumerate() {
        let header = [
            MAGIC_START_0,
            MAGIC_START_1,
            FAMILY_PRESENT,
            address,
            PAYLOAD as u32,
            n as u32,
            total,
            family,
        ];
        let start = out.len();
        for w in header {
            out.extend(w.to_le_bytes());
        }
        out.extend(payload);
        out.resize(start + BLOCK - 4, 0);
        out.extend(MAGIC_END.to_le_bytes());
    }
    out
}
