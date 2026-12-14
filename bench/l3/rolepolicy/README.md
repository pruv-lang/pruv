# Role policy shadow

This offline judge compares Lair `a7f495457` with hand Rust and verified Pruv on
both backends. It exercises `src/backend/role-policy-resolve.ts`, the policy and
model helpers used in resolution, account and engine start selection, live limit
evidence and model scopes. The English and Korean message tables are fixed data.
It never invokes a worker, signs in or uses live policy records.

## Reproduce

From the Pruv checkout, use Python 3.9+, Git, tar, Node 26, rustc and LLVM 22
clang. Build the release compiler with unicode-normalization first or supply
`PRUVC` with its Cargo `deps` directory. The default Lair
repository is `~/Projects/lair`. Override it with `LAIR_REPO` and the compiler
driver with `CLANG`.

```sh
python3 bench/l3/rolepolicy/run.py
python3 bench/l3/rolepolicy/run.py --repeat 40
```

The only Lair operation is a read-only Git archive of the pinned source. Use
`--lair-copy DIR` for an existing extraction containing `src/`. Node strips
types in memory, resolves local imports, freezes the clock, disables development
limit simulation and calls the original functions. The Python driver verifies
the Pruv root with `--emit rs --also-llvm`. Both products and the independent
hand reference use the same test-only typed binary codec. `--reuse` skips
compilation and is only for unchanged sources and binaries.

Expect **1,992/1,992** per executable. `work/hashes.json` contains SHA-256
values for every typed result in all four columns. Two NFC cases must select
project index 1. For the other 1,990 rows the SHA-256 of Python's sorted-key
JSON encoding is
`762bd09956a6160e2977e0a19135a48d014313dfb1e454b1affd4407b2ee33e0`.
The runner rejects missing entries, duplicate keys, changes in inventory or
hashes, and extra result bytes.

| Observation | Cases |
|---|---:|
| Policy merge, app role use, role and mode defaults | 29 |
| Project identity and recovery order | 65 |
| Target and folder parsing | 74 |
| Matchers, permission, refusal, account key and account precedence | 117 |
| Listed models, including Claude family, stored IDs and context suffix | 39 |
| Readiness and reason text / wire payloads | 139 |
| Start account, regular and available-only | 50 |
| Role selection and spreading | 367 |
| Delegation given a resolved policy | 748 |
| Policy layers through final delegation | 364 |

The corpus covers all nine roles, four modes, ten engine IDs, current lists,
legacy first/second slots, explicit clears and inheritance, per-engine null
overrides, default accounts, unknown and disabled engines, missing accounts,
all refusal codes, skipped slots, load ties, credits, stale windows, scoped
limits, fallback order, Korean, supplementary characters, long text and empty
fields. A deterministic mixed-state matrix checks interacting rules. Case
`mix-102` checks inherited effort when an automatic selection changes accounts.

## Boundary and shape

- `root.pruv` and `hand.rs` use the same typed records, borrowed input vectors,
  mutable checks, owned strings and result vectors. Indices identify rows of
  the original model and project lists. A missing row uses -1. Empty optional
  identifiers represent absence. The account key for an engine login is
  `default`. The order decision returns whether to borrow the input order
  unchanged. The snapshot supplies distinct engine and role IDs in declaration
  order. Callbacks become data, including login state, worker modes, account
  candidates, running assignments, and the delegation account snapshot.
- `resolve_policy` records rule and slot provenance. The separate
  `start_fallback_order` applies the parent session, selected project and
  recovery settings in that order. `resolve_layers` runs both policy merge
  and target resolution. The role and request paths share one readiness check.
  The account picker scans rated candidates in stable order, then uses the
  winning index. Spreading reuses checks across attempts.
- `generator.mjs` makes the fixture records. `oracle.mjs` maps the two
  representations, including wire arguments and start choices. In the judge,
  one row observes one typed entry. The TS object identity of a project or
  model becomes its index and presence of the unchanged order becomes a flag.
  The error text, choice metadata, filled fields, source, fallback wire and
  all write targets are compared. The hand and Pruv binaries receive only
  inputs. There are no trusted product adapters.
- Timestamps are UTC epoch milliseconds, with zero for missing values, on
  a fixed UTC host. The test uses modern positive timestamps, finite
  percentages and minute durations. Reset text uses the shared
  `../lib/isotime.pruv` civil calendar. A missing account or option is
  distinct from explicitly selecting an engine login or standard speed.
- The project suite pins Darwin in the oracle for the path cases. Both products
  normalize absolute paths to NFC before lexical dot removal and containment.
  Cases cover decomposed Hangul in a session and a combining accent in a
  project root. Windows drive and UNC path conversion, relative
  paths, and non-UTC reset display are outside the tested boundary. A UTF-16
  cut keeps only complete scalars in all lanes. The tests split a pair
  at unit 40 in target keys and engines, and at unit 1,900 in the fallback
  reason after folding a CRLF sequence.
- Timing runs nine alternating rounds. Each process decodes each input once,
  evaluates and serializes the result, then times only repeated calls with
  black-box inputs and outputs. LLVM includes its Rust bindings. These are
  local kernel measurements, without Node, IPC, storage or service latency.
