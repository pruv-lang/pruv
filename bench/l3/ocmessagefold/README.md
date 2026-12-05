# OpenCode message folding

Port of the judgments in Lair `src/backend/engine-import/opencode.ts` at commit `8bd72631`: the folder key (lines 61-67),
title cleaning (70-73), the maybe-open test (32, 157), part text (239-248) and the per-message decisions and tallies of
`convert` (251-286). The Node judge also takes `record`, `str` (104-112) and `oneLine` (131-134) from `tail.ts` at the same
commit. `width`, `space_at` and `one_line` are copied unchanged from [tailtext](../tailtext/root.pruv) and its
[hand Rust](../tailtext/hand/tailtext.rs).

| File | Role |
| --- | --- |
| `hand/ocmessagefold.rs` | Hand Rust: UTF-8 bytes, `usize` indexes |
| `root.pruv`, `pruv.json` | Pruv package: same functions in the same order, same loops and allocation spots |
| `judge.mjs` | Expected values from the TypeScript, after checking line numbers, first lines and SHA-256 prefixes |
| `harness.rs` | Calls hand Rust and the generated Pruv entries, counts allocations |
| `run.py` | Generates cases, checks function order, compares both back ends, runs mutants and perf |

`fold` returns four vectors of equal length (kind, message index, tool count, text). Kind 1 is plan input, 2 begins a
prompt, 3 is an answer, 4 is a tool count. `model` is the index of the last non-summary assistant message that has a
non-empty provider and model, or `-1`. Each part end offset is clamped between the previous end and the number of parts.

## Run

Needs Node 22.13+, Python 3, `pruvc-rs`, Z3, `rustc` and a Clang that compiles LLVM IR (`PRUVC_RS` and `PRUV_CLANG`
override the paths). `--lair-copy` is a source tree of the pinned commit holding
`src/backend/engine-import/{opencode,tail}.ts`. Without it, `run.py` looks for `work/lair-copy`, then reads the commit
from `LAIR_REPO` or `~/Projects/lair`. Build output goes to `work/` under this folder.

```sh
python3 bench/l3/ocmessagefold/run.py --lair-copy /path/to/lair-copy
python3 bench/l3/ocmessagefold/run.py --only cases --seed 7 --random 6000 --lair-copy /path/to/lair-copy
python3 bench/l3/ocmessagefold/run.py --only mutants --lair-copy /path/to/lair-copy
python3 bench/l3/ocmessagefold/run.py --only perf --rounds 3 --cells M,L
```

A machine without a Lair checkout (the PC lane) needs the copy inside the synced tree and outside `work/`; delete it
afterwards.

## Contracts

- `open_window_ms` and `maybe_open` state the constant and the test exactly.
- `folder_key` never grows its input and keeps the length of a separators-only path; otherwise it drops trailing
  separators. It pins the POSIX prefix bytes and the win32 slash-to-backslash positions.
- `clean_title` bounds the length; a space-free printable ASCII title not starting with `N` or `C` is cut at 120.
- `text_of` is empty on an empty range and keeps the full length of a single plain ASCII-initial part.
- `fold` keeps the four columns equal in length, bounds `model`, is empty on no messages, and emits a plan row first for
  a single non-summary assistant message.

Not proved: on win32, that every non-slash byte is preserved (quantifying over the builder's copied runs timed out in the
solver). The Node comparison checks it.

## Known differences and host boundary

- KD-1: when the 120 UTF-16 unit cut would split a supplementary character, Pruv and hand Rust stop before it. The Node
  judge removes the lone high surrogate from the end of the JS result.
- `text_of` returns an empty string if the joined size would pass 2^40 bytes (the Pruv string limit).
- The host turns JS objects into flat columns (string checks, strict boolean flags) and does the win32 Unicode
  lower-casing before `folder_key`. Process and DB code, export reading, time formatting, the turn collector, plan parsing
  and the title fallback stay in the host.
- The judge runs the real `convert` with recording stubs and gives each message a unique model id.

## Results (PC Linux, 2026-12-06)

- Structure check: 12 functions in the same order.
- Cases: rs/rust and rs/llvm, 6,280 cases each (seed 1), 0 differences from Node.
- Mutants (rs/rust): 14 of 14 caught (8 rejected by the verifier, 6 by the cases).
- Perf smoke only (11 rounds, median, not a counted measurement). Pruv time / hand time; allocations are equal.

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| `text_of` M (32 parts) | 0.52 | 0.53 |
| `text_of` L (4,096 parts) | 0.54 | 0.57 |
| `folder_key` tiny, M loop | 0.82 | 0.95 |
| `folder_key` tiny, L loop | 0.84 | 0.95 |
| `fold` L (4,096 messages) | 0.88 | 0.96 |
