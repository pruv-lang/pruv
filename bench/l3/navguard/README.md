# LMAP-DX — preview browser navigation guard verdicts (Lair `nav-guard.ts`)

Lair commit `b64726c5`.

| Piece | Lair file:line | Here |
|---|---|---|
| `ALL_SITES_ORIGIN` | `src/shared/browser-origins.ts:60` | `fn is_all_sites(o: str) -> bool` (one-byte `'*'` compare; constant as fn) |
| `isFileUrl` | `src/desktop/browser/local-file.ts:7` | `pub fn is_file_url(url: str) -> bool` (5-byte ASCII case-insensitive prefix) |
| `originAllowedIn` | `src/desktop/browser-origin-allow.ts:8` | `pub fn origin_allowed_in(origins, origin, scheme) -> bool` |
| `localFilePasses` | `src/desktop/browser/nav-guard.ts:40` | `fn local_file_passes(url, file_inside) -> bool` |
| `callAllows` (over `callOrigins`) | `nav-guard.ts:47-48` | `pub fn call_allows(project, attempt, is_local, origin, scheme) -> bool` (two walks, no union set) |
| `originAllowed` | `nav-guard.ts:50` | `pub fn origin_allowed(tab_origins, is_local, origin, scheme) -> bool` |
| `humanControl` / `restricted` / `agentUses` / `agentBusy` | `nav-guard.ts:57-62` | `pub fn human_control` / `restricted` / `agent_uses` / `agent_busy(tab) -> bool` |
| `findBlocked` | `nav-guard.ts:64` | `pub fn find_blocked(tab, sid_live) -> bool` + `fn sid_source` |
| `humanDownloads` | `nav-guard.ts:72` | `pub fn human_downloads(tab, shared_live) -> bool` |
| `markOf` | `nav-guard.ts:80` | `pub fn mark_of(tab) -> i64` |
| `navigationPasses` / `framePasses` | `nav-guard.ts:90`, `:95` | `pub fn navigation_passes` / `frame_passes(...) -> bool` |
| `navigationAllowed` | `nav-guard.ts:100` | `pub fn navigation_allowed(...) -> i64` (packed verdict) + `pub fn keep_end(url) -> i64` |
| `recordBlocked` (view decision only) | `nav-guard.ts:121` | `pub fn blocked_view(is_file, kind, file_inside, sid_live) -> i64` |

Not ported: `originOf` and every `new URL` parse (the host parses once and passes `origin` text + `scheme` code), the
`blockedSeq` / `blockedKeys` WeakMaps, the `tab.info.blocked` record write, `blockedKeyOf`, and the four `deps`
callbacks (`isWebUrl`, `isLocalUrl`, `fileInside`, `hasLiveAttempt`: the host passes their answers as flags).

Files: `hand/navguard.rs` (hand Rust, written first), `root.pruv` (the port, same fns in the same order), `harness.rs`
(cases + perf), `judge.mjs` (Node judge on the exact Lair lines), `run.py` (runner), `pruv.json`.

## Entries

- `tab`: one bit set the host fills per tab: 1 `info.takeover !== undefined`, 2 `Boolean(human)`, 4
  `Boolean(info.ownerSessionId)`, 8 `Boolean(info.sharedSessionId)`, 16 `run !== null`, 32 `userTurn`.
- `scheme`: the host's `new URL(url)`: -1 it threw, 1 `http:`, 2 `https:`, 0 other; `origin` its `.origin` (`''` when
  it threw; `'null'` for opaque origins, compared as text like the TS `Set.has`).
- `tab_origins`: `tab.guard?.origins` as a borrowed list (empty without a guard); `project` / `attempt`: the call's
  `projectOrigins` / `attemptOrigins`.
- Flags (0 / 1): `is_web` = `isWebUrl(url)`, `is_local` = `isLocalUrl(url)`, `file_inside` = `fileInside(url, folder)`,
  `sid_live` = `hasLiveAttempt(sid)` for the sid source of `mark_of(tab) / 2` (1 owner, 2 shared; unused at 0),
  `shared_live` = `hasLiveAttempt(sharedSessionId)`. The fns read a flag only where the TS calls the callback.
- `mark_of` = who (0 user, 1 agent) + 2 * sid source (0 none, 1 owner, 2 shared).
- `navigation_allowed` = `code + 4 * cut`: 0 refused (no record), 1 pass, 2 blocked (host sets `lastBlock = { url, at:
  now }`), 3 blocked and counted (host also sets `lastBlock`, bumps `blocked` and, when the tab has a run, pushes
  `url[..cut]`; `cut` is a byte end at a char boundary). `has_last`, `last_url`, `last_at` are `tab.lastBlock`; `now` is
  `Date.now()`, both within ±2^53.
- `blocked_view`: 0 web, 1 web with `canAllow`, 2 file outside, 3 file popup; `is_file` = `is_file_url(url)`, `kind`
  0 navigate / 1 redirect / 2 popup (`kind_popup()`), `sid_live` = the host's `sid && hasLiveAttempt(sid)`.

Contracts pin: every tab-bit verdict as its exact bit formula (`restricted`, `agent_uses`, `find_blocked`, `mark_of`
range, parity and sid source, `blocked_view` for every input); `origin_allowed_in` false for a thrown parse or an empty
list; `is_file_url` its exact byte property; the passes true for a file inside / unrestricted web / local and false for
non-web non-file; `navigation_allowed` 0 / 1 / blocked by condition, code 2 only inside the 500 ms repeat window, and
`cut == len` for a counted URL of at most 100 bytes; `keep_end` in `[0, len]`, `len` for at most 100 bytes, else at
least 100. An always-false / always-zero result fails these.

## Intent / bug / accident

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | `ownerSessionId ?? sharedSessionId` keeps an empty owner id `''` as the sid (`findBlocked`, `markOf`, `recordBlocked`): then `!sid` holds, no mark sid, no `canAllow`, though the shared session may be live | truthiness (`\|\|`): an empty owner id falls through to the shared one (session ids are never empty); spec judge edits the three `??` to `\|\|` | intent |
| KD-2 | `url.slice(0, 200)` counts UTF-16 units: an astral char straddling unit 200 leaves a lone high surrogate in `blockedUrls` | `keep_end` counts units from UTF-8 lead bytes and cuts before the straddling char (199 units); spec judge `cut200` | accident |

`spec_1.ts` is the Lair copy with KD-1, `spec.ts` with KD-1 and KD-2; run.py counts `ts != spec_1` (KD-1) and
`spec_1 != spec` (KD-2) and compares both lanes against `spec`.

## How to run

```
python3 bench/l3/navguard/run.py                    # cases, mutants, structure, perf (needs /Users/spica4345/Projects/lair at b64726c5)
python3 bench/l3/navguard/run.py --only cases       # or mutants / structure / perf
python3 bench/l3/navguard/run.py --lair-copy DIR    # DIR/src/... holding the four source files as they are at b64726c5
```

On the PC Linux lane: copy the four files into an untracked folder of the worktree, then `bash work/gate/linuxrun.sh -C
<worktree> -- 'python3 bench/l3/navguard/run.py --only cases --lair-copy <folder>'` (exit 90–93 = no lane, run on the
Mac). The compiler is `PRUVC_RS` or the worktree `pruvc-rs/target/release/pruvc`. `run.py` asserts each TS block
(LMAP-O form) occurs exactly once, writes `work/lair/guard.ts` (with `navigationPasses` and `restricted` added to the
returned object), `spec_1.ts`, `spec.ts`, runs `judge.mjs` (which also gives the host parse: origin and scheme from
Node's `new URL`) and compares every case on rs/rust and rs/llvm. `Date.now` is mocked with the case's `now`.

## Results (2026-12-05)

- Cases: 7,689 (1,090 `O`, 6,599 `G` incl. 522 edge cases: all 64 tab bit sets x the three flags, the 500 ms window),
  0 unexplained differences on rs/rust and rs/llvm, on the Mac and on the PC Linux lane; KD-1 461 G, KD-2 29 G. Verdict
  codes (spec): 0 1,693, 1 4,009, 2 317, 3 580.
- Mutants: 14, all killed (4 by cases: `all_sites_any_scheme`, `walk_skips_last`, `window_ge`, `cut_astral`; 10
  rejected by the verifier).
- Structure vs hand: 0 (27 fns in the same order; per fn the same loops, no allocations on either side).

Perf, smoke, loaded (Mac 1-min load 4; 9 rounds, median ns; ratio Pruv / hand; allocs 0 / 0 in every cell):

| Cell | rs/rust ratio | rs/llvm ratio |
|---|---|---|
| `navigation_allowed` M 1,000 calls, 64-origin list | 1.070 | 1.067 |
| `navigation_allowed` L 100,000 calls, 64-origin list | 0.965 | 1.023 |
| `origin_allowed_in` L 10,000 origins (64 calls) | 1.087 | 0.993 |

Every cell under 1.5x: smoke only, counted in REMEAS-n.

## Perf (PC Linux, REMEAS-5, K=5) — superseded by REMEAS-9 below

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 34.6-43.3 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | nav n=1000 | 1.038 (0.975-1.070) | noise band (over median) |
| rs/rust | nav n=100000 | 1.267 (0.916-1.845) | noise band (over median) |
| rs/rust | oai n=10000 | 1.074 (0.903-1.228) | noise band (over median) |
| rs/llvm | nav n=1000 | 1.285 (1.123-1.474) | over hand in every run |
| rs/llvm | nav n=100000 | 1.113 (0.454-1.460) | noise band (over median) |
| rs/llvm | oai n=10000 | 1.041 (0.887-1.394) | noise band (over median) |

## Perf (PC Linux, REMEAS-9, K=5)

Measured 2026-12-06 on main e764f539, perf mode of run.py with 15 rounds; WSL 1-min load 4.5-5.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | nav n=1000 | 1.044 (1.010-1.072) | over hand in every run |
| rs/rust | nav n=100000 | 1.021 (1.014-1.038) | over hand in every run |
| rs/rust | oai n=10000 | 0.956 (0.909-0.963) | at or under hand |
| rs/llvm | nav n=1000 | 1.172 (1.138-1.223) | over hand in every run |
| rs/llvm | nav n=100000 | 1.131 (1.102-1.139) | over hand in every run |
| rs/llvm | oai n=10000 | 1.178 (1.157-1.197) | over hand in every run |
