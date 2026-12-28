// Published vectors, then random comparison with the RustCrypto crates at length boundaries and split points.
mod sol;

use hmac::{Hmac, Mac};
use sha1::{Digest, Sha1};
use sha2::{Sha256, Sha384, Sha512};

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

fn hmac_with<D>(key: &[u8], data: &[u8]) -> Vec<u8>
where
    D: hmac::digest::core_api::CoreProxy,
    D::Core: hmac::digest::core_api::BufferKindUser<BufferKind = hmac::digest::block_buffer::Eager>
        + hmac::digest::core_api::FixedOutputCore
        + hmac::digest::HashMarker
        + Default
        + Clone,
    <D::Core as hmac::digest::core_api::BlockSizeUser>::BlockSize: hmac::digest::generic_array::typenum::IsLess<hmac::digest::generic_array::typenum::U256>,
    hmac::digest::generic_array::typenum::Le<<D::Core as hmac::digest::core_api::BlockSizeUser>::BlockSize, hmac::digest::generic_array::typenum::U256>: hmac::digest::generic_array::typenum::NonZero,
{
    let mut m = Hmac::<D>::new_from_slice(key).unwrap();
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

    // FIPS 180-4 / NIST examples for SHA-384 and SHA-512
    let l896: &[u8] = b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu";
    for (data, d384, d512) in [
        (&b""[..], "38b060a751ac96384cd9327eb1b1e36a21fdb71114be07434c0cc7bf63f6e1da274edebfe76f65fbd51ad2f14898b95b",
         "cf83e1357eefb8bdf1542850d66d8007d620e4050b5715dc83f4a921d36ce9ce47d0d13c5d85f2b0ff8318d2877eec2f63b931bd47417a81a538327af927da3e"),
        (&b"abc"[..], "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7",
         "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"),
        (l896, "09330c33f71147e83d192fc782cd1b4753111b173b3b05d22fa08086e3b0f712fcc7c71a557e2db966c3e9fa91746039",
         "8e959b75dae313da8cf4f72814fc143f8f7779c6eb9f7fa17299aeadb6889018501d289e4900f7e4331b99dec4b5433ac7d329eeb6dd26545e96e55b874be909"),
        (&million[..], "9d0e1809716474cb086e834e310a4a1ced149e9c00f248527972cec5704c2a5b07b8b3dc38ecc4ebae97ddd87f3d8985",
         "e718483d0ce769644e2e42c7bc15b4638e1f98b13b2044285632a803afa973ebde0ff244877ea60a4cb0432ce577c31beb009c5c2c49aa2e4eadb217ad8cc09b"),
    ] {
        assert_eq!(sol::sha384_one(data), unhex(d384), "sha384 len {}", data.len());
        assert_eq!(sol::sha512_one(data), unhex(d512), "sha512 len {}", data.len());
    }
    // RFC 4231 (HMAC-SHA-384 and HMAC-SHA-512) cases 1, 2 and 6
    for (key, data, t384, t512) in [
        (&[0x0bu8; 20][..], &b"Hi There"[..],
         "afd03944d84895626b0825f4ab46907f15f9dadbe4101ec682aa034c7cebc59cfaea9ea9076ede7f4af152e8b2fa9cb6",
         "87aa7cdea5ef619d4ff0b4241a1d6cb02379f4e2ce4ec2787ad0b30545e17cdedaa833b7d6b8a702038b274eaea3f4e4be9d914eeb61f1702e696c203a126854"),
        (b"Jefe", b"what do ya want for nothing?",
         "af45d2e376484031617f78d2b58a6b1b9c7ef464f5a01b47e42ec3736322445e8e2240ca5e69e2c78b3239ecfab21649",
         "164b7a7bfcf819e2e395fbe73b56e0a387bd64222e831fd610270cd7ea2505549758bf75c05a994a6d034f65f8f0e6fdcaeab1a34d4a6b4b636e070a38bce737"),
        (&[0xaa; 131], b"Test Using Larger Than Block-Size Key - Hash Key First",
         "4ece084485813e9088d2c63a041bc5b44f9ef1012a2b588f3cd11f05033ac4c60c2ef6ab4030fe8296248df163f44952",
         "80b24263c7c1a3ebb71493c1dd7be8b49b46d1f41b4aeec1121b013783f8f3526b56d037e05f2598bd0fd2215d6a1e5295e64f73f63f0aec8b915a985d786598"),
    ] {
        assert_eq!(sol::hmac_sha384_split(key, data, 0), pair(&unhex(t384), &unhex(t384)), "hmac-sha384 {t384}");
        assert_eq!(sol::hmac_sha512_split(key, data, 0), pair(&unhex(t512), &unhex(t512)), "hmac-sha512 {t512}");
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
    lengths.extend([127, 128, 129, 239, 240, 241, 255, 256, 257, 511, 512, 513, 1000, 4095, 4096, 4097, 65535, 65536, 65537]);
    for n in lengths {
        let data = rng.bytes(n);
        let all256 = Sha256::digest(&data).to_vec();
        let all1 = Sha1::digest(&data).to_vec();
        let all384 = Sha384::digest(&data).to_vec();
        let all512 = Sha512::digest(&data).to_vec();
        assert_eq!(sol::sha256_one(&data), all256, "sha256 len {n}");
        assert_eq!(sol::sha1_one(&data), all1, "sha1 len {n}");
        assert_eq!(sol::sha384_one(&data), all384, "sha384 len {n}");
        assert_eq!(sol::sha512_one(&data), all512, "sha512 len {n}");
        // every first split point for short inputs, random ones for long inputs
        let firsts: Vec<usize> =
            if n <= 200 { (0..=n).collect() } else { (0..20).map(|_| rng.below(n + 1)).chain([0, 63, 64, 65, 127, 128, 129, n]).collect() };
        for a in firsts {
            let b = a + rng.below(n - a + 1);
            let want256 = pair(&Sha256::digest(&data[..a]), &all256);
            let want1 = pair(&Sha1::digest(&data[..a]), &all1);
            assert_eq!(sol::sha256_split(&data, a as i64, b as i64), want256, "sha256 len {n} split {a} {b}");
            assert_eq!(sol::sha1_split(&data, a as i64, b as i64), want1, "sha1 len {n} split {a} {b}");
            let want384 = pair(&Sha384::digest(&data[..a]), &all384);
            let want512 = pair(&Sha512::digest(&data[..a]), &all512);
            assert_eq!(sol::sha384_split(&data, a as i64, b as i64), want384, "sha384 len {n} split {a} {b}");
            assert_eq!(sol::sha512_split(&data, a as i64, b as i64), want512, "sha512 len {n} split {a} {b}");
        }
    }
}

// Past 512 MiB the bit length no longer fits the low 32 bits of the padding.
fn long_stream(rng: &mut Rng) {
    let piece = rng.bytes(65536);
    let times = 8193;
    let (mut h256, mut h1, mut h384, mut h512) = (Sha256::new(), Sha1::new(), Sha384::new(), Sha512::new());
    for _ in 0..times {
        h256.update(&piece);
        h1.update(&piece);
        h384.update(&piece);
        h512.update(&piece);
    }
    assert_eq!(sol::sha384_repeat(&piece, times), h384.finalize().to_vec(), "sha384 past 512 MiB");
    assert_eq!(sol::sha512_repeat(&piece, times), h512.finalize().to_vec(), "sha512 past 512 MiB");
    assert_eq!(sol::sha256_repeat(&piece, times), h256.finalize().to_vec(), "sha256 past 512 MiB");
    assert_eq!(sol::sha1_repeat(&piece, times), h1.finalize().to_vec(), "sha1 past 512 MiB");
}

fn macs(rng: &mut Rng) {
    for k in [0, 1, 19, 20, 21, 31, 32, 33, 47, 48, 49, 55, 56, 63, 64, 65, 127, 128, 129, 1000] {
        for n in [0, 1, 54, 55, 56, 57, 63, 64, 65, 111, 112, 113, 119, 120, 127, 128, 129, 1000] {
            let (key, data) = (rng.bytes(k), rng.bytes(n));
            let a = rng.below(n + 1) as i64;
            let t = hmac256(&key, &data);
            assert_eq!(sol::hmac_sha256_split(&key, &data, a), pair(&t, &t), "hmac-sha256 key {k} len {n} split {a}");
            let t = hmac1(&key, &data);
            assert_eq!(sol::hmac_sha1_split(&key, &data, a), pair(&t, &t), "hmac-sha1 key {k} len {n} split {a}");
            let t = hmac_with::<Sha384>(&key, &data);
            assert_eq!(sol::hmac_sha384_split(&key, &data, a), pair(&t, &t), "hmac-sha384 key {k} len {n} split {a}");
            let t = hmac_with::<Sha512>(&key, &data);
            assert_eq!(sol::hmac_sha512_split(&key, &data, a), pair(&t, &t), "hmac-sha512 key {k} len {n} split {a}");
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
        for n in [n, 47, 48, 49, 63, 64, 65, 128, 129] {
            let mut want = vec![0u8; n];
            pbkdf2::pbkdf2_hmac::<Sha384>(&password, &salt, c, &mut want);
            assert_eq!(sol::pbkdf2_sha384_run(&password, &salt, c, n as i64), want, "pbkdf2-sha384 {k} {s} {c} {n}");
            pbkdf2::pbkdf2_hmac::<Sha512>(&password, &salt, c, &mut want);
            assert_eq!(sol::pbkdf2_sha512_run(&password, &salt, c, n as i64), want, "pbkdf2-sha512 {k} {s} {c} {n}");
        }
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
