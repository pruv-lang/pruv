# LMAP-CA: remote door reach verdict (Lair @ 653ace14)

The pure part of the remote door reach probe: `reasonItem` / `reason` (an error turned into the Korean reason
sentence) and `classify` (an HTTP answer turned into the reach verdict and its sentence). Hand Rust first
(`hand/reachprobe.rs`), Pruv in the same structure (`root.pruv`), contracts pin the boundary values. Node runs the
Lair lines as the judge.

## Pieces (Lair commit 653ace14)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/remote/reach-probe.ts` `reason` | 17 | `reason_detail` (`reason` is the `detail` field) |
| same file, `reasonItem` | 20-28 | `eq_ci`, `at_ci`, `at_eq`, `has_ci`, `cert_like`, `reason_kind` / `reason_detail` (one entry per field, LMAPAH-G1), `width`, `units`, `utf16_cut` (`.slice(0, 160)` in UTF-16 units over a UTF-8 str) |
| same file, `classify` | 31-49 | `cloudflare`, `access`, `classify_verdict` / `classify_detail` (status text by LG-25 `string_push_int`) |

Codes: reason kind name-not-found 0, refused 1, dropped 2, unreachable 3, cert 4, raw 5 (no `detailI18n`); verdict
lair-answered 0 (`result` 'lair'), guarded 1 ('guarded'), lair-other 2, redirected 3, not-lair 4 (all 'other').
The sentences are byte-exact copies; the cert sentence has the code inserted, lair-other the status and code.

Host side (not ported, cited): `probe` (node:https, timers, the 64 KB body cap), `JSON.parse` of the body into
`lair` / `code` (LG-16), `new URL(String(headers.location ?? ''), address).hostname.toLowerCase()` (LMAPBE-G1, ''
on a throw; the port's `access` takes that host), the `headers` record read (`cf-ray` presence, `String(server ?? '')`),
`error.code` / `error.message` read from the thrown value, and the `wire(...)` keys and `address` / `result` fields.
The judge has a `wire` stub (`(k, a) => ({ k, a })`) in front of the copied lines since `src/shared/i18n/wire.ts` is
not loaded; it maps the key to the code above and checks `result`, `address`, the cert key's `code` argument and
`reason(e) === reasonItem(e).detail`. The case runner gets the location hostname from Node in one call (run.py `hosts`).

## Run

```
python3 bench/l3/reachprobe/run.py --only cases     # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/reachprobe/run.py --only mutants   # root.pruv mutants on rs/rust
python3 bench/l3/reachprobe/run.py --only perf      # M (100) / L (100000) cells vs hand
```

`cases` needs Node 26 and the Lair checkout (`git show 653ace14:...`), or `--lair-copy DIR` holding
`src/remote/reach-probe.ts` at that commit. Outputs go to `work/` (ignored). Every run checks the structure first.
Case tags (harness.rs `case`, judge.mjs `one`): `RD` (reasonItem), `CV` (classify). Texts over 64 bytes compare as
`#<bytes>:<FNV-1a 32>`.

## Known differences (KD)

| row | kind | what | judged by |
|---|---|---|---|
| KD-1 | bug (Lair) | `.slice(0, 160)` cuts UTF-16 units and can keep a lone high surrogate when an astral char straddles unit 160 (it then prints as U+FFFD); the port drops the half (one unit shorter). | spec.mts (drop the half) |

`/i` without the `u` flag folds ASCII only (ſ, the Kelvin sign do not fold to ASCII), so the byte loops need no KD row.

## Results (2026-12-04, Mac)

- Source: 29 lines in 3 pieces match 653ace14 by number, first line and hash.
- Cases: 12133 (RD 2865, CV 9268: pins over every branch, 3xx near-miss hosts, messages at 158..161 units with astral
  chars at the cut, 6000 random, seed 1). rs/rust: **0 unexplained differences**; rs/llvm: **0 unexplained
  differences**. KD judged by spec: 38 (KD-1).
- Mutants (rs/rust): 19 of 19 killed: 11 detected by cases, 7 rejected by `ensures`, 1 by `invariant_preserved`.
- Structure: 14 fns in root.pruv and hand, same names in the same order.
- Perf (Mac only, PC remeasure owed: the PC Linux lane answered 91, memory busy; hand and Pruv rounds alternate, median
  of 15, ratio = Pruv / hand, allocs per round equal in every cell):

| cell | rs/rust | rs/llvm |
|---|---|---|
| classify M 100 | 0.940 | 0.979 |
| classify L 100000 | 0.924 | 0.975 |
| reason M 100 | 1.000 | 1.027 |
| reason L 100000 | 1.017 | 1.026 |

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | classify 100 | 0.842 (0.838-0.893) | at or under hand |
| rs/rust | reason 100 | 1.035 (0.997-1.044) | noise band (over median) |
| rs/rust | classify 100000 | 0.868 (0.860-0.937) | at or under hand |
| rs/rust | reason 100000 | 1.014 (1.009-1.029) | over hand in every run |
| rs/llvm | classify 100 | 0.676 (0.649-0.705) | at or under hand |
| rs/llvm | reason 100 | 0.966 (0.942-0.970) | at or under hand |
| rs/llvm | classify 100000 | 0.722 (0.712-0.743) | at or under hand |
| rs/llvm | reason 100000 | 0.950 (0.936-0.963) | at or under hand |
