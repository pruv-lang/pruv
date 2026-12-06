# Lair audio artwork kernels

Hand Rust and a matching Pruv port of the byte-reading kernels from Lair
`src/desktop/audio-art.ts` at commit `8bd72631`. The kernels cover ID3 syncsafe
sizes, de-unsynchronisation, PIC/APIC parsing, the MP4 box and cover-data walks,
the FLAC picture block, cover selection, and the container dispatch predicates.
The host handles file I/O, the MP4 parent-box chain, the FLAC block-header loop,
and image URL encoding.

ID3 returns status-prefixed rows and an owned byte arena as a pair. Status 1 is
the short extended-header exception. Each picture row contains type, backing
source, offset, and size. Selection returns the row offset plus 1 for JPEG
or 2 for PNG, or −1. Picture records name the numeric picture type `kind`.
Box offsets are in the JavaScript safe-integer range.

Run from the repository root with Node.js 22.18+ and the usual L3 Rust and LLVM
toolchain. Point `PRUVC_RS` at the compiler built from this checkout if needed.

```sh
python3 -B bench/l3/id3art/run.py --lair-copy bench/l3/id3art/.lair-copy
python3 -B bench/l3/id3art/run.py --lair-copy bench/l3/id3art/.lair-copy --perf --rounds 7
```

The driver checks implementation structure, checks both lanes against the
hash-pinned TypeScript source, and tests six mutants. Smoke prints the median
paired Pruv/hand ratio, with alternating order and checked output checksums.

## Known differences

None in the judged hand Rust behavior. Invalid external row offsets and source
IDs have no TypeScript representation and are skipped by the row adapter.

## Shape notes

- The growable byte buffer is `[u8]` in Pruv and `Vec<u8>` in hand Rust. `resync` reserves exactly once
  (`arr_reserve` / `reserve_exact`, R-6g4-1); frames appended to the walk arena grow by push in both.
- `append_resync` appends into an `inout [u8]` (`&mut Vec<u8>`), so its contract states the kept prefix with `old()`.
- Public contracts spell out byte expressions: they cannot name private functions (`public_interface`) or call
  functions that have `requires` (`call_in_contract`).

## Results

PC Linux x86_64, 4120 cases (seed 1): hand/TypeScript, rs/rust and rs/llvm have 0 unexplained differences; structure
diff 0; hand mutants 6/6 and Pruv mutants 6/6 killed. Under a loaded PC lane one run can exceed the driver's 120 s
compile limit; that is a timeout, not a verification result.

Smoke, PC Linux, 7 rounds, Pruv/hand (not a gate measurement):

| cell | rs/rust | rs/llvm |
| --- | --- | --- |
| resync L (4 MiB) | 1.206x | 1.214x |
| id3_pictures M | 1.603x | 1.353x |
| box walk M | 1.075x | 0.986x |
| best_picture M | 0.499x | 0.595x |

`id3_pictures M` is over 1.5x (LMAPIK-P1): the per-push 2^40 length stop that `arr_push` adds (R-6g4-2a), the
per-push guard family of LMAPAN-P1. One rs/rust diagnostic run that removed only that test from the generated code
measured id3_pictures 1.71x -> 0.87x and resync 1.15x -> 1.00x. rs/llvm was not diagnosed this way.

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 1.0-19.9 at run start (loaded: 1 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | resync L | 1.166 (1.161-1.178) | over hand in every run |
| rs/rust | id3_pictures M | 1.338 (1.331-1.372) | over hand in every run |
| rs/rust | box walk M | 0.999 (0.996-1.014) | noise band (under median) |
| rs/rust | best_picture M | 0.496 (0.494-0.510) | at or under hand |
| rs/llvm | resync L | 1.245 (1.242-1.270) | over hand in every run |
| rs/llvm | id3_pictures M | 0.936 (0.912-0.954) | at or under hand |
| rs/llvm | box walk M | 0.999 (0.994-1.006) | noise band (under median) |
| rs/llvm | best_picture M | 0.584 (0.581-0.587) | at or under hand |
