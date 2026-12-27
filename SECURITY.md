# Security policy

## Reporting

Report security issues **privately** through GitHub private vulnerability reporting: open the repository's
**Security** tab and choose **Report a vulnerability**. Please do not open a public issue, Discussion or pull request
for a vulnerability before it is fixed.

Include a reproduction (a `.pruv` file and the exact command), the commit (`git rev-parse HEAD`), your OS, and what you
expected. We aim to acknowledge a report within 7 days and will keep you informed until it is fixed. We credit reporters
in the fix unless you ask us not to.

## What counts

[docs/TRUST_MODEL.md](docs/TRUST_MODEL.md) lists Pruv's guarantees and limits. Report these problems:

- **Soundness bugs**: The compiler accepts (verifies) a program that can break a built-in guarantee or a contract
  (a promise expressed in `requires` and `ensures`). This counts even if no exploit is known. This category
  excludes faults in components Pruv trusts without proving them, such as Z3, `rustc` and LLVM.
- **Unsafe generated code**: The compiler omits a bounds or overflow check based on a proof, yet some input
  can still cause an out-of-bounds access or overflow there. Also report memory safety bugs in the Rust or
  LLVM IR generated for verified programs or in `pruvc/runtime.c`, the C support code linked into programs
  built through LLVM.
- **Hand-written bridges**: Code in `bridge/` and `pkgs/*/adapter` connects Pruv code to what lies outside the
  language, such as Node, the file system and SQLite. Pruv does not prove this code. Report memory safety bugs
  and contract violations that verified Pruv code can trigger in it.
- **Build and supply chain**: Report ways to make the build succeed while it uses a Z3, an LLVM or another
  dependency that is not the pinned one. The project pins Z3 and its Rust dependencies to exact versions. For LLVM
  it pins the `llvm-sys` bindings, the ones made for LLVM 22, and you supply the LLVM installation itself.

The following are out of scope:

- Bugs in Z3, `rustc` or LLVM unless Pruv misuses them.
- Programs built with `--no-verify`, which skips the proof.
- Incorrect contracts in a program author's `trusted rust fn` declarations. Such a declaration names an existing
  Rust function and states a contract for it. Pruv checks that callers satisfy its `requires` but assumes its
  `ensures` without proving the Rust code.
- Denial of service from slow proofs. Use the "Bug report" template.

You can always report soundness bugs privately and must do so if someone could abuse the bug.
If nobody can abuse it, you may use the public "Soundness bug" template instead.

## Supported versions

Pruv is a prototype. Only the latest commit on `main` is supported; fixes are not backported.
