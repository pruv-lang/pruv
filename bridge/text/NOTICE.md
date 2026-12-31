# url

Source: https://github.com/servo/rust-url, the `url` 2.5.9 package as published on crates.io.
Dual licensed under MIT or Apache-2.0. Both license files are included in vendor/url.

The copy holds src, Cargo.toml, README.md and the license files. Cargo.toml drops the test,
development dependency and documentation metadata sections, whose files are not shipped.

The only source file that differs is src/parser.rs. The changes make the parser agree with the
URL Standard, and with JavaScript `new URL`, where 2.5.9 does not:

- A `file` URL keeps the empty segments at the start of its path (`file:////foo`). The path
  start state consumes one slash and no later step strips them. From rust-url pull requests
  1201 (merged; only that hunk, not its drive letter changes for `..`) and 1193 (open when
  copied).
- A tab or newline after a drive letter no longer adds a `/` inside the segment. From rust-url
  commit 45ef453a; without it the change above reaches this fault on `file:///a:<tab>x`.
- A space before `?` or `#` in an opaque path is written `%20` (`data:a ?x`). Written here from
  the opaque path state of the standard.
- `@` with no host after it is a failure (`a://:@/x`). From rust-url commit a714e477.

`Cargo.toml` also takes `idna` from vendor/idna (below).

No release holds these yet (2.5.9 is the newest). Return to the crates.io package once one
passes `keeps_what_javascript_keeps` in src/lib.rs and tests/iod/url.cjs shows no new
difference. A release may also remove listed ones; then drop them from that list, from
`differs_from_javascript_where_spec_says` and from SPEC.md R-6d-13a.

# idna

Source: https://github.com/servo/rust-url, the `idna` 1.1.0 package as published on crates.io.
Dual licensed under MIT or Apache-2.0. Both license files are included in vendor/idna.

The copy holds src, Cargo.toml, README.md and the license files. Cargo.toml drops the test,
bench, development dependency and documentation metadata sections.

The only source file that differs is src/uts46.rs. It makes the bidi rule that of JavaScript
`new URL` (Node 26.4.0, its Ada parser), which 1.1.0 applies to every label of a right-to-left
domain as RFC 5893 says, so that it rejects `3com.xn--4dbc.com`:

- Only a label that itself holds a character of bidi class R, AL or AN is checked.
- A label with a zero width joiner or non-joiner is not checked.
- The label is left-to-right if its first character is L, and then its end is not checked.
- Otherwise it is right-to-left and may start with any character that may stand inside it,
  so also with a digit, `_` or `-`.

Domain names that RFC 5893 rejects are accepted, as browsers do. Keep the change while the
contract is "as `new URL`" (SPEC.md R-6d-13a); `keeps_what_javascript_keeps` in src/lib.rs
holds the cases.
