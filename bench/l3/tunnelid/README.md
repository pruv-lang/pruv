# tunnelid (LMAP-PF, re-ported in Rust shape by LMAP-ACE)

Ports the pure header and IP checks of `src/remote/identity.ts` (`header`, `tailscaleIdentity`, `cloudflareIdentity`, `isIP`) at Lair commit `dc75b4738`. The runner checks the `node:net` import on line 8 and lines 24–28, 30–34 and 37–41 by line number and sha256, then Node runs those lines as they are. No Lair source text is stored here.

| Pruv entry | Lair lines | Behaviour |
|---|---|---|
| `ts_login(funnel: bool, count: usize, value: str) -> Option<String>` | 24–28, 31–32 | `None` for a Funnel request, when the header is not exactly one value, or when nothing is left after trimming. Otherwise trims ASCII whitespace and lowercases ASCII. |
| `ts_identity(login: Option<String>) -> Option<String>` | 33 | Prefixes `tailscale:` to the login. A missing or empty login gives `None` (Lair tests truthiness). |
| `cf_source(trust: bool, count: usize, value: str) -> Option<String>` | 24–28, 37–40 | With trust on and exactly one header value, trims ASCII whitespace and returns the ASCII-lowercased text only when it is a valid IP. |
| `ip_version(text: str) -> Option<IpVersion>` | 8, 40 | `V4`, `V6`, or `None` (Node's `isIP` 4 / 6 / 0). |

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
- An optional IPv6 zone is `%` followed by one or more of `[0-9a-zA-Z-.:]`. Empty zones, a second `%`, non-ASCII characters and zones on IPv4 are rejected. `ip_version` also rejects whitespace, newlines, brackets and CIDR suffixes.

## Step-0 redesign

- The host passes `count=0` when the header is missing, `1` for a string, or the array length, and the first value if there is one. `one_value` applies the rule of Lair `header`. The host also passes whether the Funnel header exists and the Cloudflare trust option.
- `None` is Lair's `null`. Building the response object stays in the host and the login and identity entries are called separately.
- Both header entries share one trim-bounds helper. Rust and Pruv walk bytes as `u8` and positions as `usize` without widening bytes to `i64` (LMAPHE-S1). Only offsets given to the Pruv string-view API are converted at the call boundary.
- The IP parser reads a borrowed byte view with no regex and no allocation. String results reserve the needed capacity once and copy non-ASCII UTF-8 runs verbatim. Entries that build strings are bounded to 1 MiB of input.
- Proof scope: `ascii_lower` proves only the length (`len(result) == len(text)`); the per-byte lowercase relation is covered by the cases and mutants because the solver gave up on `out[k]` over a pushed `String`.

## Gaps

| ID | Effect on this port |
|---|---|
| LMAPJE-P1 | Small string entries and bool arguments are kept as they are. `ts_login` output is passed to `ts_identity` when needed. |
| LMAPFN-P1 / LMAPJW-P1/P2 | Pruv moves the string into each append and reassigns the same variable. The cost on each backend is checked by the M/L cells. |
| LMAPEP-P1 | ASCII lowercasing finds capitals byte by byte and copies the runs between them. |
| LMAPACE-P1..P6 | Smoke cells over 1.0x of the hand Rust (PC Linux): rs/rust `cf_source_tiny` 1.027x and `ts_identity_tiny` 1.001x; rs/llvm `cf_source_tiny` 1.113x, `ts_identity_tiny` 1.145x, `ts_login_long` 1.357x, `cf_source_long_junk` 1.012x. Allocation count, peak heap and max RSS equal the hand in every cell. |

## Running

```sh
python3 bench/l3/tunnelid/run.py --only structure
python3 bench/l3/tunnelid/run.py --only cases --seed 1 --random 4000 --lair-copy DIR
python3 bench/l3/tunnelid/run.py --only mutants --lair-copy DIR
python3 bench/l3/tunnelid/run.py --only perf --rounds 5 --cells M,L
```

`DIR` is a directory holding `src/remote/identity.ts` from `dc75b4738`. Without `--lair-copy` the file is read with `git show` from the repository named by `LAIR_REPO` (default `~/Projects/lair`). Without `--only` every mode runs. Output goes to `work/` in this directory.

The Node judge prints the Lair result and the spec result per case, tab separated. The 8 KD cases compare Rust and Pruv against the ASCII spec. 422 fixed cases cover header counts 0, 2 and 3, whitespace-only values, every control character U+0000–U+001F, a Funnel header with an empty or missing login, trust off and the zone boundaries. Random cases cover IP candidates of length 0–45, valid IPv4 and IPv6, IPv6 compression at every position, IPv4 tails and header inputs. Each of the 11 mutants changes one place and is caught by a compiler rejection or a result that differs from the judge. The structure check compares functions, types, loops, reservations and pushes with the hand Rust. Each perf cell reports time, allocation count, peak heap and max RSS, one process per lane. The M cells measure 100,000 generated IPv4, IPv6 and invalid strings plus short `cf_source` and `ts_identity` loops. The L cells measure a login of about 100 KB and a long invalid IP.
