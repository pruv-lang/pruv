# Work-line progress visibility

This piece ports two predicates from Lair's work-line synchronization. The host
trims both strings, selects attention text, manages the previous measurement,
assembles the title and updates the DOM and animation-frame queue. The clipping
call reads both layout widths while the line is temporarily collapsed.

| Entry | Hand Rust and Pruv kernel shape | Cost |
| --- | --- | --- |
| `progress_hidden` | Two borrowed strings, constant-time emptiness test followed by exact equality | Linear in shared compared bytes at equal length, zero copies and allocations |
| `progress_clipped` | Two signed 32-bit DOM widths and one strict comparison | Constant time, zero copies and allocations |

Exact UTF-8 equality agrees with JS equality over prepared Unicode scalar text.
Combining sequences remain distinct from precomposed characters. Lone UTF-16
surrogates are outside this borrowed-string input domain. No change in source
behavior is intended for the covered domain.

Run `python3 bench/l3/worklinevisibility/run.py --lair /path/to/lair` with the
release compiler, Rust, LLVM, and Node with type stripping. `--lair-copy` checks
the complete file at its original relative path. Use `--show-entries` for
generated code inspection before running `--smoke-after-shape` on Linux. The
default smoke measures clipping. Both generated text entries have an additional
public length check, so the default smoke excludes text sizes.
