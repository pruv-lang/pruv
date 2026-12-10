# Grok worker tool judgement (LMAP-NH, re-ported in LMAP-ABP)

Source of truth: Lair `dc75b4738`. `run.py` asserts each judged range by line number and sha256 before the Node judge runs; no Lair line is copied into this folder.

| Lair file and lines | Ported behaviour |
| --- | --- |
| `src/backend/grok-worker.ts` 39-49 | read / web / write / shell tool names, web policy |
| `src/backend/grok-worker.ts` 50-53 | command length and failure diagnostic limits |
| `src/backend/grok-worker.ts` 70-78 | boundary table by mode and web state |
| `src/backend/grok-worker.ts` 84-90 | ACP kinds, target field order, preview cut |
| `src/backend/grok-worker.ts` 94-102 | path field of the write tools and their verdict |
| `src/backend/grok-worker.ts` 108-127 | tool judgement order and read path conditions |
| `src/shared/delegation-types.ts` 67 | ACP target limit (UTF-16 units) |
| `src/shared/schedule-lists.ts` 19 | order of the `Kind` variants |

The host resolves the path, follows links and checks the work folder for `CheckRead`, and runs `checkWritePath` for `CheckWrite`. The judge stubs those calls (`engineText`, `realpath`, `within`, `checkWritePath`, `resolve`), records them and returns success.

## Public functions

| Function | Result |
| --- | --- |
| `tool_of(tool)` | `Option<Tool>`: `ReadFile`, `ListDir`, `Grep`, `WebSearch`, `WebFetch`, `Write`, `SearchReplace`, `RunTerminalCommand`; `None` for any other name |
| `max_command`, `max_failures`, `max_failure_text`, `acp_target_max` | `usize`: 65536, 20, 300, 500 |
| `boundary(mode, web)` | `Boundary` of seven `Guard`s (`App`, `EngineRule`, `Open` = the TypeScript `'none'`): read files / shell, write files / shell, shell, network shell / web |
| `activity_kind(kind)` | `Kind`: `Read`, `Search`, `List`, `Command`, `Web`, `Edit`, `Other` (`execute` is `Command`, `fetch` is `Web`, `edit` / `delete` / `move` are `Edit`) |
| `acp_target(command, file_path, path, pattern, url, query)` | `Option<Target { field, end }>`: the first non-empty text; `end` is the UTF-8 byte length of the longest whole-code-point prefix of at most 500 UTF-16 units. The host passes `""` for a field that is not a string |
| `unverifiable(path)` | the path starts with `~` or holds `$` or `%` |
| `write_field(file_path, path)` | `Option<WriteField>`: the first argument that is not `Raw::Missing` |
| `judge(mode, tool, shell_approval, web_on, truncated, raw)` | `Verdict`: `Allow`, `TextOnly`, `Unavailable`, `TooLong`, `NeedPath`, `Outside`, `CheckRead`, `CheckWrite` |

`Raw` is what the host finds in the path argument: `Missing` (`undefined`, `null`, `""`), `NonText`, or `Text(unverifiable)`.

## Known differences

| Id | TypeScript at the pin | Port |
| --- | --- | --- |
| KD-a | `constructor`, `toString`, `hasOwnProperty`, `__proto__` are found on the prototype: the tool judgement ends in `NeedPath` (or `TooLong`), and the ACP kind is an inherited function or object. | `Unavailable`, `Kind::Other`. Generate mode stays `TextOnly`. |
| KD-b | `slice(0, 500)` can split a surrogate pair at unit 500. | The whole pair is dropped (499 ASCII characters and an emoji keep 499 bytes). |
| KD-c | The refusal message holds `String(raw).slice(0, 300)`. | Only the verdict is compared; the message is host-side. |

## Run

Needs the Pruv compiler (`pruvc-rs/target/release/pruvc`, or `PRUVC_RS`), the Rust and LLVM tools, and a Node with `stripTypeScriptTypes`. The Lair sources come from `LAIR_REPO` (default `~/Projects/lair`) at the pin, or from `--lair-copy DIR` (on a lane without a usable Lair repo: `work/gapfix14c7/prep_lair_copy.py bench/l3/grokjudge`).

```sh
python3 run.py                      # structure, cases on rs/rust and rs/llvm, mutants
python3 run.py --only structure
python3 run.py --only perf --rounds 9
```

Each case row is space separated and ends with the expected value; strings are hex (`-` = empty), enums are variant names. Each of the 12 mutants is compiled once with verification and once with `--no-verify`; the second build must differ on the cases.

## Results (2026-12-11, base main 62616aa9)

- Cases: 17 447 (46 of them fixed boundary cases), 0 mismatches for hand and Pruv on rs/rust and rs/llvm (Mac). Before the re-port: 17 449 cases, 8 / 8 mutants.
- Mutants: 12 / 12 rejected by the verifier; 12 / 12 also killed by cases with `--no-verify`.
- Structure vs hand: 0 differences over 10 types and 12 functions.
- Perf smoke (PC Linux, 9 alternating rounds, Pruv / hand, time). Every cell: 0 allocations, 0 peak heap, max RSS equal.

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| judge tiny | 0.988 | 1.445 (LMAPABP-P1) |
| boundary tiny | 0.991 | 2.125 (LMAPABP-P2) |
| tool_of M | 0.862 | 0.750 |
| acp_target M ASCII | 0.989 | 0.976 |
| acp_target M multibyte | 1.007 (LMAPABP-P3) | 0.995 |
| unverifiable M | 0.983 | 0.989 |

`boundary tiny` on rs/llvm: a fieldless enum is 8 bytes there, so the seven-field result is 56 bytes written through a pointer and converted field by field by the binding (hand returns 7 bytes).
