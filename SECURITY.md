# Security policy

## Reporting

Report security issues **privately** through GitHub private vulnerability reporting: open the repository's
**Security** tab and choose **Report a vulnerability**. Please do not open a public issue, Discussion or pull request
for a vulnerability before it is fixed.

Include a reproduction (a `.pruv` file and the exact command), the commit (`git rev-parse HEAD`), your OS, and what you
expected. We aim to acknowledge a report within 7 days and will keep you informed until it is fixed. We credit reporters
in the fix unless you ask us not to.

## What counts

Pruv's guarantees and their limits are written down in [docs/TRUST_MODEL.md](docs/TRUST_MODEL.md). In scope:

- **Soundness bugs**: the compiler accepts (verifies) a program whose contract does not hold at run time, or verified
  code behaves differently from what its `requires`/`ensures` say, outside the trusted parts listed in the trust model.
  A wrong program that is accepted is a soundness bug even if no exploit is known.
- **Unsafe generated code**: a proved-away bounds or overflow check that a reachable input can violate, memory unsafety
  in emitted Rust or LLVM IR, or the C runtime, for a program that verified.
- **Glue and host boundaries**: memory unsafety or contract violations in the hand-written bridges (`bridge/`,
  `pkgs/*/adapter`) reachable from verified Pruv code.
- **Build and supply chain**: a way to make the build use a z3, LLVM or dependency other than the pinned one without
  failing.

Out of scope: bugs in the trusted base itself (z3, rustc, LLVM) unless Pruv uses it incorrectly; programs built with
`--no-verify`; a wrong `trusted rust fn` contract written by the program author; denial of service through very slow
proofs (report those as normal bugs).

Soundness bugs that cannot be abused (for example a toy program that verifies but should not) can also be reported as a
public issue with the "Soundness bug" template.

## Supported versions

Pruv is a prototype. Only the latest commit on `main` is supported; fixes are not backported.
