# clipath (LMAP-NP)

Pure parts of Lair `src/desktop/cli-install.ts` (395 lines, Lair commit d0be5789; identical to 417befa1). Filesystem, `process`,
the registry, PowerShell spawning and the WM_SETTINGCHANGE broadcast stay on the host.

## Pieces
- `link_kind` — `linkKind` (l69-77) over host facts: missing / not a symlink / points at our shell.
- `resolve_posix` — `path.posix.resolve(base, target)` for an absolute base (lexical: `.`, `..`, `//`, trailing `/`).
- `points_at` — `pointsAtShell` (l60-66): resolved target vs shell, else the host's realpath pair.
- `on_path` — `localBinOnPath` (l79-82): split on `:`, skip empty, resolve against the host cwd, compare.
- `unix_status` — `unixStatus` ladder (l84-91); `install_decide` / `uninstall_decide` — verdicts of `unixInstall` / `unixUninstall` (l93-114).
- `path_edit_code` / `path_edit_text` — the Windows user-Path edit of `PATH_SCRIPT` (l124-186): Norm, split on `;`, ExpandString match
  (host passes the item expansions joined by NUL), add / remove, `has` / `changed` / delete codes.

## Run
`python3 bench/l3/clipath/run.py --lair-copy bench/l3/clipath/lair-copy [--perf --rounds 3]` (Node judge, hand Rust, Pruv rs/rust and rs/llvm,
9 mutants). The unix pieces are judged by the Lair lines themselves (SHA-256 asserted) against fakes; the Windows part is judged by a line-by-line
JS translation of the PowerShell text (script hash asserted). `lair-copy/` holds the pinned TS file.
