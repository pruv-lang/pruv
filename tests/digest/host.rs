// Published vectors, then random comparison with the RustCrypto crates at length boundaries and split points.
mod sol;

use hmac::{Hmac, Mac};
use sha1::{Digest, Sha1};
use sha2::Sha256;

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| self.next() as u8).collect()
    }
}

fn hmac256(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut m = Hmac::<Sha256>::new_from_slice(key).unwrap();
    m.update(data);
    m.finalize().into_bytes().to_vec()
}

fn hmac1(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut m = Hmac::<Sha1>::new_from_slice(key).unwrap();
    m.update(data);
    m.finalize().into_bytes().to_vec()
}

fn pair(a: &[u8], b: &[u8]) -> Vec<u8> {
    [a, b].concat()
}

fn published() {
    let million = vec![b'a'; 1_000_000];
    let long: &[u8] = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
    for (data, d256, d1) in [
        (&b""[..], "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855", "da39a3ee5e6b4b0d3255bfef95601890afd80709"),
        (&b"abc"[..], "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad", "a9993e364706816aba3e25717850c26c9cd0d89d"),
        (long, "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1", "84983e441c3bd26ebaae4aa1f95129e5e54670f1"),
        (&million[..], "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0", "34aa973cd4c4daa4f61eeb2bdbad27316534016f"),
    ] {
        assert_eq!(sol::sha256_one(data), unhex(d256), "sha256 len {}", data.len());
        assert_eq!(sol::sha1_one(data), unhex(d1), "sha1 len {}", data.len());
    }

    // RFC 4231 (HMAC-SHA-256) cases 1-3, 6, 7
    let key_long = [0xaau8; 131];
    for (key, data, tag) in [
        (&[0x0bu8; 20][..], &b"Hi There"[..], "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"),
        (b"Jefe", b"what do ya want for nothing?", "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"),
        (&[0xaa; 20], &[0xdd; 50], "773ea91e36800e46854db8ebd09181a72959098b3ef8c122d9635514ced565fe"),
        (&key_long, b"Test Using Larger Than Block-Size Key - Hash Key First", "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"),
        (&key_long, b"This is a test using a larger than block-size key and a larger than block-size data. The key needs to be hashed before being used by the HMAC algorithm.", "9b09ffa71b942fcb27635fbcd5b0e944bfdc63644f0713938a7f51535c3a35e2"),
    ] {
        assert_eq!(sol::hmac_sha256_split(key, data, 0), pair(&unhex(tag), &unhex(tag)), "hmac-sha256 {tag}");
    }
    // RFC 2202 (HMAC-SHA-1) cases 1-3, 6, 7
    for (key, data, tag) in [
        (&[0x0bu8; 20][..], &b"Hi There"[..], "b617318655057264e28bc0b6fb378c8ef146be00"),
        (b"Jefe", b"what do ya want for nothing?", "effcdf6ae5eb2fa2d27416d5f184df9c259a7c79"),
        (&[0xaa; 20], &[0xdd; 50], "125d7342b9ac11cd91a39af48aa17b4f63f175d3"),
        (&[0xaa; 80], b"Test Using Larger Than Block-Size Key - Hash Key First", "aa4ae5e15272d00e95705637ce8a3b55ed402112"),
        (&[0xaa; 80], b"Test Using Larger Than Block-Size Key and Larger Than One Block-Size Data", "e8e99d0f45237d786d6bbaa7965c7808bbff1a91"),
    ] {
        assert_eq!(sol::hmac_sha1_split(key, data, 0), pair(&unhex(tag), &unhex(tag)), "hmac-sha1 {tag}");
    }

    // RFC 5869 (HKDF-SHA-256) cases 1-3
    let seq = |from: u16, to: u16| (from..to).map(|x| x as u8).collect::<Vec<u8>>();
    for (ikm, salt, info, okm) in [
        (vec![0x0b; 22], seq(0, 13), seq(0xf0, 0xfa), "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865"),
        (seq(0, 0x50), seq(0x60, 0xb0), seq(0xb0, 0x100), "b11e398dc80327a1c8e7f78c596a49344f012eda2d4efad8a050cc4c19afa97c59045a99cac7827271cb41c65e590e09da3275600c2f09b8367793a9aca3db71cc30c58179ec3e87c14c01d5c1f3434f1d87"),
        (vec![0x0b; 22], vec![], vec![], "8da4e775a563c18f715f802a063c5a31b8a11f5c5ee1879ec3454e5f3c738d2d9d201395faa4b61a96c8"),
    ] {
        let okm = unhex(okm);
        assert_eq!(sol::hkdf_run(&salt, &ikm, &info, okm.len() as i64), okm);
    }

    // RFC 6070 (PBKDF2-HMAC-SHA-1), without the 16777216 iteration case
    for (p, s, c, dk) in [
        (&b"password"[..], &b"salt"[..], 1, "0c60c80f961f0e71f3a9b524af6012062fe037a6"),
        (b"password", b"salt", 2, "ea6c014dc72d6f8ccd1ed92ace1d41f0d8de8957"),
        (b"password", b"salt", 4096, "4b007901b765489abead49d926f721d065a429c1"),
        (b"passwordPASSWORDpassword", b"saltSALTsaltSALTsaltSALTsaltSALTsalt", 4096, "3d2eec4fe41c849b80c8d83662c0e44a8b291a964cf2f07038"),
        (b"pass\0word", b"sa\0lt", 4096, "56fa6aa75548099dcc37d7f03425e0c3"),
    ] {
        let dk = unhex(dk);
        assert_eq!(sol::pbkdf2_sha1_run(p, s, c, dk.len() as i64), dk);
    }
    // RFC 7914 section 11 (PBKDF2-HMAC-SHA-256)
    for (p, s, c, dk) in [
        (&b"passwd"[..], &b"salt"[..], 1, "55ac046e56e3089fec1691c22544b605f94185216dde0465e68b9d57c20dacbc49ca9cccf179b645991664b39d77ef317c71b845b1e30bd509112041d3a19783"),
        (b"Password", b"NaCl", 80000, "4ddcd8f60b98be21830cee5ef22701f9641a4418d04c0414aeff08876b34ab56a1d425a1225833549adb841b51c9b3176a272bdebba1d078478f62b397f33c8d"),
    ] {
        let dk = unhex(dk);
        assert_eq!(sol::pbkdf2_sha256_run(p, s, c, dk.len() as i64), dk);
    }
}

fn hashes(rng: &mut Rng) {
    let mut lengths: Vec<usize> = (0..=200).collect();
    lengths.extend([255, 256, 257, 511, 512, 513, 1000, 4095, 4096, 4097, 65535, 65536, 65537]);
    for n in lengths {
        let data = rng.bytes(n);
        let all256 = Sha256::digest(&data).to_vec();
        let all1 = Sha1::digest(&data).to_vec();
        assert_eq!(sol::sha256_one(&data), all256, "sha256 len {n}");
        assert_eq!(sol::sha1_one(&data), all1, "sha1 len {n}");
        // every first split point for short inputs, random ones for long inputs
        let firsts: Vec<usize> =
            if n <= 200 { (0..=n).collect() } else { (0..20).map(|_| rng.below(n + 1)).chain([0, 63, 64, 65, n]).collect() };
        for a in firsts {
            let b = a + rng.below(n - a + 1);
            let want256 = pair(&Sha256::digest(&data[..a]), &all256);
            let want1 = pair(&Sha1::digest(&data[..a]), &all1);
            assert_eq!(sol::sha256_split(&data, a as i64, b as i64), want256, "sha256 len {n} split {a} {b}");
            assert_eq!(sol::sha1_split(&data, a as i64, b as i64), want1, "sha1 len {n} split {a} {b}");
        }
    }
}

// Past 512 MiB the bit length no longer fits the low 32 bits of the padding.
fn long_stream(rng: &mut Rng) {
    let piece = rng.bytes(65536);
    let times = 8193;
    let (mut h256, mut h1) = (Sha256::new(), Sha1::new());
    for _ in 0..times {
        h256.update(&piece);
        h1.update(&piece);
    }
    assert_eq!(sol::sha256_repeat(&piece, times), h256.finalize().to_vec(), "sha256 past 512 MiB");
    assert_eq!(sol::sha1_repeat(&piece, times), h1.finalize().to_vec(), "sha1 past 512 MiB");
}

fn macs(rng: &mut Rng) {
    for k in [0, 1, 19, 20, 21, 31, 32, 33, 55, 56, 63, 64, 65, 127, 128, 129, 1000] {
        for n in [0, 1, 54, 55, 56, 57, 63, 64, 65, 119, 120, 127, 128, 129, 1000] {
            let (key, data) = (rng.bytes(k), rng.bytes(n));
            let a = rng.below(n + 1) as i64;
            let t = hmac256(&key, &data);
            assert_eq!(sol::hmac_sha256_split(&key, &data, a), pair(&t, &t), "hmac-sha256 key {k} len {n} split {a}");
            let t = hmac1(&key, &data);
            assert_eq!(sol::hmac_sha1_split(&key, &data, a), pair(&t, &t), "hmac-sha1 key {k} len {n} split {a}");
        }
    }
}

fn kdfs(rng: &mut Rng) {
    for n in [0, 1, 31, 32, 33, 63, 64, 65, 8128, 8129, 8159, 8160] {
        for (s, k, i) in [(0, 0, 0), (32, 22, 10), (64, 64, 55), (65, 80, 80), (13, 1, 200)] {
            let (salt, ikm, info) = (rng.bytes(s), rng.bytes(k), rng.bytes(i));
            let mut want = vec![0u8; n];
            hkdf::Hkdf::<Sha256>::new(Some(&salt), &ikm).expand(&info, &mut want).unwrap();
            assert_eq!(sol::hkdf_run(&salt, &ikm, &info, n as i64), want, "hkdf salt {s} ikm {k} info {i} out {n}");
            // expand alone, with a pseudorandom key that may be longer than one digest
            let prk = rng.bytes(32 + s);
            hkdf::Hkdf::<Sha256>::from_prk(&prk).unwrap().expand(&info, &mut want).unwrap();
            assert_eq!(sol::hkdf_expand_run(&prk, &info, n as i64), want, "expand prk {} out {n}", prk.len());
        }
    }
    let salts: Vec<usize> = (0..=68).chain([111, 112, 123, 124, 125, 128, 200]).collect();
    for (j, &s) in salts.iter().enumerate() {
        let k = [0, 1, 20, 32, 63, 64, 65, 100][j % 8];
        let c = [1u32, 2, 3, 7][j % 4];
        let n = [0, 1, 19, 20, 21, 31, 32, 33, 40, 41, 64, 65, 100][j % 13];
        let (password, salt) = (rng.bytes(k), rng.bytes(s));
        let mut want = vec![0u8; n];
        pbkdf2::pbkdf2_hmac::<Sha256>(&password, &salt, c, &mut want);
        assert_eq!(sol::pbkdf2_sha256_run(&password, &salt, c, n as i64), want, "pbkdf2-sha256 {k} {s} {c} {n}");
        pbkdf2::pbkdf2_hmac::<Sha1>(&password, &salt, c, &mut want);
        assert_eq!(sol::pbkdf2_sha1_run(&password, &salt, c, n as i64), want, "pbkdf2-sha1 {k} {s} {c} {n}");
    }
}

fn main() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    published();
    hashes(&mut rng);
    long_stream(&mut rng);
    macs(&mut rng);
    kdfs(&mut rng);
    println!("digest: all vectors and comparisons match");
}
