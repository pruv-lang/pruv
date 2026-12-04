# LMAP-BX: MCP secret key and provider key verdicts (Lair @ 653ace14)

This bench ports the MCP secret key shape and value caps from Lair's `src/logic/mcp-secret-key.ts` (the whole file). It also ports the provider key cleaner from `src/backend/inputs/accounts.ts`.

Hand Rust came first (`hand/secretkey.rs`). Pruv follows in `root.pruv` with the same 16 fns in the same order, and its contracts pin the values. The judge is Node running the Lair lines themselves.

## Pieces (Lair commit 653ace14)

| Lair lines | what | Port (hand and root.pruv, same order) |
|---|---|---|
| mcp-secret-key.ts 5 | `MCP_SECRET_KEY` | `is_id_byte`, `is_name_bad`, `units`, `id_end`, `valid_name`, `is_oauth_kind`, `valid_mcp_secret_key` |
| mcp-secret-key.ts 6 | `MCP_OAUTH_KEY` | `is_oauth_key` |
| mcp-secret-key.ts 7-8 | `MCP_SECRET_MAX_BYTES`, `MCP_OAUTH_SECRET_MAX_BYTES` | `mcp_secret_max_bytes()` 8192 and `mcp_oauth_secret_max_bytes()` 16384, as fns (LMAPAL-G2) |
| mcp-secret-key.ts 11 | `MCP_SECRET_BAD_CHAR` | `has_bad_secret_char` |
| mcp-secret-key.ts 16-18 | `screenMcpSecretKey` | `screen_mcp_secret_key` |
| accounts.ts 13 | `PROVIDER_KEY_MAX` | `provider_key_max()` 4096, as a fn |
| accounts.ts 15-16 | `validMcpSecretValue` after the host's `typeof` | `valid_mcp_secret_value(key, value)` |
| accounts.ts 18-24 | `cleanProviderKeyValue` after the host's `typeof` | `is_trim_byte`, `clean_provider_key(value) -> Option<String>` (None = `undefined`) |

The host keeps the `typeof value !== 'string'` tests.

Port notes:
- Text is UTF-8 `str`, walked as bytes. Every regex class here is ASCII except two:
  - The name length `{1,64}` counts UTF-16 units, since the regex has no `u` flag. `units(b)` gives 2 for a 4-byte lead, 0 for a continuation byte and 1 otherwise.
  - The provider key class `[\u0000-\u001f\u007f-\u009f  ]` reaches past ASCII. C1 is tested as the 2-byte form `C2 80..9F` and U+2028 / U+2029 as `E2 80 A8/A9`.
- The id is read up to 65 bytes. A longer run of id bytes fails the `{1,64}` id before the `/`, which is the regex's verdict too.
- The bench does not copy `lib/ent_u16.pruv`. It is an `[i64]` UTF-16 buffer library, and AGENTS rule 4 forbids that representation. Units are counted over the UTF-8 bytes, as in `bench/l3/keyredact`.
- `trim()` trims ASCII 9..13 and 32 only (KD-1).
- Contracts never use `eq_range` (it is refused in contracts) or call a `str` fn. Literal matches are spelled as byte equalities.
- `clean_provider_key`'s contracts cover:
  - `""` gives `Some("")`;
  - a NUL anywhere gives None;
  - all white space gives None;
  - 1..4096 printable ASCII bytes give `Some` of the same length.

  So no contract holds for an always-None result.

## Run

```
python3 bench/l3/secretkey/run.py --only cases              # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/secretkey/run.py --only mutants            # root.pruv mutants on rs/rust
python3 bench/l3/secretkey/run.py --only perf --rounds 11   # M and L cells vs hand
```

`cases` needs Node 26 and the Lair checkout (`git show 653ace14:<file>`), or `--lair-copy DIR` holding both files at that commit. Outputs go to `work/`, which is ignored. Every run also checks the structure: the fn names in `root.pruv` and in hand, in order.

The judge (`judge.mjs`) runs 30 lines in 2 ranges: mcp-secret-key.ts l1-18 and accounts.ts l13-24. Each range is asserted against the file at 653ace14 by line number, first line and hash. An export line follows. Nothing is imported: valibot and the rest of accounts.ts stay out. `spec.ts` is `lair.ts` with the KD-1 ASCII trim.

Case kinds:
- C: the three caps.
- K: a key, giving valid | oauth | screen.
- V: a key and a value, giving `validMcpSecretValue`.
- B: `MCP_SECRET_BAD_CHAR`.
- P: `cleanProviderKeyValue`.

Boundary pins:
- ids of 63/64/65 bytes;
- names of 63/64/65 units: ASCII, `é`, `결`, 😀 ×32/33, and `n`×63 + 😀;
- `/`, `\` and control bytes in names;
- every oauth kind and its near misses;
- the issue keys;
- values of 8191..8193 and 16383..16385 bytes;
- provider keys with NBSP, U+2028/2029, U+0085, C1, U+3000 and BOM;
- provider keys of 4095..4097 units.

The seeded random cases come on top of these.

## Results (2026-12-04)

- **Cases:** 5504 cases (C 1, K 3008, V 936, B 763, P 796) on both rs/rust and rs/llvm. Hand and Pruv each have 0 unexplained differences. 94 P cases are KD-1, judged by spec.
- **Mutants:** 18 of 18 killed (13 rejected by the verifier, 5 detected by cases).
- **Structure:** 16 fns, same names in the same order.

Perf cells:
- **key:** `valid_mcp_secret_key` over mixed keys (issue, oauth, header and env keys; names up to 64 units and non-ASCII; long ids; bad bytes). M is 100 keys ×1000, L is 100,000 keys ×1.
- **clean:** `clean_provider_key` over values mostly 8..128 units long, with one in 16 up to 4,096 units. Some have ASCII white space around them, and one in 4 holds a control char (C0, DEL, C1, U+2028/2029, `\n`) at a random spot. M is 100 values ×1000, L is 100,000 values ×1.

PC Linux lane (`work/gate/linuxrun.sh`), 11 rounds, hand and Pruv timed in alternation, ratio = Pruv / hand:

| backend | cell | key | clean | allocs (Pruv/hand) |
|---|---|---|---|---|
| rs/rust | M | 0.754 | 0.831 | key 0/0, clean 81000/81000 |
| rs/rust | L | 0.773 | 0.857 | key 0/0, clean 75131/75131 |
| rs/llvm | M | 0.758 | **1.122** | same |
| rs/llvm | L | 0.790 | **1.099** | same |

The rs/llvm clean cells over 1.05 come from the rs/llvm per-byte-loop cost (LG-LLVM-9: LGLLVM7-O1 / LMAPAN-P2, about 1.1-1.4x). Those two cells are kept off the gate. The rs/rust cells stay on.

## Known differences (KD)

| row | kind | what | judged by |
|---|---|---|---|
| KD-1 | Unicode white space | `cleanProviderKeyValue`'s `trim()` also strips NBSP, U+1680, U+2000-200A, U+2028/2029, U+202F, U+205F, U+3000 and U+FEFF. The port trims ASCII 9..13 and 32 only. So `" k"` gives None in the port (the bad-char test) but `"k"` in Lair, and `" k"` keeps the NBSP. | spec.ts (ASCII trim) |
