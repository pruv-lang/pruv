# tsserve (LMAP-FG / LMAP-AEJ)

Port of the decision half of Lair `src/remote/tailscale-serve.ts` at commit **fc7754176** (`/Users/spica4345/Projects/lair`),
with the serve constants and commands of `src/remote/route-guide.ts:36-50` and the reserved port declaration at
`src/remote/shared.ts:1226`. The process runs (`run`, `tailscaleBinary`),
`exclusive`, mark read / write / remove, `JSON.parse` / `parseJson`, the map lookups by key, `deniedHint`
(`process.platform`) and `t(...)` stay on the host; the host passes the read fields and gets phase codes back.

## Pieces

| TS (line) | Pruv (`root.pruv`) and hand Rust (`hand/tsserve.rs`), same shape |
|---|---|
| route-guide.ts 36-50 | serveargs copies (see below) |
| `SUGGEST_PORTS` 21 | `suggest_count()` 3, `suggest_port(i)` 8443 / 4443 / 10000 |
| `isApprovalUrl` 26 | `is_approval_url` byte rule (`trim_lo` / `trim_hi`, `lit_at`, `lower`, `int_tail`, `url_end`) |
| `target` 87 | `target(port)` = serveargs `local_target` |
| `addressOf` 89 | `has_dns`, `dns_hi`, `address_of(raw dns, serve_port)`, `serve_key` (`dns:port` for the host lookups) |
| `baseState` 93 | host record; `command` / `offCommand` = `tailscale_serve_command` / `tailscale_serve_off_command` |
| `sameTarget` 103 | `same_target` alloc-free (`norm_at`, `find_localhost`) |
| `reason` 115 | `reason` (ASCII trim, 200 UTF-16 units via `unit_size` / `reason_end`), `fail_reason` (serveOn / serveOff tail) |
| `usesPort` 163 | `uses_port(tcp_hit, web_keys, serve_port)`, `ends_with_port` |
| `usedPorts` 169 | `used_ports(tcp_keys, web_keys, funnel_keys) -> Vec<i64>` (`port_number`, `key_port`, `after_colon`) |
| `firstFreePort` 183 | `free_port(used, current)` (0 = none), `has_port` |
| `inspect` 194–263 | `pick_serve_port`, `owned_here`, `serve_text_empty`, `inspect_phase -> phase + sub·16 + flag·256`, `phase_of` / `sub_of` / `flag_of`, `has_address` |
| `serveOn` 286–310 | `serve_on_gate`, `serve_on_check`, `serve_on_after`, `is_denied` (`has_ci`) |
| `serveOff` 316–342 | `serve_off_gate`, `off_plan`, `serve_off_after`, `is_denied` |
| `readOwnedMark` 123–131 | Host decodes the JSON fields and `canvas_mark_port` validates the optional integer. |
| `openCanvas` 349–359 | `canvas_backfill`, `canvas_open_port`, `canvas_vacant`, `canvas_open_after` |
| `closeCanvas` 365–375 | `canvas_close_before`, `canvas_close_after` |

Phase codes: 0 missing, 1 error, 2 needs-login, 3 needs-machine-auth, 4 stopped, 5 conflict, 6 on, 7 ready,
8 needs-approval, 9 denied. Error sub: 1 status, 2 notReady, 3 noDns, 4 serve status failed, 5 config unparsable.
Conflict sub (existingProxy kind, host makes the text): 1 foreground, 2 funnel, 3 `TCP <fwd>`, 4 TCP, 5 proxy text,
6 Path text, 7 'text', 8 '/'. Flag: on -> owned; ready -> remove the stale mark; serveOn after -> write the mark;
serveOff gate -> notOwned; serveOff after -> remove the mark. Gates return -1 for "go on". Step 0 table:
work/lmapfg/NOTES.md.

Host prep (judge.mjs does it the host's way): ports are integers (the Lair callers pass `isValidServePort` values);
config shapes are objects / null / absent (no arrays, no `__proto__` keys); the host looks up `TCP[String(port)]`,
`Web[dns:port]`, `AllowFunnel[dns:port] === true` and concatenates the Foreground sessions' keys.

### serveargs copies

Copied unchanged from `bench/l3/serveargs/root.pruv` (LMAP serveargs port of route-guide.ts; lines there):
`is_valid_serve_port` (10), `default_tailscale_serve_port` (17), `local_target` (452, used as `target`),
`tailscale_serve_args` (462), `tailscale_serve_off_args` (475), `tailscale_serve_command` (519),
`tailscale_serve_off_command` (527), with their private helpers `https_flag`, `push_word`, `command_of`.

## Files

| File | |
|---|---|
| `root.pruv`, `pruv.json` | the Pruv port (63 functions) |
| `hand/tsserve.rs` | hand Rust, written first, the shape reference |
| `judge.mjs` | Node judge: 25 pieces (252 lines) cut from the Lair copy (LMAP-O form), host prep, spec and lair answer per case |
| `harness.rs` | `cases <file>` drives inspect / serveOn / serveOff on both lanes; `perf <n> <cell> <lane>` |
| `run.py` | cases (fixed + random, judged), 24 mutant intents, separate smoke perf |

Run:

```
python3 bench/l3/tsserve/run.py --only cases          # git show fc7754176 from /Users/spica4345/Projects/lair
python3 bench/l3/tsserve/run.py --only mutants
python3 bench/l3/tsserve/run.py --only perf [--rounds 9]
python3 bench/l3/tsserve/run.py --only cases --lair-copy DIR   # DIR holds src/remote/{tailscale-serve,route-guide,shared}.ts at fc7754176
```

Both back ends (rs/rust, rs/llvm) run each time. The default command compares the fixed suite and 20,000 seeded cases, then
checks the mutants on both backends. Run `--only perf` on a quiet machine after
checking function shapes. The performance runner alternates hand and compiled
Pruv processes and records time, allocations, peak heap, and maximum RSS.

## Judge

The judge verifies SHA-256 for all three Git blobs. The runner verifies that each
cut matches upstream lines and checks the command, canvas and constant ranges.
It applies all four KD transforms together for the spec and separately to label
differences against Lair. Hand Rust and both compiled Pruv lanes compare against
the spec.

Work and canvas status and action responses come from separate scripts. The
projection includes the work outcome, script view and ordered CLI arguments,
work/canvas mark write attempts, successful writes, removals and the final mark
including its optional canvas port. The repeated off fixture checks the mark
after both attempts. Host lookups pass the selected handler keys into
`canvas_vacant`, so a non-root entry or an occupied TCP entry blocks opening.
A fresh work mark must be written before canvas setup. The off plan uses the
captured mark, closes its stored canvas port first when appropriate, and stops
before work off on a canvas-close failure.

## Known differences (KD)

| KD | Where | Lair | Port (spec) | Cases |
|---|---|---|---|---|
| KD-1 | `trim()` in sameTarget, reason, DNS name, serve text | Unicode white space trimmed | ASCII white space only | 135 (+4 KD-4, +4 KD-2, +1 KD-3) |
| KD-2 | `reason` | `slice(0, 200)` may end on a lone high surrogate | the whole pair is dropped | 77 |
| KD-3 | `usedPorts` `Number(key)` | fraction / exponent / hex / octal / binary / Unicode spaces | ASCII trim, optional `+`, digits only | 82 |
| KD-4 | `isApprovalUrl` `new URL` | WHATWG parse (userinfo, tab / LF inside, percent / IDNA host, `https:login…`) | byte rule (prefix `https://login.tailscale.com`, optional `:port` <= 65535, then end / `/?#\`) | 99 |

## Behaviour split (intent / bug / accident)

- Intent: conflict before on; a handler is "on" only when it proxies to this Lair port, and "owned" only with a mark of
  this node, this port and target; the suggested port is the first free one of 8443 / 4443 / 10000; serveOff refuses an
  unowned entry unless forced; a stale mark on a ready port is removed.
- Bug (ported fixed, KD rows): Unicode trim and the WHATWG URL parse are beyond the byte rules the real inputs need
  (KD-1, KD-4); the 200-unit cut may split a pair (KD-2); `Number` accepts forms no serve key has (KD-3).
- Accident (kept): `exit null` when no exit code; `TCP ` + empty TCPForward when it is ''; `'text'` / `'/'` as
  existingProxy; `needs-approval` wins over `denied`.

## Earlier FG results (efbc399e, 2026-12-05)

| Check | rs/rust | rs/llvm |
|---|---|---|
| verify + compile | ok | ok |
| cases (3465, PC Linux lane) | 0 unexplained differences, hand and Pruv | 0 unexplained differences |
| mutants | 20/20: 8 rejected by the verifier, 12 detected by cases | 20/20, same |

Mutants rejected by the verifier (ensures): status-error-sub, login-is-auth, suggest-first-4443, free-ignores-current,
off-ignores-owned, off-keeps-mark, approval-after-denied; (invariant_preserved): reason-201. Detected by cases (same
count on both back ends): tcp-https-only 9, on-owned-any-target 6, ready-remove-any-port 92, proxy-before-path 82,
url-port-any 29, target-keeps-slash 163, denied-one-text 20, null-not-empty 6, web-port-no-colon 18,
address-443-port 559, address-on-dns-error 311, port-no-plus 36.

## Earlier FG structure at efbc399e

| | hand | Pruv |
|---|---|---|
| fns (names, order) | 57 = the same 55 + `at` / `len` byte shims | 55, same list and order |
| loops | 26 `while` | 26 `while` |
| branches | same `if` / `else if` chains | same |

Structure diff = 0 (the two hand shims stand for Pruv's `str_byte_at` / `str_len`; Rust tail expressions are
`return` in Pruv).

## Earlier FG perf (smoke, loaded)

Mac, load average 5.09 / 12.67 / 14.35, median of 9 rounds, ratio Pruv / hand; check sums equal on every cell.
`used_ports` = 100,000 calls over one generated TCP / Web / AllowFunnel key set; `same_target` = 100,000 calls over 64
targets around the `http://127.0.0.1:port` shape; `inspect_phase` = 1,000,000 calls over 64 generated input rows.

| Cell | rs/rust ratio | rs/llvm ratio | allocs Pruv / hand |
|---|---|---|---|
| used_ports 100,000 | 0.796 | 0.818 | 16 / 16 |
| same_target 100,000 | 0.971 | 1.076 | 0 / 0 |
| inspect_phase 1,000,000 | 0.994 | 0.912 | 0 / 0 |

No cell is >= 1.5x. rs/llvm same_target 1.076: smoke only, owed to REMEAS-2.

## Perf (PC Linux, REMEAS-5, K=5) — superseded by REMEAS-9 below

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 21.9-27.1 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | used_ports n=100000 | 0.937 (0.585-1.002) | noise band (under median) |
| rs/rust | same_target n=100000 | 0.951 (0.661-1.151) | noise band (under median) |
| rs/rust | inspect_phase n=1000000 | 1.026 (0.962-1.091) | noise band (over median) |
| rs/llvm | used_ports n=100000 | 0.976 (0.832-1.087) | noise band (under median) |
| rs/llvm | same_target n=100000 | 1.096 (0.934-1.142) | noise band (over median) |
| rs/llvm | inspect_phase n=1000000 | 0.891 (0.779-1.088) | noise band (under median) |

## Perf (PC Linux, REMEAS-9, K=5)

Measured 2026-12-06 on main e764f539, perf mode of run.py with 15 rounds; WSL 1-min load 2.0-2.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | used_ports n=100000 | 0.938 (0.910-1.014) | noise band (under median) |
| rs/rust | same_target n=100000 | 0.866 (0.843-0.870) | at or under hand |
| rs/rust | inspect_phase n=1000000 | 1.002 (0.981-1.013) | noise band (over median) |
| rs/llvm | used_ports n=100000 | 0.923 (0.882-0.970) | at or under hand |
| rs/llvm | same_target n=100000 | 0.988 (0.974-1.003) | noise band (under median) |
| rs/llvm | inspect_phase n=1000000 | 1.067 (1.058-1.079) | over hand in every run |
