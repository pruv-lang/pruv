# Step 0 redesign list

- Normalize the host request kind to a borrowed string. Missing arguments map to the empty string.
- Represent the host classification with `Classified::{Yes, No, Unknown}` and return the two verdict flags in `MutateCall`.
- Represent timeout values as `u64` milliseconds. Use native string equality and prefix comparisons over UTF-8 bytes.
- Generate the 310 policy rows from the pinned TypeScript object. Keep each channel list at its call site.
- Leave request coercion, the two host verdict producers, WebSocket state, pending maps, timers, `shaKey`, localization, i18n, and JSON frames on the host.

## Behavior classification

- Intent. A request uses its own policy row. Raising the request forces mutation while preserving the row's long flag. Prototype names and other unknown kinds take the default mutation verdict with a short wait flag. Save-draft always mutates with a short wait flag.
- Intent. Host classification takes precedence over the channel fallback. Exact channel names and the `lair:read-` prefix determine the fallback read-only verdict. The seven channel names on lines 345 and 356 of the pinned copy are identical and are kept in separate predicates. A merge-only mutant is equivalent. The two independent long-list omission mutants exercise the classified and fallback branches.
- Intent. Only `lair:request` uses the kind-specific timeout overrides. The other waits are numeric constants and the long flag selects the default first wait.
- Accident and port difference. `KIND_WAIT_MS[kind]` on line 59 can return an inherited object or function because its literal has `Object.prototype`. The source judge observes the original non-numeric result for 26 first-wait cases, verifies its type by name, and compares the ports with the requested numeric default. The case count includes all 12 inherited names from the VM's standard `Object.prototype`.
- Bug. No additional source bug was identified or changed.

## Language and verification gaps

| Scope | Exact compiler error | Workaround | Hand-only cases |
|---|---|---|---:|
| String literal `match`, shared frontend (GAPFIX-7 context) | `parse/syntax` at `root.pruv:8:13`: `match arm must be Some(x), None, Ok(x), Err(x) or Enum::Variant(...)` | The Pruv generator emits equivalent literal `string_eq` branches in the root. Hand Rust retains literal match arms. Exported Rust signatures still use `&str`, `bool`, the enum, and the bool struct. | 0 |

The rejected ABI shapes in GAPFIX-7 / LMAPQL-G1/G2/G7 are outside these normalized entries. All decisions execute in Pruv. The literal string match probe failed before backend selection.

## Results

macOS arm64, Mac compiler, and Clang/LLVM 23 for the LLVM link. PC Linux was not run. Both backends compared 1,670 hand and 1,670 Pruv results with the judge. Each backend had 1,198 mutation cases, 470 first waits, and two constants. There were zero unexplained differences, 26 known first-wait differences per lane, and zero hand-only cases. The rs/rust source-mutant run killed all 16 mutants by case differences.

Compiler, harness, and linker scratch used auto-cleaned `.wsmutate-*` directories under the benchmark. The local literal-match and ABI probes used this same directory. No copies were created under `/tmp`.

## Perf smoke

Five rounds and 1,000,000 calls per round. The two M cells cycle through 63 kinds and include request and non-request channels. The allocation count covers the timed loop via the Rust allocator. Both lanes had zero allocations in each cell. Ratios are Pruv/hand. The tiny constant entries are comparable to LMAPJE-P1 / LMAPJP-P1 and include the cost of the benchmark loop.

| Cell | Backend | Time ratio | Allocation ratio |
|---|---|---:|---:|
| channel_mutate M | rs/rust | **1.200293x** | 1.000000x (0/0) |
| first_wait_ms M | rs/rust | 0.995676x | 1.000000x (0/0) |
| unknown_ms tiny | rs/rust | **1.010374x** | 1.000000x (0/0) |
| part_stall_ms tiny | rs/rust | 0.997629x | 1.000000x (0/0) |
| channel_mutate M | rs/llvm | **2.040609x** | 1.000000x (0/0) |
| first_wait_ms M | rs/llvm | 0.997605x | 1.000000x (0/0) |
| unknown_ms tiny | rs/llvm | **1.001668x** | 1.000000x (0/0) |
| part_stall_ms tiny | rs/llvm | **1.004266x** | 1.000000x (0/0) |

Bold values mark all cells above 1.0x in this smoke run.

## PC Linux recheck (2026-12-07, via linuxrun.sh, `--lair-copy`)

`run.py` no longer passes `strict=` to `zip` (the PC Python is older than 3.10). Cases: 1670 on both backends, 0 unexplained differences, 26 known differences per lane. Mutants 16/16 killed. Smoke (time, allocs 0/0): rs/rust channel_mutate 1.03x, first_wait_ms 1.02x, unknown_ms 1.31x, part_stall_ms 0.99x; rs/llvm channel_mutate 1.69x, first_wait_ms 1.09x, unknown_ms 1.01x, part_stall_ms 1.30x. Cells over 1.0x are GAPS rows LMAPRE-P1.
