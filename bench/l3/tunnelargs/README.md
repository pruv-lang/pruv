# bench/l3/tunnelargs — LMAP-U: cloudflared arguments and tunnel names

Lair source: `/Users/spica4345/Projects/lair` at commit **dc75b4738**, file `src/remote/cloudflare-route.ts` (read with
`git show dc75b4738:src/remote/cloudflare-route.ts`). Hand Rust first (`hand/tunnelargs.rs`), then the Pruv port
(`root.pruv`) with the same structure. Node runs the Lair lines as the output judge only (`judge.mjs`). run.py takes 16
line ranges (55 lines), asserts each by number and sha256, and builds the spec copy from that text with regex edits; no
Lair line is committed here.

## Pieces

| Lair (dc75b4738) | Ported | Backends |
|---|---|---|
| `loginArgs`, `createArgs`, `routeDnsArgs`, `deleteArgs` | `pub fn … -> Vec<String>` | rs/rust + rs/llvm |
| `runArgs`, `runTokenArgs` | `run_args(RunOptions)`, `run_token_args(RunTokenOptions)`: the TS options objects as records | rs/rust + rs/llvm |
| `parseCloudflaredVersion`, `parseLoginUrl` | `-> Option<String>`, regexes as byte loops | rs/rust + rs/llvm |
| `versionParts`, `versionAtLeast` | `version_parts -> Option<VersionParts>` (three u64), `version_at_least` | rs/rust + rs/llvm |
| `LABEL`, `isSubdomainLabel`, `isDomainName` | `label_in(s, lo, hi)` byte loop, both fns | rs/rust + rs/llvm |
| `defaultSubdomain`, `tunnelCnameTarget`, `fqdnOf` | same fns, `String` pushes | rs/rust + rs/llvm |

Strings are UTF-8 read as `u8`; positions and counts are `usize`; "not found" is `Option`. Every regex in these lines
only matches ASCII bytes, and every cut point is an ASCII byte, so byte offsets give the same pieces as the TS UTF-16
offsets. `metrics_port` stays `i64` (the TS input is a JS number: it may be negative or above 65535) with
`requires |port| <= 2^53 - 1`, the integers a JS number holds exactly.

## Structure (hand Rust → Pruv)

| hand/tunnelargs.rs | root.pruv | note |
|---|---|---|
| `is_digit`, `is_low_alnum`, `is_space`, `lower` (pub, `u8`) | same | pub because pub contracts call them (`public_interface`) |
| `version_word_at`, `digits_end -> Option<usize>`, `triple_end -> Option<usize>`, `parse_cloudflared_version` | same fns, same loops | `match` where the hand writes `if let` |
| `struct VersionParts`, `version_parts`, `version_at_least` | same | the 10^17 guard never fires (`len <= 20` allows at most 16 digits per part) and only bounds the u64 |
| `login_prefix_at`, `url_byte`, `parse_login_url` | same | `eq_range` for the slice compare |
| `label_in`, `is_subdomain_label`, `is_domain_name` | same | 3-byte minimum written as an invariant over the first two bytes |
| `push_cleaned`, `suffix_count`, `push_suffix`, `default_subdomain` | same | `requires 2 <= room <= 58`, `len(s)+1+count <= 63` |
| `tunnel_cname_target`, `fqdn_of` | same | |
| `login_args`, `create_args`, `route_dns_args`, `delete_args`, `metrics_address` | same | |
| `struct RunOptions`, `run_args(&RunOptions)` | `run_args(options: RunOptions)` | a non-`take` record param is `&RunOptions` in the generated Rust |
| `struct RunTokenOptions` (`Copy`), `run_token_args` | same | |

run.py checks the structure on every run: the same fns and types in file order, and per fn the same count of loops,
reservations and pushes (0 differences, 29 fns, 3 types).

Language-forced spellings:

- `push_cleaned` / `push_suffix` take `take s: String` and move it through `o` (hand: `mut s: String`).
- The byte compare with a literal is `eq_range`; `if let` is `match`; `is_some` is contract-only.
- Contract byte reads are `i64`, so byte-class calls in contracts write `u8(s[k])`; `usize` arguments of `subview`,
  `eq_range` and `string_with_capacity` are written `i64(..)`.
- `58 - tail` in both: `63 - 5 - tail` does not type-check with a `usize` `tail`.

Contracts that pin values: the byte classes (`is_digit`, `is_low_alnum`, `is_space` exact; `lower` +32 on `A-Z` only),
`version_word_at` (true ⇒ 7 bytes fit, `v`/`V` at p, `n`/`N` at p+6), `digits_end` / `triple_end` (`None`, or an end
after a digit; `triple_end` at least 5 bytes on), `parse_cloudflared_version` (a result is ≥ 5 bytes from a text ≥ 13),
`version_at_least` (true ⇒ both sides ≥ 5 bytes), `parse_login_url` (≥ 38 bytes), `label_in` / `is_subdomain_label`
(1..63 bytes, `[a-z0-9]` at both ends; a single `[a-z0-9]` is true), `is_domain_name` (3..253 bytes; `a.b` is true),
`url_byte` (every byte ≥ 128 passes), `suffix_count` (0..4), `default_subdomain` (`6 <= len(result) <= 63`),
`tunnel_cname_target` (`len(id) + 17`), `fqdn_of` (`len(a) + 1 + len(b)`), `metrics_address` (11..27 bytes), the
`*Args` word counts (2 / 9 / 7 / 5 / 10 / 7). `version_at_least` takes `len <= 20` per side (`requires`).
Not written: the `lair-` prefix bytes of `default_subdomain` (String content is not tracked through pushes) and
per-word pins of the `*Args` (reading a `Vec<String>` element in a contract is LG-14).

## Intent / bug / accident

| TS behaviour | kind | port |
|---|---|---|
| `/version\s+…/i`: `VERSION`, `Version` match | intent | same (`lower`) |
| leftmost match; `version 1.2.3.4` and `version 2024.1.10abc` give `1.2.3` / `2024.1.10` (no word boundary) | accident | kept |
| `versionParts` trims, then needs exactly `d.d.d`; leading zeros compare as numbers (`01` = `1`) | intent | same |
| `versionAtLeast`: either side unparsable ⇒ false | intent | same |
| parts beyond 2^53 compare after number rounding | accident | **KD-3** exact u64 compare |
| `parseLoginUrl` stops at whitespace, `"`, `'`, `<`, `>` | intent | same byte set (ASCII `\s`, KD-1) |
| `LABEL` lower case only; `isDomainName` rejects a trailing dot (empty label) | intent | same |
| `isDomainName` length counted in UTF-16 units | accident | bytes; any non-ASCII fails `LABEL` anyway, same result |
| `defaultSubdomain` drops `.local` only at the end, after lower-casing | intent | same |
| `defaultSubdomain`: `slice(0, room)` then strip `-` | intent | one pending dash, written only when the next letter fits |
| `toLowerCase` is Unicode (`K` U+212A → `k`, `İ` → `i̇`) | accident for these names | **KD-2** ASCII lower |
| `tunnelCnameTarget` does not check the id | accident | kept (caller passes a UUID) |
| `runArgs`: a non-integer or > 2^53 port prints as JS text (`1.5`, `1e+21`) | accident | not ported: `requires` keeps i64 ports in ±(2^53−1) |

## Known differences (spec judge)

| id | case | TS | port |
|---|---|---|---|
| KD-1 | Unicode spaces (U+00A0, U+2028, U+FEFF…) in `\s` / `trim` | treated as space | not space (ASCII set `\t\n\v\f\r `) |
| KD-2 | Unicode `toLowerCase` of non-ASCII capitals | may yield ASCII letters | ASCII `A-Z` only |
| KD-3 | `Number()` of version parts above 2^53 | rounds, equal parts may compare equal | exact |

`judge.mjs` runs the Lair lines (`ts`) and a spec copy with these three rules in ASCII / BigInt form; a case whose
`ts` and spec columns differ is judged by spec and counted as KD.

## Gaps

- **LG-27** / **LG-25** on rs/llvm: closed (LG-LLVM-2 lowers `Vec<String>` entry results, LG-LLVM-3 lowers
  `string_push_int`); run.py builds the whole module on both back ends, no cell waits.
- **LG-14**: no per-word contracts on the `*Args` results.
- R-6f-13 (implied entry requires) is in the compiler used; the entries still carry their own length `requires`.
- Record params on rs/llvm: `run_args` converts `RunOptions` (two `String`s) to a host view on every call
  (LMAPACW-P family); see the perf table.

## Results

Compiler: release `pruvc` built from 984c6bb9 (2026-12-11).

- Cases (seed 1; 3000 random per kind + boundaries + 48 fixed): **20421 cases, 0 unexplained differences** on rs/rust and
  rs/llvm, on the Mac and on PC Linux. KD judged by spec: 1272 (V 21, U 239, A 232, N 331, D 449), the same as before
  the re-shape.
- Structure: 0 differences (29 fns, 3 types).
- Mutants (rs/rust, Mac): **19/19 killed** (10 rejected by the verifier, 9 detected by cases).
- Perf smoke (PC Linux, K=5 alternating processes x 9 rounds; time ratio Pruv / hand, allocs per round Pruv / hand):

| cell | rs/rust | rs/llvm | allocs rust | allocs llvm |
|---|---|---|---|---|
| parse M (1e4) | 0.991 | 0.981 | 20000 / 20000 | 20000 / 20000 |
| parse L (2e5) | 0.992 | 0.995 | 400000 / 400000 | 400000 / 400000 |
| names M | 0.955 | 1.239 | 20000 / 20000 | 40000 / 20000 |
| names L | 0.962 | 1.239 | 400000 / 400000 | 800000 / 400000 |
| args M | 1.000 | 1.156 | 120000 / 120000 | 120000 / 120000 |
| args L | 0.992 | 1.164 | 2400000 / 2400000 | 2400000 / 2400000 |
| run M | 0.941 | 1.062 | 150000 / 160000 | 150000 / 160000 |
| run L | 0.927 | 1.103 | 3000000 / 3200000 | 3000000 / 3200000 |

Peak heap and max RSS are equal in every cell except names on rs/llvm (peak heap 102 vs 98 bytes). The doubled names
allocations on rs/llvm are the harness: `PruvOwned<u8>` results are copied into a `String` (`Out::text`). The `run`
lane builds a `RunOptions` (two `String`s) per call on both sides; Pruv allocates one less per call than hand because
`metrics_address` pushes the integer into one `String`. Cells over 1.0x have rows LMAPADF-P1..P7.

## How to run

```
python3 bench/l3/tunnelargs/run.py                     # cases on rs/rust + rs/llvm, mutants, perf
python3 bench/l3/tunnelargs/run.py --only cases        # or mutants / perf; --seed, --random, --rounds, --k, --sizes
python3 bench/l3/tunnelargs/run.py --lair-copy DIR     # DIR/src/remote/cloudflare-route.ts at dc75b4738
```

Needs `pruvc-rs/target/release/pruvc`, rustc, Node 22.13+ (type stripping). Output goes to `bench/l3/tunnelargs/work/`.
