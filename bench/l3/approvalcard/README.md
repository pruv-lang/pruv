# Approval card

This benchmark ports display decisions from the Lair browser approval card at `fc7754176`.

| Entry | Result |
|---|---|
| `handoff_status` | Status or agent handoff kind |
| `action_scope_label` | Once, Project or Empty |
| `remember_of` | Whether remember is exactly boolean true |
| `approval_file_size` | An integer or tenths value with its unit |
| `clamp_rect` | Normalized binary64 Rect |
| `fill_summary` | Kind fallback and inclusion of section and count |

The judge checks the exact raw labels for once and project and the empty string for project-all before encoding them as variants. The accepted-card detail drops the empty string. The harness owns localization, DOM, image loading, CSS rendering and byte values outside the verified range.

## Checks

Run from the Pruv worktree root with Python 3, Node with `node:module.stripTypeScriptTypes`, rustc, clang and the release Pruv compiler.

```sh
python3 bench/l3/approvalcard/run.py cases --lair-copy /path/to/pinned-lair
python3 bench/l3/approvalcard/run.py mutants --lair-copy /path/to/pinned-lair
```

Without `--lair-copy`, the runner reads the pin from `LAIR_REPO` (default `~/Projects/lair`). The judge verifies the line ranges and SHA-256 values in `lair-lines.json` before executing the selected TypeScript expressions. The contract ranges are verification inputs. Geometry checks compare raw Rect bits on both Pruv backends and compare the scaled percentages with the pinned CSS output.

`PRUVC_RS` defaults to `pruvc-rs/target/release/pruvc`. The LLVM runner links the complete module through `tests/llvm_lto.py`. Performance is held by the documented `fill_summary` structure gap. See NOTES-GAPS.md (`pruv-internal/notes/bench/l3/approvalcard/NOTES-GAPS.md`).
