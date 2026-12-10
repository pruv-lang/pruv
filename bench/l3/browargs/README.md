# LMAP-HP / LMAP-ZD browser input validators

The hand Rust and Pruv implementations validate borrowed input records and name the first failing field. The Lair oracle is pinned to `dc75b4738`. `judge.mjs` holds RANGES (path, first line, last line, sha256) for `src/desktop/browser-app-actions.ts:16–87` and `src/desktop/browser/remote-library.ts:28,35–95`, with constants from `src/shared/browser-origins.ts:45`, `src/shared/preview-tab.ts:289,292,300–301`, and `src/desktop/browser/bookmarks.ts:14–15`. No Lair source text is stored in this folder.

The Node judge checks each range digest against the pinned file, strips TypeScript annotations, and executes the cuts with minimal error stubs. It also runs an instrumented version that records each field before the original validation expression evaluates. Every case checks that instrumentation preserves the original acceptance verdict. The harness compares the resulting error variant with both Rust implementations for each backend.

## Host interface

`Kind` is `Missing`, `Str`, `Bool`, `Int`, `Array`, `Object`, or `Other`. `Text { kind, text }` carries a string field (`text` is empty unless `Str`) and `Num { kind, value }` a number field. Plain `String` fields are the choice fields; pass an empty string for a non-string value. For history IDs a non-string item maps to the empty string, which fails the same item check. When a JS integer is outside i64, the host saturates it with its sign preserved. Keep the original values for constructing accepted result objects.

Pass profile values in `Object.entries` order with one kind per value. For an array whose iteration skips an unassigned slot, preserve the array length and pass an accepted placeholder in that slot. An explicit invalid item still fails. The judge covers both dense input and holes.

Every entry returning `Option<..Error>` uses `None` for an accepted input. Variants are listed in check order.

| Entry | Input | Error variants |
| --- | --- | --- |
| `strings_code` | `Kind`, `Vec<Kind>` | `Shape` (kind or length), `Item` |
| `code_input_code` | `ref CodeInput` | `Source`, `Text`, `TabId`, `ItemId`, `Username`, `Origin` |
| `profile_fill_code` | `ref ProfileFill`, `Vec<Num>` | `Section`, `On` (array or item) |
| `profile_input_code` | `ref ProfileInput` | `Values` (shape or count), `Value` (item or inconsistent kind count), `Label`, `Id`, `Rev` |
| `import_input_code` | `ref ImportInput` | `SourceKind`, `BrowserId`, `ProfileId`, `Token`, `Passwords`, `Cookies`, `Conflict`, `PrimaryPassword` |
| `history_query_code` | `ref HistoryQuery` | `Object`, `Viewer`, `Query`, `Who`, `Offset`, `Limit`, `Id` |
| `history_target_code` | `ref HistoryTarget`, `Vec<String>` | `Object`, `Ids` (shape or count), `IdItem`, `Range`, `Who` |
| `bookmark_action_code` | `ref BookmarkAction` | `Object`, `Action`, `Url`, `Title`, `Id`. Add checks URL then title. Update checks id, title, then URL. Remove checks id. |
| `session_id_ok`, `history_ids_ok` | `str`, `Vec<String>` | Boolean checks |

The judge exercises UUID shape without imposing version or variant bits, accepts empty strings where the Lair checks do, and retains each choice's case sensitivity. Host responsibilities include reading raw data, classifying number and object types, constructing result objects, throwing or reporting errors, and handling IPC and downloads.

## Structure

Hand Rust and `root.pruv` have the same functions in the same order with the same branches and loops (`--only structure`: 53 functions, 0 differences). Hand takes `&[T]` where Pruv takes `Vec<T>`.

## String units and known differences

Both implementations fast-accept when byte length fits the limit. Otherwise they count one unit for each non-continuation byte plus one more for each byte at or above 0xF0. This counts UTF-16 units on valid UTF-8. For an isolated UTF-16 surrogate the judge's host adapter encodes U+FFFD, preserving the unit count and UUID rejection. The original host string remains available for the output. No validation verdict differences are expected under this interface.

Both walk text bytes as u8 with usize indices. Contracts pin UUID positions, choice constants, numeric boundaries and selected exact first-error results. The UTF-8 count has an exact ASCII property and a per-byte width contract. The Node cases cover multibyte boundaries (LMAPHA-G1 / LMAPFR-G2). The vector scan uses the existing borrowed element API and adds no per-element runtime precondition (LMAPGC-P1 / LG-VECSTR-ENTRY, LMAPGH-P1 / LMAPGE-P1).

## Run

Use a Node release with `node:module.stripTypeScriptTypes` (such as Node 26), Rust, the repository compiler and Clang for LLVM.

```sh
python3 bench/l3/browargs/run.py --lair-copy DIR --only cases
python3 bench/l3/browargs/run.py --lair-copy DIR --only mutants
python3 bench/l3/browargs/run.py --only structure
```

With no `--only`, run structure, cases and mutants. `--seed` and `--random` control random generation. The supplied `--lair-copy` directory must contain the pinned files under `src/`. Without it the runner reads the pinned Git objects from the Lair checkout named by `LAIR_REPO` (default `~/Projects/lair`).

`--only perf --rounds N` runs a smoke comparison (time, max RSS, allocation count, peak heap; one process per sample, alternating) for 10,000 history IDs × 200 calls, and one million calls each of the UUID, code input and history query checks. These cells carry no performance gate.

## Perf (PC Linux, REMEAS-5, K=5)

History: measured on the 9f9b2ef1 port with i64 codes, before the LMAP-ZD re-port; call counts differ from today's smoke.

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
