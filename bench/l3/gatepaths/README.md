# gatepaths (LMAP-UP, LMAP-YR): request gate decisions and path hide / reveal

Port of the pure half of Lair `src/host/request-gate.ts` at commit `dc75b4738`
(`dc75b47387aa08588e86098859d61bbf3e1d59a4`): the AI sender title clip
(`takeAiSender`), `outsideRecordsRefused`, `readAction`, the remote channel grade table (`REMOTE_CHANNEL_GROUPS`),
the registered-channel check, the AI app-action remote-only checks (`REQUEST_POLICY`, `AI_APP_CHANNEL_GRADES`,
`REMOTE_BROWSER_VIEW_ACTIONS`), the participant path keys (`CONTENT_KEYS`, `PATH_KEY`), `virtualRoot`,
`hideRoots` / `hideProjectPaths` / `revealProjectPaths` per string, and `isProjectRoot`.
Not ported (host): the JSON `walk`, the deps callbacks, `gateRefusal` Error building, async plumbing, the sender / page
Maps. `raised`, `changes_raised`, `browser_view`, `prevent_sleep_set` arrive as flags (the judge computes them with the
real request-raise functions). Non-string request kinds and `__proto__` keys are not modelled.

- `hand/gatepaths.rs`: hand Rust first (`u8` / `usize` walks). `root.pruv`: same fns, same order (61 fns, 22 pub),
  verified on rs/rust and rs/llvm. `harness.rs`: lane trait (hand / Pruv), cases and perf. `judge.mjs`: runs the exact
  Lair lines (39 pieces, 232 lines). `assemble.py` cuts them by line number and checks each piece by sha256.
- Shapes: `Group`, `Verdict` and `Access` enums, `host_admin_level -> Option<Access>`, usize table walks, u8 bytes.
  The view table holds 70 kinds of 309 policy kinds (new at this pin: `recovery-read`, now `view`, before `change`).
- One structure note: the `longer_first` comparator returns `i64` in Pruv (`vec_sort_by`, SPEC R-6z2-5) and `Ordering`
  in hand Rust; names and order are the same.
- Redesigns: UTF-16 `.length` for the root sort is computed from UTF-8 bytes; regexes are byte scanners;
  `split(root).join(virt)` is a byte replace-all; roots are `Vec<Root>` stable-sorted with `vec_sort_by`.
- Known difference KD-1: a JS slice can leave a lone high surrogate; hand and Pruv drop the whole char (judge strips
  it and counts it, 20 hits).

## Run

```
PRUVC_RS=<release pruvc> python3 bench/l3/gatepaths/run.py
python3 bench/l3/gatepaths/run.py --only cases|mutants|structure|perf [--random N] [--lair-copy DIR]
```
`--lair-copy DIR` holds `src/host/request-gate.ts` and its imports at `dc75b4738` (untracked).

## Result (dc75b4738, LMAP-YR)

- cases (Mac, default size): 110420 on rs/rust and rs/llvm, 0 unexplained differences (7500 of them fixed odd-input
  cases; KD-1 20 hits).
- mutants: 37/37 killed. Structure: 61 fns, 22 pub, diff vs hand = 0.

## Perf smoke (dc75b4738, PC Linux WSL, tree 585a04ca + LMAP-YR, 9 alternating rounds, medians; ratio = Pruv / hand)

| cell | calls | rs/rust | rs/llvm | allocs (Pruv = hand) | peak heap B (Pruv = hand) |
|---|---|---|---|---|---|
| hide_M | 2000 | 0.702 | 0.808 | 190000 | 70303 |
| hide_L | 200 | 0.694 | 0.776 | 19000 | 701803 |
| reveal_M | 4000 | 1.017 | 0.967 | 4736000 | 764 |
| verdict_tiny | 20000 | 1.077 | 1.246 | 560000 | 10 |
| keys_tiny | 40000 | 1.040 | 0.838 | 0 | 0 |
| vroot_tiny | 40000 | 0.918 | 0.608 | 40000 | 53 |
| clip_tiny | 40000 | 1.030 | 0.989 | 40000 | 66 |
| proot_tiny | 100000 | 0.923 | 1.076 | 0 | 0 |

Cells over 1.0x have their own rows in GAPS (LMAPYR-P1..P6).

## History: b5bfc4fc3, i64 codes and loop counters (LMAP-UP)

- cases: 104708, 0 unexplained differences. mutants: 34/34 killed. Structure: 61 fns, 22 pub, diff 0.

### Perf smoke (PC Linux WSL, 9 alternating rounds, medians; ratio = Pruv / hand)

| cell | calls | rs/rust | rs/llvm | allocs Pruv/hand (rust / llvm) |
|---|---|---|---|---|
| hide_M | 2000 | 0.875 | 0.807 | 190000/190000 / 192000/190000 |
| hide_L | 200 | 0.824 | 0.836 | 19000/19000 / 19200/19000 |
| reveal_M | 4000 | 1.013 | 1.024 | 4736000/4736000 / 4992000/4736000 |
| verdict_tiny | 20000 | 1.083 | 1.142 | 560000 both |
| keys_tiny | 40000 | 1.034 | 0.756 | 0 |
| vroot_tiny | 40000 | 1.033 | 1.737 | 40000 / 80000 vs 40000 |
| clip_tiny | 40000 | 1.001 | 0.988 | 40000 |
| proot_tiny | 100000 | 1.332 | 1.139 | 0 |

Peak heap equals hand except vroot_tiny rs/llvm (102/53 B). vroot_tiny rs/llvm: the extra alloc is the harness copy of
the owned result (`own()` PruvOwned -> String), the same boundary on hide / reveal (+2000 / +256000 allocs).
The channel_group smoke cell was not built (tiny verdict cell covers the table).
