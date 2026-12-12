# Lair port map (LAIRMAP-1, 2026-12-04)

Every directory under Lair `src/` (lair commit 657ef63e) mapped to its Pruv status. TS lines = all `.ts`/`.tsx`
lines in the directory (`src/` has no `*.test.ts` files). Status values:
- **ported** — a piece exists in `bench/l3/<x>` (or `bench/l0` for L2 functions); "partial" means only the named
  functions, not the directory.
- **planned** — a row or section in `docs/L3_RESTRUCTURE_SPEC.md`, `docs/RUST_SHAPE_RESET.md` or another spec.
- **no plan** — nothing in the docs names it. The last column then proposes the first piece, its dependencies and the
  language features it needs (row ids from `docs/RUST_PARITY_SPEC.md` §4: P2 UTF-16 buffers, P4 loops, P7 consts,
  P8 patterns, P11 owned wrappers / recursive maps, P13 closures (P13-1 LLVM), P17 text, P18a f64 (P18a-1 LLVM)).

Total: 462,371 TS lines. Ported code covers parts of `backend/` (engine import, budget, supervisor, MCP check,
requests), one function of `logic/` and of `shared/`, and `documents/decode.ts` at L2. Everything else has no plan.

## Top-level directories

| Dir | TS lines | Files | What it does | Pruv status |
|---|---:|---:|---|---|
| backend | 132,788 | 484 | Engines, sessions, store, budget, MCP, delegation, import/migrate, transfer | partial (see backend table) |
| renderer | 151,318 | 391 | The whole UI (chat, panels, browser, boards, settings) | L4 direction only: RUST_SHAPE_RESET §9 (Rust UI toolkit, Electron as oracle); no rows |
| desktop | 63,699 | 271 | Electron main: app life, windows/IPC, browser tabs, remote routes, update | no plan |
| shared | 62,402 | 248 | Cross-process contracts, request types, i18n dictionaries (i18n = 42,441) | partial: `request-budget.ts` limits -> `bench/l3/budget/bud_num.pruv`, `bud_charge.pruv` |
| remote | 29,257 | 37 | Device pairing/auth, HTTP+WebSocket requests, file/screen/terminal/changes relay | no plan |
| server | 6,569 | 18 | Headless Node host: backend + remote worker + terminals, service start/stop | no plan |
| web | 4,025 | 18 | Browser client for the remote screen (WebSocket, bridge, history) | no plan |
| logic | 3,519 | 45 | Pure rules shared by backend and UI (records, approvals, theme values) | partial: `records.ts` `threadSlot` -> `bench/l3/req/port/port.pruv:549` |
| host | 2,996 | 15 | Data lock, request gate, remote channel -> local function wiring | no plan |
| documents | 2,276 | 21 | File kind detection, text/table/PDF/image extraction, chunks, index | L2 partial: `decode.ts` `decodeBytes`/`looksBinary` -> `bench/l0/decode_bytes.pruv` (G6B_SPEC) |
| terminal | 1,488 | 6 | PTY + screen model, snapshots and output to local/remote subscribers | no plan |
| screen | 788 | 2 | H.264 encode of screen frames, frame drop by send credit | no plan |
| cli | 502 | 1 | `lair` command: parse args, one-line request over the local socket, start app | no plan |
| capture | 501 | 4 | Still-region crop and recording bar control | no plan |
| dialog | 122 | 2 | Message box: one answer index for click/Enter/Escape | no plan |
| speech | 121 | 1 | Whisper context reuse, serial PCM transcription | no plan |
| native | 0 | 0 | Native helpers (no TS) | nothing to port in TS |

## backend in detail (top-level files 95,242 lines, grouped)

| Part | TS lines | Pruv status | First piece / deps / features (no-plan rows) |
|---|---:|---|---|
| engines, accounts, sessions (top files) | (in 95,242) | partial: `engine-import.ts` source lookup/branch/errors -> `bench/l3/entry`, `bench/l3/lib/entry_api.pruv` (ENGINE_IMPORT_ENTRY_SPEC §1) | engine runners themselves: process spawn + async, no row yet |
| request budget (`request-budget.ts`) | (in 95,242) | ported: `bench/l3/budget` (REQUEST_BUDGET_SPEC, L3_RESTRUCTURE_SPEC §2/§6); M12 reshape blocked on P11, P13-2 | — |
| command supervisor (`command-supervisor.ts`) | (in 95,242) | ported: `bench/l3/supervisor` (COMMAND_SUPERVISOR_SPEC §1) | — |
| MCP (`mcp-client.ts`) | (in 95,242) | partial: stdio `checkMcp` -> `bench/l3/mcp` (MCP_CHECK_SPEC); HTTP/OAuth/app approvals no plan | — |
| store, backup, sync (`store-*.ts`) | (in 95,242) | no plan | `store-tags.ts` color->tag decision; session/settings JSON (bench/l3/json), map P11 |
| project files, workspace, git | (in 95,242) | no plan | `workspace-scan.ts` `listable`: relative paths, OS separators, ignore list; P4 |
| acp | 1,141 | no plan | `local-state.ts` provider snapshot; `shared/contracts` view types; owned Vec + host state (P12 done on Rust) |
| delegation | 2,716 | no plan | `capabilities.ts` `effectiveCapabilities`: enums, result struct, consts P7 |
| engine-import | 2,031 | ported: claude/codex/grok/opencode/qwen readers -> `bench/l3/{claude,codex,grok,opencode,qwen}`; `bound.ts` -> `bench/l3/entry` | — |
| inputs | 3,343 | no plan (ENGINE_IMPORT_REQUEST_SPEC §2.3 excludes input checks) | `common.ts` `validEffort`: string type check, UTF-16 length 1..40 (P2) |
| migrate | 8,110 | no plan | `memory-split.ts` `clip`: UTF-16 clip without a lone high surrogate (P2) |
| project-relocate | 1,056 | no plan | `map.ts` path rewrite: `withinPath`, OS `relative`/`join`, NFC; pass paths instead of a returned closure (avoids P13) |
| requests | 14,590 | partial: `engine-import.ts` `sources`/`list`/`open` -> `bench/l3/req` (M2-M4, REQ-PORT-3); LLVM blocked (REQ-LLVM-1) | — |
| settings-compare | 253 | no plan | `keys.ts` bool/enum readers: key tables P7, `Option` |
| system-resources | 1,258 | no plan | `sample.ts` CPU ratio from two cumulative samples: `Option`, f64 P18a (Rust only; LLVM P18a-1) |
| transfer | 3,048 | no plan | `schema.ts` file-name check: reserved names, trailing space, separators, UTF-16 length (P2), per-OS basename |

## No-plan directories outside backend: proposed first pieces

| Dir / part | First piece | Depends on | Features |
|---|---|---|---|
| host | `guest-page-number.ts` `guestPageNumberOf` (integer in 1..2,147,483,647) | none (used by request gate and file watch) | int check on a host value, P7 const, `Option` |
| server | `service-unit.ts` `serializeExecStart` (systemd quoting) | none | P4 string walk, error result |
| cli | `lair.ts` argument parse | `shared/cli-door` command table, i18n error keys | P4, P7 tables, duplicate-option map (P11 for struct values) |
| documents (rest) | `kinds.ts` extension -> `DocKind` | none | enum, P7 table, last path component |
| desktop (app life) | `quit-wait.ts` quit result decision | app state, virtual clock | enums, P8 |
| desktop/browser | `zoom.ts` zoom steps and layout | `shared/preview-tab.ts` steps | P7 arrays, f64 P18a |
| desktop/remote-routes | `tunnels.ts` retry interval choice | retry count table, 45 tunnel codes (`RemoteCloudflareCode`, incl. `busy`, `guest-mode`, `failed`; not 42) | P3, P7 |
| desktop/secure-desktop | `keymap.ts` `secureKey` | DOM key strings | P7 table, `Option` |
| desktop/targets | `window-registry.ts` last-focused window | page id/target/focus order | map P11, P4 |
| desktop/theme | `targets.ts` target ref check | `shared/theme-catalog.ts`, `logic/theme-values.ts` | enums, string compare (P8) |
| desktop/transfer | `settings-compare.ts` link/feature/permission decision | `shared/requests/settings-compare.ts` | enums, `Result` (P8, P11) |
| desktop/update | `asset-keys.ts` asset/executable name allow table | platform, arch | P7, enums |
| remote | `changed-pacer.ts` first-now / last-held per key | timer events, send function | map + callback (P11, P13; P13-1 on LLVM) |
| shared/i18n | `core.ts` preferred-language choice | string list | P4 prefix compare (dictionaries are data, not code) |
| shared/requests | `answer-detail.ts` three levels | none | enum, P7 |
| web | `session-history.ts` history entry read | `renderer/session-history.ts` cursor values | records, `Option` (P11) |
| terminal | `process-id.ts` Linux start marker from `/proc/<pid>/stat` | none | reverse search, split, `Option` |
| capture | `overlay.ts` selection clamp and pixel scale | frame size, `shared/board-video.ts` | f64 P18a, rounding |
| screen | `capture.ts` frame drop / next keyframe | `remote/screen-protocol.ts` credit | ints and bools only |
| dialog | `message-box.ts` single-answer rule | default/cancel index | ints, P8 |
| speech | `index.ts:72` audio window choice (`750` vs `0` by PCM length and fast-window support) | none | integer arithmetic, P7 |

## Port bundles done

LMAP-A pure guards (host, speech, dialog, documents), LMAP-B UTF-16 input checks (inputs, migrate, transfer),
LMAP-C paths (workspace-scan, project-relocate, terminal), LMAP-D tables and decisions (delegation capabilities,
settings-compare keys, update asset keys, remote-routes tunnels) and LMAP-E text out (server service unit, cli args)
are ported. Their language gaps are deduped in `work/lgapplan/GAPS.md` (LG-1..LG-26) and ordered into language
bundles in `work/lgapplan/ORDER.md`.

## Next 5 port bundles (proposal)

Rule from RUST_SHAPE_RESET §1/§7: each piece starts from hand Rust, ports with the same structure, and is measured only
at 0 structure differences. The pieces below come from the unplanned directories above and avoid the open gaps
(GAPS.md LG ids) where they can; where a piece touches one, the note says which cell waits.

| # | Bundle | Pieces | Why this order / open gaps |
|---|---|---|---|
| 1 | LMAP-F f64 geometry | `desktop/browser/zoom.ts` `zoomLayout`/`stepZoom`, `capture/overlay.ts` selection clamp and pixel scale, `system-resources/sample.ts` CPU ratio | f64 now runs on both back ends (SD-LANG-37/38). Only the `zoomLayout(target: number or null)` LLVM cell waits on LG-26 (`Option<f64>` at an entry); keep f64 out of enum payloads at entries. Rounding needs no floor if inputs are kept >= 0 (LG-20). |
| 2 | LMAP-G desktop keys and quit | `desktop/secure-desktop/keymap.ts` `secureKey`, `desktop/quit-wait.ts` quit result decision | Byte-loop table plus prefix ranges (LMAP-D form) and enum decisions; result is a scalar record or `Option` of ints, so no open gap. |
| 3 | LMAP-H small shared decisions | `shared/requests/answer-detail.ts`, `shared/i18n/core.ts` preferred language, `desktop/theme/targets.ts` target ref check | Enums, P7 and prefix compares. The language list is a `Vec<String>` input (LG-13): use the LMAP-E joined `str` + ends driver form. |
| 4 | LMAP-I screen and web reads | `screen/capture.ts` frame drop / next keyframe, `web/session-history.ts` history entry read | Ints and bools only; the history read returns a record of ints and an `Option`, no owned text out (avoids LG-11). |
| 5 | LMAP-J desktop transfer and targets | `desktop/transfer/settings-compare.ts` link/feature/permission decision, `desktop/targets/window-registry.ts` last-focused window | Enum `Result` with a scalar `Ok` (avoids LG-11). Ported (bench/l3/transfer, re-ported by LMAP-AAE at Lair dc75b4738); the registry keys are all numbers, so no string-keyed map is needed. |

After these, `remote/changed-pacer.ts` needs P13 closures on LLVM (ORDER L-9/L-10). `backend/store-tags.ts` is a DB
migration and stays in JS. The renderer stays with L4.
