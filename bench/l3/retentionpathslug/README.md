# Retention path slug

`transform` ports `claudeSlug` from Lair `fc7754176`,
`src/backend/data-retention.ts:41`. The caller supplies the original path
before case folding and keeps responsibility for filesystem operations, lookup,
membership, long-name matching and retention actions.

The input is a borrowed well-formed Unicode string. A UTF-16 code unit in
ASCII A–Z, a–z or 0–9 gives the corresponding character. Every other unit gives
one hyphen, including each half of a supplementary scalar. The function returns
the complete owned slug. Both implementations reserve the input's UTF-8 byte
length and make one pass, with no intermediate text. Output is at most that
many bytes, so the initial allocation covers the result. Time is linear.

```sh
PRUVC_RS=/path/to/release/pruvc python3 bench/l3/retentionpathslug/run.py --lair /path/to/lair
PRUVC_RS=/path/to/release/pruvc python3 bench/l3/retentionpathslug/run.py --lair-copy /path/to/pinned-tree
```

The oracle verifies the whole source before extracting the declaration and
strip-types evaluates it without loading the module. The default corpus uses
17 fixed and 20,000 seeded cases (seed 294241). The judge checks full UTF-8
output bytes and requires all five mutants to be killed. The text boundary
excludes isolated UTF-16 surrogates.

## Proof gap

SPEC R-6q-6c exposes a byte offset through `index(unit)` in the loop invariant.
That offset stays unchanged on the pending low-surrogate pass, whereas the
owned string grows by one byte on every pass. The postponed low-unit state is
hidden from user invariants. The complete hand-shaped Pruv function and
`repro_utf16_append.pruv` both fail `verify/invariant_preserved` on Rust and LLVM.
The driver checks this diagnostic after comparing the hand result to the
oracle. All Pruv cases are excluded, and performance measurement is gated
on a proof-checked port.
