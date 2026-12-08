# Provider config benchmark (LMAP-UN)

The Pruv and hand Rust ports implement the pure part of Lair
`src/backend/provider-accounts.ts` at `b5bfc4fc3` plus `local-context.ts` lines 8-70:
URL planning and finalization (`url_pre`, `url_out`), local path and context
formulas, the models verdict, head and config building (`build_refusal`,
`build_head`, `read_head`), kind text, model-id and name picking, `tomlString`,
the Claude env, Codex and Grok config preparation, and the models URL.

Host facts replace untyped JS and the WHATWG `new URL` parse (LMAPBE-G1), the
`typeof` checks on stored values, and the sha256 `grokModelId`. The judge runs
exact Lair source cuts (22 consecutive cuts) and supplies the URL facts and the
decoded values to the harness. `Result<Config{Vec<String>}>` and `Result<Head>`
are refused shapes, so the public API uses `build_refusal` + `build_head` +
`read_head` instead (NOTES: GAPFIX-13 follow-up).

The context is a count in `1..=2^48`. Both sides cap it there, so the formulas stay
exact in `i64` and in JS doubles.

Packets are `spec<TAB>lair<TAB>packet` lines. Packet fields are `x<hex>` text, with
`-` for None. `parts` rows check the URL facts the judge derives from the Lair URL
stub; they exercise the spec lane only.

From this directory, with Node 22.13 or later:

```sh
node judge.mjs
python3 run.py --only structure
python3 run.py --only cases --seed 1 --random 3000
python3 run.py --only mutants
python3 run.py --only perf --rounds 9 [--cells toml_M,grok_M]
```

Set `LAIR_REPO` for the pinned Git source or pass `--lair-copy DIR` with the two
pinned files at their original relative paths. Set `PRUVC_RS` to the pruvc binary.
Build output and packets go under `work/`. Use the Linux lane for per-lane max RSS.

The perf lanes keep the host-fact and adapter conversions inside the timed region
for both hand and Pruv, so a cell measures the whole call.

- Total cases: 16416 (url 360, local 329, models 369, build 4966, read 4966, parts 800, names 277, toml 278, claude 947, codex 992, grok 1100, murl 475, host 239, ids 318; seed 1, 3000 random)
- Unexplained differences on rs/rust: 0
- Unexplained differences on rs/llvm: 0
- Mutants killed: 48/48 (6 by the compiler, 42 by cases)
- Structure diff vs hand: 0 (16 public signatures)
