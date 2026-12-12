# Lair job map

P0 has not measured these jobs inside Lair yet. The numbers identify candidates, not ranks.
Measure elapsed time and peak memory on representative inputs in the current app. Record the input, platform,
observed result and workload boundary with each measurement, then fix the ranking. Include chat import in that
ranking and wire its completed pieces first in P1. The whole backend and UI come later. Renderer work (including
`marked` and `highlight.js`) is out of scope.

| ID | Whole job | Current Lair source and dependencies | Pruv implementation options via G6b trusted adapters | Status |
|---|---|---|---|---|
| 1 | Document reading | Under `src/documents/`: `docx.ts` (mammoth), `sheets.ts` (read-excel-file, papaparse), `image-shrink.ts` and `clip-sheet.ts` (jpeg-js), `pdf.ts` (pdfjs-dist) | quick-xml and zip for DOCX, calamine and csv for sheets, zune-jpeg or image for images, pdfium for PDF. Reuse splitText, docxParts, rowPieces and the ZIP expansion check from `bench/l0/` and `bridge/node/`. | P0 unmeasured |
| 2 | OCR | `src/documents/ocr.ts` (tesseract.js WASM) | Native Tesseract or ocrs | P0 unmeasured |
| 3 | Backend terminal parsing | `src/terminal/model-worker.ts` (@xterm/headless) | alacritty_terminal or vte | P0 unmeasured |
| 4 | Chat import | `src/backend/requests/engine-import.ts`, `src/backend/engine-import.ts` and `src/backend/engine-import/{claude,qwen,codex,grok,opencode,bound,plan,tail}.ts` | Existing Pruv pieces below and their hosts. No new crate required by the plan. | P0 unmeasured, first wiring |
| 5 | Checkpoint, backup and file scan | Under `src/backend/`: `checkpoints.ts`, `checkpoint-turn.ts`, `backup.ts`, `backup-check-worker.ts`, `project-files.ts`, `migrate/work-scan.ts` | ignore, blake3, notify. Preserve the hash algorithm wherever stored data depends on it. | P0 unmeasured |

## Candidate 4 boundaries

Start at the request handler and include discovery, routing, the selected engine, external work and delivery of
the result. Measure the complete operation, including crossings. A fixture run or isolated parser speedup cannot
establish the ship criterion.

| Piece ID | Existing implementation under `bench/l3/` | Role |
|---|---|---|
| L3-1 | `claude/` | Claude JSONL windows and turns |
| L3-2 | `supervisor/` | Command supervision, a supporting piece |
| L3-3 | `mcp/` | MCP stdio checks, a supporting piece |
| L3-4 | `qwen/` | Qwen windows and parent chains |
| L3-5 | `codex/` | Codex app-server list and read |
| L3-6 | `grok/` | Grok history, copy and ACP load check |
| L3-7 | `opencode/` | OpenCode list, rows and read |
| L3-8 | `entry/` | Shared discovery and dispatch |
| L3-9 | `req/` | Sources, list and open request handlers |

These pieces are implemented, not wired. Supporting pieces need not run on every import.

## From ranking to release

- P1 must land in the first round. Package the Rust backend (C1) native module or separate executable inside
  Lair, sign it together with the app and replace the TS path directly. Pruv is always used when the artifact is
  present (no setting, switch or opt-in screen). TS runs only when the artifact is missing, its version does not
  match or the run fails.
- P2+ replaces one job per round. Measure before and after, wire the qualifying job and ship in the next release.
  The porting track requires faster execution than the current Lair JS/TS and oracle semantic equality.
  List known differences with their triggers and expected outcomes. Preserve bytes only where a consumer
  requires that representation. Direct LLVM stays off the ship path until it catches up.
- The language track continues against [hand Rust using the same crates](RUST_SHAPE_RESET.md).
  Prioritize current blockers and remeasured slow cells in the [queue and ledger](L3_RESTRUCTURE_SPEC.md).
  The 1.0x floor governs language work independently of release.
