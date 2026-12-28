// Published vectors, then random comparison with the RustCrypto crates at length boundaries.
mod sol;

use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use aes::cipher::{generic_array::GenericArray, BlockDecrypt, BlockEncrypt, KeyInit};
use aes::{Aes128, Aes192, Aes256};
use aes_gcm::aead::consts::{U12, U16, U60, U8};
use aes_gcm::{AeadInPlace, AesGcm};
use des::TdesEde3;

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

// What the harness returns: the status first (plaintext length + 1, 0 when rejected), then the output buffer.
fn split(r: &[u8]) -> (u64, Vec<u8>) {
    let status = u64::from_be_bytes(r[..8].try_into().unwrap());
    (status, r[8..].to_vec())
}

fn block_ref(key: &[u8], block: &[u8], dec: bool) -> Vec<u8> {
    let mut b = GenericArray::clone_from_slice(block);
    macro_rules! go {
        ($t:ty) => {{
            let c = <$t>::new_from_slice(key).unwrap();
            if dec { c.decrypt_block(&mut b) } else { c.encrypt_block(&mut b) }
        }};
    }
    match key.len() {
        16 => go!(Aes128),
        24 => go!(Aes192),
        _ => go!(Aes256),
    }
    b.to_vec()
}

fn cbc_encrypt(key: &[u8], iv: &[u8], data: &[u8]) -> Vec<u8> {
    match key.len() {
        16 => cbc::Encryptor::<Aes128>::new_from_slices(key, iv).unwrap().encrypt_padded_vec_mut::<Pkcs7>(data),
        24 => cbc::Encryptor::<Aes192>::new_from_slices(key, iv).unwrap().encrypt_padded_vec_mut::<Pkcs7>(data),
        _ => cbc::Encryptor::<Aes256>::new_from_slices(key, iv).unwrap().encrypt_padded_vec_mut::<Pkcs7>(data),
    }
}

fn cbc_decrypt(key: &[u8], iv: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    match key.len() {
        16 => cbc::Decryptor::<Aes128>::new_from_slices(key, iv).unwrap().decrypt_padded_vec_mut::<Pkcs7>(data).ok(),
        24 => cbc::Decryptor::<Aes192>::new_from_slices(key, iv).unwrap().decrypt_padded_vec_mut::<Pkcs7>(data).ok(),
        _ => cbc::Decryptor::<Aes256>::new_from_slices(key, iv).unwrap().decrypt_padded_vec_mut::<Pkcs7>(data).ok(),
    }
}

// Encrypts with the crate; returns ciphertext and a 16-byte tag.
fn gcm_encrypt(key: &[u8], nonce: &[u8], aad: &[u8], pt: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let mut buf = pt.to_vec();
    macro_rules! go {
        ($c:ty, $n:ty) => {{
            let c = <AesGcm<$c, $n>>::new_from_slice(key).unwrap();
            c.encrypt_in_place_detached(GenericArray::from_slice(nonce), aad, &mut buf).unwrap().to_vec()
        }};
    }
    let tag = match (key.len(), nonce.len()) {
        (16, 12) => go!(Aes128, U12),
        (24, 12) => go!(Aes192, U12),
        (32, 12) => go!(Aes256, U12),
        (16, 8) => go!(Aes128, U8),
        (24, 16) => go!(Aes192, U16),
        (32, 60) => go!(Aes256, U60),
        _ => panic!("no crate type for key {} nonce {}", key.len(), nonce.len()),
    };
    (buf, tag)
}

fn published() {
    // FIPS 197 appendix C
    let pt = unhex("00112233445566778899aabbccddeeff");
    for (key, ct) in [
        ("000102030405060708090a0b0c0d0e0f", "69c4e0d86a7b0430d8cdb78070b4c55a"),
        ("000102030405060708090a0b0c0d0e0f1011121314151617", "dda97ca4864cdfe06eaf70a0ec0d7191"),
        ("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f", "8ea2b7ca516745bfeafc49904b496089"),
    ] {
        assert_eq!(sol::aes_block(&unhex(key), &pt, 0), unhex(ct), "fips197 encrypt {key}");
        assert_eq!(sol::aes_block(&unhex(key), &unhex(ct), 1), pt, "fips197 decrypt {key}");
    }
    // FIPS 197 appendix B (AES-128 key expansion and one block)
    assert_eq!(
        sol::aes_block(&unhex("2b7e151628aed2a6abf7158809cf4f3c"), &unhex("3243f6a8885a308d313198a2e0370734"), 0),
        unhex("3925841d02dc09fbdc118597196a0b32")
    );

    // FIPS 81 DES example ("Now is the time for all "); with three equal keys EDE is a single DES
    let tkey = unhex("0123456789abcdef0123456789abcdef0123456789abcdef");
    assert_eq!(sol::des3_block(&tkey, &unhex("3fa40e8a984d4815")), unhex("4e6f772069732074"));
    assert_eq!(sol::des3_block(&tkey, &unhex("6a271787ab8883f9")), unhex("68652074696d6520"));
    assert_eq!(sol::des3_block(&tkey, &unhex("893d51ec4b563b53")), unhex("666f7220616c6c20"));
    // a three-key EDE vector computed by an independent bit-by-bit DES, which is itself checked against FIPS 46 (the
    // key 133457799bbcdff1 maps 0123456789abcdef to 85e813540f0ab405)
    let key3 = unhex("0123456789abcdef23456789abcdef01456789abcdef0123");
    assert_eq!(sol::des3_block(&key3, &unhex("314f8327fa7a09a8")), unhex("4e6f772069732074"));

    // GCM test cases 2 and 4 of the original submission (McGrew and Viega), and test case 5 (an 8-byte IV)
    let ok = |r: Vec<u8>, plain: &[u8]| {
        let (status, body) = split(&r);
        assert_eq!(status, plain.len() as u64 + 1);
        assert_eq!(body, plain);
    };
    ok(
        sol::aes_gcm_one(&[0; 16], &[0; 12], &[], &unhex("0388dace60b6a392f328c2b971b2fe78"), &unhex("ab6e47d42cec13bdf53a67b21257bddf")),
        &[0; 16],
    );
    let key = unhex("feffe9928665731c6d6a8f9467308308");
    let plain = unhex("d9313225f88406e5a55909c5aff5269a86a7a9531534f7da2e4c303d8a318a721c3c0c95956809532fcf0e2449a6b525b16aedf5aa0de657ba637b39");
    let aad = unhex("feedfacedeadbeeffeedfacedeadbeefabaddad2");
    let ct4 = unhex("42831ec2217774244b7221b784d0d49ce3aa212f2c02a4e035c17e2329aca12e21d514b25466931c7d8f6a5aac84aa051ba30b396a0aac973d58e091");
    ok(sol::aes_gcm_one(&key, &unhex("cafebabefacedbaddecaf888"), &aad, &ct4, &unhex("5bc94fbc3221a5db94fae95ae7121a47")), &plain);
    let ct5 = unhex("61353b4c2806934a777ff51fa22a4755699b2a714fcdc6f83766e5f97b6c742373806900e49f24b22b097544d4896b424989b5e1ebac0f07c23f4598");
    ok(sol::aes_gcm_one(&key, &unhex("cafebabefacedbad"), &aad, &ct5, &unhex("3612d2e79e3b0785561be14aaca2fccb")), &plain);
    // Wycheproof AES-GCM tcId 77: a 16-byte IV whose 32-bit block counter wraps inside the message
    ok(
        sol::aes_gcm_one(
            &unhex("00112233445566778899aabbccddeeff"),
            &unhex("f95fde4a751913202aeeee32a0b55753"),
            &[],
            &unhex("00078d109d92143fcd5df56721b884fac64ac7762cc09eea2a3c68e92a17bdb575f87bda18be564e"),
            &unhex("152a65045fe674f97627427af5be22da"),
        ),
        &[0; 40],
    );
}

fn blocks(rng: &mut Rng) {
    for len in [16, 24, 32] {
        for _ in 0..40 {
            let key = rng.bytes(len);
            let block = rng.bytes(16);
            let enc = sol::aes_block(&key, &block, 0);
            assert_eq!(enc, block_ref(&key, &block, false), "block encrypt key {len}");
            assert_eq!(sol::aes_block(&key, &enc, 1), block, "block round trip key {len}");
            assert_eq!(sol::aes_block(&key, &block, 1), block_ref(&key, &block, true), "block decrypt key {len}");
        }
    }
}

fn cbc(rng: &mut Rng) {
    let lengths = [0usize, 1, 15, 16, 17, 31, 32, 33, 47, 48, 49, 63, 64, 65, 79, 80, 127, 128, 129, 143, 144, 200, 255, 256, 257, 1000];
    for klen in [16, 24, 32] {
        for &n in &lengths {
            let key = rng.bytes(klen);
            let iv = rng.bytes(16);
            let plain = rng.bytes(n);
            let ct = cbc_encrypt(&key, &iv, &plain);
            let (status, body) = split(&sol::aes_cbc_one(&key, &iv, &ct));
            assert_eq!(status, n as u64 + 1, "cbc key {klen} len {n}");
            assert_eq!(&body[..n], &plain[..]);
            assert!(body[n..].iter().all(|&b| b == 0), "bytes after the plaintext are zero");
            // flip a bit of the last block: the crate and the port must agree on accept or reject
            for _ in 0..4 {
                let mut bad = ct.clone();
                let at = bad.len() - 1 - rng.below(16.min(bad.len()));
                bad[at] ^= 1 << rng.below(8);
                let (status, body) = split(&sol::aes_cbc_one(&key, &iv, &bad));
                match cbc_decrypt(&key, &iv, &bad) {
                    Some(p) => {
                        assert_eq!(status, p.len() as u64 + 1);
                        assert_eq!(&body[..p.len()], &p[..]);
                    }
                    None => {
                        assert_eq!(status, 0);
                        assert!(body.iter().all(|&b| b == 0), "no plaintext after bad padding");
                    }
                }
            }
        }
    }
    // random ciphertext: padding is usually bad; compare the verdict with the crate
    let mut accepted = 0;
    for _ in 0..600 {
        let klen = [16, 24, 32][rng.below(3)];
        let key = rng.bytes(klen);
        let iv = rng.bytes(16);
        let blocks = 1 + rng.below(6);
        let ct = rng.bytes(16 * blocks);
        let (status, body) = split(&sol::aes_cbc_one(&key, &iv, &ct));
        match cbc_decrypt(&key, &iv, &ct) {
            Some(p) => {
                accepted += 1;
                assert_eq!(status, p.len() as u64 + 1);
                assert_eq!(&body[..p.len()], &p[..]);
            }
            None => {
                assert_eq!(status, 0);
                assert!(body.iter().all(|&b| b == 0));
            }
        }
    }
    // a hand-made valid pad of 2..=16 (random ciphertexts almost never have one)
    for pad in 1..=16u8 {
        let key = rng.bytes(16);
        let iv = rng.bytes(16);
        let ct = cbc_encrypt(&key, &iv, &rng.bytes(16 - pad as usize));
        let (status, body) = split(&sol::aes_cbc_one(&key, &iv, &ct));
        assert_eq!(status, 16 - pad as u64 + 1);
        assert!(body[(16 - pad as usize)..].iter().all(|&b| b == 0));
    }
    assert!(accepted > 0, "no random ciphertext had a valid padding");
    // one wrong padding byte and nothing else: flip that byte in the block before the last one (or in the IV)
    for blocks in [1usize, 2] {
        for pad in 2..=16usize {
            let key = rng.bytes(16);
            let iv = rng.bytes(16);
            let ct = cbc_encrypt(&key, &iv, &rng.bytes(16 * blocks - pad));
            for j in 1..pad {
                let (mut iv, mut ct) = (iv.clone(), ct.clone());
                if blocks == 1 {
                    iv[15 - j] ^= 0x80;
                } else {
                    ct[15 - j] ^= 0x80;
                }
                let (status, body) = split(&sol::aes_cbc_one(&key, &iv, &ct));
                assert_eq!(status, 0, "wrong padding byte accepted: pad {pad}, byte {j}");
                assert!(body.iter().all(|&b| b == 0));
            }
        }
    }
    // lengths that are not a multiple of 16, and empty input, are rejected
    for n in [0usize, 1, 15, 17, 33, 100] {
        let key = rng.bytes(16);
        let iv = rng.bytes(16);
        let (status, body) = split(&sol::aes_cbc_one(&key, &iv, &rng.bytes(n)));
        assert_eq!(status, 0, "len {n}");
        assert!(body.iter().all(|&b| b == 0));
    }
}

fn gcm(rng: &mut Rng) {
    let lengths = [0usize, 1, 15, 16, 17, 31, 32, 33, 47, 48, 63, 64, 65, 66, 127, 128, 129, 191, 192, 193, 255, 256, 257, 500];
    for (klen, nlen) in [(16, 12), (24, 12), (32, 12), (16, 8), (24, 16), (32, 60)] {
        for &n in &lengths {
            let key = rng.bytes(klen);
            let nonce = rng.bytes(nlen);
            let alen = [0usize, 1, 15, 16, 17, 40][rng.below(6)];
            let aad = rng.bytes(alen);
            let plain = rng.bytes(n);
            let (ct, tag) = gcm_encrypt(&key, &nonce, &aad, &plain);
            let (status, body) = split(&sol::aes_gcm_one(&key, &nonce, &aad, &ct, &tag));
            assert_eq!(status, n as u64 + 1, "gcm key {klen} nonce {nlen} len {n}");
            assert_eq!(body, &plain[..]);
            // a truncated tag of 12 to 15 bytes is accepted when it is a prefix, and rejected with one changed bit
            for tlen in 12..16 {
                let (status, body) = split(&sol::aes_gcm_one(&key, &nonce, &aad, &ct, &tag[..tlen]));
                assert_eq!(status, n as u64 + 1);
                assert_eq!(body, &plain[..]);
                let mut short = tag[..tlen].to_vec();
                short[rng.below(tlen)] ^= 1 << rng.below(8);
                let (status, body) = split(&sol::aes_gcm_one(&key, &nonce, &aad, &ct, &short));
                assert_eq!(status, 0, "gcm accepted a changed {tlen}-byte tag, len {n}");
                assert!(body.iter().all(|&b| b == 0));
            }
            // any single changed bit of the tag, the ciphertext, the data or the nonce rejects, with no output
            let mut cases: Vec<(Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>)> = Vec::new();
            let mut t = tag.clone();
            t[rng.below(16)] ^= 1 << rng.below(8);
            cases.push((nonce.clone(), aad.clone(), ct.clone(), t));
            if !ct.is_empty() {
                let mut c = ct.clone();
                c[rng.below(ct.len())] ^= 1 << rng.below(8);
                cases.push((nonce.clone(), aad.clone(), c, tag.clone()));
            }
            if !aad.is_empty() {
                let mut a = aad.clone();
                a[rng.below(aad.len())] ^= 1 << rng.below(8);
                cases.push((nonce.clone(), a, ct.clone(), tag.clone()));
            }
            let mut nn = nonce.clone();
            nn[rng.below(nlen)] ^= 1 << rng.below(8);
            cases.push((nn, aad.clone(), ct.clone(), tag.clone()));
            for (nonce, aad, ct, tag) in cases {
                let (status, body) = split(&sol::aes_gcm_one(&key, &nonce, &aad, &ct, &tag));
                assert_eq!(status, 0, "gcm accepted a changed input, len {n}");
                assert!(body.iter().all(|&b| b == 0), "plaintext leaked after a bad tag");
            }
        }
    }
}

fn des3(rng: &mut Rng) {
    for _ in 0..60 {
        let key = rng.bytes(24);
        let block = rng.bytes(8);
        let mut b = GenericArray::clone_from_slice(&block);
        TdesEde3::new_from_slice(&key).unwrap().decrypt_block(&mut b);
        assert_eq!(sol::des3_block(&key, &block), b.to_vec(), "3des block");
    }
    let enc = |key: &[u8], iv: &[u8], data: &[u8]| {
        cbc::Encryptor::<TdesEde3>::new_from_slices(key, iv).unwrap().encrypt_padded_vec_mut::<Pkcs7>(data)
    };
    let dec = |key: &[u8], iv: &[u8], data: &[u8]| {
        cbc::Decryptor::<TdesEde3>::new_from_slices(key, iv).unwrap().decrypt_padded_vec_mut::<Pkcs7>(data).ok()
    };
    for n in [0usize, 1, 7, 8, 9, 15, 16, 17, 23, 24, 25, 63, 64, 65, 100, 255] {
        let key = rng.bytes(24);
        let iv = rng.bytes(8);
        let plain = rng.bytes(n);
        let ct = enc(&key, &iv, &plain);
        let (status, body) = split(&sol::des3_cbc_one(&key, &iv, &ct));
        assert_eq!(status, n as u64 + 1, "3des cbc len {n}");
        assert_eq!(&body[..n], &plain[..]);
        assert!(body[n..].iter().all(|&b| b == 0));
        for _ in 0..4 {
            let mut bad = ct.clone();
            let at = bad.len() - 1 - rng.below(8.min(bad.len()));
            bad[at] ^= 1 << rng.below(8);
            let (status, body) = split(&sol::des3_cbc_one(&key, &iv, &bad));
            match dec(&key, &iv, &bad) {
                Some(p) => {
                    assert_eq!(status, p.len() as u64 + 1);
                    assert_eq!(&body[..p.len()], &p[..]);
                }
                None => {
                    assert_eq!(status, 0);
                    assert!(body.iter().all(|&b| b == 0));
                }
            }
        }
    }
    for pad in 1..=8u8 {
        let key = rng.bytes(24);
        let iv = rng.bytes(8);
        let ct = enc(&key, &iv, &rng.bytes(8 - pad as usize));
        let (status, body) = split(&sol::des3_cbc_one(&key, &iv, &ct));
        assert_eq!(status, 8 - pad as u64 + 1);
        assert!(body[(8 - pad as usize)..].iter().all(|&b| b == 0));
    }
    for blocks in [1usize, 2] {
        for pad in 2..=8usize {
            let key = rng.bytes(24);
            let iv = rng.bytes(8);
            let ct = enc(&key, &iv, &rng.bytes(8 * blocks - pad));
            for j in 1..pad {
                let (mut iv, mut ct) = (iv.clone(), ct.clone());
                if blocks == 1 {
                    iv[7 - j] ^= 0x80;
                } else {
                    ct[7 - j] ^= 0x80;
                }
                let (status, body) = split(&sol::des3_cbc_one(&key, &iv, &ct));
                assert_eq!(status, 0, "3des wrong padding byte accepted: pad {pad}, byte {j}");
                assert!(body.iter().all(|&b| b == 0));
            }
        }
    }
    let mut accepted = 0;
    for _ in 0..600 {
        let key = rng.bytes(24);
        let iv = rng.bytes(8);
        let blocks = 1 + rng.below(6);
        let ct = rng.bytes(8 * blocks);
        let (status, body) = split(&sol::des3_cbc_one(&key, &iv, &ct));
        match dec(&key, &iv, &ct) {
            Some(p) => {
                accepted += 1;
                assert_eq!(status, p.len() as u64 + 1);
                assert_eq!(&body[..p.len()], &p[..]);
            }
            None => {
                assert_eq!(status, 0);
                assert!(body.iter().all(|&b| b == 0));
            }
        }
    }
    assert!(accepted > 0, "no random 3des ciphertext had a valid padding");
    for n in [0usize, 1, 7, 9, 15, 100] {
        let (status, body) = split(&sol::des3_cbc_one(&rng.bytes(24), &rng.bytes(8), &rng.bytes(n)));
        assert_eq!(status, 0, "len {n}");
        assert!(body.iter().all(|&b| b == 0));
    }
}

fn main() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    published();
    blocks(&mut rng);
    cbc(&mut rng);
    gcm(&mut rng);
    des3(&mut rng);
    println!("cipher: all vectors and comparisons match");
}
