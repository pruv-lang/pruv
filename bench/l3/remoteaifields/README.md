# Remote AI fields

Pure decisions from Lair's `src/desktop/remote-ai-actions.ts` at commit `15d7f777`, implemented in hand Rust and Pruv.

| Lair lines | Port |
| --- | --- |
| 18–27, 81 | `name_chars`, `os_chars`, `version_chars`, `detail_chars`, `check_rows`, `device_id_max` |
| 51–55 | `listen_state` |
| 58–60 | `live_devices`, `open_invites` |
| 80–83 | `device_id_code` |
| 86–90 | `name_code`, `name_trimmed` |
| 99–102 | `needs_human` |
| 105–109 | `device_live_code` |
| 116–127 | `settle_code` |

The host owns RemoteStatus and DeviceView records, statusFields/checkFields/deviceRow object building, openQuietly, host.handle, remoteAiAction dispatch, WireError text and clipChars. Device lookup and status refresh supply facts to the pure decisions.

## Running

Requires Node.js 22.13+, Python 3, Rust, Clang and Z3.

```sh
python3 bench/l3/remoteaifields/run.py --lair-copy DIR --seed 1 --random 600 --bench 3
```

DIR contains the pinned Lair source at its original relative path. Without `--lair-copy`, the runner reads the commit from `LAIR_REPO` or `~/Projects/lair`. The judge asserts source pins line by line and evaluates the copied TypeScript without loading the original module. The runner compares both lanes on the Rust and LLVM back ends. LLVM links through `tests/llvm_lto.host_objects`. Use `--backend rust|llvm`, `--no-mutants`, or `--only MUTANT` to narrow the run. Benchmark output reports time and max RSS for each smoke cell.

## Known differences

| ID | Scope |
| --- | --- |
| KD-1 | JavaScript can hold isolated UTF-16 surrogates. The ports accept valid UTF-8 and the judge excludes isolated surrogates. Astral characters in valid UTF-8 count as two UTF-16 units. |
| KD-2 | The host supplies text flags and 0/1 row facts and maps numeric results to UI fields or WireErrors. The judged flag slices and trim-result inputs are bounded to 4096 rows or UTF-8 bytes respectively. |

## Step 0

- `unknown` reads (`typeof value !== "string"`) -> per-field params with is_text flags, str params ("" when not text).
- Limit constants (NAME_CHARS 80, OS_CHARS 80, VERSION_CHARS 40, DETAIL_CHARS 160, CHECK_ROWS 8, device id max 200) -> constant fns `name_chars()` etc. (compare their entries directly in loops).
- `listenFields` -> `listen_state(door_on: bool, ts_enabled: bool, ts_listening_null: bool, cf_enabled: bool, cf_listening_null: bool) -> i64`: 0 = no listen field (door not on), 1 = ok, 2 + (ts failed ? 1 : 0) + (cf failed ? 2 : 0) = failed with the failed set in two bits (3, 4, 5). failed tunnel = enabled && listening NOT null (name the param so the polarity is unambiguous: `ts_listening_set`, or keep `_null` and invert; the judge checks).
- `.filter(!revokedAt).length` / `.filter(state==='open').length` -> per-row flags: `live_devices(revoked: [i64]) -> i64` and `open_invites(open: [i64]) -> i64` (borrowed read slices of 0/1 flags; counted in a byte-free i64-free loop with usize index).
- `deviceIdOf` -> `device_id_code(is_text: bool, value: str) -> i64` 0 ok, 1 invalid (not text, empty, or UTF-16 length > 200; units counted from UTF-8 once: 1 per char below U+10000, 2 per 4-byte char; the length test uses units, so a 4-byte-char id differs from a byte-length test).
- `nameOf` -> `name_code(is_text: bool, value: str) -> i64` (0 ok, 1 invalid: not text / empty after trim / > 80 UTF-16 units of the TRIMMED text) plus `name_trimmed(value: str) -> String` (the trimmed name, separate entry). JS `trim()` strips WhiteSpace + LineTerminator: U+0009-000D, U+0020, U+00A0, U+1680, U+2000-U+200A, U+2028, U+2029, U+202F, U+205F, U+3000, U+FEFF. This set is finite: implement it exactly by decoding UTF-8 at both ends (no Unicode-category tables needed). If Pruv cannot express it, fall back to an ASCII + that set partial and put the difference in a KD row with the judge cases that show it.
- `tailscaleServeFields` needsHuman -> `needs_human(phase: str, approval_opened: bool, not_owned_off: bool) -> i64` (0/1): the 7-name set ('needs-approval','needs-login','needs-machine-auth','stopped','missing','denied','conflict') compared directly with string_eq (no Vec<String> table).
- `liveDevice` -> `device_live_code(found: bool, revoked: bool) -> i64` (0 live, 1 gone: the host maps to the WireError).
- `settle` try/catch -> `settle_code(run_failed: bool, before: bool, reflected_after: bool) -> i64`: 0 = fields (run ok), 1 = rethrow (failed and before already true, or failed and not reflected after the status refresh), 2 = partial (failed, before false, reflected after).
- Promise/host.handle/status refresh -> host; entries are pure on already-read facts.

## Smoke cells and gaps

Hand byte walks use `u8` bytes and `usize` indexes and never widen bytes to `i64` (LMAPHE-S1).

- `name_code-M` exercises emoji on either side of the 80-unit cut.
- `needs_human-tiny` exercises phase and boolean flags (LMAPJE-P1 / LMAPIW-P1).
- `listen_state-tiny` exercises the door gate and both tunnel flags.

Potential off-gate rows and gaps are LMAPIW-P1, LMAPJE-P1, LMAPKR-P1 and LMAPLG-P1 for tiny flag-argument entries, LMAPCF-G1 for Unicode whitespace (the finite JavaScript set), and LMAPKO-G1 and LMAPKV-S1.
