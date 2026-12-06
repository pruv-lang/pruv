# Rules request arguments

This LMAP-KR piece ports the request validation and argument selection in Lair
`src/backend/requests/rules.ts` at commit `8bd72631`. The Node judge executes
the pinned lines for `isForAi`, `aiReadArgs`, `memoryAction`,
`projectRulesAction`, `commonRulesAction`, and `expectedRevisionOf`
after checking each copied line and constant against its source. It uses Node's
TypeScript stripping and native path semantics. The identifier and memory
filename predicates are host dependencies transcribed from the same commit.

`hand/rulesargs.rs` and `root.pruv` use the same borrowed arguments,
byte and slice loops, and allocation-free implementation. `harness.rs`
dispatches the same input to both lanes. `judge.mjs` derives the input
flags from raw JavaScript values and checks the wire key or the full accepted
object, including optional property presence. `run.py` runs both compiler
backends and requires each mutation to fail verification or differ in the judge.

## Encoding

| Entry | Inputs and results |
| --- | --- |
| `is_version` | Exactly 64 bytes, each a lowercase ASCII hex digit. |
| `has_rules_marker` | The exact end marker or the start prefix with zero or more ECMAScript whitespace characters after `<!--`. |
| `engine_mask` | Inputs are zero-based `ENGINE_IDS` indices. Unknowns contribute no bit. Result is the deduplicated mask in engine table order. |
| `ai_read_bits` | 0 for non-AI, 1 for AI, 3 for AI with defined offset. |
| `expected_revision_of` | State 1 returns -1 for null. State 2 returns the integer value within 0 through 9007199254740991. All other inputs return -2. |
| `memory_code` | Kinds 0 list, 1 read, 2 write, 3 forget. Errors -1 request, -2 name, -3 version. List 0, read 8 plus AI bits and 4 for an AI string version, forget 16, write 24. |
| `project_code` | Kinds 0 list, 1 read, 2 write. Names are zero-based `PROJECT_RULE_NAMES` indices (0 through 4). Errors -1 request, -2 name. List returns AI bits, read 8 plus AI bits and 4 for an AI string version, write 16. |
| `common_code` | Kinds 0 read, 1 save, 2 resolve. Scope and consent use 0 undefined, 1 recognized scope or array respectively, 2 invalid. Errors -1 request, -2 size, -3 marker, -4 engines, -5 consent, -6 revision. Non-AI read 0, AI read 8 plus flags 1 offset, 2 scope, 4 revision. Save 16, resolve 24. |

Other kind codes mean an unknown operation. The host checks object shape and
identifiers, computes the name and engine indices, records field types and
presence, and retains passthrough values. Memory and project write limits use
UTF-16 units. Common save counts UTF-8 bytes. Consent is passed as UTF-16 path
lengths, with -1 for a non-string or relative path. The host calls
`engine_mask` and `expected_revision_of` to reconstruct accepted common
saves and uses the revision entry for accepted resolves.

## Contracts

`is_version`, `contains` and `expected_revision_of` are pinned exactly.
`has_rules_marker` is only partly pinned: a text shorter than 20 bytes never
matches, and the 20-byte `<!--lair:rules:start` always matches. `engine_mask`
is pinned for the empty list and for lists of exactly one first or last engine,
plus its range. The remaining marker positions, whitespace forms and mask bits
rest on the Node judge.

## Running

Use an existing `pruvc-rs`, Node with `stripTypeScriptTypes`, the compiler's
solver, `rustc`, and Clang for LLVM linking.

```sh
PRUVC_RS=/path/to/pruvc python3 bench/l3/rulesargs/run.py --lair-copy .lair-copy-kr
PRUVC_RS=/path/to/pruvc python3 bench/l3/rulesargs/run.py --lair-copy .lair-copy-kr --perf
```

Without `--lair-copy`, the driver reads the four pinned files via
`git show` in `/Users/spica4345/Projects/lair`. Use `--seed` and
`--random` to change generated coverage. The `--perf` timing cells (smoke only) measure
the 32 KiB common save marker scan, a valid 64-byte version and a small
memory read on both lanes. They report median time, allocations during the
timed calls and a result checksum.

## Known limits

Unpaired UTF-16 surrogates are checked in Node only (gap row LMAPKJ-C1): Rust
and Pruv `str` hold valid UTF-8, so the judge does not send such a case to
either lane. Path checks use the running Node platform's
`isAbsolute`. The fixtures use plain request data.

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 1.9-2.3 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | common | 0.986 (0.968-1.009) | noise band (under median) |
| rs/rust | version | 0.997 (0.967-1.006) | noise band (under median) |
| rs/rust | memory | 1.000 (0.981-1.002) | noise band (under median) |
| rs/llvm | common | 0.978 (0.974-1.008) | noise band (under median) |
| rs/llvm | version | 1.070 (1.052-1.079) | over hand in every run |
| rs/llvm | memory | 3.814 (3.806-3.819) | over hand in every run |
