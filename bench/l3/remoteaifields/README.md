# Remote AI fields

Pure decisions from Lair's `src/desktop/remote-ai-actions.ts` at commit `dc75b4738`, implemented in hand Rust and Pruv.

| Lair lines | Port |
| --- | --- |
| `src/desktop/remote-ai-actions.ts` 18–26, 81 | `name_chars`, `os_chars`, `version_chars`, `detail_chars`, `check_rows`, `device_id_max` |
| 51–55 | `listen_state(door_on, tailscale: Tunnel, cloudflare: Tunnel) -> Option<Listen>` |
| 58–60 | `revocable(devices, invites) -> Revocable` |
| 80–83 | `device_id_of -> Result<(), RemoteError>` |
| 86–90 | `name_of -> Result<String, RemoteError>` (the trimmed name) |
| 99–102 | `needs_human(phase: ServePhase, ..) -> bool` |
| 105–109 | `live_device(Option<Device>) -> Result<(), RemoteError>` |
| 116–127 | `settle -> Settle` |
| `src/remote/shared.ts` 328, 979 | the member order of `InviteState` and `ServePhase` |

The runner asserts these 9 ranges (51 lines) by line number and sha256 before the judge runs; no Lair line is copied into this folder.

The host owns RemoteStatus and DeviceView records, statusFields/checkFields/deviceRow object building, openQuietly, host.handle, remoteAiAction dispatch, WireError text and clipChars. Device lookup and status refresh supply facts to the pure decisions.

## Running

Requires Node.js 22.13+, Python 3, Rust, Clang and Z3.

```sh
python3 bench/l3/remoteaifields/run.py --lair-copy DIR --seed 1 --random 600 --bench 5
```

DIR contains the pinned Lair sources at their original relative paths. Without `--lair-copy`, the runner reads the commit from `LAIR_REPO` or `~/Projects/lair`. The judge evaluates the cut TypeScript lines without loading the original module. The runner checks the structure against the hand Rust, then compares both lanes on the Rust and LLVM back ends. LLVM links through `llvm_lto.bench_link_args`. Use `--backend rust|llvm`, `--no-mutants`, `--only structure`, or `--only MUTANT` to narrow the run. Benchmark output reports time, allocations per call, peak heap and max RSS for each smoke cell.

## Shape

- `Tunnel { enabled, listening }`: `listening` is `status.listening[t] !== null`.
- `Option<Listen>`: `None` when the door is not on; `Listen::Failed(tailscale, cloudflare)` names the failed tunnels.
- `invites ?? []` stays host-side (absent is an empty list).
- `unknown` values arrive as `is_text: bool` plus `str` (`Option<str>` is refused, LMAPAAE-G1).
- `live_device` takes the result of the host's `find`.

## Known differences

| ID | Scope |
| --- | --- |
| KD-1 | JavaScript can hold isolated UTF-16 surrogates. The ports accept valid UTF-8 and the judge excludes isolated surrogates. Astral characters in valid UTF-8 count as two UTF-16 units. |
| KD-2 | `name_of` requires at most 4096 UTF-8 bytes of input. |
| KD-3 | The phase is the closed `TailscaleServePhase` union (`src/remote/shared.ts` 979); parsing other text is host-side. The judge drops generated phase text outside the union. |

## Results

### 2026-12-11 (LMAP-ABN, main 95b190b3 + this re-port)

- Cases: 2699 per lane (2515 generated, 184 fixed), 0 differences on hand, rs/rust and rs/llvm. Before the re-port the folder ran 4064 cases: the two flag-slice entries are one `revocable` case, `name_trimmed` is part of `name_of`, and 229 generated phase cases fall outside the union (KD-3).
- Mutants: 16/16 killed on both back ends (2 by the verifier, 14 by cases).
- Structure against the hand Rust: 0 differences over 16 fns and 9 types. `Listen::Failed` names its payload in Pruv only (the hand variant is the tuple the binding generates).
- Perf smoke, PC Linux, 5 alternating rounds, Pruv / hand; allocations, peak heap and max RSS are equal in every cell:

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| `name_of-M` | 0.786x | 0.852x |
| `needs_human-tiny` | 1.060x (best-of 0.999x) | 0.901x |
| `listen_state-tiny` | 0.990x | 1.255x |
| `revocable-L` | 0.992x | 1.003x |

Cells over 1.0x are GAPS rows LMAPABN-P1..P3. Language gaps that shape the code: LMAPAAE-G1 (`Option<str>`). Hand byte walks use `u8` bytes and `usize` indexes (LMAPHE-S1); the finite JavaScript whitespace set is LMAPCF-G1.
