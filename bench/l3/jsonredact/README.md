# LMAP-VX · jsonredact

Pure port of the value redaction in `src/backend/app-actions.ts` from Lair commit `9a9c5b848` (read-only source): `redactValue` (779-793) and `maskSecrets` (862-868) with `SECRET_KEY` (238) and `isRecord` (299). The host's `redact` is `redactProviderKeys` (`src/backend/provider-accounts.ts` 248-340, the keyredact port). Base: Pruv `b8d9102a`.

## Step 0 · design

- The host passes text, not live values: `JSON.stringify(value)`. Both entries answer the JSON text of the copy (`JSON.stringify(redactValue(...))` / `JSON.stringify(maskSecrets(...))`) as `Option<String>`; `None` is text past the tape reader's limits (KD-3).
- The text is read once into a tape (Pruv: `pkgs/parse::parse_json`, six-slot records; hand: the jsonkeep `Vec<Node>` of borrowed spans) and the copy is written once into one `String` (capacity `text.len()`) by a recursive walk with a depth argument: members and elements in text order (canonical `JSON.stringify` text is already in `Object.entries` order), `"…"` past depth 64 / 6, `maskSecrets` stops an array at 50 items.
- `redact(text)` on a string value or key: the token body is borrowed as is when it has no `\`, else decoded once into an owned `String` (`JSON.parse` of the token); the result of `redact_provider_keys` is written back with the jsonkeep string writer (`"` + `push_escaped` + `"`). Numbers, `true`, `false`, `null` and (with `redactKeys` false) keys are copied as raw tokens (KD-2).
- `SECRET_KEY.test(key)` is the actgate byte scan (ASCII fold: exact for a regex `/i` without the `u` flag) on the decoded key: a raw-token test is wrong for escapes (`"\token"` holds `token` in the raw text, not in the key; `"\u001auth"` holds `auth`).
- Copied unchanged: the jsonkeep (LMAP-VP, `026d65a7`) tape reader (hand), string writer and member walk (Pruv); the keyredact (LMAP-AY) `redact_provider_keys` and its private fns (`Vec<i64>` runs, as there); the actgate `fold_at` / `secret_key`. The module sets `everKeys` / `everKeysEscaped` are the params `keys` / `escaped`.
- Same shape in hand Rust and Pruv (`Option<String>`, `&str` views, the same functions in the same order). Differences from the hand (gap ids in `work/lmapvx/NOTES.md`):
  - The walks read pkgs/json's `i64` tape kinds (0..7) where the hand matches its `Kind` enum, and pass the builder as `take out: String` → `String` where the hand passes `&mut String`.
  - `quoted_ok` / `token_ok` check at run time that a tape span cuts `text` at character boundaries (always true: the tape carries no byte facts, LMAPVP-G2).
  - Every push in the walks checks `len(out) + n <= 2^40` (the `string_push_str` proof bound; the output of a 16 MiB input stays far below it), and `push_quoted` checks `push_escaped`'s `6 * len + 8` bound.
  - `members_end` / `member_next` / `member_at` (jsonkeep) and the array twins `elements_end` / `element_next` / `child_at` replace the hand's `Node::next`; `hex_value` replaces `char::to_digit(16)`; `has_escape` is a byte loop where the hand calls `contains`.

Entries: `redact_value(text, keys, escaped, redact_keys)`, `mask_secrets(text)`.

## Known differences (KD)

- KD-1: `Object.fromEntries` keeps the first place of a repeated key with the last value, and puts integer-like keys first in ascending order. Redacting keys can make two keys equal (`"xaaaa"` and `"x<redacted>"` with key `aaaa`) or turn an integer-like key into a plain one (`"12"` → `"<redacted>"`): the port writes every member in input order. Mask never changes a key, so only `redact_value` with `redact_keys` has it. The judge answers every case with the same lines where the `fromEntries` of `redactValue` keeps pairs in order, and checks each case where JS differs: `JSON.parse` of the spec text (which applies the same first-place / last-value / integer-first rules) must give the JS text.
- KD-2: the port copies raw number / literal / key tokens from the host's `JSON.stringify` text; that equals `JSON.stringify(copy)` only for canonical text, which is what the host passes (jsonkeep KD-2).
- KD-3: values nested deeper than 128 levels (pkgs/json `limit_depth`) or over 16 MiB give `None`; JS still answers. The judge answers such cases with `~`.
- KD-4 (domain): strings and keys hold no lone surrogate (JS writes `\udxxx`, the port's decoder writes U+FFFD).
- Host work, not ported: `JSON.stringify` / `JSON.parse` of the live value, the module key sets (`registerRedactedValue` / `rememberRedacted` fill them), the `redact` closure argument (always `redactProviderKeys` in Lair, `service.ts:488`).

## Oracle

Lair's own code: Node checks the SHA-256 of the exact line ranges of `provider-accounts.ts` (27, 172, 174, 248-340) and `app-actions.ts` (238, 299, 779-793, 862-868) at `9a9c5b848`, adds a glue tail (`tablesOf` = a fresh `failureTable`, the Lair one caches the same table per form; a `setKeys` that fills the module sets; the exports), runs them type-stripped on the case's live value and prints the wire line (with `JSON.stringify(value)` as the text) and the answer. Ops: `R redactKeys keys escaped text` (the escaped forms made as `addRedacted` makes them), `M text`; answers are the result text or `~`. Fixed grids (every `SECRET_KEY` name around the words, the look-behind and escaped look-alikes, key redaction of each; depths 60-67 / 3-9 over objects and arrays and each leaf kind; arrays of 0-120 items; colliding and integer-like redacted keys; escaped key forms; root scalars; nesting 126-130) plus seeded random cases.

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`, read with `git show 9a9c5b848:<path>`) or `--lair-copy DIR` holding both files at the pinned commit.

```sh
python3 bench/l3/jsonredact/run.py --only cases --seed 1 --random 10000
python3 bench/l3/jsonredact/run.py --only mutants
python3 bench/l3/jsonredact/run.py --smoke
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell, with the ratio to hand Rust.

## Results

PC Linux (linuxrun slot 2, `--release`), Lair from `--lair-copy` at `9a9c5b848`, base `b8d9102a`.

- Cases (`--seed 1 --random 10000`): 1344 fixed + 10000 random = 11344 cases; hand, rs/rust and rs/llvm 0 differences each. KD-1 cases where JS and the spec text differ: 12; KD-3 cases (answer `~`): 8.
- Mutants: 16 of 16 killed by cases (rs/rust): redact_depth, mask_depth, mask_items, redact_keys_off, array_comma, string_kind, decode_skip, secret_raw, decode_tab, decode_u, secret_mark, look_behind, word_auth, escape_quote, escaped_forms, merge_touch.
- Smoke (K=5, 3 rounds per process; time ns / allocs / peak live heap B per round; ratio = lane time / hand time):

| cell | hand | rs/rust | rs/llvm |
|---|---|---|---|
| redact_value M | 2758556318 / 20787500 / 160989 | 2559801813 / 20757500 / 226525 (0.928x) | 2376576956 / 20757500 / 226518 (0.862x) |
| redact_value L | 1435805684 / 10057000 / 691136 | 1335449551 / 10054000 / 953280 (0.930x) | 1208047962 / 10054000 / 953280 (0.841x) |
| mask_secrets M | 4803354176 / 1200000 / 167796 | 6056659251 / 900000 / 233332 (1.261x) | 6027321162 / 900000 / 233332 (1.255x) |
| max RSS B | 3543040 | 3784704 (1.068x) | 3792896 (1.071x) |

  Over 1.0x (smoke only, owed to REMEAS-n): `mask_secrets M` on both lanes (LMAPVX-P1 / P2) and peak heap / max RSS (LMAPVX-M1: the 48-byte pkgs/json tape record against the hand's 32-byte `Node`).
