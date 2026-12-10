# browserrun

The browser_run step validation, tab chaining, stop rules and result text assembly of Lair `src/backend/browser-run.ts`
at commit **dc75b4738** (LMAP-ZG; first port 8bd72631), in hand Rust and in Pruv with the same structure. Kinds and
verdicts are enums, missing values are `Option`, byte positions are `u8` / `usize`. Object checks and argument copying
stay on the host, which passes verified facts as arguments. The async call, abort signal, localized texts and images are
host work. The result line array is a single string builder.

Changes since 8bd72631: a continuing step whose reply carries a site-access verdict (`blocked`, `challenge`, `login`,
`rate_limited`; not `unknown`) stops the batch unless it is the last step, and the head gets one more line naming that
step.

| Entry | Lair `src/backend/browser-run.ts` |
| --- | --- |
| `first_line` | 19, 31-35. First line, 200 UTF-16 units, then an ellipsis |
| `list_ok -> bool` | 43. 1-12 steps; limit from `browser-tools.ts:41` |
| `batch_tab_error(ArgKind, &str) -> Option<BatchTabError>` | 44-45. Batch tab presence, type, length |
| `step_error -> Option<StepError>` | 13, 50-65. Step shape, blocked tool, known tool, argument shape, parse order |
| `probe_tab -> Option<ProbeTab>` | 21, 63. Batch tab or `pending-tab` for later steps |
| `run_tab -> Option<TabSource>` | 79-80. Own tab, previous reply tab, batch tab |
| `step_verdict(Option<Outcome>, Option<PageAccess>, is_last) -> StepVerdict` | 15, 17, 89-92. Next, halt, or access stop |
| `head_of -> Head`, `result_failed` | 100-101, 105. Cancel first; the host keeps the access-stop step as `Option<usize>` |
| `run_text(head, steps: Vec<StepLine>, ran, not_run, last_header)` | 97-99, 104. Summary, events, not-run steps, last reply body |

Structure: the same 18 functions, names and order, in `root.pruv` and `hand/browserrun.rs` (run.py checks it); 0
differences.

The Rust harness replays tool lookup, argument parsing, scripted replies and cancel. The Node judge reads the pinned
ranges by line number, checks the sha256 of each and runs the real `runBrowserSteps` body with types stripped by Node.
Result texts come from `src/shared/engine-text-browser-results.ts:776-794` and
`src/shared/engine-text-browser.ts:34-37`. `byte_units` and the capped string appends follow `bench/l3/browserquote`.

## Run

From the repository root. `LAIR_REPO` overrides the Lair checkout (default `~/Projects/lair`).

```sh
python3 bench/l3/browserrun/run.py --only cases
python3 bench/l3/browserrun/run.py --only mutants

# PC Linux gate (it has no usable Lair checkout, so copy the four pinned files first)
python3 /Users/spica4345/Projects/pruv/work/gapfix14c7/prep_lair_copy.py bench/l3/browserrun
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C "$PWD" -- 'python3 bench/l3/browserrun/run.py --only cases --lair-copy bench/l3/browserrun/gapfix14c7_lair'
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C "$PWD" -- 'python3 bench/l3/browserrun/run.py --only perf --rounds 7 --lair-copy bench/l3/browserrun/gapfix14c7_lair'
```

Delete `gapfix14c7_lair/` afterwards. If the gate returns 90, run the same Python commands locally.

## Known differences and contracts

- `first-surrogate` (LMAPKJ-C1). When the 200th UTF-16 unit splits a surrogate pair, the original keeps a lone high
  surrogate. The UTF-8 port drops the whole scalar and appends the ellipsis. Node computes both results to confirm the
  difference; the final full body is compared as is.
- A lone surrogate in an input text stays host-side (the module takes a Rust `str`).
- Every entry keeps an `ensures`: identity for short newline-free text, 1-12 steps, ASCII tab length 200 vs 201,
  validation priority, tab priority, which outcomes continue, when the access stop happens, head priority. `run_text`
  proves the prefix and at least 4 bytes per step when 0 steps ran, and pins 6 bytes for one unrun step with an empty
  tool name.
- Dropped with the i64 codes: the range ensures (`result == 0 || result == 1`, `0 || 2`, `0 || 1 || 2`); the enum and
  `bool` result types carry them. `run_text` no longer requires a text count or event count array, since each
  `StepLine` holds its own.
- LMAPKF-C1 family (contract gap). The exact first line and clip position of long text, the exact UTF-16 boundary of a
  non-ASCII batch tab, and the full content and order of result numbers, event lines and body are checked in Node. The
  `run_text` entry requires at most 12 steps, `ran` within them and a head 76 bytes under the string cap.

## Results (dc75b4738)

seed 1, `--random 3000`, 2026-12-10:
- cases: 4,371 (boundary 319, random 2,428, first-surrogate 574, fixed 1,050), 0 unexplained differences for hand and
  Pruv on rs/rust and rs/llvm (Mac and PC Linux). The 8bd72631 port had 3,210.
- mutants: 15 of 15 killed on each back end (12 by proof, 3 by output; Mac).
- perf smoke (PC Linux, tree 233b1273 + this change, load 0.5, median of 7 alternating processes; Pruv / hand). Max RSS
  is equal in every cell.

| cell | rs/rust time | rs/llvm time | allocs, peak heap | GAPS rows |
|---|---|---|---|---|
| first_line L | 1.446x | 0.983x | equal | LMAPZG-P1 |
| run_text M | 1.181x | 1.058x | llvm: allocs 24 vs 9 (2.667x), peak 1.123x | LMAPZG-P2, P5 |
| run_text L | 1.472x | 1.023x | llvm: allocs 27 vs 12 (2.250x), peak 1.015x | LMAPZG-P3, P6 |
| step_error tiny | 1.092x | 1.133x | none | LMAPZG-P4, P7 |
| step_verdict tiny | 0.995x | 1.008x | none | LMAPZG-P8 |

  rs/llvm allocation cells over 1.5x: the generated bindings collect a view Vec of the steps, and one of each step's
  events, on every `run_text` call.

## History: 8bd72631 port (i64 codes)

Base seed 1, 3,210 cases on the PC Linux gate (exit 0): boundary 208, random 2,269, first-surrogate 733.

| Backend | hand Rust | Pruv | Unexplained differences | Mutants killed |
| --- | ---: | ---: | ---: | --- |
| rs/rust | 3,210/3,210 | 3,210/3,210 | 0 | 10/10 (proof 8, output 2) |
| rs/llvm | 3,210/3,210 | 3,210/3,210 | 0 | 10/10 (proof 8, output 2) |

### Smoke, PC Linux, median of 3 rounds

Ratio is Pruv / hand Rust. Allocations include reallocations and are equal on both sides.

| Cell | rs/rust ns (hand / Pruv) | ratio | rs/llvm ns (hand / Pruv) | ratio | allocs per call |
| --- | ---: | ---: | ---: | ---: | ---: |
| `first_line` L | 3,911 / 3,506 | 0.90x | 4,035 / 3,366 | 0.83x | 2 |
| `run_text` M | 9,224 / 10,978 | 1.19x | 15,319 / 11,345 | 0.74x | 9 |
| `run_text` L | 88,531 / 103,202 | 1.17x | 110,409 / 114,064 | 1.03x | 12 |
| `step_code` tiny | 3 / 3 | 1.08x | 2 / 3 | 1.34x | 0 |

A Mac smoke run (delegate worker) gave 0.96x-1.01x for `run_text` and 1.33x / 1.02x for `step_code` tiny. No cell is at
or above 1.5x. Both sizes of `run_text` use a by-value string builder (LMAPJW-P1, LMAPIS-P1); no byte array grows one
byte at a time (LMAPIK-P1 shape absent). `step_code` tiny is a LMAPJE-P1 family small-call cell. The cells above 1.0x
are smoke only, owed to REMEAS-n under quiet load. `lair-copy/`, `.check/` and `.run-*/` are removed; no `/tmp` copies.
