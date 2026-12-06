# claudeprobe

Pure parts of Lair `src/backend/claude-engine.ts` at commit `5f14b25b`: version parsing, model labels, default-model memory
and the parse-only parts of the handshake / inspect flow.

## Step 0: redesign list

- UTF-16 regexes -> UTF-8 byte scans and half-open ranges.
- Version capture and `Number` -> an optional record with three integers and a byte span.
- Description split / trim -> scan to the first separator, then trim both ends.
- Display-name interpolation -> concatenate the source ranges with one allocation.
- Global `Map` -> account id / home columns and an update that preserves insertion order.
- JSON type checks, UTF-16 length and truncation -> type / length facts read by the host.
- Environment object copy and file lookups -> the host passes observations, the port returns the decision.
- `wire` texts and exceptions -> decision enums and arguments; the host builds messages.
- Promises, processes, streams -> host.
- Internal index checks -> an input size contract and loop invariants.

## Source and entries

| Lair lines | Entry | Result |
| --- | --- | --- |
| 106-115, 325-332 | `parse_version`, `older` | optional version record with three parts and the byte range including the suffix; minimum-version lexicographic compare |
| 184-188, 190-201, 204-208 | `default_name`, `model_label`, `label_code` | optional default-name byte range, display name for default rendering, label style |
| 216-234 | `default_value`, `run_model`, `remember_default` | optional first candidate index, optional account row, update with optional removal and an append flag |
| 48, 54-74 | `env_drop`, `env_configure`, `env_provider`, `env_provider_model`, `powershell_override` | env var removal, account home setting, provider merge / model override, PowerShell override flag |
| 77-95 | `git_bash` | optional memo, optional explicit path check, then first Git on PATH |
| 102-104 | `silent_turn_use` | set the notification env var when the language name is non-empty |
| 240-277 | `handshake_reply`, `handshake_keep`, `handshake_note`, `handshake_levels`, `handshake_effort`, `handshake_fast` | init reply handling; whether model / description / effort / fast mode are adopted |
| 297-370 | `inspect_version`, `inspect_account` | init branches for version / connected account; account state after init |
| 376-393 | `usage_reply` | precedence of the usage result read by the host |

### Typed decisions and text protocol

Numeric values below are the harness wire format used by `judge.mjs`.

| Entry | Rust type and harness representation |
| --- | --- |
| `parse_version` | `Option<Version>`. A hit prints `1 a b c start end`; `None` prints `0 0 0 0 0 0`. |
| `default_name` | `Option<Span>`. A hit prints the UTF-8 half-open byte range; `None` prints `0 0`. |
| `label_code` | `LabelStyle`: 0 `Plain`, 1 `DefaultNamed` (the host uses `wireEngine.model.defaultNamed` with the name span). |
| `default_value`, `run_model` | `Option<usize>`: row index or `-1` for `None`. For `default_value` the host supplies the match flags after trim / lowercase comparison. The first match wins; the host treats that candidate's empty id as removal. |
| `remember_default` | `DefaultUpdate { remove: Option<usize>, append: bool }`. Remove the indicated row, retain the others in order, then append the new row if requested. The harness prints retained row indexes followed by `-1` when appending. Id and home columns have equal length; the table holds at most 16 rows. |
| `env_drop` | `EnvKeyKind`: 0 `Other`, 1 `SessionMarker`, 2 `AccountEnv`, 3 `AutoCompact`. The host classifies the key and updates the env object. |
| `git_bash` | Memo is `Option<bool>`: `-1` none, 0 false, 1 true. The configured and exists flags supply the optional explicit-path check. `PathObservation`: 0 `NoGit`, 1 `GitOnly`, 2 `GitAndBash`. The host selects the first case-insensitive PATH key and owns file lookup and the memo key. |
| `handshake_reply` | `HandshakeReply`: 0 `Ignore`, 1 `ReadBody`, 2 `RejectWithMessage`, 3 `RejectWithDefaultMessage`. |
| `inspect_version` | `VersionCheck`: 0 `Unreadable`, 1 `BelowMinimum`, 2 `Ready`, 3 `InitNeeded`. |
| `inspect_account` | `AccountProvider`: 0 `FirstParty`, 1 `Bedrock`, 2 `Other`. `AccountState`: 1 `ApiKey`, 2 `ClaudeProfile`, 3 `Bedrock`, 4 `OtherProvider`, 5 `SignedOut`, 6 `ExtraAccountLogin`, 7 `DefaultAccountLogin`. |
| `usage_reply` | `UsageReply`: 0 `Usage`, 1 `LoginNeeded`, 2 `RunFailed`, 3 `NoReply`, 4 `BadFormat`. |

JSON parsing, record type checks, the 40-model / 12-effort list caps, truncating descriptions (200 UTF-16 units) and labels
(80 units), error text and `wire` assembly are host responsibilities. The host also owns binary search and retry, stream
lifecycle, file and auth lookups, and usage body parsing.

Hand Rust uses `u8` for scanning bytes and `usize` for positions. Version parts, version comparisons and measured UTF-16
lengths use `i64`.

### GAP LIST

| Entry | Blocked shape and compiler diagnostic | Pruv boundary |
| --- | --- | --- |
| `run_model`, `default_value`, `remember_default` | `Option<usize>` return or field. `parse/small_int_unsupported` — “usize: non-i64 integer and [u16] type arguments require P11” | `Option<i64>` return or field. A present row is within the input table or match list. |
| `parse_version`, `default_name` | `Option` of a record with `usize` offsets on rs/llvm. `codegen/small_int_unsupported` — “unsupported host integer or buffer position (including take/inout [u16] and buffer fields); narrow payloads await P11” | Optional record with `i64` byte offsets. Scans still use `usize`. |
| `git_bash` | `Vec<PathObservation>` parameter. `type/entry_signature` — “host entry crate::git_bash cannot have the type Vec<crate::PathObservation> in parameter folders” | Two aligned `[bool]` slices for Git and Bash. The harness projects them from the same observation enum. |

## Behaviour and known differences

- Intent kept: the first of several candidates wins; an already versioned display name stays; re-inserting an existing account
  moves it to the end; a 17th new account evicts the oldest row.
- Source behaviour kept: if the first Git on PATH has no Bash, later Gits are not examined.
- Number policy: each version part allows 0-999,999,999,999,999. Leading zeros do not count against the digit limit. A first
  matching version over the limit is no hit. JS Number rounding and infinity are outside the port.
- Model whitespace and case: the port uses ASCII whitespace and ASCII lowercase; NBSP and Kelvin-sign cases have explicit
  expectations. The regex ASCII word boundary and backtracking before the dot are kept.
- Account key: for ids / homes without NUL the original joined key and the two-column compare are equivalent; keys with NUL
  are outside the input domain.

## Run

From the repo root; `<dir>` must hold `src/backend/claude-engine.ts` (without it the file at `5f14b25b` is read from the
default Lair checkout). Needs Node `stripTypeScriptTypes`. rs/llvm is linked through `llvm_lto.bench_link_args`.

```sh
python3 bench/l3/claudeprobe/run.py --lair-copy <dir> --only cases --seed 1 --random 500
python3 bench/l3/claudeprobe/run.py --lair-copy <dir> --only mutants
python3 bench/l3/claudeprobe/run.py --only perf --rounds 5
```

- The oracle checks excerpts of the pinned source line by line and fakes the host dependencies; cases are boundaries plus seeded random.
- Mutants: version-equal decision, 16-row eviction position, later-Git check on PATH, forcing the anchor in default-name search.
- `model_label/M`, `parse_version/tiny`, `older/tiny`, `remember_default/M` and `default_name/tiny` are smoke only. Tiny cells are
  in the LMAPJE-P1 / LMAPJP-P1 cross-object call family. Description / name search is a byte loop (LMAPHS-G1); the 16-row table
  has no per-key hash insert (LMAPLD-P1 avoided).
- Smoke runs each lane / cell in its own process and prints time, allocation / reallocation counts, extra peak heap and process max RSS.

## Validation in the delegated copy

The pinned Lair file is absent from this copy. For local verification, a temporary fixture placed the excerpts
embedded in `judge.mjs` at their expected line numbers. The unchanged judge ran its normal case generator against
that fixture. With seed 1 and 500 random iterations, Hand Rust, rs/rust and rs/llvm each matched all 5,277 cases.
Both Pruv backends verified the contracts and compiled locally. The four rs/rust mutants were caught, and the
one-round smoke run passed on both backends. The external Linux gate and a comparison against the full pinned
Lair file were outside this copy's validation.
