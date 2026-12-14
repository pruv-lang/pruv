# Delegation account readiness

Shadow port of Lair `src/backend/delegation/account-readiness.ts` at
`83dad069e`. The five decisions live in `ready.pruv`. The Rust reference
is `hand.rs`. There are no trusted Rust functions or open product gaps.

## Reproduce

Run in this directory with Python 3, Node 26, rustc (edition 2021), LLVM 22
clang and the release Pruv compiler.

```sh
PRUVC=/path/to/pruvc LAIR_REPO=/path/to/lair python3 run.py --smoke
```

The defaults are this checkout's release compiler and `~/Projects/lair`.
Set `CLANG` to override clang. Omit `--smoke` for the correctness run.
The runner archives three pinned TS files into a temporary directory in
ignored `work/`. Node strips the types, exports the private block function,
uses the original wire constructor and provider constants, and supplies the
fixture callbacks. The verified build uses `--emit rs --also-llvm`.
All three executable lanes compare each line by SHA-256 and then the whole
stream byte for byte. Expect 2,196 cases in every lane and stream SHA-256

`18927e2b5102a9fd85a86aef7e38b2c07e2060ece28a8217403bfffdd7009468`

## Boundary and coverage

The inputs supply auth and provider answers, engine state, account readiness
answers, the initial candidate list, the login name and the schedule lookup
answer. No real accounts or services participate. EngineInfo is a pass-through
projection of state, availability, detail and minimum version. Wire arguments
are ordered key/value pairs with text or numeric values. The original wire
constructor omits empty arguments. Optional output text uses a dash for
absence and an s-prefixed UTF-8 hex string for presence, including empty text.
Optional booleans have separate absent, false and true tokens.

Each fixture calls block directly when an account exists, then readiness.
It distinguishes the state lookup ID from the auth ID and checks the ordered
dependency calls. Two direct policy reads and four reads inside the synthetic
startCandidates callback share one cache. The callback script is replayed in
`root.pruv` and the matching hand adapter. Later answers intentionally change,
including for a missing ID. The precomputed nonempty list is copied once per
iteration by each adapter. The product changes only the first name in place.
The scheduled override reads an independent answer, with no session creation.
The sender adapter constructs a typed optional sender from the root and outer
IDs. For AI senders only the outer IDs may reach the callback.

Cases cover competing block reasons, missing accounts, key-required and
keyless providers, old records without optional fields, false and true credit
flags, localized and plain blocks, and local, remote, absent and AI senders.
An AI root inside AI and explicit false flags exercise extra runtime shapes.
There are 12 account branches, three credit settings and 20 sender/answer
pairs for each of three short names, plus 36 long-name cases. Names include
Korean, emoji, combining text, empty text, control characters and 2,048
Korean characters.

## Structure and timing

The runner compares hand and emitted Rust layouts, signatures, operation
order, copies, pushes and map accesses for 14 types and nine functions.
All product functions are loop-free. The table lists ownership and potential
allocation sites, including the ordered call trace. Copies of records clone
only their present owned contents.

| Pruv function | Inputs and result | Copies and collection operations in both implementations |
| --- | --- | --- |
| provider_block | borrowed text and key to optional block | own both strings, empty argument vector |
| delegation_account_block | borrowed account and auth to optional block | trace IDs, auth text and optional wire or provider_block |
| delegation_account_readiness | borrowed optional account and info to optional readiness | trace ID, engine, name and info, move block fields |
| policy_accounts | mutable map and borrowed answer to optional readiness | one lookup, clone hit or insert owned key and cloned answer, clone miss result, trace misses |
| policy_candidates | mutable vector and borrowed login | trace engine, replace first name with owned login |
| scheduled_default_credit_use | boolean result | none |
| scheduled_session_creator | borrowed answer to optional readiness | trace ID, clone present record and set false |
| local_schedule | copyable root to boolean | none |
| schedule_origin_of | borrowed optional sender to boolean | trace session and turn only on fallback |

The optional loaded smoke measures the whole typed fixture in process on
the first case, including trace construction and adapter work, excluding
text decoding and output encoding. It uses 10 alternating pairs of 2,000
iterations per backend and flags median elapsed-time ratios of at least 1.5x.
It does not measure the surrounding Lair service.
