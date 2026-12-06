# riskgate (LMAP-NX)

Pure verdicts of Lair `src/desktop/browser/risk-gate.ts` (265 lines, Lair commit 54e1878a). The CDP calls, the risk scan, the
token store, the dialog / upload plumbing and every `await` stay on the host.

## Pieces
- `gate_early` / `gate_pass` — the async early ladder of `riskGate` as flag-based codes (0 run, 1 stale, 2 ask, 3 go on).
- `uses_ref`, `frame_pick`, `url_present` — frame choice and url presence (`frameAt.origin === null || !isLocalUrl`).
- `gate_final` / `upload_final` — post-risk ladders (takeover / user turn / human / matched / covered).
- `target_signature_text`, `token_frame_text` — the `JSON`-free signature and frame-token texts.
- `upload_copies_text` — the `JSON.stringify` of the copied-files triples as one escape byte loop (`json_string`).

## Run
`python3 bench/l3/riskgate/run.py --lair-copy bench/l3/riskgate/lair-copy [--perf --rounds 3]` (Node judge runs the real `createRiskGate`
with fakes, hand Rust, Pruv rs/rust and rs/llvm, 14 mutants). `lair-copy/` holds the pinned TS file.
