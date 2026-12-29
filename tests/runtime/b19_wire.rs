// pkgs/wire: base64 test vectors, random round trips against a bit-by-bit reference, hostile text,
// utf8_cut against std at every prefix, and UUID text against formatted hex.
fn reference(data: &[u8], alphabet: &[u8], pad: bool) -> Vec<u8> {
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0);
    for &b in data {
        acc = (acc << 8) | b as u32;
        bits += 8;
        while bits >= 6 {
            bits -= 6;
            out.push(alphabet[((acc >> bits) & 63) as usize]);
        }
    }
    if bits > 0 {
        out.push(alphabet[((acc << (6 - bits)) & 63) as usize]);
    }
    while pad && out.len() % 4 != 0 {
        out.push(b'=');
    }
    out
}

fn main() {
    let std_ab = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let url_ab = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let decoded = |text: &[u8], url: bool, pad: bool| -> Option<Vec<u8>> {
        let r = sol::dec(text, url, pad);
        if r[0] == 1 { Some(r[1..].to_vec()) } else { None }
    };
    // RFC 4648 section 10
    for (plain, text) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="),
                          ("fooba", "Zm9vYmE="), ("foobar", "Zm9vYmFy")] {
        assert_eq!(&sol::enc(plain.as_bytes())[..], text.as_bytes());
        assert_eq!(decoded(text.as_bytes(), false, true).unwrap(), plain.as_bytes());
    }
    let mut seed = 0x2545f4914f6cdd1du64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for n in 0..300usize {
        let data: Vec<u8> = (0..n).map(|_| next() as u8).collect();
        let a = sol::enc(&data);
        assert_eq!(&a[..], &reference(&data, std_ab, true)[..], "encode {}", n);
        let u = sol::enc_url(&data);
        assert_eq!(&u[..], &reference(&data, url_ab, false)[..], "encode_url {}", n);
        assert_eq!(decoded(&a, false, true).unwrap(), data);
        assert_eq!(decoded(&u, true, false).unwrap(), data);
    }
    // refused: missing or extra padding, padding where none is allowed, a single trailing symbol, stray
    // trailing bits, the other alphabet, bytes outside the alphabet
    for bad in ["Zg", "Zg=", "Zg===", "Z", "Z===", "Zh==", "Zm9=", "Zm-v", "Zm9v\n", "Zm 9", "=Zm9", "Zg==Zg=="] {
        assert_eq!(decoded(bad.as_bytes(), false, true), None, "{:?}", bad);
    }
    for bad in ["Zg==", "Zg=", "Z", "Zm9vZ", "Zh", "Zm+v", "Zm/v"] {
        assert_eq!(decoded(bad.as_bytes(), true, false), None, "{:?}", bad);
    }
    assert_eq!(decoded(b"\xff\xff\xff\xff", false, true), None);

    // utf8_cut: for every prefix of valid text, the cut is the longest valid prefix
    let text = "a\u{e9}\u{d55c}\u{1f600}z\u{7ff}\u{800}\u{ffff}\u{10000}\u{10ffff}".as_bytes();
    for start in 0..text.len() {
        if start > 0 && (text[start] & 0xc0) == 0x80 {
            continue;
        }
        for end in start..=text.len() {
            let part = &text[start..end];
            let valid = match std::str::from_utf8(part) {
                Ok(s) => s.len(),
                Err(e) => e.valid_up_to(),
            };
            assert_eq!(sol::cut(part) as usize, valid, "cut {}..{}", start, end);
        }
    }
    // not UTF-8: left whole for the decoder to report
    for bad in [&[0x80u8, 0x80, 0x80, 0x80][..], &[b'a', 0xff], &[b'a', 0xc0], &[0x80]] {
        assert_eq!(sol::cut(bad) as usize, bad.len());
    }
    // uuid_v4_text: the hex of the bytes with the version and variant bits set, in the 8-4-4-4-12 form
    for round in 0..1000usize {
        let random: [u8; 16] = match round {
            0 => [0; 16],
            1 => [255; 16],
            _ => std::array::from_fn(|_| next() as u8),
        };
        let mut b = random;
        b[6] = (b[6] & 0x0f) | 0x40;
        b[8] = (b[8] & 0x3f) | 0x80;
        let hex: String = b.iter().map(|v| format!("{v:02x}")).collect();
        let want = format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..]);
        assert_eq!(&sol::uuid(&random)[..], want.as_bytes(), "uuid {:?}", random);
    }
    println!("wire ok");
}
