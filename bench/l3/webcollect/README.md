# LMAP-VK · webcollect

Pure port of the web search / source record collection and the source lookup by key from Lair commit `afb593333`
(read-only source). Base: Pruv `48478573` (after `50cdd493`).

Pieces (Lair `src/shared/web-sources.ts` lines):

- `COLLECT_MAX` + `clip` 140-145, `collectWebRecords` 154-225 (latest event per item id in first-seen order, search
  records with clipped query / error, `add` with the 500-source cap and `trimmed`, out of scope by `hostWithin`, title /
  snippet first wins, `from` once; open / find: lookup by url key, then final key, then add; open state, code / error set
  or cleared, up to 2 alias urls, result title fill for the same source, other results added).
- `findSourceByKey` 229-231.
- `WEB_EVIDENCE_LIMITS` values from `src/shared/evidence-types.ts` 55 (title / snippet 200, query 300, error 200).
- Copied callee: `hostWithin` (47-50) as [langhint](../langhint/)'s `host_within`, unchanged except the `&[String]` slice.

Entries: `collect_web_records(events, sites) -> Web`, `find_source_by_key(sources, key) -> Option<usize>`.

## Step 0 · design

- `WebEngineEvent` becomes `Ev { item_id, act: Act, query, url, final_url, error: Option<String>, results: Vec<Res>,
  status: St, code: Option<i64> }`. `webKey` / `webHost` (full URL parse) stay in the host, which passes each url's key /
  host as `Option<String>` (`url_key`, `url_host`, `final_key`, `Res.key`, `Res.host`).
- `latest` (a `Map` that keeps first-seen order and the last value) is a borrowed `item_id -> slot` map plus an `order`
  list of event indexes; `byKey` is a borrowed `key -> source index` map, and sources are edited in place by index.
- `add` is `add_source` (cap, number, out of scope) after the caller's map lookup plus `fill` (title / snippet / from);
  the open edits are `mark_open`. The caller does every map lookup / insert (a borrowed map cannot go into a fn in Pruv),
  and hand Rust has the same split.
- `WebSourceRecord` optional fields are `Option`s, `alias` is `Vec<Alias { url, key }>` (empty = absent; the key is kept
  so `alias.some(a => webKey(a) === knownKey)` needs no parse), `outOfScope` is a bool. Results return `Web { searches,
  sources, trimmed }`; `findSourceByKey` returns the index.
- `clip` is the UTF-16 prefix cut copied from [actgate](../actgate/) (`units_over` / `units_prefix`).
- Pruv-only helpers (language, not logic): `unset` (an `Option` field of an `inout` record is read through a call),
  `push_from` (vec push under the 2^40 proof bound), `fill_at` / `title_at` / `open_at` (guarded `vec_at_mut` on a map
  index the verifier cannot bound), and `len(by_key) < 2^40 - 1` guards on map inserts.

## Entry shape gaps (harness boundary, GAPS rows)

None at the entries: hand Rust and rs/rust take the same records; rs/llvm takes owned ABI records. Spots inside the port
are listed in GAPS `LMAPVK-G1`.

## Known differences (KD)

- KD-clip: when the 200 / 300 cut falls inside an astral pair JS keeps the lone high surrogate; the port drops that
  char. The judge spec swaps only the `clip` slice line for a whole-char cut.

## Oracle

Lair's own code: Node checks the SHA-256 of the exact line ranges at `afb593333` (`evidence-types.ts` 55;
`web-sources.ts` 7, 47-50, 140-145, 154-225, 229-231), runs them type-stripped with `webKey` / `webHost` stubs that read
the case's url tables, and answers every case by the KD spec; `--count` reports how many cases JS and the spec disagree.
Cases: fixed (each act x status with redirects and a non-http result, latest-event replacement, the 200 / 500 caps with
opens past the cap, the 200-search cap alone, find over growing lists) plus seeded random cases (url pools with tracking / case variants sharing a
key, unparsable urls, repeated item ids, empty urls, site lists, titles around the 200 / 300 cuts).

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`, read with
`git show afb593333:<path>`) or `--lair-copy DIR` holding `src/shared/web-sources.ts` and
`src/shared/evidence-types.ts` at the pinned commit.

```sh
python3 bench/l3/webcollect/run.py --only cases --seed 1 --random 10000
python3 bench/l3/webcollect/run.py --only mutants
python3 bench/l3/webcollect/run.py --smoke
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell (collect M, collect
L, find M), with the ratio to hand Rust.
