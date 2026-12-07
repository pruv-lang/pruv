# Browser tab strip (LMAP-SW)

Pure tab-strip decisions from Lair at `6fc47362c`. The judge evaluates consecutive TypeScript source cuts. The two implementations use the same decisions and function order.

## Redesign

| Artefact | Representation |
|---|---|
| Optional owner chains and truthiness | Four `Option<String>` fields in handoff, takeover, owner, shared order. Skip absent and empty IDs. |
| URL host | The host computes `url_host: Option<String>`. The packet encodes it with a presence bit followed by the UTF-8 bytes on success. The harness puts the parsed host in `Tab.host`, using the original URL for absent or empty hosts, matching `hostOf`. |
| PreviewTab | `Tab` holds id, title, url, host, owner IDs, last_used, favicon and the flags used by the port. Takeover uses `has_take` plus `TakeState` (sw3 / LMAPSC-G1). |
| Look and dependencies | `Look` holds `Tip`, engine kinds with presence flags, badge and tooltip flags, and a byte-prefix favicon flag. The host retains text, i18n arguments and favicon data. `Who` and dependency flags replace nested optional chat records (sw4 / LMAPRS-G1). |
| Groups and placed set | Scan for the first owner occurrence, then scan members in desktop order. Append to fresh row vectors (MAIN-RI1). |
| Entry union | `ERow` with `EKind`, an ID, grouped, perm and an i64 count (sw5 / LMAPPLAN93-G3 and sw2 / LMAPSB-G2). Positions use usize. |
| Collapsed groups and active tab | Explicit collapsed IDs and optional active ID. Hand Rust takes a slice and `Option<&str>`. |
| Defensive checks | Contracts cover bounds and observable boundary values. See Notes for proof coverage. |


## Run

Use Node with `node:module.stripTypeScriptTypes`, the Rust Pruv compiler, Rust, and clang. From the repository root:

```sh
python3 bench/l3/tabstrip/run.py --only structure
python3 bench/l3/tabstrip/run.py --only cases --lair-copy .briefs/lair --seed 1 --random 4000
python3 bench/l3/tabstrip/run.py --only mutants --lair-copy .briefs/lair --seed 1 --random 4000
python3 bench/l3/tabstrip/run.py --only perf --lair-copy .briefs/lair --rounds 9
```

The runner uses `PRUVC_RS` when set and links the LLVM lane through `llvm_lto.bench_link_args`. The judge uses the pinned Git revision when a local source copy is omitted. The structure check compares executable functions and their visibility. The contract-only predicate is erased before code generation.

## Results

```text
structure: 17 functions, 6 pub, diff = 0
LMAP-O: 5 cuts of consecutive lines at 6fc47362c
cases: 10379 cases, KD=0
rs/rust: 10379 cases, 0 differences
rs/llvm: 10379 cases, 0 differences
survivors: []
```

The cases include 6,379 boundary fixtures and 4,000 random fixtures at seed 1. The 18 mutants were split between nine oracle detections and nine verifier rejections. The last-wins tie mutant received `verify_unknown` on the tie invariant.

### Performance smoke

Local macOS arm64, nine rounds of 10,000 calls. The baseline and both backends matched the oracle in all smoke cells. Timing and allocation counts cover prepared kernel calls. Peak RSS includes process startup and input preparation.

| Cell | Lane | Median ms/round | Allocations/round | Max RSS KiB | Time / hand |
|---|---|---:|---:|---:|---:|
| `strip_rows-S` | hand | 33.827 | 812,848 | 3,184 | 1.000x |
| `strip_rows-S` | rs/rust | 36.709 | 812,848 | 3,168 | 1.085x |
| `strip_rows-S` | rs/llvm | 35.538 | 812,848 | 3,728 | 1.051x |
| `strip_rows-M` | hand | 109.064 | 1,012,659 | 3,248 | 1.000x |
| `strip_rows-M` | rs/rust | 113.070 | 1,012,659 | 3,232 | 1.037x |
| `strip_rows-M` | rs/llvm | 113.020 | 1,012,659 | 3,728 | 1.036x |
| `last_user_tab-S` | hand | 2.215 | 8,750 | 2,080 | 1.000x |
| `last_user_tab-S` | rs/rust | 3.877 | 8,750 | 2,080 | 1.750x |
| `last_user_tab-S` | rs/llvm | 2.670 | 8,750 | 2,496 | 1.206x |
| `look_of-grid` | hand | 0.072 | 0 | 4,896 | 1.000x |
| `look_of-grid` | rs/rust | 0.081 | 0 | 4,912 | 1.121x |
| `look_of-grid` | rs/llvm | 0.397 | 0 | 5,408 | 5.514x |


PC Linux measurements are pending. The supplied Linux runner writes temporary files and changes a remote checkout, outside the delegated copy. The macOS LLVM time ratios for the owned `Vec<Tab>` cells were 1.051x and 1.036x for the two strip cells and 1.206x for the last-user scan. These are smoke results for the shapes tracked by GAPFIX-3C, LMAPRV-P1, GAPFIX3C-N1, and LGOWNOUT-L1.

## Notes

- Verified contracts include first-wins ties across all eligible tabs, exactly one interior separator when both parts are non-empty, no separator otherwise, positive head counts, exact singleton head counts, the group's permission OR, and the exact visible count given the input rows.
- The general equality between a head count and its matching input members remains an oracle check. The verifier did not establish the one-step aggregate invariant over optional owner strings.
- The full row ordering and the bound on tab rows by own plus remote remain oracle checks. The row proof bounds each scan and preserves the prefix for separator and head checks. It does not establish a distinct source index for every emitted tab row across group scans.
- The port covers the requested pure decisions. The host is responsible for DOM updates, events, and rendering labels, tooltips, badges, and favicon data.
