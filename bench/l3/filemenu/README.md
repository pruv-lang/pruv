Compiler correctness review of a proof-checked programming language (wrong results, missing tests, spec mismatch). No security work.

# filemenu

Pure Pruv port of the Lair common file menu decisions (`src/renderer/file-menu.ts`, pinned at Lair commit 6fc47362c).

## Step 0: redesign list

- `FILE_KEYS` object -> `FileKey` enum plus per-key table functions.
- DOM key code and modifiers -> `&str` plus a `Mods` bool record.
- Menu groups with callbacks -> `Vec<MenuRow>` item kinds; empty groups are dropped.
- Editor filter and sort -> take an owned Vec, filter in order, stable `vec_sort_by` with a bool comparator.
- Last editor value -> `has_last` plus `&str`.
- Last path separator -> one byte walk from the end over UTF-8.
- Key list iteration -> fixed order with `usize` index.
- DOM target comparison and IME state -> host passes bools.

## Port boundary

- Hand Rust walks paths as `u8` bytes and `usize` positions, never widened to `i64` (LMAPHE-S1). A UTF-8 prefix cut at an ASCII separator equals the string the original cuts at a UTF-16 index. Empty abs path and empty name drop the matching copy item.
- In `MenuRow` the literal preview `Enter` label is `enter_label`; other shortcuts are a `FileKey` plus the per-OS `key_label`. The host groups adjacent rows by `Group`.
- Host side: IPC, editor memo lifetime, last-choice storage, menu text, run callbacks. The "open with" submenu (installed editors or pick-editor, plus the pick-app group hidden from remote guests) is host plumbing; the port decides only whether the parent item shows and `editorBlocked`.
- The host turns all row action flags off when there is no `spec`. The abs/rel path flags carry string truthiness, and `composing` merges the IME flag with key code 229.
- `memo_editors` first collects positions of editors other than `default` and `reveal` and whether each matches the last choice (the named comparator of Pruv's stable sort has no captures, so the match is precomputed), then builds output records in sorted order, copying each text field once.

## Gaps

| Rejected shape | Stage and code | Compiler text |
| --- | --- | --- |
| `KeyEv { code: String, .. }` LLVM host param, `ta1` / LMAPPLAN92-G1 | `codegen/unsupported_type` | `host entry crate::key_id_of has owned collections in its signature, which have no C ABI` |
| `MenuRow.shortcut: Option<FileKey>` LLVM Vec element field, `ta3`/`ta6`/`ta8` / LMAPRR-G1 | `codegen/unsupported_type` | `host entry crate::file_menu_rows has owned collections in its signature, which have no C ABI` |
| LLVM host fn taking `take Vec<Editor>` and `Option<String>`, `ta5` / LMAPPLAN93-G1 | `codegen/unsupported_type` | `host entry crate::memo_editors has owned collections in its signature, which have no C ABI` |
| internal path-end position returned as `Option<usize>` | `parse/small_int_unsupported` | `usize: non-i64 integer and [u16] type arguments require P11` |
| value `match` returning `Option<String>` | `type/value_branch_type` | ``a value `match` of type Option<String> is not supported yet`` |

The fix for the three LLVM host ABI errors is `use the Rust backend`. The port passes the key code and last editor as borrowed strings split off at the host. Hand Rust rows keep `Option<FileKey>`; Pruv rows use `has_shortcut + shortcut`, restored to Option in the harness. The Pruv-internal path end is a `usize` wrapped in `Option<End>`.

Contracts pin: empty code and F2, whether a shortcut shows and the F2 label, IME / row focus / rename behaviour, missing path and the folder-itself path, the maximum menu length and minimum length of given items, the editor output length bound and a valid single-editor output. The judge checks the full key map, the remaining labels and row actions, last-separator choice, exact menu content and order, editor filter and stable order. The proof facts of `vec_sort_by` (R-6z2-5) are length and permutation.

## Running

```sh
mkdir -p filemenu/.work/lair-copy/src/renderer
git -C "$LAIR_REPO" show 6fc47362c:src/renderer/file-menu.ts > filemenu/.work/lair-copy/src/renderer/file-menu.ts
export PRUVC_RS=<worktree>/pruvc-rs/target/release/pruvc
export TMPDIR="$PWD/filemenu/.work"
python3 filemenu/run.py --lair-copy filemenu/.work/lair-copy --only cases
python3 filemenu/run.py --lair-copy filemenu/.work/lair-copy --only mutants
python3 filemenu/run.py --lair-copy filemenu/.work/lair-copy --only perf
rm -r filemenu/.work
```

Without `--lair-copy` the judge reads `6fc47362c:src/renderer/file-menu.ts` from `LAIR_REPO`; both paths check the same SHA-256. Node needs `stripTypeScriptTypes`. Default seed 2026, 200 random editor cases, 3 perf rounds. No Lair source is committed.

## Results

25,583 cases: key id 1,984, labels 24, row key actions 4,608, menu 18,624, terminal path 80, editor memo 263. The menu covers all 2^14 flag combinations plus a separate path x platform sample. Hand Rust, rs/rust and rs/llvm all match the TS verdicts (0 unexplained differences). 9/9 mutants are killed on each back end.

### Perf smoke (PC Linux, time vs hand Rust in the same harness)

| Cell | Calls | rs/rust | rs/llvm |
| --- | ---: | ---: | ---: |
| keys | 1,000,000 | 1.116x | 1.062x |
| menu-S | 16,384 | 0.774x | 1.031x |
| terminal-S | 16,384 | 1.069x | 2.012x |
| editors-S | 120 | 0.652x | 0.914x |
| editors-M | 120 | 0.924x | 1.132x |

Rust allocator calls are equal to hand (keys 0, menu 32,208, terminal 13,652, editors-S 1,840, editors-M 80,040; llvm editors-M 80,010). LLVM runtime allocations and max RSS are not counted. rs/llvm `terminal-S` 2.01x is above the 1.5x trigger and its cause is not isolated (GAPS row LMAPTA-P2).
