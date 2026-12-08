# LMAP-UC — systemd service unit (Lair `src/server/service-unit.ts`)

Lair commit `5144fa1c7`. The file's lines 8 to the end: `parseExecStart`, `serializeEnvironment`, `servicePathValue`, `renderUnit`,
`readUnitText`, linger / restart-count parsing, the step lists of `setup`, `install` and `uninstall`, the confirm poll rule and the
`systemctl show` sub-state names. Lines 1-7 (imports) are a stub in the judge.

## Entries (`hand/srvunit.rs`, `root.pruv`, same 15 functions in the same order)

`parse_exec_start`, `serialize_environment`, `service_path_value`, `render_unit`, `read_unit_text`, `read_linger`, `restarts`,
`trimmed_or_unknown`, `linger_command`, `setup_steps`, `install_plan`, `install_steps`, `confirm_poll`, `uninstall_plan`, `service_sub`.
`parse_exec_start` returns `Option<Vec<String>>` as hand Rust does (GAPFIX-11 / R-6f-23; it was `Parsed{ok, words}`).
Results are `UnitFile{present, data_dir, ok, words}` (an `Option<Vec<String>>` record field is still GAPFIX7-C) (`present`, not `exists`),
and enums (`Step`, `StepState`, `StepWhy`, `InstallStop`, `Linger`, `Sub`). Unit-less success is `Done`, not `Ok`.

`serialize_exec_start`, `has_control` and `push_escaped` are copied unchanged from `bench/l3/textout` (see its README); they are not
re-ported (hand: diff-checked identical to `textout/hand/unit.rs`; excluded from this folder's structure diff).

Hand Rust walks `for c in s.chars()` where Lair walks characters, and `u8` / `usize` where it walks bytes, never widened to `i64`
(LMAPHE-S1). Entry `requires` stay on the judged range; there is no per-element `forall` on any entry.

`\s` / `trim` is matched exactly (`js_space`: U+0009-000D, 0020, 00A0, 1680, 2000-200A, 2028, 2029, 202F, 205F, 3000, FEFF); the
linger line split uses `\n`, `\r`, U+2028, U+2029. No KD row is needed for the non-ASCII whitespace.

## Not ported (host)

`fs`, `execFile`, `lstat`, the poll loop and the deadline (host IO); win32 (`service_path_value` is posix only, the service is Linux only).

## Known differences

* KD-1 — `restarts` returns None for values >= 2^53 (Lair uses a double). Not judged above that.
* KD-2 — Pruv bounds pushes at 1e9 bytes and 2^40-1 words (vec_push); past the cap `parse_exec_start` gives `ok: false`, the others None /
  empty. Not reachable, not judged.

Gaps cited: LG-11 (owned Vec<String> result), LMAPUA-G1 / STR-COPY-1 (String copies), LMAPTU-G4, LMAPRB-P2 (per-char String push),
LMAPJE-P1 / LMAPTW-P7..P9 (tiny cells on rs/llvm). New: GAPS LMAPUC-P1..P4, K1.

## Run

From this folder in the full Pruv worktree; `PRUVC_RS`, `RUSTC`, `CLANG`, `LAIR_REPO` override. Without the Lair repo pass
`--lair-copy DIR` (`DIR/src/server/service-unit.ts` at the pin; never committed). `run.py` builds the Lair TS as a stub preamble +
lines 8-end verbatim; `judge.mjs` runs each case against a per-case world (`globalThis.__w`) in Node.

```sh
python3 run.py [--only cases|mutants|structure|perf] [--lair-copy DIR] [--rounds 9] [--random 1500] [--seed N]
```

Smoke cells: `parse_exec_start` M (2000 words ~40 bytes with quotes, escapes, `%%`, `$$`) / L (20000), `render_unit` M (200 exec
words), `service_path_value` M (2000 items, half duplicates), `read_unit_text` M (2000 lines, ExecStart near the end),
`setup_steps` and `install_plan` tiny; allocation count and peak heap come from the counting allocator in `harness.rs`.
