# LMAP-VY · pageshrink

Pure port of the oversized-reply page cut in Lair commit `9a9c5b848` (read-only source): `shrinkPage` (`src/backend/app-actions.ts` 795-824, with `RESULT_BYTES` 201, `isRecord` 299, `redactValue` 779-793) and `longValueText` (835-844), with `src/backend/requests/ai-result.ts` `AI_RESULT_BYTES` (5), `bytesOf` (7), `largestFit` (22-33), `isHighSurrogate` / `isLowSurrogate` (35-36), `alignOffset` (38-41) and `fitSlice` (64-76). The redact host is `redactProviderKeys` (`src/backend/provider-accounts.ts` 27, 172, 174, 248-340). Base: Pruv `b8d9102a`.

The brief's ai-result.ts line numbers are one line off from the pinned file (brief: largestFit 23-34, isHighSurrogate / isLowSurrogate 36-37, fitSlice 68-77; the pinned file ends them at 33, 35-36 and 76, and run.py also takes the doc comment lines 22, 38 and 64-67). run.py pins the real ranges above.

## Step 0 · design

- The host passes text, not live values: `JSON.stringify(replyResult)` / `JSON.stringify(shown)` / `JSON.stringify(outcome)` (empty text: `undefined`), and `args.offset` / `offset` as `Option<i64>` only when it is a safe integer. Both entries answer the `JSON.stringify` text of their result as `Option<String>` (`None` = `undefined`).
- The text is read once into the pkgs/json tape (hand: the jsonkeep `Vec<Node>` of borrowed spans). The page is written once: the holder's members in text order, the carrier array cut to its first `count` raw elements, `nextOffset` replaced in place (or appended), `more` set to `true` only when it is a boolean; with `screen` the reply's members are rewritten and only `data` becomes the page.
- The size probe writes `{"ok":true[,"outcome":O],"result":whole}` and runs the LMAP-VX `redact_value` over it (same nesting depth as Lair's `redactValue({ ok, outcome, result })`); a page fits when that text is at most 4096 bytes.
- `largestFit` / `fitSlice` probe the same counts in the same order as Lair (first `max`, then the binary search), so a non-monotone fit (a probe body ending in a lone high surrogate, a `nextOffset` that disappears, a digit-count change) gives the same answer.
- `longValueText`: the text is the decoded string (borrowed when it holds no `\`) or the raw JSON span of a non-string value; offsets and ends are UTF-16 units counted from UTF-8 bytes (a 4-byte char is 2 units), `alignOffset` moves back off a pair middle, a probe body cut inside a pair costs the 6-byte `\udxxx` Lair's `JSON.stringify` writes, and the final body never cuts a pair. The result's members are rewritten in text order without the long key; `offset` / `end` / `textTotal` / `nextOffset` / `text` are replaced in place when the head has them (the old `nextOffset` value is kept when `end == total`), else appended in that order.
- Copied unchanged: the LMAP-VX `redact_value` and its parts (the jsonkeep tape reader, string writer and member walk; the keyredact `redact_provider_keys`), without the `maskSecrets` / `SECRET_KEY` parts this piece does not use.
- Hand Rust keeps Lair's shapes: `largest_fit(max, impl Fn(usize) -> bool, min)` and `fit_slice(text, offset, at, total, build: impl Fn(&str, Option<u32>, usize) -> String) -> (&str, usize)`. Differences in Pruv (gap ids in `work/lmapvy/NOTES.md`):
  - Closures are refused in a program with modules (`type/closure_position` "closures in module mode are P13-2"; this piece needs `mod json`), so `largestFit` is a caller-driven `Search` value (`search_start` / `search_step` / `search_ok`, the same probes) and `fit_slice` calls the page writer `text_page` directly instead of taking `build` (its only caller here). `fit_slice` returns `Slice { end, cut }` (byte end of the body; K07: the hand returns `&str`). LMAPVY-G1.
  - `token_ok` / `quoted_ok` re-check tape spans at run time (LMAPVP-G2), pushes go through `put` / `put_int` with the 2^40 `string_push_*` bound, `shrink_doc` refuses `want > len(reply)` (a carrier cannot hold more elements than the text has bytes; this bounds `Search`), and safe integers are checked against ±(2^53-1) again.

Entries: `shrink_page(reply, screen, args_offset, outcome, keys, escaped)`, `long_value_text(shown, offset, key)`.

## Known differences (KD)

- KD-1 (domain): no registered key or escaped form occurs inside an object key, so the LMAP-VX KD-1 (`Object.fromEntries` key collisions after key redaction) cannot arise. The judge throws on a case that breaks this.
- KD-2: raw number / literal / key tokens are copied from the host's canonical `JSON.stringify` text (jsonkeep KD-2).
- KD-3: text nested deeper than 128 levels (pkgs/json `limit_depth`, counted with the `{ok,outcome,result}` wrapper for the size probe) or over 16 MiB gives `None`. The judge keeps nesting at 100 or less.
- KD-4 (domain): strings hold no lone surrogate (the judge throws on one).
- KD-5: `redact` is `redactProviderKeys` on both channels. In Lair the screen channel passes `redactScreenText`, which is not ported here; the judge passes `redactProviderKeys` for both.
- Host work, not ported: `JSON.stringify` of live values, the module key sets (params `keys` / `escaped`), reading `args.offset`.

## Oracle

Lair's own code: Node checks the SHA-256 of the exact line ranges above at `9a9c5b848`, adds a glue tail (`tablesOf` = a fresh `failureTable`, `setKeys` that fills the module sets, the exports `shrinkPage` / `longValueText`), runs them type-stripped on each case's live values and prints the wire line and the answer. Ops: `S screen offset keys escaped outcome reply` and `L offset key shown` (`~` = no offset); answers are the result text or `~`. Fixed grids (page sizes around the 4096-byte edge, carriers of 0-2 candidates, `want` 0-3, offsets from the holder / args / none, `nextOffset` / `total` / `more` present or not and of each type, screen and non-screen, outcome forms; long values of strings with ASCII, 2-, 3- and 4-byte chars around the 3000-byte budget, offsets in and around pairs, head keys present in every order, non-string long values) plus seeded random cases.

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`, read with `git show 9a9c5b848:<path>`) or `--lair-copy DIR` holding the three files at the pinned commit.

```sh
python3 bench/l3/pageshrink/run.py --only cases --seed 1 --random 10000
python3 bench/l3/pageshrink/run.py --only mutants
python3 bench/l3/pageshrink/run.py --smoke
```

## Results

PC Linux (linuxrun slot 2, `--release`), Lair from `--lair-copy` at `9a9c5b848`, base `b8d9102a`.

- Cases (`--seed 1 --random 10000`): 1634 fixed + 10000 random = 11634 cases (8871 answered, 2763 `undefined`); hand, rs/rust and rs/llvm 0 differences each.
- Mutants: 18 of 18 killed: 16 by cases, `search_floor` and `offset_clamp` by the verifier.
- Smoke (K=3, 3 rounds per process; time ns / allocs / peak live heap B per round; ratio = lane time / hand time):

| cell | hand | rs/rust | rs/llvm |
|---|---|---|---|
| shrink_page M | 3355008554 / 43522500 / 151123 | 3339886974 / 43102500 / 216659 (0.995x) | 3213206044 / 43102500 / 216669 (0.958x) |
| shrink_page L | 1919491140 / 20845000 / 1244646 | 1998507385 / 20790000 / 1768934 (1.041x) | 1885846114 / 20790000 / 1768944 (0.982x) |
| long_value_text L | 1584465848 / 609031 / 72135 | 1675701280 / 134235 / 73154 (1.058x) | 1740856260 / 134235 / 73154 (1.099x) |
| max RSS B | 3612672 | 4272128 (1.183x) | 4280320 (1.185x) |

  The first run had `long_value_text L` at 1.643x / 1.670x: the Pruv `unit_cut` was a lead-byte branch loop over bytes; it now walks `rest.chars()` as the hand does (SPEC R-6q-6), see LMAPVY-P1. Over 1.0x (smoke only, owed to REMEAS-n): LMAPVY-P1 / P2 / M1.
