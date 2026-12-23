# Root string comparison

Use the Pruv package in `bench/l3/pkgs/collate` with
`--rust-extern pruv_collate=bridge/collate`. Pass the caller's numeric and base flags
to `collate::compare(a, b, numeric, base)`. Use `collate::compare_in(locale, a, b, numeric, base)` for
a locale tailoring such as `"ko"`; an empty or invalid tag means root. The Pruv wrapper chooses a comparator
and proves the sign range. Each Rust entry delegates to a shared read-only
ICU4X collator. The first call initializes that mode's compiled data.
The locale entries keep the last collator per thread and mode. `pruv_collate::locale_keys(locale, names, numeric,
base, workers, ends)` returns the ICU sort keys of NUL-terminated names on up to `workers` threads (1–16, the
caller included) with each key's end offset in `ends`; comparing two keys bytewise (then by length) gives the
same sign as `locale_compare`, so a caller that sorts many names builds each key once.

`pruv_collate::locale_lower(locale, text)` is the full lowercase of `text` in the language of `locale` (ICU4X
`icu_casemap`), the same mapping as `text.toLocaleLowerCase(locale)`; empty or invalid means root.

The reference is the sign of `new Intl.Collator("en", { numeric, sensitivity: base ? "base" : "variant" }).compare(a, b)`.
Base sensitivity uses primary strength and ignores case and accents.
Variant sensitivity uses tertiary strength. Both use sort usage, include
punctuation and have no case-first override. Preserve input order for ties with stable `sort_by`.
For a JS code-unit tie-break use `collate::code_units_cmp(a, b)`. UTF-8 byte order can differ.

## Compatibility

| Engine | ICU | CLDR | Unicode |
| --- | --- | --- | --- |
| Node 26.4.0 | 78.3 | 48.0 | 17.0 |
| Electron 44.12.1 main | 78.2 | 48.0 | 17.0 |
| ICU4X icu_collator 2.3.0 | ICU4X | 48.2.1 | 17.0 |

The comparison domain is valid Unicode scalar strings. Node-API replaces
unpaired UTF-16 surrogates with U+FFFD. A system locale such as Korean can
reorder scripts. Pass `"en"` explicitly when matching this API in JS.
See `parity/known_diffs.json` for the compatibility boundary and
[NOTICE.md](NOTICE.md) for the Unicode license.

## Reproduction

From the repository root, with the pinned JS runtimes and a release compiler:

```sh
cargo test --release --locked --manifest-path bridge/collate/Cargo.toml
cargo build --release --locked --manifest-path bridge/collate/Cargo.toml --example order
python3 bridge/collate/parity/check.py --electron "$ELECTRON_BIN" --sweep
python3 bridge/collate/parity/check.py --mutants
python3 bridge/collate/parity/pruv/check.py pruvc-rs/target/release/pruvc
python3 bridge/collate/parity/bench.py pruvc-rs/target/release/pruvc "$ELECTRON_BIN"
python3 bridge/collate/parity/size.py
```

The size probe builds a temporary copy of `bridge/node` before and after
exporting all four collators with identical release settings. Each CI target
uploads the measured byte counts in `size.json`. The limit is 3,000,000
additional bytes.

## Han ordering and size

Electron main is the reference for the file tree. In the scalar sweep,
Node 26.4.0 orders some Han characters differently even with the same
locale and options. For example, Node places 丗 before 世 while Electron
and the bridge place 世 first. The sweep records each differing pair
(including both signs) and each displaced stable rank in a SHA-256 digest
per mode. Only an exact match of the runtime, version, flags, counts and
digest is allowed. Fixed and generated inputs allow no exceptions.

On macOS arm64 the release addon grew from 901,904 to 2,124,784 bytes
(+1,222,880 bytes).
