# Step 0 redesign

- Kinds are enums on both sides (`Problem`, `FileProblem`, `Verdict`, `Scope`, `Engine`, `Source`, `ExtKind`, `ExtVerdict`, and the result kinds `DescKind`, `OtherDesc`, `OtherTag`, `ExtForm`). `None` is a reserved word, so the "no problem" variants are `Fine` and `Quiet`.
- Results are structs with enum fields (`FileDesc`, `OtherRow`, `ExtText`); the host maps a result to i18n keys and DOM. The decision of which key and which flags lives in `root.pruv`.
- `ext_desc` returns the parts as flat `Vec<i64>` rows (code, k, k engine indices), because `Vec<enum>`/`Vec<struct>` results are not used. Hand returns `Vec<Part>` with `Vec<usize>` engine lists; the harness decodes both.
- Per-engine states and reasons are passed as `[i64]` codes: enum slice parameters are rejected (repros s12/s13, R-6p-21 family). Hand takes `&[FileState]`, `&[ExtState]`, `&[Option<Why>]`.
- A `Vec<String>` element is only usable as a direct borrowed argument (`text_len(s: str)` helper; `let e: ref str = vec_get::<String>(..)` for pushes).
- Not ported (host): the i18n text behind the keys, `ENGINE_LABELS`, `MCP_SOURCE_TOOLS`, DOM, buttons, events, IPC.

# Known differences

| ID | Detail | Cases |
|---|---|---:|
| LMAPRM-C1 | `join_text` and `ext_names` stop growing a text past `2^30` bytes (the `string_push_*` precondition needs a bound the prover can see). Hand has the same guard. Host words are a few bytes; the corpus stays below it. | 0 |
| LMAPRM-M1 | One mutant, dropping the `default` state from the extra-accounts check of `file_desc`, is equivalent: a default state already returns the Default description. Not counted. | n/a |

# Compiler gaps

| ID | Detail |
|---|---|
| LMAPRM-G1 | Enum slice/Vec params unsupported (repros s12/s13, R-6p-21): `[i64]` state and reason codes at the entry, enums in hand. |
| LMAPRM-G2 | `Vec<enum>`/`Vec<struct>` results unavailable (LMAPLA-G1 family): `ext_desc` returns flat `Vec<i64>` rows. |
| LMAPRM-G3 | No `Vec<usize>`, no shifts (a doubling bit mask cannot be proven): engine lists are rows of indices, not bit masks. |
| LMAPRM-G4 | `len(vec_get(..))` is rejected (LMAPFA-G1): a `text_len(s: str)` helper. |
| LMAPRM-G5 | `string_with_capacity`/`string_push_*` need a `MAX_LEN` proof: a run-time `cap()` guard. |
| LMAPRM-G6 | `char_indices` missing (LMAPRB-P2); not needed here, bytes only. |
