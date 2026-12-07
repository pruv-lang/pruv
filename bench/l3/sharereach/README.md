# Share reach and file eligibility (LMAP-SK)

This benchmark ports the pure parts of Lair's share UI from the source copy pinned
at commit `6e0d8b40`. Renderer state, URL parsing and clock inputs enter as host facts. The judge loads the TypeScript excerpts from the Lair checkout (`git show 6e0d8b40:<path>` in `$LAIR_REPO`, default `~/Projects/lair`) or `--lair-copy DIR` and checks
each imported line against its pinned fingerprint before evaluating it.

| Rule | Hand Rust | Pruv |
| --- | --- | --- |
| `share_allowed` | Boolean facts with temporary, web, local and remote branches | Same branch order, with a truth-table contract |
| `host_name` | Strip one leading and trailing bracket independently, then allocate an ASCII-lowercase copy | Compute the same bounds and copy borrowed runs into one ASCII-lowercase string |
| `private_host` | Check local names and parse four bounded decimal octets with `Option<u8>` | Check the same names and parse four ranges with `Option<i64>` |
| `web_reach` | A parse-result bit, protocol flag and normalized host select the reach enum | Same inputs and enum, including the closed branch |
| `remaining` | Integer floor for hours and integer ceiling for days and minutes | Same operations, with a contract for each result and payload |
| `first_line` | Trim ASCII whitespace, scan the first line by UTF-8 character indices and allocate the selected prefix | Scan byte positions, count UTF-16 units at UTF-8 lead bytes and allocate the same prefix |
| `ext_of` | Borrow the final component and suffix, then allocate a lowercase copy | Track slash and dot boundaries in a byte scan and allocate the lowercase suffix |
| `refused` | Check the lowercased extension against the image and binary tables | Same membership order on the same table entries |

Hand Rust walks bytes as `u8` / `usize`, never widened to `i64` (LMAPHE-S1).
Time inputs and their enum payloads use `i64`. The hand clipping limit is
`usize`, paired with a `u32` Pruv entry and matching decimal harness input.
The Pruv allocating entries accept at most 65,536 UTF-8 bytes. The direct
private-host tests exercise the classifier independently of URL parsing.

## Run

Run from this folder with Python 3, Node with `node:module.stripTypeScriptTypes`,
Rust, `pruvc` and Clang on the host.

```sh
python3 run.py --only cases --seed 90 --random 3000
python3 run.py --only mutants
python3 run.py --only perf --rounds 1000
```

`PRUVC_RS`, `RUSTC` and `CLANG` override the tool paths. `--lair-copy DIR`
selects a different location for the pinned source tree. With no `--only`,
the runner executes all three modes. The case harness prints one
`hand|pruv` result per input row. String payloads travel as UTF-8 hex.
Mutations are checked against the Rust-backend contracts or the same cases.
The performance runner reports median nanoseconds and counted allocations
per call. Max RSS, when available, is the process peak for the four cells
within one backend/lane/size invocation.

## Known differences

| Rows | Pinned TypeScript behavior | Spec verdict checked in both lanes |
| --- | --- | --- |
| KD-DECIMAL (8) | `Number` accepts empty and space-prefixed octets, radix prefixes, exponent notation and signed zero | Direct classifier accepts only nonempty decimal digits for each octet. The web boundary supplies URL-normalized hosts. |
| KD-TRIM (2), KD-FOLD-HOST / KD-FOLD-EXT (2), LMAPRB-P2 | Unicode whitespace trimming and lowercase | ASCII whitespace and lowercase, preserving other characters |
| KD-SURROGATE (2) | A UTF-16 slice at the middle of a pair emits a lone high surrogate | Clip to the preceding scalar boundary and append an ellipsis |

The judge checks that each KD row actually differs from the TypeScript output
and grades it against the spec verdict. TypeScript lone surrogates are
recorded as UTF-16LE hex in judge diagnostics.
