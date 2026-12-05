# Lair browser keys and capture accelerators

The hand Rust reference is in `hand/browkeys.rs`. `root.pruv` implements the same decisions with proof contracts. `pruv.json` is the compiler manifest. `run.py` builds both back ends, drives the Rust harness and runs the Node oracle and mutation checks.

The oracle checks its embedded excerpts line by line against Lair commit `8bd72631`:

- `src/renderer/browser-shortcuts.ts`, line 58 and lines 71–90.
- `src/shared/preview-tab.ts`, lines 188–200.
- `src/renderer/capture-shortcut.ts`, lines 15–19 and 25–49.

```text
browser_key_action(key: str, code: str, mac: bool, meta: bool, ctrl: bool,
                   alt: bool, shift: bool, composing: bool, key_code: i64,
                   typing: bool) -> i64
accelerator_of(code: str, key: str, mac: bool, meta: bool, ctrl: bool,
               alt: bool, shift: bool) -> Result<String, i64> ! alloc
```

Browser codes in order from 0 to 10 are none, reload, reload-hard, address, back, forward, new-tab, close-tab, next-tab, previous-tab and devtools. Capture errors 0, 1 and 2 mean modifier-only key, invalid code and missing modifiers, respectively.

| Difference | Expected port behavior |
| --- | --- |
| KD-1 | ASCII case fold for key rows. The judge checks every BMP substitution at every position of each folded table key and checks that no non-ASCII code point lowers to a substring of any such key. Physical code rows use exact comparison. |
| KD-2 | Inherited Object prototype names are invalid codes (error 1). Modifier-only keys still take priority (error 0). |

Use Node with `node:module` TypeScript stripping, Python 3, rustc, clang and an existing pruvc-rs binary.

```sh
PRUVC_RS=/path/to/pruvc python3 bench/l3/browkeys/run.py --lair-copy /path/to/pinned-lair
```

The source directory must contain the pinned `src/` files. With no `--lair-copy`, the driver reads the commit from the local Lair checkout. Use `--only structure`, `--only cases`, `--only mutants` or `--only perf` to select a step. Performance reports median ns/call, Pruv/hand ratio and allocations or reallocations per call for each mixed workload, alternating execution order per round.
