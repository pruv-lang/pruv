# Participant run UI decisions

The oracle uses Lair commit `8bd72631`. Line numbers refer to
`src/renderer/participant-run-ui.ts` unless noted. The judge checks SHA-256
digests of the original UTF-8 lines, excluding line terminators, before running
the extracted TypeScript in a VM with host stubs.

| Entry | Lair lines | Result |
| --- | --- | --- |
| `boundary_code` | 23–27 | Empty, available, or reason (0–2) |
| `keys_line_mask` | 30–33 | Anthropic bit 0, OpenAI bit 1 |
| `run_allow_state` | 38–50, 57 | Editor row, policy, checked and disabled bits, then description code |
| `toggle_needs_confirm` | 62–64 | Confirm before turning on |
| `owner_sees` | 79–81 | Owner view of a participant session |
| `run_view_present` | 101–104 | A truthy person ID and a run record |
| `project_id_source` | 106–108 | Missing, own ID, or path match (0–2) |
| `is_editor` | 111–113 | At least one editor role (code 1) |
| `may_run` | 116–119 | View and nonempty project ID with host membership |
| `participant_run_provider` | 128–131, contracts.ts 1736–1737 | Engine-to-provider mapping |
| `run_session_provider` | 124–133 | Provider for an eligible session |
| `key_tail_start` | 131–133, 252 | UTF-8 byte offset of first ASCII alphanumeric; −1 for missing or empty, length if fully stripped |
| `run_open` | 136–138 | Eligible session and connected guest |
| `has_key_tail` | 141–144, 292–297 | Nonempty stripped tail |
| `default_model_swap` | 17, 204 | ASCII-trimmed equality with the old engine's default |
| `input_blocked` | 210–211, 223, 256–258 | Busy or empty after ASCII trim |
| `remove_disabled` | 252, 259 | Busy or empty after prefix stripping |

Engine codes 0 and 1 stand for Claude and Codex. Provider codes 0 and 1
stand for Anthropic and OpenAI. A provider result of −1 represents null.
The `run_allow_state` contract accepts 0 (undefined), 1 (true), and 2 (false)
for the policy input. Roles and membership arrive as host facts. For
`project_id_source`, an empty own ID still wins. For `may_run`, a null or
empty project ID fails. The harness maps nullable strings to empty strings
at the Rust and Pruv boundary and passes the original values to the oracle.
The key tail entry returns an offset so the host can borrow the suffix.

## Running

Use Node with `node:module.stripTypeScriptTypes`, Python 3, rustc, an installed
Pruv compiler and its verifier dependencies, and Clang with LLVM IR support.
Build outputs go to a temporary directory under this piece.

```sh
PRUVC_RS=/path/to/pruvc python3 -B bench/l3/joinrun/run.py --lair-copy /path/to/lair-copy --rounds 2
```

The copy must contain the two paths under `src/` at the pinned line contents.
This mode needs no Lair Git checkout. Without `--lair-copy`, the runner reads
the pinned revision using `git show` in `LAIR_REPO` (default `~/Projects/lair`).
Use `--seed`, `--random`, or `--only hand|cases|mutants|perf` to select a run.

The default run checks hand Rust and both Pruv back ends against the same
boundary and seeded fixtures. Five source mutations must be rejected by the
verifier or produce wrong answers in the judge. Verification timeouts and
build failures fail the mutation run. The four timing cells cover allowance M,
tail M, tail L with a long punctuation prefix, and project eligibility M.
Hand and Pruv alternate order by round. The printed Pruv/hand ratios (above 1 means Pruv is slower) have
no performance threshold.

## Known differences and proof coverage

| Rules | Known difference | Example |
| --- | --- | --- |
| Model swap, input blocked | Lair uses JS Unicode trim. The port trims bytes 9–13 and 32. The judge evaluates the ASCII specification independently and prints the differing Lair result. | U+00A0, U+3000, and U+FEFF around a default give Lair true and spec false. With only that whitespace and busy false, Lair blocks the input and the port permits it. |

Provider strings outside the host union and strings with unpaired surrogates
are outside the host types. Out-of-range engine codes exercise the rejecting
provider branches.

LMAPKO-G1 applies to Pruv's direct `str` indexing. The language requires an
`i64` index there, and its string boundary and subview APIs also take
`i64`. Both implementations scan borrowed `u8` bytes with `usize` positions.
Pruv converts positions at the string contract and subview boundaries. Hand
Rust casts only for the signed key-tail result and its length comparison.

The model-swap public contract proves the invalid-engine case, lengths below
each default, and exact byte equality at each default's length. Equality
after trimming longer inputs is checked by the judge. The executable code
uses a borrowed subview. A probe using `string_eq(subview(...), ...)` in an
`ensures` was rejected with `type/view_context`, so the public contract leaves
arbitrary padding to the judge.
