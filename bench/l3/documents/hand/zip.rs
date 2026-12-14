pub enum Total {
    Invalid,
    Unbounded,
    Bytes(i64),
}

pub fn zip_total(data: &[u8]) -> Total {
    let word = |p: usize| u32::from_le_bytes(data[p..p + 4].try_into().unwrap()) as usize;
    let short = |p: usize| u16::from_le_bytes(data[p..p + 2].try_into().unwrap()) as usize;
    if data.len() < 22 {
        return Total::Invalid;
    }
    let mut end = data.len() - 22;
    while word(end) != 0x06054b50 {
        if end == 0 || end + 65557 == data.len() {
            return Total::Invalid;
        }
        end -= 1;
    }
    let count = short(end + 10);
    let mut at = word(end + 16);
    if count == 65535 || at == 4294967295 {
        return Total::Unbounded;
    }
    let mut total = 0i64;
    for _ in 0..count {
        if at + 46 > data.len() || word(at) != 0x02014b50 {
            return Total::Invalid;
        }
        let size = word(at + 24);
        if size == 4294967295 {
            return Total::Unbounded;
        }
        total += size as i64;
        at += 46 + short(at + 28) + short(at + 30) + short(at + 32);
    }
    Total::Bytes(total)
}
