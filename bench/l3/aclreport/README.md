# aclreport

Compares the pure decisions of the Lair command door (`src/desktop/lair-command-door.ts`, Lair `417befa1`) between hand-written Rust and Pruv.

## Design

- LF/CRLF lines and single-space fields are read as UTF-8 byte ranges, avoiding intermediate array allocations.
- `parseInt` reads a sign and a digit prefix; a failure sentinel and a low-32-bit AND are used.
- JS value kinds and link-parser verdicts are supplied by the host; exceptions and verdict strings arrive as codes.
- The host reads and assembles the session row object (passing `updatedAt` or converting numbers to strings). The pure core checks the id, cleans the five display fields, then truncates by UTF-16 unit count.
- The host builds paths and passes UTF-8 byte lengths. PowerShell, file/directory checks, exceptions and the socket server stay in the host.

## Source and entry points

Line numbers refer to the pinned copy whose content matches `git show 417befa1:<path>`. The Node judge checks the SHA-256 of each selected line, strips types and injects host stubs.

| `src/desktop/lair-command-door.ts` | Entry | Value compared per batch |
| --- | --- | --- |
| 155-170 SID/mask, 174 reason table, 221-250 `judgeAclReport` | `judge_acl` | 0 ok, 1 permission check failed, 2 undetermined, 3 re-analysis point. Order: re-analysis point, missing required row, owner evaluation, permission check failed, undetermined |
| 269-273 `optionalText` | `optional_text` | Kind 0 nullish, 1 string, 2 other. Result 0 omit, 1 use as is, 2 reject request. UTF-16 unit count and cap are non-negative |
| 275-284 `sessionIdOf`, regex at `src/shared/cli-door.ts:29` | `session_id_plain_ok`, `session_id_ok` | ASCII character acceptance, or the host's open-session verdict for `lair://`. The session id is the one fixed by the host |
| 266, 286-293 `asRecord` and `lineOf` | `line_id_ok`, `line_clean` | The id passes if it is a non-empty string. The same cleaner applies to the five display fields. Non-string display fields are mapped to empty by the host |
| 34 limits 103/107, 111-119 `chooseSocketPath` | `socket_choice` | 0 inner, 1 outer, 2 too long. The inner candidate wins when both fit |

The regexes at `src/logic/lair-link.ts:39,42-44` and the `stripUnsafeText` body are identical in `657ef63e` (used by textguards) and `417befa1`. Both implementations copy `unsafe_at` and `strip_unsafe_text` from [textguards](../textguards/README.md) unchanged. `parseLairLink` runs in the host.

## Known gaps and proof scope

| Row | Scope |
| --- | --- |
| KD-trim | ACL line ends and permission prefixes handle six ASCII whitespace kinds. The original's Unicode whitespace behaviour is checked in Node with an NBSP case. |
| KD-parse-int | Permission digit prefixes are compared up to absolute value `2^53-1`. Larger values are classified as parse failures; the original's JS rounding is checked separately in Node. The low-32-bit AND after applying the sign matches JS. |
| KD-UTF16 | Display fields keep whole code points up to 500 UTF-16 units. A supplementary character after unit 499 and unpaired surrogates are excluded from the UTF-8 core comparison and checked in Node against the original. |
| LMAPHS-G1 / LMAPKO-G1 | ACL separator and token comparison use byte loops. New scan positions are `usize`; the `string_truncate` bound argument in Pruv is converted to `i64`. The textguards position types are carried over unchanged. |
| LMAPKF-C1 | The ACL contract pins code ranges and empty-input verdicts. The full ladder and success, the exact display-field content and 500-unit boundary, and the non-empty output of the copied cleaner are checked by the Node differential test. Optional-text, socket and line-id contracts pin per-code conditions; the session contract pins empty input and a single ASCII success. |
| LMAPIW-P1 / LMAPJU-G1 | The reason table is a host mapping of verdict codes. The host keeps the raw session strings and display fields return owned strings. |
| LMAPJE-P1 / LMAPKR-P1 | The socket smoke is in nanoseconds, so 2M iterations run inside one timer. Performance numbers are owed to a separate REMEAS re-measurement. |

## Run

From the repository root. Needs Python 3, Node with `stripTypeScriptTypes`, Rust, Clang and a built `pruvc-rs`; locations can be given via `PRUVC_RS`, `PRUV_CLANG` and `PATH`.

```sh
python3 bench/l3/aclreport/run.py --lair-copy bench/l3/aclreport/.lair-copy --perf --rounds 6
```

Defaults are seed 2026 and 2,000 random cases; override with `--seed` and `--random`. Text fields are sent as UTF-8 hex with an empty-value token `-`. Both verified backends and the hand Rust are compared against the same expectations. `--no-verify` is only for the Rust-backend mutant builds that check whether runtime cases catch mutations. Smoke uses 4,096 ACE rows and socket length boundaries, alternating run order per round.

## Results (PC Linux, seed 2026)

- Cases: 16,412 per implementation (acl 2,156; optional 2,050; session 4,028; plain 2,020; line id 2,070; line 2,070; socket 2,018); 0 mismatches for hand and Pruv on rs/rust and rs/llvm.
- Mutants: 6/6 killed (ladder-order, parse-int-sign, int32-wrap, extra-field, line-cap, socket-limit).
- Smoke (Pruv/hand): rs/rust judge_acl L 0.72x, socket_choice tiny 0.96x; rs/llvm judge_acl L 0.78x, socket_choice tiny 1.00x. No cell reaches 1.5x. The only cells near 1.0x are socket_choice tiny (0.96-1.00x); smoke only, owed to REMEAS-n.
