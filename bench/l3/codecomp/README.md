# codecomp (LMAP-FE): code completion decision half

Port of the decision half of Lair `src/backend/code-completion.ts` at commit `efbc399e` (src/ identical to `67a8cfa4`
and `5ee126a9`): `MAX_LINES`, `MAX_TOKENS`, `hostOf`, `accountCompletionUrl`, `directApiBase`, `FORMATS`,
`readCodeCompletionSetting`, `MARKERS` / `ALL_MARKERS` / `EVERY_MARKER`, `completionBody`, `cleanCompletion`,
`failureText`. Also `PROVIDER_MODEL_NAME` (`src/backend/provider-accounts.ts`) as an exact byte check, and
`validAccountId` + `ID` (`src/backend/accounts.ts`) copied unchanged from bench/l3/acctname (LMAP-CW) with its private
fn `is_hex_lower`.
Not ported (host): `normalizeProviderUrl`, the URL parse behind `hostOf` (`new URL(..).host`, LMAPBE-G1), fetch / abort /
timers / `readBody` / `requestCompletion` / `fetchDirectModels` / `abortCompletion`, `JSON.parse`, `logLine`,
`redactProviderKeys`, `wire`.

- `hand/codecomp.rs`: hand Rust, written first. `root.pruv`: the Pruv port, same 24 fns in the same order (12 pub),
  verified on rs/rust and rs/llvm.
- Codes: format 0 suffix, 1 qwen, 2 codellama, 3 deepseek, 4 starcoder, -1 other; engine in `EngineId` type order (0 codex,
  1 claude, 2 grok, ...); provider kind 0 api-key, 1 custom, 2 local; failure kind 0 connect, 1 status, 2 timeout,
  3 shape, 4 large, 5 redirect.
- Entries: `host_of(parsed, host) -> String`, `account_completion_url(engine, kind, base_url, api_messages) ->
  Result<String, i64>` (Err 1 api-key account, 2 no address, 3 Anthropic-shaped address), `direct_api_base(url) ->
  String` (url is the host's normalized address), `valid_account_id(str) -> bool`, `setting_kind(..host reads of the
  unknown value..) -> i64` (0 undefined, 1 account source, 2 address source), `stop_markers(format) -> Vec<String>`,
  `completion_prompt(format, prefix, suffix) -> String`, `completion_suffix(format, suffix) -> Option<String>` (with
  `stop_markers` and `max_tokens` this is `completionBody` without the model name), `clean_completion(text, format,
  suffix) -> String`, `failure_code(kind, status) -> i64` (message code 0 connect, 1 status 404, 2 status, 3 timeout,
  4 shape, 5 large, 6 redirect; status -1 = none), `max_lines()`, `max_tokens()`.
- `clean_completion`'s exact output is pinned by the judge cases and the mutants, not by its contract: the contract pins
  `len(result) <= len(text)` and empty in, empty out; the private helpers (`index_of`, `trim_end`, `marker`) carry the
  boundary contracts. JS white space (`\s` / `trimStart` / `trimEnd`) is the exact byte-pattern set, so it is not a known
  difference. No known differences: the ports equal Lair on every case.

## Run

```
python3 bench/l3/codecomp/run.py                                     # structure, cases, mutants, perf
python3 bench/l3/codecomp/run.py --only cases|mutants|structure|perf
python3 bench/l3/codecomp/run.py --only cases --lair-copy <dir>      # dir holds the three src/backend files at efbc399e
```

`judge.mjs` cuts the exact Lair lines (run.py checks each cut is a run of lines of the copy), removes the types with
`ts.transpileModule` (the `CompletionFailure` parameter property is refused by Node's strip-only mode; package from env
`LMAPFE_TS`, else `GROK_TS_TRANSPILER`, else the Lair checkout), fakes `wire` and `normalizeProviderUrl`, and prints the
Lair answer and the harness line per case. Cases: fixed boundaries (every marker and near-marker, CR / CRLF / lone CR,
12 / 13 lines, JS white space and non-space look-alikes, suffix first-line hits followed by LF / end / other, model
names at 128 / 129 bytes and odd first bytes, account ids, every engine x kind x base x api) plus 6,000 random (seed 1).
Perf is a smoke only: clean_L one 1 MiB text with the marker 200 bytes from the end, clean_M 10,000 calls over 2 KiB
texts, prompt_L 64 calls with a 192 KiB prefix + 64 KiB suffix.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | clean_L calls=1 | 0.849 (0.804-0.901) | at or under hand |
| rs/rust | clean_M calls=10000 | 0.858 (0.815-0.919) | at or under hand |
| rs/rust | prompt_L calls=64 | 1.004 (0.982-1.022) | noise band (over median) |
| rs/llvm | clean_L calls=1 | 0.700 (0.644-0.710) | at or under hand |
| rs/llvm | clean_M calls=10000 | 0.857 (0.760-0.869) | at or under hand |
| rs/llvm | prompt_L calls=64 | 0.997 (0.973-1.022) | noise band (under median) |
