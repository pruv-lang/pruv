# LMAP-ACT — channel origins (Lair `src/remote/shared.ts`)

Lair commit `dc75b4738`, file `src/remote/shared.ts`. Re-ported in Rust shape (first port: LMAP-V).

| Piece | Lair lines | Here |
|---|---|---|
| `GUEST_FEATURE_SESSION_PROJECT` | 136 | local constant `"session-project"` in `has_session_project` |
| `hostKnowsSessionProject` | 278-280 | `host_knows_session_project` (hand: `features: Features`; Pruv: `state: FeatureState, names: Vec<String>`) |
| `channelOrigin` | 1153-1166 | `pub fn channel_origin(text: str) -> Option<String>` |
| `sshTunnelOrigin` | 1174-1182 | `fn ssh_tunnel_origin` (private; reached through `guest_channel_origin`) |
| `guestChannelOrigin` | 1188-1190 | `pub fn guest_channel_origin(text: str) -> Option<String>` |
| `developmentLoopbackOrigin` | 1196-1203 | `pub fn development_loopback_origin(text: str) -> Option<String>` |

Files: `hand/origins.rs` (hand Rust, written first), `root.pruv` (the port, same structure), `harness.rs` (cases + perf),
`judge.mjs` (Node judge on the Lair lines), `run.py` (runner), `pruv.json`.

## How to run

```
python3 bench/l3/origins/run.py                       # structure, cases, mutants, perf (Lair repo: LAIR_REPO or ~/Projects/lair)
python3 bench/l3/origins/run.py --only cases          # or structure / mutants / perf
python3 bench/l3/origins/run.py --lair-copy DIR       # DIR/src/remote/shared.ts = the file at dc75b4738 (lanes without the Lair repo)
```

On the PC Linux lanes: `bash work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/origins/run.py --lair-copy <copy>'`
(exit 90–93 = no lane, fall back to the Mac). `run.py` cuts the judged lines by line number, asserts each range by
sha256, writes them to `work/lair/shared.ts`, and writes `spec_shared.ts` (the KD-1 calls in ASCII form) next to it.

## Structure vs hand Rust

`run.py --only structure`: 0 differences over 22 functions and 2 types, in file order. Bytes are `u8`, positions and
ports `usize`, "no value" is `Option`, and the three-way port suffix is `enum PortTail { Bad, Bare, Port(usize) }`.

| Listed difference | Why |
|---|---|
| hand `Features<'a> { Null, Missing, List(&[String]) }` is Pruv `FeatureState { Null, Missing, Listed }` + a `names` param | LMAPPLAN199-G1 (an enum variant cannot carry `Vec<String>`), LMAPV-G1 (`Option<Vec<String>>` cannot be a type argument) |
| `lower_is` exists only in Pruv | contract-only helper (`eq_ci`'s `ensures` / invariant), not code |

## Contracts

- `lower`, `is_auth`, `is_space`… pin their exact byte sets. `trim_lo`/`trim_hi` pin first/last kept byte.
- `port_digits`: `Some` exactly when `a..b` is 1..5 digits, and the value is `<= 99999`.
- `host_ok` loop invariant `dots <= k - a && (dots == 0 || start >= a + 2)`.
- `origin_text` ensures `len(result) <= len(scheme) + (b - a) + 6`.
- `loop_host_end` pins `Some(p+9)` or `Some(p+5)` (v6 only), that `"localhost"` gives `p+9` and `"[::1]"` (v6) gives
  `p+5`, and the ASCII / not-space ending.
- `port_tail` (through `is_variant` / `variant_field`): an empty tail is `Bare`; `Bare` only for an empty tail or `/`;
  `Port(n)` only after a `:` and `n <= 99999`.
- `channel_origin`: negative pin `!(len >= 5 && text[0]=='h' && text[4]==':') || None` (an `http:` text is refused).
- `guest_channel_origin`, `ssh_tunnel_origin`: positive pin `text == "http://localhost"` → `Some` of length 16.
- `development_loopback_origin`: positive pin `text == "http://[::1]"` → `Some` of length 12.
- `host_knows_session_project`: `Null → true`, `Missing → false`, `true → Null || len(names) > 0`.

No contract is also true for an always-None result. Exception: `channel_origin` has only a negative pin, because a
positive one needs a per-label `host_ok` contract (LG-14). The judge holds the positive side (134 non-null O results).

## TS behaviour: intent / bug / accident

| Row | Kind | What | Pruv / hand |
|---|---|---|---|
| intent | — | https-only for `channelOrigin`, http loopback for ssh/dev, default ports dropped, lower-cased host, label rules | ported |
| KD-1 | accident | `text.trim()` strips Unicode white space (NBSP, U+2028, BOM…); `/\s/` and `[^\s]` are Unicode; `toLowerCase()` maps e.g. K (U+212A) to `k` | ASCII trim / `\s` / lower; spec judge (`spec_shared.ts`) decides these cells |
| KD-2 | accident (0 cells) | `/i` without `u` does not fold any non-ASCII letter to ASCII, so `localhoſt` etc. do not match | same as TS: 0 differing cells |
| KD-3 | accident | `Number(port)` drops leading zeros (`:0443` → 443, dropped as default) | ported as is (port digits parsed as a number) |

## Gaps

- LMAPPLAN199-G1, LMAPV-G1: the TS input `string[] | null | undefined` cannot be one Pruv value, so the state and the
  list are two params (table above).
- LG-14: no per-element pin for the features list (`Vec<String>` elements are not readable in a contract) and no
  per-label contracts, so `channel_origin` has no positive pin.

## Results (LMAP-ACT, seed 1, 3000 random cases)

- Cases: 3693 judged = 3582 generated + 111 fixed (non-null / true: O 134, G 173, D 56, K 121). rs/rust and rs/llvm 0
  unexplained differences; KD-1 judged by spec 49 (O 17, G 25, D 7). Output unchanged from the old shape.
- Mutants: 13/13 killed — detected by cases: feature_name (72), port_443 (32), dev_port0 (7); rejected by the verifier:
  knows_null, trim_end, auth_at, port_five, label_63, host_dot, ssh_v6, bare-as-bad, missing-true (ensures),
  digits-six (invariant_preserved).

## Perf smoke of this shape (Mac mini, main 0f9bd08f, 2026-12-11)

`run.py --only perf`, median of 9 alternating rounds. Smoke only, not a counted measurement.

| back end | cell | n | time (Pruv/hand) | allocs | peak heap B | max RSS KB |
|---|---|---|---|---|---|---|
| rs/rust | dev | 10000 | 0.887 | 2931/2931 | 22/22 | 6320/6400 |
| rs/rust | feat | 10000 | 0.885 | 0/0 | 0/0 | 6176/6304 |
| rs/rust | guest | 10000 | 0.910 | 5968/5968 | 37/37 | 6240/6416 |
| rs/rust | dev | 200000 | 0.864 | 60145/60145 | 22/22 | 95488/95456 |
| rs/rust | feat | 200000 | 0.922 | 0/0 | 0/0 | 97536/97408 |
| rs/rust | guest | 200000 | 0.890 | 120091/120091 | 37/37 | 95488/95488 |
| rs/llvm | dev | 10000 | 0.967 | 2931/2931 | 22/22 | 6208/6432 |
| rs/llvm | feat | 10000 | 1.335 | 1/0 | 3/0 | 6432/6416 |
| rs/llvm | guest | 10000 | 0.917 | 5968/5968 | 37/37 | 6160/6432 |
| rs/llvm | dev | 200000 | 0.988 | 60145/60145 | 22/22 | 95232/95520 |
| rs/llvm | feat | 200000 | 1.155 | 1/0 | 3/0 | 97520/97504 |
| rs/llvm | guest | 200000 | 0.853 | 120091/120091 | 37/37 | 95248/95488 |

rs/llvm `feat` is over hand in time (1.34x / 1.16x, GAPS LMAPACT-P1, P2) and has one 3-byte allocation per process, the String layout probe (LMAPACT-P3, P4). A few RSS cells are a page or so over (LMAPACT-P5..P8).
