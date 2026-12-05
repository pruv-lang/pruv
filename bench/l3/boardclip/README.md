# boardclip (LMAP-GA): verdicts for capture-board video bundles

Port of `src/backend/board-media.ts` and its shared constants from Lair `2572645e`, on Pruv `78feee32`.
`hand/boardclip.rs` and `root.pruv` use the same function order, branches, slice borrows, two-stage offset loop and
result allocation points.

- `file_name` takes a positive safe-integer version and a code 0-11 in `BOARD_FILE_VARIANTS` order. Video MIME 0/1 is
  WebM/MP4 and source 0/1/2 is screen/window/display. Scene kinds 0-3 are start/change/interval/end.
- `duration_code`, `header_code` and `frame_code` return 0 for success, 1 for a format error and 2 for an exceeded
  limit. The host reads the JSON and builds the type flags; integer flags use `Number.isSafeInteger`.
- `header_len` returns a positive header length or -1/-2. `layout` returns `[1]` or
  `[0, poster_at, frame_at..., video_at]`. The frame count and sizes are already checked, so their sum is at most 8 MiB.
- Reading order is the poster WebP, the frame JPEGs, then the video EBML/MP4. The 3-byte `FF D8 FF` is also a valid
  JPEG signature. File APIs and JSON parsing stay in the host. For a MIME code outside the domain, `video_head_ok`
  returns false and `video_variant` returns -1.

## Running

From the repository root, with an existing `pruvc-rs`, Rust, Clang and Node 22.13 or later (for
`stripTypeScriptTypes`). `PRUVC_RS` names the compiler. Without a Lair checkout, give `--lair-copy` a directory holding
the four source files of the pinned commit at their original relative paths.

```sh
python3 bench/l3/boardclip/run.py --only cases --lair-copy /path/to/lair --seed 1 --random 2000
python3 bench/l3/boardclip/run.py --only mutants --lair-copy /path/to/lair
python3 bench/l3/boardclip/run.py --only perf --rounds 5
```

The judge checks the source lines it extracts from the four files against the originals line by line and runs the real
Lair functions. With a fake file handle it compares short reads, total size mismatches, the reading order when several
signatures are wrong, and the write offsets and file names on success. Performance is a smoke run: hand and Pruv order
alternates every round per backend, calling the signature checks, the 8-frame layout and the frame verdict one million
times each.

## Status

- On PC Linux, 3,416 cases (seed 1) and 6,415 cases (seed 77, random 4000) had 0 failures.
- Mutants: 5/5 caught. Four are rejected by the proofs (JPEG minimum length, duration limit, trailing bytes, MIME
  variant) and one by the judge (version increment). The compiler's integer-to-string specification models the digit
  count and character range, so the actual version digits in a file name are also checked by the judge.
- `LMAPEZ-C2` shows as a `Vec<i64>` return with the status as its first element. Floating-point values come in as scalar
  arguments and ran on both backends. The slice mixing of `LMAPBT-G1 / LG-26` and the rounding operation of `LG20-L1`
  are not needed in this port.
- Performance, smoke only (PC Linux, 5 rounds, n=1,000,000), owed to REMEAS-2:

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| signatures | 1.041x | 0.772x |
| layout | 1.068x | 0.934x |
| frame_code | 1.005x | 1.017x |

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 1.7-2.1 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | signatures | 1.048 (1.046-1.068) | over hand in every run |
| rs/rust | layout | 1.061 (1.053-1.067) | over hand in every run |
| rs/rust | frame_code | 0.999 (0.997-1.002) | noise band (under median) |
| rs/llvm | signatures | 1.043 (1.041-1.064) | over hand in every run |
| rs/llvm | layout | 0.926 (0.907-0.930) | at or under hand |
| rs/llvm | frame_code | 1.008 (0.995-1.016) | noise band (over median) |
