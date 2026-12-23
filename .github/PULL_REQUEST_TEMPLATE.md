## What and why

<!-- One or two sentences. Link the issue (Fixes #123) or the Discussion that agreed this feature. -->

## Kind

- [ ] Bug fix (with a regression test)
- [ ] Documentation
- [ ] Feature agreed in a Discussion (link):

## Checks

- [ ] `python3 tests/run_all.py --only <group> --backend both` and `--only must_reject` pass
- [ ] Rust compiler changed: `cargo test --release` passes
- [ ] Compiler output or tests/ changed: `python3 tests/m3_all.py --quick` passes; goldens and tests/run_all_rows.txt updated if intended
- [ ] `cargo fmt --all --check`, `python3 tools/quality/check.py` and `tools/check_clean.sh` pass
- [ ] I read the diff myself (also when it was written with an AI)
