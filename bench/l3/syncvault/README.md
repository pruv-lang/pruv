# Sync vault decisions (LMAP-NG)

Pure decisions from Lair commit `417befa1`. The Node oracle checks each selected source line against its SHA-256 before evaluating the excerpts. The local, ignored `.lair-copy` contains the two original source files. On another machine, pass a directory with the same `src/backend/` and `src/shared/` paths.

| Entry | Pinned source (under `src/`) | Result |
|---|---|---|
| `kdf_verdict` | `backend/sync-crypto.ts` 25–34 and `shared/sync-contract.ts` 10 | 0 for accepted, −3 for params. N must be an integer power of two from 2¹⁵ through 2¹⁸, with r = 8, p = 1 and 16–256 UTF-16 salt units. |
| `scrypt_maxmem` | `backend/sync-crypto.ts` 41–42 and `shared/sync-contract.ts` 10 | Clamp 256 × N × r between 256 MiB and 576 MiB. The cap is reachable only in synthetic rows within the entry's arithmetic range. |
| `vault_aad` | `backend/sync-crypto.ts` 77 | `lair-sync-vault\|<id>` |
| `file_aad` | `backend/sync-crypto.ts` 10, 122 | `lair-sync\|<vault>\|<kind>\|<file>` |
| `item_name_text` | `backend/sync-crypto.ts` 119 | `<kind>:<id>`, the input to the host HMAC. |
| `file_layout` | `backend/sync-crypto.ts` 21–22, 134–146 and `shared/sync-contract.ts` 17 | Body byte length on success. Short lengths and authentication failures give −2; gunzip failures give −4 after the length and authentication gates. |
| `reason_code` | `backend/sync-crypto.ts` 17–19 | Passphrase −1, format −2, params −3, size −4. Unknown text maps to 0 at the bench boundary. |

A nonnegative layout result `body` means nonce [0, 12), body [12, 12 + body), and tag [12 + body, bytes). A 28-byte input can have a zero-length body. The judge checks the offsets and call order through host stubs and simulates gunzip outcomes around the default 64 MiB and explicit output limits. It still executes the pinned TypeScript catch and mapping logic. The pinned error class's parameter property is desugared after hash verification for Node's strip-only TypeScript API.

## Unit choice and contracts

The host derives strict JS number and string facts and passes `salt.length` in UTF-16 units. KD coverage includes ASCII, multibyte BMP text, and astral characters at 15/16/17 and 255/256/257 units. A 128-emoji salt has 256 units and 512 UTF-8 bytes. The accepted N interval is within the positive range up to 2³⁰ where the signed JS 32-bit power-of-two test agrees with the i64 test. Larger N fails the range check first.

All seven entries have verified postconditions. The builders specify exact byte lengths, including the fixed bytes that survive empty input. The judge compares all output bytes, including delimiters and the order of distinct, long, multibyte fields. Builder preconditions bound total output at the append primitive's 2⁴⁰-byte limit. The scalar contracts pin all verdicts and clamp boundaries.

## Run

Use Node with `node:module.stripTypeScriptTypes`, Python 3, the Rust Pruv compiler, Rust, and Clang for the LLVM lane. Set `PRUVC_RS` to select a compiler if the default location does not apply.

```sh
python3 bench/l3/syncvault/run.py --lair-copy bench/l3/syncvault/.lair-copy
```

The default seed 2026 produces 695 deterministic and 6,000 randomized rows. Counts by entry are KDF 2,255, maxmem 2,024, vault AAD 70, file AAD 146, item text 76, layout 2,115, and reason 9. The deterministic set covers each verdict, numeric and UTF-16 boundaries, a KDF rejection mix, the file length/host event matrix, and a 384-row interleaved trace. All 6,695 rows matched on hand and Pruv with rs/rust and rs/llvm on the home PC (Linux). The rs/rust wire cases killed all six runtime mutants covering the salt cap, power-of-two gate, memory cap, empty-body boundary, gunzip reason, and file field order.

## Notes

| Row | Scope |
|---|---|
| LMAPJE-P1, LMAPKR-P1 | Tiny calls, smoke only (PC Linux, 3 rounds, owed to REMEAS-n). kdf_verdict 1.016x rs/rust and 0.987x rs/llvm. file_layout 1.253x and 1.295x. Maxmem, item text and reason are not in the smoke cells. |
| LMAPIS-P1, LMAPMI-P1 | Vault AAD and file AAD are candidate M smoke cells with long inputs and many calls. Builders use one append buffer each. `--perf --rounds 3` prints smoke ratios (PC Linux, smoke only, owed to REMEAS-n). rs/rust: vault_aad M 1.128x, file_aad M 1.034x. rs/llvm: 0.834x, 0.898x. The llvm lane compares output length without the harness text copy. |
| LMAPIW-P1 | No constant-text-only entry. Empty builder inputs exercise literal-only output as boundary cases. |
| LMAPKF-C1 | No missing postconditions. Builder byte content beyond length is covered by the differential judge. |

Ownership check found no other `sync-crypto.ts` reference in L3 READMEs on the current checkout, main, or the available refs unmerged into main. The home PC was outside verification. Host operations outside this port include scrypt, HKDF, AES-GCM, HMAC, gzip and gunzip, random bytes, timing-safe equality, key-store IO, and `wrapTail` serialization.
