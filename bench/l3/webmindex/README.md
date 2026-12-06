# LMAP-IP · WebM duration and seek index

Source is Lair commit `8bd72631`, `src/renderer/webm-index.ts` (268 lines).
The judge checks the source hash and every line, stages the original TypeScript
in its temporary Lair copy, and appends exports for the piece tests. End-to-end
expected bytes come from the original `indexWebm` using a Node `Blob`.

## Pieces and calling convention

| Piece | Pruv status | Result |
| --- | --- | --- |
| `ebml_header` | Verified, both backends | `status, id, hdr, size`. Unknown size is `-1`. Error fields are zero. |
| `size_width` | Verified, both backends | Resolved VINT width. |
| `find_video_track` | Verified, both backends | Track number, `-1` for no video track, `-2` for malformed contents. The header offset is relative to `[start,end)`. |
| `scan_clusters` | Verified, both backends | `[status]` on failure or `[0,max_time,time,track,cluster,rel,...]`. |
| `head_plan` | Verified, both backends | `[status]` or the plan described below. |
| `size_bytes`, `build_cues`, `layout` | Verified, both backends | Size VINT (width 0 selects the width), Cues element, or rewritten Segment header and index bytes. |

The plan is `[0, seg_start, first_cluster, seg_end, max_time, seg_data,
info_slot, tracks_slot, range_count, ...ranges, ...cue_rows]`. A range is
`[start,end,filtered_info_size]`, where `-1` marks a range copied verbatim.
The slots index these triples. For the Info slot, layout walks its children
again and appends an eight-byte Duration to the retained children. Layout
expects a plan from the same input and the eight big-endian duration bytes.
The host assembles `b[0..seg_start] + layout + b[first_cluster..seg_end]`.
The file stays in one borrowed slice throughout the walk. Each lane writes its own layout. Windowed reads,
`Blob` handling and `f64` encoding are host operations.

Header statuses 1–3 mean EOF, invalid ID and invalid size, respectively.
Scan statuses 4–10 mean existing index, invalid top-level element, truncated
Cluster, unknown child size, truncated child, invalid BlockGroup child and
invalid block. Head statuses 11–15 mean invalid Segment framing, invalid
head element, duplicate Info, missing required head elements or Cluster, and
no cue. Status 16 marks a result larger than the vector representation bound.

## Known decisions and retained behavior

- **KD1** Unsigned payload reads saturate at `2^53-1`. The spec judge covers
  oversized TrackNumber and Timecode. Size VINTs are separate and retain an
  exact signed-64-bit representation through `2^56-2`, with `2^56-1`
  reserved as the eight-byte unknown marker. A BigInt oracle covers sizes
  above the safe Number range.
- **KD2** Zero TimecodeScale preserves the previous scale. Gap is
  `max(1,(2_000_000_000+scale)/(2*scale))` with integer division. The spec
  judge uses BigInt and covers the half-step at scale 400,000,000.
- **KD3** Duplicate Info gives status 13. The pinned source produces a Blob
  with a TimecodeScale child incorrectly placed at Segment level for the
  duplicate fixture.
- Block and header reads stop at the **file end**. A block requires four
  readable bytes and a first byte at least `0x80`. A length-two track VINT
  always fails because Lair requests four bytes and requires five for it.
- The sliced header reads against the outer element slice, even for
  TrackEntry children, and interprets an all-ones size as a number. The
  head walk checks an element's full span against the file length; the
  Segment end bounds the walk. An unknown or over-1-MiB head element,
  a sized Segment extending past EOF, an existing index, and zero cues
  all decline indexing.
- Only safe-integer numerical results are compared directly to JavaScript
  Number results. The designated KD and exact-width rows use integer spec
  oracles. The fixture set includes a hand-assembled 16×16 VP8 WebM with
  two decodable frames, truncated prefixes, randomized clusters and files,
  and targeted boundaries for the individual pieces.

## Shape and gaps

| Row | Effect |
| --- | --- |
| Byte and offset types | Hand indexes and offsets are `usize`; byte comparisons stay `u8`, and the signed block offset is decoded as `i16`. Pruv uses `i64` offsets and widened byte expressions, including signed-offset decoding. Both accumulate unsigned values as `i64`. |
| Proof anchors | Pruv has three pure predicates for exact successful boundaries: one block, one video TrackEntry, and a minimal indexable file. These appear in contracts and invariants only. |
| Plan and scan vectors | Hand uses `push` and indexed writes. Pruv uses `vec_push(move ...)`, `vec_get`, and `replace(inout ...)`. |
| Byte buffers | Hand uses `Vec<u8>` and Pruv uses owned `[u8]`. Both calculate the output size before reserving at the same three writer entry points, then append in the same loops. Layout checks that the written head matches the planned length. The byte-buffer capacity limit is 2^40 bytes. |
| Writer contracts | The size writer pins the one-byte encoding and the length at the two-byte boundary. The cue writer pins the complete output length, including at the 4/5 and 564/565 cue transitions. |
| LG-26 | The harness encodes big-endian `f64` duration bytes for both lanes. |

## Running

From the Pruv working copy, use Node with TypeScript stripping (tested on
Node 26), Python 3, Rust, and clang for the LLVM lane. The PC receives a
temporary, untracked pinned source file with the bundle.

```sh
lair_copy=bench/l3/webmindex/.lair-copy
mkdir -p "$lair_copy/src/renderer"
git -C /Users/spica4345/Projects/lair show 8bd72631:src/renderer/webm-index.ts \
  > "$lair_copy/src/renderer/webm-index.ts"
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C "$PWD" -- \
  'python3 bench/l3/webmindex/run.py --lair-copy bench/l3/webmindex/.lair-copy --smoke --rounds 3'
rm -r "$lair_copy"
```

When the PC Linux lane is unavailable, the same driver can run with the installed Mac compiler.
Pass `--lair-copy` with the staged source to run from a clean checkout.
The option needs only the pinned TypeScript file at the path above. Omit it
when the pinned Lair checkout is locally readable. The driver creates and
cleans its own scratch directory.
Use `--smoke --mac-fallback` to label fallback timings and `--seed` or
`--random` to change randomized coverage. The smoke runs only after both
correctness lanes and the mutants pass. Ratios are Pruv time divided by
hand time, with no performance gate.

## Results

With the default seed, the judge checked 2,392 cases per lane on rs/rust
and rs/llvm, including 633 size-byte and cue-byte cases and 374 index
fixtures. Both lanes matched the judge on both backends. Successful index
fixtures compare the complete output bytes, assembled with the layout
from the lane under test. The rs/rust mutation run killed all five mutants.
Verification rejected the first-cue and track-type changes. The judge
caught the BlockGroup keyframe, duplicate-Info status, and cue relative
position changes. The cue writer mutant differed on 295 fixtures.

Timings are smoke only, on the PC Linux lane: median of three rounds, hand
and Pruv alternated in the same run. The table reports **Pruv time divided by
hand Rust time**. A ratio above 1.0× means Pruv took longer.

| Smoke cell | smoke, PC Linux rs/rust | smoke, PC Linux rs/llvm |
| --- | ---: | ---: |
| `scan_clusters` L (20,000 blocks) | 0.691× | 1.006× |
| `find_video_track` M (513 entries) | 0.551× | 0.582× |
| `ebml_header` tiny | 0.541× | 1.026× |
| `build_cues` M (512 cues) | 0.575× | 0.501× |
| `build_cues` L (20,000 cues) | 0.542× | 0.509× |

Two rs/llvm cells exceed 1.0× (`scan_clusters` 1.006×, `ebml_header` 1.026×):
smoke only, owed to REMEAS-n. No cell reaches 1.5×. The cause of the cells
where Pruv is faster than hand Rust was not investigated.

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 2.0-3.9 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | scan | 0.752 (0.739-0.769) | at or under hand |
| rs/rust | tracks | 0.514 (0.510-0.523) | at or under hand |
| rs/rust | header | 0.535 (0.529-0.539) | at or under hand |
| rs/rust | cues-M | 0.574 (0.549-0.581) | at or under hand |
| rs/rust | cues-L | 0.546 (0.543-0.549) | at or under hand |
| rs/llvm | scan | 1.001 (0.982-1.023) | noise band (over median) |
| rs/llvm | tracks | 0.573 (0.564-0.577) | at or under hand |
| rs/llvm | header | 0.978 (0.963-1.048) | noise band (under median) |
| rs/llvm | cues-M | 0.475 (0.472-0.482) | at or under hand |
| rs/llvm | cues-L | 0.495 (0.484-0.500) | at or under hand |
