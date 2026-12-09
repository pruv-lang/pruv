# actsent (LMAP-WG)

App-action sender, lean result and merge-guide helpers from Lair `3a86c2288` (`/Users/spica4345/Projects/lair`):

| Piece | Lair lines |
|---|---|
| `read_sent_from` | src/backend/app-actions.ts `ID` 243, `isRecord` 299, `readRoot` 326-337, `readSentFrom` 339-352, src/shared/core-types.ts `REMOTE_AI_TITLE_MAX` 33 |
| `unattended_screen` | app-actions.ts `deliveryOnly` 365-367, `unattendedScreen` 370-372 |
| `lean_result_of` | app-actions.ts `LEAN` 384, `leanResultOf` 416-420 |
| `limited_with_merge_next_step` | app-actions.ts `clipBytes` 756-760, `limited` 766-777, `limitedWithMergeNextStep` 857-860 |
| `saw_external` | app-actions.ts `sawExternal` 871-875 |
| `outcome_detail_i18n` | app-actions.ts `outcomeDetailI18n` 952-955, src/shared/i18n/wire.ts `isWireText` 39-46 |

run.py pins every range by sha256. Host stubs: `mergeGuide(language)` returns its argument (the case passes the guide
text) and `redact` is the identity; the port takes the already redacted guide text.

Not ported (host): `mergeGuide`'s text table, `redact`, `maskSecrets`, the action dispatch that calls these helpers,
`sameSentFrom`. bench/l3/endqueuejudge takes the host's delivery-only flag, so `deliveryOnly` is first ported here.

## Shape

- `read_sent_from(text) -> Option<SentFrom>`; hand `enum SentFrom { Ai { session_id, turn_id, session_title: Option<String>,
  chain_id, chain_count: usize, root: Root }, Root(Root) }`, `enum Root { Local { scheduled, remote_run }, Remote {
  device_id, device_name: Option<String>, ai: Option<RemoteAi { session_title: Option<String> }> } }`.
- `unattended_screen(&Turn) / saw_external(&Turn) -> bool`, `Turn { approvals: Vec<Approval { kind: ApprovalKind,
  status: ApprovalStatus }>, steps: Vec<BrowserStep { no_image: Option<NoImage> }>, activity: Vec<Activity { kind:
  ActivityKind }>, has_delivery, prompt: String, attachment_count: usize, steers: Vec<Steer { delivery_count: usize }> }`;
  the enums follow the TS unions' declaration order.
- `lean_result_of(text) -> LeanOut { Same, Lean(String) }` (`Same`: the value is returned as is).
- `limited_with_merge_next_step(value, bytes: usize, extra, guide, attach) -> String`: `value` is the JSON text,
  `extra` the member text of the extra record (`"k":v,...` without braces).
- `outcome_detail_i18n(text) -> Option<String>`: the `messageI18n` JSON text.
- JSON in: one tape read (hand: the jsonkeep `Node` tape; Pruv: pkgs/json); member lookup keeps the last of repeated
  keys. IDs and the chain count are tested on the raw token (canonical text, KD-2); outputs copy raw member text.

Flattened in Pruv (2 spots): `read_root` / `read_sent_from` return one `SentFlat { via, .., root_via, .. }` record where
hand has the nested `SentFrom` / `Root` enums (the enum result is refused: LMAPPLAN106-G1 / G2, LMAPPLAN115-G1; the
flat record is the work/lmapplan115 g1h shape). Same values; the harness converts the hand enum to the flat record.

Copied read-only: jsonkeep (LMAP-VP) `limited` / `clip_bytes` / `four_fifths` / string writer and tape walk via
ghreview (LMAP-WF, `db8215e3`), ghwatch (LMAP-VB) `space_width` / `trim_start` / `units_over`, phonequeue (LMAP-VZ)
wire-text rules (`isWireText`).

## Known differences (spec judge in judge.mjs)

- KD-1 the port writes `{ ok: true, ...(sessionId), ...rest }` and `{ ...JSON.parse(text), nextStep }` members in its
  own order (a repeated `ok` / `sessionId` / `nextStep` is written twice); the judge asserts the spec text equals JS
  after `JSON.parse` and counts such cases.
- KD-2 the input is `JSON.stringify` text: canonical numbers (no `1.0` / `1e3` below 1e21) and no needless escapes, so
  the ID regex and `Number.isInteger` run on the raw token.
- KD-3 nesting within the pkgs/json limit and input under 16 MiB.
- KD-4 no lone surrogate in any text (UTF-8 `str`).
- KD-5 `extra` has no `ok` / `truncated` / `preview` / integer-like key, and an attached merge never spreads a string or
  an array (`limited` keeps only records then).

## Run

```
python3 bench/l3/actsent/run.py [--lair-copy DIR] [--seed 1 --random 10000] [--only cases|mutants|perf] [--k 3 --rounds 3]
```

`--lair-copy DIR` holds `src/backend/app-actions.ts`, `src/shared/core-types.ts` and `src/shared/i18n/wire.ts` from
`3a86c2288` when no Lair checkout is at `$LAIR_REPO` (default `~/Projects/lair`).

## Smoke

PC Linux, linuxrun slot 1, K=3 x 3 rounds, full run (cases + mutants + smoke):

| cell | rs/rust | rs/llvm | note |
|---|---|---|---|
| read_sent_from S | 1.319x | 1.351x | allocs equal; peak heap 1.45x, tape record (LMAPWG-P1, M1) |
| lean_result_of M | 1.300x | 1.263x | allocs 10 vs 13 per call; peak heap 1.40x (LMAPWG-P2, M1) |
| limited_with_merge_next_step M / L | 1.013x / 1.003x | 1.017x / 1.008x | allocs and heap equal (LMAPWG-P3) |
| saw_external M | 1.011x | 1.071x | no allocs (LMAPWG-P3) |
| unattended_screen S | 0.982x | 1.059x | no allocs (LMAPWG-P3) |

Max RSS 1.019x / 1.020x. Cases: 157 fixed + 10000 random (seed 1), 0 differences on all lanes, KD-1 631 cases.
Mutants 23 / 23 killed. Rows in work/lgapplan/GAPS.md (LMAPWG-*).
