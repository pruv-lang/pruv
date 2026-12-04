# bench/l3/tunnelargs — LMAP-U: cloudflared arguments and tunnel names

Lair source: `/Users/spica4345/Projects/lair` at commit **657ef63e**, file `src/remote/cloudflare-route.ts` (read with
`git show 657ef63e:src/remote/cloudflare-route.ts`). Hand Rust first (`hand/tunnelargs.rs`), then the Pruv port
(`root.pruv`) with the same structure. Node runs the exact Lair lines as the output judge only (`judge.mjs`; run.py
asserts each judged source line once, so no Electron / node import of the file is loaded).

## Pieces

| Lair (657ef63e) | Ported | Backends |
|---|---|---|
| `loginArgs`, `createArgs`, `routeDnsArgs`, `deleteArgs` | `pub fn … -> Vec<String>` (LG-27 entries) | rs/rust, rs/llvm |
| `runArgs`, `runTokenArgs` (`127.0.0.1:${metricsPort}`) | same, `metrics_address` uses `string_push_int` | rs/rust, rs/llvm |
| `parseCloudflaredVersion`, `parseLoginUrl` | `-> Option<String>`, regexes as byte loops | rs/rust + rs/llvm |
| `versionParts`, `versionAtLeast` | `version_parts` → three i64 parts, `version_at_least` | rs/rust + rs/llvm |
| `LABEL`, `isSubdomainLabel`, `isDomainName` | `label_in(s, lo, hi)` byte loop, both fns | rs/rust + rs/llvm |
| `defaultSubdomain`, `tunnelCnameTarget`, `fqdnOf` | same fns, `String` pushes | rs/rust + rs/llvm |

Strings are UTF-8 read as bytes. Every regex in these lines only matches ASCII bytes, and every cut point is an ASCII
byte, so byte offsets give the same pieces as the TS UTF-16 offsets. `runArgs` takes `metricsPort` as i64 with
`requires |port| <= 2^53 - 1` (the integers a JS number holds exactly).

## Structure (hand Rust → Pruv)

| hand/tunnelargs.rs | root.pruv | note |
|---|---|---|
| `is_digit`, `is_low_alnum`, `is_space`, `lower` (pub) | same | pub because pub contracts call them (`public_interface`) |
| `version_word_at`, `digits_end`, `triple_end`, `parse_cloudflared_version` | same fns, same loops | invariants keep `k <= len(t)` and the part count |
| `version_parts`, `version_at_least` | same, `Option<VersionParts>` (three i64) | the 10^17 guard never fires (`len <= 20` reaches it only past 16 digits) and only bounds the i64 |
| `login_prefix_at`, `url_byte`, `parse_login_url` | same | |
| `label_in`, `is_subdomain_label`, `is_domain_name` | same | 3-byte minimum written as an invariant over the first two bytes |
| `push_cleaned`, `suffix_count`, `push_suffix`, `default_subdomain` | same | `requires 2 <= room <= 58`, `len(s)+1+count <= 63` |
| `tunnel_cname_target`, `fqdn_of` | same | |
| `login_args` … `run_token_args`, `metrics_address` | same order, after the ARGS line | run.py cuts the file at that line for rs/llvm |
| `at`, `len`, `word` | (builtins `t[k]`, `len(t)`, `string_from`) | hand shims for the Pruv builtins, not structure |

Fn list and order match one for one apart from the three hand shims (`diff` of the `fn` names). The joined-`str`
drivers of LMAP-E are gone: the `*Args` are real `pub` entries (branch 3d48, commit 14697eaa, LG-27).

Contracts that pin values: the byte classes (`is_digit`, `is_low_alnum`, `is_space` exact; `lower` +32 on `A-Z` only),
`version_word_at` (true ⇒ 7 bytes fit, `v`/`V` at p, `n`/`N` at p+6), `digits_end` / `triple_end` (−1 or an end after a
digit, `triple_end` at least 5 bytes on), `parse_cloudflared_version` (a result is ≥ 5 bytes from a text ≥ 13),
`version_at_least` (true ⇒ both sides ≥ 5 bytes), `parse_login_url` (≥ 38 bytes, the prefix), `label_in` /
`is_subdomain_label` (1..63 bytes, `[a-z0-9]` at both ends; a single `[a-z0-9]` is true), `is_domain_name` (3..253
bytes; `a.b` is true), `url_byte` (every byte ≥ 128 passes), `suffix_count` (0..4), `default_subdomain`
(`6 <= len(result) <= 63`, `lair-a` is the shortest), `tunnel_cname_target` (`len(id) + 17`), `fqdn_of`
(`len(a) + 1 + len(b)`), `metrics_address` (11..27 bytes), the `*Args` word counts (2 / 9 / 7 / 5 / 10 / 7).
`version_at_least` takes `len <= 20` per side (`requires`; parts then stay inside i64).
Not written: the `lair-` prefix bytes of `default_subdomain` (String content is not tracked through pushes) and
per-word pins of the `*Args` (reading a `Vec<String>` element in a contract is LG-14).

## Intent / bug / accident

| TS behaviour | kind | port |
|---|---|---|
| `/version\s+…/i`: `VERSION`, `Version` match | intent | same (`lower`) |
| leftmost match; `version 1.2.3.4` and `version 2024.1.10abc` give `1.2.3` / `2024.1.10` (no word boundary) | accident | kept |
| `versionParts` trims, then needs exactly `d.d.d`; leading zeros compare as numbers (`01` = `1`) | intent | same |
| `versionAtLeast`: either side unparsable ⇒ false | intent | same |
| parts beyond 2^53 compare after `Number()` rounding | accident | **KD-3** exact i64 compare |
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

## Results

Compiler: this branch with 4077, c383, e498 and 3d48 (14697eaa) merged, `pruvc-rs/target/release/pruvc`.

- Cases (Mac, seed 1, 3000 random per kind + boundaries): **20373 cases, 0 unexplained differences** on rs/rust and
  rs/llvm. KD judged by spec: 1272 (V 21, U 239, A 232, N 331, D 449). rs/llvm: 3144 `*Args` cases waited (LG-27 / LG-25);
  since LG-LLVM-3 (2026-12-04) all 20373 run on rs/llvm, 0 unexplained differences, 0 waiting.
- Mutants (rs/rust): **17/17 killed** — 8 rejected by the verifier (5 `ensures`, 2 `invariant_preserved`,
  1 `call_requires`), 9 detected by cases (75–1106 cases each).
- Perf (PC Linux lane, median of 9, ratio Pruv / hand, allocs per round Pruv / hand):

| cell | rs/rust | rs/llvm | allocs rust | allocs llvm |
|---|---|---|---|---|
| parse M (1e4) | 0.949 | 0.727 | 20000 / 20000 | 40000 / 20000 |
| parse L (2e5) | 0.947 | 0.777 | 400000 / 400000 | 800000 / 400000 |
| names M | 0.997 | 1.356 | 20000 / 20000 | 40000 / 20000 |
| names L | 1.008 | 1.375 | 400000 / 400000 | 800000 / 400000 |
| args M | 0.896 | 1.018 | 120000 / 120000 | 120000 / 120000 |
| args L | 1.191 | 1.079 | 2400000 / 2400000 | 2400000 / 2400000 |
| run M | 1.044 | 1.042 | 130000 / 140000 | 130000 / 140000 |
| run L | 1.045 | 0.972 | 2600000 / 2800000 | 2600000 / 2800000 |

The doubled rs/llvm allocations are the harness: `PruvOwned<u8>` results are copied into a `String` (`Out::text`)
before `.len()`. names on rs/llvm pays for the byte-class fns not being inlined across objects (LG-4). run allocates
one less per call than hand because `metrics_address` pushes the integer into one `String`. The rs/llvm args / run
cells are from the LG-LLVM-3 run (2026-12-04, PC Linux lane; LG-25 `string_push_int` on rs/llvm).

## How to run

```
python3 bench/l3/tunnelargs/run.py                     # cases on rs/rust + rs/llvm, mutants, perf
python3 bench/l3/tunnelargs/run.py --only cases        # or mutants / perf; --seed, --random, --rounds, --sizes
python3 bench/l3/tunnelargs/run.py --lair-copy DIR     # DIR/src/remote/cloudflare-route.ts at 657ef63e
```

Needs `pruvc-rs/target/release/pruvc`, rustc, Node 22.13+ (type stripping). Output goes to `bench/l3/tunnelargs/work/`.
