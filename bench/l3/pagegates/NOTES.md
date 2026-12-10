# Page gates notes

Pruv base: 62493837. Lair oracle: dc75b4738.

## Re-pin to dc75b4738 (LMAP-YW)

Redesign: `table_action` returns `Option<Action>` (the `Miss` variant is gone); `Action::SelectTab(Tab)` and `Modifier::CtrlAlt` cover the 18 new select-tab rows (37 rows total), with an exact, unfolded digit match for Ctrl+Alt so AltGr text does not switch tabs. `menu_hidden` takes a `MenuItem`; sizes, counts, owner IDs and the clip length are `usize` / `u64`. Image dimensions stay `i64`.

Cases: 19,148 per backend (5,698 fixed odd-text cases, seed 1, random 500), 0 unexplained differences on rs/rust and rs/llvm. 9 of 9 mutants killed: `devtools_platform` (114 cases) and `ctrl_alt_any_text` (810 cases) by the judge, the other seven by verification.

Smoke, PC Linux, tree 62493837 + LMAP-YV + LMAP-YW, 9 alternating processes, 2026-12-10. Max RSS is equal in every cell. No ratio reached 1.5x. Cells over 1.0x have their own rows in the gap list.

| Backend | Cell | Hand ms | Pruv ms | Time ratio | RSS ratio | Allocs (hand = Pruv) | Peak heap B (hand = Pruv) | Row |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| rust | table_action | 274.911 | 283.996 | 1.033 | 1.000 | 0 | 0 | LMAPYW-P1 |
| rust | uuid_ok | 98.327 | 89.338 | 0.909 | 1.000 | 0 | 0 | |
| rust | image_dims_ok | 19.450 | 22.833 | 1.174 | 1.000 | 0 | 0 | LMAPYW-P2 |
| rust | png_dims | 30.004 | 9.433 | 0.314 | 1.000 | 0 | 0 | |
| rust | push_owner | 86.331 | 88.255 | 1.022 | 1.000 | 2000000 | 512 | LMAPYW-P3 |
| llvm | table_action | 274.930 | 362.442 | 1.318 | 1.000 | 0 | 0 | LMAPYW-P4 |
| llvm | uuid_ok | 99.255 | 98.018 | 0.988 | 1.000 | 0 | 0 | |
| llvm | image_dims_ok | 19.493 | 23.312 | 1.196 | 1.000 | 0 | 0 | LMAPYW-P5 |
| llvm | png_dims | 30.147 | 9.953 | 0.330 | 1.000 | 0 | 0 | |
| llvm | push_owner | 85.350 | 66.908 | 0.784 | 1.000 | 2000000 | 512 | |

## History: Lair 5f14b25b

Pruv base then: af782b74ebb42d5a562cfac6eaf8f2a6ac724d58.

### Step 0 redesign (5f14b25b)

- Electron key objects become borrowed key and code strings plus flags.
- Nested string-keyed dispatch becomes a fixed typed row table with a usize cursor.
- Lowercase matching folds ASCII bytes. Non-ASCII lowercase has a separate specification.
- The find clip returns a UTF-16 unit boundary from a host-supplied unit count. The host applies the slice, including lone surrogate semantics.
- Ordered Map deletion and reinsertion become a bounded Vec scan and update.
- UUID regex becomes a 36-byte ASCII walk.
- Number.isSafeInteger becomes a host flag and integer dimensions, with axis guards before multiplication.
- Blob and Buffer copies become borrowed header bytes. Host IO and native image decoding supply facts.
- Translated errors become verdicts. Electron callbacks, promises, menus and find state stay with the host.

## Semantics and proof coverage

The pinned source requires a 33-byte PNG prefix, including the IHDR length field of 13. The historical 24-byte suggestion covers only the bytes needed to read dimensions. Owner reinsert moves an existing owner to the newest slot and increments its count. A new owner at capacity evicts the oldest first. At 2^53, adding one in JS leaves the count unchanged. Find slicing returns the exact UTF-16 unit boundary through the host rather than trying to encode an isolated surrogate in Rust.

| KD | Intent and spec judge |
| --- | --- |
| KD-1 (LMAPCF-G1) | ASCII-fold key text only, with exact code-based matching even for non-ASCII key text. The judge independently applies the ASCII row specification for Unicode inputs and checks the ASCII domain against the original desktop matcher. |
| KD-2 (LG-26) | The host translates JS safe-integer checks into a flag plus safe placeholders. Fractional, non-finite and out-of-range cases must reject with a false flag, checked against Lair. |

| Gap reference | Scope |
| --- | --- |
| LMAPKW-G1 / LMAPKO-G1 | Pruv takes a borrowed `Vec<PushedOwner>` since record slices are unavailable at entries. The vector index converts from usize at `vec_get`. Hand uses a borrowed record slice. The LLVM harness prepares the typed input outside the timed loop. |
| LMAPKF-C1 | The key contract pins empty-input misses and unmodified F5 reload. All 19 original rows, priority, and modifier combinations are judged in Node. |
| LMAPKF-C1 / LMAPKI-C1 | The owner contract pins nonempty output and exact capacity behavior. Entry payload, counts and ordering are compared with the pinned Map logic in Node. |

RUST_SHAPE_RESET §8 status: hand Rust plus verified Pruv on rs/rust and rs/llvm, 5,594 cases per backend with 0 unexplained differences, 4 mutants killed. The axis, IHDR minimum prefix and eviction mutants failed verification. The devtools platform mutant reached the case judge and differed on 36 cases.

## Smoke, loaded Mac

Three rounds with alternating lane order. The PC Linux lane was not invoked because the assignment restricts I/O to this workspace copy. The run used a prebuilt compiler via `PRUVC_RS`; its source revision was not independently verified. macOS `time -l` could not access `kern.clockrate` in the sandbox, so the runner collects per-child max RSS from `wait4` and normalizes bytes to KiB on macOS. No outside temporary copies were created.

| Backend | Cell | Hand ms | Pruv ms | Time ratio | Hand KiB | Pruv KiB | RSS ratio |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| rust | table_action | 55.083 | 48.659 | 0.8834 | 1632 | 1632 | 1.0000 |
| rust | uuid_ok | 91.588 | 94.412 | 1.0308 | 1744 | 1744 | 1.0000 |
| rust | image_dims_ok | 15.399 | 19.931 | 1.2943 | 1632 | 1632 | 1.0000 |
| rust | png_dims | 9.181 | 10.445 | 1.1376 | 1632 | 1632 | 1.0000 |
| rust | push_owner | 89.608 | 89.733 | 1.0014 | 1648 | 1648 | 1.0000 |
| llvm | table_action | 59.817 | 71.962 | 1.2030 | 1632 | 1632 | 1.0000 |
| llvm | uuid_ok | 99.228 | 96.300 | 0.9705 | 1744 | 1744 | 1.0000 |
| llvm | image_dims_ok | 15.753 | 19.029 | 1.2080 | 1632 | 1632 | 1.0000 |
| llvm | png_dims | 9.392 | 12.755 | 1.3581 | 1632 | 1632 | 1.0000 |
| llvm | push_owner | 90.287 | 93.519 | 1.0358 | 1648 | 1648 | 1.0000 |

## GAPS rows

Each row is smoke only, owed to REMEAS-n. These cells remain off the performance gate. Existing references indicate the closest mechanism, not an isolated cause on this host. No measured ratio reached 1.5x.

| Row | Cell | Time ratio | RSS ratio | Related GAPS.md row |
| --- | --- | ---: | ---: | --- |
| QQ-P1 | rs/rust uuid_ok | 1.0308x | 1.0000x | LMAPAN-P2 / LMAPEV-P1 (byte-walk family; cause not isolated) |
| QQ-P2 | rs/rust image_dims_ok | 1.2943x | 1.0000x | LMAPI-N2 / LMAPJE-P1 (entry range checks and tiny-entry cost) |
| QQ-P3 | rs/rust png_dims | 1.1376x | 1.0000x | LMAPJP-P1 / LMAPJE-P1 (tiny checked entry and result ABI) |
| QQ-P4 | rs/rust push_owner | 1.0014x | 1.0000x | LMAPFM-P1 / LMAPAN-P2 (reserve and per-item push) |
| QQ-P5 | rs/llvm table_action | 1.2030x | 1.0000x | LMAPEH-P1 (fixed key-table walk across the LLVM entry) |
| QQ-P6 | rs/llvm image_dims_ok | 1.2080x | 1.0000x | LMAPI-N2 / LMAPJE-P1 (entry range checks and tiny-entry cost) |
| QQ-P7 | rs/llvm png_dims | 1.3581x | 1.0000x | LMAPJP-P1 / LMAPJE-P1 (tiny checked entry and result ABI) |
| QQ-P8 | rs/llvm push_owner | 1.0358x | 1.0000x | LMAPFM-P1 / LMAPAN-P2 (reserve and per-item push) |
