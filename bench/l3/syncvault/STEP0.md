# Step 0 — pure sync vault decisions

- Project the KDF object at the host boundary. Preserve object presence, JS integer status for N, strict numeric equality for r and p, and string status for salt. Project unrepresentable numbers to zero, which cannot match an accepted value. Carry salt length in UTF-16 units. Use the pinned shared constants. No validated record is reused across entries.
- Check the N range before the power-of-two test. The signed JS 32-bit test agrees with i64 bitwise arithmetic for positive N up to 2^30. Larger N cannot pass the range gate.
- Keep maxmem arithmetic in i64. Allow 0..2^30 for N and 1..8 for r to exercise the base and cap transitions, including the otherwise unreachable cap with production KDF values.
- Build each result with one append-only owned buffer. Inputs are borrowed valid UTF-8 and delimiters are literal.
- Give layout a signed result: a nonnegative body length (including zero on a 28-byte file), or a negative reason code. On success the offsets are 0, 12, and 12 + body length, ending at the input length. After the length gate, the host reports success, authentication failure, or gunzip failure. Decompression and its output limit remain on the host.
- Exercise the pinned TypeScript with stubbed crypto and unzip calls that observe slices and inject host events. Use an alternating trace with distinct long builder inputs to catch field reordering and stale state. Compare whole UTF-8 results.
