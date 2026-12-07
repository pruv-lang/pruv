# Attention rows, quiet auto results, notice keys, arg clip

LMAP-TM. Lair `0e7fe6e4b`: `src/backend/attention.ts` (sha256 `b2963b3d…`). `hand/attnrows.rs` and `root.pruv` judge:

- `attention_rows` (`attentionOf`): which rows one chat shows and in which order (checks, terminal, question / elicitation /
  approval, ended result, delegation approvals, delegation applies, failed auto restart, plans, budget, held, browser waits).
  Each row is a `Row` with the row kind, a source position, and the *source* of its request / detail / i18n text as enums
  (`ReqSrc`, `DetailSrc`, `I18nSrc`); `count` is the held count or the apply count, `whole` the approval-card flag.
- `quiet_auto_results` (`quietAutoResults`): kept positions; delivery-only results drop, a schedule round stays only when its
  session is the newest per schedule id (a NaN time never wins and never loses its slot).
- `clip_arg` (`clippedKey`): the 200 UTF-16 unit cut of one argument, a split surrogate pair dropped; `None` when not longer.
- `notice_keys` (`noticeTextI18n` with `NOTICE_TITLE_KEYS` / `NOTICE_DETAIL_KEYS`).
- `ended_kind`, `after_seen`, `approval_whole` (2000 / 1000 UTF-16 units), `approval_detail`, `ended_detail`,
  `delegation_request`, `failed_restart`, `held_pick`: the decisions inside `attentionOf`, each also an entry.

The host keeps every text: `wire` / `wireKo` / the Korean literals, `firstLine`, `promptLine`, `structuredClone`, the
`approval` object copy, `sessionTitle`, `at` values, the AI-owned `livePending`, `openWaits`, `latestEnded`,
`syncConflictAttention`. `firstLine` answers arrive as emptiness flags and `Date.parse` as `Option<i64>` / `Stamp` (`None`,
`Absent` / `Bad` for NaN). Lair's three NaN rules are kept: ended and restart rows use `!seenAt || parse(at) > parse(seenAt)`,
apply rows skip on `seenAt && parse(done) <= parse(seen)`, schedule slots never lose to a NaN.

Hand Rust is the Rust shape: enums, `Vec<Struct>`, `Option`, `usize` positions. Hand walks `usize` / `char` (`c.len_utf16()`
for the 200 / 2000 / 1000 limits); the Pruv entries walk bytes as `u8` / `usize` and count UTF-16 units from the UTF-8 lead
byte (4-byte lead 2, continuation 0, else 1). The surrogate drop of `clippedKey` is the cut at a char boundary
(the cut never lands inside a pair because a 4-byte char counts 2 units at once).

## Run

From this folder in the full Pruv worktree. Default compiler is `pruvc-rs/target/release/pruvc`; `PRUVC_RS`, `RUSTC`,
`CLANG`, `LAIR_REPO` override. The judge needs a Node with `stripTypeScriptTypes`. rs/llvm links through
`tests/llvm_lto.bench_link_args`.

```sh
python3 run.py --only cases
python3 run.py --only mutants
python3 run.py --only structure
python3 run.py --only perf --rounds 5
```

Without the Lair Git repo (the PC) pass `--lair-copy DIR` where `DIR/src/backend/attention.ts` is the pinned file.
The judge cuts the exact Lair lines (20-51, 64-284) from it, checks the sha256, and runs them with fakes for the host
callees (a fake chat carries marker texts so each answer maps to its source enum).
