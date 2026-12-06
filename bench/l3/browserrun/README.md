# browserrun

The browser_run step validation, tab chaining and result text assembly of Lair `src/backend/browser-run.ts` at commit
**8bd72631** (Pruv base `2e90513a`), in hand Rust and in Pruv with the same structure. Byte positions are `u8` / `usize`.
Object checks and argument copying stay on the host, which passes verified facts as arguments. The tool set is a fixed
string comparison; results and errors are codes. The async call, abort signal, localized texts and images are host work.
The result line array is a single string builder.

| Entry | Lair `src/backend/browser-run.ts` |
| --- | --- |
| `first_line` | 17, 29-33. First line, 200 UTF-16 units, then an ellipsis |
| `list_code` | 37. 1-12 steps; limit from `browser-tools.ts:41` |
| `batch_tab_code` | 38-39. Batch tab presence, type, length |
| `step_code` | 13, 43-59. Step shape, blocked tool, known tool, argument shape, parse order |
| `probe_tab` | 19, 57. Batch tab or `pending-tab` for later steps |
| `run_tab` | 70-71. Own tab, previous reply tab, batch tab |
| `outcome_continues` | 15, 83. Continue on a structured `done` / `navigated` outcome |
| `head_code`, `result_failed` | 93-100. Cancel first, then ran / error state |
| `run_text` | 85-98. Summary, events, not-run steps, last reply body |

The Rust harness replays tool lookup, argument parsing, scripted replies and cancel. The Node judge compares the pinned
source line by line and runs the real `runBrowserSteps` body with TypeScript annotations stripped. English texts come from
`src/shared/engine-text-browser-results.ts:772-794`. `byte_units` and the capped string appends follow
`bench/l3/browserquote`.

## Run

From the repository root. Put the Lair copy inside the work tree for the Linux gate.

```sh
mkdir -p bench/l3/browserrun/lair-copy/src/backend
git -C /Users/spica4345/Projects/lair show 8bd72631:src/backend/browser-run.ts \
  > bench/l3/browserrun/lair-copy/src/backend/browser-run.ts

bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C "$PWD" -- 'python3 bench/l3/browserrun/run.py --lair-copy bench/l3/browserrun/lair-copy --only cases'
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C "$PWD" -- 'python3 bench/l3/browserrun/run.py --lair-copy bench/l3/browserrun/lair-copy --only mutants'
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C "$PWD" -- 'python3 bench/l3/browserrun/run.py --lair-copy bench/l3/browserrun/lair-copy --only perf --rounds 3'
```

If the gate returns 90, run the same Python commands locally; set `PRUVC_RS`, `RUSTC`, `CLANG` as needed. Delete
`lair-copy/` afterwards.

## Known differences and contracts

- `first-surrogate` (LMAPKJ-C1). When the 200th UTF-16 unit splits a surrogate pair, the original keeps a lone high
  surrogate. The UTF-8 port drops the whole scalar and appends the ellipsis. Node computes both results to confirm the
  difference; the final full body is compared as is.
- All 10 public entries have an `ensures` an empty result cannot satisfy: identity for short newline-free text, steps 1
  and 12 accepted and 0 and 13 rejected, ASCII tab length 200 vs 201, validation priority and branch codes. `run_text`
  proves the prefix and at least 4 bytes per tool when 0 steps ran, and pins 6 bytes for one unrun step with an empty
  tool name.
- LMAPKF-C1 family (contract gap). The exact first line and clip position of long text, the exact UTF-16 boundary of a
  non-ASCII batch tab, and the full content and order of result numbers, event lines and body are checked in Node. The
  `run_text` entry requires at most 12 steps, a per-ran-step event count array and a header 76 bytes under the string cap.

## Results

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
