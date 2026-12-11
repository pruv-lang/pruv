fn ecma_space(c: i64) -> bool {
    return (c >= 9 && c <= 13) || c == 32 || c == 160 || c == 5760
        || (c >= 8192 && c <= 8202) || c == 8232 || c == 8233
        || c == 8239 || c == 8287 || c == 12288 || c == 65279;
}

fn digit_value(c: i64) -> i64 {
    if c >= 48 && c <= 57 { return c - 48; }
    if c >= 65 && c <= 70 { return c - 55; }
    if c >= 97 && c <= 102 { return c - 87; }
    return -1;
}

fn prefix_radix(c: i64) -> i64 {
    if c == 120 || c == 88 { return 16; }
    if c == 111 || c == 79 { return 8; }
    if c == 98 || c == 66 { return 2; }
    return 10;
}

fn parse_low_word(text: &str) -> Option<i64> {
    let mut started = false;
    let mut negative = false;
    let mut allow_prefix = false;
    let mut has_digit = false;
    let mut trailing = false;
    let mut radix: i64 = 10;
    let mut word: i64 = 0;
    for ch in text.chars() {
        let c = ch as i64;
        if ecma_space(c) {
            if started { trailing = true; }
            continue;
        }
        if trailing { return None; }
        if !started {
            started = true;
            if c == 45 || c == 43 {
                negative = c == 45;
                continue;
            }
            if c == 48 {
                allow_prefix = true;
                has_digit = true;
                continue;
            }
        }
        if allow_prefix {
            allow_prefix = false;
            radix = prefix_radix(c);
            if radix != 10 {
                has_digit = false;
                continue;
            }
        }
        let digit = digit_value(c);
        if digit < 0 || digit >= radix { return None; }
        has_digit = true;
        word = word.wrapping_mul(radix).wrapping_add(digit);
    }
    if started && !has_digit { return None; }
    if negative { word = word.wrapping_mul(-1); }
    return Some(word);
}

fn append_hex_word(mut out: String, part: i64) -> String {
    out.push_str("0x");
    let mut shift: i64 = 28;
    while shift >= 0 {
        let nibble = (part >> shift) & 15;
        let mut code = nibble + 48;
        if nibble >= 10 { code = nibble + 87; }
        out.push(char::from_u32(code as u32).unwrap());
        shift = shift - 4;
    }
    return out;
}

pub fn luid_key(text: &str) -> Option<String> {
    match parse_low_word(text) {
        None => { return None; },
        Some(word) => {
            let mut out = append_hex_word(String::with_capacity(21), ((word as u64) >> 32) as i64);
            out.push_str("_");
            out = append_hex_word(out, word & 4294967295);
            return Some(out);
        },
    }
}
