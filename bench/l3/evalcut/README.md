# evalcut (LMAP-PI)

Pure UTF-8 clipping and pack-budget decisions from Lair commit `509849fc`, `src/desktop/browser/evaluate-result.ts`.

| Pruv entry | Lair lines | Result |
| --- | --- | --- |
| `eval_value_bytes`, `eval_error_bytes` | 5–6 | 6144 and 1024 bytes. |
| `cut_bytes_len`, `needs_ellipsis` | 70 | Kept prefix byte length and an ellipsis flag (0 or 1). |
| `text_bytes`, `page_cut_len` | 80–98 | UTF-8 byte length and the longest whole-code-point prefix within the budget. |
| `pack_first_room`, `pack_room` | 99–109 | Initial room (6080), then accept (-1), fallback (-2), or the next room (0–6080). |

The caller supplies `round_in` (0–11), current room (0–6080), and the UTF-8 size of the serialized JSON, including quotes, escapes and any suffix. A fit on round 11 still succeeds. An overshoot on that round selects the ellipsis fallback. Limits and externally supplied byte counts in the integer decision entries are tested in the range 0–1,048,576. There are no ported callees. The host retains localized suffixes, JSON construction, retries, Buffer APIs, the serializer (12–69), and the wrapper's script assembly and asynchronous evaluation (76–79, 110–119).

## Known differences and decisions

| Row | Classification | Decision and judge coverage |
| --- | --- | --- |
| KD-1 | Preserved accident | Clipped host text drops every trailing U+FFFD, including real replacement characters. Unclipped text preserves them. The exact Lair line judges runs of U+FFFD and truncation next to a partial code point. |
| KD-2 | Preserved intent | The page uses UTF-16 units internally. On valid UTF-8 input, the byte prefix agrees with the page's surrogate-aware cut. The judge checks Lair against an independent code-point prefix specification on 1-, 2-, 3-, and 4-byte characters, including cuts within surrogate pairs. Isolated UTF-16 surrogates are outside the `str` input domain. |
| KD-3 | Preserved intent | The host and page own their final text and JSON. The host clipping flag applies only when the input exceeds the budget. The pack judge observes exact-fit, overshoot, zero room, round-11 fallback, and real JSON escaping against the pinned pack body. |

Hand Rust walks bytes as `u8` with `usize` indexes, never widened to `i64` (LMAPHE-S1).

LMAPIK-P1 informs returning lengths instead of building clipped strings. LMAPFR-G2 and LMAPHA-G1 concern UTF-8 byte facts on `str`. The cut proof uses explicit byte tests and bounds, and the judge checks whole-code-point behavior. LMAPEV-P1 and LMAPEY-G1 are related byte-walk performance rows. LMAPCF-G1 (Unicode categories) is outside this piece. LMAPIW-P1 predicts that the three tiny constant cells (`eval_value_bytes`, `eval_error_bytes`, `pack_first_room`) may exceed hand time, especially on rs/llvm.

## Run

```sh
python3 bench/l3/evalcut/run.py --lair-copy .lmap/lair-509849fc
python3 bench/l3/evalcut/run.py --only oracle
python3 bench/l3/evalcut/run.py --only cases --hand-only
python3 bench/l3/evalcut/run.py --only mutants --hand-only
```

The default run checks normalized function bodies, compares both backends and hand Rust to pinned Lair, checks Pruv mutants, and runs timing smoke. The Node judge asserts each included source line and evaluates the extracted helpers without loading the TypeScript module (LMAP-O). Synthetic pack probes inject only loop state and serialized length at the host boundary. Set `PRUVC_RS`, `PRUV_CLANG`, `RUSTC`, or `NODE` to select tools. Use `--only structure|oracle|cases|mutants|perf` to select a stage.

The smoke alternates hand and Pruv on 100 KB of mixed-width text, generated pack overshoot tuples, and the three constant functions. Timings are labeled “smoke, loaded” and carry no acceptance threshold. Ratios above 1.0x are smoke only, owed to REMEAS-n.
