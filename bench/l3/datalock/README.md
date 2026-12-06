# LMAP-EV — data folder lock decisions (Lair `src/host/data-lock.ts`)

Lair commit `5ee126a9`. The decision half only: the host keeps the SQLite lock, file reads and writes, `realpath`,
`lstat`, `statfs`, `process.kill`, start / boot ids, `JSON.parse`, `randomUUID`, clocks and the refusal texts.

| Piece | Lair line | Here |
|---|---|---|
| `HOST_ID` regex | 24 | `pub fn host_id_ok(text)` (byte walk, ASCII hex either case) |
| `assertRegularFile` | 158 | `pub fn regular_code(mode, nlink, want, uid_known, uid, me)` |
| `assertLocalFilesystem` network set | 172 | `pub fn local_fs_ok(linux, type_known, fs_type)` |
| `resolveDataDirectory` (+ `assertSameOwner`) | 180, 149 | `pub fn resolve_code(...)` (+ `fn blank`, `fn path_same`) |
| `readMetadata` | 208 | `helper_ok`, `backend_ok`, `cleanup_ok`, `children_code` (+ `fn child_ok`) and `metadata_code` |
| `probeProcess`, `processAlive` | 269, 287 | `pub fn probe_code`, `pub fn process_alive` |
| `probeTerminalHelper`, `helperBlockMessage` | 296, 317 | `pub fn helper_code` (UNKNOWN_ID passed in), `pub fn block_code` |
| `verifyPreviousOwner` | 323 | `pub fn previous_code(...)` |
| `assertNoRegisteredChildrenSurvive` | 540 | `pub fn children_survive(presence)` (+ `fn settled`) |
| `buildMetadata` | 405 | `pub fn carry_mask(...)` (bits 1 nonce kept, 2 children, 4 terminalHelper, 8 lastCleanup, 16 backendProcess; -50 startTimeUnknown) |
| `checkPreviousBackend` | 519 | `pub fn poll_code(has_entry, presence, now, deadline)`, one call per poll; the host loops and sleeps |
| `forgetPreviousBackend` | 535 | `pub fn forget_ok(present, current, entry)` |

Files: `hand/datalock.rs` (hand Rust, written first), `root.pruv` (the port, same 18 pub fns in the same order),
`harness.rs` (host glue + cases + perf), `judge.mjs` (Node judge on the exact Lair lines), `run.py`, `pruv.json`.

## Host

- Every refusal is a code (one per wire key, `0` ok, `1` null record); the host throws `DataLockError(kind, text,
  wire(key))`. Codes: 10-23 readMetadata, 30-40 resolveDataDirectory, 50-54 owner / children (NOTES has the table).
- JSON fields arrive as kind codes (0 absent, 1 null, 2 bool, 3 number, 4 string, 5 array, 6 object); `version === 1`,
  `parsed_ok` (JSON.parse threw or gave `null` → io) and the helper status index (0-3, else -1) are host flags.
- errnos: 0 none, 1 ENOENT / ESRCH, 2 other. Presence: 0 absent, 1 alive, 2 unknown.
- The harness probes every child up front (the stubs have no side effects); TS stops at the first decisive child.
  `children_survive` returns the first alive / unknown in order, so the verdict is the same.

## Known differences (judged by spec.ts)

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | `input.trim()` drops Unicode white space (U+00A0, U+FEFF, U+2028 ..) | ASCII white space (9-13, 32) | accident |
| KD-2 | `String(helper.status)` takes `["running"]` | the four JSON strings only | accident |
| KD-3 | notLocalFs is thrown inside the `try` and rethrown as kind `io` (key kept) | kind `kind` | bug |

## Run

    PRUVC_RS=<pruvc-rs>/target/release/pruvc python3 run.py [--only cases|mutants|perf] [--random N] [--seed N]
    python3 run.py --lair-copy <dir holding src/host/data-lock.ts at 5ee126a9>   # lanes without the Lair repo

`run.py` checks the six judged pieces by sha256[:16] (24, 26-39, 141-255, 269-345, 405-422, 510-551), writes
`work/lair/lair.ts` (stub header + pieces) and `spec.ts` (KD-1/2/3 edits), judges ~30,000 generated cases (boundaries +
random worlds) with Node, compares hand and Pruv on rs/rust and rs/llvm, builds 22 mutants of `root.pruv` on rs/rust,
and times a smoke perf cell set (host_id_ok L 100,000 ids, metadata_code L 100,000 records, children_survive M 1,000
calls over 200 children).

Contracts are exact except where a str equality decides the result: a fn with a str param cannot be called in a
contract (LMAPEI-C2), so `probe_code`, `helper_code`, `previous_code`, `carry_mask`, `forget_ok` and `path_same` are
pinned by cases and mutants.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | host_id_ok n=100000 | 1.044 (0.950-1.070) | noise band (over median) |
| rs/rust | metadata_code n=100000 | 1.011 (0.867-1.049) | noise band (over median) |
| rs/rust | children_survive n=200 | 1.059 (1.018-1.107) | over hand in every run |
| rs/llvm | host_id_ok n=100000 | 1.033 (0.782-1.151) | noise band (over median) |
| rs/llvm | metadata_code n=100000 | 0.892 (0.719-1.036) | noise band (under median) |
| rs/llvm | children_survive n=200 | 0.930 (0.799-1.074) | noise band (under median) |

LG-USIZE: positions usize, bytes u8
