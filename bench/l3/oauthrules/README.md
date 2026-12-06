# MCP OAuth discovery rules, URL checks and authorize query

This LMAP-NN piece ports the pure decisions in Lair `src/backend/mcp-oauth.ts` at commit `d0be5789` (read only, via
`git show`). Pinned lines: constants 38-43, `object`/`text` 45-47, `parse` 49-51, `canonicalResource` 53-58,
`isLoopbackHttp` 60-63, `checkSecure` 66-73, `checkEndpoint` 76-80, `json` 124-126, `challengeParam` 128-131,
`stringList` 133-135, `noMetadata` 137, `protectedResource` 139-153, `authServerMeta` 155-189, `discoverOAuth` 191-225,
`authorizeUrl` 254-269. The Node judge asserts each copied line against the Lair copy, then runs the real TypeScript
(types stripped) with fake `McpOAuthError`, `wire` and `send` (canned replies, URL log) and compares every entry.

Host (not ported): `fetch`/`send` and its timers, `URL` parsing (the host sends protocol, host, pathname, search,
`hostname` facts), `URLSearchParams` percent encoding (the host sends encoded parts), JSON reads, `McpOAuthError`/`wire`.

## Encoding

| Entry | Inputs and results |
| --- | --- |
| `canonical_resource` | protocol, host, pathname, search of the parsed URL; hash dropped, `/` becomes empty, trailing `/` runs stripped. |
| `is_loopback_http`, `secure_verdict`, `endpoint_verdict` | Booleans from the parsed URL (`parse_ok`, `https`, loopback, same host); 0 allowed, 1 insecure. |
| `challenge_param` | `Span` of the value inside the header (quoted or bare), found=false when absent; case-insensitive name, ASCII whitespace. |
| `protected_url`, `auth_meta_url` | The index-th well-known URL to try, empty when there is none. |
| `issuer_same` | Equal after stripping trailing `/` runs. |
| `meta_verdict` | The ladder of `authServerMeta` over host-computed facts: 0 ok, 1 issuer mismatch, 2 no PKCE, 3 no metadata, 4 insecure. |
| `discover_verdict`, `scope_words`, `scope_source` | `discoverOAuth` ladder (0 ok, 1 resource differs, 2 no issuer) and the scope source (0 challenge, 1 declared, 2 none). |
| `authorize_reserved`, `set_pair`, `authorize_query` | Reserved names, `URLSearchParams.set` on an encoded query, and the whole authorize query from encoded parts. |

## Known differences (KD)

- KD-1: JS `\s` also holds non-ASCII whitespace; the port and the judge use the ASCII set (LMAPCF-G1).
- KD-2: existing query names are compared raw, not percent-decoded; the judge fixtures use canonical encodings from `URLSearchParams`.
- KD-3: a repeated extra name cannot come from a `Record`; the judge pins it by simulating lines 266-268.
- KD-4: URL parsing stays on the host (LMAPBE-G1).

## Gaps cited

LMAPKF-C1 (`authorize_query` pins only `len(result) >= 1`: the verifier does not know `set_pair` content, and the exact
bytes are judged by Node), LMAPHS-G1 (substring/needle searches are byte loops), LMAPJE-P1 / LMAPKR-P1 (tiny and
cross-object cells are smoke only), LMAPIZ-P1 (no `Vec<String>` entry; extras are one `&`-joined encoded string).

## Results

Check on PC Linux (`linuxrun.sh`, `run.py --lair-copy`): 2663 fixtures (200 random, seed 2026), 0 unexplained differences on
rs/rust and rs/llvm for the hand Rust and the Pruv lane; 16/16 mutants killed on both backends (9 by verification, 7 by the judge).

Perf smoke, PC Linux (5 rounds, median; ratio = Pruv / hand). Smoke only; cells over 1.0x are owed to REMEAS-n.

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| `challenge_param` M (3.6 MB header, needle last) | 0.87x | 0.80x |
| `authorize_query` M (500 extras) | 1.05x (owed to REMEAS-n) | 1.05x (owed to REMEAS-n) |
| `canonical_resource` M (800 KB path) | 0.87x | 0.98x |
| `set_pair` M (2000 pairs) | 1.07x (owed to REMEAS-n) | 0.95x |
| `secure_verdict` tiny | 1.00x | 1.03x (owed to REMEAS-n) |

Largest cell 1.07x: no cell reaches 1.5x, so no cause row is owed.

## Run

`python3 run.py --lair-copy <dir with src/backend/mcp-oauth.ts> [--perf --rounds 5]` (the PC has no Lair checkout; without
`--lair-copy` the file is read from `/Users/spica4345/Projects/lair` at `d0be5789`). Pieces: `hand/oauthrules.rs`,
`root.pruv`, `pruv.json`, `harness.rs`, `judge.mjs`, `run.py`.
