# System resources shadow

The target is all 16 files in Lair's `src/backend/system-resources`. The
`detail` suite uses Lair `8529fd6d7` and the other 14 use `8df146059`.
This is an offline differential judge for typed kernels. It
does not attach to a running Lair instance. The neighboring input, request
and shared types establish the public shapes for `system-resources`,
`system-resources-cleanup` and `local-model-unload`. Request validation
and the application handlers are outside the module.

## Reproduce

Use Python 3.9+, Git, tar, a Node build with `stripTypeScriptTypes`
(tested with v26.4.0), rustc and a release build of pruvc. The compiler's
adjacent `deps` directory must contain the matching serde_json and sha2
rlibs. Run from the repository root. Set `PRUVC` to reuse a release binary
in another checkout. The default is `pruvc-rs/target/release/pruvc`.

```sh
export LAIR=/Users/spica4345/Projects/lair
python3 bench/l3/sysres/run.py -v
python3 bench/l3/sysres/run.py -v detail
python3 bench/l3/sysres/run.py --time cache
python3 bench/l3/sysres/gaps/repro.py
```

All three implementations should agree on **512/512** cases across 15
suites. The detail-only run checks 19 cases. The cache-only run checks
7 cases before timing. The timing has no pass threshold.

Each run extracts a separate Git archive for each requested revision. Node
loads the archived TS in separate VM contexts, strips types, lowers one
constructor with parameter properties and replaces imports with explicit
fixtures. The test clock, PID, process table, filesystem results, command
outputs, model server responses and signal outcomes are synthetic.
The archived implementation cannot run host probes through those stubs.
The judge sends just the inputs to Rust. Each suite verifies Pruv before
emission, compiles both versions into one optimized executable and uses
the same typed adapter for both. Canonical JSON sorts object keys, keeps
array order and nulls, renders integral floats as integers, escapes
non-ASCII and disallows nonfinite numbers. Each case gets its own SHA-256.
A missing surrogate regression case or any mismatch between the three
implementations fails the run.

## Export and output map

| TS source | Public runtime API | Suite and observation |
|---|---|---|
| exec | runCommand, cacheForOneSecond | commands, cache — arguments, limits, stdout or failure, pending and settled reads |
| hardware | hardwareCache | cache — expiry, invalidation, retries and returned snapshot identity |
| disks | warmDisks, readDisks | disks, cache — mount labels, device changes, free and total bytes, stale reads |
| gpu-amd | invalidateAmdHardware, readAmdGpus, parseFdinfo, readAmdProcessVram, readAmd | gpu, retries, snapshot — sorted cards, busy and memory, per-PID DRM clients |
| gpu-mac | invalidateAppleHardware, readAppleGpus | gpu, retries, snapshot — accelerator names, utilization, unified memory |
| gpu-nvidia | invalidateNvidiaHardware, parseNvidiaApps, readNvidiaGpus, readNvidiaApps | gpu, retries, snapshot — UUID joins, device samples and PID/name/bytes |
| gpu-windows | invalidateWindowsHardware, readWindowsGpus, readWindowsGpuApps | windows, retries, snapshot — LUID groups, engine and memory counters, app usage and NVIDIA filtering |
| processes | normalizeStart, parseLstart, parsePs, parseWindowsProcesses, parseProcStat, applyLinuxCpu, readLinuxStats, sameStart, readProcessTable, childIndex, subtreeOf | process, detail — process rows, start identity, tick deltas, missing PIDs and tree visits |
| owners | withRunOwner, recordEngineRoot, liveEngineRoots, endedEngineRoots | process — injected owner context, live and ended roots, delayed identity, PID reuse and 200-entry retention |
| leftovers | selectLeftovers, summarizeLeftovers | cleanup — candidate order, count and memory |
| cleanup | cleanupLeftovers | cleanup — staged rechecks, signal trace, waits, skipped and stopped totals or read failure |
| local-model | ollamaUrl, localOllamaUrls, localOllamaUrl, loadedOllamaModels, unloadLocalModel | local — ordered origins, distinct models, target and unload decision, deadlines |
| memory-gate | memoryWait, MemoryGate | policy, gate — headroom, recheck, direct and automatic requests, reservation, wake, cancellation and timer traces |
| sample | readSummary, warmResourceSummary | summary, snapshot — CPU deltas, memory pressure, GPU samples, disk and cache transitions |
| detail | readDetail | detail — session, delegation, model, app and external rows plus selected probes. Disk and leftover payloads have separate suites |
| wire-summary | resourceSummaryForPeer | wire — full records, stable hardware tag, compact slots and optional detail fields |

## Calls represented by fixtures

* macOS and Linux use `ps -ax -o pid=,ppid=,pgid=,pcpu=,rss=,lstart=`,
  `ps -p <pid> -o lstart=` and `ps -ax -o pid=,lstart=`.
* macOS uses `/bin/df -kPl`, `/usr/sbin/diskutil info <mount>` (including
  `/`), `/usr/sbin/ioreg -r -d 1 -c IOAccelerator` on arm64 and a separate
  500 ms `/usr/sbin/sysctl -n kern.memorystatus_vm_pressure_level` probe.
* Linux and Windows use `nvidia-smi --query-gpu=uuid,utilization.gpu,memory.used --format=csv,noheader,nounits`,
  `nvidia-smi --query-gpu=uuid,name,memory.total --format=csv,noheader,nounits`
  and `nvidia-smi -q -d PIDS`.
* Windows uses the injected system PowerShell path with
  `-NoProfile -NonInteractive -Command <script>`. The four literal scripts
  in `commands/root.pruv` query process counters and creation ticks, logical
  disks excluding file-backed virtual drives, GPU counters and the DirectX
  registry. The judge checks the entire argument vector against TS.
* Queued commands have a 3 s timeout (8 s for PowerShell), a 2 MiB output
  cap, UTF-8 text, C locale, hidden windows and SIGKILL on timeout.
  Linux also reads procfs, PSI, sysfs DRM attributes and disk labels.
  The fixed revision uses file reads for AMD data. Neither rocm-smi nor
  vm_stat occurs in its command list.

## Limits and regression coverage

* **SYS-UTF16-1** — `detail/detail-split-surrogate` supplies 119 ASCII
  characters and a supplementary character. At `8529fd6d7`, TS drops
  the trailing high surrogate after cutting at 120 UTF-16 units. All
  three implementations return the 119 complete characters. This case
  uses the same equality check as every other fixture.
* TS local dates are judged in UTC. The process parser assumes that zone.
  The URL parser covers loopback origins and numeric IPv4 forms, with no
  general IDNA or WHATWG normalization. GPU text assumes tool-style ASCII
  whitespace and bounded counters. See the source contracts for limits.
* State machines replay ordered observations. Async context, actual I/O,
  concurrent promise scheduling, process identity probes and OS actions
  stay outside the kernels. The snapshot suite connects cold GPU command
  selection, raw output parsing and summary shaping. Other suites exercise
  cache lifetimes, detail parts and wire replies at separate typed seams.
* `--time cache` covers all six cache functions. It builds a temporary,
  dependency-free crate with `cargo build --release --offline`, prepares
  all seven traces outside the timer and warms both paths. Each of 12
  alternating pairs replays 100,000 passes of 41 steps in one process.
  The report includes ns/step, the median paired ratio, observed range
  overlap and the raw pairs. Separate processes replay the longest trace
  (volumes, eight steps) under macOS or GNU `/usr/bin/time` for peak RSS.
  This includes startup and input preparation. It cannot isolate a small
  difference in stack usage.
* Timing is limited to whole suites with matching structure. The previous
  process microbenchmark covered only a subset. The other 14 suites still
  have differences, including checks in verified Rust entry wrappers.
  The gate and disks judges use `--proven-entries`. The gate borrows sessions
  as a slice and keeps the normal host checks for mutable state and events.
  Request messages retain their optional text in both the policy and gate.
  The disks judge binds immutable inputs once before invoking the kernel.
  The normal judge still runs all suites. `gaps/repro.py` compiles independent
  examples and checks the current diagnostic or emitted Rust for each gap.
  Pass one or more IDs such as `ENTRY-VEC SLICE ENUM` to narrow the check.
  A changed result calls for reviewing the corresponding functions.
