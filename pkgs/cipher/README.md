# cipher

Decryption of data that other software encrypted, written in Pruv: AES-128/192/256 (single blocks, CBC with PKCS#7
padding, GCM with additional data) and 3DES (EDE, three keys) in CBC with PKCS#5 padding. Add `mod cipher;` to the root
and pass `--lib pkgs/cipher`. It is the decrypt side only, for reading formats that already exist; there is no
encryption API for callers (`aes_encrypt_block` is public because GCM and the tests need it), and no ChaCha20.

## Functions

| Function | Result |
| --- | --- |
| `aes_new(key)` | the expanded key; `len(key)` is 16, 24 or 32 |
| `aes_encrypt_block(aes, block, inout out)`, `aes_decrypt_block(..)` | one 16-byte block |
| `aes_cbc_decrypt(aes, iv, data, inout out)` | plaintext length, or -1; `len(iv) == 16`, `len(out) == len(data)` |
| `aes_gcm_decrypt(aes, nonce, aad, data, tag, inout out)` | `true` when the tag matches; `len(tag)` 12 to 16, any non-empty nonce |
| `des3_new(key)`, `des3_decrypt_block(d, b)`, `des3_cbc_decrypt(d, iv, data, inout out)` | `len(key) == 24`, `len(iv) == 8`; the result as for AES-CBC |

On a bad tag, bad padding or a length that is no multiple of the block size, `out` is all zeros: no plaintext leaves
a failed check. After a good CBC decrypt the bytes after the plaintext are zero. GCM checks the tag over the whole
ciphertext before it writes any plaintext. The fields of `Aes` and `Des3` are not part of the interface.

## Proved

- No input length makes the code index out of bounds, overflow or panic. Length limits are `requires` of the caller
  (`data` up to 2^36 - 32 bytes for GCM, up to 2^40 bytes otherwise).
- The result of a CBC decrypt is -1 or a length below `len(data)`, at most one block shorter than it, and -1 for
  empty data or a length that is not a multiple of the block.
- When a CBC decrypt returns -1 or `aes_gcm_decrypt` returns false, `out` is all zeros.
- The tag comparison returns true only when every byte of the given tag equals the computed one.

## Tested only

That the output is AES, GCM or 3DES, that the padding and tag verdicts are the standard ones, and that the key schedules
are right, is checked by `tests/cipher/` (FIPS 197 and FIPS 81 vectors, the GCM test cases of the original submission, and
comparison with the RustCrypto crates at length boundaries, with changed bits and with random ciphertext, on both back
ends). Wycheproof AES-GCM, AES-CBC-PKCS5 and HMAC-SHA-384/512 vectors pass too; they are run by hand, not in CI.

## How it is built

Nothing indexes a table with a secret and nothing branches on one, except the final accept or reject and, after an
accepted padding, the plaintext length that the result shows.

- AES is bitsliced: four blocks are held in eight 64-bit words and the S-box is the 113-gate circuit of Boyar and Peralta.
  ShiftRows and MixColumns are shifts and masks, so there is no table and no lookup. The inverse S-box is the same circuit
  between two linear maps. Its speed has not been compared with table-driven
  AES.
- GHASH multiplies bit by bit with masks, no 4-bit tables (a table index would be a secret).
- DES permutations loop over public tables; the S-boxes are 64-bit constants read by shifting with the six input bits.
- Padding and the tag are compared by OR-ing the differences of every byte, with no early exit.

## Not provided

The language has no constant-time barrier, no secret type and no zeroizing of keys or plaintext buffers, so nothing
stops a compiler from turning a mask into a branch or leaving a key in memory. The code is written so that its source
has no secret-dependent branch or index; the machine code is not checked.
