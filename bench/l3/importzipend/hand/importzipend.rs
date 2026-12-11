const EOCD_SIGNATURE: u32 = 0x0605_4b50;
const MIN_RECORD_LEN: usize = 22;
const MAX_TAIL_LEN: usize = MIN_RECORD_LEN + u16::MAX as usize;

pub fn find_eocd(file: &[u8]) -> Option<usize> {
    let len = file.len();
    if len < MIN_RECORD_LEN {
        return None;
    }
    let start = if len > MAX_TAIL_LEN { len - MAX_TAIL_LEN } else { 0 };
    let end = len - MIN_RECORD_LEN + 1;
    for at in (start..end).rev() {
        let signature = u32::from_le_bytes(file[at..at + 4].try_into().unwrap());
        if signature == EOCD_SIGNATURE {
            return Some(at);
        }
    }
    None
}
