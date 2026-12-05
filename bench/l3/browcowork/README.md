# browcowork (LMAP-FB)

Port of the decision half of Lair `src/backend/browser-cowork.ts` at commit **67a8cfa4** (`/Users/spica4345/Projects/lair`),
with the tables of `src/shared/browser-origins.ts` / `src/shared/schedule-lists.ts` and the step limits of
`src/backend/browser-tools.ts:26-27`. The promise plumbing (handoff, takeover, approval exchange, waits), `safeStepUrl`,
`writeStepImage`, `randomUUID`, `Date.now`, `createBrowserWait`, `setProgress`, the notice text and i18n stay on the host.

Change from the earlier browserrisk port (657ef63e): at 67a8cfa4 `BROWSER_ALWAYS_ASK_RISKS` is an empty set, so payment
follows the site setting like every other risk (`always_ask` is `false`; the judge runs the exact Lair lines).

| Pieces | TS (line) | Pruv (`root.pruv`) and hand Rust (`hand/browcowork.rs`), same shape |
|---|---|---|
| step limits | browser-tools.ts 26-27 | `step_limit()` 200, `step_image_limit()` 60 |
| pushBrowserStep | 40 | `step_push(dropped, images: Vec<bool>, has_image) -> [n, dropped, image]` (n 0 = dropped; image 0 none / 1 kept / 2 'limit') |
| siteRisks | 95 | `always_ask`, `passes`, `is_site`, `site_risks(risks, modes) -> Vec<i64>` (two walks) |
| cleanFiles | 101 | `tail_start`, `file_name(path)` (one backward walk + 200-unit cut), `files_keep(names) -> kept indices (<= 5)`, `file_bytes(kind, v)` |
| clip / ratio / size | 113-116 | `unit_size`, `cut_end` (UTF-16 units counted from UTF-8 lead bytes), `clip_text`, `clip_max(field)`, `clip_field`, `rect_kept`, `image_size` |
| cleanFill | 118 | `fill_codes(part, kinds_ok, kinds, count_kind, count, section, index_kind, index) -> [] or [part, count, section, index, kinds...]` (`[bool; 12]` seen table) |
| handoffReasonLabel | 150 | `reason_label(reason)`: one walk to the first LF, `\d{4,}` runs -> `••••`, stop at 80 units |
| currentSiteRisks / actionScope | 214, 223 | `site_count(modes_ok, ..)`, `remember_flag`, `action_scope -> 0 once / 1 project` |
| approveAction grant check | 237 | `can_grant(op, token)` (grantable op, token 1..200 units) |
| approveAction risk cleaning | 251-262 | `risks_clean(risks)` (`[bool; 8]` seen, empty -> [unknown]), `target_kept(has_target, op)`, `files_for(op)`, `clip_field` per card field |

Codes: risk payment 0 delete 1 send 2 account 3 submit 4 unknown 5 credential 6 upload 7; mode ask 0 site 1 allow 2;
op click 0 press 1 type 2 dialog 3 fill-login 4 fill-code 5 fill-profile 6 upload 7; part login 0 code 1 profile 2;
section shipping 0 billing 1 named 2 none 3; profile kinds in `BROWSER_PROFILE_KINDS` order; -1 = not in the table.
Host prep (judge.mjs does it the host's way): strings not in a table -> -1; non-strings -> ""; numbers -> kind 1 and
the value clamped to i64 when an integer (count, index) or finite truncated (sizes), else kind 0; `modes_ok` false when
`riskModes` threw. Step 0 table: work/lmapfb/NOTES.md.

| File | |
|---|---|
| `root.pruv`, `pruv.json` | the Pruv port |
| `hand/browcowork.rs` | hand Rust, written first, the shape reference |
| `judge.mjs` | Node judge: exact Lair lines (LMAP-O form), host prep, spec and lair answer per case |
| `harness.rs` | `cases <file>` prints `hand|pruv` per case; `perf <rounds> <n>` times both lanes |
| `run.py` | cases (fixed boundaries + random, judged), mutants, smoke perf |

Run:

```
python3 bench/l3/browcowork/run.py --only cases          # git show 67a8cfa4 from /Users/spica4345/Projects/lair
python3 bench/l3/browcowork/run.py --only mutants
python3 bench/l3/browcowork/run.py --only perf [--calls 100000] [--rounds 9]
python3 bench/l3/browcowork/run.py --only cases --lair-copy DIR   # DIR holds the 4 files at 67a8cfa4 (lanes without the Lair repo)
```

Both back ends (rs/rust, rs/llvm) run each time. On rs/llvm the int / bool lists are `PruvOwned<i64>` /
`PruvOwned<bool>` and strings `PruvOwned<u8>`; the harness reads them through `as_slice()` (run.py's `@OUTIMPL@`).

## Judge

`judge.mjs` cuts 18 pieces (72 lines) from the 4 files (tables, step limits, `pushBrowserStep`, `siteRisks`,
`cleanFiles`, `clip`..`size`, `cleanFill`, `handoffReasonLabel`, `grantable`, `currentSiteRisks`, `actionScope`, the
grant check run and the risk cleaning run of `approveAction`); run.py checks each is a run of consecutive Lair lines.
The pieces load three times: lair (as is); half (each UTF-16 `slice` cut drops a lone high surrogate at its end, 3
sites); spec (half plus `Math.round(` -> `Math.trunc(`, 2 sites). Each case prints `spec \t lair \t KD tag \t harness
line`; the ports must equal spec.

Cases (seed 1): 364 fixed (image counts 59/60/61 in records of 0..201 steps; tokens of 199/200/201 units with an emoji
at the edge; each card field at its cap ±1 with ASCII / Hangul / emoji; file names at 200/201 units, trailing `/`,
11 rows; counts -1/0/30/31/2^53/1.5/NaN/'3'/-0 × index 0/1/20/21/2.0/1.5/undefined/-0; sizes NaN / ±Inf / ±0.5 /
99999.5 / 100000 / 100001 / 1e300; reason labels with 3/4-digit runs, LF, emoji at 80; every mode table shape) +
4000 random: S 629, A 777, F 650, G 1686, Z 234, L 388.

## Behaviour split (intent / bug / accident)

- Intent: a record holds at most 200 steps and 60 images (later steps are dropped, later images replaced by
  `noImage: 'limit'`); a step is remembered per site only when every risk passes and some risk is in `site` mode; the
  project scope needs a `project` request, a remembered action and a cwd; approval card fields are clipped to fixed
  sizes; unknown risks collapse to `unknown`; fill requests keep known kinds once, count 0..30, index 1..20;
  handoff labels show one line, mask 4+ digit runs, 80 units.
- Bug (ported fixed, KD rows): `slice(0, max)` can end on a lone high surrogate (KD-1); `Math.round` of a fractional
  size (KD-2: sizes are integer pixels / bytes on every real path; the port takes integers).
- Accident (kept): payment is no longer always asked (empty set at 67a8cfa4); `kinds.slice(0, 12)` after dedup is a
  no-op; `\d` is ASCII only in JS, as in the port; a non-string file name and an empty one are both skipped.

## Known differences (KD)

| KD | Where | Lair | Port (spec) | Cases |
|---|---|---|---|---|
| KD-1 | `clip`, file name, `handoffReasonLabel` | `slice` may end on a lone high surrogate (U+FFFD when encoded) | the whole pair is dropped | 275 (+22 with KD-2) |
| KD-2 | `size()`, cleanFiles size | `Math.round` of a fractional finite number | truncated by the host (integer sizes) | 52 (+22 with KD-1) |

## Results (2026-12-05)

| Check | rs/rust | rs/llvm |
|---|---|---|
| verify + compile | ok | ok |
| cases (4364, PC Linux lane and Mac) | 0 unexplained differences, hand and Pruv | 0 unexplained differences |
| mutants | 21/21: 3 detected by cases (image-limit-gt 10, fill-no-dedup 429, risks-no-dedup 199), 18 rejected by the verifier | 21/21, same |

Contracts pin the boundary values exactly (constants; `step_push` all three cells at 200; `clip_max` every field;
`file_bytes` / `image_size` every clamp; `fill_codes` count / section / index cells; `can_grant` the 200-unit edge on
ASCII; `passes` / `is_site` / `target_kept` / `files_for` / `rect_kept` / `is_digit` as equalities). Each list or text
result also has a non-empty ensures that fails an always-empty body: `site_risks` all-site -> full length,
`remember_flag` / `action_scope` all-site -> true / 1, `risks_clean` first in-table risk first, `files_keep` a good
first name -> index 0, `file_name` / `clip_text` / `clip_field` / `reason_label` non-empty in -> non-empty out.

## Structure vs hand

| | hand | Pruv |
|---|---|---|
| fns (names, order) | 39, same list and order | same |
| loops | 13 `while` | same |
| branches | same `if` / `else if` chains | same |
| tables | `[bool; 8]` / `[bool; 12]` seen tables, `Vec<i64>` results | same (`vec_new` / `vec_push`) |

Structure diff = 0 (Rust tail and `if` expressions are `return` / `let mut` + `if` in Pruv).

## Perf (smoke, loaded)

Mac, load average 6-16, median of 9 rounds of 100,000 calls. `step` = `step_push` over a 199-step record that holds an
image on every step (the largest record that still takes a step); `clip` = `clip_text(.., 500)` over 64 texts around
the cap; `fill` = `fill_codes` over 64 generated tuples.

| Cell | rs/rust ratio Pruv / hand | rs/llvm ratio | allocs Pruv / hand |
|---|---|---|---|
| step_push L 100,000 | 0.955 | **3.658** | 100000 / 100000 |
| clip_text L 100,000 | 0.946 | 1.092 | 100000 / 100000 |
| fill_codes L 100,000 | 0.968 | 0.861 | 259376 / 259376 |

rs/llvm step is >= 1.5x (same source is 0.955 on rs/rust): the rs/llvm entry calls `pruv_check_bool` over every
element of the `Vec<bool>` per call and the count loop stays scalar. GAPS row proposed in work/lmapfb/NOTES.md
(LMAPFB-P1). The other cells: smoke only, counted in REMEAS-2.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | clip calls=100000 | 0.942 (0.931-0.949) | at or under hand |
| rs/rust | fill calls=100000 | 0.825 (0.813-0.832) | at or under hand |
| rs/rust | step calls=100000 | 0.856 (0.848-0.897) | at or under hand |
| rs/llvm | clip calls=100000 | 1.217 (1.198-1.247) | over hand in every run |
| rs/llvm | fill calls=100000 | 0.668 (0.660-0.695) | at or under hand |
| rs/llvm | step calls=100000 | 0.233 (0.225-0.320) | at or under hand |
