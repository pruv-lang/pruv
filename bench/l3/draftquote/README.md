# Draft quote

LMAP-AFZ judges Lair `quoted` from `src/renderer/context-menu-quote.ts` lines
15–17 at `fc7754176`. The runner verifies the whole source file before extraction
in Git and `--lair-copy PATH` modes. The entry receives one well-formed Unicode
selection and returns the entire owned UTF-8 quote. Menu guard, DOM, insertion,
translation and draft budgeting remain host operations.

The hand function normalizes CRLF before lone CR, drops leading LF and final
ECMAScript whitespace, splits on LF, and appends each prefix and line before
truncating the line's end whitespace. It writes separators into the same
owned output buffer. Each normalization call returns an owned string. Trim
and split borrow ranges of the normalized string.

| Function | Rust proof lane | LLVM proof lane | Structure |
| --- | --- | --- | --- |
| `ecmascript_whitespace` | Executed | Executed | Same scalar ranges and singleton comparisons. No copies or allocations. |
| `quoted` | Excluded | Excluded | AFZ-G1. The first ordered replacement has no matching operation on borrowed `str`. |

AFZ-G1 follows SPEC §6b (borrowed text) and §6d (catalog/ownership). The
release compiler rejects the three-line `replace_gap.pruv` with
`type/unknown_method` on both targets. The hand function is retained in full.
The predicate-only harness passes a valid scalar through a wire conversion
because the LLVM host entry does not expose a direct `char` argument. There is
no Pruv quote callback or substitute implementation. This gap gates all
performance measurement of the complete quote.

```sh
PRUVC_RS=/path/to/release/pruvc python3 bench/l3/draftquote/run.py
PRUVC_RS=/path/to/release/pruvc python3 bench/l3/draftquote/run.py --lair-copy /path/to/source-tree
```

The judge compares complete owned output as exact UTF-8 bytes, with fixed
witnesses and 20,000 xorshift32 cases (seed `0x6f4d2003`). Witnesses check every
ECMAScript whitespace character, neighboring non-whitespace controls, CR/LF
order, BOM, NEL, U+2028/U+2029, emoji and the 8,000-unit host boundary.
The compiled predicate is compared to JavaScript's classification of all
1,112,064 Unicode scalar values. Four named source mutations must differ on
fixed answers.
