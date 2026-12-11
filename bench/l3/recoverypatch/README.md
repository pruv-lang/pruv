# Recovery patch

This bench covers the typed call to `applyRecoveryPatch` at Lair `fc7754176`,
before the save path's validation, persistence and notifications. It verifies
the SHA-256 of the three whole source files before loading the external
TypeScript cuts. Node 26 provides the type stripper.

```sh
python3 bench/l3/recoverypatch/run.py --lair-repo /path/to/lair
python3 bench/l3/recoverypatch/run.py --lair-copy /path/to/pinned/source/tree
```

The judge compares full results, undefined optional flags, read-only note
omission, wire error fields and both inputs after the call. It disables
each required behavior in a separate source mutation and identifies the
fixed case that detects it. The compiled lanes independently compare
`removal_index` against the original decision applied to one removal from the
current order. They do not invoke the hand implementation to fill the patch
lane. See `gaps/` for the whole-patch blockers and exact repros. Performance
is gated on whole-function structural parity.
