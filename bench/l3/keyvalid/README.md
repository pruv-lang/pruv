# LMAP-OL key validation

This bench compares hand Rust and Pruv entry points with the original Lair TypeScript at commit `ea9c703a`. The judge asserts each extracted source line before stripping TypeScript types and executing the snippets with host fakes.

## Pieces ported

| File under `src/desktop` | Lines | Entries |
|---|---|---|
| `provider-keys.ts` | 9, 24 | `valid_account_id` |
| `provider-keys.ts` | 10, 27–35 | `provider_key_max`, `clean_provider_key` |
| `provider-keys.ts` | 12, 16–22 | `key_status_code` |
| `participant-keys.ts` | 11–12, 16–17 | `valid_person`, `valid_provider` |
| `participant-keys.ts` | 13–14, 21–28 | `participant_key_min`, `participant_key_max`, `clean_participant_key` |
| `participant-keys.ts` | 42–43 | `valid_slot` |
| `participant-keys.ts` | 67, 105 | `person_end`, the UTF-8 byte offset of the first colon or the byte length of the name |

## Host and entries

The host owns safeStorage calls, platform detection, file I/O, JSON, translated `t()` texts, Record/Set walks, `typeof` guards and `value.trim()`. The status entry receives the host's Boolean facts, including whether a call threw. The cleaner entries receive host-trimmed UTF-8 strings. The judge calls the original cleaners with raw text and applies the same JavaScript `trim()` before writing the harness inputs.

JavaScript trims its Unicode whitespace and line terminator set at string edges, including NBSP, U+2028/U+2029, U+3000, U+FEFF and ASCII tab/newline. U+0085 and U+001C–U+001F remain in the string. The host and Lair use the same trim, so the judge has no KD rows.

## Result codes

| Entry | Verdicts |
|---|---|
| `provider_key_max` / `participant_key_min` / `participant_key_max` | 4096 / 20 / 400 UTF-16 units |
| `key_status_code` | 0 available, 1 encryption unavailable, 2 Linux `basic_text`, 3 safeStorage call threw |
| `valid_account_id`, `valid_person` | 0 false, 1 true |
| `valid_provider`, `valid_slot` | 0 invalid, 1 anthropic, 2 openai |
| `person_end` | UTF-8 byte offset |
| `clean_provider_key` | 0 OK, 1 empty, 2 over 4096 units, 3 control character |
| `clean_participant_key` | 0 OK, 1 outside 20–400 units, 2 control character |

Length errors take precedence over control errors. Code 4 (`badFormat`) belongs to the host's type guard.

## UTF-16 units from UTF-8

A four-byte UTF-8 lead contributes two UTF-16 units. A continuation byte contributes zero. Each other lead or ASCII byte contributes one. The control scan checks bytes `00–1F` and `7F`, byte pairs `C2 80..9F`, and triples `E2 80 A8` or `E2 80 A9`. Hand Rust scans with `u8` bytes and `usize` indexes throughout the walk (LMAPHE-S1).

- LMAPJE-P1, LMAPKR-P1 and LMAPLG-P1 track tiny cross-object entry costs. Cell L is a smoke check for this family.
- LMAPJM-P1 tracks `usize` indexing. LMAPGI-G1 and LMAPHS-G1 cover the control-scan byte loop.
- LMAPKO-G1 tracks the restriction on indexing `str` with `usize` in contracts.
- LMAPFR-G2 and LMAPHA-G1 track missing UTF-8 validity facts. Contracts pin selected results using bounded byte lengths such as `len <= 2048` and ASCII-only predicates.

## Run

Run the compiled lanes on the Linux PC from the repository root. Node must provide `stripTypeScriptTypes` (for example, Node 26).

```sh
python3 bench/l3/keyvalid/run.py --only cases --lair-copy bench/l3/keyvalid/lair-copy
python3 bench/l3/keyvalid/run.py --only mutants
python3 bench/l3/keyvalid/run.py --only perf --rounds 11 --cells S,M,L
```

For the Linux gate, pass one of those commands as the final argument to
`bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C <worktree> -- '<cmd>'`.
The runner checks function names and order, judges cases on both compiled back ends, and tests exact-string Pruv mutants on rs/rust. It writes artifacts under `work/`. The default Lair copy is the local `lair-copy/` with the two original files under `src/desktop`.

Use the judge alone with the following commands.

```sh
cd bench/l3/keyvalid
node judge.mjs --generate cases.json 1 320
node judge.mjs lair-copy cases.json
```

The case file holds raw text as UTF-8 hex (`-` means empty) and Booleans as 0/1. The optional third judge argument writes harness rows with trimmed cleaner inputs. Judge stdout has one `ts<TAB>spec<TAB>-` line per case. The harness emits `hand<TAB>pruv`. Fixtures exercise all 16 status combinations, identifier and separator boundaries, every control character at multiple positions, length precedence, UTF-16 boundaries with multibyte characters, and a seeded random sweep.

## Results

- Cases on rs/rust and rs/llvm: 1256 each (C 1, S 16, A 9, P 11, V 7, L 36, E 36, K 569, Q 571), 0 mismatches against the Lair-line judge.
- Mutants killed/survived: 16 killed, 0 survived (13 rejected by the verifier, 3 caught by case diffs: 21 / 276 / 301 cases).
- Structure check: 18 Pruv and 18 hand functions, same names, same order.

S calls the provider cleaner repeatedly with a 4 KiB printable ASCII key. M runs the participant cleaner on 100,000 xorshift-generated mixed UTF-8 keys of 20–400 UTF-16 units. L runs the small identifier entries on a generated pool. Both timed lanes check their sums, and the runner reports medians and allocations per round.

| Back end | S ratio | M ratio | L ratio (smoke) | Allocations |
|---|---|---|---|---|
| rs/rust | 0.997 | 0.999 | 0.729 | 0 / 0 |
| rs/llvm | 1.454 | 1.413 | 0.792 | 0 / 0 |

smoke, PC Linux, 11 rounds. rs/llvm S and M are over 1.0x (1.454 / 1.413, off-gate cells): the control scan is a byte loop (LMAPGI-G1 / LMAPHS-G1); smoke only, owed to REMEAS-n. L is a tiny cross-object entry cell (LMAPJE-P1 / LMAPKR-P1 / LMAPLG-P1), smoke only.

The host trims (`value.trim()`) and passes the trimmed text; the walks use `u8` / `usize` (LMAPHE-S1). Gap rows cited: LMAPJM-P1 (usize index used), LMAPKO-G1, LMAPFR-G2 / LMAPHA-G1.
