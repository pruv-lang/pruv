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

## Proof

The loop reserves one output byte for a pending low surrogate. Under SPEC
R-6q-6c a high unit advances the byte offset by four and sets the flag.
The low unit consumes the reserved byte and clears the flag without advancing
the offset. The smaller `repro_utf16_append.pruv` keeps the original, insufficient
invariant as a negative control.
