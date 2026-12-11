# Deferred release-history pagination (LMAP-AIB)

The port covers the pagination tail of `ensureHistory` in Lair's
`src/renderer/release-notes-view.ts` at
`1f721b8cbb1aa173a92073f4153a8ff3426b502e`. The history producer supplies
owned entries in display order. `paginate` takes at most five entries from the
owned iterator and replaces the children once, including on empty input. Of
the original n entries, min(5, n) are rendered now and n - min(5, n) stay in
the iterator. The positive remainder alone creates an older button with the
exact count. The button holds the iterator and the captured optional version.

`render_group` compares a borrowed entry version with the captured borrowed
version and sends the original entry and current flag to the host.
`Older::activate` borrows the retained suffix, creates its groups in order,
and replaces the button in place. The prefix is consumed and freed as it is
rendered. The suffix retains the original allocation without cloning entries
or their text. Initial rendering does O(min(5, n)) group work and activation
does O(n - min(5, n)) group work, plus the host's rendering and DOM costs.
Retained entry storage is O(n). The host owns element creation and DOM effects.

```sh
python3 bench/l3/historypage/run.py --lair /path/to/lair
python3 bench/l3/historypage/run.py --lair-copy /path/to/pinned/source/tree
```

Both modes verify the full source SHA-256 before extracting the pagination
tail, which the judge runs using Node's TypeScript stripping. The judge uses
9 fixed and 20,000 seeded inputs (seed `0x41494201`) and compares the complete
renderer and DOM trace. Fixed witnesses cover lengths 0, 1, 4, 5, 6 and 12,
matching versions in both halves, absent and empty versions, a button left
unclicked, and replacement of the producer's history and version before
activation. The judge kills four mutants for the limit, eager rendering,
omission of a deferred row, and the current flag.

## Compiler gaps

Run a probe from the repository root with
`pruvc-rs/target/release/pruvc bench/l3/historypage/repro/<probe>.pruv --manifest bench/l3/historypage/repro/<probe>.json --trust-callers --backend <rust|llvm> -o <output>`.

R-6q-2/-3/-4/-7 provide selected borrowed Vec loops and consumers.
`owned_iterator` rejects `Vec<Entry>::into_iter` with `type/unknown_method`
on both release backends. Pagination and activation retain the native owned
iterator. Independently, `foreign_append` rejects moving the named, owned
action into the ordinary trusted Rust host call with `type/foreign_signature`
on both release backends (R-6d-4/R-6p-18). The action keeps its captured version
and rows until the host dispatches activation. The full Rust and LLVM outputs
and performance remain pending.
