# Lair engine status and locate diagnostics

Hand Rust and Pruv ports of Lair commit `8bd72631`. Both ports use the
same function order, branches, loops, borrowed inputs, and allocation sites.

| Lair file and lines | Port | Host responsibility |
| --- | --- | --- |
| `src/renderer/first-run.ts` 31–39, 42 | `badge_kind`, `badge_code` | Resolve the label key with `shellText`. |
| `src/renderer/first-run.ts` 45 | `engine_wide` | Use the result when rendering account rows. |
| `src/renderer/first-run.ts` 76–84, 89–92 | `installing_label`, `engine_state_label`, `engine_badge` | Project the install object and resolve the label with `shellText`. |
| `src/renderer/first-run.ts` 94–100 | `detail_code` | Call `startText` or `wireLocal`. |
| `src/backend/engine-choice.ts` 53–65 | `locate_flags` | Handle absent choice, read the `lineWires` map, and assemble the view. |
| `src/backend/engine-choice.ts` 82, 87–96 | `locate_label` (private), `result_wire_key` | Call `wire` with the key and path. |
| `src/backend/engine-choice.ts` 99–104 | `line_plan`, `more_line` | Append to the line and wire arrays. Plan 1 uses wire key 6. |
| `src/backend/engine-choice.ts` 107–109 | `result_line` | Pass the formatted diagnostic and key to the host append operation. |
| `src/backend/engine-choice.ts` 112–115 | `interpreter_missing` | Pass `Error.message` for an Error and `String(error)` otherwise. |

The host also keeps the DOM, `window.lair`, and the `choices` and `prefixes`
maps. The benchmark passes integer codes into the ports. State codes 0–6 are
checking, ready, usage-limit, login-required, missing, unsupported-version, and
unknown. Badge kind codes 0–4 are pending, connected, expired, error, and
disconnected. The badge packs `kind * 16 + label`. Label codes 0–6 follow state
order and 7–9 mean installing, updateWaiting, and updating. An install takes
precedence over the state. The phase is receiving, installing, checking, or
waiting (0–3). Detail codes 0–2 are official, updateWaiting, and updating.
Detail code 3 requests `wireLocal`.

Locate outcomes and their wire keys use missing, not-exe, broken-link, shim,
no-exec, and found (0–5). A wire count of −1 denotes an absent wire array.
Flag bits 1, 2, 4, 8, and 16 represent searchedI18n, linesI18n,
explicitUnusable, hideInstall, and reveal. Line plans 0, 1, and 2 mean append
the normal line, append the cap notice, and skip the line.

## Run locally

Use Node.js, Python 3, Rust, Clang, and the prebuilt Pruv compiler. Run from
this directory.

```sh
export PRUVC_RS=/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc
./run.py --only cases
./run.py --only mutants
```

`CLANG` selects the Clang executable if needed. `--lair-copy DIR` selects a
bundle containing `src/renderer/first-run.ts` and `src/backend/engine-choice.ts`.
The default uses the adjacent bundle when present and reads missing files
with `git show` at the pinned commit. The judge asserts every copied source
line before running the relevant code with key-returning stubs. It checks
both ports against the same boundary and seeded random cases. A mutant is
killed by an output difference or a verification rejection. Build errors do
not count as kills. The optional `--only perf --rounds 3` runs the smoke
cells for a medium interpreter hit near the end, an 8 KiB interpreter miss,
and a medium result line.

## Contracts and known differences

Contracts pin exact badge, label, detail, wire-key, flag, and line-plan codes.
Each flag bit is proved independently together with the bound 0–31.
Requirements bound the scalar codes and counts to their input domains.
The constant notice and location labels have exact UTF-8 byte-length
contracts. The formatted line preserves every path byte and has the exact
length for each outcome when the result fits within the 2^40-byte catalogue
limit. If the suffix would exceed that limit, both ports return the path
alone. This limit case is outside the judged inputs.

The interpreter contracts prove the empty-input miss and the ASCII folding
rules. The nonempty regex semantics and exact Korean output bytes are
checked by the Node judge. In particular, its non-Unicode case-insensitive
regex uses ASCII word characters and only LF terminates the long alternative.
No differences are expected on the judged UTF-8 inputs.

## Gaps

| Reference | Effect |
| --- | --- |
| LMAPIW-P1 | The constant `more_line` entry materializes an owned String. |
| LMAPHS-G1 | Substring matching uses a byte loop in both ports. |
| LMAPEP-P1 | ASCII folding and comparison run byte by byte in both ports. |

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 6.8-9.3 at run start (loaded: 2 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | interpreter_missing M (smoke) — | 1.000 (0.990-1.010) | noise band (under median) |
| rs/rust | interpreter_missing L (smoke) — | 0.990 (0.990-1.000) | at or under hand |
| rs/rust | result_line M (smoke) — | 1.010 (1.000-1.020) | noise band (over median) |
| rs/llvm | interpreter_missing M (smoke) — | 1.000 (1.000-1.010) | noise band (under median) |
| rs/llvm | interpreter_missing L (smoke) — | 1.000 (0.990-1.000) | at or under hand |
| rs/llvm | result_line M (smoke) — | 1.060 (1.060-1.080) | over hand in every run |
