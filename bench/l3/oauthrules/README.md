# MCP OAuth discovery rules, URL checks and authorize query

LMAP-ACN ports the pure decisions in Lair `src/backend/mcp-oauth.ts` at commit `dc75b4738` (read only, via
`git show`). Judged lines: constants 38-43, `object`/`text` 45-47, `parse` 49-51, `canonicalResource` 53-58,
`isLoopbackHttp` 60-63, `checkSecure` 66-73, `checkEndpoint` 76-80, `json` 124-126, `challengeParam` 128-131,
`stringList` 133-135, `noMetadata` 137, `protectedResource` 139-153, `authServerMeta` 155-189, `discoverOAuth` 191-225,
`authorizeUrl` 254-269. `discoverOAuth` returns `OAuthDiscovery`; `authServerMeta` builds `OAuthServerMeta`.
The Node judge asserts each range by line number and sha256, then runs the real TypeScript (types stripped) with fake
`McpOAuthError`, `wire` and `send` (canned replies, URL log) and compares every entry. It also checks that the compare
chains of `authorize_reserved` and `is_loopback_http` (port and hand) hold exactly Lair's reserved names and loopback hosts.

Host (not ported): `fetch`/`send` and its timers, `URL` parsing (the host sends protocol, host, pathname, search,
`hostname` facts), `URLSearchParams` percent encoding (the host sends encoded parts), JSON reads, `McpOAuthError`/`wire`.

## Entries

| Entry | Inputs and results |
| --- | --- |
| `canonical_resource` | protocol, host, pathname, search of the parsed URL; hash dropped, `/` becomes empty, trailing `/` runs stripped. |
| `is_loopback_http`, `secure_access`, `endpoint_access` | Booleans from the parsed URL (`parse_ok`, `https`, loopback, same host); `Access` is `Allowed` or `Insecure`. |
| `challenge_param` | `Option<Span { start, end }>` of the value inside the header (quoted or bare); `None` when absent or an empty quoted value; case-insensitive name, ASCII whitespace. |
| `protected_urls`, `auth_meta_urls` | The well-known URLs to try, in order, as `Vec<String>`; `protected_urls` takes the hinted URL as `Option<String>`. |
| `issuer_same` | Equal after stripping trailing `/` runs. |
| `meta_verdict` | The ladder of `authServerMeta` over host-computed facts: `MetaVerdict` (`Ok`, `IssuerMismatch`, `NoPkce`, `NoMetadata`, `Insecure`). |
| `discover_verdict`, `scope_words`, `scope_source` | The `discoverOAuth` ladder (`DiscoverVerdict`) and the scope source (`ScopeSource`: `Challenge`, `Declared`, `Absent`). |
| `authorize_reserved`, `set_pair`, `authorize_query` | Reserved names, `URLSearchParams.set` on an encoded query, and the whole authorize query from encoded parts; `scope` is `Option<String>`, extras are `Vec<Extra { name, value }>`. |

## Known differences (KD)

- KD-1: JS `\s` also holds non-ASCII whitespace; the port and the judge use the ASCII set (LMAPCF-G1).
- KD-2: existing query names are compared raw, not percent-decoded; the judge fixtures use canonical encodings from `URLSearchParams`.
- KD-3: a repeated extra name cannot come from a `Record`; the judge pins it by simulating lines 266-268.
- KD-4: URL parsing stays on the host (LMAPBE-G1).

- KD-5: `authorize_query` skips an extra whose name or value is over 100000 bytes (LMAPACN-G1).

## Gaps cited

LMAPKF-C1 (`authorize_query` pins only `len(result) >= 1`: the verifier does not know `set_pair` content, and the exact
bytes are judged by Node), LMAPHS-G1 (substring/needle searches are byte loops), LMAPACN-G1 (no per-element String length
bound in a runtime requires).

## Results

2538 fixtures (20 fixed boundary cases, 200 random rounds, seed 2026), 0 differences on the hand Rust, rs/rust and
rs/llvm; 19/19 mutants killed on both backends. The structure check finds 0 differences between `root.pruv` and the hand
over 18 fns and 6 types.

Perf smoke, PC Linux, 9 alternating rounds (time ratio = Pruv / hand). Allocations, peak heap and max RSS are equal in every
cell. Smoke only; every cell over 1.0x has a GAPS row (LMAPACN-P1..P6).

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| `challenge_param` M (3.6 MB header, needle last) | 0.977x | 0.797x |
| `authorize_query` M (500 extras) | 1.000x | 0.993x |
| `canonical_resource` M (800 KB path) | 0.975x | 1.021x |
| `set_pair` M (2000 pairs) | 1.108x | 1.087x |
| `secure_access` tiny | 1.005x | 1.002x |

## Run

`python3 bench/l3/oauthrules/run.py [--only cases|mutants|perf] [--rounds 9] [--lair-copy DIR]`. The source is read with
`git show` from the checkout named by `LAIR_REPO`; `--lair-copy DIR` reads `DIR/src/backend/mcp-oauth.ts` instead.
Pieces: `hand/oauthrules.rs`, `root.pruv`, `pruv.json`, `harness.rs`, `judge.mjs`, `run.py`.
