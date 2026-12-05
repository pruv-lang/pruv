# LMAP-BE: MCP registry checks: secret keys, slug and field-name rules, label slug, tool verdict, codex table names (Lair @ 7afd7290)

The pure checks of Lair's MCP registry: the secret-store key names (`mcpSecretKey`, `mcpOAuthSecretKey`,
`mcpSecretKeysOf`), the engine-visible slug rule (`slugProblem`), the env / header name rules (`fieldNameProblem` with
`ENV_NAME`, `HEADER_NAME`, `FORBIDDEN_HEADERS`), the slug drawn from a label (`labelSlug`), one tool's verdict
(`judgeMcpTool`) and the server names in a Codex `config.toml` (`codexTableNames`). Hand Rust first
(`hand/mcpcheck.rs`), Pruv in the same structure (`root.pruv`), contracts pin the boundaries. Node runs the Lair lines
as the judge.

## Pieces (Lair commit 7afd7290)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/shared/mcp-field-rules.ts` `ENV_NAME`, `HEADER_NAME`, `FORBIDDEN_HEADERS` | 2-4 | `env_name`, `is_tchar`, `header_name`, `lower`, `eq_fold`, `forbidden_header` (regexes and the Set as fns, LMAPAL-G2) |
| `src/backend/mcp-registry.ts` `mcpSecretKey`, `mcpOAuthSecretKey`, `mcpSecretKeysOf` | 44-57 | `mcp_secret_key` (kind env 0 / header 1), `mcp_oauth_secret_key` (part token 0 / client 1 / client-secret 2), `mcp_secret_keys_of` (McpField lists as per-field columns `names: Vec<String>`, `secret: Vec<bool>`, LMAPAM-P1) |
| same file, `MAX_SLUG`, `SLUG`, `slugProblem` | 25, 30, 235-241 | `is_slug_byte`, `slug_problem` (0 ok, format 1, doubleUnderscore 2, edgeUnderscore 3, reserved 4) |
| `fieldNameProblem` | 243-251 | `cut_units` (`slice(0, 40)` in UTF-16 units), `field_name_problem` (0 ok, badHeaderName 1, forbiddenHeader 2, badEnvName 3), `field_name_shown` (the `name` param of the message: cut to 40 units, whole for forbiddenHeader) |
| `labelSlug` | 271-274 | `is_alnum`, `label_slug_base`: the base, `''` when Lair would draw `s<random hex>` (the host draws it) |
| `McpVerdict`, `McpJudgement`, `judgeMcpTool` | 438-460 | `tool_verdict` (allow 0, ask 1, deny 2, hidden 3, ask with writeConfirm 4), `tool_changed`; the host computes `toolFingerprint` and passes it |
| `codexTableNames` | 502-511 | `is_space`, `is_name_byte`, `starts_at`, `Span`, `name_span` (the regex as one forward pass), `includes` (the Set as Vec + linear find, LMAPBB-G1), `codex_table_names` |

Helpers the judge needs: `McpProblem`, `bad`, `record` (35-40). The judge runs 79 lines in 9 pieces, each asserted once
against the file at 7afd7290, plus one export line for the private `slugProblem`, `fieldNameProblem`, `labelSlug`.
PRELUDE stubs `wire`, `toolFingerprint` (the case's fingerprint) and `randomBytes` (a marker, so the judge sees the
fallback).

Not ported: `urlProblem` (253) and `shownUrl` (WHATWG `URL` parsing: a candidate LG row, see NOTES), the config
readers and writers.

Port notes:
- `judgeMcpTool`'s inputs: `name` is `typeof toolRaw.name === 'string' ? toolRaw.name : ''`; the rule as `has_rule`
  (own property), its policy code and fingerprint (`''` when absent: `toolFingerprint` gives 16 hex digits, never
  `''`); `has_annotations` = `record(toolRaw.annotations)`, `read_only_hint` = `readOnlyHint === true`. The judge feeds
  absent / null / array / `{}` / `readOnlyHint` true, `'true'`, 1 / a string.
- `labelSlug` in one pass: lower (ASCII, KD-2), runs of `[^a-z0-9_]` and `_` become one `_`, edges trimmed,
  `slice(0, 24)`, a trailing `_` trimmed. A separator is written only between two kept runs and only if a byte fits
  after it within 24, which is the same as the five replaces.
- `codexTableNames`: `split(/\r?\n/)` (a CR right before the LF ends the line too); the regex is deterministic per part
  (`\s*`, the literal, one of three name forms, `(?:\.[^\]]*)?` stops at the first `]`, `\s*`, `#` then any byte but
  CR / U+2028 / U+2029), so one forward pass. A name whose span is not on char boundaries cannot occur (all
  delimiters are ASCII); the check stays for the `subview` contract.
- `mcp_secret_keys_of` skips a name over 2^30 bytes (never hit): the key builder needs `len(name) <= 2^30` for the
  `string_push_str` 2^40 bound, and a requires cannot read a `Vec<String>` element's length (LG-14 / LMAPBC-G1). Hand
  has the same check.
- Kelvin sign U+212A and U+0130 (`İ`): `toLowerCase()` gives `k` and `i̇`, so Lair keeps a `k` / `i` the port drops
  (KD-2). `FORBIDDEN_HEADERS.has(name.toLowerCase())` only runs after `HEADER_NAME` passed (ASCII only), so the
  ASCII fold is exact inside `fieldNameProblem`; the standalone `R` case folds `A-Z` in the spec too.

## Run

```
python3 bench/l3/mcpcheck/run.py --only cases             # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/mcpcheck/run.py --only mutants           # root.pruv mutants on rs/rust
python3 bench/l3/mcpcheck/run.py --only perf --rounds 9   # M and L cells vs hand
```

`cases` needs Node 26 and the Lair checkout (`git show 7afd7290:...`), or `--lair-copy DIR` holding the two `src/`
files at that commit. Outputs go to `work/` (ignored). Every run also checks the structure (fn names of root.pruv and
hand in file order). Perf cells: M = 32 tools / 4 KB config / 40-byte label / 32 fields, L = 10,000 tools / 4 MB /
64 KB / 1,000.

## Known differences (KD)

| row | kind | what | judged by |
|---|---|---|---|
| KD-1 | intent | `\s` in `codexTableNames`' regex also takes Unicode white space (NBSP, U+2028, BOM, U+3000, ...); the port takes ASCII white space only. | spec.ts (ASCII `[\t\n\v\f\r ]`) |
| KD-2 | intent | `toLowerCase()` in `labelSlug` folds every cased letter (`É`→`é`, U+212A→`k`, `İ`→`i̇`); the port folds `A-Z` only, so such letters become separators. | spec.ts (A-Z fold) |
| KD-3 | intent | `name.slice(0, 40)` in `fieldNameProblem`'s messages may cut a surrogate pair and keep the lone high half (EF BF BD once encoded); the port leaves the whole pair out. | spec.ts (`cut40` drops a trailing high surrogate) |

No bug or accident rows.

## Results (2026-12-04)

- Source: 79 lines in 9 pieces match 7afd7290 once each.
- Cases (Mac): 7897 (R 1188, N 1438, K 50, O 15, S 487, L 639, B 898, V 1794, T 1388; boundary pins + 6000 random,
  seed 1). rs/rust: **0 unexplained differences**; rs/llvm: **0 unexplained differences**. KD judged by spec: 564
  (KD-1 29, KD-2 518, KD-3 17).
- Mutants (rs/rust): 37 of 37 killed (see `run.py` MUTANTS; detected by cases or rejected by `ensures`,
  `invariant_preserved`, `utf8_boundary`).
- Structure: 24 fns in root.pruv, 24 in hand, same names in the same order. Diff 0.

### Perf (PC Linux lane; 9 rounds, median; ratio = Pruv / hand; allocs per round Pruv/hand)

| lane | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| verdict (`tool_verdict` + `tool_changed` per tool) | **1.182** | **1.181** | **1.200** | **1.264** |
| codex (`codex_table_names`) | 0.908 | 1.003 | 1.005 | 1.043 |
| label (`label_slug_base`) | 0.929 | 0.994 | **1.238** | **1.189** |
| keysof (`mcp_secret_keys_of`) | **1.462** | **1.290** | 0.986 | 1.042 (LMAPAU-P1, off gate) |

Allocs equal everywhere but rs/llvm keysof L (4044/4036: the LMAPAU-P1 entry glue for two `Vec<String>` params of
1,000). An earlier run had label rs/rust at 1.78 / 1.84 with twice the allocs: `string_to_str(out)` clones; the port now
passes the `String` to the `str` param directly (borrowed). Open cells (causes not split by asm, cited rows):
- verdict 1.18-1.26 both backends: the two pub entries per tool re-run their entry checks (three `str` 2^40 guards
  each, the `rule_policy` / `default_policy` range requires) inside the loop; hand has none. LMAPI-N2 /
  CONTRACT-ENTRY.
- keysof rs/rust 1.29 / 1.46: `out = vec_push(move out, ...)` per key (LMAPAY-P1, VEC-PUSH-1) plus the per-read
  element 2^40 guard on `vec_get` (PERFRM4-E1 group); rs/llvm runs at 0.99 / 1.04.
- label rs/llvm 1.19 / 1.24: per-push `string_push_char` guard (LMAPAN-P2 -> LG-LLVM-6).
- codex rs/llvm L 1.043: LMAPAT-P1 range (LG-LLVM-6).

## Gaps

- LMAPAL-G2: the regex constants and the Set as fns.
- LMAPAM-P1: McpField lists as per-field columns.
- LMAPAU-P1: rs/llvm `Vec<String>` entry glue; keysof rs/llvm cell kept off the gate (ratio above).
- LG-14 / LMAPBC-G1: no `len(v[i])` for `Vec<String>` in a requires, so the 2^30 name bound is a run-time skip.
- LMAPBB-G1: the codex name Set as Vec + linear find.
- LMAPAY-P1, LMAPI-N2, LMAPAN-P2, LMAPAT-P1: perf rows above.
- New candidate (NOTES): `urlProblem` / `shownUrl` need a WHATWG URL parser.

## Contracts

- `env_name` / `header_name`: empty or over 64 / 128 ⇒ false; all `a-z` of a valid length ⇒ true; true ⇒ every byte
  is in the class. `env_name`: a leading digit ⇒ false. `is_tchar`: `a-z` true, separators and controls false.
  `forbidden_header`: a length not in {4, 6, 12, 14, 20} ⇒ false.
- Keys: the exact result length (`id + name + 5 / 8`, `id + 12 / 13 / 20`); ids and names up to 2^30.
  `mcp_secret_keys_of`: at most one key per field; no secret field ⇒ no keys.
- `slug_problem`: code in 0..4; bad length or a byte outside `[a-z0-9_]` ⇒ 1; `[a-z0-9]` of 1..24 but `app` ⇒ 0;
  `app` ⇒ 4; `_` then `a-z` ⇒ 3.
- `cut_units`: no longer than the input; ASCII ⇒ exactly `min(len, limit)`. `field_name_problem`: header ⇒ never 3,
  env ⇒ 0 or 3; empty ⇒ 1 / 3; too long ⇒ 1 / 3; `a-z` of 1..64 as env ⇒ 0. `field_name_shown`: no longer than the
  name; ASCII env name over 64 ⇒ 40 bytes.
- `label_slug_base`: at most 24 bytes; no ASCII letter or digit ⇒ `''`; `b-z` of 1..24 ⇒ the label itself (length).
- `tool_verdict` / `tool_changed`: every branch of `judgeMcpTool` pinned by its condition (empty name and deny default
  ⇒ hidden, deny rule, allow with an equal fingerprint, writeConfirm, ask, default policy); changed iff an allow rule
  with a different fingerprint.
- `name_span`: none, or a span 13+ bytes in with an opening `"`, `'` or `.` before it and `"`, `'`, `.` or `]` at its end;
  a line under 15 bytes ⇒ none. `codex_table_names`: text under 15 bytes ⇒ no names.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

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
