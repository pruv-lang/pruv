# claudeprobe

Pure parts of Lair `src/backend/claude-engine.ts` at commit `5f14b25b`: version parsing, model labels, default-model memory
and the parse-only parts of the handshake / inspect flow.

## Step 0: redesign list

- UTF-16 regexes -> UTF-8 byte scans and half-open ranges.
- Version capture and `Number` -> a flag and three integers.
- Description split / trim -> scan to the first separator, then trim both ends.
- Display-name interpolation -> concatenate the source ranges with one allocation.
- Global `Map` -> account id / home columns with an explicit insertion order.
- JSON type checks, UTF-16 length and truncation -> type / length facts read by the host.
- Environment object copy and file lookups -> the host passes observations, the port returns the decision.
- `wire` texts and exceptions -> numeric codes and arguments; the host builds messages.
- Promises, processes, streams -> host.
- Internal index checks -> an input size contract and loop invariants.

## Source and entries

| Lair lines | Entry | Result |
| --- | --- | --- |
| 106-115, 325-332 | `parse_version`, `older` | hit flag, three integers and the byte range including the suffix; minimum-version lexicographic compare |
| 184-188, 190-201, 204-208 | `default_name`, `model_label`, `label_code` | default-name range, display name for default rendering, localisation code |
| 216-234 | `default_value`, `run_model`, `remember_default` | first candidate index, account model index, updated insertion order |
| 48, 54-74 | `env_drop`, `env_configure`, `env_provider`, `env_provider_model`, `powershell_override` | env var removal, account home setting, provider merge / model override, PowerShell override flag |
| 77-95 | `git_bash` | decision order: memo -> explicit path -> first Git on PATH |
| 102-104 | `silent_turn_use` | set the notification env var when the language name is non-empty |
| 240-277 | `handshake_reply`, `handshake_keep`, `handshake_note`, `handshake_levels`, `handshake_effort`, `handshake_fast` | init reply handling; whether model / description / effort / fast mode are adopted |
| 297-370 | `inspect_version`, `inspect_account` | init branches for version / connected account; account state after init |
| 376-393 | `usage_reply` | precedence of the usage result read by the host |

### Codes and host boundary

| Entry | Input / output codes |
| --- | --- |
| `parse_version`, `default_name` | UTF-8 half-open byte ranges; no hit is `0..0` with version numbers 0. |
| `label_code` | 0 plain display, 1 `wireEngine.model.defaultNamed` (the host joins the `default_name` range with the localised format). |
| `default_value`, `run_model` | index >= 0, -1 no hit. Trim / lowercase equality of the first default description name and the candidate label is projected by the host. An empty id of the first candidate counts as removal. |
| `remember_default` | index >= 0 existing row, -1 new row appended. Id and home are separate columns of equal length. Remove then insert, 16-row cap. Linear lookup instead of the shared `OrdMap` hash table (small table). |
| `env_drop` | key class 0 other, 1 app / session marker, 2 account-env removal regex hit, 3 auto-compact override. Spelling / case reading and the real env object update are host. |
| `git_bash` | memo -1 unknown, 0 none, 1 has. PATH observation 0 empty path or no Git, 1 Git only, 2 Git and Bash. The host owns the first case-insensitive PATH key, file lookup and memo key. |
| `handshake_reply` | 0 ignore, 1 read body, 2 supplied rejection message, 3 default rejection message. |
| `inspect_version` | 0 unreadable, 1 below minimum, 2 version only and ready, 3 init needed. |
| `inspect_account` | provider 0 firstParty, 1 bedrock, 2 other. Output 1 API key, 2 Claude profile, 3 Bedrock, 4 other provider, 5 logged out, 6 extra account login needed, 7 default account login needed. |
| `usage_reply` | 0 usage returned, 1 login needed, 2 run failed, 3 no reply, 4 bad format. |

JSON parsing, record type checks, the 40-model / 12-effort list caps, truncating descriptions (200 UTF-16 units) and labels
(80 units), error text and `wire` assembly are host. Binary search / retry, stream lifecycle, real file and auth lookups and
usage body parsing are host.

Hand Rust walks bytes as `u8` / `usize`, never widened to `i64`. `i64` is used for number accumulation and for host return
codes / indexes.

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
