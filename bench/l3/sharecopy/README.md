# Share copy

Share-draft pieces from Lair commit `fc7754176`. The hand Rust implementation walks UTF-8 bytes with `u8` values and `usize` indexes. The host supplies the home directory and localized report headings.

| Piece | Lair source at `fc7754176` |
| --- | --- |
| `share_*_limit`, `share_*_bytes`, `share_path_prefix` | `src/shared/share-format.ts:10–21,43` |
| `share_link` | `src/shared/share-format.ts:45–47` |
| `image_mime` | `src/shared/share-format.ts:32–34`, `src/backend/share-build.ts:187–188` |
| `pick_turns` | `src/backend/share-build.ts:105–121` |
| `base_name`, `base_names` | `src/backend/share-build.ts:132` |
| `add_counts` | `src/backend/share-build.ts:44–45,137–139,154,215` |
| `mask_lines`, `list_counts`, `scan_prompt` | `src/backend/share-build.ts:52–55,129–147` |
| `has_report`, `report_counts`, `report_text` | `src/backend/share-build.ts:49,58–82,142` |
| `has_nul` | `src/backend/share-build.ts:84–86` |
| `first_files`, `find_turn`, `in_result` | `src/backend/share-build.ts:167–183` |
| `pre_gate`, `body_gate`, `total_gate` | `src/backend/share-build.ts:176–186,204–212,222–224` |
| `redact` | `src/backend/diagnostics.ts:12–14,253–280` |

The [diagredact](../diagredact/README.md) pair from Pruv `f0d1bbed` supplies `redact -> Redacted`, including the cookie pass before the other rules. Its original Lair reference is `dc75b4738`. Share-build and share-format are byte-identical to their previous share oracle at `8bd72631`. The diagnostics range at `fc7754176` adds cookie masking at line 256.

## Host boundary

The host supplies ordered turns and files as typed collections. Turn rows carry the conversation index and `TurnStatus`. File deduplication returns ordered indexes, turn lookup returns `Option<usize>`, and gates return `Gate`. MIME lookup returns `Option<ImageMime>`. Only the harness translates these results to the historical case wire format.

The host owns the `buildShare` shell, `locate` and `read`, `extname` and lower-casing, strict UTF-8 decoding, `splitReply`, `asyncReplyDisplay`, `originLabel`, `wire` and `wireKo`, `JSON.stringify`, `Buffer.byteLength`, and envelope assembly. Report helpers keep verified, unverified and remaining in that order. `scan_prompt` scans the prompt once, keeps its masked text and adds findings from the engine and model in source order. The static path prefix is borrowed in the link builder. The standalone Pruv host entry materializes it as a String.

## Known differences

| ID | Lair | Port and judge |
| --- | --- | --- |
| KD-1 | An inherited image-table property such as `constructor` or `__proto__` is truthy. | Unknown extensions return None. The judge uses `Object.hasOwn` for the specification result. |
| KD-2 | Findings use ordinary addition. | Each field saturates at 2^62. The judge applies that cap to the pinned addition using exact BigInt values for synthetic count boundaries. |

## Contracts and gaps

Contracts pin constants, MIME literals, the complete gate ladders, trimmed link length, row shape and order, incomplete-turn status, report presence, empty or non-empty report text, NUL presence, and the first matching turn. Size inputs to the total gate are bounded by 2^62−1 apiece so each addition stays in the checked size range. The public entry requirements use scalar and vector-length checks. Per-element requirements would add the scans described by LMAPHW-P1 and LMAPGH-P1. The byte scan for NUL uses the same direct-loop approach as the LMAPHS-G1 family.

| GAPS.md ID | Affected piece | How this port handles it (same shape in hand Rust) |
| --- | --- | --- |
| LMAPEZ-C1, LMAPHW-P1, LMAPGH-P1 | `mask_lines`, `list_counts`, `report_counts` | The copied callee needs a 2^30 byte bound per line and no cheap entry fact carries it through the vector. `mask_line` and `line_counts` check the length at run time. A longer line masks to the empty string and counts nothing. |
| LMAPEZ-C1, LMAPHM-G2 | `report_text` | The cumulative builder bound over vector elements does not prove. The builder takes no more lines once it passes 2^38 bytes, and leaves out a line longer than 2^30 bytes. |
| LMAPEZ-C1, LMAPHM-G2 | `first_files` key | A turn ID or path longer than 2^30 bytes gives an empty key. |
| LMAPDT-G2 | `first_files` | Set membership facts are not carried across the loop, so "kept rows are the first of each key" is not a contract. Cases and the `key_without_path` mutant judge it. |
| LG-3 | `base_name` | The LLVM host binding refused a borrowed result. Both implementations use the allowed owned result. |
| LMAPFA-G1 | String-vector elements | Element views are passed directly to helpers such as `file_key` and `append_report_line`, with matching calls in hand Rust. |

The guard branches are not reachable with host inputs (the share limit on one file is far below 2^30 bytes) and no case covers them. The structure check covers the complete new source and checks the copied callee byte for byte.

## Run

Use Python 3, Node 26, rustc, clang, and a release Pruv compiler from the repository base. Prepare a read-only oracle copy using the three committed blobs below. A flat directory containing the same three basenames also works.

```sh
cd bench/l3/sharecopy
copy=$(mktemp -d "$PWD/.lair-copy.XXXXXX")
trap 'rm -rf -- "$copy"' EXIT
mkdir -p "$copy/src/backend" "$copy/src/shared"
for path in src/backend/share-build.ts src/shared/share-format.ts src/backend/diagnostics.ts; do
    git -C /Users/spica4345/Projects/lair show "fc7754176:$path" > "$copy/$path" || exit
done
export PRUVC_RS=/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc
python3 run.py --only structure
python3 run.py --lair-copy "$copy" --only cases
python3 run.py --lair-copy "$copy" --only mutants
# On Linux, with PRUVC_RS pointing to the local release compiler
python3 run.py --lair-copy "$copy" --only perf --bench 5
```

The Node judge verifies the SHA-256 of each pinned range and reads the same verified file for its nested slices. It drives the original `buildShare` with host fakes for the pre/body/total ladders and observes the actual wire keys, sections, and findings. Body fixtures allocate buffers at and around both file size limits. Total fixtures inject serialization lengths. Case inputs include repeated turn IDs and file paths, empty and single-item selections, unfinished turns after the limit, and multibyte names. Fixed cookie cases check scanText and real buildShare draft outputs, including the masked prompt and all three findings. Both backends run by default. Use `--backend` to select one or `--seed` and `--random` to change the generated cases. Mutants count as killed by a failed proof or a judge mismatch. Linux smoke timings compare checksums for `pick_turns-L`, `report_text-M`, `report_text-L`, `share_link`, and the combined `file_gate` cell. The timings are a smoke check only.

## LMAP-AEC verification

The PC Linux release compiler ran 1,452 historical cases and 21 new fixed cases through hand Rust, rs/rust and rs/llvm. Both backend comparisons had zero unexplained differences; KD-1 affected three cases and KD-2 affected one. Each backend killed 11/11 mutants, including the omitted cookie pass and the mutant that masks the prompt without counting it. The structure gate compared 69 paired functions and 13 types with zero differences.

The smoke runner measures time separately from allocation count and peak heap. It also records max RSS for each memory process.

## Historical smoke (previous scalar port, PC Linux, REMEAS-7)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 2.2-3.8 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These measurements predate LMAP-AEC.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | pick_turns-L | 1.008 (1.003-1.013) | over hand in every run |
| rs/rust | report_text-M | 0.992 (0.990-0.999) | at or under hand |
| rs/rust | report_text-L | 0.999 (0.997-1.008) | noise band (under median) |
| rs/rust | share_link | 1.004 (0.996-1.006) | noise band (over median) |
| rs/rust | file_gate | 1.068 (1.064-1.070) | over hand in every run |
| rs/llvm | pick_turns-L | 1.326 (1.310-1.329) | over hand in every run |
| rs/llvm | report_text-M | 1.681 (1.672-1.691) | over hand in every run |
| rs/llvm | report_text-L | 1.645 (1.642-1.687) | over hand in every run |
| rs/llvm | share_link | 1.007 (0.966-1.019) | noise band (over median) |
| rs/llvm | file_gate | 1.839 (1.773-1.848) | over hand in every run |
