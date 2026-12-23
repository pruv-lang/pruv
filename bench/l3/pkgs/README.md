# Shared packages

Pruv packages for JSON (json, jstr, lex, parse, lines, access), output tails (tail) and code shared by
several programs. Each root has a `mod DEP;` line for every package it names as `crate::DEP::`.

- `bytes` (`copy_span`), `text`, `names`, `time`, `turns`; `turns` calls `crate::bytes::copy_span`.
- `args`, `transport` for child processes, used by `bench/l3/mcp`; `transport::receive` takes the line cap as a parameter
  (`1 <= cap <= 8388608`; mcp passes 4194304).
- `framing`, which also owns `limit_line_bytes` / `limit_drop_head`.
- `collate` exposes `crate::collate::compare(a, b, numeric, base)` for stable `sort_by` callbacks.
  It returns -1, 0 or 1 in English root order, with optional numeric ordering and base sensitivity.
  For JS UTF-16 tie-breaking use `crate::collate::code_units_cmp(a, b)`. Pass
  `--rust-extern pruv_collate=<repo>/bridge/collate` and link the same crate into the host.
  See `bridge/collate/parity/pruv/root.pruv` for an example.

Each package has a `pruv.json` (version 0.1.0).

Dependency graph (package -> packages it mounts):

    json   -> (none)          lex    -> (none)          tail   -> (none)
    bytes  -> (none)          text   -> (none)          names  -> (none)
    args   -> (none)          collate -> (none)
    jstr   -> json            parse  -> json, lex
    lines  -> json, lex, parse
    access -> json, jstr
    time   -> json, jstr, access, text
    turns  -> bytes, text
    transport -> tail
    framing -> lines

Programs such as `bench/l3/mcp` compile with `--manifest pruv.json`. A program manifest depends only on the
packages its own files name directly (`../pkgs/NAME`). After changing a package, rerun the tests of every program
that depends on it.

`bench/l3/lib` holds flat module copies for the `--lib` tests.
