# LMAP-CQ: auto-continue text: `AUTO_CONTINUE_TEXT` and `autoContinueText` (Lair @ f5eacd9d)

The message the app sends to the engine when it continues a request by itself because the work card still has work
left: a head with `round/AUTO_CONTINUE_MAX`, the deliverable, the done conditions, the verification items still
planned (only when one exists), and a fixed tail, in Korean or English.

Hand Rust came first (`hand/contintext.rs`). Pruv follows with the same 10 fns in the same order (`root.pruv`). The judge
is Node running the Lair lines themselves.

## Pieces (Lair commit f5eacd9d)

| Lair lines | what | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/shared/request-budget.ts` 93 | `export const AUTO_CONTINUE_MAX = 2` | `auto_continue_max() -> i64` (a fn, LMAPAL-G2) |
| `src/backend/auto-continue.ts` 130-142 | `AUTO_CONTINUE_TEXT`, an `EngineTextEntry` table (head fn, deliverable, done, planned, tail) | one fn per entry taking the language code (0 ko, 1 en): `head_text`, `deliverable_label`, `done_label`, `planned_label`, `tail_text` |
| `src/shared/engine-text.ts` 44, 54-58 | `EngineTextEntry`, `engineText` (`entry[language] ?? entry.ko ?? entry.keep`) | the `lang` code; both entries have ko and en, so the lookup is `lang == 1` → en else ko |
| `src/backend/auto-continue.ts` 145-151 | `autoContinueText(card, round, language)` | `auto_continue_text(deliverable: str, done: Vec<String>, verify_labels: Vec<String>, verify_planned: [bool], round: i64, lang: i64) -> String` |
| — | the push guard | `text_max()` (2^40, the catalog string push cap), `push_text` (skip a push that would cross it), `push_item` (`"\n- "` + a line) |

The host keeps:
- the language map: `'ko'` → 0, anything else → 1 (the caller at auto-continue.ts l119 only sends `ko` or `en`);
- `WorkCard` per field (LMAPAM-P1: no `Vec` of records): `card.deliverable`, `card.done`, and `card.verify ?? []`
  flattened into labels and planned flags (`status === 'planned'`). An absent `verify` and `[]` give the same text.

Port notes:
- One builder pass in the TS order instead of `[...].join('\n\n')` with `filter` / `map` / spread. The planned block's
  header is pushed at the first planned item. `done.map(...).join('\n')` of an empty list is `''`, so the done block is
  then `label + ":\n"`: the port pushes the `"\n"` after the loop when `done` is empty.
- `round` is pushed with `string_push_int`, the decimal of the i64. JS formats the number the same for |round| < 2^53;
  the cases stay in that range (round is 1 or 2 in Lair).
- `push_text` skips a push that would make the text longer than 2^40 bytes (the precondition of the catalog push). No
  work card reaches that; hand Rust has the same guard so the structure stays the same.
- `[bool]` next to two `Vec<String>` params is accepted on rs/rust and rs/llvm (no GAPS row needed).

## Run

```
python3 bench/l3/contintext/run.py --only cases     # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/contintext/run.py --only mutants   # root.pruv mutants on rs/rust
python3 bench/l3/contintext/run.py --only perf      # M and L cells vs hand (smoke)
```

`cases` needs Node 26 and the Lair checkout (`git show f5eacd9d:<file>`), or `--lair-copy DIR` holding the three files
at that commit under their `src/...` paths. The compiler is `PRUVC_RS` or `pruvc-rs/target/release/pruvc`. Outputs go
to `work/`, which is ignored. Every run also checks the structure: the fn names in `root.pruv` and in hand, in order.

The judge (`judge.mjs`) runs 30 lines in 4 ranges of 3 files. Each range is asserted against the file at f5eacd9d by
line number, first line and sha256 prefix. Imports are not copied (`WorkCard` and `EngineLanguage` are types).

Case format: `T <ko|en> <round> <deliverable> <done> <verify>`. A text is `-` for `''`, else the hex of its UTF-8 bytes;
a list is `.` when empty, else texts joined by `,`; verify is `~` when absent, `.` when empty, else `<p|d|s><text>`
items (planned / done / skipped). Generated: 11 rounds (0, ±1, 2, 3, 10, 100, ±2^31, ±(2^53-1)), 20 texts (empty,
spaces, newlines, `- dash`, `:`, emoji, U+2028, NUL, quotes, tab, ...), the cross of 5 done lists × 9 verify lists, in
both languages, plus 3000 random cards (seed 1).

Perf cells (`auto_continue_text`, round and language alternate per call): M = 10 done + 5 verify ×20000, L = 10,000
done + 10,000 verify ×20.

## Results (2026-12-05)

- Structure: 10 fns, same names in the same order.
- Cases (PC Linux lane): 3192 (ko 1543, en 1649), 3113 distinct texts. rs/rust 0 and rs/llvm 0 unexplained differences.
- Mutants (PC Linux lane, rs/rust): 17/17 killed (8 rejected by the contracts, 9 detected by the cases).
- Perf: smoke, loaded (Mac, load average 34-37, 7 rounds). Smoke only, counted in REMEAS-n. Allocations equal in every
  cell.

| back end | cell | Pruv ns | hand ns | ratio |
|---|---|---|---|---|
| rs/rust | M | 6441042 | 5913500 | 1.09 |
| rs/rust | L | 2006084 | 2555958 | 0.79 |
| rs/llvm | M | 4997084 | 5463125 | 0.92 |
| rs/llvm | L | 2407750 | 1998209 | 1.21 |

## Perf (PC Linux, REMEAS-4, K=5) — superseded by REMEAS-8 below

Measured 2026-12-05, tree 24f89df0, `run.py --only perf --rounds 15`; WSL 1-min load 16.6-19.3 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | text cell=L | 1.036 (1.006-1.053) | over hand in every run |
| rs/rust | text cell=M | 1.171 (1.161-1.194) | over hand in every run |
| rs/llvm | text cell=L | 0.837 (0.823-0.889) | at or under hand |
| rs/llvm | text cell=M | 0.579 (0.574-0.591) | at or under hand |

## Perf (PC Linux, REMEAS-8, K=5)

Measured 2026-12-06 on main 6e47e545, perf mode of run.py with 15 rounds; WSL 1-min load 0.0-0.1 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | text cell=L | 1.040 (1.002-1.083) | over hand in every run |
| rs/rust | text cell=M | 1.213 (1.201-1.223) | over hand in every run |
| rs/llvm | text cell=L | 0.852 (0.840-0.866) | at or under hand |
| rs/llvm | text cell=M | 0.570 (0.559-0.587) | at or under hand |
