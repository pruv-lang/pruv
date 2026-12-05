# JSON array stream splitting

`hand/jsonsplit.rs` and `root.pruv` port the byte scanner in Lair's
`src/backend/migrate/json-array-stream.ts` at `7ef7449c`. That commit has no
caller in `src/`. The ports have the same seven functions, one byte loop and
one event vector per feed. Their structural difference is zero in source.
Pruv adds contracts, loop invariants and proof assertions.

`run.py` builds the Rust harness against rs/rust and rs/llvm. `judge.mjs`
checks all 89 pinned lines against the supplied source, strips TypeScript
syntax and executes the original generator. It compares yields and errors
with each lane and compares the hand and Pruv event and state traces.

```sh
python3 bench/l3/jsonsplit/run.py --lair-copy /path/to/pinned/tree
python3 bench/l3/jsonsplit/run.py --only cases --hand-only --lair-copy /path/to/pinned/tree
```

The copy contains the original relative `src/backend/migrate/json-array-stream.ts`
path. The runner reads from the local Lair checkout at the pinned commit if
`--lair-copy` is omitted. The full run uses an existing Pruv compiler
(`PRUVC_RS` can select it), Rust, LLVM tools and Node. Use `--only mutants`
or `--only perf` to select those runs. Perf reports feed-only smoke medians
for M (one 1 MiB chunk of small elements), L (one 1 MiB chunk containing one
long string), and X (the L input split into 64-byte chunks). There is no
timing gate.

The host handles async iteration, carried Buffer copies, Buffer concatenation,
UTF-8 conversion and JSON.parse. It drops carried buffers on a too-large
event or when a feed ends with overflow set. Both ports emit zero-length
carry ranges when an element spans an empty chunk and the limit permits it.
The ports reset the private size counter on overflow and stop incrementing
it. Nesting depth saturates at 2^62 so increments stay in i64. Reaching that
ceiling would take at least 4 EiB of opening bytes in one element. The
TypeScript depth counter has no explicit cap. LMAPGM-G2 requires a fieldwise
copy between LLVM's plain constructor/read record and the inout record.

`feed` requires `0 <= max_bytes <= 2^40` and a chunk of at most 2^37 bytes
(at most six event words per byte keeps the event vector within the proven
push bound). Contracts also pin the error result (one event, kind 5), the
last event of a closed array (kind 4) and the last event of an open element
that is still being collected (kind 6, ending at the chunk length).
