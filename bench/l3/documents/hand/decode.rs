pub enum Encoding {
    Utf8,
    Utf16Le,
    Utf16Be,
    Cp949,
}
pub struct Decoded {
    pub encoding: Encoding,
    pub text: String,
}
pub fn looks_binary(data: &[u8]) -> bool {
    for i in 0..data.len() {
        if i == 8192 {
            break;
        }
        if data[i] == 0 {
            return true;
        }
    }
    false
}
fn utf16(b: &[u8], big: bool) -> String {
    let unit = |i: usize| {
        let a = [b[i], b[i + 1]];
        (if big {
            u16::from_be_bytes(a)
        } else {
            u16::from_le_bytes(a)
        }) as u32
    };
    let mut out = String::with_capacity(b.len());
    let mut i = if b.len() >= 2 && unit(0) == 65279 {
        2
    } else {
        0
    };
    while i < b.len() {
        if i + 2 > b.len() {
            out.push('�');
            break;
        }
        let mut cp = unit(i);
        i += 2;
        if (55296..56320).contains(&cp) {
            if i + 2 > b.len() {
                out.push('�');
                break;
            }
            let low = unit(i);
            if (56320..57344).contains(&low) {
                cp = 65536 + (cp - 55296) * 1024 + low - 56320;
                i += 2;
            } else {
                cp = 65533
            }
        }
        out.push(char::from_u32(cp).unwrap_or('�'));
    }
    out
}
fn legacy(b: &[u8], ks: &[u8]) -> String {
    let mut out = String::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let lead = b[i] as usize;
        i += 1;
        let mut cp = 65533;
        if lead < 160 && lead != 142 && lead != 143 {
            cp = lead as u32
        }
        if (161..=254).contains(&lead) && i < b.len() && b[i] >= 160 {
            let trail = b[i] as usize;
            i += 1;
            if (161..=254).contains(&trail) {
                let at = ((lead - 161) * 94 + trail - 161) * 2;
                cp = u16::from_le_bytes([ks[at], ks[at + 1]]) as u32;
            }
        }
        out.push(char::from_u32(cp).unwrap_or('�'));
    }
    out
}
pub fn decode_bytes(b: &[u8], ks: &[u8]) -> Decoded {
    use Encoding::*;
    let (encoding, text) = if let Some(t) = b.strip_prefix(&[239, 187, 191]) {
        (
            Utf8,
            String::from_utf8_lossy(t.strip_prefix(&[239, 187, 191]).unwrap_or(t)).into_owned(),
        )
    } else if let Some(t) = b.strip_prefix(&[255, 254]) {
        (Utf16Le, utf16(t, false))
    } else if let Some(t) = b.strip_prefix(&[254, 255]) {
        (Utf16Be, utf16(t, true))
    } else if let Ok(s) = std::str::from_utf8(b) {
        (Utf8, s.to_owned())
    } else {
        (Cp949, legacy(b, ks))
    };
    Decoded { encoding, text }
}
