# Preview proxy gates

This benchmark ports the pure parts of Lair `src/desktop/preview-proxy.ts` at commit `5f14b25b`
(the file is unchanged at Lair HEAD). Line numbers at that commit: `HOP_BY_HOP` 31, `isLocalName`
34-39, `splitAuthority` 42-47, `authorized` 71-74, `reason` 106, request handler gate order 113-118,
CONNECT gate order 141-146. The Node judge asserts each excerpt at its pinned line, then loads the
real module with fake `createServer` / `httpRequest` / `netConnect` / `randomBytes` and drives the
real request and CONNECT handlers: it observes the status written (407, 400, 501), whether and
where the dial happened (opener or `netConnect`, port), the forwarded and replied header names,
the recorded refusal reason and the exported `isLocalName`. `splitAuthority` is read straight from
the loaded module.

The host owns `createServer`, `new URL` (it passes protocol / hostname / port facts), `httpRequest`,
`netConnect`, tunnels, the opener, `randomBytes`, `timingSafeEqual`, the 407 / 502 writing and `t()`.
Hand Rust walks bytes as `u8` / `usize`, never widened to `i64` (LMAPHE-S1).

| Entry | Meaning |
| --- | --- |
| `is_ipv4(text)` | Node `isIPv4`: four decimal octets 0..255, no leading zeros. |
| `is_local_name(host)` | `isLocalName`: trim, ASCII lower-case, one `[ ]` pair, one trailing dot, `localhost`, `.localhost`, `::1`, `127.x.x.x`. |
| `split_authority_ok(text)`, `authority_port(text)`, `authority_host(text)` | `splitAuthority` as a flag, the port (0 when null) and the host text (empty when null). |
| `hop_by_hop(name)` | The nine fixed names, compared case-sensitively (Node hands over lower case). |
| `auth_ok(given, expected)` | Length equality then byte equality of the `Proxy-Authorization` text. |
| `request_gate(authorized, url_ok, protocol_http, has_upgrade)` | 0 pass, 407, 400 or 501, in that order. |
| `default_port(port_text)` | `Number(target.port \|\| 80)`; -1 outside the contract (non-digit or over 5 bytes). |
| `reason_pick(message, code)` | 1 message, 2 code, 3 `String(error)`. |

Known decisions:
- KD-QH-1: `toLowerCase()` is ASCII only. No non-ASCII char lower-cases into a letter of `localhost` (Kelvin sign gives `k`, `İ` gives two chars), so the results are identical; the judge covers those chars. Hosts are valid UTF-8 (no lone surrogates).
- KD-QH-2: JS `trim()` whitespace is ported exactly (`space_at` forward, `space_before` backward, U+0085 / U+180E / U+200B are not whitespace).
- KD-QH-3: `timingSafeEqual` stays on the host; `auth_ok` is a plain compare for the gate semantics and is not constant time.
- KD-QH-4: `has_upgrade` is the truthiness of the header (an empty `Upgrade:` is false); `default_port` takes the URL's normalized port text.

Run: `python3 bench/l3/proxyauth/run.py --only cases|mutants|perf` with the pinned Lair copy in
`bench/l3/proxyauth/_lair` (untracked). Perf is a smoke on PC Linux with time and memory.
