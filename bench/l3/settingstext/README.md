# LMAP-WA · settingstext

Pure port of the phone contract-1 settings text from Lair commit `9a9c5b848` (read-only source): `settingsText1` in `src/remote/phone-events.ts` (148-153) and `withoutNullAccounts` in `src/remote/phone-shapes.ts` (1713-1715). Base: Pruv `de670588` (LMAP-VZ `864241ef` on top).

## Step 0 · design

- The host passes `JSON.stringify(body)` (canonical text) and gets back `Option<String>`: `None` is `undefined` (no `newChatDefault.accounts` holding a null), else the text with that accounts value rewritten. Entry: `settings_text1(body: &str) -> Option<String>` (PLAN-113 repro a1, accepted on both back ends).
- The text is read into a tape, copied unchanged from `bench/l3/jsonkeep` (LMAP-VP): Pruv `pkgs/parse::parse_json` with the local `members_end` / `member_at` / `member_next`; hand `Kind` / `Node` / `Reader` / `read_tape` (its `pub` dropped: the tape reader is private here).
- Walk: the root must be an object; the first member whose raw key token is `"newChatDefault"` must hold an object; in it the first `"accounts"` member gives the accounts value. Canonical text writes these keys as is and has no duplicate keys, so the raw-token test equals the decoded lookup.
- `Object.values(accounts).includes(null)`: an object or an array with a direct `null` member / element. Strings (their characters), numbers, booleans and falsy values give `undefined`, as in JS.
- Rewrite: text before the accounts value, then `{` + the non-null members as written (key through value) joined by `,` + `}`, then the text after it. The spreads keep `newChatDefault` and `accounts` in place, and canonical text already has JS key order (integer-like keys first), so byte copies equal `JSON.stringify` of the new object (jsonkeep KD-2).
- Arrays are ported too: `Object.entries([..])` gives index keys, so `[1,null,"x"]` becomes `{"0":1,"2":"x"}` (index digits with `string_push_int` / a 20-byte buffer in hand). The array walk `elems_end` / `elem_at` / `elem_next` is new here, proved from `doc_members` the same way as the member walk.
- Same shape in hand Rust and Pruv: the same functions in the same order (`put`, `put_index`, `member_value`, `object_has_null`, `array_has_null`, `push_members`, `push_elements`, `without_null_accounts`, `settings_text1`), `Option<String>`, `&str` views, tape positions. Differences (language-local helpers, not shape gaps):
  - Pruv reads pkgs/json's `i64` tape kinds (0..7) where the hand matches its `Kind` enum (the package's tape format).
  - Pruv `cut_ok` checks that a tape span cuts the text at char boundaries (always true; the tape carries no byte facts, LMAPVP-G2); hand `at` turns a borrowed span back into its byte offset.
  - `put` / `put_index` skip a push past `2^39 - 16` bytes in both lanes (Pruv `string_push_str` / `string_push_int` need the room; never reached from a 16 MiB body).
- Contracts: entry `requires len(body) <= 16777216` (the parse limit, the judged range); `ensures is_some(result) ==> len(some_val(result)) >= 1`; the writers grow by at least the `{` they open. An always-`None` result meets the entry contract, so the `none_always` mutant must die by cases (it does: see Results).

## Known differences (KD)

- KD-WA1 (domain): a `null` body makes JS throw (`body.newChatDefault`); Lair's settings body is always an object, so the generator never builds one (the judge refuses it).
- KD-WA2: pkgs/json (and the hand reader) stop at 128 levels of nesting, so a body nested deeper reads as no JSON and the port answers `undefined`. The judge's spec lane answers `undefined` there and tags the case; every other case must match the Lair lane.
- Host work, not ported: the live `body` and its `JSON.stringify`, sending the text.

## Oracle

Lair's own code: `run.py` checks the SHA-256 of the exact line ranges (`phone-shapes.ts` 1713-1715 with `export` dropped, `phone-events.ts` 148-153) read with `git -C $LAIR_REPO show 9a9c5b848:<path>` (or `--lair-copy DIR`), and Node runs them type-stripped on `JSON.parse(JSON.stringify(body))`. Each row has the wire line, the spec answer, the KD tag and the Lair answer. Fixed grids (non-record roots and defaults, every accounts kind with and without nulls, integer-like / `__proto__` / escaped / look-alike keys, keys around the target, multi-digit array indexes, nesting 125-130) plus seeded random bodies.

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang.

```sh
python3 bench/l3/settingstext/run.py --only structure
python3 bench/l3/settingstext/run.py --only cases --seed 1 --random 3000
python3 bench/l3/settingstext/run.py --only mutants
python3 bench/l3/settingstext/run.py --smoke --k 5 --rounds 3
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell, with the ratio to hand Rust.

## Results (PC Linux, linuxrun slot 1, `--release` (`rustc -O`), K=5 x 3 rounds, base `de670588`)

Structure: 1 public signature, diff vs hand 0. Cases: 120 fixed + 3000 random (seed 1, 1182 defined answers, 6 KD-WA2), 0 differences on hand / rs/rust / rs/llvm. Mutants: 19 of 19 killed (3 by the verifier, 16 by cases, `none_always` among them); `key_len` is equivalent (see run.py) and left out.

| cell | hand ns / allocs / peak B | rs/rust | rs/llvm |
|---|---|---|---|
| settings_text1 S (1 KiB, 10 accounts, 2 null, 1e6 calls) | 1029972028 / 7000000 / 5142 | 1.213x, 4000000 / 7190 | 1.249x, 4000000 / 7190 |
| settings_text1 M (16 KiB, 50 accounts, 1e5 calls) | 1436790414 / 1100000 / 82390 | 1.297x, 800000 / 115158 | 1.367x, 800000 / 115158 |
| settings_text1 none_S (no null, early undefined, 1e6 calls) | 1026268034 / 6000000 / 4096 | 1.144x, 3000000 / 6144 | 1.177x, 3000000 / 6144 |
| max RSS B | 2293760 | 1.000x | 1.000x |

Every cell is over hand by the tape read (none_S is the read alone): pkgs/parse's 48-byte tape record against the hand's 32-byte node (peak heap 1.40-1.50x) and the scan UTF-8-checks string bytes of a `str`, the LMAPVP-P1 / P2 cause; Pruv makes fewer allocations than hand (likely the hand tape `Vec` regrowing; not isolated). Rows: `work/lgapplan/GAPS.md` LMAPWA-P1 / M1.
