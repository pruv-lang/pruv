# LMAP-AEB: MCP registry checks (Lair fc7754176)

The benchmark covers the pure checks and name transformations of Lair's MCP registry. Hand Rust and Pruv
share the same structure, and Node runs the pinned TypeScript as the output judge.

## Pieces

| Lair source | Lines | Port |
|---|---|---|
| `src/shared/mcp-field-rules.ts`, `ENV_NAME`, `HEADER_NAME`, `FORBIDDEN_HEADERS` | 2–4 | Field-name byte classes and forbidden-header lookup |
| `src/backend/mcp-registry.ts`, `MAX_SLUG`, `SLUG` | 27, 32 | Slug limits and byte classes |
| Same file, `McpProblem`, `bad`, `record` | 37–42 | Judge helpers |
| Same file, `mcpSecretKey`, `mcpOAuthSecretKey`, `mcpSecretKeysOf` | 46–59 | Key builders and the ordered walks over `McpField` lists |
| Same file, `slugProblem`, `fieldNameProblem` | 237–244, 245–253 | Optional problems and optional display text |
| Same file, `labelSlug` | 273–276 | Deterministic slug base and the absence of a valid base |
| Same file, `McpVerdict`, `McpJudgement`, `judgeMcpTool` | 440–462 | Typed policy, verdict and fingerprint-change checks |
| Same file, `codexTableNames` | 504–513 | Table-name span and first-seen deduplication |

The runner checks the full SHA-256 of each of the ten source ranges. Host stubs supply the case's
fingerprint, an i18n message key and a marker for a random fallback. URL validation and configuration
I/O are outside the benchmark.

## Port

- A deny server default hides a tool only when there is no tool rule. A rule with policy deny yields
  `Deny`; a rule with policy ask yields `Ask` or `AskWrite`. An allow rule with the matching fingerprint
  yields `Allow`. An allow rule with a missing or different fingerprint produces an ask verdict and
  the changed flag. The harness carries missing and empty fingerprints separately.
- Rule and fingerprint presence use `Option`. The harness reduces annotation inputs to the strict
  read-only flag and converts the input and output packet fields at the calls.
- The key lists use `Vec<McpField>`. The key builder keeps its length contract, and both versions skip
  a field name longer than 2^30 bytes before calling it. The env fields are walked before the header fields.
- A quoted or bare table name is returned as an optional span. The Pruv range finder proves both UTF-8
  boundaries and the caller slices with those facts (SPEC R-6b-5).
- A label separator is written between two retained runs only when a byte can follow it within the
  cap. A label with no valid base returns `None`, leaving the random choice to the host.

## Known differences (KD)

| Row | Behavior | Judge edit |
|---|---|---|
| KD-1 | Table-name whitespace uses the ASCII whitespace class. | Replace the two whitespace classes surrounding the table heading. |
| KD-2 | Label folding maps ASCII uppercase letters to lowercase. | Edit the case-folding call that starts the replacement chain. |
| KD-3 | A display-name cut leaves out a surrogate pair when the pair cannot fit. | Route the four display-name slices through the UTF-16 helper. |

Each edit has an asserted hit count. The forbidden-header fold is exact, since field validation allows
ASCII header names and none of the forbidden names has a non-ASCII case equivalent.

## Run

```sh
python3 bench/l3/mcpcheck/run.py --only structure
python3 bench/l3/mcpcheck/run.py --only cases --lair-copy DIR
python3 bench/l3/mcpcheck/run.py --only mutants --lair-copy DIR
python3 bench/l3/mcpcheck/run.py --only perf --rounds 9
```

The case and mutant checks use Node 26 and the local Lair checkout or the two pinned paths under
`--lair-copy DIR`. The runner compares signatures, control-flow and allocation operation sequences
for all functions and compares each type declaration. Its outputs are in the ignored `work/` folder.

The smoke alternates hand and Pruv and checks matching results. It records time, allocation count and
peak heap above fixture baseline per cell in `work/smoke.json`. M uses 32 tools, a 4 KiB config, a
40-byte label and 32 fields per kind. L uses 10,000 tools, a 4 MiB config, a 64 KiB label and 1,000
fields per kind.

## Results (2026-12-11)

The default dataset has 7,972 cases, including 75 fixed re-pin cases. The fixed cases cover six rule
states across three server policies and both confirm-writes and read-only settings, plus empty tool
names under each server policy. The suite has 39 mutants and compares 24 functions and 9 types.

On PC Linux, hand Rust and both Pruv back ends matched all 7,972 specification results. Structure reported
zero differences. All 39 mutants were detected (16 by output, 23 by proof). The nine alternating smoke rounds
(WSL one-minute load 0.66–0.77) recorded equal allocation counts and peak heap in each cell.

| back end | benchmark | M time ratio | L time ratio |
|---|---|---:|---:|
| rs/rust | verdict | 1.2453x | 1.1309x |
| rs/rust | codex | 0.9517x | 0.9642x |
| rs/rust | label | 0.9796x | 1.0053x |
| rs/rust | keysof | 0.9549x | 1.0429x |
| rs/llvm | verdict | 6.3892x | 5.1307x |
| rs/llvm | codex | 0.9455x | 1.0209x |
| rs/llvm | label | 1.1495x | 1.1693x |
| rs/llvm | keysof | 1.0738x | 1.0472x |

The LLVM verdict cell calls both verdict and changed. Each typed entry builds and validates the optional
tool rule representation, including its active fingerprint descriptor. The cell recorded zero allocations
in both implementations.

## Previous pin performance (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These measurements used the previous port shape.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | verdict M | 1.170 (1.138-1.988) | over hand in every run |
| rs/rust | codex M | 0.994 (0.986-1.038) | noise band (under median) |
| rs/rust | label M | 0.983 (0.961-1.002) | noise band (under median) |
| rs/rust | keysof M | 1.010 (0.803-1.024) | noise band (over median) |
| rs/rust | verdict L | 1.154 (1.148-1.255) | over hand in every run |
| rs/rust | codex L | 1.008 (0.965-1.014) | noise band (over median) |
| rs/rust | label L | 1.015 (0.987-1.037) | noise band (over median) |
| rs/rust | keysof L | 0.965 (0.936-1.024) | noise band (under median) |
| rs/llvm | verdict M | 1.380 (1.279-2.473) | over hand in every run |
| rs/llvm | codex M | 1.024 (0.996-1.064) | noise band (over median) |
| rs/llvm | label M | 1.163 (1.109-1.496) | over hand in every run |
| rs/llvm | keysof M | 0.832 (0.552-0.845) | at or under hand |
| rs/llvm | verdict L | 1.269 (1.252-1.346) | over hand in every run |
| rs/llvm | codex L | 1.026 (1.008-1.034) | over hand in every run |
| rs/llvm | label L | 1.113 (1.099-1.135) | over hand in every run |
| rs/llvm | keysof L | 0.879 (0.855-0.952) | at or under hand |
