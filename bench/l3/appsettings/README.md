Compiler correctness review of a proof-checked programming language (wrong results, missing tests, spec mismatch). No security work.

# appsettings

Pure Pruv port of the Lair app-settings request decisions (`src/backend/requests/app-settings.ts`, plus `engineEnabledMap` from `engines.ts` and `effectiveAutoCompact` / `autoCompactToPhone` from `context-cap.ts`), pinned at Lair commit 6fc47362c.

## Step 0: redesign list

- UTF-16 `.slice(0,80)` -> UTF-8 byte walk with UTF-16 unit counting.
- Per-engine object, spread, delete -> `Vec<bool>` in ENGINE_IDS order, or Option plus a Keep/Set/Delete enum.
- `ENGINE_IDS.find/some` -> walk of a fixed Engine table.
- `JSON.stringify` equality -> bool row comparison.
- `throw WireError` -> reject enum.
- `settings.x?.y` -> Option parameters.
- String kind dispatch -> stays host side.
- Host-only decisions -> passed in as parameters.

## Running

Run from `bench/l3`. The default compiler is the `pruvc` of this worktree; if absent, the second install path is tried.

```sh
export PRUVC_RS=<worktree>/pruvc-rs/target/release/pruvc
python3 appsettings/run.py --only cases
python3 appsettings/run.py --only mutants
python3 appsettings/run.py --only perf --rounds 3
```

- The judge checks the SHA-256 of the six TS files read with `git -C "$LAIR_REPO" show 6fc47362c:<path>` (default repo `/Users/spica4345/Projects/lair`). Where the repo is absent, pass a copy with the same path layout via `--lair-copy DIR`. Node `stripTypeScriptTypes` runs the real functions with injected fake dependencies. No Lair source is committed.
- Default seed is 2026 with 2,400 random inputs (`--seed`, `--random`). Cases cover every engine enable boundary, set/unset/delete of each setting field, 2,000 account rows and UTF-16 truncation boundaries.
- The approved plan of `set_new_chat_default` saves engine and model and marks the quick-setup engine item. Effort and speed Set values are the host response values. `approval_plan` noop and the OS consent keep call are independent. `consent_plan` expresses save and OS-consent calls as an enum; an existing consent keeps its `at` and `by`.
- Saved view hidden rows are copied in order. Update-request hidden rows are de-duplicated in fixed kind-table order. The root path and answer-detail flags of `app_setting_views` say whether the host includes the original value in the response.
- `auto_compact_default`, `legacy_percent_0/1`, `legacy_tokens_0/1` are the unchanged definitions of ctxcapjudge ([Pruv](../ctxcapjudge/root.pruv), [Rust](../ctxcapjudge/hand/ctxcapjudge.rs)). Whitespace judgement uses the ECMAScript trim byte table of [keymenu](../keymenu/root.pruv).
- Perf harness prints round medians (ns) for the engine map, account rows 0/32/2,000, hidden 0/16/64, 1M calls per plan. The allocation count covers only alloc/realloc through the Rust global allocator; LLVM C runtime allocations and max RSS are not in it.

## Results

| Back end | Cases | Mutants killed |
| --- | ---: | ---: |
| rs/rust | 2,946/2,946 | 12/12 |
| rs/llvm | 2,946/2,946 | 12/12 |

Hand Rust also passes 2,946/2,946 on both. After adjusting the 4 KD-1 inputs there are 0 unexplained differences.

## Gaps

| Item | Diagnostic seen on both back ends | Handling |
| --- | --- | --- |
| LMAPSC-G1 / LMAPRR-G1 | `type/entry_signature`: `host entry crate::kept_accounts cannot have the type Vec<crate::AcctPick> in parameter rows: it holds an Option with an owned String, array or Vec payload` | Hand Rust keeps `Option<String>` and `Option<Engine>`. The Pruv boundary is the flag shape of `sz4_accounts_flags.pruv`, converted in the harness. |
| Fixed-length enum array | `type/fixed_array_element`: `a fixed-length array holds scalar integers, char, bool, str or f64, found Engine` | Both implementations read the fixed engine and kind tables through the same index function. |

Repro of the account shape:

```pruv
pub enum Engine { Codex, Claude, Agy }
pub struct AcctPick { engine: Engine, account: Option<String>, account_engine: Option<Engine> }
pub fn kept_accounts(rows: Vec<AcctPick>) -> Vec<bool> ! alloc { return vec_new::<bool>(); }
```

Repro of the fixed array shape:

```pruv
pub enum Engine { Codex }
fn table() -> [Engine; 1] { return [Engine::Codex]; }
```

An `Option<Engine>` input works on both back ends. Per LMAPHE-S1 hand Rust walks strings as `u8` bytes and `usize` positions to the end; the Pruv `i64` conversion is used only for string boundary and contract primitive arguments.

## Known differences

| Item | Observation and rule |
| --- | --- |
| KD-1 | JS `.slice(0,80)` that splits a supplementary-plane char at the 80th UTF-16 unit leaves a lone high surrogate. SPEC R-6b-3 (valid UTF-8) and R-6g6-3 (cut at a char boundary) make the port stop at the previous char boundary. The judge strips only a high surrogate actually left at the end of the TS output and reports the count (4). |

## Perf smoke (PC Linux, 9 rounds, time vs hand Rust)

rs/rust: `enable` 1.70x, `accounts_2000` 1.41x, `accounts_32` 1.29x, `release` 1.06x, `consent` 1.05x, `approval` 1.03x, others <= 1.00x; allocations equal. rs/llvm: `new_chat_default` 2.63x, `enable` 2.00x, `hidden_64` 1.50x, `release` 1.47x, `hidden_16` 1.38x, `accounts_2000` 1.26x, `accounts_32` 1.17x, `approval` 1.17x; allocations 1.5x on `engine_map`. Causes of the cells over 1.5x were not isolated (see GAPS rows LMAPSZ-P1/P2). Max RSS is not measured by this harness.
