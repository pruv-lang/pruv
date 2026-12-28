# digest

SHA-1, SHA-256, SHA-384, SHA-512, HMAC, HKDF-SHA-256 and PBKDF2, written in Pruv. Add `mod digest;` to the root and pass
`--lib pkgs/digest`. SHA-1 is broken for collisions and is here for protocols that still require it.

The language also has a one-shot `sha256` built-in, and [bridge/crypto](../../bridge/crypto/src/lib.rs) offers streaming
digests with hardware instructions; both are for the Rust back end only. This package is written in Pruv and builds on
both back ends.

## Functions

| Function | Result |
| --- | --- |
| `sha256_digest(data)`, `sha1_digest(data)` | `[u8; 32]`, `[u8; 20]` |
| `sha256_new()`, `sha256_update(inout h, data)`, `sha256_finish(h)` | the same, over a stream |
| `hmac_sha256(key, data)`, `hmac_sha1(key, data)` | the tag |
| `hmac_sha256_new(key)`, `hmac_sha256_update(inout m, data)`, `hmac_sha256_finish(m)` | the same, over a stream |
| `sha384_digest(data)`, `sha512_digest(data)`, and the `sha384_*` / `sha512_*` stream forms | `[u8; 48]`, `[u8; 64]` |
| `hmac_sha384(key, data)`, `hmac_sha512(key, data)`, and the `hmac_sha384_*` / `hmac_sha512_*` stream forms | the tag |
| `hkdf_sha256(salt, ikm, info, inout out)` | fills `out`; `len(out) <= 8160` |
| `hkdf_sha256_extract(salt, ikm)`, `hkdf_sha256_expand(prk, info, inout out)` | the two steps; `len(prk) >= 32` |
| `pbkdf2_hmac_sha256(password, salt, iterations, inout out)`, `pbkdf2_hmac_sha1` | fills `out`; `iterations >= 1` |
| `pbkdf2_hmac_sha384(..)`, `pbkdf2_hmac_sha512(..)` | the same; `len(out)` at most 206158430160 and 274877906880 |

`sha1_*` and `hmac_sha1_*` have the same stream forms. `finish` does not change its argument, so a stream can be read
and continued. The fields of `Sha1`, `Sha256`, `Sha384`, `Sha512` and the `Hmac*` types are not part of the interface.

## Proved

- No input length and no split of a stream makes the code index out of bounds, overflow or panic. Stream lengths are
  counted modulo 2^61 bytes; SHA-1, SHA-256, SHA-384 and SHA-512 are defined for messages under that length (for SHA-384 and SHA-512 the standard allows 2^125 bytes, so they are wrong, not unsafe, past 2^61).
- Digest and tag lengths are fixed by their types. HKDF and PBKDF2 write inside `out`, and their length and iteration
  limits are `requires` of the caller.
- `update` states the new length and which bytes wait in the buffer.

## Tested only

No promise states what the digest, tag or derived key *is*: that the output is SHA-1, SHA-2, HMAC, HKDF or PBKDF2,
and that where a stream is split does not change it, is checked by `tests/digest/` (published vectors and comparison with
the RustCrypto crates at length boundaries and split points, on both back ends).

## Not provided

The code does not branch on or index with a secret, but nothing keeps the compiler from changing that: there is no
constant-time barrier, no secret type and no zeroizing of keys. Compare a tag against an expected value with
`bytes_equal_ct` of [pkgs/ct](../ct/README.md) (Rust back end only). The hashes use no hardware instructions.
