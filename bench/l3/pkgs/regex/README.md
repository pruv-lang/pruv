# JS regular expressions

The synchronous package root is regex.pruv. For Node, generate cancel.pruv
with the two extra entries in bridge/regex/parity/build.py. The Node wrapper
in bridge/regex/index.cjs binds the resulting addon and a per-search backtrack
budget. Patterns, flags, subjects and templates are sequences of UTF-16 code
units. Use g, i, m, s, u, v or y. Duplicates and u together with v are invalid.

The low-level operations take pattern, flags, subject, initial lastIndex and
budget in that order. replace_text appends the template. match_all_cancel
and replace_cancel take a borrowed Cancel first. A worker checks it before
each search. All operations discard partial output on error.

* exec returns [status, nextLastIndex, ...records] for a match or miss.
* match_all requires g and returns [0, originalLastIndex, ...records].
* Each record starts with a count including group zero. Each group has
  [start, end, nameLength, ...nameUnits]. An unmatched pair is [-1, -1].
* replace_text returns [0, ...segments]. Each segment is [source, start, end].
  Source 0 is the subject, including all captures. Source 1 is the template.
  All end offsets are exclusive. The caller concatenates the slices.
* A single status denotes an error. Codes are 0 success, 1 exec miss,
  2 budget exhausted, 3 invalid pattern or flags, 4 cancelled and 5 invalid
  input or invalid engine output.

The JS facade accepts strings and safe integer cursors. It exposes exec and
test with explicit lastIndex results, match, eager matchAll, replace,
replaceAll and the two cancellation variants. Use string templates only.
The budget bounds backtracking per call. It cannot interrupt compilation or
bound scanning lookahead (regress #221). Keep untrusted work isolated.
See bridge/regex/parity/known_diffs.json for version-specific differences.
