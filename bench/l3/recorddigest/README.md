# Record database fingerprints and copy discovery

Shadow of Lair `src/backend/record-digest.ts` at `83dad069e`. The normal
product build covers schema hashing, table selection, SQL generation, row
serialization, table and record hashing, and copy discovery.

## Reproduce

Use Python 3, Node 26 with node:sqlite, Rust 2021, LLVM 22 clang and a
verified pruvc release. Run here with the paths of the two checkouts.

```sh
PRUVC=/path/to/pruvc LAIR_REPO=/path/to/lair python3 run.py --smoke
```

The defaults use the local `pruvc-rs/target/release/pruvc` and
`~/Projects/lair`. Set CLANG to override the compiler for the LLVM IR.
Omit `--smoke` for correctness only. The runner archives the single pinned
TS source into a temporary directory under ignored `work/`, strips its
types in Node, and runs its exports against real in-memory SQLite databases.
The runner verifies the product with `--emit rs --also-llvm`.

## What is compared

The oracle records the actual SELECT strings used by digestRecords. It reads
the same database's user version, ordered sqlite_master definitions, ordered
PK names, original column order and values, and unfiltered session, turn and
project records. SQL performs the requested PK ordering or ORDER BY 1.
Inserts are deliberately out of order. Both ports reconstruct the SQL,
including identifier quoting, and receive rows already in query order.
The schema includes indexes and internal tables. Table discovery applies
SQLite's case-insensitive LIKE wildcard rule. Numeric property names sort
before other columns in the JSON stream. Blobs use Uint8Array index keys.
A single SHA-256 state and two reusable numeric buffers cover each table.

All three lanes pass the typed snapshot to digest_records. Tables own
rows and rows own cells. The inner loop reads the tagged cell in place,
including text, binary blobs and floating-point numbers. There are no
trusted Rust transformations.

The JSON scanner adapts lairlink and themescene. It preserves isolated UTF-16
units in decoded copy fields. SQLite text is read back after binding, so lone
surrogates in SQL text follow Node's conversion. Only records passing the
literal copy prefilter are parsed for sessions and turns. Project records
have no prefilter. Missing tables give empty inputs. The TS findCopies entry
requires sessions and is called on the 69 record snapshots only. Cases cover
old embedded turns, split and mixed backups, steers, pending and excluded
files, duplicate keys, optional fields, wrong scalar types, Windows and Unix
paths, coercions, Korean, emoji, controls, empty blobs, subnormal and large
numbers, rounding ties and rows over 1 MiB. Inputs where TS throws, including
malformed selected JSON and non-iterable attachment spreads, are outside the
output corpus. The port skips failed JSON parses.

## Expected result

200 databases, 306 tables, 1,806 rows, 1,935 session copies and 322 project
copies. The judge compares each output line by SHA-256 and the complete
stream byte for byte. Numbers use binary64 bits with a single NaN marker,
optional fields use an explicit absence marker, and copy strings use UTF-16
code units. Expected stream SHA-256 for TS, hand Rust and both Pruv lanes:

`adeb6c838aa6a129cdbc344d5d5d04f9a2986f0df5c933b42ed2ed2f8327ba97`

The shape check compares 19 types and 50 functions by normalized signatures,
ownership, loop counts and allocation sites. The optional loaded smoke times only digest_schema and
find_copies in process, with 10 alternating pairs of 50 calls per lane on
case 72. It excludes input construction and output formatting. Ratios at or
above 1.5x are flagged.
