# updwhy: the update reason text check (LMAP-CU)

Lair `17101ad5` `src/logic/update-why.ts` (the whole file) with the `UPDATE_WHY_PARAMS` table of
`src/shared/app-update.ts` as a table fn, ported to hand Rust (`hand/updwhy.rs`) and Pruv (`root.pruv`, same fns in
the same order). Entry:

```
update_why_text(levels: i64, obj_ok: [bool], codes: Vec<String>, has_inner: [bool], arg_ok: [bool], arg_vals: Vec<String>) -> Option<String>
```

## Pieces

| Lair (17101ad5) | lines | here |
|---|---|---|
| update-why.ts `MAX_DEPTH` | l3 | `max_depth` |
| update-why.ts `updateWhyText` | l12-14 | `update_why_text` (check loop + builder) |
| update-why.ts `whyAt` (private) | l16-37 | `update_why_text` loops, `level_ok`, `push_args`, `why_prefix` |
| app-update.ts `UPDATE_WHY_PARAMS` | l6-60 | `why_set` (53 codes; set codes 0 `[]`, 1 `[a]`, 2 `[r]`, 3 `[a,b,c]`, 4 `[r,a]`) |
| `names.includes('r')`, `name of names` | l22, l25 | `wants_inner`, `needs_a`, `needs_b`, `needs_c` |

The table has 53 codes (28 `[]`, 18 `[a]`, 5 `[r]`, 1 `[a,b,c]`, 1 `[r,a]`), l6-60; l61 is blank.

## Host part

`why` is `unknown` (the helper's result.json). The host walks it and passes per-level arrays; `judge.mjs` `flatten` is
that host. Level d + 1 is read only when level d has an inner; at most 4 levels.

- `obj_ok[d]`: a non-null, non-array object whose `code` is a string; `codes[d]` that code (else `''`)
- `has_inner[d]`: `inner !== undefined` (so `inner: null` counts as present, as in Lair)
- `arg_ok[3d+k]` / `arg_vals[3d+k]` for a / b / c: `args` is a non-null, non-array object, the name is an own
  property, the value is a string

## Formatter

Lair calls `text(key, params)`, the caller's dictionary. The port uses one fixed formatter, and the judge's `text` is
the same one, so the Lair function itself is judged as written: the key `settingsPanels.update.why.<code>`, then
`|name=value` for each name of the code's table entry in the table's order, where `r` is the inner text. Example:
`failedKept` with an inner `appFileMissing` gives
`settingsPanels.update.why.failedKept|r=settingsPanels.update.why.appFileMissing|a=<inner a>|a=<outer a>`.

The builder writes all heads top-down (`prefix + code`, then `|r=` when the level has an inner), then the args from
the deepest level up. This works because `r` is the first name in every set that has it.

## Contracts

- `max_depth` is 3. The check loop runs over indexes 0..2; a value whose levels 0, 1, 2 all have an inner (depth 4) is
  `None` (entry ensures).
- inner iff `r` is named: `level_ok` ensures the exact rule (`wants_inner(set) == has_inner` and each named arg is ok).
- a result means level 0 is an object with a string code, the inner chain is objects down to a level without inner,
  and the text is at least the 26-byte prefix long (entry ensures).
- `why_set` is in -1..4. Table membership is not stated in a contract (string compare is not usable in contracts); the
  judge covers it, including `__proto__`, `toString`, `constructor`, `hasOwnProperty`, `valueOf`.

## Differences from Lair

- Intent: the `text` callback is the fixed formatter above (both sides). The params object is gone; for `failedKept`
  Lair's object gets `a` before `r`, but the formatter goes by the table order, so this does not show.
- Bug / accident: none found. 0 unexplained differences.

## Run

```
python3 bench/l3/updwhy/run.py --only cases     # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/updwhy/run.py --only mutants   # root.pruv mutants on rs/rust
python3 bench/l3/updwhy/run.py --only perf      # M and L cells vs hand (smoke)
```

`cases` needs Node 26 and the Lair checkout (`git show 17101ad5:<file>`), or `--lair-copy DIR` holding the two files
at that commit under their `src/...` paths. The compiler is `PRUVC_RS` or `pruvc-rs/target/release/pruvc`. Outputs go
to `work/`, which is ignored. Every run also checks the structure: the fn names in `root.pruv` and in hand, in order.

The judge runs 90 lines in 2 ranges of 2 files (update-why.ts l3-37, app-update.ts l6-60; the import line is not
copied). Each range is asserted by line number, first line and sha256 prefix. Node strips the types.

Cases are JSON texts of `why` (seed 1): non-objects, unknown and prototype codes, and for every code a minimal value,
missing / non-string / empty args, inner missing / `null` / unwanted, chains of depth 2-4, 14 texts (empty, `|`, `=`,
`|r=x`, emoji, NUL, quotes, ...) as args, plus 4000 random chains (depth 1-4, 40% with one bad shape or an extra
key / arg).

Perf pools: 1000 chains, every code in turn, depth 1-4, every 10th with a bad shape; args 16 bytes (M, 10,000 calls)
and 1,024 bytes (L, 1,000,000 calls). Depth-4 chains are `None` by the depth rule, so about 27% of a pool is `None`.

## Results (2026-12-05)

- Structure: 12 fns, same names in the same order.
- Cases (Mac; the PC lane answered busy, exit 91): 5266 cases, 3464 texts (1820 distinct), 1802 undefined. rs/rust 0
  and rs/llvm 0 unexplained differences.
- Mutants (Mac, rs/rust): 14/14 killed (7 rejected by the contracts, 7 detected by the cases).
- Perf: smoke, loaded (Mac, load average 5-8 falling from 30, 11 rounds). Smoke only, counted in REMEAS-n.
  Allocations equal in every cell.

| back end | cell | Pruv ns | hand ns | ratio |
|---|---|---|---|---|
| rs/rust | M | 1595417 | 1652125 | 0.97 |
| rs/rust | L | 269250792 | 254122666 | 1.06 |
| rs/llvm | M | 1679959 | 2158250 | 0.78 |
| rs/llvm | L | 266527083 | 255127083 | 1.05 |

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 1.3-1.7 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | why cell=L | 1.011 (0.998-1.036) | noise band (over median) |
| rs/rust | why cell=M | 1.017 (0.992-1.028) | noise band (over median) |
| rs/llvm | why cell=L | 0.939 (0.929-0.956) | at or under hand |
| rs/llvm | why cell=M | 0.953 (0.914-0.964) | at or under hand |
