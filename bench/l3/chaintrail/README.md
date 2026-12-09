# Chain trail, step titles and blocked-plan reasons (chaintrail)

Pinned Lair commit `dc75b4738`, file `src/backend/app-actions.ts` (the judge checks the sha256 of the whole file, asserts the boundary lines of every cut and checks the cuts are consecutive).

| Port | TypeScript lines |
| --- | --- |
| `chain_trail(prev, from_ai_title, session_title, session_id, target_title)` | claim trail 1574–1586 (`CHAIN_PATH_MAX = 8` at line 230 is the kept count; line 228 `CHAIN_KEEP` is not used; the new entries are clipped to 60 units, entries already in `prev` are not clipped again) |
| `sent_title(title)` | the `sentFrom.sessionTitle` clip at 1585 (120 units) |
| `step_title(card_title, merge, lang)` | `stepTitle` 2340–2351 (card title clipped to 60 units, then the merge-step text) |
| `engine_title(t, lang)` | `engineTitle` 2380–2382 with `SAID.registerProject` (287) |
| `blocked_reasons(ps)` | blocked-plan reason lines 2415–2417 (`ko`/`en` joined with ` / `, the problem text of each line clipped to 160 units after `n. title: `, the whole text to 300; `None` unless every problem has i18n) |
| `clip`, `push_clipped`, `units_over`, `units_prefix`, the JS trim set | copied from `bench/l3/actionpick` (line 298 `clip`) |

## Shapes

| Shape | Reason |
| --- | --- |
| `prev: Option<Vec<String>>` as a read parameter; elements copied with `own(vec_get::<String>(..))` | a `take` `Option<Vec<String>>` is refused at a host entry (`entry_signature`), a read one works (repro w1). |
| `Lang`, `MergeAct`, `EngTitle`, `Prob`, `Reasons` records and enums | the card/problem tables are the host's; the port gets the already-resolved fields. |
| `blocked_reasons(ps: Vec<Prob>) -> Option<Reasons>` | `None` stands for "no reasons line". |
| Pushes are guarded at 1e8 bytes (strings) and 1e6 entries (trail) | the verifier needs the bounds; the judged range never reaches them. Same limit is not modeled in hand (never judged). |

## Known differences

- `KD-clip`: where a clip cut falls inside an astral pair, JS keeps a lone high surrogate and the port drops the char. The spec lane is the same Lair lines with `clip` replaced by a whole-character clip; rows where spec differs from Lair carry the tag `KD-clip`, and both back ends must equal the spec.
- Strings over 1e8 bytes and trails over 1e6 entries are not judged. The guards test raw byte lengths, so a `prev` of 999,999 entries (or a problem text near 1e8 bytes) can drop the last push where Lair does not; hand has no guard.
- The host owns `redactPlan` (which discards a translation whose text was redacted) and `wireLocal`/`appActionCardTitle`: the judge uses fakes, and the packet carries only the resolved fields. `chain_trail(prev=None, from_ai_title=Some(""), ..)` keeps the empty title (the host maps an empty AI title to `None`, as the judge does).
- The merge action is passed as the `MergeAct` the host resolved; a non-string `action` is not judged.

```sh
cd bench/l3/chaintrail
python3 run.py --lair-copy /path/to/pinned/lair --rounds 5
```

Use `--only structure`, `--only cases`, `--only mutants`, or `--only perf`. Use `PRUVC_RS` or `CLANG` to select an installed compiler. Generated files go in `work/`. Smoke perf cells: `chain_trail_S` (1e6), `chain_trail_M` (1e5), `step_title_S` (1e6, five arms in turn), `engine_title_S` (1e6), `blocked_reasons_M` (30 problems, 1e4), `blocked_reasons_L` (200 problems, 1e3).

## Mutants

`run.py` carries 58 text mutants of `root.pruv` (trail source, trim/id fallback, last-differs gate, keep count, clip widths, the four merge texts per language, engine same-language and register-project texts, reason separators, i18n gate, clips, the copied clip/trim callees); each must be killed by a case or the compiler.
