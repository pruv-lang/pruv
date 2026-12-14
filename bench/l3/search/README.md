# Search shadow

Lair ff223ee4f, src/backend/requests/search.ts and src/logic/search-match.ts.
Run `PRUVC_RS=/path/to/pruvc python3 bench/l3/search/run.py` after a release build
(with its serde_json dependency and pinned rustc available). Set LAIR_REPO or use
`--lair-copy DIR` with that revision archived. Node strips types from the original
functions. No Lair process, account or data is used. Expected output is 213 equal
cases in each lane. See work/hashes.json for SHA-256 per case and lane.

The product consumes typed projections of sessions, turns, actions, delegations,
delivery records and child results. Optional historical fields decode as empty
lists/text or absent values. The oracle receives the same fields in Lair spelling.
The first result is the latest-first session search (clock removed), then the
chronological find IDs and detailed matches. Invalid length is represented as a
null search. The score cases compare the tokens, integer score, and path score
as IEEE-754 bits. Only scoring is timed (nine alternating pairs).

## Scope and shape

- trim_query, search, newest, fields, field, find, member, name and clip use borrowed rows and
  strings, a sorted vector of references, forward/reverse passes, owned output
  vectors and snippet/target builders. The task lookup scans the session's task
  slice per turn in both versions. This is potentially quadratic for long sessions.
  A borrowed per-turn index is blocked by gaps/groups.pruv.
  Pruv spells owned record iteration as index ranges and has representation-limit
  checks. No timing claim for these functions.
- spot, found and fold use a literal byte scan at scalar boundaries on NFC input
  with ASCII case folding. The complete NFC and Unicode simple-fold operations
  remain blocked (gaps/nfc.pruv and gaps/fold.pruv, type/unknown_method).
- snippet.pruv and snippet.rs adapt searchsnip's boundary walks, tag scanner,
  mask and three builders. references marks escaped chat labels and UUID syntax
  in that same mask. No host text processing.
- score, split_words, evaluate and searchmatch's underlying scoring functions
  have matching allocation sites, loops and ownership (diff 0). Inputs are NFC,
  at most 1000 tokens and one MiB of lowercased target. Unicode whitespace and
  lowercasing happen before the shared UTF-16 u16 scoring routines.
- display, hidden and redact cover localized async question envelopes (English
  and Korean), provider-key display redaction with synthetic keys, and a second
  search of masked text. They call the shared asyncdisp and keyredact modules.
  Sessions use ISO timestamps. The judge covers completed requests over a fixed
  snapshot, without wall-clock cutoffs, cancellation or concurrent mutations.
