# LMAP-V — channel origins (Lair `src/remote/shared.ts`)

Lair commit `657ef63e1320da98ee1498670afb17dae220bfff`, file `src/remote/shared.ts`.

| Piece | Lair line | Here |
|---|---|---|
| `GUEST_FEATURE_SESSION_PROJECT` | 111 | local constant `"session-project"` in `has_session_project` |
| `hostKnowsSessionProject` | 238 | `has_session_project` + driver `host_knows_session_project_test(state: i64, features: Vec<String>)` (R-6f-9, LMAPV-G1) |
| `channelOrigin` | 1093 | `pub fn channel_origin(text: str) -> Option<String>` (R-6f-8) |
| `sshTunnelOrigin` | 1114 | `fn ssh_tunnel_origin` (private; reached through `guest_channel_origin`) |
| `guestChannelOrigin` | 1128 | `pub fn guest_channel_origin(text: str) -> Option<String>` (R-6f-8) |
| `developmentLoopbackOrigin` | 1136 | `pub fn development_loopback_origin(text: str) -> Option<String>` (R-6f-8) |

Files: `hand/origins.rs` (hand Rust, written first), `root.pruv` (the port, same structure), `harness.rs` (cases + perf),
`judge.mjs` (Node judge on the exact Lair lines), `run.py` (runner), `pruv.json`.

## How to run

```
python3 bench/l3/origins/run.py                       # cases, mutants, perf (needs /Users/spica4345/Projects/lair at 657ef63e)
python3 bench/l3/origins/run.py --only cases          # or mutants / perf
python3 bench/l3/origins/run.py --lair-copy DIR       # DIR/src/remote/shared.ts = the file at 657ef63e (lanes without the Lair repo)
```

On the PC Linux lanes: `bash work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/origins/run.py --lair-copy <copy>'`
(exit 90–93 = no lane, fall back to the Mac). `run.py` asserts each TS block occurs exactly once in `shared.ts`, copies the
lines to `work/lair/shared.ts`, and writes `spec_shared.ts` (the KD-1 spots in ASCII form) next to it.

## Structure vs hand Rust

Structure diff 0 for code: the same 22 functions with the same loops and branches. Two things differ, and neither is code:
`lower_is` is a contract-only helper (used only in `eq_ci`'s `ensures`/invariant), and the hostKnowsSessionProject part
sits above the `TEXT ENTRIES` marker (it let rs/llvm build that prefix while the text entries waited on LG-25).

## Contracts (all verified on rs/rust)

- `lower`, `is_auth`, `is_space`… pin their exact byte sets. `trim_lo`/`trim_hi` pin first/last kept byte.
- `host_ok` loop invariant `dots >= 0 && dots <= k - a && (dots == 0 || start >= a + 2)`; `label_63`/`host_dot` mutants are
  rejected by it and the ensures.
- `origin_text` ensures `len(result) <= len(scheme) + (b - a) + 6`.
- `loop_host_end` pins `result ∈ {-1, p+9, p+5 (v6 only)}`, pins that `"localhost"` gives `p+9` and `"[::1]"` (v6) gives
  `p+5`, and pins the ASCII / not-space ending.
- `port_tail`: `hi != q || result == -1`; `result < 0 || (q < hi && t[q] == ':')`.
- `channel_origin`: negative pin `!(len >= 5 && text[0]=='h' && text[4]==':') || None` (an `http:` text is refused).
- `guest_channel_origin`, `ssh_tunnel_origin`: positive pin `text == "http://localhost"` → `Some` of length 16.
- `development_loopback_origin`: positive pin `text == "http://[::1]"` → `Some` of length 12.
- driver: `state 0 → true`, `state 1 → false`, `true → state 0 || len(features) > 0`.

No contract is also true for an always-None result. Exception: `channel_origin` has only a negative pin, because a
positive one needs a per-label `host_ok` contract (LG-14). The judge holds the positive side (129 non-null O results).

## TS behaviour: intent / bug / accident

| Row | Kind | What | Pruv / hand |
|---|---|---|---|
| intent | — | https-only for `channelOrigin`, http loopback for ssh/dev, default ports dropped, lower-cased host, label rules | ported |
| KD-1 | accident | `text.trim()` strips Unicode white space (NBSP, U+2028, BOM…); `/\s/` and `[^\s]` are Unicode; `toLowerCase()` maps e.g. K (U+212A) to `k` | ASCII trim / `\s` / lower; spec judge (`spec_shared.ts`) decides these cells |
| KD-2 | accident (0 cells) | `/i` without `u` does not fold any non-ASCII letter to ASCII, so `localhoſt` etc. do not match | same as TS: 0 differing cells |
| KD-3 | accident | `Number(port)` drops leading zeros (`:0443` → 443, dropped as default) | ported as is (port digits parsed as a number) |

## Gaps

- LG-25 (rs/llvm): closed by LG-LLVM-3 (2026-12-04); the full file builds on rs/llvm and no cell waits.
- LMAPV-G1: the TS input `string[] | null | undefined` has no Pruv entry type, so a driver with an `i64` state +
  `Vec<String>` stands in. Exact errors (on both rs/rust and rs/llvm):
  - `features: Option<Option<Vec<String>>>` →
    `{"stage":"type","line":16,"col":5,"code":"foreign_owned_type","message":"Option<Vec<String>> cannot be a type argument"}`
  - `pub fn host_knows_session_project(features: Option<Vec<String>>) -> bool` →
    `{"stage":"type","line":16,"col":5,"code":"entry_signature","message":"host entry crate::host_knows_session_project cannot have the type Option<Vec<String>> in parameter features: it holds an Option with an owned String, array or Vec payload"}`
- LG-14: no per-element pin for the features list (Vec<String> elements are not readable in a contract) and no per-label
  contracts, so `channel_origin` has no positive pin.

## Results (Linux lane, 2026-12-04, seed 1, 3000 random cases)

- Cases: 3582 judged (non-null / true: O 129, G 160, D 42, K 120).
  - rs/rust 0 unexplained differences; KD-1 judged by spec 49 (O 17, G 25, D 7).
  - rs/llvm 0 unexplained; KD-1 49; 3267 origin cells waiting (LG-25). Since LG-LLVM-3: 0 waiting,
    0 unexplained.
- Mutants: 10/10 killed — rejected by the verifier: knows_null, trim_end, auth_at, label_63, host_dot, ssh_v6 (ensures),
  port_five (invariant_preserved); detected by cases: feature_name (71), port_443 (30), dev_port0 (4).
- Perf (median ns over 9 rounds, ratio Pruv / hand, allocs per round Pruv/hand; lane load ~3.6–6, 20 cores):

| backend | lane | n | Pruv | hand | ratio | allocs |
|---|---|---|---|---|---|---|
| rs/rust | dev | 10 000 | 196 150 | 203 956 | 0.962 | 2931/2931 |
| rs/rust | feat | 10 000 | 151 912 | 108 697 | 1.398 | 0/0 |
| rs/rust | guest | 10 000 | 449 366 | 523 711 | 0.858 | 5968/5968 |
| rs/rust | dev | 200 000 | 8 447 627 | 8 994 093 | 0.939 | 60145/60145 |
| rs/rust | feat | 200 000 | 7 433 511 | 6 316 302 | 1.177 | 0/0 |
| rs/rust | guest | 200 000 | 12 997 863 | 14 667 395 | 0.886 | 120091/120091 |
| rs/llvm | feat | 10 000 | 1 421 483 | 119 217 | 11.923 | 10000/0 |
| rs/llvm | feat | 200 000 | 30 501 808 | 7 137 747 | 4.273 | 200000/0 |

rs/llvm feat took one allocation per call (the `Vec<String>` crossing the entry boundary); guest/dev waited on LG-25.

LG-LLVM-3 run (2026-12-04, PC Linux lane, median of 9, rs/llvm):

| lane | n | Pruv | hand | ratio | allocs |
|---|---|---|---|---|---|
| dev | 10 000 | 198 759 | 199 021 | 0.999 | 2931/2931 |
| feat | 10 000 | 1 358 153 | 116 278 | 11.680 | 0/0 |
| guest | 10 000 | 445 606 | 508 689 | 0.876 | 5968/5968 |
| dev | 200 000 | 8 201 156 | 8 396 316 | 0.977 | 60145/60145 |
| feat | 200 000 | 28 385 748 | 5 657 859 | 5.017 | 0/0 |
| guest | 200 000 | 13 022 456 | 13 592 613 | 0.958 | 120091/120091 |

guest/dev run on rs/llvm since LG-25 and match hand. feat no longer allocates (LG-LLVM-2 zero-copy) but is still 5-12x
hand: open gap, carried in work/lgllvm3 NOTES (not investigated).

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | dev n=10000 | 0.667 (0.337-0.899) | at or under hand |
| rs/rust | feat n=10000 | 0.987 (0.588-1.122) | noise band (under median) |
| rs/rust | guest n=10000 | 0.876 (0.794-0.940) | at or under hand |
| rs/rust | dev n=200000 | 0.950 (0.823-0.983) | at or under hand |
| rs/rust | feat n=200000 | 1.010 (0.860-1.036) | noise band (over median) |
| rs/rust | guest n=200000 | 0.928 (0.742-1.108) | noise band (under median) |
| rs/llvm | dev n=10000 | 0.884 (0.827-1.007) | noise band (under median) |
| rs/llvm | feat n=10000 | 1.211 (0.478-1.583) | noise band (over median) |
| rs/llvm | guest n=10000 | 0.813 (0.668-0.878) | at or under hand |
| rs/llvm | dev n=200000 | 0.800 (0.643-0.946) | at or under hand |
| rs/llvm | feat n=200000 | 1.101 (0.990-1.342) | noise band (over median) |
| rs/llvm | guest n=200000 | 0.977 (0.866-1.702) | noise band (under median) |
