//! Streaming primitives for checked Rust entries. The Pruv declarations
//! require the output slice to hold at least 32 bytes.
#![deny(unsafe_code)]

use sha2::Digest;
#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
pub use sha2::Sha256;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub use apple::Sha256;

// CommonCrypto is part of libSystem. Keep the system ABI confined to this
// adapter, including the 32-bit length of each individual update.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[allow(unsafe_code)]
mod apple {
    use sha2::digest::{consts::U32, FixedOutput, HashMarker, Output, OutputSizeUser, Update};

    // CommonCrypto/CommonDigest.h, CC_SHA256_CTX. All fields are CC_LONG (u32).
    #[repr(C)]
    #[derive(Clone)]
    pub struct Sha256 {
        count: [u32; 2],
        hash: [u32; 8],
        wbuf: [u32; 16],
    }

    unsafe extern "C" {
        fn CC_SHA256_Init(ctx: *mut Sha256) -> i32;
        fn CC_SHA256_Update(ctx: *mut Sha256, data: *const u8, len: u32) -> i32;
        fn CC_SHA256_Final(out: *mut u8, ctx: *mut Sha256) -> i32;
    }

    impl Default for Sha256 {
        fn default() -> Self {
            let mut ctx = Self {
                count: [0; 2],
                hash: [0; 8],
                wbuf: [0; 16],
            };
            // SAFETY: ctx is an exclusive, correctly aligned CC_SHA256_CTX.
            assert_eq!(unsafe { CC_SHA256_Init(&mut ctx) }, 1);
            ctx
        }
    }

    impl HashMarker for Sha256 {}
    impl OutputSizeUser for Sha256 {
        type OutputSize = U32;
    }

    impl Update for Sha256 {
        fn update(&mut self, data: &[u8]) {
            for part in data.chunks(u32::MAX as usize) {
                // SAFETY: initialized, exclusive context and a live slice of this exact length.
                assert_eq!(
                    unsafe { CC_SHA256_Update(self, part.as_ptr(), part.len() as u32) },
                    1
                );
            }
        }
    }

    impl FixedOutput for Sha256 {
        fn finalize_into(mut self, out: &mut Output<Self>) {
            // SAFETY: the digest output owns 32 writable bytes, disjoint from the consumed context.
            assert_eq!(unsafe { CC_SHA256_Final(out.as_mut_ptr(), &mut self) }, 1);
        }
    }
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
            let expected = Sha256::digest(&data);
            let mut buf = [42; 35];
            sha256_finish_into(state.clone(), &mut buf);
            assert_eq!(buf[..32], expected[..]);
            assert_eq!(&buf[32..], &[42; 3]);
            assert_eq!(sha256_finish(state), expected[..]);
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
