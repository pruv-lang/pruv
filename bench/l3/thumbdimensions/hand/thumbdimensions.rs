#[derive(Debug, PartialEq, Eq)]
pub struct Dimensions {
    pub width: i64,
    pub height: i64,
}

pub fn encoded_size(bytes: &[u8]) -> Option<Dimensions> {
    let n = bytes.len();
    if n >= 24 && u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) == 0x8950_4e47 {
        return Some(Dimensions {
            width: u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]).into(),
            height: u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]).into(),
        });
    }
    if n >= 10
        && u16::from_le_bytes([bytes[0], bytes[1]]) & 0x7f7f == u16::from_le_bytes(*b"GI")
        && bytes[2] & 0x7f == b'F'
    {
        return Some(Dimensions {
            width: u16::from_le_bytes([bytes[6], bytes[7]]).into(),
            height: u16::from_le_bytes([bytes[8], bytes[9]]).into(),
        });
    }
    if n >= 16
        && u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) & 0x7f7f_7f7f
            == u32::from_le_bytes(*b"RIFF")
        && u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) & 0x7f7f_7f7f
            == u32::from_le_bytes(*b"WEBP")
    {
        let kind = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) & 0x7f7f_7f7f;
        if kind == u32::from_le_bytes(*b"VP8X") && n >= 30 {
            return Some(Dimensions {
                width: i64::from(u32::from_le_bytes([bytes[24], bytes[25], bytes[26], 0])) + 1,
                height: i64::from(u32::from_le_bytes([bytes[27], bytes[28], bytes[29], 0])) + 1,
            });
        }
        if kind == u32::from_le_bytes(*b"VP8L") && n >= 25 {
            let bits = u32::from_le_bytes([bytes[21], bytes[22], bytes[23], bytes[24]]);
            return Some(Dimensions {
                width: i64::from(bits & 0x3fff) + 1,
                height: i64::from((bits >> 14) & 0x3fff) + 1,
            });
        }
        if kind == u32::from_le_bytes(*b"VP8 ") && n >= 30 {
            return Some(Dimensions {
                width: i64::from(u16::from_le_bytes([bytes[26], bytes[27]]) & 0x3fff),
                height: i64::from(u16::from_le_bytes([bytes[28], bytes[29]]) & 0x3fff),
            });
        }
        return None;
    }
    if n < 4 || bytes[0] != 0xff || bytes[1] != 0xd8 {
        return None;
    }
    let mut index = 2;
    while index + 9 <= n {
        if bytes[index] != 0xff {
            return None;
        }
        let marker = bytes[index + 1];
        if marker == 0xff {
            index += 1;
            continue;
        }
        if (0xc0..=0xcf).contains(&marker) && marker != 0xc4 && marker != 0xc8 && marker != 0xcc {
            return Some(Dimensions {
                width: u16::from_be_bytes([bytes[index + 7], bytes[index + 8]]).into(),
                height: u16::from_be_bytes([bytes[index + 5], bytes[index + 6]]).into(),
            });
        }
        index += 2 + usize::from(u16::from_be_bytes([bytes[index + 2], bytes[index + 3]]));
    }
    None
}
