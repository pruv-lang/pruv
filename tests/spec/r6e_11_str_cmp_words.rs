fn main() {
    // Texts built at run time so no compare is folded: lengths 0..=26, the first difference at every position,
    // in both directions, with ASCII and high bytes (é, U+10000) on either side, and strict prefixes.
    let base = "2026-12-08T10:22:33.123Zé𐀀x";
    let mut texts: Vec<String> = Vec::new();
    for n in 0..=base.len() {
        if base.is_char_boundary(n) {
            texts.push(base[..n].to_string());
        }
    }
    let mut bumped: Vec<String> = Vec::new();
    for t in &texts {
        let bytes = t.as_bytes();
        for k in 0..bytes.len() {
            if bytes[k].is_ascii_digit() {
                let mut b = bytes.to_vec();
                b[k] = if b[k] == b'9' { b'0' } else { b[k] + 1 };
                bumped.push(String::from_utf8(b).unwrap());
            }
            if bytes[k] < 0x80 {
                let mut b = bytes.to_vec();
                b[k] = b'~';
                bumped.push(String::from_utf8(b.clone()).unwrap());
                let mut c = bytes[..k].to_vec();
                c.extend_from_slice("é".as_bytes());
                bumped.push(String::from_utf8(c).unwrap());
            }
        }
    }
    texts.extend(bumped);
    // The first differing byte of a whole word has its top bit set on one side only (0xC3 vs 'z'): a signed word
    // compare would get these wrong.
    for t in ["é123456", "z1234567", "é1234567x", "z1234567x", "12345678é", "12345678z"] {
        texts.push(t.to_string());
    }
    let mut pairs = 0u64;
    let mut bad = 0u64;
    for a in &texts {
        for b in &texts {
            let want = match a.as_bytes().cmp(b.as_bytes()) {
                std::cmp::Ordering::Less => -1,
                std::cmp::Ordering::Equal => 0,
                std::cmp::Ordering::Greater => 1,
            };
            pairs += 1;
            if sol::cmp(a, b) != want {
                bad += 1;
            }
        }
    }
    println!("{}", if pairs > 10000 && bad == 0 { 1 } else { 0 });
}
