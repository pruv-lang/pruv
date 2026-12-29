# ct

Comparing secrets such as tags, tokens and password hashes. Add `ct` to the package's dependencies (or `mod ct;` with
`--lib pkgs/ct`) and build with `--rust-extern` for `pruv_crypto` (bridge/crypto). Rust back end only.

| Function | Result |
| --- | --- |
| `bytes_equal_ct(a, b)` | true exactly when `a` and `b` have the same length and the same bytes |

The compare has no early exit at the first differing byte, so its time depends on the lengths and not on the contents.
Different lengths give false at once: lengths are not treated as secret. The compare is the `subtle` crate, borrowed
until the language has an optimization barrier; the name and the contract are meant to stay when the inside is
replaced.

`subtle` puts its barrier on every byte, so the compare costs the same as hand Rust that uses `subtle` and much more
than an ordinary compare. It is meant for short secrets such as tags and tokens, not for comparing large data.

`--foreign-checks all` checks the contract at run time with an ordinary compare that does stop at the first difference.
Do not use that mode on real secrets.

The contract is trusted, not proved. A trusted declaration with a contract also keeps the run-time checks of vector
reads and pushes for the whole program (SPEC.md R-6d-2a).
