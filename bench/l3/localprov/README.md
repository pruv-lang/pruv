# LMAP-EK — local model providers (Lair `local-providers.ts`)

Lair commit `590e20c4`.

| Piece | Lair file:line | Here |
|---|---|---|
| `positive` | `src/backend/local-providers.ts:6` | `pub fn positive(safe_int, v) -> i64` (0 = undefined; the host passes `Number.isSafeInteger`) |
| `LOCAL_PROVIDER_KINDS.includes` | `:19`, `src/shared/engine-model.ts:29` | `pub fn kind_code(raw) -> i64` (0 ollama, 1 lmstudio, 2 llamacpp, -1) |
| `normalizeLocalProviderSettings`, list checks | `:12`–`:14` | `pub fn provider_list_code(is_null, is_array, n)` (0 go on, 1 null, 2 settingsList, 3 max8) |
| id rule `/^[a-z0-9-]{1,24}$/` | `:18` | `pub fn id_ok(id)` + `fn id_byte` |
| `url.protocol`, `url.pathname` | `:22` | `pub fn protocol_code(p)`, `pub fn path_ok(p)` |
| address rule (`[?#]`, `^https?://[^/]*@` i) | `:22`–`:23` | `pub fn base_url_ok(raw, protocol, parts_empty, path_good)` + `fn userinfo_at`, `fn byte_ci` |
| the entries walk (`seen`, the four refusals) | `:15`–`:26` | `pub fn provider_entries_code(..) -> i64` (`index * 8 + code`, 0 kept) + `fn seen_before` |
| `` `lair-${setting.id}/${name}` `` | `:92` | `pub fn engine_model(id, name) -> String` |
| model name per kind | `:101`, `:114`, `:123` | `pub fn model_name_pick(kind, ..) -> i64` (0 first, 1 second, -1 skip) |
| `ps.find(..)` | `:104` | `pub fn running_index(ps_names, ps_models, name) -> i64` |
| `capabilities.includes('tools')` | `:106` | `pub fn tools_code(is_array, caps) -> i64` (-1 absent, 0, 1) |
| v1 → v0 fallback `[404, 405, 501]` | `:111` | `pub fn lmstudio_fallback(status) -> bool` |
| embedding skip | `:113` | `pub fn lmstudio_skip(type) -> bool` |
| loaded instance context | `:117` | `pub fn lmstudio_context(v1, contexts) -> i64` |
| `contextSource` | `:105`, `:118`, `:124` | `pub fn context_source(kind, context) -> i64` (0 unknown, 1 model, 2 loaded, 3 server) |
| view state (catch) | `:86`–`:87`, `:126`–`:133` | `pub fn view_state(enabled, failed, unreachable) -> i64` (0 ok, 1 unreachable, 2 error) |
| `opencodeProviderConfig` | `:138`–`:142` | `pub fn opencode_views(enabled, states) -> Vec<i64>`, `pub fn provider_key(id)`, `pub fn provider_name(kind)`, `pub fn opencode_base_url(base)`, `pub fn opencode_output(context)` |
| `localModelInfo` | `:143`–`:146` | `pub fn model_info_index(engine_models, asked) -> i64` |

Not ported (the host's): `request` (fetch, abort, timeout, size limit, JSON parse), `listOllamaLoaded`,
`unloadOllamaModel`, `Promise.all`, the `WireError` texts and keys, `new URL` (LMAPBE-G1), the JSON reads (`object`,
`array`, `modelList`), building the views and the opencode JSON object (`Object.fromEntries`: a repeated key keeps its
first position and takes the last value). The two `local-context.ts` callees are host params: `contextWarnOf` (the
judge's prelude gives no warning) and `ollamaShowContexts` (max / set contexts of an /api/show answer).

Files: `hand/localprov.rs` (hand Rust, written first), `root.pruv` (the port, same pub fns in the same order),
`harness.rs` (the host: `norm!` reads a settings value, `check!` walks each provider's requests in the TS order and
calls the fns between them; perf), `judge.mjs` (Node judge on the exact Lair lines), `run.py` (runner), `pruv.json`.

## Entries

Settings (`norm`): the host passes `is_null` (`== null`), `is_array`, the length, and per entry (a non-object entry is
`{}`): the id text ("" for a non-string), the kind code (-1 for a non-string), 1 when `enabled` is a boolean, 1 when the
string `baseUrl` parsed, the parsed protocol code, 1 when username / password / search / hash are all empty, `path_ok`
of the pathname, and the raw `baseUrl`. The first refusal maps to its wire key; a kept list is built by the host
(`url.origin`).

Providers (`check`): each request outcome is 0 ok, -1 unreachable (fetch threw), -2 other error (unreadable body or not
a JSON object), or the HTTP status. The host stops at the first failed request in the TS order (ollama: version, tags,
tags must be an array, ps, then one show per named tag; lmstudio: v1, then v0 when `lmstudio_fallback`, then the list
`models ?? data` must be an array; llamacpp: models, `data` must be an array, props). Number fields come as
(`Number.isSafeInteger`, value) and go through `positive`.

## Contracts (pinned boundaries)

`positive`, `provider_list_code`, `id_ok`, `path_ok`, `lmstudio_fallback`, `context_source`, `view_state` are fully
specified (`result ==` / both directions). `kind_code` -1..2 with the byte length of each kind and -1 outside 6..8
bytes; `protocol_code` 0..2 with lengths 5 / 6. `base_url_ok`: true only with protocol 1 / 2, empty parts, a good path
and no `?` / `#` byte; true when those hold and there is no `@` byte; false for `http://@..`. `provider_entries_code`:
0 or `index * 8 + 1..4` with the index in range; 0 means every entry has a kind, a boolean `enabled` and a parsed URL;
code 2 / 3 name the failing field. `model_name_pick`: -1..1, 0 only for a non-empty string first, 1 only for a non-empty
string second (never for llamacpp), and the three picks that must happen. `tools_code`: -1 iff not an array, 0 for an
empty array. `lmstudio_context`: >= 0; a result > 0 needs v1 and every context equal to it; all equal positive contexts
with v1 give the first. `lmstudio_skip`: true only at 9 / 10 bytes. `opencode_views`: at most one index per view, all
when every view is enabled and ok. Builders: result lengths (`engine_model` +6, `provider_key` +5,
`opencode_base_url` +3, `provider_name` 13 / 16). `opencode_output`: `min(context / 4, 16384)`. `running_index` and
`model_info_index`: in range (elements of a `Vec<String>` param cannot be read in contracts, LMAPDK-C1; dedup and
first-match facts are held by cases + mutants, LMAPDT-G2).

## Intent / bug / accident

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | ollama `tag.name === ''` (a string) is used as the name and skipped; no fallback to `tag.model` | kept | accident, kept |
| KD-2 | lmstudio `key` present but not a string: `key ?? id` keeps it and the item is skipped; no fallback to `id` | kept | accident, kept |
| KD-3 | a raw URL with leading white space or backslashes (` http://@h`, `http:\\@h`) parses to an empty userinfo and the anchored `@` regex misses it: accepted | kept (`base_url_ok` reads the raw bytes as the regex does) | accident, kept |
| — | max / set contexts from `ollamaShowContexts` are not passed through `positive` | kept (host param) | intent |
| — | a disabled provider is `ok` with no requests and is left out of opencode | kept | intent |
| — | a repeated id or model name: `Object.fromEntries` keeps the first position, last value | kept (host) | intent |

spec.ts is lair.ts (every KD row is kept), so the judge's spec column equals the TS column; run.py fails if they ever
differ and prints how many cases hit each KD row.

## How to run

```
PRUVC_RS=<pruvc> python3 bench/l3/localprov/run.py                  # cases, mutants, perf (needs /Users/spica4345/Projects/lair at 590e20c4)
PRUVC_RS=<pruvc> python3 bench/l3/localprov/run.py --only cases     # or mutants / perf
python3 bench/l3/localprov/run.py --random 4000                     # random cases (default 20000, half settings, half providers)
python3 bench/l3/localprov/run.py --lair-copy DIR                   # DIR/src/{backend/local-providers.ts,shared/engine-model.ts} at 590e20c4
```

The judge transpiles the TS with the typescript package (env `LMAPEK_TS`, default the Lair checkout's
`node_modules/typescript`): the file has a parameter property (`HttpFailure`, line 30) that Node's strip-only mode
refuses. On the PC Linux lane use `work/gate/linuxrun.sh` with `--lair-copy` and `LMAPEK_TS` (exit 90–93 = no lane,
run on the Mac). run.py asserts the three import lines, lines 5-146 and engine-model.ts line 29 at 590e20c4, writes
`work/lair/lair.ts` (prelude + those lines) and `spec.ts`, builds rs/rust and rs/llvm, and compares every case line of
hand and Pruv against the judge. Perf is a smoke run on a loaded machine (README of the batch: smoke only).

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | provider_entries_code L calls 100000 | 1.050 (1.042-1.075) | over hand in every run |
| rs/rust | base_url_ok L calls 100000 | 0.967 (0.957-1.346) | noise band (under median) |
| rs/rust | model_info_index M calls 1000 | 1.189 (1.172-1.204) | over hand in every run |
| rs/rust | model_info_index L calls 10000 | 1.205 (1.202-1.212) | over hand in every run |
| rs/llvm | provider_entries_code L calls 100000 | 0.977 (0.972-0.998) | at or under hand |
| rs/llvm | base_url_ok L calls 100000 | 1.122 (1.096-1.128) | over hand in every run |
| rs/llvm | model_info_index M calls 1000 | 1.334 (1.315-1.347) | over hand in every run |
| rs/llvm | model_info_index L calls 10000 | 1.329 (1.325-1.342) | over hand in every run |
