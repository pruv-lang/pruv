# LMAP-CV arglabels: app action arg labels, app tool names, storage copy keys

Three small Lair modules at commit **17101ad5**, ported hand Rust first (`hand/arglabels.rs`), then Pruv in the same
shape (`root.pruv`).

## Pieces

| Lair source (17101ad5) | Lines | sha256 prefix | Pruv / hand fns |
|---|---|---|---|
| `src/backend/app-action-arg-labels.ts` | 60 | `5a469c063c2e3290` | `label_prefix`, `arg_prefix`, `reused_count`, `own_count`, `arg_label_key` |
| `src/backend/app-tool-names.ts` | 16 | `16842b52d39b1b27` | `app_mcp_server`, `app_tool_name` |
| `src/desktop/targets/storage-copy-keys.ts` | 23 | `53328dfb8f4a35af` | `host_suffix`, `device_copy_key_count`, `device_copy_key_at`, `copies_to_host`, `copy_max_keys`, `copy_max_chars` |

There are 13 fns in total. The tables at 17101ad5 hold 11 REUSED names and 329 OWN names, which do not overlap (340 keys).
Lair HEAD later dropped `watch` / `sampleId` / `templateId` from OWN. That change is not ported.

### Entry contracts

- `arg_label_key(name: str) -> Option<String>`: REUSED wins over OWN. Inherited Object keys (`__proto__`, `toString`,
  `constructor`, ...) are not found.
  - Pinned bounds: the empty name and names over 20 bytes give `None`.
  - A hit has length 27 + len(name) (an OWN hit) or 33..41 (a REUSED hit).
- `app_tool_name(engine: i64, tool: i64) -> String`:
  - `engine` is -1 for undefined; 0..9 follow EngineId order (codex, claude, grok, agy, opencode, kiro, qwen, gemini,
    copilot, cursor).
  - `tool` is 0 delegate, 1 apply_delegation, 2 work_card.
  - The exact result length is pinned for every engine × tool.
- `copies_to_host(key: str, host_id: str) -> bool`:
  - `key.endsWith('@' + hostId)` becomes a tail byte compare. No suffix string is built.
  - Then a compare against the 2-entry device table.
  - Pinned: a tail match implies the result. A result for a key that is not device-key length implies the `'@'` tail byte.
- `host_suffix`: the length is 1 + len, byte 0 is `'@'`, and the rest is a byte copy.

## Intent / bug / accident

The Lair code shows no bugs in these pieces.

| Kind | Lair | Port |
|---|---|---|
| Intent | REUSED spread after OWN, so REUSED wins | REUSED table checked first. The judge asserts no REUSED name is in OWN. |
| Intent | `Object.hasOwn` lookup | Table compare. Inherited keys miss, and the judge runs them. |
| Intent | An engine missing from APP_TOOL_PREFIX, or no engine, gives the bare name | An if-chain on claude (1) and grok (2) only. |
| Accident | A map built at load, holding a template string per key | No map. The result string is built on a hit only. |
| Accident | `endsWith` counts UTF-16 units | Byte compare. It is the same for well-formed text, because `'@'` is ASCII and starts the suffix on a char boundary. The harness passes valid UTF-8 only. |
| Accident | `engine ? .. : ''` truthiness | The engine code is -1 for undefined. An empty EngineId cannot occur. |
| Accident | Constants are `const`s | They are fns (LMAPAL-G2). |

There are no known differences (no KD rows).

## How to run

Run from the repo root. `PRUVC_RS` points at the main checkout's release pruvc; do not build pruvc-rs in a worktree.
`--lair-copy DIR` replaces the Lair checkout with a folder holding the three files at the same relative paths.

```
PRUVC_RS=/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc python3 bench/l3/arglabels/run.py --only cases
PRUVC_RS=... python3 bench/l3/arglabels/run.py --only mutants
PRUVC_RS=... python3 bench/l3/arglabels/run.py --only perf
```

`judge.mjs` imports the three Lair files as written (Node type stripping). The arg-labels copy gets one appended export
line for its module-private tables. `run.py` asserts each file's line count and sha256 before the copy.

## Results (2026-12-05, Mac)

- Structure: 13 fns in `root.pruv` and in the hand, with the same names in the same order (diff 0).
- Cases: 17,509 cases (C 1, A 13,655, T 317, S 315, K 3,221).
  - The cases cover every table name, near misses, inherited keys, every engine × tool, host and copy-key boundaries,
    and random cases.
  - rs/rust and rs/llvm each show **0 unexplained differences** (hand and Pruv).
- Mutants: 12/12 killed.
  - 7 were detected by the judge: label_text, own_328, reused_to_entry, own_first, own_skip_last, own_prefix,
    device_skip.
  - 5 were rejected by the verifier (`ensures`): grok_prefix, engine_codex, tail_no_at, tail_short, suffix_char.
- Perf: smoke only, measured while the Mac was loaded (load average 5-33). The ratio is Pruv / hand (median of 9 rounds):

  | Cell | rs/rust | rs/llvm | Allocs per round (Pruv / hand) |
  |---|---|---|---|
  | label M (10,000) | 0.930 | 0.989 | 8,107 / 8,107 |
  | label L (1,000,000) | 1.006 | 0.997 | 800,126 / 800,126 |
  | copy M (10,000, 32-byte keys) | 1.055 | 1.443 | 0 / 0 |
  | copy L (1,000,000, 4,096-byte keys) | 0.990 | 0.992 | 0 / 0 |

  No cell is at or over 1.5x, so this is smoke only, counted in REMEAS-2.
  - copy M on rs/llvm (1.443) is a 45-67 µs round, timed under load.

The linuxrun.sh lane exited 91 (PC CPU 100%), so every run above is on the Mac.

## Perf (PC Linux, REMEAS-3, K=5)

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 1.3-1.6 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | label M | 1.032 (1.026-1.059) | over hand in every run |
| rs/rust | copy M | 0.919 (0.905-0.942) | at or under hand |
| rs/rust | label L | 1.028 (1.024-1.041) | over hand in every run |
| rs/rust | copy L | 0.937 (0.929-0.938) | at or under hand |
| rs/llvm | label M | 1.109 (1.094-1.116) | over hand in every run |
| rs/llvm | copy M | 1.043 (0.987-1.057) | noise band (over median) |
| rs/llvm | label L | 1.102 (1.095-1.111) | over hand in every run |
| rs/llvm | copy L | 0.981 (0.980-0.983) | at or under hand |
