# Lair browser keys and capture accelerators

The hand Rust reference is in `hand/browkeys.rs`. `root.pruv` implements the same decisions with proof contracts. `pruv.json` is the compiler manifest. `run.py` builds both back ends, drives the Rust harness and runs the Node oracle and mutation checks.

The oracle reads these ranges from Lair commit `dc75b4738f` and checks each one by line number and SHA-256 prefix; no Lair source text is kept here:

- `src/renderer/browser-shortcuts.ts`, line 73 and lines 86–111.
- `src/shared/preview-tab.ts`, lines 194–220.
- `src/renderer/capture-shortcut.ts`, lines 15–19 and 25–49.

```text
browser_key_action(event: ref KeyEvent, platform: Platform, typing: bool, web: bool) -> Option<Action>
accelerator_of(event: ref KeyEvent, platform: Platform) -> Result<String, CaptureError> ! alloc

KeyEvent     { key, code: String, meta, ctrl, alt, shift, alt_graph, composing: bool, key_code: i64 }
Platform     Mac | Other
Action       Reload | ReloadHard | Address | Back | Forward | NewTab | CloseTab | NextTab | PreviousTab
             | SelectTab(Tab) | Devtools
Tab          First .. Eighth | Last
CaptureError ModifierOnly | Invalid | NeedModifier
```

`None` is the Lair `null`. `web` is the host fact "this is the web client" (number keys are off there). `alt_graph` is `getModifierState('AltGraph')`; a host without that method passes false. `accelerator_of` reads key, code, meta, ctrl, alt and shift only.

| Hand function | Pruv function | Difference in shape |
| --- | --- | --- |
| `is_composing` | `is_composing` | none |
| `fold_eq` | `fold_eq` | none |
| `digit_tab` | `digit_tab` | none |
| `browser_key_action` | `browser_key_action` | none |
| `modifier_only` | `modifier_only` | none |
| `key_name` | `key_name` | none |
| `accelerator_of` | `accelerator_of` | none |

| Difference | Expected port behavior |
| --- | --- |
| KD-1 | ASCII case fold for key rows. The judge checks every BMP substitution at every position of each folded table key and checks that no non-ASCII code point lowers to a substring of any such key. Physical code rows use exact comparison. |
| KD-2 | Inherited Object prototype names are invalid codes (`Invalid`). Modifier-only keys still take priority (`ModifierOnly`). |

Use Node with `node:module` TypeScript stripping, Python 3, rustc, clang and an existing pruvc-rs binary.

```sh
PRUVC_RS=/path/to/pruvc python3 bench/l3/browkeys/run.py --lair-copy /path/to/pinned-lair
```

The source directory must contain the pinned `src/` files. With no `--lair-copy`, the driver reads the commit from the local Lair checkout. Use `--only structure`, `--only cases`, `--only mutants` or `--only perf` to select a step. Performance reports median ns/call, Pruv/hand ratio, allocations or reallocations per call and peak heap for each mixed workload, alternating execution order per round, then max RSS from one process per implementation. M cycles a fixed list of events; L draws 4096 events from that list with random flags.

## History: perf of the old shapes (i64 codes, loose parameters; PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 2.3-2.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios.
They were taken at commit 24a2956d with the pre-re-port signatures.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | browser_key_action M | 1.000 (0.980-1.000) | at or under hand |
| rs/rust | accelerator_of M | 0.990 (0.980-1.000) | at or under hand |
| rs/llvm | browser_key_action M | 1.370 (1.350-1.380) | over hand in every run |
| rs/llvm | accelerator_of M | 0.620 (0.600-0.640) | at or under hand |

## Smoke (PC Linux, 2026-12-10, tree 4311a671 + this re-port, 7 alternating rounds, 500k calls)

| back end | cell | time Pruv / hand | allocations per call | peak heap B | max RSS |
|---|---|---|---|---|---|
| rs/rust | browser_key_action M | 1.05x | 0 / 0 | 0 / 0 | 1.00x |
| rs/rust | accelerator_of M | 1.00x | 0.833 / 0.833 | 37 / 37 | 1.00x |
| rs/rust | browser_key_action L | 1.05x | 0 / 0 | 0 / 0 | 1.00x |
| rs/rust | accelerator_of L | 1.06x | 0.805 / 0.805 | 37 / 37 | 1.00x |
| rs/llvm | browser_key_action M | 1.67x | 0 / 0 | 0 / 0 | 1.00x |
| rs/llvm | accelerator_of M | 1.12x | 0.833 / 0.833 | 37 / 37 | 1.00x |
| rs/llvm | browser_key_action L | 1.00x | 0 / 0 | 0 / 0 | 1.00x |
| rs/llvm | accelerator_of L | 1.02x | 0.805 / 0.805 | 37 / 37 | 1.00x |

The rs/llvm cost is per call (record view, enum parameter and result passed through arrays in the bindings).
