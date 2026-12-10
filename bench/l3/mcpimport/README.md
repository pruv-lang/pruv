# LMAP-BL / LMAP-ZV: MCP import pieces: JSONC text step, trailing commas, path compare, variables, secret flags (Lair @ dc75b4738)

The pure pieces of Lair's MCP import (`src/backend/mcp-import-sources.ts`):
- the text step of `parseJsonc`;
- `removeTrailingCommas`;
- `samePathText`;
- `findVariables` and `commandKinds`;
- `SECRET_FLAG`;
- `secretLooking`.

The hand Rust came first (`hand/mcpimport.rs`). The Pruv port (`root.pruv`) has the same structure, and contracts pin
the boundaries. The judge is Node. It runs Lair's exact lines, each range asserted by line number and sha256 (the LMAP-O judge form).
`node:fs`, `node:path` and `node:os` are never loaded.

## Pieces (Lair commit dc75b4738)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `parseJsonc` up to `JSON.parse` | 118-143 | `is_ws`, `string_end`, `line_end`, `block_end -> Option<usize>`, `jsonc_text -> Option<String>` (None = Lair's throw) |
| `removeTrailingCommas` | 145-166 | `remove_trailing_commas` (a dropped comma ends a span) |
| `samePathText` | 230-233 | `lower`, `enum Platform { Darwin, Win32, Other }`, `same_path_text` |
| `McpVariableKind`, `findVariables` | 292, 294-305 | `enum VarKind { Input, FileRef, Variable }`, `enum ReconnectKind`, `is_name_start`, `is_name_byte`, `is_hex`, `starts_at`, `close_from`, `body_kind -> VarKind`, `dollar_name`, `percent_name` (the regexes as fns, LMAPAL-G2), `find_variables -> Vec<VarKind>` |
| `SECRET_FLAG` | 326 | `fold_at`, `secret_flag` (the regex as a fn, LMAPAL-G2) |
| `commandKinds` | 359-362 | `command_kinds -> Vec<ReconnectKind>` |
| `secretLooking` | 456-468 | `arg_secret` (one loop step), `secret_looking(args, keys, escaped)` |

`ReconnectKind { Input, FileRef, CommandVariable }` is the subset of `McpImportReconnect`'s seven members
(`src/shared/mcp-types.ts`) that `commandKinds` can return.

The callee `redactProviderKeys` (`src/backend/provider-accounts.ts` 27, 171-186, 248-340) is copied unchanged from
`bench/l3/keyredact` as of LMAP-ZP (local main b8380fd0) into hand and root.pruv: `Run`, `redacted`, `push_span`,
`index_of`, `failure_table`, `occurrence_runs`, `merge_run_lists`, `form_runs`, `runs_of`, `replace_runs` and
`redact_provider_keys`, with ZP's contracts. The module sets `everKeys` / `everKeysEscaped` arrive as the params
`keys` / `escaped`. The judge runs the real callee lines, and its glue `setKeys` fills the sets.

The judge runs 83 + 110 lines in 8 + 3 ranges of dc75b4738, each asserted by line number and sha256 (no Lair text is
committed). The glue adds:
- the import of `redactProviderKeys` as a relative `.ts` import;
- one export line for the private names;
- `tablesOf` (a fresh `failureTable`; only `.fail` is read);
- `setKeys`.

The `J` cases cover `parseJsonc`'s text step. While a case runs, `JSON.parse` is swapped for a recorder. The judged
value is therefore the exact string Lair hands to `JSON.parse` (`removeTrailingCommas` of the stripped text), or the
throw for an unclosed `/*`. The port's matching value is `remove_trailing_commas` of `jsonc_text(t)` when it is `Some`.

Not ported (brief): `readSourceEntry`, `typeOf`, `authOf`, `scalarMap`, `scrubValues` (LG-16), the source locations
and the file reads.

### Bytes and units

Lair walks UTF-16 units and the port walks UTF-8 bytes. The two give the same result for these reasons:
- Every byte the walks test (`"`, `\`, `/`, `*`, `,`, `}`, `]`, `{`, `$`, `%`, `=`, LF, ASCII space, letters) is ASCII.
  An ASCII byte never occurs inside a multi-byte UTF-8 sequence.
- Every cut falls at an ASCII byte or at the text end, so the kept spans are the same text.
- A `\` escape skips one unit in Lair and one byte in the port. When a multi-byte character follows the `\`, the port
  lands inside that character. The next tested byte is still the first ASCII byte after it, the same place Lair reaches.
- `SECRET_FLAG` is `/i` without the `u` flag, so it folds ASCII only. `ſ` and the Kelvin sign do not match `s` / `k`,
  and the byte class `[a-z0-9-]` is exact.
- In `secretLooking`, the `=` index, `length > eq + 1` and `redacted !== arg` give the same answer in bytes as in units.

The `close` cache in `find_variables` keeps the first `}` at or after the last search start. A match start's literal
head (`${`, `{env:`, `{file:`) holds no `}`, so that `}` is also the first one after the match. It is the same `}` the
lazy `[^}]*` would end at.

## Run

```
python3 bench/l3/mcpimport/run.py --only cases             # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/mcpimport/run.py --only mutants           # root.pruv mutants on rs/rust
python3 bench/l3/mcpimport/run.py --only perf --rounds 9   # M and L cells vs hand, both back ends
```

`cases` needs Node 26 and the Lair repo (`LAIR_REPO`, default `~/Projects/lair`, read with `git show dc75b4738:...`),
or `--lair-copy DIR` holding `DIR/src/backend/...` at that commit. Outputs go to `work/` (ignored). Every run also
checks the structure: every fn and type of root.pruv and hand, with params and results, in file order. rs/llvm links
through `tests/llvm_lto.py` `host_objects`.

Perf cells:

| cell | M | L |
|---|---|---|
| jsonc (`jsonc_text` + `remove_trailing_commas` on a settings.json) | 4 KB | 4 MB |
| vars (`find_variables` on an MCP value) | 64 B | 64 KB |
| secret (`secret_looking`, 8 keys, 2 escaped forms) | 8 args | 10,000 args |

M cells repeat 256 times per round, and vars repeats 16 times more.

## Known differences (KD)

| row | kind | what | judged by |
|---|---|---|---|
| KD-1 | intent | Lair's `\s` (the comma look-ahead in `removeTrailingCommas` and the `$NAME` lead in `findVariables`) also takes Unicode white space (NBSP, U+2028, BOM, U+3000, ...). The port takes ASCII white space only. | spec.ts (ASCII `[\t\n\v\f\r ]`) |
| KD-2 | intent | `toLowerCase()` in `samePathText` folds every cased letter (`É`→`é`, U+212A→`k`, fullwidth `Ａ`→`ａ`). The port folds `A-Z` only. | spec.ts (A-Z fold) |

There are no bug or accident rows.

## Results (2026-12-04, history: Lair a82308fe, i64 shape)

- Source: 83 lines in 8 ranges of `mcp-import-sources.ts` and 110 lines in 3 ranges of `provider-accounts.ts` match
  a82308fe.
- Cases (Mac): 8443 in all, from boundary pins plus 6000 random cases (seed 1):

  | J | C | V | K | P | F | S |
  |---|---|---|---|---|---|---|
  | 1073 | 1073 | 1079 | 1079 | 1069 | 1043 | 2027 |

  The pins include the brief's `%E2%80%`, `%A%` and `%AB%C%`.
- rs/rust: **0 unexplained differences**. rs/llvm: **0 unexplained differences**.
- KD judged by spec: 87 (KD-1: J 26, C 29, V 11, K 11; KD-2: P 10).
- Mutants (rs/rust): 31 of 31 killed (see `run.py` MUTANTS). 28 were detected by cases and 3 were rejected by
  `ensures`, `index_oob` or `invariant_preserved`.
- Structure: 34 fns in root.pruv and 34 in hand, with the same names in the same order. Diff 0.

### Perf (Mac fallback: the PC Linux lane answered 91 busy; 9 rounds, median; ratio = Pruv / hand)

| cell | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| jsonc | 0.947 | 0.970 | **1.073** | 1.030 |
| vars (`find_variables`) | 0.939 | 0.899 | 0.930 | 0.729 |
| secret (`Vec<String>` args) | 0.931 | 0.957 | 1.012 | 0.878 |

Allocations are equal in every cell (jsonc 512 / 2, vars 4096 / 176, secret 2048 / 10000 per round, M / L).

- `find_variables` stays under 1.05 on rs/rust, so LMAPAY-P1 does not apply.
- The `Vec<String>` cell (secret) stays under 1.05 on rs/llvm, so LGLLVM6-V1 does not apply. The secret rs/llvm cells
  are still kept off the gate, as the brief asks.
- jsonc rs/llvm M at 1.073 is open. Its cause is not split by asm. It is a candidate for the per-push `str` guard row
  (LG-LLVM-6 group); see NOTES.

An earlier run had jsonc at 1.05-1.12 because the harness ran `from_utf8` on the Pruv `String` before passing it on.
The hand lane does no such check. The perf lane now passes it unchecked (`st_perf`), and the case lane still checks.

## Gaps

- LMAPAL-G2: the regexes and the `SECRET_FLAG` constant as fns.
- LG-14 / LMAPBC-G1: no element length in a requires. An arg over 2^30 is never redacted (a run-time skip in
  `arg_secret`, in hand too).
- LMAPPLAN158-G1: a `ref [u8]` element passed to a `u8` param (or compared with a `u8` call result) types as i64, so
  the byte is bound to a local first (Pruv only).
- Language-forced differences in Pruv bodies: the run-time guards before `subview` / `secret_flag` in `arg_secret` and
  before the push in `find_variables` (they state what hand's slice index checks).

## Contracts

- `string_end`: past `i`, at most `len + 1`; inside the text ⇒ a `"`.
- `line_end`: between `i` and `len`.
- `block_end`: `Some` ⇒ a `*/` at or after `from`.
- `jsonc_text`: `Some` text no longer than the input; empty input ⇒ `Some`. (The old "not ok ⇒ empty text" has no
  counterpart: `None` carries no text.)
- `remove_trailing_commas`: the result is no longer than the input.
- `same_path_text`: different lengths ⇒ false; true on `Platform::Other` ⇒ every byte equal.
- `close_from`: the first `}` at or after `from` (none before it).
- `dollar_name` / `percent_name`: under 2 / 3 bytes ⇒ false; true ⇒ a `$` / `%` is in the text.
- `find_variables`, `command_kinds`: under 2 bytes ⇒ empty. (The old code-range ensures are now the enum types.)
- `secret_flag`: under 6 bytes ⇒ false; true ⇒ a leading `-` and every later byte in `[a-zA-Z0-9-]`.
- `secret_looking`: no args ⇒ false.
- Entry requires: every text param is at most 2^30 bytes.

## Results (LMAP-ZV: Lair dc75b4738, Rust shape)

- Source: 83 lines in 8 ranges of `mcp-import-sources.ts` and 110 lines in 3 ranges of `provider-accounts.ts` match
  dc75b4738 (line number and hash).
- Cases (Mac): 9731 in all: boundary pins, 6000 random cases (seed 1) and 1288 fixed cases.

  | J | C | V | K | P | F | S |
  |---|---|---|---|---|---|---|
  | 1263 | 1263 | 1305 | 1305 | 1181 | 1157 | 2257 |

- rs/rust: **0 unexplained differences**. rs/llvm: **0 unexplained differences**.
- KD judged by spec: 111 (KD-1: J 32, C 35, V 17, K 17; KD-2: P 10).
- Mutants (rs/rust, PC Linux): 33 of 33 killed; `ws_vt` and `path_len` are rejected by the prover, the rest are
  detected by cases.
- Structure: 36 items (32 fns, 4 types) in root.pruv and in hand, same signatures in the same order. Diff 0.

### Perf smoke (PC Linux, 15 rounds, median, 1-min load 1.0; ratio = Pruv / hand)

| cell | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| jsonc | 0.975 | 1.001 | 1.048 | 1.026 |
| vars (`find_variables`) | 0.969 | 0.885 | 1.001 | 0.991 |
| secret (`Vec<String>` args) | 0.838 | 0.868 | 0.787 | 0.885 |

Allocations and peak heap are equal (Pruv / hand) in every cell except rs/llvm `vars`:

| rs/llvm cell | allocs per round | peak heap (B) |
|---|---|---|
| vars M | 8192 / 4096 (2.0x) | 256 / 256 |
| vars L | 192 / 160 (1.2x) | 49152 / 6144 (8.0x) |

On rs/llvm a `Vec<VarKind>` element is 8 bytes and the binding re-collects it into a new Vec of the 1-byte Rust enum
(LMAPZV-P4 / P5, same class as LMAPYC-P1).


## Perf (PC Linux, REMEAS-2, K=5; history: Lair a82308fe, i64 shape)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | jsonc L | 0.898 (0.885-0.902) | at or under hand |
| rs/rust | secret L | 1.005 (0.976-1.016) | noise band (over median) |
| rs/rust | vars L | 0.861 (0.848-0.911) | at or under hand |
| rs/rust | jsonc M | 0.886 (0.879-0.920) | at or under hand |
| rs/rust | secret M | 1.014 (0.987-1.035) | noise band (over median) |
| rs/rust | vars M | 0.889 (0.873-0.927) | at or under hand |
| rs/llvm | jsonc L | 1.059 (1.051-1.063) | over hand in every run |
| rs/llvm | secret L | 0.974 (0.963-0.981) | at or under hand |
| rs/llvm | vars L | 1.004 (0.982-1.008) | noise band (over median) |
| rs/llvm | jsonc M | 1.138 (1.098-1.190) | over hand in every run |
| rs/llvm | secret M | 0.876 (0.854-0.916) | at or under hand |
| rs/llvm | vars M | 0.851 (0.804-0.878) | at or under hand |
