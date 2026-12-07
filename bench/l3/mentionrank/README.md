# LMAP-SX · mentionrank

Pure port of the `@` candidate ranking in `src/renderer/mention.ts` from Lair commit `6fc47362c` (read-only source). Base: Pruv `59e1162c`.

## Step 0 · design

- The host passes lookups as typed row vectors. Scores are `Option<i64>`, times are parsed milliseconds, and fallback titles are translated by the host.
- Candidates are sorted with a stable comparison sort (`sort_by` shape) and the result Vec is built in order. A negative limit uses the same end position as Lair's `slice(0, limit)`.
- A tab path is the first non-empty of title, host, URL. The MCP login verdict is `mcp_login` copied unchanged from [mentionnote](../mentionnote/).
- Kinds are enums. Hidden settings are a boolean record; "all" is `PickRow.all`.
- Strings cross the boundary as UTF-8. The hand Rust walks bytes as `u8`/`usize` and never widens them to `i64`.

Entries: chat, tab and MCP ranking, row-kind verdict, available pick rows. Chat id presence and kind presence are flags (LMAPPLAN93-G1, LMAPSC-G1); "all" is a `PickRow` (LMAPRM-G1). On the LLVM ABI the auth state is an enum with `Auth::NoAuth`, converted to `Option<AuthState>` just before the existing `mcp_login` call. `TabItem` holds the tab fields directly.

The oracle is Lair's own code: Node checks the SHA-256 of lines 54, 57–59, 67–71, 74–80, 86–101, 104–111, 181–185 of `mention.ts`, then runs it. Host stubs supply scores and lookups computed by [searchmatch](../searchmatch/).

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang (`PRUVC_RS`, `RUSTC`, `PRUV_CLANG` if needed). Lair defaults to `~/Projects/lair` (`LAIR_REPO`) or `--lair-copy DIR` holding `src/renderer/mention.ts` at the pinned commit.

```sh
python3 bench/l3/mentionrank/run.py --only cases --seed 1 --random 10000
python3 bench/l3/mentionrank/run.py --only mutants
python3 bench/l3/mentionrank/run.py --smoke
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS for chat S/M (up to 5,000 rows), tab S (500) and MCP S (64), input generation and consumption included, with the ratio to hand Rust. The rs/llvm chat and tab cells are off-gate because of per-call record-Vec validation (GAPFIX-3C / LMAPRV-P1 / GAPFIX3C-N1).
