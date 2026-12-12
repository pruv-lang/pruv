// Stable Fx algorithm from rustc-hash 2.1.4 (Rust Project Developers, MIT/Apache-2.0).
// Deterministic per target. Use the standard map for untrusted keys.
#[allow(non_camel_case_types)]
#[derive(Default, Clone)]
pub struct pruv_FxHasher(usize);

impl ::std::hash::Hasher for pruv_FxHasher {
    #[inline]
    fn write_usize(&mut self, word: usize) {
        #[cfg(target_pointer_width = "64")]
        let factor = 0xf1357aea2e62a9c5;
        #[cfg(target_pointer_width = "32")]
        let factor = 0x93d765dd;
        self.0 = self.0.wrapping_add(word).wrapping_mul(factor);
    }
    #[inline]
    fn write_u8(&mut self, n: u8) { self.write_usize(n as usize); }
    #[inline]
    fn write_u16(&mut self, n: u16) { self.write_usize(n as usize); }
    #[inline]
    fn write_u32(&mut self, n: u32) { self.write_usize(n as usize); }
    #[inline]
    fn write_u64(&mut self, n: u64) {
        self.write_usize(n as usize);
        #[cfg(target_pointer_width = "32")]
        self.write_usize((n >> 32) as usize);
    }
    #[inline]
    fn write_u128(&mut self, n: u128) {
        self.write_u64(n as u64);
        self.write_u64((n >> 64) as u64);
    }
    #[inline]
    fn finish(&self) -> u64 {
        #[cfg(target_pointer_width = "64")]
        { self.0.rotate_left(26) as u64 }
        #[cfg(target_pointer_width = "32")]
        { (self.0.rotate_left(15) ^ self.0) as u64 }
    }
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        #[inline]
        fn mix(a: u64, b: u64) -> u64 {
            if cfg!(any(all(target_pointer_width = "64", not(any(target_arch = "sparc64", target_arch = "wasm64"))),
                        target_arch = "aarch64", target_arch = "x86_64",
                        all(target_family = "wasm", target_feature = "wide-arithmetic"))) {
                let product = (a as u128) * (b as u128);
                product as u64 ^ (product >> 64) as u64
            } else {
                (a as u32 as u64 * (b >> 32)) ^ ((a >> 32) * b as u32 as u64).rotate_right(32)
            }
        }
        use ::std::convert::TryInto;
        let word = |s: &[u8]| u64::from_le_bytes(s[..8].try_into().unwrap());
        let mut left = 0x243f6a8885a308d3u64;
        let mut right = 0x13198a2e03707344u64;
        let n = bytes.len();
        match n {
            0 => {}
            1..=3 => {
                left ^= bytes[0] as u64;
                right ^= u16::from_le_bytes([bytes[n / 2], bytes[n - 1]]) as u64;
            }
            4..=7 => {
                left ^= u32::from_le_bytes(bytes[..4].try_into().unwrap()) as u64;
                right ^= u32::from_le_bytes(bytes[n - 4..].try_into().unwrap()) as u64;
            }
            _ => {
                let mut tail = bytes;
                while tail.len() > 16 {
                    let block = mix(left ^ word(tail), 0xa4093822299f31d0 ^ word(&tail[8..]));
                    left = right;
                    right = block;
                    tail = &tail[16..];
                }
                left ^= word(&bytes[n.saturating_sub(16)..]);
                right ^= word(&bytes[n - 8..]);
            }
        }
        self.write_u64(mix(left, right) ^ n as u64);
    }
}
