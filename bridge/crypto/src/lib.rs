//! Streaming primitives and the constant-time compare for checked Rust entries. The Pruv declarations
//! require the output slice to hold the digest (32 bytes for SHA-256, 20 for SHA-1).
#![deny(unsafe_code)]

use sha2::Digest;
#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
pub use sha2::Sha256;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub use apple::{Sha1, Sha256};

// CommonCrypto is part of libSystem. Keep the system ABI confined to this
// adapter, including the 32-bit length of each individual update. The SDK
// marks CC_SHA1_* deprecated as a security notice; the symbols stay exported
// and suit Git object ids, which need SHA-1 itself.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[allow(unsafe_code)]
mod apple {
    use sha2::digest::{
        consts::{U20, U32},
        FixedOutput, HashMarker, Output, OutputSizeUser, Update,
    };

    // CommonCrypto/CommonDigest.h, CC_SHA256_CTX. All fields are CC_LONG (u32).
    #[repr(C)]
    #[derive(Clone, Default)]
    pub struct Sha256Ctx {
        count: [u32; 2],
        hash: [u32; 8],
        wbuf: [u32; 16],
    }

    // CommonCrypto/CommonDigest.h, CC_SHA1_CTX: h0..h4, Nl, Nh, data[16] (CC_LONG) and int num.
    // The header says 92 bytes, but macOS 26.7 writes through byte 96 (measured on the
    // GitHub macos-26-arm64 runner), so the trailing reserve keeps those writes inside
    // the context instead of the caller's stack.
    #[repr(C)]
    #[derive(Clone, Default)]
    pub struct Sha1Ctx {
        h: [u32; 5],
        nl: u32,
        nh: u32,
        data: [u32; 16],
        num: i32,
        reserved: [u32; 9],
    }

    unsafe extern "C" {
        fn CC_SHA256_Init(ctx: *mut Sha256Ctx) -> i32;
        fn CC_SHA256_Update(ctx: *mut Sha256Ctx, data: *const u8, len: u32) -> i32;
        fn CC_SHA256_Final(out: *mut u8, ctx: *mut Sha256Ctx) -> i32;
        fn CC_SHA1_Init(ctx: *mut Sha1Ctx) -> i32;
        fn CC_SHA1_Update(ctx: *mut Sha1Ctx, data: *const u8, len: u32) -> i32;
        fn CC_SHA1_Final(out: *mut u8, ctx: *mut Sha1Ctx) -> i32;
    }

    // One adapter shape for every CommonCrypto digest: init on creation,
    // updates of at most u32::MAX bytes, and a final into the fixed output.
    macro_rules! digest {
        ($name:ident, $ctx:ty, $size:ty, $init:ident, $update:ident, $final:ident) => {
            #[derive(Clone)]
            pub struct $name($ctx);

            impl Default for $name {
                fn default() -> Self {
                    let mut ctx = <$ctx>::default();
                    // SAFETY: ctx is an exclusive, correctly aligned context of this digest.
                    assert_eq!(unsafe { $init(&mut ctx) }, 1);
                    Self(ctx)
                }
            }

            impl HashMarker for $name {}
            impl OutputSizeUser for $name {
                type OutputSize = $size;
            }

            impl Update for $name {
                fn update(&mut self, data: &[u8]) {
                    for part in data.chunks(u32::MAX as usize) {
                        // SAFETY: initialized, exclusive context and a live slice of this exact length.
                        assert_eq!(
                            unsafe { $update(&mut self.0, part.as_ptr(), part.len() as u32) },
                            1
                        );
                    }
                }
            }

            impl FixedOutput for $name {
                fn finalize_into(mut self, out: &mut Output<Self>) {
                    // SAFETY: the output owns exactly the digest size in writable bytes,
                    // disjoint from the consumed context.
                    assert_eq!(unsafe { $final(out.as_mut_ptr(), &mut self.0) }, 1);
                }
            }
        };
    }

    digest!(
        Sha256,
        Sha256Ctx,
        U32,
        CC_SHA256_Init,
        CC_SHA256_Update,
        CC_SHA256_Final
    );
    digest!(
        Sha1,
        Sha1Ctx,
        U20,
        CC_SHA1_Init,
        CC_SHA1_Update,
        CC_SHA1_Final
    );
}

#[inline]
pub fn sha256_begin() -> Sha256 {
    Sha256::new()
}

#[inline]
pub fn sha256_update(state: &mut Sha256, bytes: &[u8]) {
    state.update(bytes);
}

#[inline]
pub fn sha256_finish(state: Sha256) -> Vec<u8> {
    state.finalize().to_vec()
}

#[inline]
pub fn sha256_finish_into(state: Sha256, out: &mut [u8]) {
    out[..32].copy_from_slice(&state.finalize());
}

/// In-memory change print (16 bytes). With cfg(pruv_xxh3) and the xxhash-rust
/// dependency it is XXH3-128 under a 192-byte secret drawn once per process,
/// so prints never leave the process and inputs cannot target a collision.
/// Without it, the first 16 bytes of SHA-256.
#[allow(unexpected_cfgs)]
pub fn print128(bytes: &[u8]) -> Vec<u8> {
    #[cfg(pruv_xxh3)]
    {
        use std::hash::BuildHasher;
        static SECRET: std::sync::OnceLock<[u8; 192]> = std::sync::OnceLock::new();
        let secret = SECRET.get_or_init(|| {
            let keys = std::collections::hash_map::RandomState::new();
            let mut out = [0u8; 192];
            for (i, chunk) in out.chunks_exact_mut(8).enumerate() {
                chunk.copy_from_slice(&keys.hash_one(i as u64).to_le_bytes());
            }
            out
        });
        xxhash_rust::xxh3::xxh3_128_with_secret(bytes, secret).to_le_bytes().to_vec()
    }
    #[cfg(not(pruv_xxh3))]
    {
        let mut state = Sha256::new();
        state.update(bytes);
        state.finalize()[..16].to_vec()
    }
}

/// SHA-1 for Git object ids (no collision detection). macOS aarch64 uses
/// CommonCrypto; elsewhere x86_64 dispatches to SHA-NI at run time and
/// aarch64 uses the ARMv8 SHA1 instructions.
#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
pub use sha1::Sha1;

#[inline]
pub fn sha1_begin() -> Sha1 {
    Sha1::new()
}

#[inline]
pub fn sha1_update(state: &mut Sha1, bytes: &[u8]) {
    state.update(bytes);
}

#[inline]
pub fn sha1_finish(state: Sha1) -> Vec<u8> {
    state.finalize().to_vec()
}

#[inline]
pub fn sha1_finish_into(state: Sha1, out: &mut [u8]) {
    out[..20].copy_from_slice(&state.finalize());
}

pub use ed25519_dalek::StreamVerifier as Ed25519;
use ed25519_dalek::{Signature, VerifyingKey};

/// RFC 8410 DER has a single encoding for this algorithm: absent
/// parameters and a BIT STRING with zero unused bits and 32 key bytes.
pub fn ed25519_begin(spki: &[u8], signature: &[u8], err: &mut i64) -> Option<Ed25519> {
    const HEADER: &[u8] = &[0x30, 42, 0x30, 5, 6, 3, 0x2b, 0x65, 0x70, 3, 33, 0];
    *err = 1;
    let bytes = spki.strip_prefix(HEADER)?.try_into().ok()?;
    let key = VerifyingKey::from_bytes(bytes).ok()?;
    *err = 2;
    let sig = Signature::from_slice(signature).ok()?;
    let state = key.verify_stream(&sig).ok()?;
    *err = 0;
    Some(state)
}

pub fn ed25519_update(state: &mut Ed25519, chunk: &[u8]) {
    state.update(chunk);
}

pub fn ed25519_finish(state: Ed25519) -> bool {
    state.finalize_and_verify().is_ok()
}

/// What a contract means by "`signature` by `spki` over `data`": the streaming verifier above, fed once.
pub fn ed25519_valid(spki: &[u8], signature: &[u8], data: &[u8]) -> bool {
    let mut err = 0;
    ed25519_begin(spki, signature, &mut err).is_some_and(|mut state| {
        ed25519_update(&mut state, data);
        ed25519_finish(state)
    })
}

/// What a contract means by "`digest` is the SHA-256 of `data`".
pub fn sha256_is(data: &[u8], digest: &[u8]) -> bool {
    let mut state = sha256_begin();
    sha256_update(&mut state, data);
    sha256_finish(state) == digest
}

/// True when `a` and `b` have the same length and the same bytes. Bytes of equal
/// length are all compared, with no early exit at the first difference, so the
/// time does not depend on where they differ. Different lengths give false at
/// once: lengths are not secret. `subtle` stands in until the language has an
/// optimization barrier.
#[inline]
pub fn bytes_equal_ct(a: &[u8], b: &[u8]) -> bool {
    use subtle::ConstantTimeEq;
    a.ct_eq(b).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_and_write_prefix() {
        for len in [0, 1, 55, 56, 63, 64, 65, 4097] {
            let data = vec![17; len];
            let mut state = sha256_begin();
            for chunk in data.chunks(17) {
                sha256_update(&mut state, chunk);
            }
            // RustCrypto as an independent reference for the CommonCrypto adapter.
            let expected = sha2::Sha256::digest(&data);
            let mut buf = [42; 35];
            sha256_finish_into(state.clone(), &mut buf);
            assert_eq!(buf[..32], expected[..]);
            assert_eq!(&buf[32..], &[42; 3]);
            assert_eq!(sha256_finish(state), expected[..]);
        }
    }

    #[test]
    fn constant_time_compare() {
        assert!(bytes_equal_ct(b"", b""));
        assert!(bytes_equal_ct(b"tag-bytes", b"tag-bytes"));
        assert!(!bytes_equal_ct(b"tag-bytes", b"Tag-bytes"));
        assert!(!bytes_equal_ct(b"tag-bytes", b"tag-byteS"));
        assert!(!bytes_equal_ct(b"tag-bytes", b"tag-byte"));
        assert!(!bytes_equal_ct(b"", b"\0"));
    }

    // No early exit: a difference in the first byte takes about as long as no difference. A compare that stops
    // there takes almost no time, so the factor of two leaves room for a noisy machine.
    #[test]
    fn constant_time_compare_does_not_stop_early() {
        use std::hint::black_box;
        let a = vec![7u8; 1 << 20];
        let same = a.clone();
        let mut first = a.clone();
        first[0] ^= 1;
        let quickest = |b: &[u8]| {
            (0..7)
                .map(|_| {
                    let start = std::time::Instant::now();
                    black_box(bytes_equal_ct(black_box(&a), black_box(b)));
                    start.elapsed()
                })
                .min()
                .unwrap()
        };
        let (equal, differs) = (quickest(&same), quickest(&first));
        assert!(
            differs * 2 > equal,
            "equal {equal:?}, first byte differs {differs:?}"
        );
    }

    // Contracts relate a streaming verifier to the one-shot functions: every split must agree.
    #[test]
    fn one_shot_matches_streaming() {
        use ed25519_dalek::{Signer, SigningKey};
        let signer = SigningKey::from_bytes(&[7; 32]);
        let mut spki = vec![0x30, 42, 0x30, 5, 6, 3, 0x2b, 0x65, 0x70, 3, 33, 0];
        spki.extend_from_slice(signer.verifying_key().as_bytes());
        for len in [0, 1, 64, 129, 4097] {
            let data = vec![17; len];
            let sig = signer.sign(&data).to_bytes();
            let digest = sha2::Sha256::digest(&data);
            let mut other = data.clone();
            other.push(0);
            for split in [1, 17, 8192] {
                let mut err = -1;
                let mut verifier = ed25519_begin(&spki, &sig, &mut err).unwrap();
                let mut hash = sha256_begin();
                for chunk in data.chunks(split) {
                    ed25519_update(&mut verifier, chunk);
                    sha256_update(&mut hash, chunk);
                }
                assert!(ed25519_finish(verifier));
                assert_eq!(sha256_finish(hash), digest[..]);
            }
            assert!(ed25519_valid(&spki, &sig, &data));
            assert!(!ed25519_valid(&spki, &sig, &other));
            assert!(!ed25519_valid(&spki, &sig[..63], &data));
            assert!(sha256_is(&data, &digest));
            assert!(!sha256_is(&other, &digest));
            assert!(!sha256_is(&data, &digest[..31]));
        }
    }

    #[test]
    fn begin_errors() {
        let mut spki = vec![0x30, 42, 0x30, 5, 6, 3, 0x2b, 0x65, 0x70, 3, 33, 0, 1];
        spki.resize(44, 0);
        let mut err = -1;
        assert!(ed25519_begin(&spki, &[0; 63], &mut err).is_none());
        assert_eq!(err, 2);
        assert!(ed25519_begin(&spki, &[255; 64], &mut err).is_none());
        assert_eq!(err, 2);
        assert!(ed25519_begin(&spki, &[0; 64], &mut err).is_some());
        assert_eq!(err, 0);
        spki.push(0);
        assert!(ed25519_begin(&spki, &[0; 64], &mut err).is_none());
        assert_eq!(err, 1);
    }
}
