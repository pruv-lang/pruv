# bench/l3/serveargs — LMAP-W: serve arguments and remote hosts

Lair source: `/Users/spica4345/Projects/lair` at commit **657ef63e**, files `src/remote/route-guide.ts` (l36–l50),
`src/backend/git-settings.ts` (`remoteHost`, l140) and `src/backend/files.ts` (`percentDecodedPath`, l356), read with
`git show 657ef63e:<file>`. Hand Rust first (`hand/serveargs.rs`), then the Pruv port (`root.pruv`) with the same
structure. Node runs the exact Lair lines as the output judge only (`judge.mjs`; run.py asserts each judged source
block once in its file, so none of the three files' imports is loaded).

## Pieces

| Lair (657ef63e) | Ported | Backends |
|---|---|---|
| `DEFAULT_TAILSCALE_SERVE_PORT` | `pub fn default_tailscale_serve_port() -> i64` (443) | rs/rust + rs/llvm |
| `isValidServePort(value: unknown)` | `pub fn is_valid_serve_port(value: i64) -> bool` | rs/rust + rs/llvm |
| `tailscaleServeArgs`, `tailscaleServeOffArgs` | `pub fn … -> Vec<String>` (LG-27 entries), both params explicit | rs/rust; rs/llvm waits (LG-27, LG-25) |
| `tailscaleServeCommand`, `tailscaleServeOffCommand` | `pub fn … -> String`: `tailscale` + the args, one space each | rs/rust; rs/llvm waits (LG-25, cut with the args) |
| `remoteHost` | `pub fn remote_host(raw: str) -> Option<String>`, both regexes as byte loops | rs/rust + rs/llvm |
| `percentDecodedPath` | `pub fn percent_decoded_path(src: str) -> Option<String>`, `decodeURIComponent` as a byte loop | rs/rust + rs/llvm |

The default param `servePort = 443`: the entries take both params; the judge's default cases call the TS without
`servePort` and the port with `default_tailscale_serve_port()`. Ports are i64 with `requires |port| <= 2^53 - 1` in
the four ARGS entries (the integers a JS number prints exactly). Strings are UTF-8 read as bytes; `remoteHost` cuts only
at ASCII bytes (proved as UTF-8 boundaries), and the one UTF-16 count it needs (`scp.length > 1`) is `utf16_len`.

## Structure (hand Rust → Pruv)

| hand/serveargs.rs | root.pruv | note |
|---|---|---|
| `is_valid_serve_port`, `default_tailscale_serve_port` | same | |
| `is_space`, `is_alpha`, `is_scheme_byte`, `Span` | same | |
| `user_end`, `url_host_end`, `url_host` | same | the `scheme://[user@](host)` regex |
| `scp_host_end`, `scp_host`, `utf16_len`, `remote_host` | same, same loops | lower-case copy pushes runs, each `A-Z` +32 |
| `hex_val`, `escape_at`, `has_escape`, `seq_len`, `decode_at`, `percent_decoded_path` | same | |
| `https_flag`, `local_target`, `tailscale_serve_args`, `tailscale_serve_off_args`, `push_word`, `command_of`, `tailscale_serve_command`, `tailscale_serve_off_command` | same order, after the ARGS line | run.py cuts the file at that line for rs/llvm |
| `at`, `len` | (builtins `t[k]`, `len(t)`) | hand shims for the Pruv builtins, not structure |

Fn list and order match one for one apart from the two hand shims (`diff` of the `fn` names). `push_word` keeps a
`len(s) + 4 + len(w) > 2^40` guard in both (a `Vec<String>` element has no proved length; never taken).

Contracts that pin values: `is_valid_serve_port` (exactly `1..=65535`), `default_tailscale_serve_port` (443), the byte
classes (`is_space`, `is_alpha` exact), `user_end` (−1 or after an `@` at least `min` bytes on), `url_host` (a host
starts ≥ 4 bytes in, i.e. after `x://`), `scp_host_end` (ends at a `:`), `utf16_len` (one ASCII byte counts 1),
`hex_val` (−1..15), `escape_at` (−1 or a `%` at k with 3 bytes), `seq_len` (the exact lead-byte ranges 194–223,
224–239, 240–244), `decode_at` (per width: the scalar range 0x80–0x7FF / 0x800–0xFFFF minus surrogates /
0x10000–0x10FFFF), `has_escape` / `percent_decoded_path` / `remote_host` (a result needs ≥ 3 / ≥ 2 source bytes and is
no longer than the source), `https_flag` (9..25 bytes), `local_target` (18..34), the args word counts (4 / 4), the
commands (≥ 9 bytes). `remote_host` and `percent_decoded_path` take `len <= 2^20` (`requires`).
Not written: the bytes of the results (String content is not tracked through pushes) and per-word pins of the
`*Args` (reading a `Vec<String>` element in a contract is LG-14).

## Intent / bug / accident

| TS behaviour | kind | port |
|---|---|---|
| `isValidServePort`: integer in 1..65535 | intent | same |
| `isValidServePort`: rejects non-numbers, non-integers, NaN, ±Infinity | intent | the i64 param is the boundary (**KD-4**) |
| `*Args` / `*Command` print any number (`-1`, `65536`) | accident (callers check first) | kept for safe integers; beyond ±(2^53−1) not ported (`requires`) |
| `remoteHost` trims, scheme `[a-z][a-z0-9+.-]*` case-insensitive (ASCII only, no `u` flag) | intent | same; trim / `\s` ASCII (**KD-1**) |
| `user@` optional and may be empty (`http://@h` → `h`); `[...]` host needs one byte inside | intent | same |
| `http://[` / `http://[]` → `""` (the `[` is a plain host char, then stripped) | accident | kept (`Some("")`) |
| scp `[user@]host:` not followed by `//`; one UTF-16 unit is a drive (`é:x` → none, `😀:x` → `😀`) | intent | same (`utf16_len`) |
| `toLowerCase` is Unicode (`İ` → `i̇`, `K` U+212A → `k`) | accident for host names | **KD-2** ASCII lower |
| `ssh.github.com` → `github.com` (exact, after lower-casing) | intent | same |
| `percentDecodedPath`: none unless `%XX`; any bad `%`, bad UTF-8, overlong, surrogate, > U+10FFFF → none | intent | same |
| `decoded === src ? undefined` | accident: never true once an escape decodes (each one shrinks the text) | kept (`string_eq`) |

## Known differences (spec judge)

| id | case | TS | port |
|---|---|---|---|
| KD-1 | Unicode spaces (U+00A0, U+2028, U+FEFF…) in `trim` / `\s` of `remoteHost` | treated as space | not space (ASCII set `\t\n\v\f\r `) |
| KD-2 | Unicode `toLowerCase` of non-ASCII capitals in `remoteHost` | may change them | ASCII `A-Z` only |
| KD-4 | `isValidServePort` of a value with no i64 form (`1.5`, `'443'`, NaN, ±Infinity, null, `443n`, `-0`, …) | false | not callable (type boundary) |

`judge.mjs` runs the Lair lines (`ts`) and a spec copy with KD-1 / KD-2 in ASCII form; the Q cases print `x` as the spec
column (and the harness prints `x`), so KD-4 is counted, not hidden. A case whose `ts` and spec columns differ is
judged by spec and counted as KD. (KD-3 is not used here: no number parsing.)

## Gaps

- **LG-27** has no LLVM half: on rs/llvm the build stops at `codegen/unsupported_type` "host entry
  crate::tailscale_serve_args has owned collections in its signature, which have no C ABI". run.py asserts that exact
  error, cuts `root.pruv` at the ARGS line and builds the rest; the S / O cells are reported as waiting.
- **LG-25**: the four ARGS entries also need `string_push_int` on rs/llvm.
- **LG-14**: no per-word contracts on the `*Args` results.

## Results

Compiler: this branch with 4077, c383, e498 and 3d48 (14697eaa) merged, `pruvc-rs/target/release/pruvc`.

- Cases (PC Linux lane, seed 1, 3000 random per text kind + boundaries): **9363 cases, 0 unexplained differences** on
  rs/rust and rs/llvm. KD judged by spec: 53 (H 41 = KD-1 / KD-2, Q 12 = KD-4). rs/llvm: 2208 S / O cases wait
  (LG-27 / LG-25).
- Mutants (rs/rust): **17/17 killed** — 6 rejected by the verifier (`ensures`), 11 detected by cases (3–2208 cases each).
- Perf (PC Linux lane, median of 9, ratio Pruv / hand, allocs per round Pruv / hand):

| cell | rs/rust | rs/llvm | allocs rust | allocs llvm |
|---|---|---|---|---|
| host M (1e4) | 0.950 | 1.104 | 8473 / 8473 | 15245 / 8473 |
| host L (2e5) | 0.916 | 1.203 | 167220 / 167220 | 300772 / 167220 |
| decode M | 0.729 | 1.390 | 7973 / 7973 | 13949 / 7973 |
| decode L | 0.722 | 0.900 | 160253 / 160253 | 280544 / 160253 |
| cmd M | 1.003 | wait | 110000 / 140000 | |
| cmd L | 0.912 | wait | 2200000 / 2800000 | |

The extra rs/llvm allocations are the binding: an `Option<String>` result crosses the C ABI and is copied into a Rust
`String`. cmd allocates less than hand because `https_flag` / `local_target` push the integer straight into their
`String` (hand goes through a temporary `to_string()`). The rs/llvm decode M / L spread (1.39 vs 0.90) is lane noise at this size.

## How to run

```
python3 bench/l3/serveargs/run.py                     # cases on rs/rust + rs/llvm, mutants, perf
python3 bench/l3/serveargs/run.py --only cases        # or mutants / perf; --seed, --random, --rounds, --sizes
python3 bench/l3/serveargs/run.py --lair-copy DIR     # DIR/src/{remote/route-guide,backend/git-settings,backend/files}.ts at 657ef63e
```

Needs `pruvc-rs/target/release/pruvc`, rustc, Node 22.13+ (type stripping). Output goes to `bench/l3/serveargs/work/`.
