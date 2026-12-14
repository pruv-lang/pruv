# Search shadow

Lair ff223ee4f, src/backend/requests/search.ts and src/logic/search-match.ts.
Run `PRUVC_RS=/path/to/pruvc python3 bench/l3/search/run.py` after a release build
with serde_json for the harness and the pinned Rust toolchain. Cargo builds
the hand reference from the local lockfile. Both generated lanes include
their own NFC source. Set LAIR_REPO or use
`--lair-copy DIR` with that revision archived. Node strips types from the original
functions. No Lair process, account or data is used. Expected output is 222 equal
cases in each lane. See work/hashes.json for SHA-256 per case and lane.

The product consumes typed projections of sessions, turns, actions, delegations,
delivery records and child results. Optional historical fields decode as empty
lists/text or absent values. The oracle receives the same fields in Lair spelling.
The first result is the latest-first session search (clock removed), then the
chronological find IDs and detailed matches. Invalid length is represented as a
null search. The score cases compare the tokens, integer score, and path score
as IEEE-754 bits. Only scoring is timed (nine alternating pairs). The timed work
now includes the NFC path on both sides, so timings from earlier versions
cover a different workload.

## Scope and shape

- trim_query, search, newest, fields, field, find, member, name and clip use borrowed rows and
  strings, a sorted vector of references, forward/reverse passes, owned output
  vectors and snippet/target builders. The task lookup scans the session's task
  slice per turn in both versions. This is potentially quadratic for long sessions.
  A borrowed per-turn index is blocked by gaps/groups.pruv.
  Pruv spells owned record iteration as index ranges and has representation-limit
  checks. No timing claim for these functions.
- search and find normalize the query to NFC before trimming and applying the
  200-unit UTF-16 bound. Attachment names, result paths and project paths also
  use NFC. The message body stays unchanged. spot, found and fold scan at
  scalar boundaries with ASCII case folding. Unicode simple folding remains
  blocked (gaps/fold.pruv, type/unknown_method).
- snippet.pruv and snippet.rs adapt searchsnip's boundary walks, tag scanner,
  mask and three builders. references marks escaped chat labels and UUID syntax
  in that same mask. No host text processing.
- score, split_words, evaluate and searchmatch's underlying scoring functions
  have matching allocation sites, loops and ownership (diff 0). The score inputs are
  limited to 1000 tokens and one MiB of lowercased target. normalized applies
  NFC to non-ASCII text before lowercasing. Token splitting on Unicode whitespace
  precedes the shared UTF-16 u16 scoring routines.
- display, hidden and redact cover localized async question envelopes (English
  and Korean), provider-key display redaction with synthetic keys, and a second
  search of masked text. They call the shared asyncdisp and keyredact modules.
  Sessions use ISO timestamps. The judge covers completed requests over a fixed
  snapshot, without wall-clock cutoffs, cancellation or concurrent mutations.
