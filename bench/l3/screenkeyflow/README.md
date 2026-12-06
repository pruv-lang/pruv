# Remote-screen keyboard flow

This benchmark ports the pure keyboard and pointer decisions from
`src/renderer/remote-screen.ts` at Lair commit `8bd72631`. The decision
functions allocate no memory.

- `hand/screenkeyflow.rs` is the hand-written Rust reference.
- `root.pruv` has the matching Pruv functions and their proof contracts.
  `pruv.json` declares the project.
- `harness.rs` runs both implementations and reports timings and allocation
  counts. `--cfg hand_only` uses the Rust reference for both columns.
- `judge.mjs` checks the pinned TypeScript lines verbatim, strips their
  types with Node, and compares ordered effects with those produced by a
  host executor. The executor has its own host-code table and the index
  entry is also checked separately.
- `run.py` runs the structure check, oracle cases, six Pruv mutations and
  performance cells on the Rust and LLVM back ends.

## Entries

```text
input_ready(has_state: bool, input_problem: bool, phase_open: bool, video_width: i64) -> bool
pointer_ready(has_state: bool, input_problem: bool, phase_open: bool,
              video_width: i64, pointer_hold: bool) -> bool
host_code_index(code: str, guest_mac: bool, host_mac: bool) -> i64
holds_paste_modifier(code: str, guest_mac: bool, host_mac: bool) -> bool
release_plan(down_sent: bool, phase_open: bool) -> i64
paste_plan(ok: bool, empty: bool, held: bool) -> i64
on_key(root: bool, is_down: bool, sent_has_code: bool, inside_root: bool,
       grab: bool, palette: bool, target_is_ime: bool, input_ready_now: bool,
       event_composing: bool, composing: bool, key_code: i64, alt_graph: bool,
       meta: bool, ctrl: bool, alt: bool, repeat: bool, guest_mac: bool,
       code: str, key: str) -> i64
```

| Host index | Input code | Host code |
| --- | --- | --- |
| -1 | Same platform or unlisted code | Original code |
| 0 | MetaLeft | ControlLeft |
| 1 | MetaRight | ControlRight |
| 2 | OSLeft | ControlLeft |
| 3 | OSRight | ControlRight |
| 4 | ControlLeft | MetaLeft |
| 5 | ControlRight | MetaRight |

Each action list is an `i64` with its first action in the highest hexadecimal
digit, built by appending each action as `out = out * 16 + action`. Zero
denotes an empty list.

| Digit | `release_plan` | `paste_plan` | `on_key` |
| --- | --- | --- | --- |
| 1 | Button up | Host paste modifier down | Stop immediate propagation |
| 2 | Clear `down` | KeyV down | Prevent default |
| 3 | Clear sent keys | KeyV up | Key up for event code |
| 4 | Send release-all | Host paste modifier up | Request paste |
| 5 | | Paste failed toast | Key down for event code |
| 6 | | Clipboard empty toast | Send event key as text |
| 7 | | | Send key-down again without adding to the sent set |
| 8 | | | MetaLeft down |
| 9 | | | MetaLeft up |

| Known difference | Lair | Port spec |
| --- | --- | --- |
| KD-1 | A cross-platform lookup of an inherited `Object.prototype` name returns the inherited value (a function for names such as `constructor`, and an object for `__proto__`). | Index -1 preserves the original string. The judge verifies the Lair value, scores the port against this rule, and counts the affected cases. |

## Run

From this directory, with Rust, a Node version supporting
`node:module.stripTypeScriptTypes`, and an existing Pruv compiler:

```sh
python3 run.py --only structure
PRUVC_RS=/path/to/pruvc python3 run.py --only cases --seed 1 --random 500
PRUVC_RS=/path/to/pruvc python3 run.py --only mutants
PRUVC_RS=/path/to/pruvc python3 run.py --only perf --rounds 7 --calls 500000
```

Omit `--only` to run everything. The driver defaults to the repository's
`pruvc-rs/target/release/pruvc` and reads the pinned source with `git show`
from the Lair checkout. Use `--lair-copy` for a directory holding the pinned
`src/` files, or the pinned TypeScript file itself.
The LLVM lane uses Clang. Timing cells report median ns/call, the Pruv/hand
ratio, and allocations per call for mixed key events, a long host-code list,
and the four release flag combinations.

To run the hand reference independently:

```sh
work=$(mktemp -d "$PWD/hand-check.XXXXXX")
node judge.mjs /path/to/remote-screen.ts "$work" prepare 1 500
TMPDIR="$work" ~/.cargo/bin/rustc --edition 2021 -O --cfg hand_only harness.rs -o "$work/runner"
"$work/runner" cases < "$work/cases.txt" > "$work/answers.txt"
node judge.mjs - "$work" check "$work/answers.txt" 0
```

Case rows carry an entry tag, hex-encoded code and key (`-` for empty),
a decimal flag mask and an integer argument. Each output row carries the
decimal hand and Pruv answers, in that order.
