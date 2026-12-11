# LMAP-AEA — preview browser navigation guard verdicts

Lair commit `fc7754176`.

| Lair piece | Pinned location | Port |
|---|---|---|
| `isFileUrl` | `src/desktop/browser/local-file.ts:7` | `is_file_url`, ASCII-insensitive prefix |
| `originAllowedIn` | `src/desktop/browser-origin-allow.ts:5-9` | `origin_allowed_in`, exact origin match |
| `originOf`, `createNavGuard` | `src/desktop/browser/nav-guard.ts:34-138` | Host origin parsing and pure decisions |
| `localFilePasses` | `nav-guard.ts:41` | `local_file_passes` |
| `callOrigins`, `webAutoApproved`, `callAllows`, `originAllowed` | `nav-guard.ts:44-50` | `web_auto_approved`, `call_allows`, `origin_allowed` |
| `humanControl`, `restricted`, `agentUses`, `agentBusy` | `nav-guard.ts:56-61` | `human_control`, `restricted`, `agent_uses`, `agent_busy` |
| `findBlocked`, `humanDownloads`, `markOf` | `nav-guard.ts:63-83` | `find_blocked`, `human_downloads`, `mark_of` |
| `navigationPasses`, `framePasses`, `navigationAllowed` | `nav-guard.ts:89-110` | `navigation_passes`, `frame_passes`, `navigation_allowed`, `keep_end` |
| `recordBlocked`, `blockedKeyOf` | `nav-guard.ts:120-135` | `blocked_view` computes the view choice |

Not ported: URL parsing, the four host callbacks, the weak maps for block sequence and keys, and state writes such as
the blocked URL log and view record. The judge stubs `redactAgentUrl` as the identity. Redaction has its own benchmark
family, so `keep_end` operates on the raw URL here.

## Entries

- A `GuardTab` holds the tab's takeover, human, owner, shared, run and user-turn flags. `Mark` carries `Who` and an
  optional `SidSource`. The harness looks up the chosen session's live attempt and supplies that flag.
- The host parses URLs once and passes the origin as `Option<String>`. An opaque origin is the string `null`; a parse
  failure is absent. The origin lists contain exact strings, and the call checks its project and attempt lists separately.
- Tab and call auto approval are independent flags. Each is true only when the corresponding setting is explicitly true,
  and each applies only if the host identifies the URL as a web URL. The host also supplies the local URL, inside-file
  and live-attempt answers.
- `navigation_allowed` takes an optional `LastBlock` and the current time. `Verdict` distinguishes refused, passed,
  blocked and counted. Blocked and counted moves update the last block. A counted move increments the counter and, if
  the tab has a run, appends the prefix ending at the byte position returned by `keep_end`.
- `blocked_view` takes a `MoveKind` and returns a `BlockedView` for a web move, a web move with an allow action, a file
  outside the folder or a file popup.

Contracts pin the tab predicates, mark and view variants, false for a missing parse or empty origin set, and positive
and negative conditions for navigation and frame decisions. A blocked repeat must have a previous block no more than
500 milliseconds old. The comparison shifts the bounded current time by 500 so the proof needs no bound on the previous
timestamp. `keep_end` proves its result is in range and at a UTF-8 boundary. It returns the full byte length for inputs
of at most 100 bytes and otherwise returns at least 100 bytes.

## Intent / bug / accident

| Row | Lair behavior | Judge adjustment | Kind |
|---|---|---|---|
| KD-1 | Nullish SID selection keeps a present but empty owner ID ahead of a shared ID in three decisions. | Treat the empty ID as absent so the shared ID can supply the mark and live-attempt answer. | Intent |
| KD-2 | Clipping the blocked URL log at 200 UTF-16 units can leave half a surrogate pair. | Omit the whole character at the split, matching the port's UTF-8 byte boundary. | Accident |

The raw judge uses `guard.ts`. The runner creates `spec_1.ts` with KD-1 and `spec.ts` with both adjustments. Both
ports compare against `spec.ts`, and the runner reports each adjustment's effect separately.

## How to run

```sh
python3 bench/l3/navguard/run.py
python3 bench/l3/navguard/run.py --only cases
python3 bench/l3/navguard/run.py --only mutants
python3 bench/l3/navguard/run.py --only structure
python3 bench/l3/navguard/run.py --only perf --rounds 9
```

The runner loads the pin from the Lair checkout or from `--lair-copy DIR`, with the three original paths under `DIR`.
It checks each source range by line number and full SHA-256. It counts the regex edits that expose the extra judge
entries and apply KD-1 and KD-2. The judge mocks the current time and uses Node's URL parser for the host inputs.

The perf smoke alternates hand and Pruv within each pair of rounds. It records median time, allocation count, peak
heap above the fixture baseline and matching checksums for both back ends. Results are written to `work/smoke.json`.

## Results (2026-12-11)

The default set contains 7,759 cases, including 70 fixed re-pin cases. They cover exact origin matches, former wildcard
inputs, empty lists, independent tab and call auto approval, and web and non-web inputs. Structure compares all
19 functions and 8 types. The mutant suite drops the wildcard-specific variant, rewrites the former scheme variant
as an exact-origin error, and adds the two auto-approval variants.

On PC Linux, hand Rust and both Pruv back ends matched all 7,759 specification results, with 461 KD-1 and
26 KD-2 differences from the original Lair slices. Structure reported zero differences. All 15 mutants were
detected (4 by output, 11 by proof). The nine-round smoke on PC Linux (one-minute load 0.30–0.36) measured
the following ratios. All cells recorded zero allocations and zero additional peak heap for both versions.

| back end | cell | time ratio (Pruv / hand) |
|---|---|---:|
| rs/rust | nav n=1000 | 0.9524x |
| rs/rust | nav n=100000 | 0.9315x |
| rs/rust | oai n=10000 | 0.9558x |
| rs/llvm | nav n=1000 | 1.0728x |
| rs/llvm | nav n=100000 | 0.9983x |
| rs/llvm | oai n=10000 | 1.1928x |

## Historical perf at the previous pin (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 34.6-43.3 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. This measurement used the previous port shape.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | nav n=1000 | 1.038 (0.975-1.070) | noise band (over median) |
| rs/rust | nav n=100000 | 1.267 (0.916-1.845) | noise band (over median) |
| rs/rust | oai n=10000 | 1.074 (0.903-1.228) | noise band (over median) |
| rs/llvm | nav n=1000 | 1.285 (1.123-1.474) | over hand in every run |
| rs/llvm | nav n=100000 | 1.113 (0.454-1.460) | noise band (over median) |
| rs/llvm | oai n=10000 | 1.041 (0.887-1.394) | noise band (over median) |

## Historical perf at the previous pin (PC Linux, REMEAS-9, K=5)

Measured 2026-12-06 on main e764f539, perf mode of run.py with 15 rounds; WSL 1-min load 4.5-5.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. This measurement used the previous port shape.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | nav n=1000 | 1.044 (1.010-1.072) | over hand in every run |
| rs/rust | nav n=100000 | 1.021 (1.014-1.038) | over hand in every run |
| rs/rust | oai n=10000 | 0.956 (0.909-0.963) | at or under hand |
| rs/llvm | nav n=1000 | 1.172 (1.138-1.223) | over hand in every run |
| rs/llvm | nav n=100000 | 1.131 (1.102-1.139) | over hand in every run |
| rs/llvm | oai n=10000 | 1.178 (1.157-1.197) | over hand in every run |
