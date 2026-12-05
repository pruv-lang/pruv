# LMAP-HP browser input validators

The hand Rust and Pruv implementations validate borrowed inputs and return the first failing field. The Lair oracle is pinned to `9f9b2ef1`. `oracle.json` records the exact cuts from `src/desktop/browser-app-actions.ts:15–86` and `src/desktop/browser/remote-library.ts:28,35–95`, with constants from `browser-origins.ts:50`, `preview-tab.ts:266,269,277–278`, and `bookmarks.ts:14–15`.

The Node judge verifies each line against the supplied copy, strips TypeScript annotations, and executes the cuts with minimal error stubs. It also runs an instrumented version that records each field before the original validation expression evaluates. Every case checks that instrumentation preserves the original acceptance verdict. The harness compares the resulting first-error code with both Rust implementations for each backend.

## Host interface

Kinds are `0` missing, `1` string, `2` boolean, `3` integer, `4` array, `5` object, and `6` other. Pass empty strings in unused string slots and for non-string choices. For history IDs a non-string item maps to the empty string, which fails the same item check. Integer payloads use i64. When a JS integer is outside i64, the host can saturate it with its sign preserved for the ported range checks. Profile revision uses only the integer tag. Keep the original values for constructing accepted result objects.

Pass profile values in `Object.entries` order with one kind per value. For an array whose iteration skips an unassigned slot, preserve the array length and pass an accepted placeholder in that slot. An explicit invalid item still fails. The judge covers both dense input and holes.

| Entry | Results |
| --- | --- |
| `strings_code` | 1 array kind or length, 2 item kind |
| `code_input_code` | 1 source, 2 text, 3 tabId, 4 itemId, 5 username, 6 origin |
| `profile_fill_code` | 1 section, 2 on (array or item) |
| `profile_input_code` | 1 values shape or count, 2 value or inconsistent tag count, 3 label, 4 id, 5 rev |
| `import_input_code` | 1 source.kind, 2 browserId, 3 profileId, 4 token, 5 passwords, 6 cookies, 7 conflict, 8 primaryPassword |
| `history_query_code` | 1 object, 2 viewer, 3 query, 4 who, 5 offset, 6 limit, 7 id |
| `history_target_code` | 1 object, 2 ids shape or count, 3 id item, 4 range, 5 who |
| `bookmark_action_code` | 1 object, 2 action, 3 URL, 4 title, 5 id. Add checks URL then title. Update checks id, title, then URL. Remove checks id. |
| `session_id_ok`, `history_ids_ok` | Boolean checks for a string and an array payload respectively |

All code-returning entries use 0 for success. The judge exercises UUID shape without imposing version or variant bits, accepts empty strings where the Lair checks do, and retains each choice's case sensitivity. Host responsibilities include reading raw data, classifying number and object types, constructing result objects, throwing or reporting errors, and handling IPC and downloads.

## String units and known differences

Both implementations fast-accept when byte length fits the limit. Otherwise they count one unit for each non-continuation byte plus one more for each byte at or above 0xF0. This counts UTF-16 units on valid UTF-8. For an isolated UTF-16 surrogate the judge's host adapter encodes U+FFFD, preserving the unit count and UUID rejection. The original host string remains available for the output. No validation verdict differences are expected under this interface.

Pruv indexes text bytes as i64. The hand Rust walks u8 bytes with usize indices (LMAPHE-S1 / LMAPEV-P1). Contracts pin UUID positions, choice constants, numeric boundaries and selected exact first-error results. The UTF-8 count has an exact ASCII property and a per-byte width contract. The Node cases cover multibyte boundaries (LMAPHA-G1 / LMAPFR-G2). The vector scan uses the existing borrowed element API and adds no per-element runtime precondition (LMAPGC-P1 / LG-VECSTR-ENTRY, LMAPGH-P1 / LMAPGE-P1).

## Run

Use a Node release with `node:module.stripTypeScriptTypes` (such as Node 26), Rust, the repository compiler and Clang for LLVM.

```sh
python3 bench/l3/browargs/run.py --lair-copy work/lmaphp/lair-copy --only cases
python3 bench/l3/browargs/run.py --lair-copy work/lmaphp/lair-copy --only mutants
python3 bench/l3/browargs/run.py --only structure
```

With no `--only`, run structure, cases and mutants. `--seed` and `--random` control random generation. The supplied `--lair-copy` directory must contain the pinned files under `src/`. Without it the runner reads the pinned Git objects from the local Lair checkout.

`--only perf --rounds N` explicitly enables a smoke comparison for 10,000 history IDs × 200 calls, UUIDs, and short code inputs. These cells carry no performance gate.

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 4.6-4.7 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | history_ids_ok L calls=200 | 1.473 (1.446-1.477) | over hand in every run |
| rs/rust | session_id_ok M calls=100000 | 0.995 (0.974-1.008) | noise band (under median) |
| rs/rust | code_input_code S calls=1000 | 0.993 (0.924-0.994) | at or under hand |
| rs/llvm | history_ids_ok L calls=200 | 1.642 (1.589-1.737) | over hand in every run |
| rs/llvm | session_id_ok M calls=100000 | 0.951 (0.917-0.968) | at or under hand |
| rs/llvm | code_input_code S calls=1000 | 1.081 (1.079-1.084) | over hand in every run |
