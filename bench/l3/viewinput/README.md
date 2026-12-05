# View input checks

This bench ports the five readers in Lair `src/backend/inputs/views.ts:9–80` at commit `50cca85c`. The host supplies per-field types, presence flags, safe-integer values, and Node's `isAbsolute` result. It assembles the returned request from the verdict and keep flags. Each decision lane borrows UTF-8 strings and uses scalar locals without heap allocations.

| Piece | Pinned Lair decision |
|---|---|
| `id_ok` | `identifier` in `src/backend/requests/common.ts:71` and `validId` / `idSchema` in `src/backend/inputs/common.ts:28,94` |
| `sha256_ok` | `sha256Schema` in `src/backend/inputs/common.ts:115` |
| `capture_id_ok` | `browserCaptureSchema.captureId` |
| `path_ok`, `utf16_fits` | `sourceAddSchema` path and `docViewSchema` sheet length |
| `size_ok`, `doc_target_ok`, `doc_view_ok` | `size`, `docTargetSchema`, and `docViewSchema` |
| `source_change_code` | `source-change` with add, remove, and reread |
| `source_view_code` | `source-view` with list, evidence, and document |
| `session_images_code` | `session-images` using `sessionSchema` in `src/backend/inputs/common.ts:96` |
| `browser_stop_code` | `browser-stop` using `browserTurnSchema` |
| `browser_capture_code` | `browser-capture` using `browserCaptureSchema` |

`fits` (`src/backend/inputs/common.ts:89–91`) delegates to `v.is` in the oracle. The two decision lanes implement its checks directly. The judge asserts every copied source line at its pinned location before removing the TypeScript annotations and evaluating the decision code with a minimal Valibot stand-in. Arrays are objects for these checks. Optional fields admit `undefined` and then validate any supplied value with the inner schema.

A verdict of 0 rejects. Accepted source-change codes 1–3 mean add, remove, reread. Source-view codes 1–3 mean list, evidence, document. The other readers use 1 for success. The judge compares the assembled request, including optional field presence, with the original reader's return value. Cases include deterministic random inputs, malformed identifiers, scalar and UTF-16 boundaries, and all five readers.

## Run

Run from the Pruv repository root with Python 3, Node, and rustc. The Pruv lanes use the shared L3 supervisor and prebuilt `PRUVC_RS`, with the repository's usual LLVM linker tools for rs/llvm. The default runs cases, mutants and timing lanes.

```sh
python3 bench/l3/viewinput/run.py --only cases --hand-only
python3 bench/l3/viewinput/run.py --only cases
python3 bench/l3/viewinput/run.py --only mutants
python3 bench/l3/viewinput/run.py --only perf --rounds 7
```

The default source lookup uses `git show` at the pinned commit in the local Lair checkout. On another machine pass `--lair-copy /path/to/tree` with the three pinned files at their repository-relative paths. `--seed` and `--random` control the generated cases. Perf alternates lane order between rounds, performs 1,000,000 calls per lane and round for each of `id_ok`, `doc_view_ok`, and `capture_id_ok`, and reports the median Pruv/hand time ratio.

## Known differences

None expected.

## Gap rows

| Row | Effect |
|---|---|
| **LMAPEH-P1** | The hand byte loops use `usize` indices and Pruv uses `i64` indices. Both lanes widen each byte to `i64`. The loop bounds, borrows, and allocation points match. |
| **LGCF-E1** | Loop functions cannot be called from contracts, so reader contracts restate the byte facts with `forall`. The document-path and add-path compositions, and non-ASCII UTF-16 unit counts, are covered by cases rather than by exact contracts. |

## Results

Cases and mutants ran on the PC Linux lane: 2,441 cases with 0 unexplained
differences for hand Rust and Pruv on rs/rust and rs/llvm; 5/5 mutants killed
(four by the verifier, one by cases).

Perf is a smoke, PC Linux (median Pruv/hand, 7 rounds, 1,000,000 calls). It is
not a counted measurement; every cell over 1.0x is owed to REMEAS-n.

| Cell | rs/rust | rs/llvm |
|---|---|---|
| `id_ok` M | 1.004 | 1.030 |
| `capture_id_ok` M | 1.027 | 0.962 |
| `doc_view_ok` M | 1.057 | 0.944 |
