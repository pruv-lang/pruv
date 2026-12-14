# Git history shadow

The source is Lair a7f495457, `src/backend/git-history.ts`. The oracle loads the
archived TypeScript and replaces the Git transport with synthetic byte streams
and exit statuses. No subprocess runs Git against a fixture repository. No
network, account, user history or worktree is involved.

Run `PRUVC_RS=/path/to/pruvc python3 bench/l3/githistory/run.py` with the release
compiler, its Cargo dependency directory, the pinned Rust toolchain, LLVM 22
and Node with type stripping. Set LAIR_REPO or supply `--lair-copy DIR`. The
runner shares the verification and linking steps in ../search/run.py. It checks
**173** outputs in each lane. SHA-256 values for the TS, hand, generated Rust
and LLVM lanes are saved in work/hashes.json.

## Contract

- The entry points are pure parsers and result builders. The caller supplies
  command output and status. The host is responsible for running commands,
  scheduling requests and delivering wire errors. Wire messages are compared
  as text and key, without the translation service or argument objects.
- `repo_state`, `git_line`, `checked_path`, `header`, `read_issue` and `list`
  cover prefixes, invalid paths, IDs, errors, probes, moved refs and log pages.
  `detail`, `file_history` and `commit_file` cover parent choice, truncation,
  NUL records, renames, byte escapes, root commits, BOMs, binary data and
  invalid UTF-8. A missing optional path or parent is the empty string.
- `read_refs`, `summary`, `fallback_refs`, `sync_sets`, `badge`, `tips` and
  `related` handle remote configuration, symbolic references, counts, branch
  marks and tip scopes. These components are judged individually, including
  cached and uncached output. No asynchronous command orchestration is timed.
- The scope is Git's integer output within the JS safe range and valid UTF-8
  paths. The first diagnostic line and the commit body drop a split pair
  at 300 and 20,000 UTF-16 units respectively. The latter still reports
  truncation. Both boundaries have dedicated cases.
  Optional borrowed field extraction is documented in gaps/get.pruv. There
  are no trusted product helpers. ../githist supplies the shared OID, path,
  track-count, decoration and name-status routines.

## Shape relative to hand Rust

| Functions | Difference |
|---|---|
| rev_set, text_of, number, first_line, body_text, body_end, content, missing, notice, no_repo, header_error, side_issue, badge | 0 for types, ownership, loops and allocation sites. Only rev_set is timed, with 100 IDs over nine alternating pairs. |
| parts, owned, numeric, short_id, words, record_start, commit, page, list | Inout borrowed fields versus a returned vector, explicit indexed reads and leading-LF walk versus slice helpers. Same owned records and page cap. |
| pick, details, detail | Borrowed Vec versus slices, explicit validation and prefix drain. String ownership and truncation match. |
| simple_escape, is_octal, unquote, status, item, follow, file_history | Hand delegates byte unquoting to githist, Pruv uses its local lossy decoder. Indexed record loops versus slices. |
| failure, valid, side, commit_file, incomplete, read_issue, repo_state, git_line, checked_path | Same typed branches. Pruv uses explicit prefix and decimal builders instead of format, bounded lookups and separate moves. |
| trim_ref, tips, resolve, read_refs, key, config, cfg, plus, after_prefix, track, lookup, summary | Ref and configuration scans use explicit field access, bounds, string builders and map operations. Reverse lookup can lowercase one name per row. |
| refs_moved, header, left_right, fallback_refs, sync_sets, related | A borrowed set and explicit loops replace iterator combinators. Pruv takes an owned summary and moves the two ID vectors. |
