# LMAP-TE redesign (step 0)
Historic notes of the first port; LMAP-ADO replaced these shapes (see README.md).

- Use te1f for the direct route result and te1d for link routes.
- Separate tunnel verdict from argv (te3b). Keep command argv as a vector.
- Separate removal text and count. Keep the key-entry vector (te4c).
- Return flags for units and firewall kinds (te5c). Retain profile order at the host boundary.
- The host parses Windows JSON and encodes link components. Account validation uses the ASCII subset.
- Reuse sshline validators and the sshkeyscan remote-port predicate.

## Implementation notes

- The route scanner validates borrowed slices. The link parser materializes the user
  and host only after it checks for duplicates.
- Pair construction returns a typed vector in source order. URI encoding happens
  at the host boundary and the judge checks the final serialized values.
- The pinned TypeScript source lives in the task inputs. The judge verifies its
  hash and executes its exact function slices with Node.
- The local verification machine is macOS arm64. The LLVM host uses Clang 23
  and the matching ThinLTO library through the repository's link helper.


## Local verification

- Structure check passed with 35 matching public functions.
- Default seed ran 651 boundary cases and 1,000 seeded cases on each backend.
  Both hand Rust and the port matched the spec judge. The raw Lair oracle differed
  on 111 cases covered by the known differences.
- All 16 mutants were killed. Two were rejected by contracts and 14 by cases.
- The table records the median of nine alternating rounds. Ratios are port / hand.
  Allocation and reallocation calls were counted in a separate binary over 100
  benchmark calls per cell.

| Backend | Cell | Time | Peak RSS | Allocation calls (port / hand) |
| --- | --- | ---: | ---: | ---: |
| rs/rust | `parse_ssh_route-S` | 1.238× | 0.991× | 200/200 |
| rs/rust | `parse_ssh_link-M` | 0.886× | 0.991× | 1800/1800 |
| rs/rust | `build_tunnel_args-S` | 1.091× | 0.983× | 5000/4500 |
| rs/rust | `split_outside_quotes-M` | 1.270× | 1.009× | 20700/20700 |
| rs/rust | `parse_authorized_key_lines-L` | 1.523× | 1.007× | 1450900/1175900 |
| rs/rust | `removed_text-L` | 1.092× | 0.993× | 1176300/1176300 |
| rs/rust | `classify_ssh_failure-M` | 0.625× | 1.000× | 0/0 |
| rs/rust | `parse_systemd_units-M` | 1.109× | 1.000× | 0/0 |
| rs/llvm | `parse_ssh_route-S` | 0.678× | 0.991× | 200/200 |
| rs/llvm | `parse_ssh_link-M` | 0.932× | 0.991× | 1801/1800 |
| rs/llvm | `build_tunnel_args-S` | 1.178× | 0.958× | 5000/4500 |
| rs/llvm | `split_outside_quotes-M` | 2.424× | 1.000× | 20700/20700 |
| rs/llvm | `parse_authorized_key_lines-L` | 2.195× | 1.007× | 1450900/1175900 |
| rs/llvm | `removed_text-L` | 1.586× | 0.974× | 1176300/1176300 |
| rs/llvm | `classify_ssh_failure-M` | 0.583× | 1.009× | 0/0 |
| rs/llvm | `parse_systemd_units-M` | 1.632× | 1.000× | 0/0 |

Cells above 1.5× in this smoke run stay outside the performance gate.

- Both `parse_authorized_key_lines-L` lanes copy owned fields when pushing a
  matched record into the result vector. Passing the matched record directly
  to `vec_push` was rejected with `foreign_move`. The LLVM allocation cost
  is in the LGMAPL3-P1 family. Each port made 275,000 extra allocation calls
  across 100 invocations.
- LLVM `split_outside_quotes-M`, `removed_text-L`, and `parse_systemd_units-M`
  fit the LMAPDV-P1 / LGLLVM7-O1 byte-loop and builder family. The allocation
  counts matched hand. The earlier three-round run on the same source measured
  1.054×, 1.266×, and 1.566× respectively, so the exact cost of the first two
  needs confirmation on the gate machine.
- Linux/PC measurements and the external `linuxrun.sh` were outside the
  workspace run. The rejected entry shapes are recorded in README.md using
  the supplied reproductions.
