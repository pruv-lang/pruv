# LMAP-VP · jsonkeep

Pure port of the result keepers in `src/backend/app-actions.ts` from Lair commit `edf5b7659` (read-only source): `clipBytes` (756-760), `limited` (766-777), `keepResult` (994-1002), `KEY_FIELD` (1005) and `keyFields` (1017-1028), with `isRecord` (299). Base: Pruv `3766faac`.

## Step 0 · design

- The host passes text, not live values: `JSON.stringify(value)` of the result (the port never sees `undefined`), and for `limited` the members text of its `extra` object (`JSON.stringify(extra)` without the braces, empty for `{}`). Answers are JSON text too: `limited` returns its text, `key_fields` returns `Option<String>` (`None` is `undefined`), `keep_result` returns `Kept { Absent, Same, Keys(text), Truncated(text) }` (`Same`: the host keeps its value as is).
- `clip_bytes(text, bytes) -> &str` is a view of the input: the cut backs off to a character boundary (Node decodes the cut tail to U+FFFD), then drops every trailing U+FFFD (the regex `/�+$/` strips real ones too, KD-1).
- `limited` computes each try's size (`{"ok":true,` + extra + `"truncated":true` + `,"preview":"` + escaped clip + `"}`) from the escaped length, so it writes the answer once with its capacity; the 0.8 steps are integer `floor(b * 4 / 5)`, equal to `Math.floor(b * 0.8)` for `b <= 2^40` (the entry requires `bytes <= 2^40`).
- `key_fields` reads the text into a tape (Pruv: `pkgs/parse::parse_json`, six-slot records; hand: one `Vec<Node>` of borrowed spans) and walks each object's members in text order (canonical `JSON.stringify` output is already in `Object.entries` order). It copies raw key / number / bool / string tokens: canonical text is what `JSON.stringify(out)` writes back (KD-2), so no decode / re-encode. The byte check after each insert becomes `len(out) + key + value + 3 > bytes` before it.
- The string limit (`item.length <= 300`, UTF-16 units) is counted on the raw token: an escape is one unit (`\uXXXX` six bytes), a 4-byte UTF-8 lead two, a continuation byte none, every other byte one.
- The JSON string writer (`escaped_len`, `push_escaped`: `"` `\` `\b\f\n\r\t`, other controls `\u00xx` lower-case, runs copied whole) is local: a candidate to lift into `pkgs/json`.
- Same shape in hand Rust and Pruv (`Kept` enum, `Option<String>`, `&str` views, `usize` positions, the same functions in the same order). Differences from the hand (gap ids in `work/lmapvp/NOTES.md`):
  - The member walk reads pkgs/json's `i64` tape kinds (0..7) where the hand matches its `Kind` enum (the package's tape format).
  - A run-time `spans_ok` guard checks that the key / value spans of the tape cut `text` at character boundaries (always true: the tape carries no byte facts about the text it came from).
  - `members_end` / `member_next` / `member_at` are local copies of `pkgs/access` (that package pulls `pkgs/jstr`, which needs the `pruv_str` adapter crate on both lanes).

Entries: `clip_bytes`, `limited`, `key_fields`, `keep_result`.

## Known differences (KD)

- KD-1: `clipBytes` drops every U+FFFD at the end of the cut, real ones included; the port does the same (not a difference from Lair, noted because it looks like one).
- KD-2: the port copies raw tokens from the host's `JSON.stringify` text. That equals `JSON.stringify(out)` only for canonical text, which is what the host passes. `KEY_FIELD` is tested on the raw key token: a key with an escaped character never matches either way (no name or suffix holds `"`, `\` or a control).
- KD-3: values nested deeper than 128 levels (pkgs/json `limit_depth`) have no key fields in the port; JS still reads the first 4 levels. The judge answers such cases with `keyFields` returning `undefined`.
- KD-4 (domain): the `extra` object has no `ok`, `truncated`, `preview` or integer-like key (a spread would move them), and values hold no lone surrogate and no `__proto__` key (JSON.parse gives an own `__proto__`, but `out[key] =` sets the prototype). Lair's caller passes `{ outcome }`-style members.
- Host work, not ported: `JSON.stringify` of the live value, the `undefined` result, building the `extra` members text, `redactValue` / `shrinkPage` / `longValueText`.

## Oracle

Lair's own code: Node checks the SHA-256 of the exact line ranges of `app-actions.ts` at `edf5b7659` (299, 756-760, 766-777, 994-1002, 1005, 1017-1028), runs them type-stripped on the case's live value and prints the wire line (with `JSON.stringify(value)` as the text) and the answer. Ops: `C` clipBytes on a text, `L` limited, `F` keyFields, `K` keepResult (`~` undefined, `=` the same value, `K` / `T` the keys / truncated object as JSON text). Cases flagged `kd` (nesting over 128) are answered by the same lines with the KD-3 swap; on every other case JS and the swapped lines must agree. Fixed grids (every cut point of multi-byte and U+FFFD texts, every key name with each value kind, strings at 300/301 units, depths 0-6, budget sweeps, nesting 126-130, the Lair callers' budgets) plus seeded random cases.

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`, read with `git show edf5b7659:<path>`) or `--lair-copy DIR` holding `src/backend/app-actions.ts` at the pinned commit.

```sh
python3 bench/l3/jsonkeep/run.py --only cases --seed 1 --random 10000
python3 bench/l3/jsonkeep/run.py --only mutants
python3 bench/l3/jsonkeep/run.py --smoke
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell, with the ratio to hand Rust.

## Results (PC Linux, linuxrun, `--release` (`rustc -O`), K=5 x 3 rounds, base `3766faac`)

Cases: 3087 fixed + 10000 random (seed 1, 6 KD cases), 0 differences on hand / rs/rust / rs/llvm. Mutants: 20 of 20 killed (2 by the verifier, 18 by cases); three more on the writer's control-byte branches are equivalent in the domain (the text is `JSON.stringify` output, so it holds no raw control byte) and are left out of the list.

| cell | hand ns / allocs / peak B | rs/rust | rs/llvm |
|---|---|---|---|
| key_fields M (200 members 3 deep, 1e5 calls) | 2343062241 / 3300000 / 132127 | 1.185x, 3000000 / 197663 | 1.242x, 3000000 / 197663 |
| limited L (64 KiB text, 4 KiB, 1e4 calls) | 53544682 / 10000 / 3755 | 0.916x | 0.957x |
| clip_bytes M (multi-byte tail, 1e6 calls) | 2510542 / 0 / 0 | 0.976x | 0.719x |
| max RSS B | 2949120 | 1.000x | 1.000x |

`key_fields M` reads the text with pkgs/parse: a 48-byte tape record per value against the hand's 32-byte node (peak heap 1.496x) and the scan UTF-8-checks string bytes of input that is already a `str` (`parse_json` takes `[u8]`); not isolated further. Rows: `work/lgapplan/GAPS.md` LMAPVP-*.
