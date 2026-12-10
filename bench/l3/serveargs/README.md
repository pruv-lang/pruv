# bench/l3/serveargs — LMAP-W: serve arguments and remote hosts

Lair source: `/Users/spica4345/Projects/lair` at commit **dc75b4738**, files `src/remote/route-guide.ts` (l36–l50),
`src/backend/git-settings.ts` (`remoteHost`, l140–l151) and `src/backend/files.ts` (`percentDecodedPath`, l360–l365),
read with `git show dc75b4738:<file>`. Hand Rust first (`hand/serveargs.rs`), then the Pruv port (`root.pruv`) with the
same structure. Node runs the Lair lines as the output judge only (`judge.mjs`); run.py cuts each judged range by line
number and asserts its sha256, so no Lair text is pasted here and none of the three files' imports is loaded. The spec
copy is made by regex edits on the loaded text, with the hit counts asserted.

## Pieces

| Lair (dc75b4738) | Ported | Backends |
|---|---|---|
| `DEFAULT_TAILSCALE_SERVE_PORT` | `pub fn default_tailscale_serve_port() -> i64` (443) | rs/rust + rs/llvm |
| `isValidServePort(value: unknown)` | `pub fn is_valid_serve_port(value: i64) -> bool` | rs/rust + rs/llvm |
| `tailscaleServeArgs`, `tailscaleServeOffArgs` | `pub fn … -> Vec<String>` (LG-27 entries), both params explicit | rs/rust, rs/llvm |
| `tailscaleServeCommand`, `tailscaleServeOffCommand` | `pub fn … -> String`: `tailscale` + the args, one space each | rs/rust, rs/llvm |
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
| `https_flag`, `local_target`, `tailscale_serve_args`, `tailscale_serve_off_args`, `push_word`, `command_of`, `tailscale_serve_command`, `tailscale_serve_off_command` | same | `push_word` takes `&mut String` / `inout s: String` |

`run.py --only structure` compares the types (member names), the fn list in file order and, per fn, the number of loops,
reservations and pushes: **0 differences** (26 fns, 1 type). Bytes are `u8`, positions `usize`, and "not found" is
`Option` (`user_end`, `url_host_end`, `scp_host_end`, `hex_val`, `escape_at`, `seq_len`, `decode_at`). Ports stay `i64`
(KD-4). Spellings that differ because of the language:

- `?` on an `Option` is `let Some(x) = e else { return None; };` (Pruv's `?` takes a `Result` only).
- The decoded scalar is `u64` in both (Pruv has no `u32`, LMAPSB-G2); the hand casts it at `char::from_u32`.

`push_word` keeps a `len(s) + 4 + len(w) > 2^40` guard in both (a `Vec<String>` element has no proved length; never
taken).

Contracts that pin values: `is_valid_serve_port` (exactly `1..=65535`), `default_tailscale_serve_port` (443), the byte
classes (`is_space`, `is_alpha` exact), `user_end` (a result is just after an `@` at least `min` bytes on), `url_host` (a host
starts ≥ 4 bytes in, i.e. after `x://`), `scp_host_end` (ends at a `:`), `utf16_len` (one ASCII byte counts 1),
`hex_val` (at most 15, from an ASCII byte), `escape_at` (a result means a `%` at k with 3 bytes), `seq_len` (the exact lead-byte ranges 194–223,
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

- **LG-14**: no per-word contracts on the `*Args` results.
- The earlier rs/llvm waits (LG-27 / LG-25) are closed; the whole module builds on both back ends.

## Results

Base 706c8604 plus LMAP-ADK (24a6e924), `pruvc-rs/target/release/pruvc`, 2026-12-11.

- Cases (Mac, seed 1, 3000 random per text kind + boundaries): 9363 generated + 43 fixed = **9406 cases, 0 unexplained
  differences** on hand, rs/rust and rs/llvm. KD judged by spec: 53 (H 41 = KD-1 / KD-2, Q 12 = KD-4).
- Mutants (Mac, rs/rust): **19/19 killed** — 8 rejected by the verifier (`ensures`), 11 detected by cases (3–2222 cases
  each).
- Perf, smoke only (PC Linux, median of 9, load under 0.6, ratio Pruv / hand). "old shape" is the i64 port on the same
  harness, measured just before the re-shape.

| cell | rs/rust old shape | rs/rust | rs/llvm old shape | rs/llvm | allocs rust | allocs llvm |
|---|---|---|---|---|---|---|
| host M (1e4) | 0.941 | 0.987 | 0.882 | 0.854 | 8473 / 8473 | 8473 / 8473 |
| host L (2e5) | 0.941 | 1.025 | 0.888 | 0.890 | 167220 / 167220 | 167220 / 167220 |
| decode M | 0.683 | 0.712 | 0.705 | 0.778 | 7973 / 7973 | 7973 / 7973 |
| decode L | 0.701 | 0.725 | 0.711 | 0.798 | 160253 / 160253 | 160253 / 160253 |
| cmd M | 0.748 | 0.785 | 0.987 | 1.004 | 110000 / 140000 | 120000 / 140000 |
| cmd L | 0.795 | 0.778 | 0.992 | 0.992 | 2200000 / 2800000 | 2400000 / 2800000 |

Peak heap is equal in every cell (host 24 B, decode 44 B, cmd 273 B) and max RSS is at or below hand. Cells over 1.0x
have rows LMAPADL-P1..P3 (P1 is host M on rs/rust, 1.08x / 1.03x in two runs of an earlier build of this source). cmd
allocates less than hand because `https_flag` / `local_target` push the integer straight into their `String` (hand goes
through a temporary `to_string()`).

## How to run

```
python3 bench/l3/serveargs/run.py                     # structure, cases on rs/rust + rs/llvm, mutants, perf
python3 bench/l3/serveargs/run.py --only cases        # or mutants / perf / structure; --seed, --random, --rounds, --sizes
python3 bench/l3/serveargs/run.py --lair-copy DIR     # DIR/src/{remote/route-guide,backend/git-settings,backend/files}.ts at dc75b4738
```

Needs `pruvc-rs/target/release/pruvc`, rustc, Node 22.13+ (type stripping). Output goes to `bench/l3/serveargs/work/`.
