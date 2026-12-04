# LMAP-AU: MCP gateway reason, pinned servers, server match, first line (Lair @ b90b6c53)

The pure parts of Lair's MCP gateway: why a server cannot be used here (`gatewayReason`), which servers the user
pinned with `@[name](mcp:id)` mentions (`pinnedServerIds`), which candidate a model's server reference names
(`matchServer` with `onlyMatch`), and the one-line tool description (`firstLineOf`). Hand Rust first
(`hand/mcpgate.rs`), Pruv in the same structure (`root.pruv`), contracts pin the boundaries. Node runs the Lair lines
as the judge.

## Pieces (Lair commit b90b6c53)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/backend/mcp-gateway.ts` `GATEWAY_NAME_LIMIT` / `GATEWAY_DESCRIPTION_CHARS` / `GATEWAY_TOOL_LIMIT` | 13 / 15 / 17 | three const fns (LMAPAL-G2) |
| same file, `GatewayReason`, `GatewayWhere`, `gatewayReason` | 20-38 | `gateway_reason` (per-field params, LMAPAM-P1; `projectId` as `(has_project, project)`, LMAPAS-G1), `includes`; reason code `-1` = undefined |
| `src/shared/mcp-mention.ts` `MCP_MENTION_SCHEME` / `MCP_MENTION_ID` / `MCP_MENTION_SOURCE` | 6-12 | the regex as a byte matcher: `is_id_byte`, `name_end`, `id_end` |
| `pinnedServerIds` | 41-49 | `pinned_server_ids(prompt: str) -> Vec<String>` (first-seen dedupe by linear `includes`, as the TS) |
| `matchServer`, `onlyMatch` | 55-67 | `lower`, `eq_fold`, `contains_fold`, `find_eq`, `find_fold`, `match_server` (candidate index, `-1` = undefined), `only_match` |
| `firstLineOf` | 155-159 | `is_space`, `cut_units` (UTF-16 unit cut), `first_line_of` |

Not ported (string building, input parsing, tool schemas): `shownLabel`, `candidateLine`, `serverListText`,
`toolListText`, `parseFindInput`, `parseCallInput`, `mcpErrorResult`, `toolSchemaText`, `gatewayToolDefinitions`. The
judge runs 68 lines in 3 pieces, each asserted once against the file at b90b6c53, plus one appended line exporting
`firstLineOf`. Callers for context: `src/backend/requests/mcp.ts` 1259 / 1274 / 1505 / 1514 / 1516 (1514 joins the
prompt and the steers with `\n` before `pinnedServerIds`).

Port notes:
- `pinnedServerIds(prompt: string | undefined)`: `!prompt` treats undefined and `''` the same, so a plain `str` is exact
  here (no LMAPAS-G1 pair needed). `gatewayReason`'s `projectId` does need the pair: `''` is a project id there.
- The regex has no `u` flag and every byte it names is ASCII, so a UTF-8 byte scan finds the same matches as the
  UTF-16 unit scan. The name group `(?:\\[\\\[\]]|[^\\\[\]\n])*` is deterministic (a `\` only starts an escape, the
  other branch takes no `\ [ ] \n`), and `[A-Za-z0-9-]{8,64}\)` likewise, so no backtracking. `matchAll` restart
  rules: a failed start moves one byte on, a match restarts after its `)`.
- `onlyMatch` filters the whole list but reads only the count, so the port stops at the second hit.
- `split(/\r?\n/)`: the port drops the `\r` before a `\n`; after `trim()` this is not observable (CR is trimmed too).
- Engine codes (`McpEngineSet` keys, `ENGINE_IDS` order without agy): codex 0, claude 1, grok 2, opencode 3, kiro 4,
  qwen 5, gemini 6, copilot 7, cursor 8. Scope all 0 / project 1. Reasons: disabled 0, engine-off 1, chat-off 2,
  out-of-scope 3, not-found 4.

## Run

```
python3 bench/l3/mcpgate/run.py --only cases             # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/mcpgate/run.py --only mutants           # root.pruv mutants on rs/rust
python3 bench/l3/mcpgate/run.py --only perf --rounds 9   # M (64 KB prompt / 64 servers) and L (4 MB / 10,000) vs hand
```

`cases` needs Node 26 and the Lair checkout (`git show b90b6c53:...`), or `--lair-copy DIR` holding the two `src/`
files at that commit. Outputs go to `work/` (ignored). Every run also checks the structure (fn names of root.pruv and
hand in file order). The `C` case compares the three constants with the TS literals.

## Known differences (KD)

| row | kind | what | judged by |
|---|---|---|---|
| KD-1 | intent | `trim()` (the blank-line test and the line trim in `firstLineOf`) also strips Unicode white space (NBSP, U+2028, BOM, U+3000, ...); the port trims ASCII white space only. A line of only NBSP is skipped in Lair and kept in the port. | spec.ts (ASCII trim) |
| KD-2 | intent | `toLowerCase()` (3 places in `matchServer`) folds every cased letter (`É`→`é`, `Σ`→`σ`, `İ`→`i̇`); the port folds `A-Z` only. Server labels and model references are ASCII in practice. | spec.ts (A-Z fold) |
| KD-3 | intent | `slice(0, 200)` may cut a surrogate pair and keep the lone high half (EF BF BD once encoded); the port leaves the whole pair out (a `String` holds no lone half). | spec.ts (drops a trailing high surrogate) |

No bug or accident rows.

## Results (2026-12-04)

- Source: 68 lines in 3 pieces match b90b6c53 once each.
- Cases (PC Linux lane): 4297 (C 1, P 1466, M 1320, G 676, F 834; boundary pins + 4000 random, seed 1).
  rs/rust: **0 unexplained differences**; rs/llvm: **0 unexplained differences**. KD judged by spec: 370
  (KD-1 337, KD-2 29, KD-3 4).
- Mutants (rs/rust): 26 of 26 killed: 18 detected by cases, 5 rejected by `ensures`, 2 by `invariant_preserved`, 1 by
  `utf8_boundary`. `scheme_m` (`prompt[e + 2] >= 77`) first survived: no case had `Mcp:`; pins for each scheme letter
  were added. Not used as mutants because equivalent: restarting `matchAll` one byte after the start instead of after
  the match (no mention can start inside one: `@[` cannot sit in a name), and the `\r?` strip (see port notes).
- Structure: 19 fns in root.pruv, 19 in hand, same names in the same order. Diff 0.

### Perf (PC Linux lane, 20 cores, load ~13; 9 rounds, median; ratio = Pruv / hand; allocs per round Pruv/hand)

| lane | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| pinned (`pinned_server_ids`) | 1.010 | 0.992 | 0.971 | 1.020 |
| match (`match_server`, a fold hit on the last label + a unique part) | 0.920 | 0.953 | **1.588** | **3.721** |

Allocs equal everywhere but llvm match (1560/0 per M round = 5 per call, 10/0 per L round). Cause: the LG-LLVM-4 entry
glue rewraps every `&[String]` param into a Pruv header array (`[ptr, len, cap]` per element, a stack array up to 32,
a heap `Vec` above), O(n) per param per call: 5 lists of 10,000 per `match_server` call, about as much work as the
scan itself. Compiler side (gap LMAPAU-P1 below), no workaround in the port.

## Gaps

- LMAPAL-G2: constants as fns.
- LMAPAM-P1: server records as per-field `Vec<String>` columns (no struct list at the entry).
- LMAPAS-G1: `string | undefined` as `(has, value)` for `projectId`.
- LMAPAJ-G1 (`Vec<String>` next to `str` on rs/llvm): closed by LG-LLVM-4; both entries run on rs/llvm.
- LMAPAU-P1 (new): rs/llvm entry glue copies `Vec<String>` headers per call (O(n), heap above 32 elements). Callers
  that pass the same lists repeatedly pay it every time; rs/rust passes `&[String]` as is.

## Contracts

- Constants: `result ==` the TS literal.
- `gateway_reason`: `engines` has 9 slots, `0 <= engine < 9`, `scope` 0|1; not-found / disabled / engine-off pinned by
  their conditions; nothing off and scope all ⇒ -1; scope project without a project ⇒ out-of-scope; result in -1..4.
- `name_end`: -1 or the index of a `]` at or after `i`; a `]` right at `i` is found. `id_end`: -1 or a `)` 8..64 bytes
  on with id bytes between; 8 id bytes then `)` is found.
- `pinned_server_ids`: at most `len / 15` ids (the shortest mention is 15 bytes), none below 15 bytes;
  `@[](mcp:<8 id bytes>)` at the start gives at least one.
- `match_server` / `only_match`: result -1 or a candidate index; no candidates ⇒ -1; with `all` empty and an empty
  reference, one candidate ⇒ 0, two or more ⇒ -1.
- `cut_units` / `first_line_of`: result no longer than the input; all ASCII white space ⇒ empty; printable ASCII of
  1..200 bytes ⇒ kept whole; ASCII longer than the limit ⇒ exactly the limit.
