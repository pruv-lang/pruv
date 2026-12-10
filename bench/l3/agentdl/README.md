# LMAP-QY agentdl

Splits out of Lair `dc75b4738:src/desktop/browser/agent-downloads.ts` (full hash `dc75b47387aa08588e86098859d61bbf3e1d59a4`): the download limits, request byte summing, the file-count refusal, retiring and dropping request lists, the in-progress test, download state and display lines, and the wait condition. Electron events, file handling, map updates, i18n and time reads stay on the host.

Byte values in hand Rust are `u64` counts. This piece has no raw byte walk; when raw bytes are walked the rule is `u8` with `usize` positions. List positions and file counters are `usize`. The received array is not copied; slices are read.

Every entry is ported on both back ends and `root.pruv` has the same types and functions as `hand/agentdl.rs`, in the same order, with no language-forced difference (`List.states: Option<Vec<State>>` since GAPFIX-30). The list-end verdict takes the list's in-progress flag as a host fact. No known differences from the original; one difference by spec: the ports saturate the byte sum at the u64 maximum.

## Run

From the repository root. `run.py` reads the pinned file from the Lair checkout at `~/Projects/lair` (override with `LAIR_REPO`), checks each judged line range by number and sha256, and hands those ranges to `judge.mjs`. No Lair source is stored in this folder.

```sh
python3 bench/l3/agentdl/run.py structure   # types and functions, root.pruv against the hand
python3 bench/l3/agentdl/run.py cases       # generated + fixed cases, both back ends
python3 bench/l3/agentdl/run.py mutants
python3 bench/l3/agentdl/run.py perf --rounds 7   # Linux only (/usr/bin/time -v)
```

On a machine without the Lair git objects, make a source copy with `python3 work/gapfix14c7/prep_lair_copy.py bench/l3/agentdl` and pass it as `--lair-copy <dir>`; do not commit the copy.

## Results (2026-12-11, main 2d2d4187 + LMAP-GF30C)

LMAPQY-G3 workaround removed: `List.present` + `List.states` is now `List.states: Option<Vec<State>>`.

Mac: structure 0 differences (14 fns, 5 types); 1,314 cases (1,181 generated + 133 fixed), 0 unexplained on rs/rust and
rs/llvm, 1 difference by spec (u64 saturation); mutants 22/22 killed.

Smoke only, PC Linux, K=5 alternating, 7 rounds, Pruv/hand time (previous smoke in brackets):

| Cell | rs/rust | rs/llvm | GAPS (rust, llvm) |
|---|---:|---:|---|
| request_bytes L | 0.930x (1.166x) | 1.144x (1.256x) | -, LMAPGF30C-P17 |
| droppable_lists L | 1.645x (1.647x) | 8.755x (33.07x) | P16, P18 |
| over_limit tiny | 0.942x (1.000x) | 1.029x (1.001x) | -, P19 |
| file_count_refused M | 0.960x (1.026x) | 1.394x (1.658x) | -, P20 |

rs/rust allocations and heap equal hand. rs/llvm `droppable_lists`: 1,000,310 allocations against 150, peak heap 10.05x,
RSS 1.637x. `file_count_refused`: 1,000 allocations of 8,192 B against 0.
