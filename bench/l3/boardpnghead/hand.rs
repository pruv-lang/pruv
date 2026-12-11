const MIN_BYTES: usize = 24;
const MAX_BYTES: usize = 40 * 1024 * 1024;
const PNG_SIGNATURE: [u8; 8] = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dimensions {
    pub width: u32,
    pub height: u32,
}

pub fn png_dimensions(bytes: &[u8]) -> Option<Dimensions> {
    if bytes.len() < MIN_BYTES || bytes.len() > MAX_BYTES {
        return None;
    }
    if u64::from_be_bytes(bytes[..8].try_into().unwrap()) != u64::from_be_bytes(PNG_SIGNATURE) {
        return None;
    }
    Some(Dimensions {
        width: u32::from_be_bytes(bytes[16..20].try_into().unwrap()),
        height: u32::from_be_bytes(bytes[20..24].try_into().unwrap()),
    })
}
