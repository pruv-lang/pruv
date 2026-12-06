# LMAP-MQ browser effect decisions

This benchmark ports the pure decisions in Lair's `browser-tool-call.ts` lines 46–66 and the two limits in `browser-tools.ts` lines 27–28. The oracle pins each source line with SHA-256, strips TypeScript types with Node, and runs the source functions with a synthetic turn and pending-image map. The Rust harness replays the same wire rows through hand Rust and Pruv.

The result kinds are 0 for undefined, 1 for ended, 2 for timeout, and 3 for a browser result. Browser result codes are 0 for done, 1 for failed, and 2 for unknown. The oracle maps the eleven outcome strings in the order listed in the brief. Tab IDs are validated as UTF-8 bytes using the source's ASCII rule. The target returns 0 for a new tab, 1 for the fallback, and 2 when the host should keep the supplied ID. The step and image limits apply to the combined counts at 200 and 60, respectively.

## Gap rows

| Area | Source and port |
| --- | --- |
| Shape — target | TypeScript returns a string. The port returns a decision code and the host keeps the original ID for code 2. |
| Shape — result | TypeScript uses a union and an optional flag. The host maps them to integer tags and a boolean, with missing `acted` treated as false. |
| Shape — image budget | The host extracts four nonnegative `usize` counts from the turn and pending-image map and supplies zero for missing counts. Pruv supports `usize` for the entry parameters and byte indexes. |
| Contracts (LMAPKF-C1) | No gaps. All four public functions have verified postconditions. |

## Run

Use Python 3, Node with `stripTypeScriptTypes`, a built Rust Pruv compiler, rustc, and LLVM tools. Set `PRUVC_RS` to the compiler path if the shared runner cannot locate it. The source copy must contain the two pinned TypeScript files under `src/backend/`. From the repository root, run:

```sh
python3 bench/l3/browsereffect/run.py \
  --lair-copy bench/l3/browsereffect/.lair-copy --perf --rounds 3
```

`--seed` defaults to 2026 and `--random` defaults to 2000 cases each for tab IDs and image budgets. The harness alternates hand/Pruv order for each timing round and reports the Pruv/hand ratio. The mutation pass disables proof checking for the four changed Pruv bodies so each mutant must disagree with the runtime oracle.
