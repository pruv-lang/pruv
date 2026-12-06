# Command gates and engine labels

This benchmark ports the pure decisions from Lair commit `8bd72631`. The host resolves a command ID
with `command_index` and passes a table index in `0..182`. Unknown command IDs return `-1` from lookup.
The host supplies the web and remote flags and renders any translated label from the returned code.

| Pruv entry | Lair source and lines | Result |
| --- | --- | --- |
| `command_usable` | `src/renderer/command-handlers.ts:75,93-104` | Usability in the given web and remote mode |
| `usable_commands` | Table-order traversal of the same gate | Strictly increasing table indices |
| `needs_workspace` | `src/renderer/command-handlers.ts:111-118` | Whether the command needs a workspace view |
| `engine_name_code` | `src/renderer/engine-label.ts:8-10` | Engine label code |
| `origin_code` | `src/renderer/engine-label.ts:13-15` | Engine or origin label code |
| `install_busy` | `src/renderer/engine-label.ts:18-21` | Presence of an install except a waiting update |

The gates use menu mode 0 for local and 1 for remote. A menu is built each time the TypeScript reaches
its construction. Main-process commands use the current menu only. Group codes are 0 go, 1 chat,
2 pane, 3 view, 4 project, 5 settings, and 6 help. Run codes are 0 screen and 1 main. The
desktop-excluded board command indices are 104, 105, and 106.

Engine codes 0 through 9 follow `ENGINE_IDS`: codex, claude, agy, grok, opencode, kiro, qwen, gemini,
copilot, cursor. A retired ID would use 10 plus its retired index. The pinned retired list is empty.
Engine code -2 represents the own key `none` with the empty label, and -1 represents JS `undefined`.
Origin code -3 is the localized Lair origin, and -4 tells the host to use the input string verbatim
(including `none`). The judge uses the real tables at `src/shared/contracts.ts:472,475,478,480,482`
and `isRetiredEngine` at `src/logic/engines.ts:4-6`. Strings remain UTF-8.

| Known difference | Lair | Port and judge |
| --- | --- | --- |
| KD-1: inherited keys such as `toString`, `constructor`, and `__proto__` | `engineDisplayName` returns a non-string through the prototype | Engine code -1. The judge reports the exact inherited keys it normalizes. Origin still passes these names through. |

## Table provenance and proofs

The Rust twin was written first. Both versions reuse the executable definitions of
`command_count`, `command_id`, `command_index`, `command_group`, `command_runs`, `command_web`,
`command_guest_hidden`, `add_new`, `walk`, and `menu_command_ids` from [cmdtable](../cmdtable/README.md)
and `engine_id`, `engine_count`, `retired_engine_count`, and `retired_index` from
[mcpusable](../mcpusable/README.md). The Pruv copy adds proof annotations to `add_new`, `walk`,
and `menu_command_ids` to establish that the first menu entry is index 143. This supplies a positive
boundary for the desktop/local gate and list contracts. The copied executable statements are unchanged.

The diff of Lair's `src/shared/commands.ts` from cmdtable's `125f84be` to `8bd72631` changes
only seven `ai` entries (closed to setting) and their comments. The judge checks the pinned 348-line
file by full SHA-256 before replacing the line 5 keybindings import. It checks the selected renderer,
contract, and logic lines verbatim before evaluating them with the web, remote, and translation stubs.
DOM imports, handlers, runner and setter registration stay on the Lair side.

## Run

Use Python 3, Node with TypeScript stripping (Node 22.18 or newer), Rust, and the repository's LLVM
toolchain for the LLVM lane. The runner uses the repo's compiler discovery and honors `PRUVC_RS`.

```sh
python3 bench/l3/cmdgate/run.py --only structure
python3 bench/l3/cmdgate/run.py --only cases
python3 bench/l3/cmdgate/run.py --only mutants
python3 bench/l3/cmdgate/run.py --only perf --cells M,L --rounds 5
```

Omit `--only` to run all checks. On a machine without the Lair checkout, supply `--lair-copy DIR`
with the five pinned original files named above under their `src/` paths. Case mode compares both hand and
compiled output against Node on rs/rust and rs/llvm. Mutant mode checks ten Pruv variants on rs/rust.
The perf cells use 16 (M) and 256 (L) sweeps with alternating hand/Pruv order and print the ratio
of median Pruv time to median hand time for each entry. Work files live in a temporary directory
under this benchmark.

## Performance (smoke only, PC Linux)

Nine rounds, median Pruv time over median hand time. These are smoke numbers, not acceptance numbers:
the target stays hand Rust 1.0x.

| Cell | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
| --- | --- | --- | --- | --- |
| `usable_commands` | 0.796 | 0.861 | 0.725 | 0.732 |
| `needs_workspace` | 0.995 | 1.026 | 0.065 | 0.064 |
| `command_usable` | 0.802 | 0.807 | 0.724 | 0.768 |
| `origin_code` | 1.079 | 1.092 | 0.786 | 0.779 |

The cells over 1.0x are rs/rust `origin_code` (M, L) and `needs_workspace` (L); they are owed to a
later re-measurement. No cell reaches 1.5x. The cause of the very low rs/llvm `needs_workspace` ratio
has not been isolated, so it is not claimed as a speedup.

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 1.6-2.0 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | usable_commands M | 0.813 (0.787-0.817) | at or under hand |
| rs/rust | needs_workspace M | 1.001 (0.993-1.004) | noise band (over median) |
| rs/rust | command_usable M | 0.787 (0.769-0.801) | at or under hand |
| rs/rust | origin_code M | 1.085 (1.080-1.108) | over hand in every run |
| rs/rust | usable_commands L | 0.802 (0.790-0.809) | at or under hand |
| rs/rust | needs_workspace L | 1.003 (0.999-1.005) | noise band (over median) |
| rs/rust | command_usable L | 0.796 (0.785-0.803) | at or under hand |
| rs/rust | origin_code L | 1.083 (1.078-1.100) | over hand in every run |
| rs/llvm | usable_commands M | 0.724 (0.711-0.747) | at or under hand |
| rs/llvm | needs_workspace M | 0.067 (0.054-0.068) | at or under hand |
| rs/llvm | command_usable M | 0.736 (0.729-0.743) | at or under hand |
| rs/llvm | origin_code M | 0.786 (0.784-0.791) | at or under hand |
| rs/llvm | usable_commands L | 0.728 (0.718-0.734) | at or under hand |
| rs/llvm | needs_workspace L | 0.066 (0.064-0.067) | at or under hand |
| rs/llvm | command_usable L | 0.743 (0.731-0.749) | at or under hand |
| rs/llvm | origin_code L | 0.794 (0.779-0.799) | at or under hand |
