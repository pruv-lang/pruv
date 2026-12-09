# Phone chat-more projections (phonemore)

Status: LMAP-XB done (5006 cases, 0 unexplained differences on rs/rust and rs/llvm, 12 KD-1 rows; 69/69 mutants killed). Notes: `work/lmapxb/NOTES.md` (not in git). Smoke perf only: agents-S 1.90x / 1.92x, agents-M 1.47x / 1.26x, budget-S 1.26x / 0.88x, refs-M 1.19x / 1.11x (rs/rust / rs/llvm), GAPS LMAPXB-P1/P2.

Pinned Lair commit `dc75b4738`, files `src/remote/phone-chat-more.ts` (`put` 20-22, `respondFields` 78-85, `sendRequestId` 91-93, `nativeAgentsOf` 100-110, `autoApprovalOf` 116-121, `chatRefsOf` 124-133, `syncViewOf` 136-143, `lastCanceledOf` 146-151, `budgetViewOf` 157-169) and `src/logic/budget-display.ts` (`budgetShownMinutes` 19-23, `budgetDisplayParts` 30-50; unchanged from the budgetvoice pin 8bd72631). The judge checks the sha256 sums and runs the exact lines as Lair (types stripped with `stripTypeScriptTypes`).

| Port | Source |
| --- | --- |
| `native_agents_of`, `auto_approval_of`, `chat_refs_of`, `sync_view_of`, `last_canceled_of`, `respond_fields` | phone-chat-more.ts, one pass writing the `JSON.stringify` text, keys in the TS write order |
| `budget_view_of(b, now) -> Option<String>` | 157-169; a closed budget is `None` (undefined in Lair); parts as `PartKind` enum from budget-display.ts |
| `use_wait_id(has_wait, more) -> bool` | 91-93; the host picks the text (a borrowed text from two params is not an accepted shape, GAPS LMAPXB-G1) |
| private `shown_minutes` | `budget_shown_minutes` of `bench/l3/budgetvoice` with `mod isotime;` (`--lib bench/l3/lib`) |
| JSON writer (`push_escaped`, `lit`, `text_val`, `uint_val`, `put`, `put_or_null`) | copied from `bench/l3/phonerow` |

Host (not ported): every async function, `NO_MORE`, `approvalBaseOf` (the host passes the six `Base` fields), `if (!sync) return undefined`, the `waitId` text pick.

## Known differences

KD-1: `activeSince` forms that `Date.parse` accepts but the ISO reader rejects. The spec lane is the `isoParse` reading; those rows are tagged `KD-1`. Nothing else differs.

```sh
cd bench/l3/phonemore
python3 run.py --rounds 5
```

Without `--lair-copy` the judge reads the pinned files with `git show dc75b4738:<path>` from `~/Projects/lair` (set `LAIR_REPO` to move it). `--only structure|cases|mutants|perf`; `PRUVC_RS` / `CLANG` select a compiler. Smoke perf cells: `agents-S` (1 agent, 1e6), `agents-M` (20 agents, 1e5), `budget-S` (open budget, 1e6), `refs-M` (50 refs, 1e5).
