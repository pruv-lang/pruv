# LMAP-VJ · actgate

Pure port of the app action arg type check, the child-chat relation rules, the instruction refusal order, the chain count / limit step and the approval-card arg lines from Lair commit `afb593333` (read-only source). Base: Pruv `50cdd493`.

Pieces (Lair `src/backend/app-actions.ts` lines):

- `describeArgs` 878-901 (with `clip`, `SECRET_KEY`, `DETAIL_VALUE_MAX`), `branchStartsRun` 907-910.
- Class methods: `childRelation` 1444-1458, `paramProblem` 1464-1502, `instructInfo` 1508-1534, `chainCountOf` 1537-1539, and the chain step of `claim` 1554-1571.
- `APP_ACTION_CHAIN_LIMIT` from `src/shared/app-action-wire.ts` 165.

Entries: `param_problem`, `child_relation`, `instruct_refusal`, `chain_limit_default`, `chain_count_of`, `chain_step`, `describe_args`.

## Step 0 · design

- Args (`Record<string, unknown>`) become `Vec<ArgKind { field, kind }>` / `Vec<Arg>` in `Object.entries` order; the host sorts each value into a `Kind` / `Val` enum. JSON schema properties become `Vec<Prop { field, types, declared, values }>`, found by a linear field compare like the TS object read (a few dozen fields per call; no map built per call).
- `variants[].when` equality is a host `matches: bool`; `APP_FILLED[name]` is the host `skip` list; `STRIPPED_ARGS` and `INSTRUCTING` are fixed tables in the port. `tx` / `wire` become `ko: bool` in and `Problem { field, expected, message, key: Key, values }` out.
- `childRelation` string branches become `Act`; the refusal `WireText` is `Deny`; the `args.parentBy = 'ai'` write is `Relation.parent_by_ai`.
- `instructInfo` refusals and the send source pick become `Instruct` (Skip, NotFound, Closed, OriginUnknown, SendAi, SendTurn); `branchStartsRun`'s two `isRecord` checks are host bools, the `&&` is in the port.
- The async `waitOrAbort(askExtend(..))` of the chain step becomes `Chain::Ask(count, limit)`: the host asks, and on accept calls `chain_step` again with the new limit and `after_ask = true` (over the limit then is `Refuse`). `chains.set/delete` stay in the host.
- `describeArgs` `CardParts` become `Vec<Line { label, label_is_key, parts: Vec<Part { this_chat, text }> }>`; the host joins with `': '` and `'\n'`. Session ids are `Vec<Id { id, title: Option<String> }>` (`host.session(id)?.title`); `trim() || id` is in the port (JS trim set, copied from actionpick). `SECRET_KEY` (`/token|secret|password|apikey|(?<!tab|set|pane)key|auth|credential/i`) is an ASCII-folding byte scan. `clip` is the UTF-16 prefix cut copied from [actionpick](../actionpick/).
- Hand Rust and Pruv have the same fns in the same order. Pruv adds two cap helpers: `push_text` (string push under the 2^40-byte proof bound, contintext precedent) and `push_part` (vec push under the same bound); hand Rust pushes directly.

## Entry shape gaps (harness boundary, GAPS rows)

- `child_relation` takes `parent_id`, `session_id`, `owner` as `Option<String>` where hand Rust takes `Option<&str>` (K07).

## Known differences (KD)

- KD-clip: when the 300 / 60 cut falls inside an astral pair JS keeps the lone high surrogate; the port drops that char. The judge spec swaps only the `clip` line for a whole-char cut.

## Oracle

Lair's own code: Node checks the SHA-256 of the exact line ranges at `afb593333` (`app-action-wire.ts` 165; `app-actions.ts` 218, 223-226, 233, 238, 298-299, 519, 878-901, 907-910, 1444-1458, 1464-1502, 1508-1534, 1537-1539, 1554-1571), wraps the methods in a small class with host stubs, then runs them type-stripped. Every case is answered by the KD spec; `--count` reports how many cases JS and the spec disagree. Cases are fixed grids (type lists, variants, relation acts x owners, refusal order, chain counts around the limit, secret keys, ids with blank titles, long astral labels) plus seeded random cases.

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`, read with `git show afb593333:<path>`) or `--lair-copy DIR` holding `src/backend/app-actions.ts` and `src/shared/app-action-wire.ts` at the pinned commit.

```sh
python3 bench/l3/actgate/run.py --only cases --seed 1 --random 10000
python3 bench/l3/actgate/run.py --only mutants
python3 bench/l3/actgate/run.py --smoke
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell, with the ratio to hand Rust.
