# tunnelid (LMAP-PF)

Ports the pure header and IP checks of `src/remote/identity.ts` at Lair commit `509849fc`. The Node judge first checks the `node:net` import on line 8 and lines 24–28, 30–34 and 37–41 by line number and content, then runs them.

| Pruv entry | Lair lines | Behaviour |
|---|---|---|
| `ts_login(funnel: bool, count: i64, value: str) -> String` | 24–28, 31–32 | Empty string for a Funnel request or when the header is not exactly one value. Otherwise trims ASCII whitespace and lowercases ASCII. |
| `ts_identity(login: str) -> String` | 33 | Prefixes `tailscale:` to the login. An empty login gives an empty string. |
| `cf_source(trust: bool, count: i64, value: str) -> String` | 24–28, 37–40 | With trust on and exactly one header value, trims ASCII whitespace and returns the ASCII-lowercased text only when it is a valid IP. |
| `is_ip(text: str) -> i64` | 8, 40 | 4 for IPv4, 6 for IPv6, 0 otherwise. |

## Behaviour classes

- **Intended.** A Funnel header disables the login even when its value is empty. The Cloudflare header is ignored when trust is off. Compressed IPv6 notation and zone separators stay as written.
- **Bug.** None fixed in this port.
- **Implementation detail.** An IPv6 zone may contain letters, digits and `-.:`. ASCII capitals in a valid zone are lowercased by `cf_source`.

| KD row | Lair | This port |
|---|---|---|
| KD-1 · `ts_login` whitespace (4 cases) | JS `trim()` also removes NBSP (U+00A0), BOM (U+FEFF) and U+2028. | Trims only the six ASCII whitespace bytes (space, tab, LF, VT, FF, CR) at both ends. |
| KD-2 · `ts_login` lowercase (3 cases) | JS maps `À` to `à`, `İ` to `i̇` and `ΟΣ` to `ος`. | Maps only ASCII A–Z. Non-ASCII bytes stay as they are. |
| KD-3 · `cf_source` whitespace (1 case) | Accepts `2001:DB8::1` with a leading NBSP. | The NBSP stays and the IP check rejects it. |

## IP grammar

105 inputs and their results were checked against `net.isIP` of the installed Node v26.4.0 and are pinned in the first case list `IP_GRAMMAR` of `run.py`.

- IPv4 is four decimal numbers separated by dots, each 0–255, with leading zeros rejected except `0` itself.
- IPv6 is eight groups of 1–4 ASCII hex digits. One `::` may replace one or more groups. A trailing IPv4 counts as two groups.
- An optional IPv6 zone is `%` followed by one or more of `[0-9a-zA-Z-.:]`. Empty zones, a second `%`, non-ASCII characters and zones on IPv4 are rejected. `is_ip` also rejects whitespace, newlines, brackets and CIDR suffixes.

## Step-0 redesign

- The host passes `count=0` when the header is missing, `1` for a string, or the array length. With exactly one value it passes that value, otherwise an empty string. The host also passes whether the Funnel header exists and the Cloudflare trust option.
- The host turns an empty result into `null`. Building the response object stays in the host and the login and identity entries are called separately.
- Both header entries share one trim-bounds helper. Rust and Pruv walk bytes as `u8` and positions as `usize` without widening bytes to `i64` (LMAPHE-S1). Only offsets given to the Pruv string-view API are converted at the call boundary.
- The IP parser reads a borrowed byte view with no regex and no allocation. String results reserve the needed capacity once and copy non-ASCII UTF-8 runs verbatim. Entries that build strings are bounded to 1 MiB of input.
- Proof scope: `ascii_lower` proves only the length (`len(result) == len(text)`); the per-byte lowercase relation is covered by the cases and mutants because the solver gave up on `out[k]` over a pushed `String`.

## Gaps

| ID | Effect on this port |
|---|---|
| LMAPJE-P1 | Small string entries and bool arguments are kept as they are. `ts_login` output is passed to `ts_identity` when needed. |
| LMAPFN-P1 / LMAPJW-P1/P2 | Pruv moves the string into each append and reassigns the same variable. The cost on each backend is checked by the M/L cells. |
| LMAPEP-P1 | ASCII lowercasing finds capitals byte by byte and copies the runs between them. |

## Running

```sh
python3 bench/l3/tunnelid/run.py --only cases --seed 1 --random 4000 --lair-copy DIR
python3 bench/l3/tunnelid/run.py --only mutants --lair-copy DIR
python3 bench/l3/tunnelid/run.py --only perf --rounds 5 --cells M,L
```

`DIR` is a directory holding `src/remote/identity.ts` from `509849fc`. Without `--lair-copy` the file is read with `git show` from the Lair repository. Without `--only` all three modes run. Output goes to `work/` in this directory.

The Node judge prints the Lair result and the spec result per case, tab separated. The 8 KD cases compare Rust and Pruv against the ASCII spec. Random cases cover IP candidates of length 0–45, valid IPv4 and IPv6, IPv6 compression at every position, IPv4 tails and header inputs. Each of the 9 mutants changes one place and is caught by a compiler rejection or a result that differs from the judge. The M cells measure 100,000 generated IPv4, IPv6 and invalid strings plus short `cf_source` and `ts_identity` loops. The L cells measure a login of about 100 KB and a long invalid IP.
